"""Import mods made with BTD6's own Mod Editor (58.0's Creator Hub) as RustTD6 content mods.

    python -I tools/assets/official_mods.py import <local_extracted> [--mods <dir>] [--source <dir or file> ...]
    python -I tools/assets/official_mods.py show <file>

What the game stores (docs/dev/OFFICIAL_MODS.md has the details and where each fact comes from):
a mod is a ModPackageModel, JSON written by Newtonsoft with C# member names ("manifest", "patches",
"modifiers" by JsonProperty; enums as names), saved through NK's StorageManager under the persistent
data folder: the player's own drafts in PlayerCreations_<player id>/<creation id> (each a
ModPackageCreatorModel, {"modPackage": ...}), mods added from the Content Browser in
Mods/ContentData/<id> (ModContentModel, {"modPackage": ...}). Storage files may be DGDATA-encoded
(CreatorUtils.Encode/Decode). A package's patches name a model node by its ModelGuid; the shipped
guids are game_model/sim_guids.bytes beside sim_model.bytes (node k = the k-th Model record of the
model file).

How it imports: every operation the importer can reproduce exactly (Set / Inc / Mul of a number or
bool field of a shipped model, addressed by guid and a dotted member path) is applied to a copy of
the decoded game model, build_game_data.py compiles it like game.json, and the difference to the
unmodded compile becomes the content `set` edits of mods/btd6-<id>/mod.json. Anything else (added,
removed or retyped behaviours, modifier rules, seeds, logic, derived fields) is not guessed at: that
mod is left out and the report says why. Generated folders carry .btd6_official.json (source path,
source hash, data key); a source that no longer exists removes its folder. Output stays local: it
holds values from the game's data.
"""
import hashlib
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))

# PatchOpKind (Assets.Scripts.Unity.GameEditor.Modding), serialized by name (TolerantEnumConverter).
OP_KINDS = {"Unknown": -1, "Set": 0, "Add": 1, "Remove": 2, "Inc": 3, "Mul": 4, "Transform": 5, "Retype": 6, "Logic": 7}
EXACT_OPS = {"Set", "Inc", "Mul"}
# Roots a RustTD6 content `set` may address (renderer/src/mod_content.rs, Edit::Set validate).
SET_ROOTS = {"towers", "tower_tiers", "bloons", "modes", "start", "rounds", "round_sets", "freeplay"}
MAX_MANIFEST = 64 * 1024
MARKER = ".btd6_official.json"
REPORT = ".btd6_official_import.json"
# ModPolicy's entity identity fields and its type stamp: never patched by a leaf write here.
IDENTITY = {"$type", "id", "baseId", "type", "name", "_name"}


# ---- storage encoding ------------------------------------------------------------------------

def _sar(x):
    """int32 >> 1 (arithmetic) on a uint32 value."""
    return (x >> 1) | (x & 0x80000000)


def crc(data):
    """NinjaKiwi.LiNK.Utils.TheRealStephenCypher.GetHexCrc: a reflected 0xEDB88320 CRC from 0 with
    no final xor whose inner shifts are arithmetic (int), as lower-case hex padded to 8."""
    poly, c = 0xEDB88320, 0
    for b in data:
        u = (c & 0xFF) ^ b
        u = (u >> 1) ^ (poly if u & 1 else 0)
        for _ in range(6):
            u = (poly if u & 1 else 0) ^ _sar(u)
        c = (_sar(u) ^ (poly if u & 1 else 0) ^ (c >> 8)) & 0xFFFFFFFF
    return format(c, "x").rjust(8, "0")


def encode_dgdata(text):
    """CreatorUtils.Encode: "DGDATA" + crc(utf8) then each byte + 21 + (i % 6)."""
    body = text.encode("utf-8")
    return ("DGDATA" + crc(body)).encode("ascii") + bytes((b + 21 + i % 6) & 0xFF for i, b in enumerate(body))


def decode_dgdata(data):
    """CreatorUtils.Decode; raises ValueError on a bad header or CRC."""
    if data[:6] != b"DGDATA":
        raise ValueError('invalid input - header is not "DGDATA"')
    body = bytes((b - 21 - i % 6) & 0xFF for i, b in enumerate(data[14:]))
    expected = data[6:14].decode("ascii", "replace")
    if crc(body) != expected:
        raise ValueError(f"bad CRC - expected {expected}")
    return body.decode("utf-8")


def read_package(raw):
    """A ModPackageModel dict from a storage file: plain or DGDATA JSON of the package itself or of
    a wrapper holding it as "modPackage" (ModPackageCreatorModel, ModContentModel)."""
    text = decode_dgdata(raw) if raw[:6] == b"DGDATA" else raw.decode("utf-8-sig")
    obj = json.loads(text)
    for _ in range(3):
        if isinstance(obj, dict) and isinstance(obj.get("modPackage"), dict):
            obj = obj["modPackage"]
    if not isinstance(obj, dict) or not isinstance(obj.get("manifest"), dict):
        raise ValueError("not a BTD6 mod package (no manifest)")
    return obj


def op_name(v):
    if isinstance(v, str):
        return next((k for k in OP_KINDS if k.lower() == v.lower()), "Unknown")
    return next((k for k, n in OP_KINDS.items() if n == v), "Unknown")


def operations(pkg):
    """(bundle, patch set, operation) for every patch operation."""
    for bundle in pkg.get("patches") or []:
        for ps in (bundle or {}).get("targets") or []:
            for op in (ps or {}).get("operations") or []:
                yield bundle, ps, op


def check(pkg):
    """Reasons this package can't be applied exactly (empty: it can)."""
    why = []
    for bundle in pkg.get("modifiers") or []:
        if bundle and bundle.get("enabled", True) is not False and any(
                r and r.get("enabled", True) is not False for r in bundle.get("rules") or []):
            why.append(f"modifier rules ({bundle.get('name') or bundle.get('rootId') or 'unnamed'}) aren't supported yet")
    for _, ps, op in operations(pkg):
        kind = op_name(op.get("op", "Set"))
        sel = ps.get("selector") or {}
        if kind not in EXACT_OPS:
            why.append(f"{kind} operations aren't supported yet")
        elif op.get("segments"):
            why.append(f"operation {op.get('id') or op.get('path')}: list-element steps aren't supported yet")
        elif not sel.get("guid"):
            why.append(f"operation {op.get('id') or op.get('path')}: its target has no guid")
        elif not isinstance(op.get("path"), str) or not op["path"]:
            why.append("an operation has no path")
        elif isinstance(op.get("value"), bool) and kind != "Set":
            why.append(f"{kind} of a true/false value")
        elif not isinstance(op.get("value"), (int, float)) or (isinstance(op.get("value"), float) and not math.isfinite(op["value"]) and kind != "Set"):
            why.append(f"operation {op.get('path')}: only number and true/false values are supported yet")
    return sorted(set(why))


# ---- the decoded model ---------------------------------------------------------------------------

def guid_strings(data):
    """game_model/sim_guids.bytes (ShippedGuids): 16-byte hash, int32 count, count 16-byte guids,
    count int32 links, then the outside guids. A guid's text is its two little-endian uint64 halves
    as 16 lower-case hex digits each (ModelGuid.ToString / TryParse)."""
    n = struct.unpack_from("<i", data, 16)[0]
    if n < 0 or 20 + 20 * n > len(data):
        raise ValueError("sim_guids.bytes is truncated")
    out = []
    for k in range(n):
        a, b = struct.unpack_from("<QQ", data, 20 + 16 * k)
        out.append(f"{a:016x}{b:016x}")
    return out


class Model:
    """The decoded game model (decoded/named/objects.jsonl + values.json) with its node guids."""

    def __init__(self, objs, values, model_types, guids):
        self.objs, self.values = objs, values
        nodes = [i for i in sorted(objs) if objs[i].get("type") in model_types]
        if len(nodes) != len(guids):
            raise ValueError(f"the guid table names {len(guids)} nodes and the decoded model has {len(nodes)} "
                             "Models: they are from different BTD6 versions (rerun setup)")
        self.by_guid = {g: i for g, i in zip(guids, nodes) if int(g, 16)}
        self.fields = {}  # decoded type name -> declared field names (with ancestors)

    @staticmethod
    def model_type_names(types_jsonl):
        """Decoded type names (short, or the underscored full name when the short one is shared)
        of every Assets.Scripts.Models.Model subclass, plus their declared fields."""
        ext, props = {}, {}
        with open(types_jsonl, encoding="utf-8") as f:
            for line in f:
                t = json.loads(line)
                ext[t["name"]] = (t.get("extends") or "").split("<")[0]
                props[t["name"]] = [p["name"] for p in t.get("props", [])]

        def chain(n):
            seen = []
            while n and n in ext and len(seen) < 64:
                seen.append(n)
                n = ext[n]
            return seen
        names, fields, chains = set(), {}, {}
        for full in ext:
            c = chain(full)
            if "Assets.Scripts.Models.Model" not in c:
                continue
            fs = {f for t in c for f in props.get(t, [])}
            for alias in (full.split(".")[-1].split("/")[-1], re.sub(r"[./]", "_", full)):
                names.add(alias)
                fields.setdefault(alias, set()).update(fs)
                chains.setdefault(alias, set()).update(c)
        return names, fields, chains


def property_setters(methods_jsonl, wanted):
    """Type full name -> property names with a setter (methods-all.jsonl: set_<Name>), for the
    types in `wanted`."""
    out = {}
    with open(methods_jsonl, encoding="utf-8") as f:
        for line in f:
            if '"set_' not in line:
                continue
            m = json.loads(line)
            if m.get("type") in wanted and m.get("name", "").startswith("set_"):
                out.setdefault(m["type"], set()).add(m["name"][4:])
    return out


def _step(model, rec, member):
    """One dotted step from a record: a field, or (on an array record value) an element."""
    if rec is None:
        return None
    if isinstance(rec, dict) and rec.get("_container") == "array":
        if not member.isdigit() or int(member) >= len(rec.get("items") or []):
            return None
        return _resolve(model, rec["items"][int(member)])
    f = rec.get("f") if isinstance(rec, dict) else None
    if not isinstance(f, dict) or member not in f:
        return None
    return _resolve(model, f[member])


def _resolve(model, v):
    if isinstance(v, dict) and "$ref" in v:
        r = v["$ref"]
        if r in model.objs:
            return model.objs[r]
        return model.values.get(r)
    if isinstance(v, int) and not isinstance(v, bool) and v in model.objs:
        return model.objs[v]
    return None


def _convert(old, new):
    """PackageApplier.ConvertValue to the field's type (the decoded value's): float32 or integer
    (Convert.ChangeType, round half to even), NaN / infinity -> 0 (SanitizeFloat)."""
    if isinstance(old, bool):
        return bool(new)
    if isinstance(old, int):
        if not math.isfinite(new) or abs(new) > 2 ** 63:
            raise ValueError("value out of range")
        return int(round(new))
    try:
        v = struct.unpack("<f", struct.pack("<f", float(new)))[0]
    except OverflowError:
        v = math.inf
    return 0.0 if not math.isfinite(v) else v


def apply(pkg, model, model_fields=None, undo=None, setters=None):
    """Applies the package's patch operations (in order) to `model`; returns failures. Each write
    appends (field dict, name, old value) to `undo`. model_fields / setters: decoded type name ->
    declared field names / property names with a setter (None: not checked)."""
    failed = []
    for _, ps, op in operations(pkg):
        kind = op_name(op.get("op", "Set"))
        node = model.by_guid.get((ps.get("selector") or {}).get("guid", "").lower())
        where = f"{op.get('path')} on {ps.get('type') or 'node'} {(ps.get('selector') or {}).get('guid')}"
        if node is None:
            failed.append(f"{where}: no shipped node has that guid")
            continue
        parts = op["path"].split(".")
        rec = model.objs[node]
        for p in parts[:-1]:
            rec = _step(model, rec, p)
        leaf = parts[-1]
        f = rec.get("f") if isinstance(rec, dict) else None
        if not isinstance(f, dict) or leaf not in f or leaf in IDENTITY:
            failed.append(f"{where}: no such field")
            continue
        old = f[leaf]
        t = rec.get("type", "")
        declared = (model_fields or {}).get(t)
        props = (setters or {}).get(t, set())
        # After a write the game's DerivedFields.Refresh reassigns the value through a property
        # named like the field (OrdinalIgnoreCase, another spelling): its setter may compute more
        # fields; and it recomputes emission slices. Neither is ported: such ops are refused.
        if "Emission" in t or (declared is not None and leaf not in declared) or any(
                p != leaf and p.lower() == leaf.lower() for p in props):
            failed.append(f"{where}: the field has derived values (not supported yet)")
            continue
        if not isinstance(old, (int, float)) or (isinstance(old, bool) and kind != "Set"):
            failed.append(f"{where}: not a number or true/false field")
            continue
        value = op["value"]
        if kind == "Set":
            new = value
        elif kind == "Inc":
            new = float(old) + float(value)
        else:
            new = float(old) * float(value)
        try:
            converted = _convert(old, new if not isinstance(old, bool) else bool(new))
            if undo is not None:
                undo.append((f, leaf, old))
            f[leaf] = converted
            # DerivedFields.Refresh: a model's radius keeps RadiusSquared = radius * radius (float).
            sq = "<RadiusSquared>k__BackingField"
            if leaf == "radius" and sq in f:
                if undo is not None:
                    undo.append((f, sq, f[sq]))
                f[sq] = _convert(0.0, float(converted) * float(converted))
        except ValueError as e:
            failed.append(f"{where}: {e}")
    return failed


# ---- compile and diff ----------------------------------------------------------------------------

def diff(base, new, path=""):
    """JSON-pointer (path, value) edits turning `base` into `new`, at the deepest level where both
    are objects with the same keys (lists are compared whole unless the same length)."""
    if isinstance(base, dict) and isinstance(new, dict) and base.keys() == new.keys():
        out = []
        for k in base:
            out += diff(base[k], new[k], f"{path}/{str(k).replace('~', '~0').replace('/', '~1')}")
        return out
    if isinstance(base, list) and isinstance(new, list) and len(base) == len(new):
        out = []
        for i, (a, b) in enumerate(zip(base, new)):
            out += diff(a, b, f"{path}/{i}")
        return out
    if type(base) is type(new) and base == new:
        return []
    return [(path, new)]


def shop_synced(game, path):
    """A shop entry's cost / icon that content compilation copies from its tower anyway
    (mod_content.rs compile)."""
    p = path.split("/")
    if len(p) != 4 or p[1] != "shop" or p[3] not in ("cost", "icon") or not p[2].isdigit():
        return False
    item = game["shop"][int(p[2])]
    tower = game.get("towers", {}).get(item.get("id"))
    return tower is not None and tower.get(p[3]) == item.get(p[3])


def slug(text):
    s = re.sub(r"[^a-z0-9._-]+", "-", str(text).lower()).strip("-._")
    return ("btd6-" + s)[:64].rstrip("-._") or "btd6-mod"


def manifest_for(pkg, sets):
    m = pkg.get("manifest") or {}
    name = (m.get("name") or "BTD6 mod").strip()[:60] or "BTD6 mod"
    desc = (m.get("description") or "").strip()
    note = "Made with BTD6's Mod Editor; imported by RustTD6."
    return {"api_version": 1, "id": slug(m.get("id") or name), "name": name,
            "version": (str(m.get("version") or "1"))[:32], "description": (desc + "\n\n" + note if desc else note)[:1024],
            "author": "BTD6 Mod Editor", "content": [{"op": "set", "path": p, "value": v} for p, v in sets]}


def build_json(root, decoded, name):
    """build_game_data.py on a decoded set -> the compiled game data (dict)."""
    with open(os.path.join(root, "game_model", "sim_model.bytes"), "rb") as f:
        f.seek(-4, os.SEEK_END)
        root_idx = struct.unpack("<i", f.read(4))[0]
    env = dict(os.environ, RRBTD6_DECODED=decoded, RRBTD6_GAME_JSON=name)
    subprocess.run([sys.executable, "-I", os.path.join(HERE, "build_game_data.py"), root, "tutorial", str(root_idx)],
                   check=True, env=env, stdout=subprocess.DEVNULL)
    path = os.path.join(root, "game", name)
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    finally:
        os.remove(path)


def data_key(root):
    """Changes when the decoded model, the guid table or this importer changes."""
    h = hashlib.sha256()
    for p in ("decoded/named/objects.jsonl", "decoded/values.json", "game_model/sim_guids.bytes"):
        st = os.stat(os.path.join(root, p))
        h.update(f"{p}:{st.st_size}:{int(st.st_mtime)};".encode())
    with open(os.path.abspath(__file__), "rb") as f:
        h.update(f.read())
    return h.hexdigest()[:24]


def default_sources():
    """The game's persistent data folder (BTD6_SAVE_DIR overrides): drafts and added mods."""
    base = os.environ.get("BTD6_SAVE_DIR") or os.path.join(os.path.expanduser("~"), "AppData", "LocalLow", "Ninja Kiwi", "BloonsTD6")
    out = []
    if os.path.isdir(base):
        out += [os.path.join(base, d) for d in sorted(os.listdir(base)) if d.startswith("PlayerCreations_")]
        out.append(os.path.join(base, "Mods", "ContentData"))
    return [d for d in out if os.path.isdir(d)]


def source_files(sources):
    for s in sources:
        if os.path.isfile(s):
            yield s
        elif os.path.isdir(s):
            for n in sorted(os.listdir(s)):
                p = os.path.join(s, n)
                if os.path.isfile(p) and not n.endswith((".bak", ".tmp")):
                    yield p


class Importer:
    def __init__(self, root, mods_dir, build=build_json):
        self.root, self.mods, self.build = root, mods_dir, build
        self._model = self._base = None

    def model(self):
        if self._model is None:
            dec = os.path.join(self.root, "decoded")
            objs = {}
            with open(os.path.join(dec, "named", "objects.jsonl"), encoding="utf-8") as f:
                for line in f:
                    r = json.loads(line)
                    objs[r["i"]] = r
            with open(os.path.join(dec, "values.json"), encoding="utf-8") as f:
                values = {int(k): v for k, v in json.load(f).items()}
            # The dumps setup wrote beside this data (<install>/research/dumps), else the repo's.
            dumps = os.path.join(os.path.dirname(os.path.abspath(self.root)), "research", "dumps")
            if not os.path.exists(os.path.join(dumps, "types.jsonl")):
                dumps = os.path.join(REPO, "research", "dumps")
            names, self.fields, chains = Model.model_type_names(os.path.join(dumps, "types.jsonl"))
            by_type = property_setters(os.path.join(dumps, "methods-all.jsonl"), {t for c in chains.values() for t in c})
            self.setters = {a: {p for t in c for p in by_type.get(t, ())} for a, c in chains.items()}
            with open(os.path.join(self.root, "game_model", "sim_guids.bytes"), "rb") as f:
                guids = guid_strings(f.read())
            self._model = Model(objs, values, names, guids)
        return self._model

    def compile(self, model):
        """Compiled game data of `model` (its decoded set written to a temporary folder)."""
        tmp = tempfile.mkdtemp(prefix="official_mod_", dir=self.root)
        try:
            os.makedirs(os.path.join(tmp, "named"))
            with open(os.path.join(tmp, "named", "objects.jsonl"), "w", encoding="utf-8") as f:
                for i in sorted(model.objs):
                    f.write(json.dumps(model.objs[i]) + "\n")
            shutil.copyfile(os.path.join(self.root, "decoded", "values.json"), os.path.join(tmp, "values.json"))
            return self.build(self.root, tmp, os.path.basename(tmp) + ".json")
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def convert(self, pkg):
        """(manifest, None) or (None, reasons)."""
        why = check(pkg)
        if why:
            return None, why
        model = self.model()
        if self._base is None:
            self._base = self.compile(model)
        # Written in place and put back afterwards (undo log), so one decoded set serves every mod.
        undo = []
        try:
            failed = apply(pkg, model, self.fields, undo, self.setters)
            if failed:
                return None, failed
            modded = self.compile(model)
        finally:
            for f, leaf, old in reversed(undo):
                f[leaf] = old
        sets = [(p, v) for p, v in diff(self._base, modded) if not shop_synced(modded, p)]
        bad = sorted({p.split("/")[1] for p, _ in sets if p.split("/")[1] not in SET_ROOTS})
        if bad:
            return None, [f"changes {', '.join(bad)}, which RustTD6 content mods can't set yet"]
        if not sets:
            return None, ["changes nothing RustTD6's game data holds"]
        m = manifest_for(pkg, sets)
        if len(json.dumps(m, indent=1).encode()) > MAX_MANIFEST:
            return None, ["too many changes for one RustTD6 mod (64 KiB)"]
        return m, None

    def run(self, sources):
        os.makedirs(self.mods, exist_ok=True)
        key = data_key(self.root)
        report, seen = {"imported": [], "skipped": []}, set()
        # Packages left out last time, unchanged since (same file, same data): not converted again.
        try:
            with open(os.path.join(self.mods, REPORT), encoding="utf-8") as f:
                before = {(s.get("source"), s.get("sha256"), s.get("data")): s for s in json.load(f).get("skipped", [])}
        except (OSError, ValueError, AttributeError):
            before = {}
        for path in source_files(sources):
            with open(path, "rb") as f:
                raw = f.read()
            digest = hashlib.sha256(raw).hexdigest()
            try:
                pkg = read_package(raw)
            except (ValueError, UnicodeDecodeError) as e:
                report["skipped"].append({"source": path, "why": [str(e)]})
                continue
            mid = slug((pkg["manifest"].get("id") or pkg["manifest"].get("name") or os.path.basename(path)))
            if mid in seen:  # (two sources with one package id: a draft and its published copy)
                mid = slug(f"{mid[5:]}-{hashlib.sha256(path.encode()).hexdigest()[:8]}")
            folder = os.path.join(self.mods, mid)
            seen.add(mid)
            stamp = {"source": path, "sha256": digest, "data": key}
            try:
                with open(os.path.join(folder, MARKER), encoding="utf-8") as f:
                    same = json.load(f) == stamp
                if same:
                    report["imported"].append({"id": mid, "source": path, "unchanged": True})
                    continue
            except (OSError, ValueError):
                pass
            if os.path.isdir(folder) and not os.path.exists(os.path.join(folder, MARKER)):
                report["skipped"].append({"source": path, "why": [f"mods/{mid} exists and isn't an imported BTD6 mod"]})
                continue
            known = before.get((path, digest, key))
            m, why = (None, known["why"]) if known else self.convert(pkg)
            if m is None:
                if os.path.exists(os.path.join(folder, MARKER)):
                    shutil.rmtree(folder, ignore_errors=True)
                report["skipped"].append({"source": path, "name": pkg["manifest"].get("name"), "why": why,
                                          "sha256": digest, "data": key})
                continue
            m["id"] = mid
            os.makedirs(folder, exist_ok=True)
            with open(os.path.join(folder, "mod.json"), "w", encoding="utf-8") as f:
                json.dump(m, f, indent=1)
            with open(os.path.join(folder, MARKER), "w", encoding="utf-8") as f:
                json.dump(stamp, f)
            report["imported"].append({"id": mid, "source": path, "edits": len(m["content"])})
        # A source that is gone takes its generated folder with it.
        for d in os.listdir(self.mods):
            if d not in seen and os.path.exists(os.path.join(self.mods, d, MARKER)):
                shutil.rmtree(os.path.join(self.mods, d), ignore_errors=True)
        with open(os.path.join(self.mods, REPORT), "w", encoding="utf-8") as f:
            json.dump(report, f, indent=1)
        return report


def main():
    if len(sys.argv) >= 3 and sys.argv[1] == "show":
        with open(sys.argv[2], "rb") as f:
            pkg = read_package(f.read())
        print(json.dumps(pkg["manifest"], indent=1))
        print("operations:", sum(1 for _ in operations(pkg)), "modifier bundles:", len(pkg.get("modifiers") or []))
        print("\n".join(check(pkg)) or "importable (if its guids match this game data)")
        return
    if len(sys.argv) < 3 or sys.argv[1] != "import":
        raise SystemExit(__doc__)
    root = sys.argv[2]
    args = sys.argv[3:]
    mods = args[args.index("--mods") + 1] if "--mods" in args else os.path.join(os.path.dirname(os.path.abspath(root)), "mods")
    sources = [args[i + 1] for i, a in enumerate(args) if a == "--source"] or default_sources()
    if not os.path.exists(os.path.join(root, "game_model", "sim_guids.bytes")):
        raise SystemExit("No game_model/sim_guids.bytes: the game data is older than BTD6 58.0 (rerun setup)")
    report = Importer(root, mods).run(sources)
    print(f"{len(report['imported'])} imported, {len(report['skipped'])} skipped")


if __name__ == "__main__":
    main()
