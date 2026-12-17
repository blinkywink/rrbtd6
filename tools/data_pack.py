"""Hosted game data ("numbers pack"): every non-art file setup writes, pinned to the BTD6 version
our sim is verified against (58.1), so every player runs the same rules whatever BTD6 they extract.

  python -I tools/data_pack.py build <local_extracted> <out.tar.zst> [<installed local_extracted>]
  python -I tools/data_pack.py apply <pack.tar.zst> <local_extracted>  # lay a pack over a setup
  python -I tools/data_pack.py fetch <local_extracted>                 # setup: download + apply

The pack holds the numbers, text, layouts, references, round sets, effect parameters and the like
(.json/.jsonl/.bytes/.txt/.xml/.key and their .zst). It holds no art: textures, meshes, animations,
audio, fonts and shaders always come from the player's own extraction. Files the player's setup wrote
that the pack lacks stay (a newer game's extra data), and a player's settings/profile never travel.
tools/hosted_data.json names the release asset and its sha256 (written by `publish`).
"""
import hashlib
import io
import json
import os
import sys
import tarfile
import urllib.request
from pathlib import Path

REPO = "blinkywink/rrbtd6"
CONFIG = Path(__file__).with_name("hosted_data.json")
STATE = "hosted_data_applied.json"
MANIFEST = "relink_manifest.json"
RELINK_REPORT = "relink_report.json"
DATA_EXT = (".json", ".jsonl", ".bytes", ".txt", ".xml", ".key")
# Art kept out even when its extension says data: animation curves, and every file that describes one
# extracted art file (a model's meta/states/layers, an effect's particles and meshes, a sprite sheet's
# rects, a map's animation binds): ours beside art read from another BTD6 build could mismatch it.
ART_NAMES = ("motion.json", "binds.json")
ART_DIRS = ("shaders", "fonts", "models", "effects", "sprites", "bloon_displays")
# The indexes of the player's own BTD6 files (which bundle holds what): setup's later steps and the
# sprite lookup read them, so they describe this install, never ours.
LOCAL_INDEX = ("catalog_guids.json", "catalog_audio.json", "catalog_prefabs.json", "catalog_sprites.json",
               "catalog_sprite_paths.json", "cab_index.json", "all_container_paths.json", "asset_references_paths.json")
# The player's own files and setup state (top level), never packed or overwritten.
PRIVATE = ("cache", "online", "_bundle_cache", "instance.json", "link-registered.txt", "settings.json",
           "tower-xp.json", "assets_version.json", "game_version.json", "hosted_data_applied.json",
           "relink_report.json")


def is_data(rel):
    parts = rel.split("/")
    top, name = parts[0], parts[-1]
    if top.startswith(".") or top in PRIVATE or top in LOCAL_INDEX or top.startswith("local-profile") or top in ART_DIRS:
        return False
    if name.endswith(".zst"):
        name = name[:-4]
    if name in ART_NAMES:
        return False
    return name.endswith(DATA_EXT)


def files(root):
    for dp, dn, fn in os.walk(root):
        dn.sort()
        for f in sorted(fn):
            rel = (Path(dp) / f).relative_to(root).as_posix()
            if is_data(rel):
                yield rel


def build(root, out, like=None):
    """like: an installed local_extracted; only the data files a real install has are packed (the
    dev tree holds dev-only dumps), each taken from root in whichever form (X or X.zst) root has."""
    import zstandard
    root = Path(root)
    wanted = None
    if like:
        wanted = {r[:-4] if r.endswith(".zst") else r for r in files(Path(like))}
    n = 0
    with open(out, "wb") as raw, zstandard.ZstdCompressor(level=19, threads=-1).stream_writer(raw) as z, \
            tarfile.open(fileobj=z, mode="w|", format=tarfile.PAX_FORMAT) as tar:
        for rel in files(root):
            if wanted is not None and (rel[:-4] if rel.endswith(".zst") else rel) not in wanted:
                continue
            info = tar.gettarinfo(str(root / rel), arcname=rel)
            info.mtime, info.uid, info.gid, info.uname, info.gname, info.mode = 0, 0, 0, "", "", 0o644
            with open(root / rel, "rb") as f:
                tar.addfile(info, f)
            n += 1
        # The art list (relink): every art file a real install has, by path and content.
        body = json.dumps(art_manifest(Path(like) if like else root), separators=(",", ":"), sort_keys=True).encode()
        info = tarfile.TarInfo(MANIFEST)
        info.size, info.mode = len(body), 0o644
        tar.addfile(info, io.BytesIO(body))
    sha = hashlib.sha256(Path(out).read_bytes()).hexdigest()
    print(f"{n} files, {Path(out).stat().st_size / 1e6:.1f} MB, sha256 {sha}")
    return sha


def is_art(rel):
    """Art (and the files describing one art file): what the player's own extraction provides."""
    top = rel.split("/")[0]
    if top.startswith(".") or top in PRIVATE or top in LOCAL_INDEX or top.startswith("local-profile"):
        return False
    return not is_data(rel) and not rel.endswith((".hosted", ".part"))


def art_files(root):
    for dp, dn, fn in os.walk(root):
        dn.sort()
        for f in sorted(fn):
            rel = (Path(dp) / f).relative_to(root).as_posix()
            if is_art(rel):
                yield rel


def content_hash(path):
    """Of the content (a packed X.zst's unpacked bytes), so a packed and a plain copy match."""
    import zstandard
    data = Path(path).read_bytes()
    if str(path).endswith(".zst"):
        data = zstandard.ZstdDecompressor().stream_reader(io.BytesIO(data)).read()
    return hashlib.blake2b(data, digest_size=12).hexdigest()


def look(path):
    """A PNG's look (dHash: 64 bits of 9x8 grayscale brightness steps) and size, or None: alike for a
    redrawn, recoloured-a-little or re-encoded copy, unlike for another picture."""
    try:
        from PIL import Image
        with Image.open(path) as im:
            w, h = im.size
            g = im.convert("L").resize((9, 8), Image.LANCZOS)
            px = list(g.tobytes())
    except Exception:
        return None
    bits = 0
    for y in range(8):
        for x in range(8):
            bits = bits << 1 | (px[y * 9 + x] > px[y * 9 + x + 1])
    return [f"{bits:016x}", w, h]


def art_manifest(root):
    """Every art file of a real install: {"files": {path (without .zst): content hash}, "look": {PNG
    path: look()}}."""
    files, looks = {}, {}
    for rel in art_files(root):
        base = rel[:-4] if rel.endswith(".zst") else rel
        files[base] = content_hash(root / rel)
        if rel.endswith(".png"):
            lk = look(root / rel)
            if lk:
                looks[base] = lk
    return {"files": files, "look": looks}


def link(src, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    try:
        os.link(src, dest)
    except OSError:
        import shutil
        shutil.copy2(src, dest)


def group(rel):
    """The asset an art file belongs to (models/X, effects/X, maps/X, ...), and its path inside."""
    parts = rel.split("/")
    return ("/".join(parts[:2]), "/".join(parts[2:])) if len(parts) > 2 else (None, rel)


def relink(root, manifest):
    """Art our data names but this install lacks (a newer BTD6 renamed or moved it): linked from the
    install's art the pack doesn't name, first by identical content (a renamed or moved file), then a
    whole asset folder by its files, then a single picture by its look (a renamed folder whose art changed a little: at least 80% of the
    same files over both folders' lists, clearly the best candidate, each used once). What is still missing is listed in RELINK_REPORT."""
    root = Path(root)
    looks = manifest.get("look", {}) if "files" in manifest else {}
    manifest = manifest["files"] if "files" in manifest else manifest
    base = lambda rel: rel[:-4] if rel.endswith(".zst") else rel
    missing = [b for b in manifest if not (root / b).exists() and not (root / (b + ".zst")).exists()]
    report = {"expected": len(manifest), "missing": len(missing), "by_content": 0, "by_folder": 0}
    if missing:
        orphans = [rel for rel in art_files(root) if base(rel) not in manifest]
        by_hash = {}
        for rel in orphans:
            by_hash.setdefault(content_hash(root / rel), rel)
        left = []
        for b in missing:
            src = by_hash.get(manifest[b])
            if src:
                link(root / src, root / (b + (".zst" if src.endswith(".zst") else "")))
                report["by_content"] += 1
            else:
                left.append(b)
        # Whole folders: a missing asset folder against the folders the pack doesn't name.
        expected = {}
        for b in manifest:
            g, inner = group(b)
            expected.setdefault(g, set()).add(inner)
        known = set(expected)
        cand = {}
        for rel in orphans:
            g, inner = group(rel)
            if g and g not in known:
                cand.setdefault(g, {})[base(inner)] = rel
        want = {}
        for b in left:
            g, inner = group(b)
            if g:
                want.setdefault(g, []).append(inner)
        still = [b for b in left if not group(b)[0]]
        used = set()
        for g, inners in want.items():
            top = g.split("/")[0]
            names = expected[g]
            # Both folders' whole file lists alike (shared / all names): one common file name between
            # a small folder and a big one is no match.
            scores = sorted(((len(names & set(files)) / len(names | set(files)), c) for c, files in cand.items()
                             if c.split("/")[0] == top and c not in used), reverse=True)
            if scores and scores[0][0] >= 0.8 and (len(scores) == 1 or scores[0][0] - scores[1][0] >= 0.1):
                used.add(scores[0][1])
                files = cand[scores[0][1]]
                for inner in inners:
                    src = files.get(inner)
                    if src:
                        link(root / src, root / g / (inner + (".zst" if src.endswith(".zst") else "")))
                        report["by_folder"] += 1
                    else:
                        still.append(f"{g}/{inner}")
            else:
                still += [f"{g}/{inner}" for inner in inners]
        # Single pictures renamed and redrawn a little: by look (at most 6 of 64 bits apart, the same
        # proportions, clearly closer than any other, each picture used once).
        report["by_look"] = 0
        wanted = [b for b in still if b in looks]
        if wanted:
            pics = {}
            for rel in orphans:
                if rel.endswith(".png"):
                    lk = look(root / rel)
                    if lk:
                        pics[rel] = lk
            used_pics = set()
            for b in wanted:
                h0, w0, ht0 = looks[b]
                h0 = int(h0, 16)
                scored = sorted((bin(h0 ^ int(lk[0], 16)).count("1"), rel) for rel, lk in pics.items()
                                if rel not in used_pics and abs(lk[1] / lk[2] - w0 / ht0) <= 0.02 * (w0 / ht0))
                if scored and scored[0][0] <= 6 and (len(scored) == 1 or scored[1][0] - scored[0][0] >= 4):
                    used_pics.add(scored[0][1])
                    link(root / scored[0][1], root / b)
                    still.remove(b)
                    report["by_look"] += 1
        report["still_missing"] = len(still)
        report["still_missing_files"] = sorted(still)[:500]
    (root / RELINK_REPORT).write_text(json.dumps(report, indent=1), encoding="utf-8")
    if missing:
        print(f"relink: {report['missing']} art files missing; {report['by_content']} found by content, "
              f"{report['by_folder']} by folder, {report.get('by_look', 0)} by look, {report.get('still_missing', 0)} "
              f"still missing ({RELINK_REPORT})")
    return report


def apply(pack, root):
    """Each pack file replaces the player's copy (packed X.zst or plain X, whichever they have), and
    the install's other data files go: its data is then exactly the pack's."""
    import zstandard
    root = Path(root).resolve()
    n = 0
    packed = set()
    manifest = None
    with open(pack, "rb") as raw, zstandard.ZstdDecompressor().stream_reader(raw) as z, \
            tarfile.open(fileobj=z, mode="r|") as tar:
        for m in tar:
            packed.add(m.name[:-4] if m.name.endswith(".zst") else m.name)
            if not m.isfile() or not is_data(m.name):
                continue
            dest = (root / m.name).resolve()
            if root not in dest.parents:
                continue
            dest.parent.mkdir(parents=True, exist_ok=True)
            tmp = dest.with_name(dest.name + ".hosted")
            with open(tmp, "wb") as f:
                f.write(tar.extractfile(m).read())
            os.replace(tmp, dest)
            if m.name == MANIFEST:
                manifest = json.loads(dest.read_text(encoding="utf-8"))
            other = dest.with_name(dest.name[:-4]) if dest.name.endswith(".zst") else dest.with_name(dest.name + ".zst")
            if other.exists():
                other.unlink()
            n += 1
    # Exactly the pack's data: the data files this install's own BTD6 build added go (co-op and the
    # simulation see the same files on every install).
    for rel in list(files(root)):
        if (rel[:-4] if rel.endswith(".zst") else rel) not in packed:
            (root / rel).unlink()
    if manifest is not None:
        relink(root, manifest)
    return n


def tools_fingerprint():
    """The export tools' output versions (extract_all.py STEP_VERSIONS, hosted_data aside): a pack's
    art list is only right for the tools that built the install it was made from. tools/hosted_data.json
    records it; test_data_pack fails when the tools moved on without `sh tools/publish_data.sh`."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import extract_all
    steps = {k: v for k, v in sorted(extract_all.STEP_VERSIONS.items()) if k != "hosted_data"}
    return hashlib.sha256(json.dumps(steps, sort_keys=True).encode()).hexdigest()[:16]


def install_current(like):
    """The steps an install finished at versions other than these tools' (hosted_data aside): its art
    list would not be what these tools make. Empty = current."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import extract_all
    done = json.loads((Path(like) / ".extract_state.json").read_text(encoding="utf-8")).get("done", {})
    # (dedupe only shares identical files on disk, and pack_storage running after it always clears its
    # mark: never a sign of other art.)
    return sorted(k for k, v in extract_all.STEP_VERSIONS.items() if k not in ("hosted_data", "dedupe") and done.get(k) != v)


def file_sha256(path):
    """A file's sha256, read a piece at a time (a pack is not held in memory)."""
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for piece in iter(lambda: f.read(1 << 20), b""):
            h.update(piece)
    return h.hexdigest()


def download_pack(url, sha256, pack, tries=3, pause=2.0, opener=urllib.request.urlopen):
    """url saved as pack when its sha256 matches: written beside it as <pack>.part a piece at a time,
    up to `tries` attempts (a dropped connection or a short or damaged file is tried again; a 404 is
    not). Returns None on success, else why it failed; the .part file never stays behind."""
    import time
    pack = Path(pack)
    tmp = pack.with_name(pack.name + ".part")
    why = "no attempt made"
    for attempt in range(tries):
        if attempt:
            time.sleep(pause)
        try:
            h = hashlib.sha256()
            req = urllib.request.Request(url, headers={"User-Agent": "RustTD6-setup"})
            with opener(req, timeout=120) as r, open(tmp, "wb") as f:
                for piece in iter(lambda: r.read(1 << 20), b""):
                    h.update(piece)
                    f.write(piece)
            if h.hexdigest() == sha256:
                os.replace(tmp, pack)
                return None
            why = "checksum mismatch"
        except Exception as e:
            why = f"download failed ({e})"
            if getattr(e, "code", None) == 404:
                break
    try:
        tmp.unlink()
    except OSError:
        pass
    return why


def ensure_pack(root):
    """The pack named in tools/hosted_data.json, kept as <root>/.hosted_data.tar.zst (downloaded once,
    verified); None when none is configured, in a dev checkout, or the download fails."""
    root = Path(root)
    if not CONFIG.is_file() or ((CONFIG.parent.parent / ".git").exists() and not os.environ.get("RRBTD6_HOSTED_IN_DEV")):
        return None
    cfg = json.loads(CONFIG.read_text(encoding="utf-8"))
    pack = root / ".hosted_data.tar.zst"
    if pack.is_file() and file_sha256(pack) == cfg["sha256"]:
        return pack
    url = f"https://github.com/{REPO}/releases/download/{cfg['tag']}/{cfg['name']}"
    try:
        root.mkdir(parents=True, exist_ok=True)
        why = download_pack(url, cfg["sha256"], pack)
    except OSError as e:
        why = f"can't write to {root} ({e})"
    if why:
        print(f"hosted data: {why}; keeping this install's own extracted data"); return None
    return pack


def members(pack, prefix):
    """{name: bytes} of the pack's files under prefix (e.g. "display_plans/")."""
    import zstandard
    out = {}
    with open(pack, "rb") as raw, zstandard.ZstdDecompressor().stream_reader(raw) as z,             tarfile.open(fileobj=z, mode="r|") as tar:
        for m in tar:
            if m.isfile() and m.name.startswith(prefix):
                out[m.name] = tar.extractfile(m).read()
    return out


def fetch(root):
    """Setup's last step: the pack applied again on every run, since earlier steps that re-ran
    rewrote their files. Any failure keeps the player's own extraction (logged, not fatal)."""
    root = Path(root)
    if not CONFIG.is_file():
        print("hosted data: none configured"); return
    cfg = json.loads(CONFIG.read_text(encoding="utf-8"))
    pack = ensure_pack(root)
    if pack is None:
        return
    n = apply(pack, root)
    (root / STATE).write_text(json.dumps({"sha256": cfg["sha256"], "btd6": cfg.get("btd6"), "files": n}), encoding="utf-8")
    print(f"hosted data: {n} files from {cfg['name']} (BTD6 {cfg.get('btd6')})")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "build":
        build(sys.argv[2], sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else None)
    elif cmd == "apply":
        print(apply(sys.argv[2], sys.argv[3]), "files")
    elif cmd == "check-install":
        stale = install_current(sys.argv[2])
        if stale:
            sys.exit("the installed RustTD6 isn't up to date with these tools (steps " + ", ".join(stale)
                     + "): update it (open RustTD6 or run its setup), then publish again")
    elif cmd == "tools":
        print(tools_fingerprint())
    elif cmd == "fetch":
        fetch(sys.argv[2])
    else:
        sys.exit(__doc__)
