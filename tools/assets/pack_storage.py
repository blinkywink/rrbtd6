"""Losslessly pack the big runtime assets with zstd: *.bct textures, effect.json, motion.json and the mesh/skin .bin files.

    python -I tools/assets/pack_storage.py <local_extracted>            pack (verified, atomic)
    python -I tools/assets/pack_storage.py --unpack <local_extracted>   restore the originals

Each file X becomes X.zst (a plain zstd frame with a content checksum); X is removed only after
the packed copy decompressed to the same bytes (BLAKE2). A file that doesn't shrink stays as is.
Hard-linked copies (link_duplicates.py) are packed once and the .zst is linked the same way.
The renderer reads X.zst when X is missing (renderer/src/packed.rs), so nothing else changes:
paths, bytes after decoding and what is drawn stay identical. The marker file .packed_storage
tells the extraction driver to unpack first, because exporters read and overwrite the originals.
"""
import argparse
import hashlib
import os
import shutil
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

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
    with ThreadPoolExecutor(args.threads) as ex:
        for r, p in ex.map(pack_one, gs):
            if r:
                n += 1
                raw += r
                packed += p
    if n or not args.sub:
        (root / MARKER).write_text("1")
    print(f"packed {n} files: {raw / 1e9:.2f} GB -> {packed / 1e9:.2f} GB", flush=True)


if __name__ == "__main__":
    main()
