"""Export a bounded group of animated prefabs, sharing loaded Unity bundles."""
import json
import os
from pathlib import Path
import sys


def complete(folder):
    folder = Path(folder)
    try:
        return (folder / "outline.bin").is_file() and "shadow" in json.loads((folder / "meta.json").read_text(encoding="utf-8"))
    except (OSError, ValueError, TypeError):
        return False


def run(game, jobs, compact=True):
    pending = [job for job in jobs if not complete(job[0])]
    if not pending:
        return
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    sys.argv = [sys.argv[0], game, *pending[0][:3]]
    import export_animated as ea
    import compact_anims as ca
    import bundle_index
    # A job is [out, bundle, prefab], plus environment settings for that export (RRBTD6_ANIM_*).
    for i, (out, bundle, prefab, *settings) in enumerate(pending):
        # (The bundle the container index names for the prefab: updates move prefabs.)
        bundle = bundle_index.bundle_stem(prefab, bundle)
        settings = settings[0] if settings else {}
        ea.OUT, ea.BUNDLE, ea.PREFAB = out, bundle, prefab
        ea.em.OUT = out
        ea.em.tex_cache.clear()
        if not compact:
            getattr(ea.em, "shader_done", {}).clear()
            getattr(ea.em, "_shader_names", {}).clear()
        os.environ.update(settings)
        try:
            ea.main()
            if compact:
                ca.convert(out)
        except MemoryError:
            Path(out, "meta.json").unlink(missing_ok=True)
            raise  # model_batch retries the rest with fewer workers
        except Exception:
            # One prefab the exporter can't handle (MasquedMacaqueBerserkLVL20) must not take the
            # rest of its batch with it: everything queued behind it would fall back to effects.
            Path(out, "meta.json").unlink(missing_ok=True)
            import traceback
            error = sys.exc_info()[1]
            print(traceback.format_exc(), end="", flush=True)
            print(f"model export failed: {prefab}: {type(error).__name__}: {error}", flush=True)
        finally:
            for name in settings:
                os.environ.pop(name, None)
        print("@@RRBTD6_PROGRESS " + json.dumps({"done": i + 1, "total": len(pending),
              "label": "Models: " + Path(out).name}), flush=True)


def serve(game, compact):
    """--serve: one job-list file per line on stdin, until an empty line or the end. Importing
    UnityPy and reading a big bundle's object table cost seconds a process; a worker that stays up
    pays them once and keeps the bundles it loaded for the next group."""
    for line in sys.stdin:
        path = line.strip()
        if not path:
            break
        run(game, json.loads(Path(path).read_text(encoding="utf-8")), compact=compact)
        print("@@RRBTD6_GROUP_DONE", flush=True)


if __name__ == "__main__":
    compact = "--keep-floats" not in sys.argv[2:]
    if "--serve" in sys.argv[2:]:
        serve(sys.argv[1], compact)
    else:
        run(sys.argv[1], json.loads(Path(sys.argv[2]).read_text(encoding="utf-8")), compact=compact)
