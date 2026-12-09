#!/usr/bin/env python3
"""Compare the real game's SimRecorder perf files with RustTD6's (`BTD6.exe --bench`).

  python tools/perf_compare.py <real dir|file> <ours dir|file>

Both sides write "<name>.perf" in the v2 format (docs/dev/research/recording-rules.md, "Perf file
format"): `# meta`, `f <frame> <ms> <bloons> <round>` per frame, `s <seconds> <frame> <cpu_pct>
<ws_mb> <private_mb> <bloons>` about once a second, `# summary key=value ...`, `# end <why>`.
Files are paired by name. The `# summary` is used when there is one; a file cut short (no summary)
is summarised from its f / s lines the same way (lows = 1000 / mean ms of the slowest
ceil(1%) / ceil(0.1%) frames). Per scenario it prints "RustTD6 X% faster / Y% less RAM"
(average FPS; RAM = average private MB), then the lows, CPU (% of the whole machine), working set
and a warning when the two runs' setup (map, difficulty, round, spawn, screen, end) differ.
"""
import math
import os
import sys


def parse(path):
    meta, summary, end = {}, {}, ""
    ms, bloons, cpu, ws, priv = [], [], [], [], []
    for line in open(path, encoding="utf8"):
        f = line.split()
        if not f:
            continue
        if f[0] == "#":
            if len(f) > 1 and f[1] in ("meta", "summary"):
                kv = dict(x.split("=", 1) for x in f[2:] if "=" in x)
                (meta if f[1] == "meta" else summary).update(kv)
            elif len(f) > 1 and f[1] == "end":
                end = " ".join(f[2:])
        elif f[0] == "f" and len(f) >= 4:
            ms.append(float(f[2]))
            bloons.append(int(f[3]))
        elif f[0] == "s" and len(f) >= 6:
            cpu.append(float(f[3]))
            ws.append(float(f[4]))
            priv.append(float(f[5]))
    return meta, summary, end, ms, bloons, cpu, ws, priv


def low(ms, frac):
    s = sorted(ms, reverse=True)
    k = max(1, math.ceil(len(s) * frac))
    t = sum(s[:k])
    return 1000.0 * k / t if t > 0 else 0.0


def avg(l):
    return sum(l) / len(l) if l else None


def stats(path):
    meta, summ, end, ms, bloons, cpu, ws, priv = parse(path)
    if not ms:
        return None
    total = sum(ms)
    g = lambda k, d: float(summ[k]) if k in summ else d
    return {
        "meta": meta, "end": end, "complete": bool(summ),
        "frames": len(ms), "seconds": total / 1000.0,
        "fps": g("fps_avg", 1000.0 * len(ms) / total),
        "low1": g("fps_low1", low(ms, 0.01)),
        "low01": g("fps_low01", low(ms, 0.001)),
        "ms_max": g("ms_max", max(ms)),
        "cpu": g("cpu_avg", avg(cpu)),
        "ws": g("ws_avg_mb", avg(ws)),
        "private": g("private_avg_mb", avg(priv)),
        "bloons_max": int(g("bloons_max", max(bloons))),
    }


def files(arg):
    if os.path.isdir(arg):
        return {f[:-5]: os.path.join(arg, f) for f in sorted(os.listdir(arg)) if f.endswith(".perf")}
    base = os.path.basename(arg)
    return {base[:-5] if base.endswith(".perf") else base: arg}


def fmt(v, spec=".0f"):
    return "-" if v is None else format(v, spec)


def pct_change(new, old):
    return (new / old - 1) * 100 if old and new is not None else None


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    real, ours = files(sys.argv[1]), files(sys.argv[2])
    names = [n for n in real if n in ours]
    if len(real) == 1 and len(ours) == 1 and not names:
        # Two single files with different names: compare them anyway.
        names = [next(iter(real))]
        ours = {names[0]: next(iter(ours.values()))}
    for n in names:
        a, b = stats(real[n]), stats(ours[n])
        if not a or not b:
            print(f"{n}: a file has no frames")
            continue
        faster = pct_change(b["fps"], a["fps"])
        verdict = f"RustTD6 {abs(faster):.0f}% {'faster' if faster >= 0 else 'slower'}"
        less = None if not (a["private"] and b["private"]) else (1 - b["private"] / a["private"]) * 100
        if less is not None:
            verdict += f" / {abs(less):.0f}% {'less' if less >= 0 else 'more'} RAM"
        print(f"{n}: {verdict}")
        print(f"    FPS avg {a['fps']:.1f} -> {b['fps']:.1f}   1% low {a['low1']:.1f} -> {b['low1']:.1f}"
              f"   0.1% low {a['low01']:.1f} -> {b['low01']:.1f}   worst frame {a['ms_max']:.0f} -> {b['ms_max']:.0f} ms")
        print(f"    CPU % of machine {fmt(a['cpu'], '.1f')} -> {fmt(b['cpu'], '.1f')}   private MB {fmt(a['private'])} -> {fmt(b['private'])}"
              f"   working set MB {fmt(a['ws'])} -> {fmt(b['ws'])}")
        print(f"    frames {a['frames']} / {b['frames']}   seconds {a['seconds']:.1f} / {b['seconds']:.1f}   bloons max {a['bloons_max']} / {b['bloons_max']}")
        notes = [f"{k} {a['meta'].get(k)} vs {b['meta'].get(k)}" for k in ("map", "difficulty", "mode", "round", "towers", "spawn", "screen", "cpus")
                 if a["meta"].get(k) != b["meta"].get(k) and a["meta"].get(k) and b["meta"].get(k)]
        if a["end"] != b["end"]:
            notes.append(f"end '{a['end']}' vs '{b['end']}'")
        for side, st in (("real", a), ("RustTD6", b)):
            if not st["complete"]:
                notes.append(f"{side} file has no summary (cut short)")
        if notes:
            print("    note: " + "; ".join(notes))
    for n in sorted(set(real) ^ set(ours)):
        print(f"{n}: only in {'the real game' if n in real else 'RustTD6'}'s files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
