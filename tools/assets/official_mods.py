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
unmodded compile becomes the content `set` edits of mods/btd6-<id>/mod.json. Modifier rules of the
Values pass (Set / Inc / Mul across the entities a rule's filters match, or the nodes inside them its
segments reach through the guid index, folded, clamped and written as ModifierApplier does, with the
derived-field refresh) run after the patches. Anything else (added, removed or retyped behaviours,
structural / logic rules, seeds, property setters not ported, fields the decoded data only guessed
the name of) is not guessed at: that mod is left out and the report says why. Generated folders carry .btd6_official.json (source path,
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
    why = rule_reasons(pkg)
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


def guid_links(data):
    """The link of every node of game_model/sim_guids.bytes as guid text ('' for none):
    ShippedGuids.LinkAt: link k > 0 is node k's guid (node numbers count from 1 in record order),
    k < 0 the outside guid ~k. A link names the node this one was copied from (an upgrade's copy of
    its parent tower's attack, weapon, projectile...); InheritedGuidIndex follows them."""
    guids = guid_strings(data)
    n = len(guids)
    links = struct.unpack_from(f"<{n}i", data, 20 + 16 * n)
    outside = []
    if len(data) >= 24 + 20 * n:
        m = struct.unpack_from("<i", data, 20 + 20 * n)[0]
        for k in range(max(0, m)):
            if 24 + 20 * n + 16 * (k + 1) <= len(data):
                a, b = struct.unpack_from("<QQ", data, 24 + 20 * n + 16 * k)
                outside.append(f"{a:016x}{b:016x}")
    out = []
    for link in links:
        if 0 < link <= n:
            g = guids[link - 1]
        elif link < 0 and ~link < len(outside):
            g = outside[~link]
        else:
            g = ""
        out.append(g if g and int(g, 16) else "")
    return out


class Model:
    """The decoded game model (decoded/named/objects.jsonl + values.json) with its node guids."""

    def __init__(self, objs, values, model_types, guids, links=None):
        self.objs, self.values = objs, values
        nodes = [i for i in sorted(objs) if objs[i].get("type") in model_types]
        if len(nodes) != len(guids):
            raise ValueError(f"the guid table names {len(guids)} nodes and the decoded model has {len(nodes)} "
                             "Models: they are from different BTD6 versions (rerun setup)")
        self.by_guid = {g: i for g, i in zip(guids, nodes) if int(g, 16)}
        self.guid_of = {i: g for g, i in self.by_guid.items()}
        # NodeGuids.LinkOf: node -> the guid it links to ('' or missing: none).
        self.link_of = {i: link for i, link in zip(nodes, links or ()) if link}
        self.root = nodes[0] if nodes else None  # node 0: the GameModel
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

    @staticmethod
    def field_info(types_jsonl):
        """Decoded type name -> {field: (declaring type full name, field type)}, the most derived
        declaration of each field (ModifierPolicy keys a field by its declaring type)."""
        ext, props = {}, {}
        with open(types_jsonl, encoding="utf-8") as f:
            for line in f:
                t = json.loads(line)
                ext[t["name"]] = (t.get("extends") or "").split("<")[0]
                props[t["name"]] = [(p["name"], p.get("type")) for p in t.get("props", [])]
        out = {}
        for full in ext:
            n, c = full, []
            while n and n in ext and len(c) < 64:
                c.append(n)
                n = ext[n]
            if "Assets.Scripts.Models.Model" not in c:
                continue
            info = {}
            for t in reversed(c):
                for name, typ in props.get(t, []):
                    info[name] = (t, typ)
            for alias in (full.split(".")[-1].split("/")[-1], re.sub(r"[./]", "_", full)):
                out.setdefault(alias, {}).update(info)
        return out


def property_setters(methods_jsonl, wanted, prefix="set_"):
    """Type full name -> property names with a setter (methods-all.jsonl: set_<Name>; prefix
    "get_": with a getter), for the types in `wanted`."""
    out = {}
    with open(methods_jsonl, encoding="utf-8") as f:
        for line in f:
            if '"' + prefix not in line:
                continue
            m = json.loads(line)
            if m.get("type") in wanted and m.get("name", "").startswith(prefix):
                out.setdefault(m["type"], set()).add(m["name"][4:])
    return out


def stored_fields(dumps):
    """Type full name -> the decoded field names the model loader stores at a known offset
    (setter_schemas.json: Set_v_<Type>_Fields stores, named through field_offsets.json, as
    tools/sim_model/name_records.py names them). Values the loader stores through reflection get a
    guessed name in the decoded data (ArcEmissionModel's Count reads as "SliceSize"): a write
    there could land on the wrong field. None when the dumps aren't there."""
    try:
        with open(os.path.join(dumps, "setter_schemas.json"), encoding="utf-8") as f:
            schemas = json.load(f)
        with open(os.path.join(dumps, "field_offsets.json"), encoding="utf-8") as f:
            offsets = json.load(f)
    except (OSError, ValueError):
        return None
    by_short = {}
    for full in offsets:
        by_short.setdefault(full.replace("/", ".").split(".")[-1], []).append(full)
        by_short.setdefault(full.replace(".", "_").replace("/", "_"), []).append(full)
    parent, ptypes = {}, {}
    with open(os.path.join(dumps, "types.jsonl"), encoding="utf-8") as f:
        for line in f:
            t = json.loads(line)
            parent[t["name"]] = (t.get("extends") or "").split("<")[0]
            ptypes[t["name"]] = {p["name"]: p.get("type") for p in t.get("props", [])}

    def flat(ops, cond=False):
        """(read kind, store, inside a branch) in read order (Set_v_* own reads, bases apart)."""
        for op in ops or ():
            if not isinstance(op, dict) or "base" in op:
                continue
            if "store" in op:
                yield op.get("op"), op["store"], cond
            for k, v in op.items():
                if isinstance(v, list):
                    yield from flat(v, cond or k.startswith("if_"))

    def is_int(x):
        return isinstance(x, int) and not isinstance(x, bool)

    def fits(kind, typ):
        if kind == "f32":
            return typ == "float"
        if kind == "bool":
            return typ == "bool"
        if kind == "i32":
            return typ not in ("float", "bool", "double", "string", "long", None)
        return False
    out = {}
    for key, sch in schemas.items():
        if not (key.startswith("Set_v_") and key.endswith("_Fields")) or not isinstance(sch, dict):
            continue
        c = by_short.get(key[6:-7], [])
        full = ([x for x in c if ".Models." in x or ".Data." in x] or c or [None])[0]
        if full is None:
            continue
        by_off, cur, seen = {}, full, set()
        while cur and cur not in seen:  # the type's own fields and its bases' (name_records.fields_of)
            seen.add(cur)
            for n, o in offsets.get(cur, []):
                if o is not None and o >= 16:
                    by_off.setdefault(o, n)
            cur = parent.get(cur)
        own = [(n, o) for n, o in offsets.get(full, []) if o is not None and o >= 16]
        by_off.update({o: n for n, o in own})
        reads = list(flat(sch.get("ops")))
        names = out.setdefault(full, set())
        names.update(by_off[s] for _, s, _ in reads if is_int(s) and s in by_off)
        # Reflection stores: name_records gives each the first unused field between the
        # neighbouring known stores (*Frames fields last), in read order. A window (bounds from
        # the stores outside branches) is sure when its reads and its fields pair off one to one,
        # each read of its field's type, none in a branch (TravelStraitModel: speed, lifespan).
        # ArcEmissionModel's one int read between SliceSize and Count is not.
        windows = {}
        for k, (kind, s, cond) in enumerate(reads):
            if is_int(s):
                continue
            lo = max([x for _, x, c in reads[:k] if is_int(x) and not c] or [0])
            hi = min([x for _, x, c in reads[k + 1:] if is_int(x) and not c] or [1 << 30])
            windows.setdefault((lo, hi), []).append((kind, cond))
        for (lo, hi), rs in windows.items():
            cands = [n for n, o in own if lo < o < hi and not n.endswith("Frames")]
            if len(cands) == len(rs) and not any(c for _, c in rs) and all(
                    fits(kind, ptypes.get(full, {}).get(n)) for (kind, _), n in zip(rs, cands)):
                names.update(cands)
    return out


def _stored(stored, rec, key):
    """The decoded `key` of `rec` holds that field (not a guessed reflection store)."""
    if stored is None:
        return True
    names = stored.get(rec.get("type"))
    return names is not None and key in names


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


def apply(pkg, model, model_fields=None, undo=None, setters=None, protected=None, chains=None, info=None,
          stored=None):
    """Applies the package's patch operations (in order) to `model`; returns failures. Each write
    appends (field dict, name, old value) to `undo`. model_fields / setters: decoded type name ->
    declared field names / property names with a setter (None: not checked). `protected` collects
    (node, field) of every Set / Inc / Mul whose patch set anchors on an entity (ProtectedFields:
    the package's modifier rules leave those alone); `chains` (type -> ancestor full names) tells
    entities apart; `info` (type -> field -> (declaring type, type)) finds derived fields; `stored`
    (decoded type -> reliably named fields, None: unchecked) guards against guessed names."""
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
        if not _stored(stored, rec, leaf):
            failed.append(f"{where}: the decoded data doesn't name that field for sure")
            continue
        old = f[leaf]
        t = rec.get("type", "")
        declared = (model_fields or {}).get(t)
        props = (setters or {}).get(t, set())
        # After a write the game's DerivedFields.Refresh reassigns the value through a property
        # named like the field and recomputes emission slices / RadiusSquared (refresh below);
        # setters that aren't ported are refused.
        why = derived_refusal(t, leaf, props, info)
        if why or (declared is not None and leaf not in declared):
            failed.append(f"{where}: {why or 'the field has derived values (not supported yet)'}")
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
            if protected is not None and entity_kind_of(model.objs[node], chains) is not None:
                protected.add((rec.get("i"), leaf))
            refresh(rec, leaf, chains, info, undo, stored)  # DerivedFields.Refresh
        except (ValueError, Unsupported) as e:
            failed.append(f"{where}: {e}")
    return failed


# ---- modifier rules ------------------------------------------------------------------------------
#
# Everything below follows the 58.0 GameAssembly (docs/dev/OFFICIAL_MODS.md, "Modifier rules"):
# RuntimeModService.ApplyModifiers -> ModifierApplier.ApplyAll -> per bundle ApplySteps -> PassSteps
# (rules in InApplyOrder) -> CollectRule -> ModifierResolver.Resolve -> AddToBuckets -> FinishPass ->
# ApplyBuckets (ResolveNodeValue = FoldValues per author-rank group, ModifierPolicy.ClampToPolicy,
# NumericFieldWriter.Coerce, DerivedFields.Assign).

class Unsupported(Exception):
    """A rule uses something the import can't reproduce exactly (the package is left out)."""


# ModifierResolver.Kinds, in order (KindOf takes the first kind that claims a model): name, the
# GameModel arrays its entities come from (EntityRoots.From; Power joins powers and powersPro,
# dropping repeats) and the model type the kind is typed to (EntityKind<T>.Typed / Claims).
KINDS = [
    ("Tower", ("towers",), "Assets.Scripts.Models.Towers.TowerModel"),
    ("Bloon", ("bloons",), "Assets.Scripts.Models.Bloons.BloonModel"),
    ("Upgrade", ("upgrades",), "Assets.Scripts.Models.Towers.Upgrades.UpgradeModel"),
    ("Power", ("powers", "powersPro"), "Assets.Scripts.Models.Powers.PowerModel"),
    ("Knowledge", ("allKnowledge",), "Assets.Scripts.Models.Knowledge.KnowledgeModel"),
]
# The filter keys each kind reads (TowerFilterEvaluator / BloonFilterEvaluator / NamedEntityFilter
# .cctor); any other key makes the filter match nothing (FilterParseUtil.MatchNothingIfUnknown).
TOWER_KEYS = ("ids", "sets", "guid", "guids", "minTier", "maxTier", "minTiers", "exactTierAtPath",
              "tierAtPathAtLeast", "crosspathTiers", "includeParagon", "tiersIn")
BLOON_KEYS = ("ids", "guid", "guids", "groups", "tags")
NAMED_KEYS = ("ids", "guid", "guids")
# TowerSetHelpers.FromString (ordinal); other names add nothing.
TOWER_SETS = {"Primary": 1, "Military": 2, "Magic": 4, "Support": 8, "Hero": 0x10, "Paragon": 0x20, "Items": 0x40}
# BloonFilterEvaluator.cctor: group name (OrdinalIgnoreCase) -> BloonModel flag.
BLOON_GROUPS = {"moab": "isMoab", "boss": "isBoss", "camo": "isCamo", "fortified": "isFortified", "regrow": "isGrow"}
# ModPolicy: fields no rule writes (IsFieldBlocked's global set, OrdinalIgnoreCase, and
# IsModifierFieldBlocked's own, Ordinal).
BLOCKED_ANY_CASE = {"modelguid", "_guid", "inheritedfromguid", "_inheritedfromguid", "_nodenumber"}
BLOCKED_RULE = {"name", "baseId"}
UNRANKED = -(2 ** 63)  # CascadeLineageRegistry.UnrankedAuthor (long.MinValue)
MODEL = "Assets.Scripts.Models.Model"


def _f32(x):
    try:
        return struct.unpack("<f", struct.pack("<f", x))[0]
    except OverflowError:
        return math.inf if x > 0 else -math.inf


# ModifierPolicy.cctor: (declaring type, field) -> (min, max) as float32 (None: open).
POLICY = {
    ("Assets.Scripts.Models.Towers.TowerModel", "cost"): (0.0, None),
    ("Assets.Scripts.Models.Towers.Upgrades.UpgradeModel", "cost"): (0.0, None),
    ("Assets.Scripts.Models.Towers.Projectiles.Behaviors.DamageModel", "damage"): (0.0, None),
    ("Assets.Scripts.Models.Towers.TowerModel", "tier"): (0.0, 20.0),
    ("Assets.Scripts.Models.Towers.TowerModel", "range"): (1.0, None),
    ("Assets.Scripts.Models.Towers.Behaviors.Attack.AttackModel", "range"): (1.0, None),
    ("Assets.Scripts.Models.Towers.Weapons.WeaponModel", "rate"): (_f32(0.01), None),
    ("Assets.Scripts.Models.Towers.Projectiles.ProjectileModel", "pierce"): (0.0, None),
    ("Assets.Scripts.Models.Towers.Projectiles.Behaviors.AgeModel", "lifespan"): (0.0, None),
    ("Assets.Scripts.Models.Bloons.BloonModel", "maxHealth"): (1.0, None),
    ("Assets.Scripts.Models.Bloons.BloonModel", "speed"): (_f32(0.1), None),
    ("Assets.Scripts.Models.Bloons.BloonModel", "radius"): (_f32(0.1), None),
    ("Assets.Scripts.Models.Bloons.BloonModel", "leakDamage"): (0.0, None),
    ("Assets.Scripts.Models.Bloons.BloonModel", "danger"): (0.0, None),
}
# NumericFieldWriter.IsNumeric / Coerce: float, int, double, long, short, byte (others: bool is
# written raw, anything else isn't a value a rule can fold).
NUMERIC = {"float", "int", "double", "long", "short", "byte"}
_INT_RANGE = {"int": (-2147483648.0, 2147483647.0), "short": (-32768.0, 32767.0), "byte": (0.0, 255.0)}
_WS = "\t\n\v\f\r "


def entity_kind_of(rec, chains):
    """ModifierResolver.KindOf: the first kind whose model type the record is (None: not an entity)."""
    if not chains or not isinstance(rec, dict):
        return None
    c = chains.get(rec.get("type"), ())
    return next((name for name, _, typ in KINDS if typ in c), None)


def kind_named(entity_type):
    """ModifierResolver.ResolveKind: by name, OrdinalIgnoreCase; null / empty means Tower."""
    name = entity_type or "Tower"
    if not isinstance(name, str):
        return None
    return next((k for k in KINDS if k[0].lower() == name.lower()), None)


def _text_of(v):
    """FilterParseUtil.TextOf: a JValue's IConvertible.ToString(InvariantCulture); None otherwise."""
    if v is None or isinstance(v, (list, dict)):
        return None
    if isinstance(v, bool):
        return "True" if v else "False"
    if isinstance(v, float):
        if v.is_integer() and abs(v) < 1e15:
            return str(int(v))
        raise Unsupported("a fractional number in a filter list")
    return str(v)


def _try_int(v):
    """FilterParseUtil.TryReadInt: Int32.TryParse(TextOf, NumberStyles.Integer, invariant)."""
    if isinstance(v, float) and not v.is_integer():
        return None
    try:
        t = _text_of(v)
    except Unsupported:
        return None
    if t is None:
        return None
    m = re.fullmatch(f"[{_WS}]*([+-]?[0-9]+)[{_WS}]*", t)
    if not m:
        return None
    n = int(m.group(1))
    return n if -2 ** 31 <= n < 2 ** 31 else None


def _string_list(filters, key):
    """FilterParseUtil.GetStringList: a non-empty string, or the non-empty texts of an array."""
    v = filters.get(key)
    if isinstance(v, str):
        return [v] if v else None
    if isinstance(v, list):
        out = [t for t in (_text_of(x) for x in v) if t]
        return out or None
    return None


def _int_list(filters, key):
    """FilterParseUtil.GetIntList: a non-empty array whose items all read as int."""
    v = filters.get(key)
    if not isinstance(v, list) or not v:
        return None
    out = [_try_int(x) for x in v]
    return None if any(x is None for x in out) else out


def _tier_vectors(filters, key):
    """FilterParseUtil.GetTierVectors: arrays of 3+ items read as 3 ints; others skipped."""
    v = filters.get(key)
    if not isinstance(v, list):
        return None
    out = []
    for item in v:
        if isinstance(item, list) and len(item) > 2:
            vec = [_try_int(x) for x in item[:3]]
            if all(x is not None for x in vec):
                out.append(vec)
    return out or None


def _parse_bool(text):
    """bool.TryParse: 'True' / 'False' ignoring case and surrounding white space."""
    return {"true": True, "false": False}.get(text.strip(_WS + "\0").lower())


def _guid_text(text, where):
    """ModGuidScope.GuidOf for a shipped node: 32 hex digits. Guids a mod made ('mod_...') name
    nodes the import never builds."""
    if not isinstance(text, str) or not re.fullmatch(r"[0-9a-fA-F]{32}", text):
        raise Unsupported(f"{where}: '{text}' isn't a shipped node guid")
    return text.lower()


def _operand(value):
    """NumericFieldWriter.TryToFloat: a JSON number as float32, anything else 0."""
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return _f32(float(value))
    return 0.0


def fold(base, ops):
    """ModifierApplier.FoldValues in float32: the last Set wins; else base * every Mul, then + every
    Inc (each in order). Other kinds (Transform, Unknown) change nothing."""
    sets = [o[1] for o in ops if o[0] == "Set"]
    if sets:
        return sets[-1]
    v = base
    for o in ops:
        if o[0] == "Mul":
            v = _f32(v * o[1])
    for o in ops:
        if o[0] == "Inc":
            v = _f32(v + o[1])
    return v


def _clamp_bound(b):
    return _f32(float(b)) if isinstance(b, (int, float)) and not isinstance(b, bool) else None


def clamp(v, lo, hi, policy):
    """ModifierPolicy.ClampToPolicy: NaN / infinity -> 0, the rule's clampMin / clampMax, then the
    field's policy constraint (NaN / infinity -> 0 again)."""
    if not math.isfinite(v):
        v = 0.0
    lo, hi = _clamp_bound(lo), _clamp_bound(hi)
    if lo is not None and v < lo:
        v = lo
    if hi is not None and hi < v:
        v = hi
    if not math.isfinite(v):
        v = 0.0
    if policy:
        if policy[0] is not None and v < policy[0]:
            v = policy[0]
        if policy[1] is not None and policy[1] < v:
            v = policy[1]
    return v


def coerce(v, typ):
    """NumericFieldWriter.Coerce: float as is; double widened; integers Math.Round (half to even)
    then clamped to the type's range."""
    if not math.isfinite(v):
        v = 0.0
    if typ in ("float", "double"):
        return float(v)
    r = float(round(v))  # Python's round(float) is half to even, like Math.Round(double)
    if typ == "long":
        if not -9.223372036854776e18 < r < 9.223372036854776e18:
            raise Unsupported("a long field out of range")
        return int(r)
    lo, hi = _INT_RANGE[typ]
    return int(min(max(r, lo), hi))


# ---- derived fields ------------------------------------------------------------------------------
#
# After a write the game runs DerivedFields.Refresh (patches) / DerivedFields.Assign (modifier rules):
# (1) ReassignThroughProperty: a public read/write instance property whose name equals the field's
# ignoring case (another spelling) is set to its own value, so its setter runs; (2) an
# ArcEmissionModel (or subclass) recomputes its slices through set_count, an
# AlternatingArcEmissionModel the same inline; (3) else an EntityModel's radius keeps RadiusSquared.
# The 58.0 setters of those properties (decompiled one by one) store the value and one more field:
# "int_mul" (int)(v * 60f), "half_mul" (int)(v * 60f + 0.5f) (both truncating, cvttss2si), "f32_mul"
# v * (1 / 60f) in float32, "round_mul" (int)Math.Round((double)(v * 60f)) (AgeModel), "cap_0.7"
# v > 0.7f -> 0.7f. Keyed by the field's declaring type (under Assets.Scripts.Models.).
DERIVED = {
    "Bloons.Behaviors.CreateEffectOnBloonOverTimeModel": {"interval": ("intervalFrames", "int_mul")},
    "Bloons.Behaviors.DamageOverTimeModel": {"interval": ("intervalFrames", "int_mul")},
    "Bloons.Behaviors.MoabBarrageBloonBehaviorModel": {"initialDelay": ("initialDelayFrames", "int_mul"), "interval": ("intervalFrames", "int_mul")},
    "Bloons.Behaviors.ProjectileOverTimeModel": {"interval": ("intervalFrames", "int_mul")},
    "Bloons.BloonModel": {"speed": ("speedFrames", "f32_mul")},
    "Powers.MonkeyBoostModel": {"duration": ("durationFrames", "int_mul")},
    "Towers.Behaviors.Abilities.AbilityModel": {"animationOffset": ("animationOffsetFrames", "int_mul"), "cooldown": ("cooldownFrames", "int_mul"),
                                                "cooldownSpeedScale": ("cooldownSpeedScale", "cap_0.7")},
    "Towers.Behaviors.Abilities.Behaviors.ActivateAttackModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.CallToArmsModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.CreateEffectOnAbilityEndModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.DetectCamoOnAbilityModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.LongArmOfLightModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.MorphTowerModel": {"lifespan": ("lifespanFrames", "int_mul"), "morphDelay": ("morphDelayFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.MutateRemoveAllAttacksOnAbilityActivateModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.PauseAllOtherAttacksModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.SniperAmmoSwapBehaviorModel": {"abilityDuration": ("abilityDurationFrames", "int_mul"), "initialDelay": ("initialDelayFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.SwitchDisplayModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.Abilities.Behaviors.TurboModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Behaviors.AbilityOverchargeModel": {"buffDuration": ("buffDurationFrames", "int_mul")},
    "Towers.Behaviors.HeroesWrathModel": {"buffDuration": ("buffDurationFrames", "int_mul"), "triggerCooldownDuration": ("triggerCooldownDurationFrames", "int_mul")},
    "Towers.Behaviors.SpiritTowerMovementModel": {"delayBetweenIdleMax": ("delayBetweenIdleMaxFrames", "int_mul"), "delayBetweenIdleMin": ("delayBetweenIdleMinFrames", "int_mul"), "delayUntilNoTargetRetreat": ("delayUntilNoTargetRetreatFrames", "int_mul"), "searchDelay": ("searchDelayFrames", "int_mul")},
    "Towers.Behaviors.StartOfRoundRateBuffModel": {"duration": ("durationFrames", "int_mul")},
    "Towers.Behaviors.TowerExpireModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Mods.GrantCamoDetectForAbilityModModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.AcidPoolModel": {"lifespan": ("lifespanFrames", "int_mul"), "lifespanIfMisses": ("lifespanFramesIfMisses", "int_mul")},
    "Towers.Projectiles.Behaviors.AddTagToBloonModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.AdoraTrackTargetModel": {"lifespan": ("lifespanFrames", "half_mul")},
    "Towers.Projectiles.Behaviors.AgeModel": {"lifespan": ("lifespanFrames", "round_mul")},
    "Towers.Projectiles.Behaviors.BrickellFreezeOtherMinesModel": {"freezeDuration": ("freezeDurationFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.DelayBloonChildrenSpawningModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.FollowPathModel": {"speed": ("speedFrames", "f32_mul")},
    "Towers.Projectiles.Behaviors.FreezeModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.KnockbackModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.LinearTravelModel": {"lifespan": ("lifespanFrames", "half_mul"), "speed": ("speedFrames", "f32_mul")},
    "Towers.Projectiles.Behaviors.SilasTrackTargetModel": {"lifespan": ("lifespanFrames", "half_mul")},
    "Towers.Projectiles.Behaviors.SlowModel": {"lifespan": ("lifespanFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.TrackTargetAfterDelayModel": {"lifespan": ("lifespanFrames", "half_mul")},
    "Towers.Projectiles.Behaviors.TrackTargetModel": {"turnRate": ("turnRatePerFrame", "f32_mul")},
    "Towers.Projectiles.Behaviors.TrackTargetOrOrbitTowerModel": {"searchDelay": ("searchDelayFrames", "int_mul")},
    "Towers.Projectiles.Behaviors.TravelCurvyModel": {"turnRate": ("turnRatePerFrame", "f32_mul")},
    "Towers.Projectiles.Behaviors.TravelStraitModel": {"lifespan": ("lifespanFrames", "half_mul"), "speed": ("speedFrames", "f32_mul")},
    "Towers.Weapons.Behaviors.ClearProjectileHitListModel": {"rate": ("rateFrames", "int_mul")},
    "Towers.Weapons.WeaponModel": {"rate": ("rateFrames", "int_mul")},
}
# Properties named like a field whose setter does something else: PowerModel.Cost (its getter reads
# the store's SKU prices), PropModel.TargetTypes (rebuilt from the prop's behaviours),
# SlowModel.Multiplier (builds a cached SlowMutator). Writes to those fields are refused.
ARC = "Assets.Scripts.Models.Towers.Behaviors.Emissions.ArcEmissionModel"
ALT_ARC = "Assets.Scripts.Models.Towers.Behaviors.Emissions.AlternatingArcEmissionModel"
ENTITY = "Assets.Scripts.Models.Entities.EntityModel"
MODELS = "Assets.Scripts.Models."


def _cvtt(x):
    """cvttss2si / cvttsd2si: truncation; NaN or out of int range -> int.MinValue."""
    if not math.isfinite(x) or not -2147483649.0 < x < 2147483648.0:
        return -2147483648
    return int(x)


def _derive(kind, v):
    v = float(v)
    if kind == "int_mul":
        return _cvtt(_f32(v * 60.0))
    if kind == "half_mul":
        return _cvtt(_f32(_f32(v * 60.0) + 0.5))
    if kind == "f32_mul":
        return _f32(v * _f32(1 / 60))
    if kind == "round_mul":
        x = _f32(v * 60.0)
        return _cvtt(float(round(x)) if math.isfinite(x) else x)
    if kind == "cap_0.7":
        return _f32(0.7) if _f32(0.7) < v else v
    raise ValueError(kind)


def _f32_div(a, n):
    if n == 0:
        return math.nan if a == 0 or math.isnan(a) else math.copysign(math.inf, a)
    return _f32(a / n)


def _declaring(info, t, field):
    d = ((info or {}).get(t) or {}).get(field)
    return d[0] if d else None


def derived_refusal(t, field, props, info):
    """Why a write to `field` of a `t` can't be reproduced (None: it can): a property named like it
    whose setter isn't ported."""
    if not any(p != field and p.lower() == field.lower() for p in props or ()):
        return None
    decl = _declaring(info, t, field)
    if decl and decl.startswith(MODELS) and field in DERIVED.get(decl[len(MODELS):], {}):
        return None
    if decl == ARC and field in ("Count", "SliceSize"):
        return None  # set_count / set_sliceSize, then the slice recompute anyway
    return f"'{field}' has derived values (not supported yet)"


def refresh(rec, field, chains, info, undo, stored=None):
    """DerivedFields.Refresh / Assign after `field` of `rec` was written."""
    f = rec["f"]

    def put(k, v):
        if k not in f or not _stored(stored, rec, k):
            return  # not serialized (rateFrames, Count...): what reads the data derives it the same way
        if undo is not None:
            undo.append((f, k, f[k]))
        f[k] = v
    decl = _declaring(info, rec.get("type"), field)
    spec = DERIVED.get(decl[len(MODELS):], {}).get(field) if decl and decl.startswith(MODELS) else None
    if spec:
        put(spec[0], _derive(spec[1], f[field]))
    c = (chains or {}).get(rec.get("type"), ())
    def slices(count_key, slice_key, sign, nan_to_zero):
        # set_count: count 1 -> no slices; else angle / (count - 1 unless a full circle), the
        # start at +-angle / 2. Only the stored ones are written (the decoded data has neither
        # ArcEmissionModel's slice nor its start: readers derive them from count and angle).
        if not any(k in f and _stored(stored, rec, k) for k in (slice_key, "offsetStart")):
            return
        count, angle = f.get(count_key), f.get("angle")
        if not (count_key in f and _stored(stored, rec, count_key)) or isinstance(count, bool)                 or not isinstance(count, int) or not isinstance(angle, float):
            raise Unsupported(f"an emission's slices from a count the decoded data doesn't name for sure")
        if count == 1:
            put(slice_key, 0.0)
            put("offsetStart", 0.0)
            return
        n = count - 1 if _f32(abs(_f32(angle - 360.0))) > _f32(0.01) else count
        sl = _f32_div(angle, n)
        put(slice_key, 0.0 if nan_to_zero and math.isnan(sl) else sl)
        put("offsetStart", _f32(sign * angle * 0.5))
    if ARC in c:  # ArcEmissionModel.set_count(Count)
        slices("Count", "SliceSize", 1.0, True)
    elif ALT_ARC in c:  # the same inline, with no NaN check
        slices("count", "sliceSize", -1.0, False)
    elif field == "radius" and "<RadiusSquared>k__BackingField" in f and (not chains or ENTITY in c):
        put("<RadiusSquared>k__BackingField", _f32(float(f["radius"]) * float(f["radius"])))


class RuleEngine:
    """The Values pass of ModifierApplier on the decoded model (rules writing a field of the
    matched entity, or of the node its segments reach)."""

    def __init__(self, model, chains, field_info, setters=None, getters=None, stored=None):
        self.model, self.chains, self.info, self.setters = model, chains, field_info, setters or {}
        self.getters, self.stored = getters or {}, stored
        self._ents, self._index, self._roots = {}, None, {}

    # -- entities ----------------------------------------------------------------------------------
    def _array(self, rec, field):
        v = rec["f"].get(field) if isinstance(rec, dict) else None
        arr = _resolve(self.model, v) if v is not None else None
        if isinstance(arr, dict) and arr.get("_container") == "array":
            return arr.get("items") or []
        return arr if isinstance(arr, list) else None  # (arrays of primitives decode as lists)

    def entities(self, kind):
        """EntityKind.All on the GameModel root, typed to the kind's model type."""
        name, roots, typ = kind
        if name not in self._ents:
            root = self.model.objs.get(self.model.root)
            out, seen = [], set()
            for field in roots:
                for i in self._array(root, field) or []:
                    rec = self.model.objs.get(i) if isinstance(i, int) else None
                    if rec is None or rec["i"] in seen:  # EntityRoots.Join drops repeats
                        continue
                    seen.add(rec["i"])
                    if typ in self.chains.get(rec.get("type"), ()):
                        out.append(rec)
            self._ents[name] = out
        return self._ents[name]

    def _tiers(self, e):
        t = self._array(e, "tiers")
        return list(t) if t is not None and len(t) >= 3 else None

    # -- filters -----------------------------------------------------------------------------------
    def predicates(self, kind, filters, where):
        """The predicates a kind's filter evaluator builds from `filters` (a JSON object)."""
        preds = []

        def nothing(e):
            return False
        keys = TOWER_KEYS if kind == "Tower" else BLOON_KEYS if kind == "Bloon" else NAMED_KEYS
        if any(k not in keys for k in filters):  # MatchNothingIfUnknown (keys compared ordinally)
            preds.append(nothing)

        def unread(read, key):  # MatchNothingIfUnread
            if not read and key in filters:
                preds.append(nothing)
        if kind == "Tower" and "includeParagon" in filters:
            v = filters["includeParagon"]
            if v is None:
                unread(False, "includeParagon")
            else:
                if isinstance(v, bool):
                    val = v
                elif isinstance(v, str):
                    val = _parse_bool(v)
                elif isinstance(v, int):
                    val = None  # an integer's text never parses as a bool
                else:
                    raise Unsupported(f"{where}: includeParagon {v!r}")
                unread(val is not None, "includeParagon")
                if val is False:
                    preds.append(lambda e: not e["f"].get("isParagon"))
        # FilterParseUtil.AddGuidPredicates
        g = filters.get("guid")
        if g is not None and not isinstance(g, str):
            raise Unsupported(f"{where}: guid {g!r}")
        unread(bool(g), "guid")
        if g:
            gt = _guid_text(g, where)
            preds.append(lambda e: self.model.guid_of.get(e["i"]) == gt)
        gs = _string_list(filters, "guids")
        unread(gs is not None, "guids")
        if gs is not None:
            gset = {_guid_text(x, where) for x in gs}
            preds.append(lambda e: self.model.guid_of.get(e["i"]) in gset)
        if kind == "Tower":
            vectors = _tier_vectors(filters, "tiersIn")
            unread(vectors is not None, "tiersIn")
            if vectors is not None:
                preds.append(lambda e: (t := self._tiers(e)) is not None and t[:3] in vectors)
        ids = _string_list(filters, "ids")
        unread(ids is not None, "ids")
        if ids is not None:
            idset = set(ids)  # StringComparer.Ordinal
            if kind == "Tower":
                def idof(e):
                    return e["f"].get("baseId")
            elif kind == "Bloon":
                def idof(e):  # BloonFilterEvaluator.IdOf
                    return e["f"].get("baseId") or e["f"].get("_name")
            else:
                def idof(e):  # NamedEntityFilter: the model's name
                    return e["f"].get("_name")
            preds.append(lambda e: bool(idof(e)) and idof(e) in idset)
        if kind == "Tower":
            self._tower_predicates(filters, preds, unread)
        elif kind == "Bloon":
            groups, tags = _string_list(filters, "groups"), _string_list(filters, "tags")
            unread(groups is not None, "groups")
            unread(tags is not None, "tags")
            if groups is not None:
                preds.append(lambda e: any(BLOON_GROUPS.get(n.lower()) and e["f"].get(BLOON_GROUPS[n.lower()]) is True
                                           for n in groups))
            if tags is not None:
                def has_tag(e):  # BloonModel.HasTag: ordinal, over the tags array
                    have = self._array(e, "tags")
                    return have is not None and any(isinstance(x, str) and x in tags for x in have)
                preds.append(has_tag)
        return preds

    def _tower_predicates(self, filters, preds, unread):
        mask = 0
        for s in _string_list(filters, "sets") or []:
            mask |= TOWER_SETS.get(s, 0)
        unread(mask != 0, "sets")
        if mask:
            preds.append(lambda e: isinstance(e["f"].get("towerSet"), int) and (e["f"]["towerSet"] & mask) != 0)
        mn = _try_int(filters["minTier"]) if filters.get("minTier") is not None else None
        mx = _try_int(filters["maxTier"]) if filters.get("maxTier") is not None else None
        unread(mn is not None, "minTier")
        unread(mx is not None, "maxTier")
        mn, mx = mn or 0, mx or 0
        if mn > 0 or mx > 0:
            def tier_range(e):
                t = self._tiers(e)
                if t is None:
                    return False
                top = max(t[0], max(t[1], t[2]))
                if mn > 0 and top < mn:
                    return False
                return True if mx < 1 else top <= mx
            preds.append(tier_range)

        def tier_list(key, n):  # TowerFilterEvaluator.TierList
            lst = _int_list(filters, key)
            ok = lst is not None and len(lst) >= n
            unread(ok, key)
            return lst if ok else None
        mins = tier_list("minTiers", 3)
        if mins is not None:
            preds.append(lambda e: (t := self._tiers(e)) is not None and all(t[i] >= mins[i] for i in range(3)))
        exact = tier_list("exactTierAtPath", 2)
        if exact is not None:
            preds.append(lambda e: (t := self._array(e, "tiers")) is not None
                         and 0 <= exact[0] < len(t) and t[exact[0]] == exact[1])
        least = tier_list("tierAtPathAtLeast", 2)
        if least is not None:
            preds.append(lambda e: (t := self._array(e, "tiers")) is not None
                         and 0 <= least[0] < len(t) and t[least[0]] >= least[1])
        cross = tier_list("crosspathTiers", 3)
        if cross is not None:
            preds.append(lambda e: (t := self._tiers(e)) is not None and all(
                (t[i] >= 0) if cross[i] < 1 else (t[i] == cross[i]) for i in range(3)))

    def match(self, kind, target, where):
        """ModifierResolver.MatchEntities: the kind's entities through `filters` (filterMode 'any',
        ignoring case: any predicate; else all; none: every entity), minus those `exclude` matches
        (always all)."""
        filters = target.get("filters") or {}
        exclude = target.get("exclude") or {}
        if not isinstance(filters, dict) or not isinstance(exclude, dict):
            raise Unsupported(f"{where}: filters aren't an object")
        mode = target.get("filterMode")
        test = any if isinstance(mode, str) and mode.lower() == "any" else all
        preds = self.predicates(kind[0], filters, where)
        out = [e for e in self.entities(kind) if not preds or test(p(e) for p in preds)]
        if exclude:
            xp = self.predicates(kind[0], exclude, where)
            out = [e for e in out if not all(p(e) for p in xp)]
        return out

    # -- precedence --------------------------------------------------------------------------------
    def precedence(self, entity_type, authored, where):
        """CascadeLineageRegistry.PrecedenceOfAuthor: lineages exist for Tower and Bloon; the
        author is the entity (of any kind) with that guid."""
        if not authored:
            return UNRANKED
        g = _guid_text(authored, f"{where}: authoredOnGuid")
        lineage = next((n for n in ("Tower", "Bloon") if n.lower() == entity_type.lower()), None)
        if lineage is None:
            return UNRANKED
        author = None
        for kind in KINDS:  # EntitiesByGuid: a later kind overwrites an earlier one
            for e in self.entities(kind):
                if self.model.guid_of.get(e["i"]) == g:
                    author = e
        if author is None:
            return UNRANKED
        c = self.chains.get(author.get("type"), ())
        if lineage == "Bloon":  # BloonCascadeLineage.Precedence: variants after base bloons
            return 1 if KINDS[1][2] in c and author["f"].get("variantPrefix") else 0
        if KINDS[0][2] not in c:
            return 0
        tiers = self._array(author, "tiers") or []
        v = sorted(((tiers[i] if i < len(tiers) else 0) * 3 - i + 2 for i in range(3)), reverse=True)
        return (v[0] * 300 + v[1]) * 300 + v[2]  # UpgradeTree.PrecedenceOf

    # -- one bundle --------------------------------------------------------------------------------
    def run_bundle(self, bundle, protected, undo, where):
        """ApplySteps for the Values pass: the rules in InApplyOrder (stable by priority), their
        buckets, then ApplyBuckets."""
        rules = [r for r in bundle.get("rules") or [] if isinstance(r, dict)]
        order = sorted(range(len(rules)), key=lambda i: (_int_or_zero(rules[i].get("priority")), i))
        buckets = {}  # FieldBucketKey (entity type, node, field) -> bucket
        for i in order:
            rule = rules[i]
            if rule.get("enabled", True) is False:
                continue
            ops = ((rule.get("patch") or {}).get("operations") or [])
            op = ops[0] if ops else None  # only the primary op counts
            if not isinstance(op, dict) or not isinstance(op.get("path"), str) or not op["path"]:
                continue  # "has no operation"
            kind_name = op_name(op.get("op", "Set"))
            if kind_name in ("Add", "Remove", "Retype", "Logic"):
                continue  # other passes (check() refuses them)
            target = rule.get("target") or {}
            if not isinstance(target, dict):
                raise Unsupported(f"{where}: a rule target isn't an object")
            et = target.get("entityType") or "Tower"
            kind = kind_named(et)
            label = f"{where}, rule '{rule.get('label') or i}'"
            if kind is None:
                continue  # matches 0 targets
            rank = self.precedence(et, rule.get("authoredOnGuid"), label)
            # ModifierResolver.Resolve: the guid index only when a segment names a guid
            # (NeedsGuidIndex).
            segs = op.get("segments")
            if segs is not None and not isinstance(segs, list):
                raise Unsupported(f"{label}: segments aren't a list")
            index = self.guid_index() if segs and any(
                isinstance(st, dict) and isinstance(st.get("guid"), str) and st["guid"] for st in segs) else None
            for e in self.match(kind, target, label):
                node = self.navigate(e, segs, index, label) if segs else e
                if node is None:
                    continue  # a miss (JudgeMisses only reports it)
                t = self.resolve(node, op["path"], label)
                if t is None:
                    continue
                b = buckets.setdefault((et, node["i"], op["path"]), {
                    "node": node, "field": op["path"], "base": t[0], "class": t[1], "ops": []})
                if not any(o[3] is rule for o in b["ops"]):  # FieldBucket.Add: once per rule
                    b["ops"].append((kind_name, _operand(op.get("value")), op.get("value"), rule, rank))
        spelled = {}
        for (et, node, field) in buckets:
            if spelled.setdefault((node, field), et) != et:
                raise Unsupported(f"{where}: one field is reached through entity types "
                                  f"'{spelled[(node, field)]}' and '{et}'")
        for b in buckets.values():
            if (b["node"]["i"], b["field"]) in protected:  # ProtectedFields.Covers
                continue
            self.write(b, undo, where)

    # -- segments ----------------------------------------------------------------------------------
    def _is_model(self, rec):
        return isinstance(rec, dict) and "f" in rec and MODEL in self.chains.get(rec.get("type"), ())

    def _value(self, v):
        """A field value as the walk sees it: a record, a container, a primitive list, a primitive."""
        if isinstance(v, dict) and "$ref" in v:
            return _resolve(self.model, v)
        return v

    def guid_index(self):
        """InheritedGuidIndex.For(GameModel): guid -> the guid its node links to, for every node
        reachable from the entities of every kind (Build: AllEntities, then Collect through each
        Model's fields that hold models or lists of them; Walk: Hold(GuidOf, LinkOf))."""
        if self._index is None:
            parent, seen = {}, set()
            stack = [e for k in KINDS for e in reversed(self.entities(k))]
            while stack:
                rec = stack.pop()
                if rec["i"] in seen:
                    continue
                seen.add(rec["i"])
                g = self.model.guid_of.get(rec["i"])
                if g:
                    parent.setdefault(g, self.model.link_of.get(rec["i"], ""))
                kids = []
                for v in rec["f"].values():
                    v = self._value(v)
                    if self._is_model(v):
                        kids.append(v)
                    elif isinstance(v, dict) and isinstance(v.get("items"), list):
                        kids += [self.model.objs[x] for x in v["items"] if isinstance(x, int)
                                 and not isinstance(x, bool) and self._is_model(self.model.objs.get(x))]
                stack += reversed(kids)
            self._index, self._roots = parent, {}
        return self._index

    def _root(self, g):
        """InheritedGuidIndex.RootOf: follow the links while the index knows the guid."""
        if g in self._roots:
            return self._roots[g]
        cur, path = g, []
        for _ in range(len(self._index) + 1):
            if cur in self._roots:
                cur = self._roots[cur]
                break
            path.append(cur)
            p = self._index.get(cur)
            if not p:
                break
            cur = p
        for x in path:
            self._roots[x] = cur
        return cur

    def shares_root(self, a, b):
        """InheritedGuidIndex.SharesRoot."""
        if not a or not b:
            return False
        return a == b or self._root(a) == self._root(b)

    def _up(self, g):
        """InheritedGuidIndex.Up: the guid, then its parents."""
        out = []
        while g and len(out) <= len(self._index):
            out.append(g)
            g = self._index.get(g)
        return out

    def meet_depth(self, a, b):
        """InheritedGuidIndex.MeetDepth: steps up from a to the first guid on b's line; -1 when
        there is none or it has no parent."""
        if not a or not b:
            return -1
        line = set(self._up(b))
        for d, g in enumerate(self._up(a)):
            if g in line:
                return d if self._index.get(g) else -1
        return -1

    def _elem_guid(self, x):
        rec = self.model.objs.get(x) if isinstance(x, int) and not isinstance(x, bool) else None
        return self.model.guid_of.get(x, "") if self._is_model(rec) else ""

    def match_element(self, items, step, named, index, label):
        """PatchResolveUtil.TryMatchElement (exact = false): the element's index, or None (a miss)."""
        if named:
            guids = [self._elem_guid(x) for x in items]
            cands = [i for i, g in enumerate(guids) if g == named]  # GuidCandidates
            if not cands and index is not None:
                shared = [i for i, g in enumerate(guids) if g and self.shares_root(g, named)]
                if len(shared) > 1:  # NearestLines: the shallowest meeting point wins
                    best, near = None, []
                    for i in shared:
                        d = self.meet_depth(named, guids[i])
                        if d >= 0 and (best is None or d <= best):
                            if best is None or d < best:
                                best, near = d, []
                            near.append(i)
                    shared = near or shared
                cands = shared
            if cands:  # TakeGuidCandidate
                return cands[0] if len(cands) == 1 else self.pick_duplicate(cands, step, label)
        wk, we = step.get("whereKey"), step.get("whereEquals")
        if isinstance(wk, str) and wk and we is not None:
            raise Unsupported(f"{label}: a segment that selects a list element by identity")
        if step.get("whereIndex") is not None:
            raise Unsupported(f"{label}: a segment that selects a list element by position")
        return None  # "records no guid, identity or position" / "no element matches guid"

    def pick_duplicate(self, cands, step, label):
        """PatchResolveUtil.PickDuplicate: whereIndex when it is a candidate, else the dupIndex-th
        candidate, else -1 (a miss)."""
        wi, di = step.get("whereIndex"), step.get("dupIndex")
        for v in (wi, di):
            if v is not None and (not isinstance(v, int) or isinstance(v, bool)):
                raise Unsupported(f"{label}: a segment's position isn't a whole number")
        if wi is not None and wi in cands:
            return wi
        if di is not None and 0 <= di < len(cands):
            if isinstance(step.get("whereKey"), str) and step["whereKey"] and step.get("whereEquals") is not None:
                raise Unsupported(f"{label}: a segment that counts duplicates by identity")
            return cands[di]
        return None

    def navigate(self, e, segs, index, label):
        """PatchResolveUtil.TryNavigateBySegments from entity `e` (TryWalk; exact = false): the
        node the op's field is written on, or None (a miss)."""
        cur = e
        for step in segs:
            if not isinstance(step, dict):
                raise Unsupported(f"{label}: a segment isn't an object")
            member = step.get("member")
            if member is not None and not isinstance(member, str):
                raise Unsupported(f"{label}: a segment's member isn't a name")
            if not member or cur is None:
                return None  # "Segment has no member name." / "Trail ran off the end of the graph"
            text = step.get("guid")
            if text is not None and not isinstance(text, str):
                raise Unsupported(f"{label}: segment '{member}' has a guid that isn't text")
            named = _guid_text(text, f"{label}: segment '{member}'") if text else ""
            if isinstance(cur, list) or (isinstance(cur, dict) and "_container" in cur):
                # A list: a numeric member is a legacy index; anything else leads nowhere.
                items = cur if isinstance(cur, list) else cur.get("items") or []
                n = _try_int(member)
                if n is None or not 0 <= n < len(items):
                    return None  # "Legacy numeric segment {0} is outside a list of {1}."
                x = items[n]
                cur = self.model.objs.get(x) if isinstance(x, int) and not isinstance(x, bool) else x
                continue
            if not isinstance(cur, dict) or "f" not in cur:
                return None  # a primitive has no members
            if member in cur["f"]:
                if not _stored(self.stored, cur, member):
                    raise Unsupported(f"{label}: the decoded data doesn't name segment '{member}' for sure")
                value = self._value(cur["f"][member])
            elif member in self.getters.get(cur.get("type"), ()):
                raise Unsupported(f"{label}: segment '{member}' reads a property")
            else:
                value = None
            if value is None:
                # NamesCurrent: a step whose identity names the current node keeps it.
                wk, we = step.get("whereKey"), step.get("whereEquals")
                if isinstance(wk, str) and wk and we is not None:
                    raise Unsupported(f"{label}: a segment that names the current node by identity")
                return None
            if isinstance(value, list) or (isinstance(value, dict) and "_container" in value):
                items = value if isinstance(value, list) else value.get("items") or []
                k = self.match_element(items, step, named, index, label)
                if k is None:
                    return None
                x = items[k]
                cur = self.model.objs.get(x) if isinstance(x, int) and not isinstance(x, bool) else x
                continue
            # IsRecordedNode: a model must be the recorded one or share its root.
            if self._is_model(value) and named:
                g = self.model.guid_of.get(value["i"], "")
                if g and g != named and not (index is not None and self.shares_root(g, named)):
                    return None  # "holds a different node than the one recorded"
            cur = value
        return cur if self._is_model(cur) else None  # "the trail ends on no node with a field"

    def resolve(self, e, name, where):
        """ModifierResolver.TryResolveOpTarget on the node: `name` is a field of it.
        Returns (base value, class) or None (the node is skipped)."""
        if name in BLOCKED_RULE or name.lower() in BLOCKED_ANY_CASE:
            return None  # "mods may not change ..."
        info = self.info.get(e.get("type"), {})
        if name not in info:
            return None  # "... has no field ..."
        typ = info[name][1]
        if typ == "bool":
            cls = "bool"
        elif typ in NUMERIC:
            cls = "number"
        else:
            raise Unsupported(f"{where}: writes '{name}', a {typ} field (only numbers and true/false are supported)")
        f, t = e["f"], e.get("type", "")
        if name not in f:
            raise Unsupported(f"{where}: '{name}' isn't in the decoded {t}")
        if not _stored(self.stored, e, name):
            raise Unsupported(f"{where}: the decoded data doesn't name '{name}' of a {t} for sure")
        why = derived_refusal(t, name, self.setters.get(t, ()), self.info)
        if why:
            raise Unsupported(f"{where}: {why}")
        if cls == "number":
            v = f[name]
            if not isinstance(v, (int, float)) or isinstance(v, bool):
                raise Unsupported(f"{where}: '{name}' holds no number")
            return _f32(float(v)), cls  # Convert.ToSingle
        return f[name], cls

    def write(self, b, undo, where):
        e, field = b["node"], b["field"]
        f = e["f"]
        ordered = sorted(b["ops"], key=lambda o: o[4])  # FieldBucket.Ordered: stable by author rank
        if b["class"] == "bool":
            raw = ordered[-1][2]  # LastRawValue, written by CascadeValueWriter.WriteSet
            if not isinstance(raw, bool):
                raise Unsupported(f"{where}: '{field}' set to {raw!r} (only true/false is supported)")
            new = raw
        else:
            v, i = b["base"], 0
            while i < len(ordered):  # ResolveNodeValue: each author-rank group folds the last result
                j = i
                while j < len(ordered) and ordered[j][4] == ordered[i][4]:
                    j += 1
                v = fold(v, ordered[i:j])
                i = j
            rule = ordered[-1][3]  # the deciding rule's clamps
            decl, typ = self.info.get(e.get("type"), {}).get(field, (None, None))
            v = clamp(v, rule.get("clampMin"), rule.get("clampMax"), POLICY.get((decl, field)))
            new = coerce(v, typ)
        if undo is not None:
            undo.append((f, field, f[field]))
        f[field] = new
        if b["class"] != "bool":
            refresh(e, field, self.chains, self.info, undo, self.stored)  # DerivedFields.Assign


def _int_or_zero(v):
    return v if isinstance(v, int) and not isinstance(v, bool) else 0


def rule_reasons(pkg):
    """Reasons the package's enabled modifier rules can't be reproduced (empty: they can)."""
    why = []
    for bundle in pkg.get("modifiers") or []:
        if not isinstance(bundle, dict) or bundle.get("enabled", True) is False:
            continue
        name = bundle.get("name") or bundle.get("rootId") or "unnamed"
        live = [r for r in bundle.get("rules") or [] if isinstance(r, dict) and r.get("enabled", True) is not False]
        if not live:
            continue
        root = bundle.get("rootType") or "GameModel"
        if root != "GameModel":
            why.append(f"modifier rules on a {root} ({name}) aren't supported yet")
            continue
        for r in live:
            ops = ((r.get("patch") or {}).get("operations") or [])
            op = ops[0] if ops else None
            if not isinstance(op, dict) or not isinstance(op.get("path"), str) or not op["path"]:
                continue  # skipped by the game too
            kind = op_name(op.get("op", "Set"))
            if kind in ("Add", "Remove", "Retype"):
                why.append(f"structural modifier rules ({kind}) aren't supported yet")
            elif kind == "Logic":
                why.append("logic modifier rules aren't supported yet")
    return sorted(set(why))


def apply_rules(pkg, engine, protected, undo=None):
    """RuntimeModService.ApplyModifiers, Values pass: the GameModel-rooted bundles in package
    order, each on the model the previous ones left. Returns failures."""
    failed = []
    for n, bundle in enumerate(pkg.get("modifiers") or []):
        if not isinstance(bundle, dict) or bundle.get("enabled", True) is False:
            continue
        try:
            engine.run_bundle(bundle, protected, undo, f"modifier bundle '{bundle.get('name') or n}'")
        except Unsupported as e:
            failed.append(str(e))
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
            self.chains = chains
            self.field_info = Model.field_info(os.path.join(dumps, "types.jsonl"))
            wanted = {t for c in chains.values() for t in c}
            by_type = property_setters(os.path.join(dumps, "methods-all.jsonl"), wanted)
            self.setters = {a: {p for t in c for p in by_type.get(t, ())} for a, c in chains.items()}
            by_type = property_setters(os.path.join(dumps, "methods-all.jsonl"), wanted, "get_")
            self.getters = {a: {p for t in c for p in by_type.get(t, ())} for a, c in chains.items()}
            full = stored_fields(dumps)
            self.stored = None if full is None else {
                a: {n for t in c for n in full.get(t, ())} for a, c in chains.items()}
            with open(os.path.join(self.root, "game_model", "sim_guids.bytes"), "rb") as f:
                table = f.read()
            self._model = Model(objs, values, names, guid_strings(table), guid_links(table))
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
        undo, protected = [], set()
        try:
            # PackageApplier.ApplyInOrder: the patches, then the modifier rules' Values pass, which
            # leaves the fields the patches wrote on entities alone (ProtectedFields).
            failed = apply(pkg, model, self.fields, undo, self.setters, protected, self.chains, self.field_info,
                           self.stored)
            if not failed:
                engine = RuleEngine(model, self.chains, self.field_info, self.setters, self.getters, self.stored)
                failed = apply_rules(pkg, engine, protected, undo)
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
