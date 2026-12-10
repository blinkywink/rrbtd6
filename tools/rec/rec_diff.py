"""Compare two SimRecorder recordings of the same scenario (an old one and a fresh re-recording).

    python tools/rec/rec_diff.py OLD.rec NEW.rec            -> "SAME" or "DIFF frame N: ..."
    python tools/rec/rec_diff.py --sort pending_dir new_dir -> per recording: keep the old one when
        the game played it the same, else move the old one to recordings/pending_574/<set>/ and
        the new one into its place (--dry-run to only list).

What counts: per frame the bloons (id, kind, distance, position, health) and the frame's cash /
lives line. Debug and probe lines (BM, H*, P*, W...) are ignored: they don't change what happened.
"""
import os
import shutil
import sys

def rec_open(path):
    """A recording, plain or gzipped (the Mac keeps them gzipped under their .rec names)."""
    import gzip
    with open(path, "rb") as f:
        gz = f.read(2) == bytes([0x1F, 0x8B])
    return gzip.open(path, "rt", encoding="utf-8", errors="ignore") if gz else open(path, encoding="utf-8", errors="ignore")


def frames(path):
    out, cur = [], None
    for line in rec_open(path):
        if line.startswith("F "):
            f = line.split()
            # (f[1], the absolute frame, moves with load timing; the round time onwards is the game.)
            cur = [" ".join(f[2:5])]
            out.append(cur)
        elif cur is not None and line.startswith("B "):
            f = line.split()
            # (Without the id: a version that makes one more object first shifts every id by
            # one, 58.0's +1, with the same game.)
            cur.append(" ".join(f[2:8]))
    return out


def diff(a, b):
    fa, fb = frames(a), frames(b)
    for k, (x, y) in enumerate(zip(fa, fb)):
        if x != y:
            ox = [s for s in x if s not in y][:2]
            oy = [s for s in y if s not in x][:2]
            return f"DIFF frame {k}: old {ox} new {oy}"
    if len(fa) != len(fb):
        return f"DIFF length {len(fa)} vs {len(fb)}"
    return "SAME"


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if "--sort" not in sys.argv:
        print(diff(args[0], args[1]))
        return
    pending, new_dir = args
    root = os.path.dirname(os.path.normpath(pending))
    dry = "--dry-run" in sys.argv
    same = changed = 0
    for st in sorted(os.listdir(pending)):
        d = os.path.join(pending, st)
        if not os.path.isdir(d):
            continue
        for fn in sorted(os.listdir(d)):
            new = os.path.join(new_dir, fn)
            if not fn.endswith(".rec") or not os.path.exists(new):
                continue
            old = os.path.join(d, fn)
            r = diff(old, new)
            print(st, fn[:-4], r)
            if r == "SAME":
                same += 1
                continue
            changed += 1
            if not dry:
                dst = os.path.join(root, "pending_574", st)
                os.makedirs(dst, exist_ok=True)
                shutil.move(old, os.path.join(dst, fn))
                shutil.copy(new, old)
    print(f"same {same}, outdated (replaced) {changed}")


if __name__ == "__main__":
    main()
