"""Losslessly pack the big runtime assets with zstd: *.bct textures, effect.json, motion.json and the mesh/skin .bin files.

    python -I tools/assets/pack_storage.py <local_extracted>            pack (verified, atomic)
    python -I tools/assets/pack_storage.py --unpack <local_extracted>   restore the originals

Each file X becomes X.zst (a plain zstd frame with a content checksum); X is removed only after
the packed copy decompressed to the same bytes (BLAKE2). A file that doesn't shrink stays as is.
Model texture PNGs of maps and shared_textures whose .bct is drawn are left out (a big map texture keeps
<name>.half.png, the image windows up to 2048 px wide draw); they come back only by re-exporting.
Hard-linked copies (link_duplicates.py) are packed once and the .zst is linked the same way.
The renderer reads X.zst when X is missing (renderer/src/packed.rs), so nothing else changes:
paths, bytes after decoding and what is drawn stay identical. The marker file .packed_storage
tells the extraction driver to unpack first, because exporters read and overwrite the originals.
"""
import argparse
import hashlib
import json
import os
import shutil
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

PROGRESS_PREFIX = "@@RRBTD6_PROGRESS "


def emit_progress(done, total, label):
    if total > 0:
        print(PROGRESS_PREFIX + json.dumps({"done": done, "total": total, "label": label}), flush=True)

import zstandard

LEVEL = 19
MIN_SIZE = 4096
MARKER = ".packed_storage"
NAMES = ("effect.json", "motion.json", "skin.bin", "verts.bin", "idx.bin", "outline.bin", "colors.bin", "normals.bin")


def wanted(rel):
    """rel: the path under the install root, '/'-separated, without any .zst."""
    parts = rel.split("/")
    name = parts[-1]
    return (name.endswith(".bct") or name in NAMES or parts[0] == "decoded"   # decoded: setup's analysis data
            or rel == "game/game_mk.json")


def walk(root, base, pred):
    for dp, _dn, fn in os.walk(base):
        for f in fn:
            rel = (Path(dp) / f).relative_to(root).as_posix()
            if pred(rel):
                yield Path(dp) / f


def groups(files):
    """Hard-linked paths grouped (one entry per inode)."""
    by = {}
    for p in files:
        if p.is_symlink():
            continue
        s = p.stat()
        by.setdefault((s.st_dev, s.st_ino) if s.st_nlink > 1 else p, []).append(p)
    return list(by.values())


def link_or_copy(src, dst):
    tmp = dst.with_name(dst.name + ".tmp")
    try:
        tmp.unlink()
    except OSError:
        pass
    try:
        os.link(src, tmp)
    except OSError:
        tmp.write_bytes(Path(src).read_bytes())
    os.replace(tmp, dst)


def pack_one(paths):
    first = paths[0]
    data = first.read_bytes()
    if len(data) < MIN_SIZE:
        return 0, 0
    packed = zstandard.ZstdCompressor(level=LEVEL, write_checksum=True, write_content_size=True).compress(data)
    if len(packed) >= len(data):
        return 0, 0
    if hashlib.blake2b(zstandard.ZstdDecompressor().decompress(packed, max_output_size=len(data))).digest() != hashlib.blake2b(data).digest():
        raise ValueError(f"packed copy of {first} did not verify")
    target = first.with_name(first.name + ".zst")
    tmp = target.with_name(target.name + ".tmp")
    tmp.write_bytes(packed)
    os.replace(tmp, target)
    for p in paths[1:]:
        link_or_copy(target, p.with_name(p.name + ".zst"))
    for p in paths:
        p.unlink()
    return len(data) * len(paths), len(packed) * (1 if len(paths) > 1 else 1)


def unpack_one(paths):
    first = paths[0]
    orig = first.with_name(first.name[:-4])
    data = zstandard.ZstdDecompressor().decompress(first.read_bytes(), max_output_size=1 << 31)
    tmp = orig.with_name(orig.name + ".tmp")
    tmp.write_bytes(data)
    os.replace(tmp, orig)
    for p in paths[1:]:
        o = p.with_name(p.name[:-4])
        link_or_copy(orig, o)
    for p in paths:
        p.unlink()
    return len(data)


def bct_dims(png):
    """(width, height) from the .bct (or its .zst) beside a PNG, else None."""
    bct = png.with_suffix(".bct")
    try:
        if bct.exists():
            with bct.open("rb") as f:
                head = f.read(20)
        else:
            with Path(str(bct) + ".zst").open("rb") as f:
                head = zstandard.ZstdDecompressor().stream_reader(f).read(20)
    except OSError:
        return None
    if len(head) < 20 or head[:4] != b"RBCT":
        return None
    return int.from_bytes(head[12:16], "little"), int.from_bytes(head[16:20], "little")


def half_pixels(im):
    """The renderer's half_size (render3d.rs): the mean of each 2x2 block of RGBA8, rounded half up."""
    import numpy as np
    x = np.asarray(im.convert("RGBA")).astype(np.uint32)
    return ((x[0::2, 0::2] + x[1::2, 0::2] + x[0::2, 1::2] + x[1::2, 1::2] + 2) // 4).astype(np.uint8)


def drop_png(paths):
    """Remove a model texture PNG whose .bct is what the renderer draws. A big map texture keeps its
    half-size image (<name>.half.png) for windows up to 2048 px wide, which draw that instead.
    Returns bytes freed (0: kept)."""
    import numpy as np
    from PIL import Image
    png = paths[0]
    dims = bct_dims(png)
    if dims is None or png.name == "shadow.png":
        return 0
    with png.open("rb") as f:
        head = f.read(26)
    if head[:8] != bytes([137, 80, 78, 71, 13, 10, 26, 10]) or head[24] != 8:      # 8 bits per channel only (the renderer decodes to RGBA8)
        return 0
    with Image.open(png) as im:
        if im.size != dims or im.mode not in ("RGB", "RGBA", "L", "LA", "P"):
            return 0
        im.load()
        big_map = png.parent.name != "shared_textures" and dims[0] > 2048 and dims[1] > 1024
        half = half_pixels(im) if big_map else None
    freed = png.stat().st_size * len(paths)
    if big_map:
        target = png.with_suffix(".half.png")
        tmp = target.with_name(target.name + ".tmp")
        Image.fromarray(half, "RGBA").save(tmp, format="PNG", compress_level=9)
        with Image.open(tmp) as back:
            back.load()
            same = back.mode == "RGBA" and np.array_equal(np.asarray(back), half)
        if not same:
            tmp.unlink()
            return 0
        os.replace(tmp, target)
        for p in paths[1:]:
            link_or_copy(target, p.with_suffix(".half.png"))
        freed -= target.stat().st_size * len(paths)
    for p in paths:
        p.unlink()
    return freed


def drop_pngs(root, threads, report=False):
    base = root / "models"
    if not base.is_dir():
        return 0, 0
    def in_scope(rel):
        parts = rel.split("/")
        return (rel.endswith(".png") and not rel.endswith(".half.png") and len(parts) >= 3
                and parts[0] == "models" and (parts[1].startswith("map_") or parts[1] == "shared_textures"))
    gs = groups(walk(root, base, in_scope))
    freed = n = 0
    step = max(1, len(gs) // 20)
    with ThreadPoolExecutor(max(1, threads // 2)) as ex:
        for idx, r in enumerate(ex.map(drop_png, gs), 1):
            if r:
                n += 1
                freed += r
            if report and (idx % step == 0 or idx == len(gs)):
                emit_progress(900 + idx * 100 // len(gs), 1000, f"cleaning PNGs ({idx}/{len(gs)})")
    return n, freed


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("root")
    ap.add_argument("--unpack", action="store_true")
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--sub", action="append", help="only these folders under root (decoded, game); the marker stays as it is")
    args = ap.parse_args()
    root = Path(args.root)
    bases = [root / b for b in args.sub] if args.sub else [root]
    if args.unpack:
        total = count = 0
        for _ in range(3):      # until no packed file is left (a scan can miss a file written meanwhile)
            gs = groups(p for b in bases for p in walk(root, b, lambda r: r.endswith(".zst") and wanted(r[:-4])))
            if not gs:
                break
            with ThreadPoolExecutor(args.threads) as ex:
                total += sum(ex.map(unpack_one, gs))
            count += len(gs)
        if not args.sub:
            try:
                (root / MARKER).unlink()
            except OSError:
                pass
        print(f"unpacked {count} files ({total / 1e9:.2f} GB)", flush=True)
        return
    if not args.sub:
        # Rebuilt from decoded/ by every Monkey Knowledge build (build_mk.py) and read by nothing else.
        shutil.rmtree(root / "decoded_mk_engine", ignore_errors=True)
    gs = groups(p for b in bases for p in walk(root, b, wanted))
    raw = packed = n = 0
    scale = 1000 if args.sub else 900
    step = max(1, len(gs) // 100)
    with ThreadPoolExecutor(args.threads) as ex:
        for idx, (r, p) in enumerate(ex.map(pack_one, gs), 1):
            if r:
                n += 1
                raw += r
                packed += p
            if idx % step == 0 or idx == len(gs):
                emit_progress(idx * scale // len(gs), 1000, f"packing files ({idx}/{len(gs)})")
    if n or not args.sub:
        (root / MARKER).write_text("1")
    if not args.sub:
        dropped, freed = drop_pngs(root, args.threads, report=True)
        print(f"left out {dropped} PNGs that their .bct replaces ({freed / 1e6:.0f} MB)", flush=True)
    print(f"packed {n} files: {raw / 1e9:.2f} GB -> {packed / 1e9:.2f} GB", flush=True)


if __name__ == "__main__":
    main()
