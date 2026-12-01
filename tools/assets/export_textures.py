"""Export individual textures/sprites by Addressables container path.

Usage:
    tools/.venv/Scripts/python.exe tools/assets/export_textures.py <game install> <out_dir> <container path>...

Bundles are looked up in local_extracted/all_container_paths.json. Each asset is
written to <out_dir>/<file stem>.png. Proprietary art: local use only.
"""
import json
import os
import sys
from collections import defaultdict, OrderedDict

import UnityPy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from export_sprites import full_rect  # noqa: E402

def containers_of(env):
    """dict(env.container.items()) without UnityPy's preload-table pass (it only records each
    preloaded object's container path, which nothing here reads: 4.5 s of asset_references)."""
    if not hasattr(env, "cabs"):
        return dict(env.container.items())
    from UnityPy.files import SerializedFile
    table = {}
    for f in env.cabs.values():
        if isinstance(f, SerializedFile) and not f.is_dependency:
            for key, info in f.container.container:
                table[key] = info.asset
    return table


def output_name(job, path):
    name = os.path.splitext(os.path.basename(path))[0]
    prefix = job.get("prefix_numeric")
    if prefix and len(name) == 14 and name[:3].isascii() and name[:3].isdigit() and name[3:] == "UpgradeIcon":
        name = prefix + name
    if job.get("ascii_names"):
        import unicodedata
        name = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode()
    if job.get("portrait_tower"):
        tier, dash, _ = name.partition("-")
        if dash and tier.isdigit():
            name = tier + "-" + job["portrait_tower"]
    return job.get("name_prefix", "") + name


def tasks_of(jobs, index):
    """(job number, bundle, path) of every asset in the order export_jobs writes them."""
    tasks = []
    for i, job in enumerate(jobs):
        by_bundle = defaultdict(list)
        for path in job["paths"]:
            if path not in index:
                sys.exit(f"not in container index: {path}")
            by_bundle[index[path]].append(path)
        tasks += [(i, bundle, path) for bundle, paths in by_bundle.items() for path in paths]
    return tasks


_AA = None


def encode_tasks(chunk):
    """[(task number, PNG bytes, size)] for (task number, bundle, path)s, each bundle loaded once
    (by bundle order within the chunk): what image.save(<name>.png) writes."""
    import gc
    import io
    out, env, containers, current = [], None, None, None
    for n, bundle, path in sorted(chunk, key=lambda t: (t[1], t[0])):
        if bundle != current:
            env = containers = None
            gc.collect()
            env = UnityPy.load(os.path.join(_AA, bundle))
            containers, current = containers_of(env), bundle
        obj = containers[path].read()
        image = full_rect(obj) if hasattr(obj, "m_Rect") else obj.image
        data = io.BytesIO()
        image.save(data, format="PNG")
        out.append((n, data.getvalue(), image.size))
    return out


def _init(aa):
    global _AA
    _AA = aa


def export_jobs(game, jobs, index=None):
    """Keep output order, sharing at most two loaded bundle/container pairs. Many assets (the
    upgrade art: 870) are decoded and PNG-encoded on several processes (most of the time is the
    encoding), each taking every n-th; the files are still written here, in order."""
    aa = os.path.join(game, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
    if index is None:
        with open("local_extracted/all_container_paths.json", encoding="utf-8") as stream:
            index = json.load(stream)
    tasks = tasks_of(jobs, index)
    count = 1
    if len(tasks) >= 64:
        from model_batch import worker_count
        # RRBTD6_ART_WORKERS: a caller running this beside its own worker pool (sized from the
        # same free memory) keeps it to one process.
        count = max(1, min(worker_count(per_worker=3 << 29, max_workers=12),
                           int(os.environ.get("RRBTD6_SETUP_WORKERS", "12")),
                           int(os.environ.get("RRBTD6_ART_WORKERS", "12")), len(tasks) // 32))
    encoded = None
    if count > 1:
        from concurrent.futures import ProcessPoolExecutor
        numbered = list(enumerate(tasks))
        chunks = [[(n, b, p) for n, (_, b, p) in numbered[k::count]] for k in range(count)]
        with ProcessPoolExecutor(count, initializer=_init, initargs=(aa,)) as pool:
            encoded = {n: (data, size) for part in pool.map(encode_tasks, chunks) for n, data, size in part}
    loaded = OrderedDict()
    n = 0
    for i, job in enumerate(jobs):
        out = job["out"]
        by_bundle = defaultdict(list)
        for path in job["paths"]:
            by_bundle[index[path]].append(path)
        os.makedirs(out, exist_ok=True)
        for bundle, paths in by_bundle.items():
            if encoded is None:
                if bundle in loaded:
                    env, containers = loaded.pop(bundle)
                else:
                    if len(loaded) >= 2:
                        loaded.popitem(last=False)
                        import gc
                        gc.collect()
                    env = UnityPy.load(os.path.join(aa, bundle))
                    containers = containers_of(env)
                loaded[bundle] = env, containers
            for path in paths:
                name = output_name(job, path)
                if encoded is None:
                    obj = containers[path].read()
                    # Preserve the sprite's original transparent margins, just as before.
                    image = full_rect(obj) if hasattr(obj, "m_Rect") else obj.image
                    image.save(os.path.join(out, name + ".png"))
                    size = image.size
                else:
                    data, size = encoded.pop(n)
                    with open(os.path.join(out, name + ".png"), "wb") as stream:
                        stream.write(data)
                n += 1
                print(path, "->", name + ".png", size)
        if job.get("rename_hero"):
            import re
            hero = job["rename_hero"]
            # Match the original post-export rename pass, including directory order.
            for filename in os.listdir(out):
                match = re.search(r"Lvl?(\d+)\.png$", filename)
                renamed = f"{hero}PortraitLvl{match.group(1)}.png" if match else f"{hero}Portrait.png"
                if filename != renamed:
                    os.replace(os.path.join(out, filename), os.path.join(out, renamed))
        if len(jobs) > 1:
            print("@@RRBTD6_PROGRESS " + json.dumps({"done": i + 1, "total": len(jobs),
                  "label": f"Tower artwork: {i + 1}/{len(jobs)}"}), flush=True)


def main():
    # Asset names may contain non-ASCII letters on a Windows console.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    game = sys.argv[1]
    if len(sys.argv) == 4 and sys.argv[2] == "--jobs":
        with open(sys.argv[3], encoding="utf-8") as stream:
            jobs = json.load(stream)
    else:
        jobs = [{"out": sys.argv[2], "paths": sys.argv[3:]}]
    export_jobs(game, jobs)


if __name__ == "__main__":
    main()
