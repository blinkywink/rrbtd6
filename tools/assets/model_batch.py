"""Bound memory with fresh processes between groups; reuse Unity bundles inside a group."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from collections import deque
from concurrent.futures import ThreadPoolExecutor, as_completed
import threading
sys.path.insert(0, str(Path(__file__).resolve().parent))
from export_animated_batch import complete
import bundle_index


def chunks(jobs, size=16):
    pending = sorted((job for job in jobs if not complete(job[0])), key=lambda j: j[1])
    for i in range(0, len(pending), max(1, min(32, size))):
        yield pending[i:i + max(1, min(32, size))]


def available_memory():
    try:
        if os.name == "nt":
            import ctypes
            class Memory(ctypes.Structure):
                _fields_ = [("length", ctypes.c_uint32), ("load", ctypes.c_uint32)] + [
                    (name, ctypes.c_uint64) for name in ("total", "available", "page", "free_page", "virtual", "free_virtual", "extended")]
            memory = Memory();memory.length = ctypes.sizeof(memory)
            if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(memory)):
                # Free RAM can exceed what Windows can still commit (a small page file):
                # workers then fail with MemoryError although RAM looks available.
                return min(memory.available, memory.free_page)
        elif sys.platform == "darwin":
            # macOS keeps most idle memory as inactive / purgeable cache, which it hands back on
            # demand, so free pages alone read near zero (and sysconf has no SC_AVPHYS_PAGES).
            import re
            import subprocess
            out = subprocess.run(["vm_stat"], capture_output=True, text=True, check=True).stdout
            page = int(re.search(r"page size of (\d+) bytes", out).group(1))
            pages = lambda name: int(re.search(rf"{name}:\s+(\d+)", out).group(1)) if re.search(rf"{name}:\s+(\d+)", out) else 0
            idle = sum(pages(n) for n in ("Pages free", "Pages inactive", "Pages speculative", "Pages purgeable"))
            # Recently read files (the game's bundles, a fresh copy of them) sit in *active*
            # file-backed pages, which macOS also drops on demand (Activity Monitor's Cached
            # Files): free + file-backed + purgeable. Without it a warm cache after a copy or a
            # previous run left ~2.5 of 24 GB 'free' and setup ran 7 workers for 10 (+100 s).
            cached = sum(pages(n) for n in ("Pages free", "File-backed pages", "Pages purgeable"))
            return page * max(idle, cached)
        else:
            # Linux: the kernel's estimate of memory available without swapping, page cache included.
            with open("/proc/meminfo", encoding="ascii") as info:
                for line in info:
                    if line.startswith("MemAvailable:"):
                        return int(line.split()[1]) * 1024
            return os.sysconf("SC_AVPHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
    except Exception:
        # Unknown: callers then use one worker, which is slow but always fits.
        pass
    return 0


def cores():
    """Physical cores: half the logical ones where they come in hyperthread pairs (most Windows and
    Linux PCs); Apple silicon has none, so every core counts there."""
    logical = os.cpu_count() or 1
    return logical if sys.platform == "darwin" else max(1, logical // 2)


def worker_count(cpu=None, free=None, per_worker=4 << 30, max_workers=4):
    """One single-threaded exporter per physical core, keeping 2 GiB free; callers may use a
    measured budget for a known bundle family. (cpu: a logical count, as on a hyperthreaded PC.)"""
    physical = max(1, cpu // 2) if cpu is not None else cores()
    free = free if free is not None else available_memory()
    return max(1, min(max_workers, physical, max(1, (free - (2 << 30)) // per_worker)))


def plan_groups(jobs, size=16):
    """The pending jobs' groups: by bundle, the original assets' (asset_references...) chunked on
    their own and queued before the generated ones'."""
    unique = {}
    for job in jobs:
        # [out, bundle, prefab, ...]: the bundle the container index names for the prefab, whatever
        # the job said (BTD6 updates move prefabs between bundles; 58.0: DartMonkey to asset_library).
        if len(job) > 2 and isinstance(job[2], str):
            job = [job[0], bundle_index.bundle_stem(job[2], job[1]), *job[2:]]
        key = str(Path(job[0]).resolve())
        if key in unique and unique[key] != job:
            raise ValueError("Conflicting model outputs: " + key)
        unique[key] = job
    pending = [job for group in chunks(unique.values(), size) for job in group]
    generated = [job for job in pending if job[1] == "generated_assets_all"]
    original = [job for job in pending if job[1] != "generated_assets_all"]
    if original and generated:
        return list(chunks(original, size)), list(chunks(generated, size))
    return list(chunks(pending, size)), []


def run(game, jobs, size=16, workers=None, *, progress_offset=0, progress_total=None, keep_floats=False, retries=2, on_drained=None):
    run_lists(game, [(jobs, keep_floats)], size, workers, progress_offset=progress_offset,
              progress_total=progress_total, retries=retries, on_drained=on_drained)


def run_lists(game, lists, size=16, workers=None, *, progress_offset=0, progress_total=None, retries=2, on_drained=None):
    """Export [(jobs, keep_floats)...] on one pool of workers. The original assets' groups (the
    high-memory ones) are queued first, then the generated ones', with no wait between them: the
    last original groups no longer run alone while generated ones queue (a step's tail), and one
    list's tail overlaps the next list's work. on_drained() (in a thread of its own) once every
    group has started: the caller's next work can use the workers the tail leaves idle."""
    drained = []

    def drain():
        if on_drained is not None and not drained:
            drained.append(True)
            threading.Thread(target=on_drained, daemon=True).start()
    planned = [(plan_groups(jobs, size), keep) for jobs, keep in lists]
    outputs = {}
    for which, ((original, generated), keep) in enumerate(planned):
        for group in original + generated:
            for job in group:
                key = str(Path(job[0]).resolve())
                # (Two lists' workers must not write one folder at the same time.)
                if outputs.setdefault(key, which) != which:
                    raise ValueError("Model output in two lists: " + key)
    groups = [(g, keep) for (original, _), keep in planned for g in original]
    groups += [(g, keep) for (_, generated), keep in planned for g in generated]
    total = sum(len(g) for g, _ in groups)
    if not total:
        drain()
        return
    requested = workers if workers is not None else int(os.environ.get("RRBTD6_SETUP_WORKERS", "12"))
    # Measured 32 mixed generated models at 1.12 GiB peak commit and 60 asset_references models
    # at 0.86 GiB (its files are mapped, not loaded). 1.5 GiB each, with worker_count's 2 GiB kept
    # free (see extract_all.UI_WORKER); a batch that still runs out of memory is retried with one
    # worker below.
    capacity = worker_count(per_worker=3 << 29, max_workers=12)
    count = min(len(groups), capacity, max(1, requested))
    print(f"Model preparation: {count} parallel worker(s), {total} models (memory bounded)", flush=True)
    completed = [0] * len(groups)
    lock, stopped = threading.Lock(), threading.Event()

    def report(index, done, label):
        with lock:
            completed[index] = max(completed[index], min(len(groups[index][0]), done))
            print("@@RRBTD6_PROGRESS " + json.dumps({"done": progress_offset + sum(completed), "total": progress_total if progress_total is not None else total,
                  "label": label}), flush=True)

    # Workers stay up across groups (export_animated_batch --serve): importing UnityPy and reading
    # a big bundle's object table cost seconds a process, more than many groups' own work. Each is
    # replaced after RECYCLE groups, so what it keeps loaded stays bounded.
    RECYCLE = 6
    script = str(Path(__file__).with_name("export_animated_batch.py"))
    queue = deque(enumerate(groups))
    failures = []

    def start(keep_floats):
        cmd = [sys.executable, "-X", "utf8", "-I", script, str(game), "--serve"]
        if keep_floats:
            cmd.append("--keep-floats")
        # Each exporter already uses a core; avoid NumPy's nested thread pools.
        env = dict(os.environ, OPENBLAS_NUM_THREADS="1", OMP_NUM_THREADS="1", MKL_NUM_THREADS="1")
        return subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                text=True, encoding="utf-8", errors="replace", bufsize=1, env=env), cmd

    def worker():
        child, cmd, served, tail, mode = None, None, 0, deque(maxlen=25), None
        try:
            while not stopped.is_set():
                with lock:
                    if not queue:
                        break
                    index, (group, keep_floats) = queue.popleft()
                    if not queue:
                        drain()
                if child is not None and mode != keep_floats:
                    # (--keep-floats is a process's setting: a group of the other list starts a
                    # fresh worker.)
                    child.stdin.close()
                    child.wait()
                    child = None
                if child is None:
                    child, cmd = start(keep_floats)
                    mode = keep_floats
                    served = 0
                fd, manifest = tempfile.mkstemp(prefix="rusttd6-model-jobs-", suffix=".json")
                try:
                    with os.fdopen(fd, "w", encoding="utf-8") as stream:
                        json.dump(group, stream)
                    child.stdin.write(manifest + "\n")
                    child.stdin.flush()
                    done = False
                    for line in child.stdout:
                        if line.startswith("@@RRBTD6_GROUP_DONE"):
                            done = True
                            break
                        if line.startswith("@@RRBTD6_PROGRESS "):
                            data = json.loads(line[len("@@RRBTD6_PROGRESS "):])
                            report(index, int(data["done"]), data.get("label", "Preparing models"))
                        else:
                            tail.append(line.rstrip())
                            if os.environ.get("RRBTD6_SETUP_VERBOSE") == "1" or line.startswith("model export failed: "):
                                with lock:
                                    print(line, end="", flush=True)
                    if not done:
                        code = child.wait()
                        child = None
                        stopped.set()
                        with lock:
                            print("\n".join(tail), flush=True)
                        failures.append(subprocess.CalledProcessError(code or 1, cmd))
                        return
                    report(index, len(group), "Models: preparing remaining batches")
                finally:
                    Path(manifest).unlink(missing_ok=True)
                served += 1
                if served >= RECYCLE:
                    child.stdin.close()
                    child.wait()
                    child = None
        except BaseException as error:  # reported by run() below, not lost in this thread
            stopped.set()
            failures.append(error)
        finally:
            if child is not None:
                try:
                    child.stdin.close()
                except OSError:
                    pass
                if child.wait() and not failures and not stopped.is_set():
                    failures.append(subprocess.CalledProcessError(child.returncode, cmd))

    threads = [threading.Thread(target=worker, daemon=True) for _ in range(count)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    failure = failures[0] if failures else None
    if failure is not None and not isinstance(failure, subprocess.CalledProcessError):
        raise failure
    if failure is not None:
        if retries <= 0:
            raise failure
        # Usually memory (other programs can use it up after the workers were sized). Finished
        # models are kept, so the rest continue one worker at a time in a fresh process.
        remaining = [([job for group in original + generated for job in group if not complete(job[0])], keep)
                     for (original, generated), keep in planned]
        left = sum(len(jobs) for jobs, _ in remaining)
        print(f"Model preparation stopped; retrying {left} models with one worker", flush=True)
        run_lists(game, remaining, size, 1, progress_offset=progress_offset + total - left,
                  progress_total=progress_total if progress_total is not None else total, retries=retries - 1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game")
    parser.add_argument("jobs", type=Path)
    parser.add_argument("--chunk-size", type=int, default=16)
    parser.add_argument("--workers", type=int, default=None)
    parser.add_argument("--keep-floats", action="store_true", help="defer quantization to the normal finish pass")
    args = parser.parse_args()
    manifest = json.loads(args.jobs.read_text(encoding="utf-8"))
    if isinstance(manifest, dict):
        # {"compact": [jobs...], "keep_floats": [jobs...]}: both lists on one pool (run_lists).
        run_lists(args.game, [(manifest.get("compact") or [], False), (manifest.get("keep_floats") or [], True)],
                  args.chunk_size, args.workers)
    else:
        run(args.game, manifest, args.chunk_size, args.workers, keep_floats=args.keep_floats)
