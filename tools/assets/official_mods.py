"""Import mods made with BTD6's own Mod Editor (58.0's Creator Hub) as RustTD6 content mods.

    python -I tools/assets/official_mods.py import <local_extracted> [--mods <dir>] [--source <dir or file> ...]
    (no --source: BTD6's save folders plus <install>/mods_btd6_community, the mods the Mods
    screen's Community tab downloaded by code)
    python -I tools/assets/official_mods.py show <file>
    python -I tools/assets/official_mods.py catalog <local_extracted>   (the Mod Editor's catalog)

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
bool field of a shipped model, addressed by guid and a dotted member path or segments) is applied to a copy of
the decoded game model, build_game_data.py compiles it like game.json, and the difference to the
unmodded compile becomes the content `set` edits of mods/btd6-<id>/mod.json. Modifier rules of the
Values pass (Set / Inc / Mul across the entities a rule's filters match, or the nodes inside them its
segments reach through the guid index, folded, clamped and written as ModifierApplier does, with the
derived-field refresh) run after the patches. Removed list elements are ported too: patch Removes
after every package in the game's list order, structural Remove rules down each upgrade's own
copy (NodeNeeds blockers; rewritten lists compile from the new values). Added nodes too:
structural Add rules with the ported seeds (homing, slow, freeze, knockback, extraDamage.*: new
decoded records built as the Seeds builders' constructors do) or a recorded type, and patch Adds of
a recorded type (built uninitialized, as the game's catch around Activator.CreateInstance does)
with their follow-up ops; retyped nodes (keeping the replaced node's guid); logic rules
(range.fromTower); text, enum and asset-reference values. Anything else (property setters not
ported, fields the decoded data only guessed the name of, added or removed nodes of types
build_game_data.py doesn't read, nodes a rule added named by later rules, round sets, new towers)
is not guessed at:
that mod is left out and the report says why. The mods switched on
in BTD6's Mod Manager (the profile's ModManagerData; BTD6_PROFILE overrides where Profile.Save is)
also import together as mods/btd6-mod-manager, in its load order with the game's conflict skips. Generated folders carry .btd6_official.json (source path,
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
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))

# PatchOpKind (Assets.Scripts.Unity.GameEditor.Modding), serialized by name (TolerantEnumConverter).
# (id(field dict), key) of the numbers a package Set (a later op starts from that Set): their final
# value doesn't depend on what the field held before (see post_mode_values).
CONSTANT_WRITES = set()

OP_KINDS = {"Unknown": -1, "Set": 0, "Add": 1, "Remove": 2, "Inc": 3, "Mul": 4, "Transform": 5, "Retype": 6, "Logic": 7}
EXACT_OPS = {"Set", "Inc", "Mul"}
# Patch ops that change nothing in 58.0: TryLocateOp refuses Retype / Logic ("a rule operation,
# not a patch operation") and Unknown ("comes from a newer build"); Transform locates but
# TryApplyOpWithTracking applies none ("This build applies no transform op").
NOOP_OPS = {"Transform", "Retype", "Logic", "Unknown"}
# Roots a RustTD6 content `set` may address (renderer/src/mod_content.rs, Edit::Set validate).
SET_ROOTS = {"towers", "tower_tiers", "bloons", "modes", "start", "rounds", "round_sets", "freeplay",
             "heroes", "power_towers", "power_projectiles"}
MAX_MANIFEST = 4 * 1024 * 1024  # renderer/src/modding.rs MAX_MANIFEST
MARKER = ".btd6_official.json"
COMBINED_ID = "mod-manager"  # mods/btd6-mod-manager: the Mod Manager's enabled mods together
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


class NotAPackage(ValueError):
    """A creation that isn't a mod (PlayerCreations also holds challenges and odysseys)."""


def read_package(raw):
    """A ModPackageModel dict from a storage file: plain or DGDATA JSON of the package itself or of
    a wrapper holding it as "modPackage" (ModPackageCreatorModel, ModContentModel)."""
    text = decode_dgdata(raw) if raw[:6] == b"DGDATA" else raw.decode("utf-8-sig")
    obj = json.loads(text)
    for _ in range(3):
        if isinstance(obj, dict) and isinstance(obj.get("modPackage"), dict):
            obj = obj["modPackage"]
    if not isinstance(obj, dict) or not isinstance(obj.get("manifest"), dict):
        if isinstance(obj, dict) and ("challenge" in obj or "odyssey" in obj):
            raise NotAPackage("a challenge or odyssey, not a mod")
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
    """Reasons this package can't be applied exactly (empty: it can). An operation on a bundle's
    root model itself (a singleton selector, e.g. a TowerFamilyModel; only a RoundSetModel root is
    resolved, see _apply_ops) is one reason per model type instead of one per operation."""
    single_ids, types, raw = {}, set(), _check_ops(pkg)
    for bundle, ps, op in operations(pkg):
        sel = ps.get("selector") or {}
        if family_singleton_set(bundle, ps, op):
            continue
        if isinstance(op, dict) and sel.get("isSingleton") is True and not sel.get("guid") and ps.get("type") != "RoundSetModel":
            w = f"operation {op.get('id') or op.get('path')}: its target has no guid"
            if w in raw:
                single_ids[w] = True
                types.add(ps.get("type") or "root")
    why = [w for w in raw if w not in single_ids]
    why += [f"operations on the {t} itself (a singleton, not a node with a guid) aren't supported yet" for t in types]
    return sorted(set(why))


def _check_ops(pkg):
    """Reasons this package can't be applied exactly (empty: it can)."""
    # (a singleton selector names the root model itself: see no_guid_reason)
    why = rule_reasons(pkg)
    for bundle, ps, op in operations(pkg):
        if not isinstance(op, dict):
            continue  # ApplySetGeneric skips a null operation
        if family_singleton_set(bundle, ps, op):
            continue  # the family's own displayName: kept for the shop entry (_apply_ops)
        kind = op_name(op.get("op", "Set"))
        sel = ps.get("selector") or {}
        path = op.get("path")
        if kind in NOOP_OPS or path is None or path == "":
            continue  # TryLocateOp refuses it / Transform applies nothing: no change in the game
        if kind == "Remove":
            if not names_list_element(op):
                continue  # "The trail does not end in an element of the list the op names": no change
            if not isinstance(path, str):
                why.append("an operation's path isn't text")
            elif not sel.get("guid"):
                why.append(f"operation {op.get('id') or path}: its target has no guid")
            continue  # deferred removes (section "Removing list elements")
        if kind == "Add":
            if op.get("value") is not None:  # (no value: "Missing add value", nothing happens)
                w = add_refusal(op)
                if w:
                    why.append(w)
                elif not isinstance(path, str):
                    why.append("an operation's path isn't text")
                elif not sel.get("guid"):
                    why.append(f"operation {op.get('id') or path}: its target has no guid")
            continue
        if kind not in EXACT_OPS:
            why.append(f"{kind} operations aren't supported yet")
        elif not isinstance(path, str):
            why.append("an operation's path isn't text")
        elif op.get("segments") is not None and not isinstance(op.get("segments"), list):
            why.append(f"operation {op.get('id') or path}: its segments aren't a list")
        elif not sel.get("guid"):
            why.append(f"operation {op.get('id') or path}: its target has no guid")
        elif isinstance(op.get("value"), bool) and kind != "Set":
            why.append(f"{kind} of a true/false value")
        elif kind == "Set" and (op.get("value") is None or isinstance(op.get("value"), (str, dict))):
            pass  # text, asset references, null: apply checks them against the field's type
        elif not isinstance(op.get("value"), (int, float)) or (isinstance(op.get("value"), float) and not math.isfinite(op["value"]) and kind != "Set"):
            why.append(f"operation {path}: only number and true/false values are supported yet")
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


ABSENT = object()  # an undo entry's old value for a key that didn't exist


def restore(undo):
    """Puts back every write `undo` logged (newest first)."""
    for d, k, old in reversed(undo):
        if old is ABSENT:
            d.pop(k, None)
        else:
            d[k] = old
    del undo[:]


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
        self.values_changed = False  # a list was rewritten (compile writes values.json then)
        self._next = None
        # Nodes a package added (section "Adding nodes"): record id -> its cascade key (AlreadyAdded),
        # and (package id, recorded guid text) -> record id (a patch Add's follow-up ops anchor there).
        self.added_key, self.mod_nodes = {}, {}
        # Recipes a seed rule held an existing node for (ModifierApplier.RecordHeld): recipe text ->
        # record id; a step naming the recipe resolves to that node's guid (ModGuidScope.ThroughHeld).
        self.held = {}
        # Round sets built from data/round_sets.json (round_set_records): name -> RoundSetModel id;
        # their records (compile leaves them out: build_game_data reads the asset JSON); group id ->
        # (the asset's group, its (bloon, start, end, count) as built).
        self.round_roots, self.round_ids, self.round_groups = {}, set(), {}
        # A RoundSetModel bundle with a sourceId (PatchResolveUtil.ResolveRoot clones the source set under
        # rootId): rootId -> source set name; the clone's records are made by clone_round_set.
        self.round_clones = {}
        # TowerFamilyModel packages: rootId -> {path: value} of the Set ops on the family model itself
        # (displayName), recorded by apply (clone_family makes the tower copies).
        self.family_ops = {}
        self.family_bases = {}  # rootId -> (the copy's base tower id, the source family id)

    def _id(self):
        if self._next is None:
            self._next = max([0, *self.objs, *self.values]) + 1
        k = self._next
        self._next += 1
        return k

    def new_value(self, value, undo):
        """A new decoded value record (a collection the game wrote in place of another): its id."""
        k = self._id()
        self.values[k] = value
        if undo is not None:
            undo.append((self.values, k, ABSENT))
        self.values_changed = True
        return k

    def new_object(self, typ, fields, undo):
        """A new decoded Model record (a node a mod added): its id. It gets a guid of its own that
        no shipped guid equals or shares a root with (the game gives an added node a mod guid,
        ModGuidScope, linked to mod guids only), so a later trail through it with a shipped guid
        misses, as in the game."""
        k = self._id()
        self.objs[k] = {"i": k, "type": typ, "f": fields}
        if undo is not None:
            undo.append((self.objs, k, ABSENT))
            undo.append((self.guid_of, k, ABSENT))
        self.guid_of[k] = f"mod:{k}"
        return k

    @staticmethod
    def type_flags(types_jsonl):
        """Type full name -> TypeAttributes (Abstract 0x80, Interface 0x20)."""
        out = {}
        with open(types_jsonl, encoding="utf-8") as f:
            for line in f:
                t = json.loads(line)
                out[t["name"]] = t.get("flags") or 0
        return out

    @staticmethod
    def enum_names(types_jsonl):
        """Names of the enum types (extending System.Enum) as field types name them."""
        out = set()
        with open(types_jsonl, encoding="utf-8") as f:
            for line in f:
                t = json.loads(line)
                if t.get("extends") == "System.Enum":
                    out.add(t["name"])
        return out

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


DUMP_FILES = ("types.jsonl", "methods-all.jsonl", "field_offsets.json", "setter_schemas.json")


def ensure_dumps(install):
    """<install>/research/dumps, made again from the player's BTD6 when a file is missing (a finished
    install doesn't keep them): setup's metadata step, with the game folder from rrbtd6.json."""
    dumps = os.path.join(install, "research", "dumps")
    if all(os.path.isfile(os.path.join(dumps, n)) for n in DUMP_FILES):
        return dumps
    try:
        with open(os.path.join(install, "rrbtd6.json"), encoding="utf-8") as f:
            game = json.load(f).get("game")
    except (OSError, ValueError):
        game = None
    script = os.path.join(install, "tools", "extract_all.py")
    if game and os.path.isdir(game) and os.path.isfile(script):
        print("Making the game metadata the import needs (once)...", flush=True)
        subprocess.run([sys.executable, "-X", "utf8", "-I", script, "--game", game, "--root", install,
                        "--only", "metadata", "--force"], cwd=install, check=False)
    return dumps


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

    def raw(ops):
        """Every own read (Set_v_* bases apart), store or not, in read order."""
        for op in ops or ():
            if not isinstance(op, dict) or "base" in op:
                continue
            if "op" in op:
                yield op
            for v in op.values():
                if isinstance(v, list):
                    yield from raw(v)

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
        # A type whose own reads all have no recognised store (an object reference written with a
        # write barrier: AttackFilterModel / ProjectileFilterModel's filters array) is sure the
        # same way: its reads and its own fields pair off one to one in order, types matching.
        bare = list(raw(sch.get("ops")))
        cands = [n for n, o in sorted(own, key=lambda x: x[1]) if not n.endswith("Frames")]
        if bare and all("store" not in r for r in bare) and len(bare) == len(cands) and all(
                fits(r.get("op"), ptypes.get(full, {}).get(n)) for r, n in zip(bare, cands)):
            names.update(cands)
    return out


def _stored(stored, rec, key):
    """The decoded `key` of `rec` holds that field (not a guessed reflection store)."""
    if stored is None:
        return True
    names = stored.get(rec.get("type"))
    return names is not None and key in names


def _through_property(setters, rec, key):
    """A guessed decoded key that a property of another case names (Lifespan, TurnRate): the loader
    stored the value through that property, whose setter writes this field (as build_records takes
    it for a seed's node)."""
    return any(p != key and p.lower() == key.lower() for p in (setters or {}).get(rec.get("type"), ()))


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


# NinjaKiwi.Common.ResourceUtils structs implementing IAssetReference (a guidRef field, a
# constructor taking it): what FieldValueClassifier calls AssetReference. The decoded data holds the
# guidRef text.
ASSET_REFS = {"NinjaKiwi.Common.ResourceUtils." + n for n in (
    "PrefabReference", "SpriteReference", "AudioClipReference", "TextAssetReference", "TMP_FontAssetReference")}


def value_class(ftype, enums):
    """FieldValueClassifier.Classify by the field's declared type: number (NumericFieldWriter.
    IsNumeric), bool, enum, asset (IAssetReference), string, else None (Unsupported)."""
    if ftype in ("float", "int", "double", "long", "short", "byte"):
        return "number"
    if ftype == "bool":
        return "bool"
    if ftype in (enums or ()):
        return "enum"
    if ftype in ASSET_REFS:
        return "asset"
    if ftype == "string":
        return "string"
    return None


def convert_leaf(value, cls, where):
    """PackageApplier.ConvertValue (CoerceLeafValue) of a JSON value to a string / asset reference /
    enum field, as the decoded data holds it. A string is an instance of string (kept as is), null
    the type's default (null); an IAssetReference type goes through TryBuildObject: a string, or a
    JObject's "guidRef" (JToken.ToString), passed to the struct's constructor (the guidRef text);
    an enum from a JSON integer: Convert.ChangeType to the underlying int, Enum.ToObject (any value).
    Other conversions (number formatting, Enum.Parse by name, an empty guid) aren't ported."""
    if cls == "string":
        if value is None or isinstance(value, str):
            return value
        raise Unsupported(f"{where}: a {type(value).__name__} written to a text field (not supported yet)")
    if cls == "asset":
        g = value.get("guidRef") if isinstance(value, dict) else value
        if isinstance(g, str) and g:
            return g
        raise Unsupported(f"{where}: an asset reference with no guid text (not supported yet)")
    if cls == "enum":
        if isinstance(value, int) and not isinstance(value, bool) and 0 <= value < 2 ** 31:
            return value
        raise Unsupported(f"{where}: an enum value {value!r} (only whole numbers are supported yet)")
    raise Unsupported(f"{where}: not a number or true/false field")


def package_id(pkg):
    """ModPackageModel.Id: the manifest's id."""
    m = pkg.get("manifest") if isinstance(pkg, dict) else None
    v = m.get("id") if isinstance(m, dict) else None
    return v if isinstance(v, str) else ""


def root_key(bundle):
    """ModGuidScope.RootKeyOf: the root type (default GameModel), plus '/' + rootId for a
    TowerFamilyModel or RoundSetModel root."""
    t = bundle.get("rootType") or "GameModel"
    rid = bundle.get("rootId")
    if rid and isinstance(t, str) and t.lower() in ("towerfamilymodel", "roundsetmodel"):
        return f"{t}/{rid}"
    return t


def counted(text):
    """Identity.Counted @0x1805622f0: the UTF-8 byte length, ':', the text."""
    return f"{len(text.encode('utf-8'))}:{text}"


def derive_mask(key):
    """ModGuidScope.get_DeriveMask for a mod-root scope (a TowerFamilyModel root: IsModRoot) as the
    guid text of ModelGuid.ModFromDigest(SHA256("derive|" + Counted(RootKey))): lo = digest bytes 0..7
    as a big-endian uint64 (FUN_181390a70 byte-swaps) | 1<<63, hi = bytes 8..15 big-endian. The mask
    depends on the root key only ("TowerFamilyModel/<familyId>"), not on the package. Text form as
    guid_strings: lo then hi as 16 hex digits each."""
    d = hashlib.sha256(("derive|" + counted(key)).encode("utf-8")).digest()
    lo = int.from_bytes(d[:8], "big") | (1 << 63)
    hi = int.from_bytes(d[8:16], "big")
    return f"{lo:016x}{hi:016x}"


def mask_guid(text, mask):
    """ModelGuid.MaskedWith / the Derive lambda: a shipped (non-zero, mod bit clear) guid XOR the
    mask; zero and mod guids stay. XOR is its own inverse (patch targets map back the same way)."""
    lo, hi = int(text[:16], 16), int(text[16:], 16)
    if (lo == 0 and hi == 0) or lo >> 63:
        return text
    return f"{lo ^ int(mask[:16], 16):016x}{hi ^ int(mask[16:], 16):016x}"


def scoped_name(a, b):
    """TowerFamilyModel.ScopedName: a + '_' + b; an empty side gives the other."""
    return a + "_" + b if a and b else (a or b or "")


def family_rename_map(family_id, base_id, tower_ids, upgrade_ids):
    """TowerFamilyModel.Rescope: old id -> familyId_old for the base id, each tower and each upgrade
    (empty familyId: no renames). Upgrade LocsKeys keep their original text."""
    if not family_id:
        return {}
    return {i: family_id + "_" + i for i in [base_id, *tower_ids, *upgrade_ids] if i}


def scoped_op(pkg, bundle, op):
    """ScopedOpId (PackageId, RootKey, OpId): what a patch conflict skips."""
    return package_id(pkg), root_key(bundle), op.get("id")


def site_name(op):
    """The member an OpSite names: the op's path with segments, else its last dotted part
    (TryNavigateToLeaf's leaf), as written (ProtectedFields and patch conflicts key on it)."""
    path = op["path"]
    return path if isinstance(op.get("segments"), list) and op["segments"] else path.split(".")[-1]


def locate(model, rec, op, engine, setters, where):
    """PackageApplier.TryLocateOp for a Set / Inc / Mul: (owner record, field). TryLocateField:
    an op with segments walks them from the anchor (TryNavigateBySegments: exact, no guid index,
    so a list element is found by its own guid only) and names one member of the node it ends
    on; an op without segments takes its dotted path (TryNavigateToLeaf). A Set whose last
    segment selects an element of the list its path names replaces that element instead
    (TryLocateElement)."""
    path = op["path"]
    segs = op.get("segments")
    if isinstance(segs, list) and segs:
        last = segs[-1]
        if (op_name(op.get("op", "Set")) == "Set" and isinstance(last, dict) and last.get("whereIndex") is not None
                and last.get("member") == path):
            raise Unsupported(f"{where}: replaces a list element (not supported yet)")
        if engine is None:
            raise Unsupported(f"{where}: segments need the model's types")
        node = engine.navigate(rec, segs, None, where)
        if node is None:
            raise Unsupported(f"{where}: its trail doesn't resolve on this game data")
        return _leaf(node, path, engine, setters, where)
    parts = path.split(".")
    for p in parts[:-1]:
        rec = _step(model, rec, p)
    if not isinstance(rec, dict) or not isinstance(rec.get("f"), dict):
        raise Unsupported(f"{where}: no such field")
    return _leaf(rec, parts[-1], engine, setters, where)


def _leaf(node, name, engine, setters, where):
    """WriteLeaf's member for `name` on `node`: (node, field, decoded key). A name that is no field
    of the node's type but a writable property FindPropertyForLeaf finds is written through it:
    PROPERTY_LEAVES' field (other properties are refused). The decoded key comes from
    decoded_key (None: a member the decoded data doesn't hold)."""
    chains = engine.chains if engine is not None else {}
    fields = engine.info.get(node.get("type"), {}) if engine is not None else {}
    field = name
    if name not in fields and name not in node["f"]:
        field = property_leaf(chains, node, name)
        if field is None:
            if name in (setters or {}).get(node.get("type"), ()):
                raise Unsupported(f"{where}: writes the property '{name}' (not supported yet)")
            raise Unsupported(f"{where}: no such field")
    key, _ = decoded_key(chains, node, field)
    if key is not None and key not in node["f"]:
        raise Unsupported(f"{where}: no such field")
    return node, field, key


def apply(pkg, model, model_fields=None, undo=None, setters=None, protected=None, chains=None, info=None,
          stored=None, engine=None, skips=None, removes=None):
    """Applies the package's patch operations (in order) to `model`; returns failures. Each write
    appends (field dict, name, old value) to `undo`. model_fields / setters: decoded type name ->
    declared field names / property names with a setter (None: not checked). `protected` collects
    (node, field) of every Set / Inc / Mul whose patch set anchors on an entity (ProtectedFields:
    the package's modifier rules leave those alone, written or not); `chains` (type -> ancestor
    full names) tells entities apart; `info` (type -> field -> (declaring type, type)) finds
    derived fields; `stored` (decoded type -> reliably named fields, None: unchecked) guards
    against guessed names; `engine` (a RuleEngine on `model`) walks segments; `skips` holds the
    ScopedOpIds a later mod's op on the same field takes over (RuntimeModService.AddOpConflict).
    `removes` collects the package's Remove ops (pkg, bundle, patch set, op) for
    apply_removes after every package; None: they run at the end of this call."""
    failed = []
    if engine is None and chains is not None and info is not None:
        engine = RuleEngine(model, chains, info, setters, None, stored)
    deferred = [] if removes is None else removes
    failed += _apply_ops(pkg, model, model_fields, undo, setters, protected, chains, info, stored, engine, skips,
                         deferred)
    if engine is not None:
        engine.invalidate_index()  # ForgetGuidIndexWhereNodesChanged (a patch Add changed nodes)
    if removes is None and not failed and deferred:
        failed += apply_removes(deferred, model, engine, undo)
    return failed


def _apply_ops(pkg, model, model_fields, undo, setters, protected, chains, info, stored, engine, skips, deferred):
    failed = []
    for bundle, ps, op in operations(pkg):
        if not isinstance(op, dict):
            continue
        kind = op_name(op.get("op", "Set"))
        if kind in NOOP_OPS or op.get("path") is None or op.get("path") == "":
            continue  # nothing happens in the game (TryLocateOp fails / no transform op)
        text = str((ps.get("selector") or {}).get("guid") or "").lower()
        node = model.by_guid.get(text)
        if node is None:  # a node an earlier Add of this package recorded with that guid text
            node = model.mod_nodes.get((package_id(pkg), text))
        clone = clone_root_node(model, bundle, text)
        if clone is not None:  # a cloned round set's one target: the clone, not the shipped source
            node = clone
        sel = ps.get("selector") or {}
        if (node is None and not text and sel.get("isSingleton") is True and ps.get("type") == "RoundSetModel"
                and str(bundle.get("rootType") or "").lower() == "roundsetmodel"):
            node = model.round_roots.get(bundle.get("rootId"))  # the root itself (ResolveRoot)
        where = f"{op.get('path')} on {ps.get('type') or 'node'} {(ps.get('selector') or {}).get('guid')}"
        if (node is None and not text and sel.get("isSingleton") is True and ps.get("type") == "TowerFamilyModel"
                and is_family_bundle(bundle) and kind == "Set"):
            # the family model itself (its displayName): kept for the shop entry, not a node of the decoded model
            model.family_ops.setdefault(bundle.get("rootId"), {})[op["path"]] = op.get("value")
            continue
        if clone is not None and kind == "Set" and op.get("path") == "name":
            continue  # the clone's label (HGV "troll rounds"): the set stays selectable under its rootId
        if kind == "Remove":
            # ApplyInOrder hands its Removes back (RemovesIn); they run after every package
            # (ApplyDeferredRemoves). An op whose trail doesn't end in a list element fails.
            if names_list_element(op):
                deferred.append((pkg, bundle, ps, op))
            continue
        if kind == "Add" and op.get("value") is None:
            continue  # "Missing add value"
        if kind == "Add":
            why = add_refusal(op)
            if why or engine is None or node is None:
                failed.append(f"{where}: {why or ('no shipped node has that guid' if node is None else 'Adds need the model types')}")
                continue
            try:
                patch_add(engine, pkg, model.objs[node], op, undo, where)
            except Unsupported as e:
                failed.append(str(e))
            continue
        if kind not in EXACT_OPS:
            failed.append(f"{where}: {kind} operations aren't supported yet")
            continue
        if node is None:
            failed.append(f"{where}: no shipped node has that guid")
            continue
        try:
            rec, leaf, key = locate(model, model.objs[node], op, engine, setters, where)
        except Unsupported as e:
            failed.append(str(e))
            continue
        f = rec["f"]
        if leaf in IDENTITY:
            failed.append(f"{where}: no such field")
            continue
        if key is None:  # (ArcEmissionModel's SliceSize: the refresh's set_count recomputes it)
            if protected is not None and entity_kind_of(model.objs[node], chains) is not None:
                protected.add((rec.get("i"), site_name(op)))
            continue
        if not decoded_key(chains, rec, leaf)[1] and not _stored(stored, rec, key) and not _through_property(
                setters, rec, key):
            failed.append(f"{where}: the decoded data doesn't name that field for sure")
            continue
        old = f[key]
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
        cls = value_class(((info or {}).get(t) or {}).get(leaf, (None, None))[1], getattr(engine, "enums", ()))
        if cls in ("string", "asset", "enum"):
            if kind != "Set":
                failed.append(f"{where}: {kind} of a {cls} field (not supported yet)")
                continue
            try:
                converted = convert_leaf(op.get("value"), cls, where)
            except Unsupported as e:
                failed.append(str(e))
                continue
            if cls == "enum" and (not isinstance(old, int) or isinstance(old, bool)):
                failed.append(f"{where}: the decoded enum isn't a whole number")
                continue
            if protected is not None and entity_kind_of(model.objs[node], chains) is not None:
                protected.add((rec.get("i"), site_name(op)))
            if skips and op.get("id") and scoped_op(pkg, bundle, op) in skips:
                continue
            if undo is not None:
                undo.append((f, key, old))
            f[key] = converted
            refresh(rec, leaf, chains, info, undo, stored)  # DerivedFields.Refresh
            continue
        if not isinstance(old, (int, float)) or (isinstance(old, bool) and kind != "Set"):
            failed.append(f"{where}: not a number or true/false field")
            continue
        if not isinstance(op.get("value"), (int, float)):
            failed.append(f"{where}: a {type(op.get('value')).__name__} written to a number field (not supported yet)")
            continue
        if protected is not None and entity_kind_of(model.objs[node], chains) is not None:
            protected.add((rec.get("i"), site_name(op)))  # ProtectedFields.AddFieldOf: the OpSite's member
        if skips and op.get("id") and scoped_op(pkg, bundle, op) in skips:
            continue  # "A later mod edits the same place. The last mod to load wins."
        value = op["value"]
        if kind == "Set":
            new = value
            CONSTANT_WRITES.add((id(f), key))
        elif kind == "Inc":
            new = float(old) + float(value)
        else:
            new = float(old) * float(value)
        try:
            converted = _convert(old, new if not isinstance(old, bool) else bool(new))
            if undo is not None:
                undo.append((f, key, old))
            f[key] = converted
            refresh(rec, leaf, chains, info, undo, stored)  # DerivedFields.Refresh
        except (ValueError, Unsupported) as e:
            failed.append(f"{where}: {e}")
    return failed


def post_mode_values(model, modded):
    """A bloon's speed / maxHealth a package Set, for after the game mode's own changes.
    VERIFIED-DECOMP: RuntimeModService.GameLoad applies a run's packages in two phases,
    BeforeGameMods @0x180606eb0 (PackageApply.Run phase 0) and AfterGameMods @0x180606c70 (phase 1);
    ModApplyPhases.PhaseOf @0x1805ed640 / @0x1805ed560 puts a change in phase 0 only when its
    entity kind FeedsGameMods (ModifierResolver's kinds, .cctor @0x1806591b0: only Knowledge) or
    it changes knowledge links, and its root is the GameModel. So a Bloon change lands after the
    difficulty's GlobalSpeedModModel (Hard x1.25) and BloonHealthModel: a Set value is final
    (recording btd6mod_gxe_red_dart: Red Set to speed 1 moves 1/60 a frame on Hard). A Mul / Inc
    on top of the shipped value isn't marked (HYPOTHESIS: a Mul commutes with the mode's x;
    an Inc after the mode's x is left as before). RRBTD6_NO_POSTMODE (game.rs) skips it."""
    bloons = modded.get("bloons") or {}
    for rec in model.objs.values():
        if rec.get("type") != "BloonModel":
            continue
        f = rec["f"]
        out = {k: f[k] for k in ("speed", "maxHealth") if (id(f), k) in CONSTANT_WRITES and k in f}
        b = bloons.get(f.get("id"))
        if out and isinstance(b, dict):
            b["postMode"] = out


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


def entity_type_of(rule):
    """ModifierResolver.EntityTypeOf(rule): the target's entityType; a missing one is Tower."""
    t = rule.get("target")
    et = t.get("entityType") if isinstance(t, dict) else None
    return "Tower" if et is None else et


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
# Game members whose decoded key differs (section "Guessed field names"): (base type, member) ->
# the decoded key, None when the decoded data doesn't hold the member. ArcEmissionModel's loader
# (Set_v_ArcEmissionModel_Fields) stores its last read, an i32, by reflection; the only int field of
# that window is Count (field_offsets: SliceSize float @72, Count int @76), which name_records
# guessed as "SliceSize". The real SliceSize (and offsetStart) is what set_count derives: not
# serialized, recomputed by every write's DerivedFields refresh.
KEY_ALIASES = {(ARC, "Count"): "SliceSize", (ARC, "SliceSize"): None}
# Writable properties PackageApplier.FindPropertyForLeaf finds for a patch leaf that names no field
# (GetProperty(name, Instance | Public | NonPublic), case-sensitive): (base type, property) -> the
# field its getter reads and its setter stores. ArcEmissionModel.get_count = `mov eax, [rcx+0x4c]`
# (Count); set_count stores Count, then the slice recompute; set_sliceSize stores SliceSize (NaN ->
# 0), which the refresh's set_count recompute then overwrites.
PROPERTY_LEAVES = {(ARC, "count"): "Count", (ARC, "sliceSize"): "SliceSize"}


def decoded_key(chains, rec, name):
    """(decoded key of game member `name` on `rec`, whether the alias table named it): the key
    itself for an ordinary member; KEY_ALIASES' key (None: not serialized) for a guessed one."""
    c = (chains or {}).get(rec.get("type"), ())
    for (base, member), key in KEY_ALIASES.items():
        if member == name and base in c:
            return key, True
    return name, False


def property_leaf(chains, rec, name):
    """PROPERTY_LEAVES' field for property `name` of `rec` (None: not one of them)."""
    c = (chains or {}).get(rec.get("type"), ())
    return next((f for (base, p), f in PROPERTY_LEAVES.items() if p == name and base in c), None)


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
    if decl == MODELS + "Towers.Projectiles.Behaviors.SlowModel" and field == "multiplier":
        # set_Multiplier: the field, then the runtime SlowMutator's multiplier (made from the
        # model's fields when there is none yet): nothing the data holds besides the field.
        return None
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
        # (KEY_ALIASES: ArcEmissionModel's Count is the decoded "SliceSize"; its SliceSize isn't held.)
        count_key, count_sure = decoded_key(chains, rec, count_key)
        slice_key = decoded_key(chains, rec, slice_key)[0]
        if not any(k is not None and k in f and _stored(stored, rec, k) for k in (slice_key, "offsetStart")):
            return
        count, angle = f.get(count_key), f.get("angle")
        if not (count_key in f and (count_sure or _stored(stored, rec, count_key))) or isinstance(count, bool)                 or not isinstance(count, int) or not isinstance(angle, float):
            raise Unsupported("an emission's slices from a count the decoded data doesn't name for sure")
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


# ---- structural edits ----------------------------------------------------------------------------
#
# docs/dev/OFFICIAL_MODS.md, "Removing list elements" and "Adding nodes": patch Removes run after
# every package (ApplyDeferredRemoves over InListOrder), structural Remove rules in each package's
# Structural pass (CascadeStructural -> RemoveOn -> TryRemoveCascadedNode); both end in
# TryRemoveWhere (NodeNeeds.Blocker, TryWriteWithout).

M = "Assets.Scripts.Models."
BUFF_INDICATOR = M + "GenericBehaviors.BuffIndicatorModel"


def _flag(field):
    return lambda eng, b: b["f"].get(field) is True


# NodeNeeds.cctor: (owner type, field, needed type, reader, label). Blocker: removing the owner's
# last `needed` node from `field` while a behaviour of the owner (its `behaviors` list, the removed
# ones aside) that `reader` accepts stays. The readers (<>c.<.cctor>b__11_0..2): a LineEffectModel
# (exactly) with useLineProjectileEmissionShowEffect; a BurstWeaponIncreasingArcBehaviorModel
# (exactly); a TrackTargetModel (or subclass) with useLifetimeAsDistance.
NODE_NEEDS = [
    (M + "Towers.Weapons.WeaponModel", "emission", M + "Towers.Behaviors.Emissions.LineProjectileEmissionModel",
     lambda eng, b: eng._exactly(b, M + "Towers.Weapons.Behaviors.LineEffectModel")
     and b["f"].get("useLineProjectileEmissionShowEffect") is True, "LineEffectModel"),
    (M + "Towers.Weapons.WeaponModel", "emission", M + "Towers.Behaviors.Emissions.RandomArcEmissionModel",
     lambda eng, b: eng._exactly(b, M + "Towers.Weapons.Behaviors.BurstWeaponIncreasingArcBehaviorModel"),
     "BurstWeaponIncreasingArcBehaviorModel"),
    (M + "Towers.Projectiles.ProjectileModel", "behaviors", M + "Towers.Projectiles.Behaviors.TravelStraitModel",
     lambda eng, b: eng._is(b, M + "Towers.Projectiles.Behaviors.TrackTargetModel")
     and b["f"].get("useLifetimeAsDistance") is True, "TrackTargetModel"),
]
_EXPORTED = None
# Types build_game_data.py reads through a field without naming them: every WeaponModel of an
# attack's `weapons`, the plain SingleEmissionModel (emission_kind's default), a bloon's
# `damageDisplayStates` (DamageStateModel -> damage_models), and the targeting loop's
# "Target" + First / Last / Close / Strong prefixes.
READ_THROUGH_FIELDS = {"WeaponModel", "SingleEmissionModel", "DamageStateModel"}
READ_PREFIXES = ("TargetFirst", "TargetLast", "TargetClose", "TargetStrong")


def exported_types():
    """What tools/assets/build_game_data.py reads, from its source: (type names it compares types
    with, prefixes / suffixes / parts it matches types by). A node of another type added or
    removed changes the game but not RustTD6, so such an edit is refused."""
    global _EXPORTED
    if _EXPORTED is None:
        try:
            with open(os.path.join(HERE, "build_game_data.py"), encoding="utf-8") as f:
                src = f.read()
        except OSError:
            src = ""
        names = set(re.findall(r"[\"']([A-Z][A-Za-z0-9_]*Model)[\"']", src)) | READ_THROUGH_FIELDS
        pre, suf = set(READ_PREFIXES), set()
        for kind, args in re.findall(r"\[\"type\"\]\.(startswith|endswith)\(\(?((?:\s*\"[A-Za-z0-9_]+\"\s*,?)+)\)?\)", src):
            (pre if kind == "startswith" else suf).update(re.findall(r"\"([A-Za-z0-9_]+)\"", args))
        parts = set(re.findall(r"\"([A-Za-z0-9_]+)\" in \w+\[\"type\"\]", src))
        _EXPORTED = (frozenset(names), tuple(sorted(pre)), tuple(sorted(suf)), tuple(sorted(parts)))
    return _EXPORTED


# Gameplay fields build_game_data.py never reads (tools/assets/mod_read_audit.py over the 41 real
# mods, 2026-12-17: written by a mod, never looked at while compiling, and the field name is nowhere
# in build_game_data.py). A write to one compiles to no change, so without this check the mod
# imported as exact while RustTD6 ignored part of it. Knowledge mod models (*ModModel) are baked
# at extraction (apply_mk.py), so a mod's change to them never reaches the game data either.
# Visual-only fields (displays, displayScale) are not listed: docs/dev/research/mods-import.md.
UNREAD_FIELDS = {
    ("AbilityModel", "additionalCharges"), ("TowerModel", "ignoreStun"), ("MonkeyBoostModel", "rateScale"),
    ("DartTimeModel", "bloonSpeed"), ("DartTimeModel", "towerAttackSpeed"), ("ThriveModel", "cashScale"),
    ("FreezeModel", "percentChanceToFreeze"), ("FreezeModel", "enablePercentChanceToFreeze"),
    ("UpgradeCostModModel", "amountReduced"), ("StartingShieldModModel", "startingShield"),
    ("StartingShieldModModel", "shieldPerRound"), ("EmissionArcCountModModel", "additionalCount"),
    ("SimTowerDiscountModModel", "subtraction"), ("ProjectileRangePercentageModModel", "percentIncrease"),
    ("SlowModifierModModel", "slowModifier"),
}


def unread_writes(model, undo):
    """'<Type>.<field>' for every logged write that changed an UNREAD_FIELDS field of a node."""
    if not undo:
        return []
    owner = {id(o.get("f")): o for o in model.objs.values() if isinstance(o.get("f"), dict)}
    out = set()
    for d, k, old in undo:
        o = owner.get(id(d))
        if o is None:
            continue
        short = str(o.get("type", "")).rsplit(".", 1)[-1]
        if (short, k) in UNREAD_FIELDS and (old is ABSENT or d.get(k, ABSENT) != old):
            out.add(f"{short}.{k}")
    return sorted(out)


def reads_type(decoded_type, exported=None):
    """build_game_data.py reads nodes of this decoded type (its short name, or the full name with
    underscores when the short one is shared)."""
    names, pre, suf, parts = exported or exported_types()
    return (decoded_type in names or decoded_type.startswith(pre) or decoded_type.endswith(suf)
            or any(p in decoded_type for p in parts))


def names_list_element(op):
    """PackageApplier.NamesListElement: the op's last segment names the op's path (ordinal) and
    selects an element (a guid, a whereEquals or a whereIndex)."""
    segs = op.get("segments") if isinstance(op, dict) else None
    if not isinstance(segs, list) or not segs or not isinstance(segs[-1], dict):
        return False
    last = segs[-1]
    path = op.get("path")
    if not isinstance(path, str) or last.get("member") != path:
        return False
    return bool(last.get("guid")) or last.get("whereIndex") is not None or bool(last.get("whereEquals"))


def _where(ps, op):
    sel = ps.get("selector") or {}
    return f"{op.get('path')} on {ps.get('type') or 'node'} {sel.get('guid')}"


def apply_removes(deferred, model, engine, undo):
    """PackageApplier.ApplyDeferredRemoves(InListOrder(removes)) after every package: each Remove
    (pkg, bundle, patch set, op; load order) is located on the model the packages left
    (TryLocateOp -> TryLocateElement) and grouped by its list (owner node, field: first
    appearance order); each group runs by index, highest first (OrderByDescending, stable), a
    second Remove of an index already taken does nothing ("An earlier Remove took this entry").
    Each is then located again (ApplyDeferredRemove): a trail an earlier Remove broke, another
    owner or another node at that index (PlacedRemove.StillNames) does nothing ("An earlier Remove
    took a node on this trail"); else ApplyOp removes that index (TryRemoveWhere). Returns
    failures (a trail that doesn't resolve on the data, before any Remove ran, is refused as for
    Set ops)."""
    if not deferred:
        return []
    if engine is None:
        return ["Remove operations need the model's types"]

    def locate(item):
        _, bundle, ps, op = item
        text = str((ps.get("selector") or {}).get("guid") or "").lower()
        if clone_root_node(model, bundle, text) is not None:
            return engine.locate_element(model.objs[clone_root_node(model, bundle, text)], op, _where(ps, op))
        node = model.by_guid.get(str((ps.get("selector") or {}).get("guid") or "").lower())
        if node is None:
            return "no shipped node has that guid"
        return engine.locate_element(model.objs[node], op, _where(ps, op))

    groups, by_site = [], {}
    try:
        for item in deferred:
            site = locate(item)
            if isinstance(site, str):
                return [f"{_where(item[2], item[3])}: its trail doesn't resolve on this game data ({site})"]
            owner, field, k = site
            items = engine._items(engine.list_value(owner, field, ""))
            node = engine._rec(items[k])
            key = (owner["i"], field)
            if key not in by_site:
                by_site[key] = []
                groups.append(by_site[key])
            by_site[key].append({"item": item, "index": k, "owner": owner["i"], "node": node["i"] if node else None})
        for group in groups:
            last = None
            for p in sorted(group, key=lambda p: -p["index"]):
                taken = p["index"] == last
                last = p["index"]
                if taken:
                    continue  # "An earlier Remove took this entry"
                site = locate(p["item"])
                if isinstance(site, str):
                    continue  # "An earlier Remove took a node on this trail"
                owner, field, k = site
                holder = engine.list_value(owner, field, "")
                node = engine._rec(engine._items(holder)[k])
                if owner["i"] != p["owner"] or (k != p["index"] if p["node"] is None
                                                else (node["i"] if node else None) != p["node"]):
                    continue  # PlacedRemove.StillNames
                engine.remove_where(owner, field, holder, lambda i, x, k=k: i == k, undo,
                                    _where(p["item"][2], p["item"][3]))
    except Unsupported as e:
        return [str(e)]
    return []


def structural_kinds(pkg):
    """The kinds of the package's enabled structural rules (ModifierApplier.HasStructural)."""
    out = set()
    for bundle in pkg.get("modifiers") or []:
        if not isinstance(bundle, dict) or bundle.get("enabled", True) is False:
            continue
        for r in bundle.get("rules") or []:
            if not isinstance(r, dict) or r.get("enabled", True) is False:
                continue
            ops = ((r.get("patch") or {}).get("operations") or [])
            op = ops[0] if ops else None
            if isinstance(op, dict) and isinstance(op.get("path"), str) and op["path"]:
                k = op_name(op.get("op", "Set"))
                if k in ("Add", "Remove", "Retype"):
                    out.add(k)
    return out


# ---- adding nodes --------------------------------------------------------------------------------
#
# From the 58.0 decompiles (docs/dev/OFFICIAL_MODS.md, "Adding nodes"). A structural Add rule:
# CascadeStructural -> AddOn -> PackageApplier.TryAddCascadedNode -> TryResolveSlot -> TryAddInSlot:
# AlreadyAdded, Seeds.MatchIn, TryPlaceRuleNode -> BuildRuleNode (Seeds.TryBuild, else
# TryInstantiateRecordedType), OpenChildCollections, TryListInsert (TrySetMember +
# ModelGraph.SyncChildDependants). A patch Add: TryLocateAdd -> AddAt -> AddToList ->
# TryInstantiateRecordedType, FillEmptyGuid, TryListInsert.

# Every builder of Seeds..cctor (Builders["<id>@1"]: Projectile<T> / Weapon<T> / Emission<T> and the
# look / knowledge / dart ones).
SEED_IDS = ("homing", "slow", "freeze", "cash", "knockback", "pushBack", "extraDamage.moab", "extraDamage.ceramic",
            "extraDamage.fortified", "extraDamage.camo", "extraDamage.lead", "bounce", "wind", "pierceRegen", "reHit",
            "acidPool", "cleanse", "dot", "cashOnPop", "emission.single", "emission.aimed", "emission.arc",
            "emission.randomArc", "emission.parallel", "emission.random", "burst", "crit", "spread", "rotateToTarget",
            "look.part", "look.attackPart", "knowledge.link", "weapon.dart", "attack.dart")
P = M + "Towers.Projectiles.Behaviors."
# Model types with a public parameterless constructor (58.0 metadata, 105 of 1,738): Activator.
# CreateInstance runs it (its field initializers aren't ported). Every other Model has none, so
# CreateInstance throws and TryInstantiateRecordedType's catch builds
# FormatterServices.GetUninitializedObject + Model.OnAfterDeserialize instead.
# Types whose public parameterless constructor is only the base Model() (58.0:
# SpawnChildrenModel..ctor() @0x1814cce60 is the same code as EffectOnPopModel..ctor()).
MODEL_CTOR_ONLY = frozenset({"SpawnChildrenModel"})
PARAMLESS = frozenset("""AbsorbTowerBuffsActionModel AddHeatActionModel AnimDamageStateModel BadImmunityModel
BloonBehaviorTriggerModel BloonDeathEffectModel BloonSpawnEffectModel BloonSpeedUpZoneModel BuffBloonSpeedModel
BuffBloonsInRadiusActionModel CarryProjectileModel ChangeGrowTypeModel ChilledBehaviorModel ColorModel
CreateEffectActionModel CreateEffectOnBloonOverTimeModel CreateEffectOnPopModel CreatePropsOnBloonActionModel
CreateSoundOnActionModel CreateSoundOnBreakArmourModel CreateSoundOnDamageArmourModel CreateSoundOnDamageBloonModel
CreateSoundOnSpawnBloonModel DamageBloonsInRadiusActionModel DamageOverTimeModel DamageStateModel
DartTimeBloonBehaviorModel DestroyOnDegradeModel DestroyProjectilesInRadiusActionModel DestroySelfActionModel
DiamondbackRushBehaviorModel DisableDisplaysOnBloonModel DistributeCashModel DrainLivesActionModel EffectOnPopModel
EmitOnDestroyModel EmitOnPopModel FireballActionModel FollowCursorModel FreezeImmunityRemovalModel
FrontierQuestModeModel GalvanizedBehaviorModel GiveCashOnPopModel GiveLifeModel GoldenBloonModel GrowBlockModel
GrowModel HealBloonActionModel HealOnTowerSellActionModel HealSelfActionModel HealthPercentTriggerModel HexModel
IgnoreDmgImmunityModel IncreaseWorthTextEffectModel KnockOutOfBoundsModel LychRushBehaviorModel
LychTombstoneSpawnActionModel MermonkeyTranceModel MinibossImmunityModel MoabBarrageBloonBehaviorModel
MoveToBossModel MoveWithAirUnitModel MoveWithAnimatorModel MoveWithWindModel MutationImunityDef
OnDamagedTriggerModel PatsBigSqueezeWindModel PauseTimeTriggerActionModel PerformActionsActionModel
PhayzeBehaviorModel PhayzeRushBehaviorModel PhayzeTimerActionModel PlayAnimTriggerActionModel PopEffectModel
ProjectileOverTimeModel PsiBloonBehaviorModel QuickEntryModel RangeReductionZoneModel ReanimateMoabsActionModel
RedirectBloonSpawnActionModel ReduceLeakDamageModel ReflectProjectilesInRadiusActionModel
RefreshHeroCooldownsOnRoundEndModel RemoveAllDotActionModel RemoveAllMutatorsActionModel RogueQuestModeModel
ScrapperBloonBehaviorModel SellTowersInRadiusActionModel SetImmuneActionModel SetInvulnerableActionModel
SetPositionActionModel SetSpeedPercentActionModel ShowDamageTextModel SlowTowersOnPopModel SpawnBloonsActionModel
SpawnChildrenModel SpawnDeathAnimModel SpawnTombstoneBloonsActionModel StunTowersInRadiusActionModel
ThrowBloonsActionModel TombstoneSpawnerModel TriggerVictoryOnBossDefeatModel WaitForSecondsActionModel
WindlashBehaviorModel WorthReductionModel""".split())


def _node(typ, name, fields, derived=(), deps=None, sure=()):
    """A node a seed builder constructs: its type (full name), the name given to its Model
    constructor, its fields (a nested _node for a model reference, ("values", [...]) for a primitive
    array, ("nodes", "array" | "list", [_node...]) for a model collection), the derived fields the
    constructor also sets that the decoded data doesn't hold, the models its constructor adds to
    childDependants (None: the list stays null), and the decoded keys whose guessed names were
    checked against the loader's reads (setter_schemas: which value each one is)."""
    return {"type": typ, "name": name, "f": fields, "derived": set(derived), "deps": deps, "sure": set(sure)}


def _homing(name):
    # Seeds.Homing: new TrackTargetModel(name, 2000, true, false, 360, true, 360, false, false, false);
    # the constructor also sets turnRatePerFrame = turnRate * (1/60f).
    return _node(P + "TrackTargetModel", name, {
        "collisionPass": 0, "distance": 2000.0, "trackNewTargets": True, "constantlyAquireNewTarget": False,
        "maxSeekAngle": 360.0, "ignoreSeekAngle": True, "turnRate": 360.0, "overrideRotation": False,
        "useLifetimeAsDistance": False, "expireOnContactTarget": False}, ("turnRatePerFrame",))


def _slow(name):
    # Seeds.Slow: new SlowModel(name, 0.5, 3, "Slow", 2, "", true, false, null, true, false, false, 0, 0,
    # false, false, false, false); lifespanFrames = (int)(3 * 60), collisionPass = applyAfterDamage ? 1 : -1.
    return _node(P + "SlowModel", name, {
        "collisionPass": -1, "overlayType": "", "multiplier": 0.5, "lifespan": 3.0, "mutationId": "Slow", "layers": 2,
        "isUnique": True, "dontRefreshDuration": False, "effectModel": None, "cascadeMutators": True,
        "removeMutatorIfNotMatching": False, "countGlueAchievement": False, "chance": 0.0, "glueLevel": 0,
        "matchLayersWithDamage": False, "dontRemoveOnBloonDegrade": False, "checkFilterBeforeApplying": False},
        ("lifespanFrames", "mutator"))


def _freeze(name):
    # Seeds.Freeze: new GrowBlockModel(name); new DamageModel(name, 1, -1, true, false, true, 5, 5,
    # false, false) (as Seeds.FreezeDamage); new FreezeModel(name, 0, 1.5, "Ice:Regular:Freeze", 2,
    # "Ice", true, grow, damage, 1, false, false, false, true): lifespanFrames = (int)(1.5 * 60),
    # collisionPass 1, _mutator null, AddChildDependant(damageModel) (not the grow block).
    grow = _node(M + "Bloons.Behaviors.GrowBlockModel", name, {})
    dmg = _node(P + "DamageModel", name, {
        "collisionPass": 0, "damage": 1.0, "maxDamage": -1.0, "distributeToChildren": True,
        "overrideDistributeBlocker": False, "createPopEffect": True, "immuneBloonProperties": 5,
        "immuneBloonPropertiesOriginal": 5, "ignoreImmunityDestroy": False, "ignoreDamageMultipliers": False})
    return _node(P + "FreezeModel", name, {
        "collisionPass": 1, "overlayType": "Ice", "speed": 0.0, "lifespan": 1.5, "mutationId": "Ice:Regular:Freeze",
        "layers": 2, "cascadeMutators": True, "growBlockModel": grow, "damageModel": dmg, "percentChanceToFreeze": 1.0,
        "enablePercentChanceToFreeze": False, "canFreezeMoabs": False, "bossImmunity": False, "applyAfterDamage": True},
        ("lifespanFrames", "_mutator"), deps=[dmg])


def _knockback(name):
    # Seeds.Knockback: new KnockbackModel(name, 0, 2, 4, 0.5, "Knockback", null): lifespanFrames =
    # (int)(0.5 * 60), collisionPass -1.
    return _node(P + "KnockbackModel", name, {
        "collisionPass": -1, "moabMultiplier": 0.0, "heavyMultiplier": 2.0, "lightMultiplier": 4.0,
        "lifespan": 0.5, "mutationId": "Knockback"}, ("lifespanFrames", "_mutator"))


def _extra_damage(tag, add):
    # <>c.<.cctor>b__129_0..4 -> Seeds.ExtraDamage(name, tag, add): new DamageModifierForTagModel(name,
    # tag, 1, add, false, false, false); tags = CommaSeperatedListToStringArray(tag) (one word: [tag]).
    def build(name):
        return _node(P + "DamageModifierForTagModel", name, {
            "collisionPass": 0, "tag": tag, "tags": ("values", [tag]), "damageMultiplier": 1.0, "damageAddative": add,
            "mustIncludeAllTags": False, "applyOverMaxDamage": False, "ignoreTag": False})
    return build


BB = M + "Bloons.Behaviors."
EM = M + "Towers.Behaviors.Emissions."
WB = M + "Towers.Weapons.Behaviors."
AB = M + "Towers.Behaviors.Attack.Behaviors."
DISPLAY = M + "GenericBehaviors.DisplayModel"
# GameData.gameEditorData (a GameEditorData asset, Assets/Data/GameData.asset's reference, in
# game_data_assets_all_*.bundle; read from the 58.0 bundle with UnityPy): the display references
# Seeds.EffectDisplay (defaultEffectDisplay, +0x328), Seeds.DotDisplay (defaultDotDisplay, +0x330) and
# Seeds.DartProjectileDisplay (dartProjectileDisplay, +0x340) read. PrefabReference guids, as the
# decoded model writes a display reference.
EDITOR_EFFECT_DISPLAY = "252e82e70578330429a758339e10fd25"
EDITOR_DOT_DISPLAY = "252e82e70578330429a758339e10fd25"
EDITOR_DART_PROJECTILE_DISPLAY = "bdbeaa256e6c63b45829535831843376"


def _cash(name):
    # Seeds.CashOnHit: new CashModel(name, 10, 10, 0, 0, false, false, false, true, false, 1, false)
    # (ProjectileBehaviorModel(name): collisionPass 0).
    return _node(P + "CashModel", name, {
        "collisionPass": 0, "minimum": 10.0, "maximum": 10.0, "bonusMultiplier": 0.0, "salvage": 0.0,
        "noTransformCash": False, "distributeSalvage": False, "forceCreateProjectile": False, "isDoubleable": True,
        "distributeBonusIncome": False, "emittedByCashEarnedMultiplier": 1.0, "isPowerCash": False})


def _push_back(name):
    # Seeds.PushBack: new PushBackModel(name, 20, "", 0, 0, 0, 0, true).
    return _node(P + "PushBackModel", name, {
        "collisionPass": 0, "pushAmount": 20.0, "tag": "", "multiplierMOAB": 0.0, "multiplierBFB": 0.0,
        "multiplierDDT": 0.0, "multiplierZOMG": 0.0, "onlyIfDamaged": True})


def _bounce(name):
    # Seeds.Bounce: new RetargetOnContactModel(name, 60, 0, 3, "Close", 0, true): distance, minDistance,
    # maxBounces, targetType = new TargetType("Close", false, false, false) (a struct at 0x50),
    # delay, delayFrames = (int)(delay * 60) (not serialized), expireIfNoTargetFound. The decoded
    # record's names after maxBounces are guesses; the loader (Set_v_RetargetOnContactModel_Fields)
    # reads f32 -> reflection (the one float field there: delay), str (targetType's id), bool ->
    # store 96 (= 0x50 + 0x10: targetType.continueToNextPriority), so "delay" is delay, "targetType"
    # the TargetType's id and the decoded "delayFrames" its continueToNextPriority.
    return _node(P + "RetargetOnContactModel", name, {
        "collisionPass": 0, "distance": 60.0, "minDistance": 0.0, "maxBounces": 3, "delay": 0.0,
        "targetType": "Close", "delayFrames": False, "expireIfNoTargetFound": True},
        sure=("delay", "targetType", "delayFrames"))


def _wind(name):
    # Seeds.BlowBack: new WindModel(name, 20, 60, 0.5, false, "", 1, "", 1, null, false, 0):
    # ProjectileBehaviorWithOverlayModel(name, overlayType), distanceScaleForTagsTagsList =
    # CommaSeperatedListToStringArray("") (empty: every decoded WindModel with "" tags holds []),
    # _mutator null (not serialized).
    return _node(P + "WindModel", name, {
        "collisionPass": 0, "overlayType": "", "distanceMin": 20.0, "distanceMax": 60.0, "chance": 0.5,
        "affectMoab": False, "distanceScaleForTags": 1.0, "distanceScaleForTagsTags": "",
        "distanceScaleForTagsTagsList": ("values", []), "speedMultiplier": 1.0, "tagFilter": None,
        "tagInclusive": False, "constantSpeed": 0.0}, ("_mutator",))


def _pierce_regen(name):
    # Seeds.PierceRegen: new RefreshPierceModel(name, 1, false); intervalFrames (not serialized).
    return _node(P + "RefreshPierceModel", name, {"collisionPass": 0, "interval": 1.0, "isBuffedByRate": False},
                 ("intervalFrames",))


def _re_hit(name):
    # Seeds.HitBloonsAgain: new ClearHitBloonsModel(name, 0.5); intervalFrames (not serialized).
    return _node(P + "ClearHitBloonsModel", name, {"collisionPass": 0, "interval": 0.5}, ("intervalFrames",))


def _acid_pool(name):
    # Seeds.AcidPool: new AcidPoolModel(name, 3, 3, 7, 5): lifespan, lifespanIfMisses (their frames
    # fields: not serialized), radiusIfMisses, pierce.
    return _node(P + "AcidPoolModel", name, {
        "collisionPass": 0, "lifespan": 3.0, "lifespanIfMisses": 3.0, "radiusIfMisses": 7.0, "pierce": 5.0},
        ("lifespanFrames", "lifespanFramesIfMisses"))


def _cleanse(name):
    # Seeds.Cleanse: new RemoveBloonModifiersModel(name, true, true, false, false, true,
    # Array.Empty<string>(), Array.Empty<string>()); the constructor sets collisionPass -1.
    return _node(P + "RemoveBloonModifiersModel", name, {
        "collisionPass": -1, "cleanseRegen": True, "cleanseCamo": True, "cleanseLead": False,
        "cleanseFortified": False, "cleanseOnlyIfDamaged": True, "bloonTagExcludeList": ("values", []),
        "bloonTagExplicitList": ("values", [])})


def _given_to_bloon(name, mutation, lifespan, overlay, node):
    # Seeds.GivenToBloon: new AddBehaviorToBloonModel(name, mutationId, lifespan, 1, null, null,
    # new BloonBehaviorModel[] { node }, overlayType, true, false, true, true, 0, true, 0, null, false,
    # 0, false): lifespanFrames and mutators (not serialized), AddChild(behaviors) +
    # AddChildDependant(null) -> childDependants [node], collisionPass = collideThisFrame ? -1 : 1.
    return _node(P + "AddBehaviorToBloonModel", name, {
        "collisionPass": -1, "overlayType": overlay, "mutationId": mutation, "layers": 1, "lifespan": lifespan,
        "filter": None, "filters": None, "behaviors": ("nodes", "array", [node]), "isUnique": True,
        "lastAppliesFirst": False, "collideThisFrame": True, "cascadeMutators": True, "glueLevel": 0,
        "applyOnlyIfDamaged": True, "stackCount": 0, "dontCopy": False, "parentDamageModel": None, "chance": 0.0,
        "dontRemoveOnBloonDegrade": False}, ("lifespanFrames", "mutators"), deps=[node])


def _dot(name):
    # Seeds.DamageOverTime: new DamageOverTimeModel(name, 1, 1, 0, 0, DotDisplay(), 4, false,
    # ObjectId.Invalid, false, 0, false, false, true, null, true) (tower, intervalFrames,
    # initialDelayFrames: not serialized), then GivenToBloon(name, "Dot:Burn", 4, "Fire", dot).
    dot = _node(BB + "DamageOverTimeModel", name, {
        "damage": 1.0, "payloadCount": 0, "immuneBloonProperties": 0, "immuneBloonPropertiesOriginal": 0,
        "interval": 1.0, "displayPath": EDITOR_DOT_DISPLAY, "displayLifetime": 4.0, "triggerImmediate": False,
        "rotateEffectWithBloon": False, "initialDelay": 0.0, "damageOnDestroy": False,
        "overrideDistributionBlocker": False, "distributeToChildren": True, "damageModifierModels": None,
        "isFireBased": True}, ("tower", "intervalFrames", "initialDelayFrames"))
    return _given_to_bloon(name, "Dot:Burn", 4.0, "Fire", dot)


def _cash_on_pop(name):
    # Seeds.CashOnPop: new GiveCashOnPopModel(name, ObjectId.Invalid, 5, 1, default(PrefabReference),
    # 5, true) (tower: not serialized), then GivenToBloon(name, "CashOnPop", 5, "", it).
    gift = _node(BB + "GiveCashOnPopModel", name, {
        "flatCashAmount": 5.0, "cashMultiplier": 1.0, "assetId": None, "lifespan": 5.0, "allowDoubleCash": True},
        ("tower",))
    return _given_to_bloon(name, "CashOnPop", 5.0, "", gift)


# Emission<T> builders get (name, the current node). BuildRuleNode (an Add) calls Seeds.TryBuild with
# no current node (null): Seeds.CountOf / AngleOf / BehaviorsOf give their defaults and the
# emission's behaviors are null (OpenChildCollections then opens them: the added node).
# TryRetypeCascadedNode passes the node it replaces: its count (Seeds.CountOf: an ArcEmissionModel
# or subclass -> Count, an exact ParallelEmissionModel / RandomEmissionModel -> count, used when > 1),
# angle (an ArcEmissionModel or subclass, or an exact RandomEmissionModel) and behaviors (any
# EmissionModel: the same array).
def _count_of(eng, cur, default):
    if cur is None:
        return default
    if eng._is(cur, EM + "ArcEmissionModel"):
        n = cur["f"].get("SliceSize")  # the decoded Count (section "Guessed field names")
    elif eng._exactly(cur, EM + "ParallelEmissionModel") or eng._exactly(cur, EM + "RandomEmissionModel"):
        n = cur["f"].get("count")
    else:
        return default
    if not isinstance(n, int) or isinstance(n, bool):
        raise Unsupported(f"a current {cur['type']} whose count isn't an int")
    return n if n > 1 else default


def _angle_of(eng, cur, default):
    if cur is not None and (eng._is(cur, EM + "ArcEmissionModel") or eng._exactly(cur, EM + "RandomEmissionModel")):
        return cur["f"].get("angle")
    return default


def _behaviors_of(eng, cur):
    """Seeds.BehaviorsOf: the current emission's behaviors (the same array: ("raw", its value))."""
    if cur is not None and eng._is(cur, EM + "EmissionModel"):
        v = cur["f"].get("behaviors")
        return None if v is None else ("raw", v)
    return None


def _single_emission(name, eng=None, cur=None):
    # Seeds.SingleEmission: new SingleEmissionModel(name, BehaviorsOf(current)) (EmissionModel(name,
    # behaviors)).
    return _node(EM + "SingleEmissionModel", name, {"behaviors": _behaviors_of(eng, cur)})


def _aimed_emission(name, eng=None, cur=None):
    # Seeds.AimedEmission: new SingleEmmisionTowardsTargetModel(name, BehaviorsOf(current), 0).
    return _node(EM + "SingleEmmisionTowardsTargetModel", name, {"behaviors": _behaviors_of(eng, cur), "offset": 0.0})


def _arc_fields(count, angle, behaviors, offset=0.0):
    # ArcEmissionModel(name, count, offset, angle, behaviors, false, false): Count, SliceSize and
    # offsetStart (set_count's recompute; not serialized). The decoded "SliceSize" is the int the
    # loader writes through reflection (Set_v_ArcEmissionModel_Fields' last read): Count.
    return {"behaviors": behaviors, "angle": angle, "offset": offset, "useProjectileRotation": False,
            "useAirUnitRotation": False, "SliceSize": count}


def _arc_emission(name, eng=None, cur=None):
    # Seeds.ArcEmission: new ArcEmissionModel(name, CountOf(current, 3), 0, AngleOf(current) ?? 30,
    # BehaviorsOf(current), false, false).
    return _node(EM + "ArcEmissionModel", name, _arc_fields(_count_of(eng, cur, 3), _angle_of(eng, cur, 30.0),
                                                            _behaviors_of(eng, cur)),
                 ("offsetStart", "Count"), sure=("SliceSize",))


def _random_arc_emission(name, eng=None, cur=None):
    # Seeds.RandomArcEmission: new RandomArcEmissionModel(name, CountOf(current, 3), 0, AngleOf ?? 30,
    # 8, 1, BehaviorsOf(current)) (the ArcEmissionModel constructor, then randomAngle, startOffset).
    return _node(EM + "RandomArcEmissionModel", name,
                 dict(_arc_fields(_count_of(eng, cur, 3), _angle_of(eng, cur, 30.0), _behaviors_of(eng, cur)),
                      randomAngle=8.0, startOffset=1.0), ("offsetStart", "Count"), sure=("SliceSize",))


def _parallel_emission(name, eng=None, cur=None):
    # Seeds.ParallelEmission: new ParallelEmissionModel(name, CountOf(current, 2), 3, 1, false,
    # BehaviorsOf(current)): offsetStart = (float)(1 - count) * spreadLength * 0.5.
    n = _count_of(eng, cur, 2)
    return _node(EM + "ParallelEmissionModel", name, {
        "behaviors": _behaviors_of(eng, cur), "spreadLength": 3.0, "yOffset": 1.0, "count": n, "linear": False,
        "offsetStart": _f32(_f32(float(_f32(1 - n)) * 3.0) * 0.5)})


def _random_emission(name, eng=None, cur=None):
    # Seeds.RandomEmission: new RandomEmissionModel(name, CountOf(current, 3), AngleOf ?? 35, 0,
    # BehaviorsOf(current), true, 0.85, 1.15, 5, false).
    return _node(EM + "RandomEmissionModel", name, {
        "behaviors": _behaviors_of(eng, cur), "angle": _angle_of(eng, cur, 35.0), "count": _count_of(eng, cur, 3),
        "startOffset": 0.0, "useSpeedMultiplier": True, "speedMultiplierMin": 0.85, "speedMultiplierMax": 1.15,
        "ejectPointRandomness": 5.0, "useMainAttackRotation": False})


def _burst(name):
    # Seeds.BurstFire: new BurstWeaponBehaviorModel(name, 0.1, 3, false): intervalFrames =
    # (int)(interval * 60f) (cvttss2si; the decoded data holds it).
    return _node(WB + "BurstWeaponBehaviorModel", name, {
        "interval": 0.1, "intervalFrames": _cvtt(_f32(_f32(0.1) * 60.0)), "count": 3, "alwaysEmptyClip": False})


def _display(name, display, layer, category, offset=(0.0, 0.0, 0.0), scale=1.0):
    # new DisplayModel(name, display, layer, category, positionOffset, scale, false, 0, false, false)
    # (animationChanges null). The loader (Set_v_DisplayModel_Fields) reads positionOffset as three
    # floats, decoded "?None@2", "?None@3", "positionOffset" (x, y, z), and the category as a u16
    # with no store, decoded "category".
    return _node(DISPLAY, name, {
        "display": display, "layer": layer, "?None@2": offset[0], "?None@3": offset[1], "positionOffset": offset[2],
        "scale": scale, "ignoreRotation": False, "animationChanges": None, "delayedReveal": 0.0, "category": category,
        "isAnimationPaused": False, "lockDisplayDelayModification": False}, sure=("?None@2", "?None@3", "category"))


def _crit(name):
    # Seeds.CriticalHits: new DisplayModel(name, EffectDisplay(), 0, (DisplayCategory)0x20, zero, 1,
    # false, 0, false, false); new CritMultiplierModel(name, 10, 8, 12, display, true):
    # AddChildDependant(display).
    display = _display(name, EDITOR_EFFECT_DISPLAY, 0, 0x20)
    return _node(WB + "CritMultiplierModel", name, {
        "damage": 10.0, "lower": 8, "upper": 12, "displayModel": display, "distributeToChildren": True}, deps=[display])


def _spread(name):
    # Seeds.RandomSpread: new RandomAngleOffsetModel(name, -5, 5).
    return _node(WB + "RandomAngleOffsetModel", name, {"minOffset": -5, "maxOffset": 5})


def _json_bool(values, key, where):
    """values.Value<bool?>(key) == true (JToken.Value<bool?>: a missing key or JSON null -> null)."""
    v = values.get(key) if isinstance(values, dict) else None
    if v is None or isinstance(v, bool):
        return v is True
    raise Unsupported(f"{where}: a seed value '{key}' that isn't true / false (JToken.Value<bool?>'s conversion "
                      "isn't ported)")


def _rotate_to_target(name, values, where, eng=None, cur=None):
    # <>c.<.cctor>b__129_5 -> Seeds.RotateToTarget(name, values): new RotateToTargetModel(name, true,
    # false, false, 0, values.Value<bool?>("tower") == true, false, false).
    return _node(AB + "RotateToTargetModel", name, {
        "onlyRotateDuringThrow": True, "useThrowMarkerHeight": False, "rotateOnlyOnThrow": False,
        "additionalRotation": 0, "rotateTower": _json_bool(values, "tower", where), "useMainAttackRotation": False,
        "ignoreMainAttackIfPaused": False})


# DisplayCategory (a ushort enum; 58.0 metadata's default values).
DISPLAY_CATEGORY = {"None": 0, "Default": 1, "Bloon": 2, "Tower": 4, "Prop": 8, "Projectile": 16, "Effect": 32,
                    "Buff": 64, "Overlay": 128, "Pet": 256}


def _enum_try_parse(text, members, bits=16):
    """Enum.TryParse<T>(text, out v) (case-sensitive): a number (first character a digit, '+' or
    '-'; it must fit the enum's underlying type), or names separated by commas OR'd together; None
    when it fails (null, empty, an unknown name)."""
    if not isinstance(text, str):
        return None
    s = text.strip()
    if not s:
        return None
    if s[0].isdigit() or s[0] in "+-":
        try:
            v = int(s)
        except ValueError:
            return None
        return v if 0 <= v < (1 << bits) else None
    v = 0
    for part in s.split(","):
        part = part.strip()
        if part not in members:
            return None
        v |= members[part]
    return v


def _json_value(values, key, kind, where):
    """values.Value<T>(key) for the seed's values object: None for a missing key, a JSON null or
    no values; else the value when it is a JSON `kind` ('string', 'int', 'number'). Other
    conversions (JToken's Convert) aren't ported."""
    v = values.get(key) if isinstance(values, dict) else None
    if v is None:
        return None
    ok = {"string": isinstance(v, str), "int": isinstance(v, int) and not isinstance(v, bool),
          "number": isinstance(v, (int, float)) and not isinstance(v, bool)}[kind]
    if not ok:
        raise Unsupported(f"{where}: a seed value '{key}' that isn't JSON {kind} (JToken.Value's conversion isn't "
                          "ported)")
    return float(v) if kind == "number" else v


def _look_part(name, values, where, eng=None, cur=None):
    # <>c.<.cctor>b__129_6 / _7 -> Seeds.DisplayPart(name, current, values): display =
    # new PrefabReference(values.Value<string>("display")), layer = Value<int?>("layer") ?? -1,
    # category = Enum.TryParse<DisplayCategory>(Value<string>("category")) else Tower (4),
    # positionOffset = new Vector3(offset[0..2]) when values["offset"] is a JArray of 3+ (else
    # zero), scale = Value<float?>("scale") ?? 1; new DisplayModel(name, display, layer, category,
    # positionOffset, scale, false, 0, false, false).
    display = _json_value(values, "display", "string", where)
    layer = _json_value(values, "layer", "int", where)
    cat = _enum_try_parse(_json_value(values, "category", "string", where), DISPLAY_CATEGORY)
    off = values.get("offset") if isinstance(values, dict) else None
    offset = (0.0, 0.0, 0.0)
    if isinstance(off, list) and len(off) >= 3:
        if not all(isinstance(x, (int, float)) and not isinstance(x, bool) for x in off[:3]):
            raise Unsupported(f"{where}: a seed offset that isn't three numbers (JToken.Value's conversion isn't ported)")
        offset = tuple(float(x) for x in off[:3])
    scale = _json_value(values, "scale", "number", where)
    return _display(name, display, -1 if layer is None else layer, 4 if cat is None else cat, offset,
                    1.0 if scale is None else scale)


FILTERS = M + "Towers.Filters."


def _numbered(name, values, where):
    """Seeds.NumberedName: name + values.Value<int?>("number") (Nullable<int>.ToString: "" for null)."""
    n = _json_value(values, "number", "int", where)
    return name + ("" if n is None else str(n))


def _invisible_filter(name):
    # new FilterInvisibleModel(name, true, false).
    return _node(FILTERS + "FilterInvisibleModel", name, {"isActive": True, "ignoreBroadPhase": False})


def _dart_weapon(name):
    # Seeds.DartWeapon(name) (58.0 disassembly; every node is given the same name):
    #   behaviors = new Model[4] {
    #     new DamageModel(name, 1, 0, true, false, true, 0x11, 0x11, false, false),
    #     new TravelStraitModel(name, 300, 0.25) (speedFrames, lifespanFrames: not serialized),
    #     new ProjectileFilterModel(name, new FilterModel[] { FilterInvisibleModel(name, true, false) })
    #       (AddChild(filters)),
    #     new DisplayModel(name, DartProjectileDisplay(), 0, Projectile (0x10), zero, 1, false, 0, false, false) };
    #   projectile = new ProjectileModel(DartProjectileDisplay(), name, 2, 0, 2, 0, behaviors,
    #     new FilterModel[] { FilterInvisibleModel(name, true, false) }, false, false, false, 1, new int[1],
    #     false, 0, false, false, null, null, false): Model(id); checkCollisionIntervalFrames (not
    #     serialized); AddChild(behaviors), AddChild(filters); canCollideWithBloons = no FilterAllModel
    #     in filters; hasDamageModifiers = GetChild<DamageModifierModel>() != null (on the 58.0 decode
    #     it is true exactly where a DamageModifierModel is a child);
    #   new WeaponModel(name, 1, 0.95, projectile, -0.8, 18.3, 7, 0.1, false, false,
    #     new SingleEmissionModel(name, null), null, false, false, 0, false, false, false): modelName =
    #     name, the frames fields (not serialized), AddChild(null), AddChildDependant(projectile),
    #     AddChildDependant(emission).
    dmg = _node(P + "DamageModel", name, {
        "collisionPass": 0, "damage": 1.0, "maxDamage": 0.0, "distributeToChildren": True,
        "overrideDistributeBlocker": False, "createPopEffect": True, "immuneBloonProperties": 0x11,
        "immuneBloonPropertiesOriginal": 0x11, "ignoreImmunityDestroy": False, "ignoreDamageMultipliers": False})
    travel = _node(P + "TravelStraitModel", name, {"collisionPass": 0, "speed": 300.0, "lifespan": 0.25},
                   ("speedFrames", "lifespanFrames"))
    inv = _invisible_filter(name)
    pfilter = _node(P + "ProjectileFilterModel", name, {"collisionPass": 0, "filters": ("nodes", "array", [inv])},
                    deps=[inv])
    display = _display(name, EDITOR_DART_PROJECTILE_DISPLAY, 0, DISPLAY_CATEGORY["Projectile"])
    inv2 = _invisible_filter(name)
    behaviors = [dmg, travel, pfilter, display]
    proj = _node(M + "Towers.Projectiles.ProjectileModel", name, {
        "display": EDITOR_DART_PROJECTILE_DISPLAY, "id": name, "maxPierce": 0.0, "pierce": 2.0, "scale": 1.0,
        "ignoreBlockers": False, "usePointCollisionWithBloons": False, "canCollisionBeBlockedByMapLos": False,
        "filters": ("nodes", "array", [inv2]), "behaviors": ("nodes", "array", behaviors),
        "collisionPasses": ("values", [0]), "canCollideWithBloons": True, "radius": 2.0, "vsBlockerRadius": 0.0,
        "hasDamageModifiers": False, "dontUseCollisionChecker": False, "checkCollisionInterval": 0.0,
        "ignoreNonTargetable": False, "ignorePierceExhaustion": False, "saveId": None, "displayModel": None,
        "cantCreateSubProjectiles": False}, ("checkCollisionIntervalFrames",), deps=behaviors + [inv2])
    emission = _node(EM + "SingleEmissionModel", name, {"behaviors": None})
    return _node(M + "Towers.Weapons.WeaponModel", name, {
        "animation": 1, "animationOffset": 0.1, "emission": emission, "ejectX": -0.8, "ejectY": 18.3, "ejectZ": 7.0,
        "projectile": proj, "fireWithoutTarget": False, "fireBetweenRounds": False, "behaviors": None, "rate": 0.95,
        "useAttackPosition": False, "startInCooldown": False, "customStartCooldown": 0.0, "animateOnMainAttack": False,
        "storeTargetOnAnimationStart": False, "isStunned": False, "modelName": name},
        ("animationOffsetFrames", "rateFrames", "customStartCooldownFrames"), deps=[proj, emission])


def _weapon_dart(name, values, where, eng=None, cur=None):
    # <>c.<.cctor>b__129_9: Seeds.DartWeapon(Seeds.NumberedName(name, values)).
    return _dart_weapon(_numbered(name, values, where))


def _attack_dart(name, values, where, eng=None, cur=None):
    # <>c.<.cctor>b__129_10 (Seeds.DartAttack inlined), name = NumberedName(name, values):
    # new AttackModel(name, new WeaponModel[] { DartWeapon(name) }, 32, new Model[6] {
    #   new RotateToTargetModel(name, true, false, false, 0, true, false, false),
    #   new AttackFilterModel(name, new FilterModel[] { FilterInvisibleModel(name, true, false) }),
    #   new TargetFirstPrioCamoModel / TargetLastPrioCamoModel / TargetClosePrioCamoModel /
    #     TargetStrongPrioCamoModel(name, isSelectable true, isOnSubTower false, false) },
    #   null, 0, 0, 0, false, false, 0, true, 0, false, false, false): AddChildDependant(null
    #   targetProvider), AddChild(behaviors), AddChild(weapons).
    name = _numbered(name, values, where)
    weapon = _dart_weapon(name)
    rotate = _node(AB + "RotateToTargetModel", name, {
        "onlyRotateDuringThrow": True, "useThrowMarkerHeight": False, "rotateOnlyOnThrow": False,
        "additionalRotation": 0, "rotateTower": True, "useMainAttackRotation": False,
        "ignoreMainAttackIfPaused": False})
    inv = _invisible_filter(name)
    afilter = _node(AB + "AttackFilterModel", name, {"filters": ("nodes", "array", [inv])}, deps=[inv])
    targets = [_node(AB + t, name, {"isOnSubTower": False, "cantPrioritiseCamoOverride": False, "isSelectable": True})
               for t in ("TargetFirstPrioCamoModel", "TargetLastPrioCamoModel", "TargetClosePrioCamoModel",
                         "TargetStrongPrioCamoModel")]
    behaviors = [rotate, afilter] + targets
    return _node(M + "Towers.Behaviors.Attack.AttackModel", name, {
        "weapons": ("nodes", "array", [weapon]), "behaviors": ("nodes", "array", behaviors), "range": 32.0,
        "targetProvider": None, "offsetX": 0.0, "offsetY": 0.0, "offsetZ": 0.0, "attackThroughWalls": False,
        "fireWithoutTarget": False, "framesBeforeRetarget": 0, "addsToSharedGrid": True, "sharedGridRange": 0.0,
        "drawRangeCircle": False, "disableOnCreate": False, "fixedRange": False}, deps=behaviors + [weapon])


def _knowledge_link(name, values, where, eng=None, cur=None):
    # <>c.<.cctor>b__129_8 (Seeds.LinkToKnowledge inlined): knowledge = values.Value<string>
    # ("knowledge"); null or empty -> null ("Seed '{0}' built nothing": a miss); else
    # new ApplyModModel(name, knowledge, ""), whose constructor sets name again through set_name
    # (String.Intern: no TypeName_ prefix).
    knowledge = _json_value(values, "knowledge", "string", where)
    if not knowledge:
        return None
    spec = _node(M + "Towers.Mods.ApplyModModel", name, {"mod": knowledge, "target": ""})
    spec["raw_name"] = True
    return spec


def _links_knowledge(eng, rec, values):
    """Seeds.LinksKnowledge: an exact ApplyModModel whose mod is the seed's values.Value<string>
    ("knowledge") (string equality; both null: equal)."""
    if not eng._exactly(rec, M + "Towers.Mods.ApplyModModel"):
        return False
    v = values.get("knowledge") if isinstance(values, dict) else None
    return rec["f"].get("mod") == (v if isinstance(v, str) else None)


def _one(typ):
    """Seeds.One<T>: the node's exact type is T."""
    return lambda eng, rec, values: eng._exactly(rec, typ)


def _one_for_tag(tag):
    """Seeds.OneForTag: an exact DamageModifierForTagModel whose tag equals it (ordinal)."""
    return lambda eng, rec, values: eng._exactly(rec, P + "DamageModifierForTagModel") and rec["f"].get("tag") == tag


def _one_given(typ):
    """Seeds.OneGiven<T>: an exact AddBehaviorToBloonModel whose behaviors hold a node of exactly
    type T (Array.Exists with <>c__58`1.<OneGiven>b__58_0: x.GetType() == typeof(T))."""
    def match(eng, rec, values):
        if not eng._exactly(rec, P + "AddBehaviorToBloonModel"):
            return False
        held = eng._value(rec["f"].get("behaviors"))
        return any(eng._exactly(eng._rec(x), typ) for x in (eng._items(held) if isinstance(held, (dict, list)) else ()))
    return match


def _plain(build):
    """Projectile<T> / Weapon<T>: the builder takes the name only (the seed's values and the
    current node unused)."""
    return lambda name, values, where, eng=None, cur=None: build(name)


def _emission(build):
    """Emission<T>: build(name, the current node) (the seed's values unused)."""
    return lambda name, values, where, eng=None, cur=None: build(name, eng, cur)


def _no_match(eng, rec, values):
    """Emission<T> and the look / dart seeds have no matcher: MatchIn holds nothing."""
    return False


# Ported builders: id -> (build(name, values, where), matches(engine, record)). The slot the rule
# names decides where the node goes (a list: appended; a single node: replaced, TryAddSingleNode).
SEEDS = {
    "homing": (_plain(_homing), _one(P + "TrackTargetModel")),
    "slow": (_plain(_slow), _one(P + "SlowModel")),
    "freeze": (_plain(_freeze), _one(P + "FreezeModel")),
    "cash": (_plain(_cash), _one(P + "CashModel")),
    "knockback": (_plain(_knockback), _one(P + "KnockbackModel")),
    "pushBack": (_plain(_push_back), _one(P + "PushBackModel")),
    "extraDamage.moab": (_plain(_extra_damage("Moabs", 3.0)), _one_for_tag("Moabs")),
    "extraDamage.ceramic": (_plain(_extra_damage("Ceramic", 3.0)), _one_for_tag("Ceramic")),
    "extraDamage.fortified": (_plain(_extra_damage("Fortified", 2.0)), _one_for_tag("Fortified")),
    "extraDamage.camo": (_plain(_extra_damage("Camo", 2.0)), _one_for_tag("Camo")),
    "extraDamage.lead": (_plain(_extra_damage("Lead", 2.0)), _one_for_tag("Lead")),
    "bounce": (_plain(_bounce), _one(P + "RetargetOnContactModel")),
    "wind": (_plain(_wind), _one(P + "WindModel")),
    "pierceRegen": (_plain(_pierce_regen), _one(P + "RefreshPierceModel")),
    "reHit": (_plain(_re_hit), _one(P + "ClearHitBloonsModel")),
    "acidPool": (_plain(_acid_pool), _one(P + "AcidPoolModel")),
    "cleanse": (_plain(_cleanse), _one(P + "RemoveBloonModifiersModel")),
    "dot": (_plain(_dot), _one_given(BB + "DamageOverTimeModel")),
    "cashOnPop": (_plain(_cash_on_pop), _one_given(BB + "GiveCashOnPopModel")),
    "emission.single": (_emission(_single_emission), _no_match),
    "emission.aimed": (_emission(_aimed_emission), _no_match),
    "emission.arc": (_emission(_arc_emission), _no_match),
    "emission.randomArc": (_emission(_random_arc_emission), _no_match),
    "emission.parallel": (_emission(_parallel_emission), _no_match),
    "emission.random": (_emission(_random_emission), _no_match),
    "burst": (_plain(_burst), _one(WB + "BurstWeaponBehaviorModel")),
    "crit": (_plain(_crit), _one(WB + "CritMultiplierModel")),
    "spread": (_plain(_spread), _one(WB + "RandomAngleOffsetModel")),
    "rotateToTarget": (_rotate_to_target, _one(AB + "RotateToTargetModel")),
    "look.part": (_look_part, _no_match),
    "look.attackPart": (_look_part, _no_match),
    "knowledge.link": (_knowledge_link, _links_knowledge),
    "weapon.dart": (_weapon_dart, _no_match),
    "attack.dart": (_attack_dart, _no_match),
}


def seed_ref(value):
    """SeedReference.TryRead: a JSON object with a "seed" member (its text: the id; "version" read
    as an int, else 0; "values" when an object). (id, version, values), or None when there is no
    seed or its id is empty."""
    if not isinstance(value, dict) or "seed" not in value:
        return None
    v = value["seed"]
    if v is None:
        text = ""
    elif isinstance(v, bool):
        text = "True" if v else "False"
    elif isinstance(v, (str, int)):
        text = str(v)
    else:
        raise Unsupported("a seed id that isn't text")
    if not text:
        return None
    ver = _try_int(value["version"]) if value.get("version") is not None else None
    return text, ver or 0, value.get("values") if isinstance(value.get("values"), dict) else None


def _builder(seed):
    """Seeds.BuilderOf: the builder of '<id>@<version>' (None: "not in this game build"); a builder
    the game has but the import doesn't port raises Unsupported."""
    sid, ver, _ = seed
    if ver != 1 or sid not in SEED_IDS:
        return None
    if sid not in SEEDS:
        raise Unsupported(f"seed '{sid}' isn't ported yet ({UNPORTED.get(sid, 'its builder')})")
    return SEEDS[sid]


# Every builder of Seeds..cctor is ported (SEEDS); UNPORTED names any that isn't.
UNPORTED = {}


def _recorded_names(value):
    """PackageApplier.ReadTypeNames from a recorded TypeHint object: (fullName, name), or None."""
    if not isinstance(value, dict) or "seed" in value:
        return None
    full, name = value.get("fullName"), value.get("name")
    full = full if isinstance(full, str) and full else None
    name = name if isinstance(name, str) and name else None
    return (full, name) if full or name else None


def add_value_reasons(value, rule):
    """check(): why an Add's value can't be imported (empty: it can, if it resolves on the data)."""
    if value is None:
        return []  # "Missing add value" / "the op carries no value": nothing happens
    try:
        seed = seed_ref(value)
        if seed is not None:
            if not rule:
                return ["a patch Add of a seed isn't supported (AddToList has no seed builder)"]
            _builder(seed)
            return []
    except Unsupported as e:
        return [str(e)]
    if not rule and isinstance(value, str):
        return []  # AddToList: a text appended to a list of strings (patch_add)
    if _recorded_names(value) is None:
        return ["an Add of a value that isn't a seed or a recorded type isn't supported yet"]
    return []


def add_refusal(op):
    """Why an Add patch op can't be imported, or None."""
    why = add_value_reasons(op.get("value"), rule=False)
    return why[0] if why else None


def _elem_type(typ):
    """The element type and container kind of a field type: 'X[]' (array) or List`1<X> (list)."""
    if not isinstance(typ, str):
        return None, None
    if typ.endswith("[]"):
        return typ[:-2], "array"
    m = re.fullmatch(r"System\.Collections\.Generic\.List`1<(.+)>", typ)
    return (m.group(1), "list") if m else (None, None)


def _short(full):
    return full.split(".")[-1].split("/")[-1]


def _alias(engine, full):
    """The decoded type name of a type: its short name, or the full one with underscores when
    another Model type has the same short name."""
    short = _short(full)
    if sum(1 for t in _model_types(engine) if _short(t) == short) == 1:
        return short
    return re.sub(r"[./]", "_", full)


def _model_types(engine):
    if getattr(engine, "_model_fulls", None) is None:
        engine._model_fulls = {t for c in engine.chains.values() if MODEL in c for t in c}
    return engine._model_fulls


def _is_a(engine, full, base):
    return base in engine.chains.get(_alias(engine, full), ())


def resolve_recorded(engine, value, elem):
    """PackageApplier.ResolveRecordedType: the recorded type (FindRecordedType: the type of that
    full name, else the one Model type of that short name), assignable to the element type; None."""
    names = _recorded_names(value)
    if names is None:
        return None
    full, name = names
    types = _model_types(engine)
    found = None
    if full and full.replace("+", "/") in types:
        found = full.replace("+", "/")
    elif name:
        c = [t for t in types if _short(t) == name and (elem is None or _is_a(engine, t, elem))]
        found = c[0] if len(c) == 1 else None
    if found is None or (elem is not None and not _is_a(engine, found, elem)):
        return None
    return found


def _uninitialized(engine, full, where):
    """TryInstantiateRecordedType: Activator.CreateInstance(type) needs a public parameterless
    constructor; without one it throws, the catch builds FormatterServices.GetUninitializedObject
    (every field zero / null) and Model.OnAfterDeserialize sets runtimeTypeIndex and isTower. No
    member of the recorded value is copied. None: not instantiable (IsModInstantiable)."""
    if engine.flags.get(full, 0) & 0xA0 or "`" in full:
        return None  # abstract, interface or a generic definition: null ("could not build a ...")
    if _short(full) in MODEL_CTOR_ONLY:
        # The parameterless constructor is Model(name = null) and nothing else: runtimeTypeIndex,
        # isTower, _name String.Empty (the name block is skipped for a null name); every field of
        # the type stays zero / null.
        return {"type": full, "name": "", "f": {}, "derived": set(), "deps": None, "uninit": True}
    if _short(full) in PARAMLESS:
        raise Unsupported(f"{where}: adds a {_short(full)}, whose parameterless constructor isn't ported")
    return {"type": full, "name": None, "f": {}, "derived": set(), "deps": None, "uninit": True}


def _layout(engine, typ, where):
    """A decoded record of the type (its key order, runtimeTypeIndex, isTower) and the values of
    its '?' keys (serializer flags with no field) across every record of the type."""
    if typ not in engine._layout:
        first, odd = None, {}
        for rec in engine.model.objs.values():
            if rec.get("type") != typ:
                continue
            first = first or rec
            for k, v in rec["f"].items():
                if k.startswith("?"):
                    odd.setdefault(k, set()).add(json.dumps(v))
        engine._layout[typ] = (first, odd)
    first, odd = engine._layout[typ]
    if first is None:
        raise Unsupported(f"{where}: no decoded {typ} to take its layout from")
    return first, odd


def _zero(v):
    if isinstance(v, bool):
        return False
    if isinstance(v, int):
        return 0
    if isinstance(v, float):
        return 0.0
    return None


def _built(engine, spec, undo, where):
    """The record of a constructed child node: one record per constructed object (a node both
    held in a field and in childDependants is the same record)."""
    return spec["id"] if "id" in spec else build_records(engine, spec, undo, where, False)


def build_records(engine, spec, undo, where, top=True):
    """New decoded records for a constructed node (and the nodes its fields hold): the decoded
    layout of a record of its type; the Model constructor's name (TypeName_ + name unless it starts
    with that; empty stays empty); the fields the constructor sets, the rest zero; childDependants
    as the constructor left it, and on the added node itself (`top`) OpenChildCollections: every
    null model-array / List<Model> field becomes an empty one. Returns the new record id."""
    model, full = engine.model, spec["type"]
    typ = _alias(engine, full)
    short = _short(full)
    if not reads_type(typ, engine.exported) and typ not in ROUND_TYPES:
        raise Unsupported(f"{where}: adds a {short}, which RustTD6's game data doesn't read "
                          "(build_game_data.py doesn't export it yet)")
    first, odd = _layout(engine, typ, where)
    info = engine.info.get(typ, {})
    for k in spec["f"]:
        if k not in first["f"]:
            raise Unsupported(f"{where}: the decoded {typ} has no '{k}'")
        # A guessed name is taken when a property named like it (another case) exists: the loader
        # stored the value through that property, whose setter writes this field (Lifespan,
        # TurnRate, Multiplier: the decoded values are seconds / degrees / factors, not frames).
        if not _stored(engine.stored, first, k) and k not in spec.get("sure", ()) and not any(
                p.lower() == k.lower() and p != k for p in engine.setters.get(typ, ())):
            raise Unsupported(f"{where}: the decoded data doesn't name '{k}' of a {typ} for sure")
    for k in spec["derived"]:
        if k in first["f"]:
            raise Unsupported(f"{where}: the decoded {typ} holds '{k}', which the constructor derives")
    out = {}
    for k, base in first["f"].items():
        if k in ("runtimeTypeIndex", "isTower"):
            out[k] = base  # Model ctor / OnAfterDeserialize: from the type's ModelTypeInfo
        elif k.startswith("?") and k not in spec["f"]:
            if spec.get("uninit") or len(odd.get(k, ())) != 1:
                raise Unsupported(f"{where}: the decoded {typ} has a serializer value '{k}' the import can't fill")
            out[k] = json.loads(next(iter(odd[k])))
        elif k == "_name":
            name, prefix = spec["name"], short + "_"
            out[k] = name if not name or spec.get("raw_name") or name.startswith(prefix) else prefix + name
        elif k == "childDependants":
            deps = spec["deps"]
            out[k] = None if deps is None else {"$ref": model.new_value(
                {"_container": "list", "len": len(deps), "items": [_built(engine, d, undo, where) for d in deps]},
                undo)}
        elif k in spec["f"]:
            v = spec["f"][k]
            if isinstance(v, dict) and "type" in v:
                v = {"$ref": _built(engine, v, undo, where)}
            elif isinstance(v, tuple) and v[0] == "values":
                v = {"$ref": model.new_value(list(v[1]), undo)}
            elif isinstance(v, tuple) and v[0] == "raw":
                v = dict(v[1]) if isinstance(v[1], dict) else v[1]  # the object the current node holds
            elif isinstance(v, tuple) and v[0] == "nodes":
                v = {"$ref": model.new_value({"_container": v[1], "len": len(v[2]),
                                              "items": [_built(engine, d, undo, where) for d in v[2]]}, undo)}
            elif isinstance(v, float):
                v = _f32(v)
            out[k] = v
        else:
            out[k] = _zero(base)
        if top and out[k] is None:
            elem, kind = _elem_type(info.get(k, (None, None))[1])
            if elem in _model_types(engine):  # OpenChildCollections
                out[k] = {"$ref": model.new_value({"_container": kind, "len": 0, "items": []}, undo)}
    spec["id"] = model.new_object(typ, out, undo)
    return spec["id"]


def insert_node(engine, owner, field, holder, kind, new_id, undo, where):
    """PackageApplier.TryListInsert: the elements and the node, OfSameKind, TrySetMember (a property
    named like the field: refused), then ModelGraph.SyncChildDependants(owner, old, new): the new
    element goes into the owner's childDependants (Model.AddChildDependant: a null list is opened,
    a node already there isn't added twice)."""
    model = engine.model
    items = list(engine._items(holder) if holder is not None else []) + [new_id]
    f = owner["f"]
    if holder is None:  # TryOpenEmptyList: a new empty array / list of the member's type
        holder = {"_container": kind, "len": 0, "items": []}
        if undo is not None:
            undo.append((f, field, f[field]))
        f[field] = {"$ref": model.new_value(dict(holder), undo)}
    engine.write_list(owner, field, holder, items, undo, where)
    if "childDependants" in f:
        old = _resolve(model, f["childDependants"]) if f["childDependants"] is not None else None
        have = list(old["items"]) if isinstance(old, dict) else []
        if new_id not in have:
            ref = {"$ref": model.new_value({"_container": "list", "len": len(have) + 1, "items": have + [new_id]}, undo)}
            if undo is not None:
                undo.append((f, "childDependants", f["childDependants"]))
            f["childDependants"] = ref


def _slot(engine, owner, field, where, single=False):
    """TryAddInSlot's slot: (holder or None, element type, kind), None when the owner has no such
    member (the entity is skipped); with `single` (a rule's add) a member of a Model type that
    isn't a list gives ("single", its type, None); refusals for what isn't ported."""
    typ = owner.get("type")
    if field not in owner["f"]:
        if field in engine.getters.get(typ, ()):
            raise Unsupported(f"{where}: '{field}' is a property (not supported yet)")
        return None  # "' is not a member of ..."
    ftype = engine.info.get(typ, {}).get(field, (None, None))[1]
    elem, kind = _elem_type(ftype)
    if elem is None:
        if single and ftype in _model_types(engine):
            return "single", ftype, None  # TryAddInSlot: no IList and a Model member -> TryAddSingleNode
        raise Unsupported(f"{where}: adds into '{field}', which isn't a list of nodes (AddToList's conversion "
                          "of a value isn't ported)" if single else
                          f"{where}: adds into '{field}', which isn't a list (a patch Add needs a collection)")
    if elem not in _model_types(engine):
        raise Unsupported(f"{where}: adds a value to the list '{field}' (only model nodes are supported yet)")
    return engine.list_value(owner, field, where), elem, kind


def add_rule(engine, pid, rule, op, label, undo):
    """ModifierApplier.CascadeStructural for an Add rule: on every entity the rule's target matches,
    AddOn -> TryAddCascadedNode: the slot (the op's segments walked from the entity with the guid
    index, its path the list), AlreadyAdded (a node this rule already added there for this entity),
    Seeds.MatchIn (a node the seed already matches: held), else the built node (a seed's builder, or
    the recorded type uninitialized), which must fit the element type, appended (TryListInsert).
    A member that holds a single node (no IList, a Model type) goes to TryAddSingleNode instead:
    the built node replaces it (replace_node). A miss (no value, a trail that doesn't resolve, an
    unknown seed, a type that can't be built or doesn't fit) leaves that entity alone."""
    target = rule.get("target") or {}
    if not isinstance(target, dict):
        raise Unsupported(f"{label}: a rule target isn't an object")
    kind = kind_named(entity_type_of(rule))
    value = op.get("value")
    if kind is None or value is None:
        return
    segs = op.get("segments")
    if segs is not None and not isinstance(segs, list):
        raise Unsupported(f"{label}: segments aren't a list")
    index = engine.guid_index() if segs and any(
        isinstance(s, dict) and isinstance(s.get("guid"), str) and s["guid"] for s in segs) else None
    seed = seed_ref(value)
    builder = _builder(seed) if seed is not None else None
    if seed is not None and builder is None:
        return  # "Seed '{0}' is not in this game build": nothing is added anywhere
    model = engine.model
    matched = engine.match(kind, target, label)
    ids = {x["i"] for x in matched}
    opid = op.get("id") if isinstance(op.get("id"), str) else ""
    for e in matched:
        # AddOn: the node's guid is ModGuidScope.CascadeNode(op id, entity) = the recipe
        # "mod_" + op id + "-" + the entity's guid text (none without either); its link the
        # recipe for the entity's lineage parent when the rule reaches that parent too
        # (CascadeStructural: CascadeLineageRegistry -> GetParent, RulePass.Reaches).
        eg = model.guid_of.get(e["i"], "")
        recipe = f"mod_{opid}-{eg}" if opid and eg and not eg.startswith("mod:") else ""
        link = ""
        if recipe and kind[0] == "Tower":
            parent = engine.lineage_parent(e, label)
            pg = model.guid_of.get(parent["i"], "") if parent is not None and parent["i"] in ids else ""
            link = f"mod_{opid}-{pg}" if pg and not pg.startswith("mod:") else ""
        elif recipe and kind[0] == "Bloon":
            raise Unsupported(f"{label}: a node added to bloons (BloonCascadeLineage links: not supported yet)")
        owner = engine.navigate(e, segs, index, label) if segs else e
        if owner is None:
            continue
        slot = _slot(engine, owner, op["path"], label, single=True)
        if slot is None:
            continue
        holder, elem, ckind = slot
        if holder == "single":
            # TryAddSingleNode: no AlreadyAdded, no MatchIn; the node is built (TryPlaceRuleNode),
            # must be a `elem`, and replaces the member's node (<>c__DisplayClass57_0.b__0).
            spec = _rule_node(engine, pid, seed, builder, value, label)
            if spec is None or not _is_a(engine, spec["type"], elem):
                continue
            new = build_records(engine, spec, undo, label)
            _identify(engine, new, recipe, link, undo)
            replace_node(engine, owner, op["path"], new, undo, label)
            continue
        items = engine._items(holder) if holder is not None else []
        key = (pid, str(op.get("id") or ""), model.guid_of.get(e["i"], str(e["i"])))
        if any(model.added_key.get(x) == key for x in items):
            continue  # AlreadyAdded
        held = next((r for r in (engine._rec(x) for x in items) if r is not None and builder is not None
                     and builder[1](engine, r, seed[2])), None)
        if held is not None:  # Seeds.MatchIn: held (RecordHeld: the recipe names that node)
            if recipe:
                if undo is not None:
                    undo.append((model.held, recipe, model.held.get(recipe, ABSENT)))
                model.held[recipe] = held["i"]
            continue
        spec = _rule_node(engine, pid, seed, builder, value, label)
        if spec is None or not _is_a(engine, spec["type"], elem):
            continue  # "seed '{0}' builds a {1}, which does not fit a {2} slot"
        new = build_records(engine, spec, undo, label)
        _identify(engine, new, recipe, link, undo)
        insert_node(engine, owner, op["path"], holder, ckind, new, undo, label)
        if undo is not None:
            undo.append((model.added_key, new, ABSENT))
        model.added_key[new] = key


def _identify(engine, new, recipe, link, undo):
    """TryPlaceRuleNode: NodeGuids.SetGuid / SetLink (the recipe and link), IdentifyChildren. With no
    recipe the node keeps the import's own unmatched guid."""
    if recipe:
        set_identity(engine.model, new, recipe, link, undo)
        engine.name_children(new, recipe, link, undo)


def _rule_node(engine, pid, seed, builder, value, label):
    """PackageApplier.BuildRuleNode: a seed -> Seeds.TryBuild (the node named "MOD_<package id>_<seed
    id>", the seed's values; no current node); else the recorded type uninitialized. None: nothing
    built ("could not build a ... from the recorded type", "Seed '{0}' built nothing")."""
    if builder is not None:
        return builder[0]("MOD_" + (pid + "_" if pid else "") + seed[0], seed[2], label)
    full = resolve_recorded(engine, value, None)
    return _uninitialized(engine, full, label) if full else None


def replace_node(engine, owner, field, new_id, undo, where):
    """<>c__DisplayClass57_0.<TryAddSingleNode>b__0: FindPropertyForLeaf (a property named like the
    member takes the write: refused), else the field (GetField Instance | Public | NonPublic):
    SetValue, then ModelGraph.SyncChildDependants(owner, old, new): the new node takes the old one's
    place in the owner's childDependants (SamePositions + SwapChildDependants), else it is added
    (AddChildDependant: a null list is opened, a node already there isn't added twice)."""
    model = engine.model
    props = engine.setters.get(owner.get("type"), set()) | engine.getters.get(owner.get("type"), set())
    if field in props or (field[:1].islower() and field[:1].upper() + field[1:] in props):
        raise Unsupported(f"{where}: '{field}' is written through a property (not supported yet)")
    f = owner["f"]
    old = f.get(field)
    old_id = old.get("$ref") if isinstance(old, dict) else None
    if undo is not None:
        undo.append((f, field, old))
    f[field] = {"$ref": new_id}
    if "childDependants" in f and old_id != new_id:
        cur = _resolve(model, f["childDependants"]) if f["childDependants"] is not None else None
        have = list(cur["items"]) if isinstance(cur, dict) else []
        if old_id is not None and old_id in have and new_id not in have:
            have[have.index(old_id)] = new_id
        elif old_id is not None and old_id in have:
            have.remove(old_id)
        elif new_id not in have:
            have.append(new_id)
        if undo is not None:
            undo.append((f, "childDependants", f["childDependants"]))
        f["childDependants"] = {"$ref": model.new_value({"_container": "list", "len": len(have), "items": have}, undo)}


def patch_add(engine, pkg, rec, op, undo, where):
    """PackageApplier.TryLocateAdd -> AddAt -> AddToList for a recorded type: the list (the op's
    segments walked exactly from the anchor, or its dotted path; a null list opened empty), the
    recorded type uninitialized (TryInstantiateRecordedType), FillEmptyGuid with the recorded guid
    text (later ops of the package anchor on it), appended (TryListInsert)."""
    model = engine.model
    path = op["path"]
    segs = op.get("segments")
    if isinstance(segs, list) and segs:
        owner, field = engine.navigate(rec, segs, None, where), path
    else:
        parts = path.split(".")
        owner = rec
        for p in parts[:-1]:
            owner = _step(model, owner, p)
        field = parts[-1]
        if not engine._is_model(owner):
            owner = None
    if owner is None:
        raise Unsupported(f"{where}: its trail doesn't resolve on this game data")
    if isinstance(op["value"], str):
        _add_text(engine, owner, field, op["value"], undo, where)
        return
    slot = _slot(engine, owner, field, where)
    if slot is None:
        raise Unsupported(f"{where}: no such field")
    holder, elem, ckind = slot
    full = resolve_recorded(engine, op["value"], elem)
    spec = _uninitialized(engine, full, where) if full else None
    if spec is None:
        raise Unsupported(f"{where}: the recorded type doesn't resolve to a {_short(elem)} "
                          "(AddToList's conversion of the value isn't ported)")
    new = build_records(engine, spec, undo, where, top=False)  # (a patch Add opens no child collections)
    insert_node(engine, owner, field, holder, ckind, new, undo, where)
    text = op["value"].get("guid")
    if isinstance(text, str) and text:
        k = (package_id(pkg), text.lower())
        if undo is not None:
            undo.append((model.mod_nodes, k, model.mod_nodes.get(k, ABSENT)))
        model.mod_nodes[k] = new
        # FillEmptyGuid: the new node's guid is ModGuidScope.GuidOf(text) (no recipe: the text
        # itself), so a later op's segment naming it matches it.
        set_identity(model, new, text.lower(), "", undo)


def _add_text(engine, owner, field, text, undo, where):
    """AddToList for a JSON string (PatchOperation.value is an object: Newtonsoft gives a
    System.String): no recorded type; a list whose element type is string takes it as it is
    (IsAssignableFrom), FillEmptyGuid does nothing to a string, TryListInsert appends it (OfSameKind,
    TrySetMember); a null string[] is opened empty first. Other element types (ConvertValue, or a
    node built by Activator.CreateInstance) and a null List<string> are refused."""
    if field not in owner["f"]:
        if field in engine.getters.get(owner.get("type"), ()):
            raise Unsupported(f"{where}: '{field}' is a property (not supported yet)")
        raise Unsupported(f"{where}: no such field")
    if not _stored(engine.stored, owner, field):
        raise Unsupported(f"{where}: the decoded data doesn't name '{field}' for sure")
    elem, kind = _elem_type(engine.info.get(owner.get("type"), {}).get(field, (None, None))[1])
    if elem != "string":
        raise Unsupported(f"{where}: adds text to '{field}', which isn't a list of strings (not supported yet)")
    holder = engine.list_value(owner, field, where)
    if holder is None:
        # TryOpenEmptyList: Array.CreateInstance(string, 0); the decoded data keeps a string[] as a
        # plain list behind a reference.
        if kind != "array":
            raise Unsupported(f"{where}: adds text to '{field}', a null list (not supported yet)")
        f = owner["f"]
        if undo is not None:
            undo.append((f, field, f[field]))
        f[field] = {"$ref": engine.model.new_value([], undo)}
        holder = []
    engine.write_list(owner, field, holder, list(engine._items(holder)) + [text], undo, where)


def _primary_kind(rule):
    ops = ((rule.get("patch") or {}).get("operations") or []) if isinstance(rule.get("patch"), dict) else []
    op = ops[0] if ops else None
    return op_name(op.get("op", "Set")) if isinstance(op, dict) else None


def apply_order(engine, rules, where):
    """ModifierApplier.InApplyOrder: the rules stably sorted by priority (GetSortedRules), then the
    Retype rules (primary op Retype) re-sorted among their own places, stably, by their author's
    precedence (CascadeLineageRegistry.PrecedenceOfAuthor of the target's entityType, default Tower,
    and authoredOnGuid; none: long.MinValue; <>c.<InApplyOrder>b__21_0 reads it, ascending), so a
    rule authored on a later upgrade retypes after one authored on its base."""
    order = sorted(range(len(rules)), key=lambda i: (_int_or_zero(rules[i][1].get("priority")), i))
    slots = [k for k, i in enumerate(order) if _primary_kind(rules[i][1]) == "Retype"]
    if len(slots) > 1:
        def rank(i):
            rule = rules[i][1]
            authored = rule.get("authoredOnGuid")
            return engine.precedence(entity_type_of(rule), authored if isinstance(authored, str) else None, where)
        for k, i in zip(slots, sorted((order[k] for k in slots), key=rank)):
            order[k] = i
    return order


def retype_rule(engine, pid, rule, op, label, undo):
    """ModifierApplier.RetypeOn -> PackageApplier.TryRetypeCascadedNode on every entity the rule's
    target matches: the op's value must be a seed ("the retype names no seed": a miss);
    TryGetSlotNode (the op's segments walked from the entity with the guid index when a step names a
    guid; the op's path the member) must hold a node; NodeNeeds (as RetypeBlocker: the node goes,
    a behaviour of the owner reads it) can skip it; Seeds.TryBuild(seed, the current node, name)
    (an Emission<T> builder reads it); the node must fit the member's type ("seed '{0}' builds a
    {1}, which '{2}' cannot hold"); CopyIdentityFrom (the node number: not serialized),
    IdentifyChildren (guids), TrySetMember (replace_node). No OpenChildCollections.
    RuleSkipReasons.AddRetyped only explains later misses."""
    target = rule.get("target") or {}
    if not isinstance(target, dict):
        raise Unsupported(f"{label}: a rule target isn't an object")
    kind = kind_named(entity_type_of(rule))
    seed = seed_ref(op.get("value"))
    if kind is None or seed is None:
        return
    builder = _builder(seed)
    segs = op.get("segments")
    if segs is not None and not isinstance(segs, list):
        raise Unsupported(f"{label}: segments aren't a list")
    index = engine.guid_index() if segs and any(
        isinstance(s, dict) and isinstance(s.get("guid"), str) and s["guid"] for s in segs) else None
    field = op["path"]
    for e in engine.match(kind, target, label):
        owner = engine.navigate(e, segs, index, label) if segs else e
        if owner is None:
            continue
        f = owner["f"]
        if field not in f:
            if field in engine.getters.get(owner.get("type"), ()):
                raise Unsupported(f"{label}: '{field}' is a property (not supported yet)")
            continue  # "'{0}' holds no node"
        if not _stored(engine.stored, owner, field):
            raise Unsupported(f"{label}: the decoded data doesn't name '{field}' for sure")
        ref = f[field].get("$ref") if isinstance(f[field], dict) else None
        cur = engine._rec(ref)
        if cur is None:
            continue  # "'{0}' holds no node"
        if engine.blocker(owner, field, [cur], []):
            continue  # EntityMiss.Skip: "<label> on this <Owner> reads its <Needed>"
        if builder is None:
            continue  # "Seed '{0}' is not in this game build"
        spec = builder[0]("MOD_" + (pid + "_" if pid else "") + seed[0], seed[2], label, engine, cur)
        if spec is None:
            continue  # "Seed '{0}' built nothing"
        ftype = engine.info.get(owner.get("type"), {}).get(field, (None, None))[1]
        if ftype in _model_types(engine) and not _is_a(engine, spec["type"], ftype):
            continue  # "seed '{0}' builds a {1}, which '{2}' cannot hold"
        new = build_records(engine, spec, undo, label, top=False)
        take_identity(engine.model, new, cur["i"], undo)
        replace_node(engine, owner, field, new, undo, label)


def set_identity(model, rec, guid, link, undo):
    """NodeGuids.SetGuid / SetLink of record `rec` (undo-logged): '' clears."""
    for table, v in ((model.guid_of, guid), (model.link_of, link)):
        if undo is not None:
            undo.append((table, rec, table.get(rec, ABSENT)))
        if v:
            table[rec] = v
        else:
            table.pop(rec, None)


def take_identity(model, new, old, undo):
    """Model.CopyIdentityFrom(old): the new node takes the old one's _nodeNumber, and NodeGuids.GuidOf /
    LinkOf read a node's guid and link by that number (a shipped one: the guid table's row), so a
    retyped node answers to the guid and link of the node it replaced (a later trail naming that
    guid walks on into it, as the editor records it). IdentifyChildren only gives guids to the new
    node's children that have none."""
    for table in (model.guid_of, model.link_of):
        if undo is not None:
            undo.append((table, new, table.get(new, ABSENT)))
        if old in table:
            table[new] = table[old]
        else:
            table.pop(new, None)
    g = model.guid_of.get(new)
    if g and model.by_guid.get(g) == old:
        if undo is not None:
            undo.append((model.by_guid, g, old))
        model.by_guid[g] = new


def apply_structural(pkg, engine, undo):
    """ApplyInOrder (1): the Structural pass, when the package has a structural rule: the passes
    Add, Retype, Remove (PassesOf), each over the bundles in order (a disabled bundle runs
    nothing), each bundle's rules of that kind in InApplyOrder (CollectRule ->
    CascadeStructural). Returns failures."""
    if not structural_kinds(pkg):
        return []
    try:
        for kind in ("Add", "Retype", "Remove"):
            for n, bundle in enumerate(pkg.get("modifiers") or []):
                if not isinstance(bundle, dict) or bundle.get("enabled", True) is False:
                    continue
                rules = [(i, r) for i, r in enumerate(bundle.get("rules") or []) if isinstance(r, dict)]
                filled = False
                for i in apply_order(engine, rules, f"modifier bundle '{bundle.get('name') or n}'"):
                    rule = rules[i][1]
                    if rule.get("enabled", True) is False:
                        continue
                    ops = ((rule.get("patch") or {}).get("operations") or [])
                    op = ops[0] if ops else None
                    if not isinstance(op, dict) or not isinstance(op.get("path"), str) or not op["path"]:
                        continue
                    if op_name(op.get("op", "Set")) != kind:
                        continue
                    if not filled:
                        # PassSteps (Structural phase): InheritedGuidIndex.FillSteps before the first
                        # rule of the pass; nodes this pass adds join it only at FinishPass.
                        engine.invalidate_index()
                        engine.guid_index()
                        filled = True
                    label = f"modifier bundle '{bundle.get('name') or n}', rule '{rule.get('label') or i}'"
                    if kind == "Retype":
                        retype_rule(engine, package_id(pkg), rule, op, label, undo)
                    elif kind == "Add":
                        add_rule(engine, package_id(pkg), rule, op, label, undo)
                    else:
                        engine.remove_rule(rule, op, label, undo)
                engine.invalidate_index()  # FinishPass: InheritedGuidIndex.TakeChanges
    except Unsupported as e:
        return [str(e)]
    return []


class RuleEngine:
    """The Values pass of ModifierApplier on the decoded model (rules writing a field of the
    matched entity, or of the node its segments reach)."""

    def __init__(self, model, chains, field_info, setters=None, getters=None, stored=None):
        self.model, self.chains, self.info, self.setters = model, chains, field_info, setters or {}
        self.getters, self.stored = getters or {}, stored
        self._ents, self._index, self._roots = {}, None, {}
        self._families = {}  # baseId -> tier tuple -> towers (lineage_parent)
        self.exported = None  # what build_game_data.py reads (exported_types(); None: from its source)
        self.flags = {}  # type full name -> TypeAttributes (abstract / interface types can't be instantiated)
        self.enums = set()  # enum type names (field types that FieldValueClassifier calls Enum)
        self._layout = {}  # decoded type -> (a record of it, its '?' keys' values)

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
    def run_bundle(self, bundle, protected, undo, where, off=()):
        """ApplySteps for the Values pass: the rules in InApplyOrder (stable by priority), their
        buckets, then ApplyBuckets. `off`: indices of rules the conflict resolution turned off
        (FilterModifierBundles: ModifierRule.TurnedOff)."""
        rules = [(n, r) for n, r in enumerate(bundle.get("rules") or []) if isinstance(r, dict)]
        order = sorted(range(len(rules)), key=lambda i: (_int_or_zero(rules[i][1].get("priority")), i))
        buckets = {}  # FieldBucketKey (entity type, node, field) -> bucket
        for i in order:
            n, rule = rules[i]
            if rule.get("enabled", True) is False or n in off:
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
            et = entity_type_of(rule)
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
                    "node": node, "field": op["path"], "key": t[2], "base": t[0], "class": t[1], "ops": []})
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
        self.invalidate_index()  # FinishPass

    def run_logic(self, rule, op, args, undo, label):
        """ModifierApplier.ApplyLogic for a range.fromTower rule: Resolve's targets, in entity
        order, each written with RangeFromTowerLogic's value (apply_logic)."""
        target = rule.get("target") or {}
        if not isinstance(target, dict):
            raise Unsupported(f"{label}: a rule target isn't an object")
        kind = kind_named(entity_type_of(rule))
        if kind is None:
            return
        segs = op.get("segments")
        if segs is not None and not isinstance(segs, list):
            raise Unsupported(f"{label}: segments aren't a list")
        index = self.guid_index() if segs and any(
            isinstance(st, dict) and isinstance(st.get("guid"), str) and st["guid"] for st in segs) else None
        field = op["path"]
        for e in self.match(kind, target, label):
            node = self.navigate(e, segs, index, label) if segs else e
            if node is None:
                continue
            t = self.resolve(node, field, label)
            if t is None or t[2] is None:
                continue
            if not self._is(node, ATTACK_MODEL):
                continue  # "range.fromTower reached a X, not an attack"
            if self._exactly(e, TOWER_MODEL):
                value = GLOBAL_RANGE if e["f"].get("isGlobalRange") is True else e["f"].get("range")
                if not isinstance(value, (int, float)) or isinstance(value, bool):
                    raise Unsupported(f"{label}: a tower range that isn't a number")
            else:
                rec = args.get("recorded")
                if not isinstance(rec, (int, float)) or isinstance(rec, bool):
                    continue  # "found no tower and has no recorded range"
                value = rec
            if t[1] != "number":
                raise Unsupported(f"{label}: logic writes '{field}', which isn't a number field")
            decl, typ = self.info.get(node.get("type"), {}).get(field, (None, None))
            new = coerce(clamp(_f32(float(value)), None, None, POLICY.get((decl, field))), typ)
            f = node["f"]
            if undo is not None:
                undo.append((f, t[2], f[t[2]]))
            f[t[2]] = new
            refresh(node, field, self.chains, self.info, undo, self.stored)  # DerivedFields.Assign

    # -- guids a mod made ----------------------------------------------------------------------------
    def step_guid(self, text, where, anchor=None):
        """ModGuidScope.NameOn(step text, the walk's anchor guid): a shipped guid's hex, or a recipe
        a rule's added node answers to ("mod_<op id>-<entity guid>[/<path>]": PlainName ->
        NameRecipe, compared here as the text), through the recipes held for existing nodes
        (ThroughHeld). PlainNameOn: when the anchor (TryWalk's start node) has a guid and the text
        is a cascade recipe (ModRecipe.TryGetCascadeOp: "mod_", an op id before the first '-', a
        non-empty entity part up to the next '/' or the end), the entity part is replaced by the
        anchor's guid text (TextOf, else ModelGuid.ToString), so a step authored on one upgrade
        names that upgrade's own copy on every tower the rule cascades to."""
        if isinstance(text, str) and text.startswith("mod_"):
            if anchor is not None:
                ag = self.model.guid_of.get(anchor["i"], "")
                dash = text.find("-", 4)
                if ag and dash > 4:
                    slash = text.find("/", dash + 1)
                    end = slash if slash >= 0 else len(text)
                    if end > dash + 1:
                        if ag.startswith("mod:"):
                            raise Unsupported(f"{where}: a recipe step named on a node with an import's own guid")
                        text = text[:dash + 1] + ag + text[end:]
            held = self.model.held.get(text)
            return self.model.guid_of.get(held, "") if held is not None else text
        return _guid_text(text, where)

    def invalidate_index(self):
        """FinishPass -> InheritedGuidIndex.TakeChanges (or Invalidate) / ForgetGuidIndexWhere-
        NodesChanged: the next walk that needs the index sees the model as it is now. Inside a pass
        the index built first stays as it was (the cache keyed by the root)."""
        self._index, self._roots = None, {}

    def lineage_parent(self, e, where):
        """TowerCascadeLineage.GetParent: an exact TowerModel with a baseId; its UpgradeTree family
        (the towers of that baseId whose name contains it: IsNamedForFamily) by tier tuple
        (GetTierTuple: the first three tiers, else 0-0-0); the parent tuple by
        UpgradeTree.GetParentTiers (each non-zero path one lower, the largest PrecedenceOf, the first
        on a tie). A tuple held by several towers (variants: GroupByTiers / LowestVariant) isn't
        ported. None: no parent."""
        if not self._exactly(e, KINDS[0][2]):
            return None
        base = e["f"].get("baseId")
        if not isinstance(base, str) or not base:
            return None
        fam = self._families.get(base)
        if fam is None:
            fam = {}
            for t in self.entities(KINDS[0]):
                name = t["f"].get("_name")
                if t["f"].get("baseId") == base and isinstance(name, str) and base in name:
                    fam.setdefault(self._tuple(t), []).append(t)
            self._families[base] = fam
        mine = self._tuple(e)
        if e not in fam.get(mine, []):
            return None  # not in the family's parent map (TryGetValue fails)
        best, pick = None, None
        for i in range(3):
            if mine[i]:
                t = list(mine)
                t[i] -= 1
                v = sorted((t[k] * 3 - k + 2 for k in range(3)), reverse=True)
                prec = (v[0] * 300 + v[1]) * 300 + v[2]
                if best is None or prec > best:
                    best, pick = prec, tuple(t)
        if pick is None:
            return None
        for key in (mine, pick):
            if len(fam.get(key, [])) > 1:
                raise Unsupported(f"{where}: several {base} towers have the tiers {key} (variants: not supported yet)")
        got = fam.get(pick)
        return got[0] if got else None

    def _tuple(self, t):
        tiers = self._array(t, "tiers")
        return tuple(tiers[:3]) if tiers is not None and len(tiers) >= 3 else (0, 0, 0)

    def child_fields(self, rec):
        """PackageApplier.ChildNodeFields: the type's fields (GetFields: the type's own first, then
        each base's, in declaration order) that can hold nodes; here the decoded keys in that
        order."""
        info = self.info.get(rec.get("type"), {})
        depth = {}
        for name, (decl, _) in info.items():
            depth[name] = -len(self.chains.get(_alias(self, decl), ()) or ())
        names = [k for k in rec["f"] if k in info]
        return sorted(names, key=lambda k: depth[k])  # stable: declaration order within a type

    def name_children(self, top, recipe, link, undo):
        """PackageApplier.IdentifyChildren(node, recipe, link): EachPart walks the node's child-node
        fields (a node once; Join(path, field), list elements "{field}.{i}") and gives each node that
        has no guid ModRecipe.ForCascadeChild(recipe, path) = recipe + "/" + path, its link the same
        child of the link recipe when there is one."""
        model = self.model
        seen = {top}

        def visit(rec, path):
            for k in self.child_fields(rec):
                v = self._value(rec["f"][k])
                if self._is_model(v):
                    kids = [(v, k)]
                elif isinstance(v, dict) and isinstance(v.get("items"), list):
                    kids = [(model.objs.get(x), f"{k}.{n}") for n, x in enumerate(v["items"])
                            if isinstance(x, int) and not isinstance(x, bool) and self._is_model(model.objs.get(x))]
                else:
                    continue
                for kid, part in kids:
                    if kid["i"] in seen:
                        continue
                    seen.add(kid["i"])
                    sub = f"{path}.{part}" if path else part
                    g = model.guid_of.get(kid["i"], "")
                    if not g or g.startswith("mod:"):
                        set_identity(model, kid["i"], recipe + "/" + sub, link + "/" + sub if link else "", undo)
                    visit(kid, sub)
        visit(model.objs[top], "")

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
        self.guid_index()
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
        self.guid_index()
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

    def match_element(self, items, step, named, index, label, strict=False):
        """PatchResolveUtil.TryMatchElement: the element's index, or None (a miss). `strict` (the
        structural Remove's call): a step with a guid that no element answers is a miss, with no
        identity / position fallback."""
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
            if strict:
                return None
        wk, we = step.get("whereKey"), step.get("whereEquals")
        if isinstance(wk, str) and wk and we is not None:
            return self.match_identity(items, step, bool(named) or bool(step.get("guid")), label)
        if step.get("whereIndex") is not None:
            raise Unsupported(f"{label}: a segment that selects a list element by position")
        return None  # "records no guid, identity or position" / "no element matches guid"

    def member_string(self, x, key, label):
        """PatchResolveUtil.GetMemberString: a key equal (ignoring case) to "type" (the first of
        the .cctor's three names; the other two aren't read: refused if they could be) gives the
        element's type name; else GetMemberValue(element, key)?.ToString() (a property first:
        Model.name is `mov rax, [rcx+0x20]`, _name; else the field)."""
        rec = self._rec(x)
        if rec is None:
            # A list of plain values: "type" gives the CLR type's Name (a string element: "String");
            # numbers (whose decoded kind doesn't say Int32 / Single...) and members aren't read.
            if key.lower() == "type" and isinstance(x, str):
                return "String"
            if key.lower() == "type" and isinstance(x, bool):
                return "Boolean"
            raise Unsupported(f"{label}: an identity step over values that aren't nodes")
        low = key.lower()
        if low == "type":
            t = rec.get("type", "")
            if t.startswith("Assets_"):
                raise Unsupported(f"{label}: an identity step on the type of a {t}")
            return t
        if "type" in low:
            raise Unsupported(f"{label}: an identity step on '{key}' (not supported yet)")
        f = rec["f"]
        if key == "name":
            v = f.get("_name")
        elif key in f and key not in self.getters.get(rec.get("type"), ()):
            if not _stored(self.stored, rec, key):
                raise Unsupported(f"{label}: the decoded data doesn't name '{key}' for sure")
            v = f[key]
        elif key in self.getters.get(rec.get("type"), ()):
            raise Unsupported(f"{label}: an identity step reads the property '{key}' (not supported yet)")
        else:
            return None  # no such member: null
        if v is None or isinstance(v, str):
            return v
        if isinstance(v, bool):
            return "True" if v else "False"
        if isinstance(v, int):
            return str(v)
        raise Unsupported(f"{label}: an identity step compares a {type(v).__name__} (not supported yet)")

    def match_identity(self, items, step, has_guid, label):
        """PatchResolveUtil.TryMatchByIdentity: the elements whose GetMemberString(whereKey) equals
        whereEquals (Ordinal). None: a miss. A step that names a guid and records dupCount misses
        when fewer match; one match is taken, several go to PickDuplicate (whereIndex when it is
        one of them, else the dupIndex-th)."""
        key, want = step["whereKey"], step["whereEquals"]
        if not isinstance(want, str):
            raise Unsupported(f"{label}: an identity step whose value isn't text")
        hits = [i for i, x in enumerate(items) if self.member_string(x, key, label) == want]
        if not hits:
            return None
        dc = step.get("dupCount")
        if dc is not None and (not isinstance(dc, int) or isinstance(dc, bool)):
            raise Unsupported(f"{label}: a segment's dupCount isn't a whole number")
        if has_guid and dc is not None and len(hits) < dc:
            return None
        if len(hits) == 1:
            return hits[0]
        wi, di = step.get("whereIndex"), step.get("dupIndex")
        for v in (wi, di):
            if v is not None and (not isinstance(v, int) or isinstance(v, bool)):
                raise Unsupported(f"{label}: a segment's position isn't a whole number")
        if wi is not None and wi in hits:
            return wi
        if di is not None and 0 <= di < len(hits):
            return hits[di]
        return None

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
            named = self.step_guid(text, f"{label}: segment '{member}'", e) if text else ""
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

    # -- removing list elements --------------------------------------------------------------------
    def list_value(self, owner, field, where):
        """PatchResolveUtil.GetMemberValue(owner, field) as an IList: the decoded collection (a
        container record, or a plain list of primitives), None when the field holds none."""
        f = owner.get("f") or {}
        if field not in f:
            if field in self.getters.get(owner.get("type"), ()):
                raise Unsupported(f"{where}: '{field}' is a property (not supported yet)")
            return None
        if not _stored(self.stored, owner, field):
            raise Unsupported(f"{where}: the decoded data doesn't name '{field}' for sure")
        v = self._value(f[field])
        if isinstance(v, dict) and v.get("_container") in ("array", "list") and isinstance(v.get("items"), list):
            return v
        return v if isinstance(v, list) else None

    @staticmethod
    def _items(holder):
        return holder["items"] if isinstance(holder, dict) else holder

    def _rec(self, x):
        rec = self.model.objs.get(x) if isinstance(x, int) and not isinstance(x, bool) else None
        return rec if self._is_model(rec) else None

    def _is(self, rec, full):
        """Type.IsInstanceOfType: `rec` is a `full` (or a subclass)."""
        return rec is not None and full in self.chains.get(rec.get("type"), ())

    @staticmethod
    def _exactly(rec, full):
        """obj.GetType() == typeof(full) (the decoded name is the short one, or the full one with
        underscores when the short one is shared)."""
        t = rec.get("type") if rec else None
        return t is not None and t in (full.split(".")[-1], re.sub(r"[./]", "_", full))

    def blocker(self, owner, field, removed, kept):
        """NodeNeeds.Blocker: a need of the owner's type on this field whose needed node goes (and
        none stays) while a behaviour of the owner that reads it stays: the reason, else None."""
        for otype, ofield, needed, reads, label in NODE_NEEDS:
            if not self._is(owner, otype) or field != ofield:
                continue
            if not any(self._is(r, needed) for r in removed):
                continue
            if any(self._is(r, needed) for r in kept):
                continue
            gone = {r["i"] for r in removed if r is not None}
            holder = self.list_value(owner, "behaviors", "NodeNeeds") if "behaviors" in owner["f"] else None
            for x in self._items(holder) if holder is not None else ():
                b = self._rec(x)
                if b is not None and b["i"] not in gone and reads(self, b):
                    return f"{label} on this {owner['type'].split('_')[-1]} reads its {needed.split('.')[-1]}"
        return None

    def remove_where(self, owner, field, holder, pred, undo, where):
        """PackageApplier.TryRemoveWhere: the elements `pred(index, element)` picks leave the list
        (none: nothing to do); NodeNeeds.Blocker can stop it (the reason is returned, nothing is
        written); else TryWriteWithout writes the shorter collection of the same kind (a new array /
        list) to the owner's field. Removing a node of a type RustTD6's game data doesn't read
        (build_game_data.py) is refused: the game would change and RustTD6 wouldn't."""
        items = self._items(holder)
        keep, gone = [], []
        for i, x in enumerate(items):
            (gone if pred(i, x) else keep).append(x)
        if not gone:
            return None
        removed, kept = [self._rec(x) for x in gone], [self._rec(x) for x in keep]
        for r in removed:
            if r is None:
                continue
            if self._is(r, BUFF_INDICATOR):
                raise Unsupported(f"{where}: removes a BuffIndicatorModel (the game also re-syncs the owner's "
                                  "childDependants, ModelGraph.SyncChildDependants: not ported)")
            if r["type"] not in ROUND_TYPES and not reads_type(r["type"], self.exported):
                raise Unsupported(f"{where}: removes a {r['type']}, which RustTD6's game data doesn't read "
                                  "(build_game_data.py doesn't export it yet)")
        why = self.blocker(owner, field, removed, kept)
        if why:
            return why  # EntityMiss.Skip: the op / rule leaves this list alone
        self.write_list(owner, field, holder, keep, undo, where)
        return None

    def write_list(self, owner, field, holder, items, undo, where):
        """PackageApplier.TryWriteWithout / TryListInsert: OfSameKind (a new array of the element
        type, or a new list of the list's type) holding `items`, set through TrySetMember: a
        property named like the field (FindPropertyForLeaf: the name, or its first letter upper
        case) would take the write (refused), else the field."""
        props = self.setters.get(owner.get("type"), set()) | self.getters.get(owner.get("type"), set())
        if field in props or (field[:1].islower() and field[:1].upper() + field[1:] in props):
            raise Unsupported(f"{where}: '{field}' is written through a property (not supported yet)")
        f = owner["f"]
        if isinstance(holder, dict):
            new = dict(holder, items=list(items))
            if "len" in new:
                new["len"] = len(items)
        else:
            new = list(items)
        value = {"$ref": self.model.new_value(new, undo)} if isinstance(f.get(field), dict) else new
        if undo is not None:
            undo.append((f, field, f[field]))
        f[field] = value

    def locate_element(self, anchor, op, where):
        """PackageApplier.TryLocateElement -> PatchResolveUtil.TryNavigateToElement: walk every
        segment but the last from the anchor (exact, no guid index), take the last one's member
        as a list and match its element (by its own guid). (owner, field, index), or a reason
        string when the op fails."""
        segs = op["segments"]
        last = segs[-1]
        owner = self.navigate(anchor, segs[:-1], None, where)
        if owner is None:
            return "Trail did not resolve"
        holder = self.list_value(owner, last["member"], where)
        if holder is None:
            return f"'{owner['type']}' has no list '{last['member']}'."
        text = last.get("guid")
        if text is not None and not isinstance(text, str):
            raise Unsupported(f"{where}: segment '{last['member']}' has a guid that isn't text")
        named = self.step_guid(text, f"{where}: segment '{last['member']}'", anchor) if text else ""
        k = self.match_element(self._items(holder), last, named, None, where)
        if k is None:
            return "The trail names no element"
        return owner, last["member"], k

    def remove_rule(self, rule, op, label, undo):
        """ModifierApplier.CascadeStructural for a Remove rule: on every entity the rule's target
        matches (ModifierResolver.MatchEntities), RemoveOn -> PackageApplier.TryRemoveCascadedNode:
        the op's trail (NamesListElement) resolved from the entity (TryResolveOpSlot: the segments
        but the last walked with the guid index when a step names a guid, so each upgrade's own
        copy answers), the last step matched in that list (TryMatchElement, strict: its guid or a
        node sharing its root), and that element removed (TryRemoveWhere). A miss leaves that
        entity alone."""
        target = rule.get("target") or {}
        if not isinstance(target, dict):
            raise Unsupported(f"{label}: a rule target isn't an object")
        kind = kind_named(entity_type_of(rule))
        seed = seed_ref(op.get("value"))
        builder = _builder(seed) if seed is not None else None
        if kind is not None and builder is not None and builder[1] is not _no_match:
            # RemoveOn: RemovesSeedMatches (a seed whose builder has a matcher: Seeds.CanMatch).
            self.remove_seed_matches(kind, target, op, seed, builder[1], label, undo)
            return
        if kind is None or not names_list_element(op):
            return  # matches 0 targets / "the trail names no list element" on every entity
        segs = op["segments"]
        last = segs[-1]
        index = self.guid_index() if any(isinstance(s, dict) and isinstance(s.get("guid"), str) and s["guid"]
                                         for s in segs) else None
        text = last.get("guid")
        if text is not None and not isinstance(text, str):
            raise Unsupported(f"{label}: segment '{last['member']}' has a guid that isn't text")
        for e in self.match(kind, target, label):
            named = self.step_guid(text, f"{label}: segment '{last['member']}'", e) if text else ""
            owner = self.navigate(e, segs[:-1], index, label)
            if owner is None:
                continue
            holder = self.list_value(owner, last["member"], label)
            if holder is None:
                continue  # "' holds no node" / "' is not a collection"
            k = self.match_element(self._items(holder), last, named, index, label, strict=True)
            if k is None:
                continue  # "' holds no node the trail names"
            self.remove_where(owner, last["member"], holder, lambda i, x, k=k: i == k, undo, label)

    def remove_seed_matches(self, kind, target, op, seed, matches, label, undo):
        """PackageApplier.TryRemoveSeedMatches on every matched entity: the slot (TryResolveSlot: the
        op's segments walked from the entity with the guid index when a step names a guid, else the
        entity; the op's path the member), its value null -> nothing; a list -> TryRemoveWhere of
        every element the seed's matcher accepts (<>c__DisplayClass62_0.b__0 -> Seeds.Matches: a
        Model and matcher(node, values)); anything else -> "is not a collection" (a miss)."""
        segs = op.get("segments")
        if segs is not None and not isinstance(segs, list):
            raise Unsupported(f"{label}: segments aren't a list")
        index = self.guid_index() if segs and any(
            isinstance(s, dict) and isinstance(s.get("guid"), str) and s["guid"] for s in segs) else None
        for e in self.match(kind, target, label):
            owner = self.navigate(e, segs, index, label) if segs else e
            if owner is None:
                continue
            holder = self.list_value(owner, op["path"], label)
            if holder is None:
                continue
            self.remove_where(owner, op["path"], holder,
                              lambda i, x: (lambda r: r is not None and matches(self, r, seed[2]))(self._rec(x)),
                              undo, label)

    def resolve(self, e, name, where):
        """ModifierResolver.TryResolveOpTarget on the node: `name` is a field of it.
        Returns (base value, class, decoded key) or None (the node is skipped)."""
        if name in BLOCKED_RULE or name.lower() in BLOCKED_ANY_CASE:
            return None  # "mods may not change ..."
        info = self.info.get(e.get("type"), {})
        if name not in info:
            return None  # "... has no field ..."
        typ = info[name][1]
        cls = value_class(typ, self.enums)
        if cls is None:
            raise Unsupported(f"{where}: writes '{name}', a {typ} field (only numbers, true/false, text, enums "
                              "and asset references are supported)")
        f, t = e["f"], e.get("type", "")
        key, sure = decoded_key(self.chains, e, name)
        if key is None:
            # Not serialized (ArcEmissionModel's SliceSize): the write's DerivedFields.Assign ends in
            # set_count's recompute, which overwrites it.
            return 0.0, "derived", None
        if key not in f:
            raise Unsupported(f"{where}: '{name}' isn't in the decoded {t}")
        if not sure and not _stored(self.stored, e, key) and not _through_property(self.setters, e, key):
            raise Unsupported(f"{where}: the decoded data doesn't name '{name}' of a {t} for sure")
        why = derived_refusal(t, name, self.setters.get(t, ()), self.info)
        if why:
            raise Unsupported(f"{where}: {why}")
        if cls == "number":
            v = f[key]
            if not isinstance(v, (int, float)) or isinstance(v, bool):
                raise Unsupported(f"{where}: '{name}' holds no number")
            return _f32(float(v)), cls, key  # Convert.ToSingle
        return f[key], cls, key

    def write(self, b, undo, where):
        e, field, key = b["node"], b["field"], b["key"]
        f = e["f"]
        if key is None:
            return  # recomputed by the refresh (resolve)
        ordered = sorted(b["ops"], key=lambda o: o[4])  # FieldBucket.Ordered: stable by author rank
        if b["class"] == "bool":
            raw = ordered[-1][2]  # LastRawValue, written by CascadeValueWriter.WriteSet
            if not isinstance(raw, bool):
                raise Unsupported(f"{where}: '{field}' set to {raw!r} (only true/false is supported)")
            new = raw
        elif b["class"] in ("string", "asset", "enum"):
            new = convert_leaf(ordered[-1][2], b["class"], where)  # WriteSet: CoerceLeafValue(LastRawValue)
            if b["class"] == "enum" and (not isinstance(f[key], int) or isinstance(f[key], bool)):
                raise Unsupported(f"{where}: the decoded enum '{field}' isn't a whole number")
        else:
            v, i = b["base"], 0
            while i < len(ordered):  # ResolveNodeValue: each author-rank group folds the last result
                j = i
                while j < len(ordered) and ordered[j][4] == ordered[i][4]:
                    j += 1
                v = fold(v, ordered[i:j])
                i = j
            if any(o[0] == "Set" for o in ordered):
                CONSTANT_WRITES.add((id(f), key))
            rule = ordered[-1][3]  # the deciding rule's clamps
            decl, typ = self.info.get(e.get("type"), {}).get(field, (None, None))
            v = clamp(v, rule.get("clampMin"), rule.get("clampMax"), POLICY.get((decl, field)))
            new = coerce(v, typ)
        if undo is not None:
            undo.append((f, key, f[key]))
        f[key] = new
        refresh(e, field, self.chains, self.info, undo, self.stored)  # DerivedFields.Assign / WriteSet's refresh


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
        if root != "GameModel" and not is_family_bundle(bundle):
            why.append(f"modifier rules on a {root} ({name}) aren't supported yet")
            continue
        for r in live:
            ops = ((r.get("patch") or {}).get("operations") or [])
            op = ops[0] if ops else None
            if not isinstance(op, dict) or not isinstance(op.get("path"), str) or not op["path"]:
                continue  # skipped by the game too
            kind = op_name(op.get("op", "Set"))
            if kind == "Remove":
                if r.get("replaces"):
                    why.append("structural Remove rules that replace types (TryRemoveCascadedTypes) aren't supported yet")
            elif kind == "Add":
                if r.get("replaces"):
                    why.append("structural Add rules that replace types (ReplaceBlocker) aren't supported yet")
                else:
                    why += add_value_reasons(op.get("value"), rule=True)
            elif kind == "Retype":  # (RetypeOn doesn't look at replaces)
                try:
                    seed = seed_ref(op.get("value"))
                    if seed is not None:
                        _builder(seed)
                except Unsupported as e:
                    why.append(str(e))
    return sorted(set(why))


def apply_rules(pkg, engine, protected, undo=None, off=frozenset()):
    """RuntimeModService.ApplyModifiers, Values pass: the GameModel-rooted bundles in package
    order, each on the model the previous ones left. `off`: RuleKeys the conflict resolution
    turned off. Returns failures."""
    failed = []
    pid = package_id(pkg)
    for n, bundle in enumerate(pkg.get("modifiers") or []):
        if not isinstance(bundle, dict) or bundle.get("enabled", True) is False:
            continue
        dead = {r for r in range(len(bundle.get("rules") or [])) if rule_key(pid, n, r) in off}
        try:
            engine.run_bundle(bundle, protected, undo, f"modifier bundle '{bundle.get('name') or n}'", dead)
        except Unsupported as e:
            failed.append(str(e))
    return failed


# ---- logic rules ---------------------------------------------------------------------------------
#
# ApplyInOrder (4): the Logic pass (PassesOf(Logic); InPhase: IsLogic, the primary op's kind 7).
# Per bundle (a disabled one runs nothing) PassSteps takes its rules in InApplyOrder (disabled /
# turned-off rules skipped); CollectRule only lists each Logic rule, and FinishPass runs
# ModifierApplier.ApplyLogic on them in that order after the (empty) buckets:
# - LogicRules.TryReadHeader(op): op kind Logic, Args = the value (a JObject, or a string starting
#   "{" parsed as one), "logic" a JSON string (the id; empty: nothing), "v" an integer
#   (FilterParseUtil.TryReadInt; else 1);
# - LogicRules.TryGet(id): the registry (LogicRules.cctor) holds one rule, RangeFromTowerLogic, Id
#   "range.fromTower" (String.Equals, Ordinal); another id: "names logic ... which this build does
#   not have", nothing written;
# - ModifierResolver.Resolve(rule, op): the Values pass's targets (entities by filters, the segments
#   walked with the guid index, the path a field: GetField);
# - per target (PassScope.MayChange: no scope on a plain apply) LogicContext(entity, node, field,
#   args, version) -> TryCompute -> WriteLogicResult: a Numeric field gets TryToFloat(result),
#   ModifierPolicy.ClampToPolicy(field, v, no rule clamps), NumericFieldWriter.Coerce,
#   DerivedFields.Assign; ProtectedFields aren't consulted.
# RangeFromTowerLogic.TryCompute: the node must be an AttackModel (IsInstanceOfType; else "reached a
# X, not an attack", nothing); an entity of exactly TowerModel gives its range (TowerModel +0x64),
# or 9999999f (.rdata 0x1843e8de8) when isGlobalRange (+0x69); any other entity the args' "recorded"
# when it is a JSON integer or float (LogicContext.HasNumber / Number: Value<float>); else nothing.
LOGIC_IDS = {"range.fromTower"}
TOWER_MODEL = "Assets.Scripts.Models.Towers.TowerModel"
# (The AttackModel's full name: Assets.Scripts.Models.Towers.Behaviors.Attack; the short-namespace
# one matched nothing, so every range.fromTower rule was skipped as "not an attack": recording
# btd6mod_asb_black_speed, a global copy of the Dart Monkey keeping its 32 range.)
ATTACK_MODEL = "Assets.Scripts.Models.Towers.Behaviors.Attack.AttackModel"
GLOBAL_RANGE = 9999999.0


def _logic_args(value):
    """LogicRules.Args: the op value as a JObject (a string starting with '{' parsed), else None."""
    if isinstance(value, dict):
        return value
    if isinstance(value, str) and value.startswith("{"):
        try:
            v = json.loads(value)
        except ValueError:
            return None
        return v if isinstance(v, dict) else None
    return None


def logic_header(op):
    """LogicRules.TryReadHeader: (id, version) or None."""
    if op_name(op.get("op", "Set")) != "Logic":
        return None
    args = _logic_args(op.get("value"))
    if args is None:
        return None
    lid = args.get("logic")
    lid = lid if isinstance(lid, str) else None
    v = args.get("v")
    version = v if isinstance(v, int) and not isinstance(v, bool) and -2 ** 31 <= v < 2 ** 31 else 1
    return (lid, version) if lid else None


def apply_logic(pkg, engine, undo=None, off=frozenset()):
    """The Logic pass of one package (see above). Returns failures."""
    pid = package_id(pkg)
    for n, bundle in enumerate(pkg.get("modifiers") or []):
        if not isinstance(bundle, dict) or bundle.get("enabled", True) is False:
            continue
        name = f"modifier bundle '{bundle.get('name') or n}'"
        rules = [(i, r) for i, r in enumerate(bundle.get("rules") or []) if isinstance(r, dict)]
        try:
            for i in apply_order(engine, rules, name):
                k, rule = rules[i]
                if rule.get("enabled", True) is False or rule_key(pid, n, k) in off:
                    continue
                ops = ((rule.get("patch") or {}).get("operations") or [])
                op = ops[0] if ops else None
                if not isinstance(op, dict) or not isinstance(op.get("path"), str) or not op["path"]:
                    continue
                head = logic_header(op)
                if op_name(op.get("op", "Set")) != "Logic" or head is None or head[0] not in LOGIC_IDS:
                    continue  # not a logic rule / no header / a logic this build doesn't have
                engine.run_logic(rule, op, _logic_args(op.get("value")), undo, f"{name}, rule '{rule.get('label') or k}'")
            engine.invalidate_index()  # FinishPass
        except Unsupported as e:
            return [str(e)]
    return []


# ---- several BTD6 mods at once -------------------------------------------------------------------
#
# PackageApply.RunPhase: the Mod Manager's enabled mods in load order (ModRegistry.EnabledInLoadOrder)
# run one after another on the model the previous ones left, after
# RuntimeModService.BuildConflictResolution computed, on the unmodded model, which rules
# (ModifierConflictResolver.ComputeSkips) and which patch ops (AddPatchConflicts) a later mod takes
# over. Both only apply with 2+ mods (one mod: no skips).

# CombineMode (TolerantEnumConverter: unknown names read as Unknown).
COMBINE = {"unknown": -1, "accumulate": 0, "override": 1}


def rule_key(pid, bundle, rule):
    """RuntimeModService.RuleKey: '{0}:{1}:{2}' (package id, bundle index, rule index)."""
    return f"{pid}:{bundle}:{rule}"


def combine_mode(v):
    if isinstance(v, bool):
        return 0
    if isinstance(v, int):
        return v
    if isinstance(v, str):
        return COMBINE.get(v.lower(), -1)
    return 0  # (missing: the constructor's Accumulate)


def segments_text(segs, where):
    """FieldKeyBuilder.ResolvedSegmentsText: per step its member ('?' for none), a hint, '.'. The
    hint is '{guid}' (ResolvedGuidText: the step's guid as ModelGuid text), else
    '[whereEquals#dupIndex]' / '[whereEquals]', else '[whereIndex]'. Guids a mod made (seed and
    recipe nodes) aren't built by the import (refused)."""
    if not isinstance(segs, list):
        return ""
    out = []
    for st in segs:
        if not isinstance(st, dict):
            continue
        m = st.get("member")
        out.append(m if isinstance(m, str) else "?")
        g = st.get("guid")
        hint = _guid_text(g, f"{where}: segment '{m}'") if isinstance(g, str) and g else None
        if hint and int(hint, 16):
            out.append("{" + hint + "}")
        elif isinstance(st.get("whereEquals"), str) and st["whereEquals"]:
            di = st.get("dupIndex")
            out.append("[" + st["whereEquals"] + (f"#{di}" if isinstance(di, int) and not isinstance(di, bool) else "") + "]")
        elif isinstance(st.get("whereIndex"), int) and not isinstance(st.get("whereIndex"), bool):
            out.append(f"[{st['whereIndex']}]")
        out.append(".")
    return "".join(out)


def rule_slots(pkgs, engine):
    """RuntimeModService.AddRuleSlots for every package: a RuleSlot per enabled, non-structural rule
    with a primary op and a path (bundles enabled or not): package index, order (bundle index *
    100000 + rule index), RuleKey, field key (RuleFieldKey: entity type + '.' + segments text +
    path), combine mode and the guids of the entities it matches (GameModel roots only; None
    otherwise, which every slot covers)."""
    slots = []
    for p, pkg in enumerate(pkgs):
        pid = package_id(pkg)
        for b, bundle in enumerate(pkg.get("modifiers") or []):
            if not isinstance(bundle, dict):
                continue
            game_root = (bundle.get("rootType") or "GameModel") == "GameModel"
            for r, rule in enumerate(bundle.get("rules") or []):
                if not isinstance(rule, dict) or rule.get("enabled", True) is False:
                    continue
                ops = ((rule.get("patch") or {}).get("operations") or [])
                op = ops[0] if ops else None
                if not isinstance(op, dict) or not isinstance(op.get("path"), str) or not op["path"]:
                    continue
                if op_name(op.get("op", "Set")) in ("Add", "Remove", "Retype"):
                    continue
                et = entity_type_of(rule)
                where = f"{pid or 'a mod'}, rule '{rule.get('label') or r}'"
                field = f"{et}.{segments_text(op.get('segments'), where)}{op['path']}"
                guids = None
                if game_root:
                    target = rule.get("target") or {}
                    if not isinstance(target, dict):
                        raise Unsupported(f"{where}: a rule target isn't an object")
                    kind = kind_named(et)
                    ents = engine.match(kind, target, where) if kind else []
                    guids = {engine.model.guid_of[e["i"]] for e in ents if engine.model.guid_of.get(e["i"])}
                slots.append({"pkg": p, "order": b * 100000 + r, "key": rule_key(pid, b, r), "field": field,
                              "combine": combine_mode(rule.get("combineMode")), "guids": guids})
    return slots


def rule_skips(slots):
    """ModifierConflictResolver.ComputeSkips: slots grouped by field key; a slot loses when a slot
    of its group from a later package, or from the same package with combine mode Override and a
    later order, covers it (Covers: either guid set unknown, or the loser's a subset of the
    winner's: ISet.IsSubsetOf). Returns the losing RuleKeys."""
    groups = {}
    for s in slots:
        if s["field"] and s["key"]:
            groups.setdefault(s["field"], []).append(s)
    out = set()
    for group in groups.values():
        for s in group:
            for o in group:
                later = s["pkg"] < o["pkg"] or (s["pkg"] == o["pkg"] and o["combine"] == 1 and s["order"] < o["order"])
                if later and (o["guids"] is None or s["guids"] is None or s["guids"] <= o["guids"]):
                    out.add(s["key"])
                    break
    return out


def patch_skips(pkgs, model, engine, setters):
    """RuntimeModService.AddPatchConflicts / AddOpConflict in load order: every Set / Inc / Mul op
    with an id is located (TryLocateOp) on its anchor; the op that owned that (node, field) before
    is skipped and the new one owns it. (Within one package too.) Returns the skipped
    ScopedOpIds."""
    owners, out = {}, set()
    for pkg in pkgs:
        for bundle in pkg.get("patches") or []:
            if not isinstance(bundle, dict):
                continue
            for ps in bundle.get("targets") or []:
                if not isinstance(ps, dict):
                    continue
                text = str((ps.get("selector") or {}).get("guid") or "").lower()
                node = clone_root_node(model, bundle, text) or model.by_guid.get(text)
                if node is None:
                    continue
                for op in ps.get("operations") or []:
                    if not isinstance(op, dict) or not op.get("id") or op_name(op.get("op", "Set")) not in EXACT_OPS:
                        continue
                    if not isinstance(op.get("path"), str) or not op["path"]:
                        continue
                    try:
                        rec, _, _ = locate(model, model.objs[node], op, engine, setters, "")
                    except Unsupported:
                        continue  # (apply refuses the same op)
                    k = (rec["i"], site_name(op))
                    if k in owners:
                        out.add(owners[k])
                    owners[k] = scoped_op(pkg, bundle, op)
    return out


# ---- TowerFamilyModel packages (new towers) ------------------------------------------------------
#
# A bundle rooted on a TowerFamilyModel (research/mods-import.md, "TowerFamily clone rules" and "seventh
# run"): the game copies the base family `sourceId` under the mod's `rootId` (TowerFamilySources.Build:
# TowerFamilyModel.Rescope renames the base id, each tower and each upgrade to rootId + "_" + id, and
# every base model guid / link is XOR-ed with the root's mask). The bundle's patches and rules name the
# BASE guids and the renamed ids and only touch that copy. Here: the copy is made in the decoded model
# (clone_family), the rules / patch targets resolve their guids inside it while the package part runs
# (enter_scope: the base guids point at the copy and the originals answer to none), and it stays in the
# GameModel's towers / upgrades lists under its masked guids so build_game_data sees a tower
# "<rootId>_<sourceId>" with its tiers.

def is_family_bundle(b):
    return isinstance(b, dict) and str(b.get("rootType") or "").lower() == "towerfamilymodel"


def family_singleton_set(bundle, ps, op):
    """A Set on the family model itself (a TowerFamilyModel bundle's singleton target, no guid)."""
    sel = (ps or {}).get("selector") or {}
    return (isinstance(op, dict) and is_family_bundle(bundle) and (ps or {}).get("type") == "TowerFamilyModel"
            and sel.get("isSingleton") is True and not sel.get("guid") and op_name(op.get("op", "Set")) == "Set"
            and isinstance(op.get("path"), str) and bool(op["path"]))


def family_roots(pkg):
    """rootId -> sourceId ('' when no patch bundle names the source family), in bundle order, for the
    package's TowerFamilyModel bundles."""
    out = {}
    for key in ("patches", "modifiers"):
        for b in pkg.get(key) or []:
            if is_family_bundle(b) and isinstance(b.get("rootId"), str) and b["rootId"]:
                src = b.get("sourceId") if isinstance(b.get("sourceId"), str) else ""
                if not out.get(b["rootId"]):
                    out[b["rootId"]] = src
    return out


def family_part(pkg, root_id):
    """The package with every bundle blanked ({}: indexes, and so rule keys, stay) except the
    TowerFamilyModel bundles of `root_id` (None: except the ones that aren't family bundles)."""
    def keep(b):
        if root_id is None:
            return not is_family_bundle(b)
        return is_family_bundle(b) and b.get("rootId") == root_id
    out = dict(pkg)
    for key in ("patches", "modifiers"):
        if key in pkg:
            out[key] = [b if keep(b) else {} for b in pkg[key] or []]
    return out


def _hex_guid(g):
    return isinstance(g, str) and len(g) == 32 and all(c in "0123456789abcdef" for c in g)


def is_hero_source(model, tower_id):
    """True when `tower_id` is a hero's base tower (a HeroDetailsModel names it)."""
    return any(r["type"] == "HeroDetailsModel" and r["f"].get("towerId") == tower_id for r in model.objs.values())


def clone_family(model, root_id, source_id, undo, where):
    """TowerFamilySources.Build on the decoded model: deep copies of the TowerModels of base family
    `source_id` (its base tower and the "<source>-xyz" tiers, no paragon) and of the UpgradeModels
    they name, strings equal to an old id renamed to root_id + "_" + id (Rescope + RewriteStrings:
    baseId, _name, an upgrade path's upgrade name, applied upgrade names), every guid / link masked,
    appended to the GameModel's towers / upgrades. Returns [(base record id, copy record id)] for the
    nodes that have a guid. Undo-logged."""
    if not source_id:
        raise Unsupported(f"{where}: the tower family {root_id} names no source family")
    root = model.objs[model.root]
    order = {i: n for n, i in enumerate(_container_items(model, root["f"].get("towers")))}
    sep = " " if is_hero_source(model, source_id) else "-"  # a hero's levels are "<id> 2" .. "<id> 20"
    bases = sorted((r for r in model.objs.values() if r["type"] == "TowerModel" and r["f"].get("baseId") == source_id
                    and not r["f"].get("isParagon") and isinstance(r["f"].get("_name"), str)
                    and (r["f"]["_name"] == source_id or r["f"]["_name"].startswith(source_id + sep))),
                   key=lambda r: (order.get(r["i"], 10 ** 9), r["i"]))
    if not bases:
        raise Unsupported(f"{where}: no tower family {source_id} in this game data")
    ids = [r["f"]["_name"] for r in bases]
    mask = derive_mask(root_key({"rootType": "TowerFamilyModel", "rootId": root_id}))
    seen, stack, names = set(), [r["i"] for r in bases], []
    while stack:  # the nodes the towers own (no back links to the GameModel)
        k = stack.pop()
        if k in seen:
            continue
        seen.add(k)
        rec = model.objs.get(k)
        if rec is not None:
            if rec["type"] == "UpgradePathModel" and isinstance(rec["f"].get("upgrade"), str):
                names.append(rec["f"]["upgrade"])
            stack += _child_ids(model, rec["f"])
        elif k in model.values:
            stack += _child_ids(model, model.values[k])
    names = sorted(set(names))
    upgrades = [r for r in model.objs.values() if r["type"] == "UpgradeModel" and r["f"].get("_name") in names]
    ren = family_rename_map(root_id, source_id, ids, names)
    memo = {}

    def dup(k):
        if k in memo:
            return memo[k]
        new = memo[k] = model._id()
        if k in model.objs:
            src = model.objs[k]
            rec = {"i": new, "type": src["type"], "f": {}}
            model.objs[new] = rec
            undo.append((model.objs, new, ABSENT))
            rec["f"] = {n: cv(v) for n, v in src["f"].items()}
        else:
            model.values[new] = cv(model.values[k])
            model.values_changed = True
            undo.append((model.values, new, ABSENT))
        return new

    def cv(v):
        if isinstance(v, str):
            return ren.get(v, v)
        if isinstance(v, dict):
            if "$ref" in v and len(v) == 1:
                return {"$ref": dup(v["$ref"])}
            return {n: (_dup_items(x) if n == "items" and "_container" in v else cv(x)) for n, x in v.items()}
        if isinstance(v, list):
            return [cv(x) for x in v]
        return v

    def _dup_items(items):
        return [dup(i) if isinstance(i, int) and not isinstance(i, bool) and (i in model.objs or i in model.values) else i
                for i in items]
    copies = [dup(r["i"]) for r in bases]
    model.family_bases[root_id] = (ren[source_id], source_id)
    ups = [dup(r["i"]) for r in upgrades]
    pairs = []
    for old, new in memo.items():
        g = model.guid_of.get(old) if old in model.objs else None
        if g and _hex_guid(g):
            m = mask_guid(g, mask)
            link = model.link_of.get(old)
            for table, v in ((model.guid_of, m), (model.link_of, mask_guid(link, mask) if _hex_guid(link) else None)):
                undo.append((table, new, ABSENT))
                if v:
                    table[new] = v
            undo.append((model.by_guid, m, model.by_guid.get(m, ABSENT)))
            model.by_guid[m] = new
            pairs.append((old, new))
    for field, new_ids in (("towers", copies), ("upgrades", ups)):
        ref = root["f"].get(field)
        cur = model.values.get(ref["$ref"]) if isinstance(ref, dict) else None
        if isinstance(cur, dict) and isinstance(cur.get("items"), list):
            undo.append((model.values, ref["$ref"], cur))
            model.values[ref["$ref"]] = dict(cur, items=cur["items"] + new_ids, len=len(cur["items"]) + len(new_ids))
            model.values_changed = True
    return pairs


def _container_items(model, ref):
    c = model.values.get(ref["$ref"]) if isinstance(ref, dict) and "$ref" in ref else None
    return [i for i in (c.get("items") or []) if isinstance(i, int)] if isinstance(c, dict) else []


def _child_ids(model, v):
    """Record ids a field value (or a stored container) refers to."""
    out = []
    if isinstance(v, dict):
        if "$ref" in v and len(v) == 1:
            out.append(v["$ref"])
        else:
            if "_container" in v:
                out += [i for i in v.get("items") or [] if isinstance(i, int) and not isinstance(i, bool)
                        and (i in model.objs or i in model.values)]
            for x in v.values():
                if isinstance(x, (dict, list)):
                    out += _child_ids(model, x)
    elif isinstance(v, list):
        for x in v:
            if isinstance(x, (dict, list)):
                out += _child_ids(model, x)
    return out


def enter_scope(model, pairs):
    """The per-tower guid scope of a family bundle: each base guid names the copy's node (by_guid, and
    the copy's own guid), the original answers to none. Returns the undo log to restore()."""
    local = []
    for old, new in pairs:
        g = model.guid_of.get(old)
        if not g:
            continue
        link = model.link_of.get(old)
        local.append((model.by_guid, g, model.by_guid.get(g, ABSENT)))
        model.by_guid[g] = new
        for table, key, v in ((model.guid_of, new, g), (model.link_of, new, link)):
            local.append((table, key, table.get(key, ABSENT)))
            if v:
                table[key] = v
            else:
                table.pop(key, None)
        local.append((model.guid_of, old, g))
        model.guid_of.pop(old, None)
    return local


def apply_packages(pkgs, model, fields=None, undo=None, setters=None, chains=None, info=None, stored=None, getters=None,
                   flags=None, enums=None):
    """PackageApply.RunPhase on the GameModel: the conflict resolution (2+ packages), then each
    package's ApplyInOrder: its patches (minus skipped ops), then its Values pass (minus turned-off
    rules) leaving alone the fields its own patches set on entities. Returns failures."""
    engine = RuleEngine(model, chains or {}, info or {}, setters, getters, stored)
    engine.flags = flags or {}
    engine.enums = enums or set()
    off, skips = set(), set()
    if len(pkgs) >= 2:
        try:
            off = rule_skips(rule_slots(pkgs, engine))
        except Unsupported as e:
            return [str(e)]
        skips = patch_skips(pkgs, model, engine, setters)
    removes = []
    mine = undo if undo is not None else []
    for whole in pkgs:
        roots = family_roots(whole)
        parts = [(whole, None)] if not roots else (
            ([(family_part(whole, None), None)] if any(not is_family_bundle(b) for k in ("patches", "modifiers")
                                                       for b in whole.get(k) or []) else [])
            + [(family_part(whole, r), r) for r in roots])
        for pkg, family in parts:
            protected, local = set(), None
            if family is not None:
                try:
                    pairs = clone_family(model, family, roots[family], mine, f"tower family {family}")
                except Unsupported as e:
                    return [str(e)]
                engine._ents.clear()  # the copies are new entities
                engine._families.clear()
                engine.invalidate_index()
                local = enter_scope(model, pairs)
            try:
                failed = apply_structural(pkg, engine, undo)
                if not failed:  # (a family's Removes run inside its scope)
                    failed = apply(pkg, model, fields, undo, setters, protected, chains, info, stored, engine, skips,
                                   removes if family is None else None)
                if not failed:
                    failed = apply_rules(pkg, engine, protected, undo, off)
                if not failed:
                    failed = apply_logic(pkg, engine, undo, off)
            finally:
                if local is not None:
                    restore(local)
                    engine.invalidate_index()
            if failed:
                return failed
    # ApplyWork: every package's patch Removes after the last package (ApplyDeferredRemoves).
    return apply_removes(removes, model, engine, undo)


# ---- the Mod Manager (ModManagerData in the BTD6 profile) ----------------------------------------

def _xtime(a):
    return ((a << 1) ^ 0x1B) & 0xFF if a & 0x80 else a << 1


def _gmul(a, b):
    r = 0
    while b:
        if b & 1:
            r ^= a
        a, b = _xtime(a), b >> 1
    return r


def _aes_tables():
    inv = [0] * 256
    for a in range(1, 256):
        inv[a] = next(b for b in range(1, 256) if _gmul(a, b) == 1)
    sbox = []
    for a in range(256):
        x = inv[a]
        s = x ^ ((x << 1 | x >> 7) & 0xFF) ^ ((x << 2 | x >> 6) & 0xFF) ^ ((x << 3 | x >> 5) & 0xFF) ^ ((x << 4 | x >> 4) & 0xFF) ^ 0x63
        sbox.append(s)
    isbox = [0] * 256
    for a, s in enumerate(sbox):
        isbox[s] = a
    mul = {k: [_gmul(a, k) for a in range(256)] for k in (9, 11, 13, 14)}
    return sbox, isbox, mul


def aes_cbc_decrypt(data, key, iv, unpad=True):
    """AES-CBC decryption (FIPS-197, any key size), PKCS#7 padding removed (unpad)."""
    sbox, isbox, mul = _aes_tables()
    nk = len(key) // 4
    nr = nk + 6
    w = [list(key[4 * i:4 * i + 4]) for i in range(nk)]
    rcon = 1
    for i in range(nk, 4 * (nr + 1)):
        t = list(w[i - 1])
        if i % nk == 0:
            t = [sbox[b] for b in t[1:] + t[:1]]
            t[0] ^= rcon
            rcon = _xtime(rcon)
        elif nk > 6 and i % nk == 4:
            t = [sbox[b] for b in t]
        w.append([a ^ b for a, b in zip(w[i - nk], t)])
    rk = [sum((w[4 * r + c] for c in range(4)), []) for r in range(nr + 1)]
    m9, m11, m13, m14 = mul[9], mul[11], mul[13], mul[14]
    out, prev = bytearray(), bytes(iv)
    for off in range(0, len(data) - len(data) % 16, 16):
        block = data[off:off + 16]
        s = [b ^ k for b, k in zip(block, rk[nr])]
        for r in range(nr - 1, -1, -1):
            # InvShiftRows + InvSubBytes (column-major state: byte i is row i % 4, column i // 4)
            s = [isbox[s[((i // 4 - i % 4) % 4) * 4 + i % 4]] for i in range(16)]
            s = [b ^ k for b, k in zip(s, rk[r])]
            if r:
                t = []
                for c in range(4):
                    a0, a1, a2, a3 = s[4 * c:4 * c + 4]
                    t += [m14[a0] ^ m11[a1] ^ m13[a2] ^ m9[a3], m9[a0] ^ m14[a1] ^ m11[a2] ^ m13[a3],
                          m13[a0] ^ m9[a1] ^ m14[a2] ^ m11[a3], m11[a0] ^ m13[a1] ^ m9[a2] ^ m14[a3]]
                s = t
        out += bytes(a ^ b for a, b in zip(s, prev))
        prev = block
    if not unpad:
        return bytes(out)
    pad = out[-1] if out else 0
    if not 1 <= pad <= 16 or out[-pad:] != bytes([pad]) * pad:
        raise ValueError("bad padding")
    return bytes(out[:-pad])


def decode_profile(raw):
    """A local Profile.Save (NK's LiNK file storage): int32 2, int32 n, n header bytes, then the
    encrypted body: uint64 2, a 24-byte salt, AES-128-CBC (key and IV from PBKDF2-SHA1 of the
    password '11' over the salt, 10 rounds: IV = bytes 0-15, key = 16-31) of zlib-compressed JSON
    (the ProfileModel)."""
    if len(raw) < 8:
        raise ValueError("profile too short")
    ver, n = struct.unpack_from("<ii", raw)
    body = raw[8 + n:] if ver == 2 and 0 <= n < len(raw) else raw
    if len(body) < 48 or struct.unpack_from("<Q", body)[0] != 2 or (len(body) - 32) % 16:
        raise ValueError("unknown profile framing")
    d = hashlib.pbkdf2_hmac("sha1", b"11", body[8:32], 10, 32)
    plain = zlib.decompress(aes_cbc_decrypt(body[32:], d[16:], d[:16]))
    obj = json.loads(plain.decode("utf-8-sig"))
    if not isinstance(obj, dict):
        raise ValueError("not a profile")
    return obj


def default_profile():
    """The BTD6 profile (BTD6_PROFILE overrides): Steam keeps it in
    userdata/<account>/960090/local/link/PRODUCTION/current/Profile.Save; the newest one wins."""
    if os.environ.get("BTD6_PROFILE"):
        return os.environ["BTD6_PROFILE"]
    steam = []
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Valve\Steam") as k:
            steam.append(winreg.QueryValueEx(k, "SteamPath")[0])
    except (ImportError, OSError):
        pass
    steam += [r"C:\Program Files (x86)\Steam", os.path.join(os.path.expanduser("~"), "Library", "Application Support", "Steam")]
    found = []
    for s in steam:
        users = os.path.join(s, "userdata")
        if os.path.isdir(users):
            for u in os.listdir(users):
                p = os.path.join(users, u, "960090", "local", "link", "PRODUCTION", "current", "Profile.Save")
                if os.path.isfile(p):
                    found.append(p)
    return max(found, key=os.path.getmtime) if found else None


def load_order(profile):
    """ModRegistry.EnabledInLoadOrder as RuntimeModService sees it: nothing when the Mod Manager's
    switch is off (modsOff); else the ids of the enabled entries (SyncWithProfile: an entry's
    enabled flag), ordered by their first place in the entry list (GetProfileOrder: TryAdd).
    None: the profile has no Mod Manager data."""
    mm = profile.get("modManagerData") if isinstance(profile, dict) else None
    if not isinstance(mm, dict):
        return None
    if mm.get("modsOff") is True:
        return []
    order, enabled = {}, {}
    for i, e in enumerate(mm.get("mods") or []):
        if not isinstance(e, dict) or not isinstance(e.get("id"), str) or not e["id"]:
            continue
        order.setdefault(e["id"], i)
        enabled[e["id"]] = e.get("enabled") is True  # (a later entry of the same id decides)
    return sorted((i for i, on in enabled.items() if on), key=lambda i: order[i])


# ---- the Mod Editor's catalog ---------------------------------------------------------------------
#
# RustTD6's own Mod Editor (renderer/src/mod_editor.rs, docs/dev/MOD_EDITOR.md) edits the fields
# BTD6 58.0's editor shows, read from its view models (decompiled: TowerViewModel's
# <BuildTowerLevelGroups>b__174_0 / _1 sliders and tags, BuildUpgradeCostSlider, the weapon tab's
# <BuildTabsIfApplicable>b__184_3 and the ability tab's b__184_0, BloonViewModel's <BuildGroups>
# lambdas, PowerViewModel's BuildStats / BuildFlags, KnowledgeViewModel's BuildGroups). The catalog
# names each one's node (guid), the trail to it from its entity (CascadeAuthoring.SlimSegments:
# member + guid per step), its value, and why the import can't take a change to it (the same
# checks RuleEngine.resolve makes), so a rule the editor writes imports exactly.

# (field, label key in the ModEditor localization)
ED_TOWER = [("cost", "PlacementCost"), ("range", "TowerRange"), ("displayScale", "TowerSize")]
ED_TOWER_FLAGS = [("isGlobalRange", "GlobalRange"), ("blockSelling", "BlockSelling"),
                  ("ignoreBlockers", "IgnoreBlockers"), ("ignoreStun", "IgnoreStun")]
ED_UPGRADE = [("cost", "UpgradeCost"), ("xpCost", "XpCost")]
ED_ATTACK = [("range", "AttackRange")]
ED_WEAPON = [("rate", "AttackSpeed")]
ED_PROJECTILE = [("pierce", "ProjectilePierce"), ("maxPierce", "ProjectileMaxPierce"),
                 ("radius", "ProjectileRadius"), ("scale", "ProjectileSize")]
ED_DAMAGE = [("damage", "ProjectileDamage")]
ED_TRAVEL = {"TravelStraitModel": [("speed", "ProjectileSpeed"), ("lifespan", "ProjectileLifespan")],
             "ArriveAtTargetModel": [("timeToTake", "ProjectileTravelTime")]}
ED_ABILITY = [("cooldown", "AbilityCooldown"), ("maxActivationsPerRound", "MaxActivationsPerRound"),
              ("additionalCharges", "AdditionalCharges")]
ED_BLOON = [("speed", "Speed"), ("maxHealth", "Health"), ("leakDamage", "LeakDamage"), ("danger", "Danger"),
            ("radius", "Radius")]
ED_BLOON_FLAGS = [("isImmuneToSlow", "ImmuneToSlow"), ("rotateToFollowPath", "RotateToFollowPath")]
# BloonViewModel.OnBind's WireNestedFloat on the bloon's DistributeCashModel (`_cashForPop`):
# what a pop pays. (Its camo / regrow / fortified switches also rewrite tags and the GrowModel
# (BindTagFollows, SyncGrowModel), and the immunities are bloonProperties bits: not offered yet.)
ED_BLOON_CASH = [("cash", "CashPerPop")]
# BloonViewModel.OnBind's four immunity switches over bloonProperties (VERIFIED-DECOMP @0x1806d7430:
# _immuneSharp / _immuneExplosion / _immuneFreezing / _immuneEnergy bound to bits 1 / 2 / 4 / 8 of
# _vvmBloonProperties, i.e. Lead / Black / White / Purple). One catalog field (kind "bits") whose
# "m" lists each switch's bit and label key (the keys are ours: the editor's own text isn't dumped).
ED_BLOON_BITS = [(1, "ImmuneToSharp"), (2, "ImmuneToExplosion"), (4, "ImmuneToFreezing"), (8, "ImmuneToEnergy")]
ED_POWER = [("cost", "Cost")]
ED_POWER_FLAGS = [("canBeActivatedBetweenRounds", "CanBeActivatedBetweenRounds")]
ED_KNOWLEDGE = [("monkeyMoneyCost", "MonkeyMoneyCost"), ("investmentRequired", "InvestmentRequired")]
# The seeds a weapon's Effects offer, by the slot they go in (Seeds' Projectile<T> / Weapon<T> /
# Emission<T> builders): a projectile's behaviors, a weapon's behaviors, a weapon's emission (retype).
SEEDS_PROJECTILE = ["homing", "slow", "freeze", "knockback", "pushBack", "bounce", "wind", "pierceRegen", "reHit",
                    "acidPool", "cleanse", "dot", "cash", "cashOnPop", "extraDamage.moab", "extraDamage.ceramic",
                    "extraDamage.fortified", "extraDamage.camo", "extraDamage.lead"]
SEEDS_WEAPON = ["burst", "crit", "spread"]
SEEDS_EMISSION = ["emission.single", "emission.aimed", "emission.arc", "emission.randomArc", "emission.parallel",
                  "emission.random"]
CATALOG_DIR = "mod_editor"  # <local_extracted>/game_model/mod_editor/{catalog.json, towers/<baseId>.json}


def _sprite_name(v):
    """'MonkeyIcons[DartMonkeyIcon]' -> 'DartMonkeyIcon' (an atlas sprite's name)."""
    if not isinstance(v, str) or not v:
        return None
    m = re.match(r"^[^\[]*\[([^\]]+)\]$", v)
    return m.group(1) if m else (None if re.fullmatch(r"[0-9a-f]{32}", v) else v)


def prefab_names(root):
    """Display GUID -> prefab name (without .prefab), as build_game_data.py's prefab_name: the keyed
    GUIDs (catalog_guids.json), the shifted catalog entries (P-CATSHIFT there), then
    catalog_prefabs.json; "" when unknown."""
    def load(name):
        try:
            with open(os.path.join(root, name), encoding="utf-8") as f:
                return json.load(f)
        except (OSError, ValueError, TypeError):
            return {}
    prefabs, keyed = load("catalog_prefabs.json"), load("catalog_guids.json")
    plist = list(prefabs.items())
    shifted = {g: n2 for (g, _), (g2, n2) in zip(plist, plist[1:]) if g not in keyed and g2 in keyed and keyed[g2] != n2}

    def name(guid):
        n = keyed.get(guid or "") or shifted.get(guid or "") or prefabs.get(guid or "") or ""
        return n[:-len(".prefab")] if n.endswith(".prefab") else ""
    return name


class EditorCatalog:
    """What the Mod Editor lists and edits, from the decoded model."""

    def __init__(self, engine, root=None):
        self.eng, self.model = engine, engine.model
        self.prefab_name = prefab_names(root)
        try:
            self.bloon_sprites = {os.path.splitext(f)[0] for f in os.listdir(os.path.join(root, "sprites", "Bloons"))}
        except (OSError, TypeError):
            self.bloon_sprites = set()

    def guid(self, rec):
        return self.model.guid_of.get(rec["i"]) if rec else None

    def field(self, rec, name, label, group, segs):
        """A field entry, or None when the node hasn't it. "x": why the import can't change it."""
        f = rec["f"] if rec else None
        if not f or name not in f or self.guid(rec) is None:
            return None
        v = f[name]
        if isinstance(v, bool):
            kind = "b"
        elif isinstance(v, int):
            kind = "i"
        elif isinstance(v, float):
            kind = "f"
        else:
            return None
        out = {"k": f"{self.guid(rec)}:{name}", "l": label, "g": group, "t": kind, "v": v, "n": self.guid(rec),
               "p": name, "s": [list(s) for s in segs]}
        try:
            if self.eng.resolve(rec, name, rec.get("type")) is None:
                out["x"] = "mods may not change this field"
        except Unsupported as e:
            out["x"] = str(e).split(": ", 1)[-1]
        if (str(rec.get("type", "")).rsplit(".", 1)[-1], name) in UNREAD_FIELDS:
            out["x"] = "RustTD6's game data doesn't read this field yet"
        return out

    def bits(self, rec, name, spec):
        """A flags field shown as one switch per bit (kind "bits"; "m": [[bit, label key], ...]).
        A field the decode left out is its default, 0."""
        f = rec["f"] if rec else None
        if not f or self.guid(rec) is None or not isinstance(f.get(name, 0), int) or isinstance(f.get(name, 0), bool):
            return []
        had = name in f
        f.setdefault(name, 0)
        try:
            out = self.field(rec, name, "BloonProperties", "Properties", [])
        finally:
            if not had:
                f.pop(name, None)
        if out is None:
            return []
        out["t"], out["m"] = "bits", [list(x) for x in spec]
        return [out]

    def fields(self, rec, spec, group, segs):
        return [x for x in (self.field(rec, n, label, group, segs) for n, label in spec) if x]

    # BossType's names (Il2CppAssets.Scripts.Data.Boss.BossType).
    BOSS_TYPES = {"bloonarius", "lych", "vortex", "dreadbloon", "phayze", "blastapopoulos", "diamondback"}
    # SimpleViewTrees.GetColorKey @0x1807cf580: overlayClass -> its colour (0-5, and 6-11 again).
    COLOR_KEYS = ["Red", "Blue", "Green", "Yellow", "Pink", "White"]

    def bloon_browse(self, bloons):
        """The game browser's place for each bloon, SimpleViewTrees.BuildBloons @0x1807ce570
        (VERIFIED-DECOMP): id(record) -> [section, group key, dontShowInSandboxOnRelease,
        layerNumber]; left out: the variants (BloonType.BaseType @0x1814b8e30 removes "Regrow",
        "Fortified", "Camo"; only ids it leaves unchanged are listed) and basic-less bloons a boss
        spawns (TryRouteToBoss @0x1807066d0). Sections in order: "Bloons" and "MOABs" (grouped by
        GetColorKey: baseId, else the overlay's colour, else id, else "Other"), "Bosses"
        (IsBossFamily @0x1807061b0: isBoss and a BossType baseId; BossLeaves groups by baseId) and
        "Special" (IsSpecialBloon @0x1807d0060: a legendsType, overlayClass 23, or "Golden" in the
        id; grouped by baseId or id).
        HYPOTHESIS: BuildSpawnToBossMap / CollectBossBaseIds are read as "bloon ids named anywhere
        under a boss family's behaviors" / "the boss families' baseIds" (not fully decompiled)."""
        def family(f):
            return f.get("isBoss") is True and str(f.get("baseId") or "").lower() in self.BOSS_TYPES
        ids = {b["f"].get("id") for b in bloons if b["f"].get("id")}
        bases = {b["f"]["baseId"] for b in bloons if family(b["f"])}
        spawns = {}

        def walk(rec, base, seen):
            if id(rec) in seen:
                return
            seen.add(id(rec))
            info = self.eng.info.get(rec.get("type"), {})
            for k, v in rec["f"].items():
                for x in (v if isinstance(v, list) else [v]):
                    if isinstance(x, str) and x in ids:
                        spawns.setdefault(x, base)
                    elif isinstance(x, int) and not isinstance(x, bool) and k in info \
                            and value_class(info[k][1].rstrip("[]"), self.eng.enums) is None:
                        r = self.model.objs.get(x)
                        if r is not None:
                            walk(r, base, seen)
        for b in bloons:
            if family(b["f"]):
                for d in self.children(b, "behaviors"):
                    walk(d, b["f"]["baseId"], set())
        out = {}
        for b in bloons:
            f = b["f"]
            bid = f.get("id") or ""
            # (GameBrowserViewModel.AddTile @0x18079af30 also drops a bloon whose id has "TestBloon".)
            if any(t in bid for t in ("Regrow", "Fortified", "Camo")) or "TestBloon" in bid:
                continue
            base = f.get("baseId") or ""
            hide, layer = f.get("dontShowInSandboxOnRelease") is True, f.get("layerNumber") or 0
            overlay = f.get("overlayClass")
            if family(f):
                section, key = "Bosses", base
            elif f.get("isMoab") is True or not (f.get("legendsType", -1) != -1 or overlay == 23
                                                  or "golden" in bid.lower()):
                if f.get("isMoab") is not True and not f.get("basicTypeFlags") and (
                        bid in spawns or base in spawns or any(x.lower() in bid.lower() for x in bases)):
                    continue
                color = self.COLOR_KEYS[overlay % 6] if isinstance(overlay, int) and 0 <= overlay < 12 else None
                section, key = "MOABs" if f.get("isMoab") is True else "Bloons", base or color or bid or "Other"
            else:
                section, key = "Special", base or bid
            out[id(b)] = [section, key, hide, layer]
        return out

    def children(self, rec, member):
        """(record, its guid) of a list member's model nodes."""
        out = []
        for i in self.eng._array(rec, member) or []:
            r = self.model.objs.get(i) if isinstance(i, int) else None
            if r is not None:
                out.append(r)
        return out

    def has(self, ids, rec_list):
        found = []
        for sid in ids:
            match = SEEDS[sid][1]
            if match is not _no_match and any(match(self.eng, r, None) for r in rec_list):
                found.append(sid)
        return found

    def sub_towers(self, t, base=(), depth=0, chain=()):
        """The tower view's sub-tower tab list: TowerCatalogService.GetSubTowers @0x180553730 ->
        SubTowerGraph.DirectCopies @0x1806407d0 (VERIFIED-DECOMP): t.GetDescendants<TowerModel>()
        keeping each distinct (HashSet.Add) one with isSubTower (TowerModel +0x108) that isn't t.
        HYPOTHESIS: GetDescendants (no decompile address) walks every model reference below t, any
        depth, and does not stop at a sub-tower. Entry: the tower's _name and icon sprite
        (ComponentViewUi.DisplayIconFor, TowerViewModel.AddSubTowerItem @0x180734510).
        Clicking a row opens the sub-tower itself (JumpTo -> ObjectViewModel.NestedIn): the entry
        also carries that tower's own view data (tower(): fields, weapons, abilities, its own
        subTowers) with every field's segments starting at the host tower's node ("base" + the
        member/guid steps that reach it). HYPOTHESIS: the game saves a nested edit as segments
        through the host (its NestedIn / change recording is not decompiled). An entry whose path
        has a node without a guid is listed without that data."""
        out, seen = [], {id(t)}
        chain = chain + (id(t),)

        def refs(v, depth=0):
            """The model records a field value reaches (a $ref, a list or an array value)."""
            if isinstance(v, dict) and "$ref" in v:
                v = _resolve(self.model, v)
            elif isinstance(v, int) and not isinstance(v, bool):
                v = self.model.objs.get(v)
            if isinstance(v, dict) and "f" in v:
                yield v
            elif isinstance(v, dict) and isinstance(v.get("items"), list) and depth < 2:
                for x in v["items"]:
                    yield from refs(x, depth + 1)
            elif isinstance(v, list) and depth < 2:
                for x in v:
                    yield from refs(x, depth + 1)
        def add(r, step):
            if str(r.get("type", "")).rsplit(".", 1)[-1] == "TowerModel" and r["f"].get("isSubTower") is True:
                e = {"name": r["f"].get("_name"), "icon": _sprite_name(r["f"].get("icon"))}
                if step is not None and depth < 3 and id(r) not in chain:
                    e.update(self.tower(r, {}, list(base) + step, depth + 1, chain))
                out.append(e)
        # Pass 1: the real references, each with its member/guid path (BFS: the shortest).
        queue, visited = [(t, [])], []
        while queue:
            rec, path = queue.pop(0)
            visited.append(rec)
            for k, v in rec["f"].items():
                if k == "childDependants" or isinstance(v, (str, float, bool)) or v is None:
                    continue
                for r in refs(v):
                    if id(r) in seen:
                        continue
                    seen.add(id(r))
                    g = self.guid(r)
                    step = None if path is None or g is None else path + [(k, g)]
                    queue.append((r, step))
                    add(r, step)
        # Pass 2: what only the importer's bookkeeping `childDependants` lists (a flat list of
        # descendants, not a reference chain) reach: listed, with no addressable path.
        queue = list(visited)
        while queue:
            rec = queue.pop(0)
            for k, v in rec["f"].items():
                if isinstance(v, (str, float, bool)) or v is None:
                    continue
                for r in refs(v):
                    if id(r) in seen:
                        continue
                    seen.add(id(r))
                    queue.append(r)
                    add(r, None)
        return sorted(out, key=lambda e: e["name"] or "")

    def tower(self, t, upgrades, base=(), depth=0, chain=()):
        out = {"name": t["f"].get("_name"), "guid": self.guid(t), "tiers": list(self.eng._tiers(t) or [0, 0, 0]),
               "paragon": t["f"].get("isParagon") is True}
        fields = self.fields(t, ED_TOWER, "Stats", list(base)) + self.fields(t, ED_TOWER_FLAGS, "Properties", list(base))
        weapons, abilities = [], []
        for a in self.children(t, "behaviors"):
            aseg = list(base) + [("behaviors", self.guid(a))]
            if self.guid(a) is None:
                continue
            if self.eng._is(a, M + "Towers.Behaviors.Abilities.AbilityModel"):
                n = len(abilities)
                abilities.append({"name": a["f"].get("displayName") or a["f"].get("_name"), "guid": self.guid(a)})
                fields += self.fields(a, ED_ABILITY, f"a{n}", aseg)
                continue
            if not self.eng._is(a, M + "Towers.Behaviors.Attack.AttackModel"):
                continue
            for w in self.children(a, "weapons"):
                if self.guid(w) is None:
                    continue
                n = len(weapons)
                wseg = aseg + [("weapons", self.guid(w))]
                group = f"w{n}"
                fields += self.fields(a, ED_ATTACK, group, aseg) + self.fields(w, ED_WEAPON, group, wseg)
                p = _resolve(self.model, w["f"].get("projectile"))
                entry = {"name": w["f"].get("modelName") or w["f"].get("_name"), "guid": self.guid(w),
                         "attack": self.guid(a), "seg": [list(s) for s in wseg]}
                if isinstance(p, dict) and "f" in p and self.guid(p):
                    pseg = wseg + [("projectile", self.guid(p))]
                    entry["projectile"] = [list(s) for s in pseg]
                    fields += self.fields(p, ED_PROJECTILE, group, pseg)
                    behaviors = self.children(p, "behaviors")
                    for b in behaviors:
                        if self.guid(b) is None:
                            continue
                        bseg = pseg + [("behaviors", self.guid(b))]
                        if self.eng._is(b, M + "Towers.Projectiles.Behaviors.DamageModel"):
                            fields += self.fields(b, ED_DAMAGE, group, bseg)
                        for typ, spec in ED_TRAVEL.items():
                            if self.eng._exactly(b, M + "Towers.Projectiles.Behaviors." + typ):
                                fields += self.fields(b, spec, group, bseg)
                    entry["has"] = self.has(SEEDS_PROJECTILE, behaviors)
                entry["has"] = entry.get("has", []) + self.has(SEEDS_WEAPON, self.children(w, "behaviors"))
                em = _resolve(self.model, w["f"].get("emission"))
                entry["emission"] = em.get("type") if isinstance(em, dict) else None
                weapons.append(entry)
        out["fields"], out["weapons"], out["abilities"] = fields, weapons, abilities
        out["subTowers"] = self.sub_towers(t, base, depth, chain)
        up = upgrades.get(out["name"])
        if up is not None:
            out["upgrade"] = up["name"]
        return out

    def family_upgrades(self, towers):
        """Each tier tower's own upgrade: the one it applies that the tier below it on its path
        doesn't (towers with a single path)."""
        by_tiers = {tuple(self.eng._tiers(t) or ()): t for t in towers}
        out, entries = {}, []
        for tiers, t in sorted(by_tiers.items()):
            on = [i for i, x in enumerate(tiers) if x]
            if len(on) != 1:
                continue
            p = on[0]
            below = list(tiers)
            below[p] -= 1
            prev = by_tiers.get(tuple(below))
            mine = set(self._applied(t)) - set(self._applied(prev) if prev else ())
            if len(mine) != 1:
                continue
            name = mine.pop()
            rec = self.upgrade_named.get(name)
            if rec is None:
                continue
            entry = {"name": name, "guid": self.guid(rec), "path": p, "tier": tiers[p],
                     "fields": self.fields(rec, ED_UPGRADE, "Upgrade", [])}
            entries.append(entry)
            out[t["f"].get("_name")] = entry
        return out, entries

    def _applied(self, t):
        v = _resolve(self.model, t["f"].get("appliedUpgrades")) if t else None
        items = v.get("items") if isinstance(v, dict) else v
        return [x for x in (items or []) if isinstance(x, str)]

    def build(self):
        kinds = {k[0]: k for k in KINDS}
        self.upgrade_named = {u["f"].get("_name"): u for u in self.eng.entities(kinds["Upgrade"])}
        families = {}
        for t in self.eng.entities(kinds["Tower"]):
            base = t["f"].get("baseId")
            if base and t["f"].get("isSubTower") is not True:
                families.setdefault(base, []).append(t)
        index = {"towers": [], "bloons": [], "powers": [], "knowledge": []}
        files = {}
        for base, towers in families.items():
            towers.sort(key=lambda t: (t["f"].get("isParagon") is True, sum(self.eng._tiers(t) or ()),
                                       self.eng._tiers(t) or []))
            first = towers[0]
            upgrades, up_entries = self.family_upgrades(towers)
            index["towers"].append({"id": base, "guid": self.guid(first), "set": first["f"].get("towerSet"),
                                    "icon": _sprite_name(first["f"].get("icon")), "count": len(towers)})
            files[base] = {"id": base, "tiers": [self.tower(t, upgrades) for t in towers], "upgrades": up_entries}
        browse = self.bloon_browse(self.eng.entities(kinds["Bloon"]))
        for b in self.eng.entities(kinds["Bloon"]):
            f = b["f"]
            # (The bloon view's ModEditorChildrenContainer: SpawnChildrenModel.children, ids in order.)
            kids = next((_resolve(self.model, d["f"].get("children")) for d in self.children(b, "behaviors")
                         if self.eng._is(d, M + "Bloons.Behaviors.SpawnChildrenModel")), None)
            kids = kids.get("items") or [] if isinstance(kids, dict) else kids if isinstance(kids, list) else []
            # (The bloon view's ModEditorVisualStatesContainer: BloonViewModel.ExtractVisualStates
            # (@0x1806d6f10) -> BuildVisualStateData (@0x1806d6900), a card per damageDisplayStates
            # entry, its displayPath and healthPercent.)
            states = []
            for d in self.children(b, "damageDisplayStates"):
                dp = d["f"].get("displayPath")
                if isinstance(dp, dict) and "$ref" in dp:
                    dp = (_resolve(self.model, dp) or {}).get("f", {})
                guid = dp.get("guidRef") if isinstance(dp, dict) else dp
                name = self.prefab_name(guid if isinstance(guid, str) else "")
                # (The 2D states' sprite: Bloons/CeramicDamage1 for CeramicDamageState1; the 3D
                # MOAB-class states have none, the card shows the bloon's icon.)
                sprite = name.replace("State", "")
                states.append({"display": name, "health": d["f"].get("healthPercent"),
                               "sprite": "Bloons/" + sprite if sprite in self.bloon_sprites else None})
            index["bloons"].append({
                "browse": browse.get(id(b)),
                "children": [k for k in kids if isinstance(k, str)],
                "states": states,
                "id": f.get("id") or f.get("_name"), "baseId": f.get("baseId"), "guid": self.guid(b),
                "icon": _sprite_name(f.get("icon")),
                "groups": [g for g, k in (("Moab", "isMoab"), ("Boss", "isBoss"), ("Camo", "isCamo"),
                                          ("Fortified", "isFortified"), ("Regrow", "isGrow")) if f.get(k) is True],
                "fields": self.fields(b, ED_BLOON, "Stats", []) + [
                    x for d in self.children(b, "behaviors") if self.guid(d) is not None
                    and self.eng._is(d, M + "Bloons.Behaviors.DistributeCashModel")
                    for x in self.fields(d, ED_BLOON_CASH, "Stats", [("behaviors", self.guid(d))])]
                    + self.fields(b, ED_BLOON_FLAGS, "Properties", []) + self.bits(b, "bloonProperties", ED_BLOON_BITS)})
        for p in self.eng.entities(kinds["Power"]):
            index["powers"].append({"id": p["f"].get("_name"), "guid": self.guid(p), "icon": _sprite_name(p["f"].get("icon")),
                                    "fields": self.fields(p, ED_POWER, "Stats", []) + self.fields(p, ED_POWER_FLAGS, "Properties", [])})
        for k in self.eng.entities(kinds["Knowledge"]):
            index["knowledge"].append({"id": k["f"].get("_name"), "guid": self.guid(k), "category": k["f"].get("category"),
                                       "fields": self.fields(k, ED_KNOWLEDGE, "Stats", [])})
        index["seeds"] = {"projectile": SEEDS_PROJECTILE, "weapon": SEEDS_WEAPON, "emission": SEEDS_EMISSION}
        return index, files


def family_file(base):
    """A tower family's catalog file name (mod_editor.rs family_file)."""
    return re.sub(r"[^A-Za-z0-9_-]", "_", base) + ".json"


def write_catalog(root, out=None, importer=None):
    """<root>/game_model/mod_editor/: catalog.json (the index: towers, bloons, powers, knowledge,
    stamped with the data key) and towers/<baseId>.json (each family's tiers, fields, weapons,
    upgrades). Unchanged data: nothing is rewritten."""
    out = out or os.path.join(root, "game_model", CATALOG_DIR)
    key = data_key(root)
    try:
        with open(os.path.join(out, "catalog.json"), encoding="utf-8") as f:
            if json.load(f).get("key") == key:
                return out
    except (OSError, ValueError, AttributeError):
        pass
    imp = importer or Importer(root, os.path.join(root, ".unused_mods"))
    model = imp.model()
    eng = RuleEngine(model, imp.chains, imp.field_info, imp.setters, imp.getters, imp.stored)
    eng.enums = imp.enums or set()  # (as apply_packages gives it: enum fields classify as enums)
    index, files = EditorCatalog(eng, root).build()
    index["key"] = key
    write_catalog_files(out, index, files)
    return out


def write_catalog_files(out, index, files, indent=None):
    """The catalog's files, replacing the folder whole (a reader never sees half of one)."""
    tmp = out + ".tmp"
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(os.path.join(tmp, "towers"))
    seps = None if indent else (",", ":")
    for base, data in files.items():
        with open(os.path.join(tmp, "towers", family_file(base)), "w", encoding="utf-8", newline="\n") as f:
            json.dump(data, f, separators=seps, indent=indent)
    with open(os.path.join(tmp, "catalog.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(index, f, separators=seps, indent=indent)
    shutil.rmtree(out, ignore_errors=True)
    os.replace(tmp, out)


# ---- compile and diff ----------------------------------------------------------------------------

# --- Round sets (RoundSetModel roots) ----------------------------------------------------------------
# PatchResolveUtil.ResolveRoot -> RoundSetSources.ResolveRoot: a shipped set (ShippedSet: the
# RoundSet asset, exported to data/round_sets.json by export_rounds.py) cloned once per load
# (RoundSetSourceCache) from RoundSet.get_Def: RoundSetModel(m_Name, rounds, the linked income set's
# name); RoundData.GetRoundDef: RoundModel(name, groups); <>c__DisplayClass4_0.<GetRoundDef>b__0:
# BloonGroupModel(bloon, f32(f32(scale * start) * 60), f32(f32(scale * f32(duration + start)) * 60),
# count). Guids (Clone -> AttachRoundGuids / AttachDataGuids / StampGuids): a round's and a group's
# are their asset stamps ("%016x%016x" % (high, low)); the set's ModelGuid.BaseFromSha256(
# "RoundSetModel/" + name): SHA-256 of the UTF-8 text, its first 16 bytes as a .NET Guid, the top
# bit cleared. RustTD6 plays DefaultRoundSet (game data "rounds") and AlternateRoundSet
# ("round_sets"), groups as the asset holds them (bloon, count, start, duration), timed the same way
# (game.rs: span_of).
ROUND_TYPES = frozenset({"RoundSetModel", "RoundModel", "BloonGroupModel"})  # read back by round_set_content
RUSTTD6_ROUND_SETS = {"DefaultRoundSet": ("rounds",), **{n: ("round_sets", n) for n in (
    "AlternateRoundSet", "MasteryModeRoundSet", "EnduranceRoundSet", "AcceleratedRoundSet",
    "RogueRoundSet", "RogueBloonierSet", "RogueDenseSet", "RogueImmuneSet", "RogueLeadSet", "RoguePinkSet", "RoguePurpleSet")}}


def round_set_guid(name):
    import uuid
    b = bytearray(uuid.UUID(bytes_le=hashlib.sha256(("RoundSetModel/" + name).encode("utf-8")).digest()[:16]).bytes)
    b[0] &= 0x7F
    return bytes(b).hex()


def clone_round_set(model, rid, src):
    """The shipped set `src` (its records loaded) copied under the name `rid`: new RoundSetModel /
    RoundModel / BloonGroupModel records that keep the source's guids in `guid_of` (a patch step's
    guid finds the clone's own elements, TryMatchElement) but register no `by_guid` entry, so
    a selector never reaches the clone by a guid. Returns [record ids made]."""
    made = []
    seen = {}

    def copy(k):
        if k in seen:
            return seen[k]
        rec = model.objs[k]
        n = model._id()
        seen[k] = n
        made.append(n)
        f = {}
        for name, v in rec["f"].items():
            if isinstance(v, dict) and "$ref" in v and v["$ref"] in model.values:
                arr = model.values[v["$ref"]]
                a = model._id()
                made.append(a)
                model.values[a] = dict(arr, items=[copy(i) for i in arr["items"]])
                v = {"$ref": a}
            f[name] = v
        model.objs[n] = {"i": n, "type": rec["type"], "f": f}
        model.round_ids.add(n)
        for table in (model.guid_of, model.link_of):
            if k in table:
                table[n] = table[k]
        if k in model.round_groups:
            model.round_groups[n] = model.round_groups[k]
        return n
    root = copy(model.round_roots[src])
    model.objs[root]["f"]["_name"] = rid
    model.round_roots[rid] = root
    model.round_clones[rid] = src
    model.round_groups[("income", rid)] = model.round_groups[("income", src)]
    return made


def drop_round_clone(model, rid, made):
    """Takes the clone `rid` (clone_round_set's `made` ids) out of the model again."""
    for k in made:
        model.objs.pop(k, None)
        model.values.pop(k, None)
        model.round_ids.discard(k)
        model.round_groups.pop(k, None)
        for table in (model.guid_of, model.link_of):
            table.pop(k, None)
    model.round_roots.pop(rid, None)
    model.round_clones.pop(rid, None)
    model.round_groups.pop(("income", rid), None)


def clone_root_node(model, bundle, text):
    """The clone's root record when `bundle` is a RoundSetModel bundle that cloned a source set and `text`
    is the source's own guid (the bundle's one target), else None."""
    rid = bundle.get("rootId") if isinstance(bundle, dict) else None
    src = model.round_clones.get(rid)
    if src is not None and str(bundle.get("rootType") or "").lower() == "roundsetmodel" and text == round_set_guid(src):
        return model.round_roots.get(rid)
    return None


def _stamp_hex(st):
    return "%016x%016x" % (st["high"] & (2 ** 64 - 1), st["low"] & (2 ** 64 - 1))


def _frames(scale, t):
    return _f32(_f32(scale * t) * 60.0)


def _ulps(x, n):
    """f32 values around x, nearest first."""
    i = struct.unpack("<i", struct.pack("<f", x))[0]
    out = [x]
    for k in range(1, n + 1):
        for j in ((i + k, i - k) if i >= 0 else (i - k, i + k)):
            if -2 ** 31 <= j < 2 ** 31:
                out.append(struct.unpack("<f", struct.pack("<i", j))[0])
    return [v for v in out if math.isfinite(v)]


def _seconds_for(scale, frames, keep=None):
    """An f32 time t with f32(f32(scale * t) * 60) == frames (`keep` first when it fits), or None."""
    if keep is not None and _frames(scale, keep) == frames:
        return keep
    for t in _ulps(_f32(frames / 60.0 / scale), 8):
        if _frames(scale, t) == frames:
            return t
    return None


def round_group(model, gid, scale, where, bloons=None):
    """A BloonGroupModel record as RustTD6 holds it: the asset's group when nothing changed, else
    bloon / count / start / duration (and the asset's stamp) whose timing gives the same frames."""
    f = model.objs[gid]["f"]
    now = (f.get("bloon"), f.get("start"), f.get("end"), f.get("count"))
    orig, built = model.round_groups.get(gid, (None, None))
    if orig is not None and now == built:
        return orig
    bloon, start, end, count = now
    if not isinstance(bloon, str):
        raise Unsupported(f"{where}: a round group with no bloon (RustTD6 needs one)")
    if bloons is not None and bloon not in bloons:
        raise Unsupported(f"{where}: a round group of {bloon!r}, a bloon the game data doesn't have")
    if not isinstance(count, int) or isinstance(count, bool) or not 0 <= count < 2 ** 31:
        raise Unsupported(f"{where}: a round group count of {count!r} (RustTD6 holds 0 or more)")
    if not all(isinstance(v, float) and math.isfinite(v) for v in (start, end)):
        raise Unsupported(f"{where}: a round group timing RustTD6 can't hold")
    s = _seconds_for(scale, start, orig["start"] if orig else None)
    e0 = _f32(orig["duration"] + orig["start"]) if orig else None
    e = _seconds_for(scale, end, e0)
    d = None
    if s is not None and e is not None:
        d0 = orig["duration"] if orig and s == orig["start"] else None
        for c in ([d0] if d0 is not None else []) + _ulps(_f32(e - s), 8):
            if _f32(c + s) == e:
                d = c
                break
    if d is None:
        # No f32 seconds give these frames (mods set frames directly): carry the exact frames beside the nearest
        # seconds (data::Group start_frames / end_frames; the sim uses them in place of the seconds).
        s = _f32(start / 60.0 / scale)
        out = {"bloon": bloon, "count": count, "start": s, "duration": _f32(_f32(end / 60.0 / scale) - s),
               "start_frames": start, "end_frames": end}
        if orig is not None and "stamp" in orig:
            out["stamp"] = orig["stamp"]
        return out
    out = {"bloon": bloon, "count": count, "start": s, "duration": d}
    if orig is not None and "stamp" in orig:
        out["stamp"] = orig["stamp"]
    return out


def round_set_content(model, name, scale, where, bloons=None):
    """The round set's rounds as RustTD6's game data holds them (lists of groups)."""
    rec = model.objs[model.round_roots[name]]
    if rec["f"].get("linkedIncomeSet") != model.round_groups.get(("income", name)):
        raise Unsupported(f"{where}: changes the round set's income set (RustTD6 doesn't read it)")
    rounds = _resolve(model, rec["f"].get("rounds")) if rec["f"].get("rounds") is not None else None
    if rounds is None:
        raise Unsupported(f"{where}: a round set with no rounds list")
    out = []
    for rid in rounds["items"]:
        r = model.objs.get(rid)
        if r is None or r["type"] != "RoundModel":
            raise Unsupported(f"{where}: a round that isn't a RoundModel")
        groups = _resolve(model, r["f"].get("groups")) if r["f"].get("groups") is not None else None
        if groups is None:
            raise Unsupported(f"{where}: a round with no groups list (not supported yet)")
        items = groups["items"] if isinstance(groups, dict) else groups
        if any(model.objs.get(g) is None or model.objs[g]["type"] != "BloonGroupModel" for g in items):
            raise Unsupported(f"{where}: a round group that isn't a BloonGroupModel")
        out.append([round_group(model, g, scale, where, bloons) for g in items])
    return out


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


def manifest_text(value, limit, fallback):
    """Text RustTD6's Manifest::parse accepts (renderer/src/modding.rs: Name 80, Version 32,
    Description 1024 UTF-8 bytes, no char::is_control, name / version not blank): control characters
    (newlines, tabs, C1) become spaces, runs of spaces collapse, cut to `limit` bytes on a character
    boundary; blank -> `fallback`."""
    text = value if isinstance(value, str) else ("" if value is None else str(value))
    text = " ".join("".join(" " if ord(c) < 32 or 127 <= ord(c) < 160 else c for c in text).split())
    while len(text.encode("utf-8")) > limit:
        text = text[:-1].rstrip()
    return text or fallback


def manifest_for(pkg, sets, towers=()):
    m = pkg.get("manifest") or {}
    name = manifest_text(m.get("name"), 60, "BTD6 mod")
    note = "Made with BTD6's Mod Editor; imported by RustTD6."
    desc = manifest_text(m.get("description"), 1024 - len(note) - 1, "")
    return {"api_version": 1, "id": slug(m.get("id") or name), "name": name,
            "version": manifest_text(m.get("version"), 32, "1"), "description": desc + " " + note if desc else note,
            "author": "BTD6 Mod Editor", "content": list(towers) + content_edits(sets)}


def family_edits(base, modded, clones):
    """([`tower` edits], [(path, value) Sets]) for the family copies in `modded` (rootId -> (copy id,
    source id)); the copies are taken out of `modded` so the ordinary diff sees the same keys as
    `base`. Each Set is the copy's difference from its source tower / tiers."""
    towers, sets = [], []
    for copy, source in clones.values():
        towers.append({"op": "tower", "id": copy, "base": source})
        if isinstance(modded.get("heroes"), list):  # a hero copy's entry: Edit::Tower makes it from the source's
            modded["heroes"] = [h for h in modded["heroes"] if h.get("id") != copy]
        for group in ("towers", "tower_tiers"):
            new = modded[group].pop(copy, None)
            if new is not None:
                sets += diff(base[group][source], new, f"/{group}/{copy}")
    return towers, sets


def content_edits(sets):
    """The `set` edits, a large replaced object or list written as a `copy` of an earlier one of the
    same shape plus the `set`s that differ, when that is shorter (an added node changes the keys of
    every upgrade's copy of a projectile: each one is otherwise written whole)."""
    out, seen = [], []
    for p, v in sets:
        whole = json.dumps(v)
        if isinstance(v, (dict, list)) and len(whole) > 200:
            best = None
            for sp, sv in seen[-64:]:
                if type(sv) is type(v) and (sv.keys() == v.keys() if isinstance(v, dict) else len(sv) == len(v)):
                    d = diff(sv, v, p)
                    size = sum(len(json.dumps(x)) + 40 for x in d)
                    if best is None or size < best[0]:
                        best = (size, sp, d)
            seen.append((p, v))
            if best is not None and best[0] + 80 < len(whole):
                out.append({"op": "copy", "from": best[1], "path": p})
                out += [{"op": "set", "path": dp, "value": dv} for dp, dv in best[2]]
                continue
        out.append({"op": "set", "path": p, "value": v})
    return out


CHANGES = 200  # changes listed per import in the report (before / after)


def pointer(obj, path):
    """The value at a JSON pointer of `obj` (None when it isn't there)."""
    for part in path.split("/")[1:]:
        part = part.replace("~1", "/").replace("~0", "~")
        if isinstance(obj, dict):
            obj = obj.get(part)
        elif isinstance(obj, list) and part.isdigit() and int(part) < len(obj):
            obj = obj[int(part)]
        else:
            return None
    return obj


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


def decoded_path(path):
    """Setup packs decoded files after extraction. Prefer any newer loose export."""
    return path if os.path.isfile(path) or not os.path.isfile(path + ".zst") else path + ".zst"


def open_decoded(path, mode="rt"):
    path = decoded_path(path)
    opener = open
    if path.endswith(".zst"):
        import zstandard
        opener = zstandard.open
    return opener(path, mode, encoding=None if "b" in mode else "utf-8")


def data_key(root):
    """Changes when the decoded model, the guid table, this importer or the game data export it
    compiles with (build_game_data.py) changes."""
    h = hashlib.sha256()
    for p in ("decoded/named/objects.jsonl", "decoded/values.json", "game_model/sim_guids.bytes"):
        st = os.stat(decoded_path(os.path.join(root, p)) if p.startswith("decoded/") else os.path.join(root, p))
        h.update(f"{p}:{st.st_size}:{int(st.st_mtime)};".encode())
    for script in (os.path.abspath(__file__), os.path.join(HERE, "build_game_data.py")):
        with open(script, "rb") as f:
            h.update(f.read())
    return h.hexdigest()[:24]


def default_sources():
    """The game's persistent data folder (BTD6_SAVE_DIR overrides): drafts and added mods."""
    base = os.environ.get("BTD6_SAVE_DIR")
    if not base:
        home = os.path.expanduser("~")
        if sys.platform == "darwin":
            base = os.path.join(home, "Library", "Application Support", "unity.Ninja Kiwi.BloonsTD6")
        elif sys.platform.startswith("linux"):
            base = os.path.join(home, ".config", "unity3d", "Ninja Kiwi", "BloonsTD6")
        else:
            base = os.path.join(home, "AppData", "LocalLow", "Ninja Kiwi", "BloonsTD6")
    out = []
    if os.path.isdir(base):
        out += [os.path.join(base, d) for d in sorted(os.listdir(base)) if d.startswith("PlayerCreations_")]
        out.append(os.path.join(base, "Mods", "ContentData"))
    return [d for d in out if os.path.isdir(d)]


COMMUNITY = "mods_btd6_community"


def community_sources(root):
    """The community mods the Mods screen's Community tab downloaded by code
    (renderer/src/community_mods.rs): <install>/mods_btd6_community/<code>.json, each plain
    {"modPackage": ...} JSON. RustTD6's own folder beside mods/, never BTD6's save folders."""
    d = os.path.join(os.path.dirname(os.path.abspath(root)), COMMUNITY)
    return [d] if os.path.isdir(d) else []


CREATED = "mods_btd6_created"


def created_sources(root):
    """The mods made in RustTD6's own Mod Editor (renderer/src/mod_editor.rs):
    <install>/mods_btd6_created/<id>.json, each a plain ModPackageModel, imported like a draft."""
    d = os.path.join(os.path.dirname(os.path.abspath(root)), CREATED)
    return [d] if os.path.isdir(d) else []


def source_files(sources):
    for s in sources:
        if os.path.isfile(s):
            yield s
        elif os.path.isdir(s):
            for n in sorted(os.listdir(s)):
                p = os.path.join(s, n)
                if os.path.isfile(p) and not n.endswith((".bak", ".tmp")):
                    yield p


def replace_import_file(path, data):
    """Keep readers on the last complete file until the new one is ready."""
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path), suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        os.replace(tmp, path)
    finally:
        if os.path.exists(tmp):
            os.remove(tmp)


class Importer:
    def __init__(self, root, mods_dir, build=build_json, profile=None):
        """profile: the BTD6 Profile.Save whose Mod Manager order makes the combined mod (None: none)."""
        self.root, self.mods, self.build, self.profile = root, mods_dir, build, profile
        self._model = self._base = None
        self.last_changes = None  # the last conversion's [path, before, after] (report "changes")
        self._changes_before = {}  # (source, sha256, data) -> the last report's changes

    def model(self):
        if self._model is None:
            dec = os.path.join(self.root, "decoded")
            objs = {}
            with open_decoded(os.path.join(dec, "named", "objects.jsonl")) as f:
                for line in f:
                    r = json.loads(line)
                    objs[r["i"]] = r
            with open_decoded(os.path.join(dec, "values.json")) as f:
                values = {int(k): v for k, v in json.load(f).items()}
            # The dumps setup wrote beside this data (<install>/research/dumps), else the repo's.
            dumps = ensure_dumps(os.path.dirname(os.path.abspath(self.root)))
            if not os.path.exists(os.path.join(dumps, "types.jsonl")):
                dumps = os.path.join(REPO, "research", "dumps")
            names, self.fields, chains = Model.model_type_names(os.path.join(dumps, "types.jsonl"))
            self.chains = chains
            self.field_info = Model.field_info(os.path.join(dumps, "types.jsonl"))
            self.flags = Model.type_flags(os.path.join(dumps, "types.jsonl"))
            self.enums = Model.enum_names(os.path.join(dumps, "types.jsonl"))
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

    def round_sets(self):
        if getattr(self, "_round_sets", None) is None:
            with open(os.path.join(self.root, "data", "round_sets.json"), encoding="utf-8") as f:
                self._round_sets = json.load(f)
        return self._round_sets

    def round_set_records(self, model, name):
        """The shipped round set `name` as decoded records (once): RoundSetModel, its RoundModels and
        BloonGroupModels with the game's guids (see ROUND_TYPES)."""
        if name in model.round_roots:
            return model.round_roots[name]
        data = self.round_sets()[name]
        scale = float(data.get("scale", 1.0))
        layout = next((r for r in model.objs.values() if r["type"] == "BloonGroupModel"), None)
        if layout is None:
            raise Unsupported("no decoded BloonGroupModel to take its layout from")
        base = {k: layout["f"][k] for k in ("runtimeTypeIndex", "isTower") if k in layout["f"]}
        if self.stored is not None:
            self.stored.setdefault("RoundSetModel", set()).update({"rounds", "linkedIncomeSet", "_name"})
            self.stored.setdefault("RoundModel", set()).update({"groups", "emissions_", "_name"})

        def obj(typ, fields, guid):
            k = model._id()
            model.objs[k] = {"i": k, "type": typ, "f": fields}
            model.round_ids.add(k)
            if guid:
                model.guid_of[k], model.by_guid[guid] = guid, k
            return k

        def arr(ids):
            k = model._id()
            model.values[k] = {"_container": "array", "len": len(ids), "items": ids}
            return {"$ref": k}
        rounds = []
        for r in data["rounds"]:
            groups = []
            for gp in r["bloonGroups"]:
                built = (gp["bloon"], gp.get("start_frames", _frames(scale, gp["start"])),
                         gp.get("end_frames", _frames(scale, _f32(gp["duration"] + gp["start"]))), int(gp["count"]))
                f = dict(base, childDependants=None, _name="", bloon=built[0], start=built[1], end=built[2], count=built[3])
                f = {k: f[k] for k in layout["f"] if k in f}
                gid = obj("BloonGroupModel", f, _stamp_hex(gp["stamp"]) if "stamp" in gp else "")
                model.round_groups[gid] = (gp, built)
                groups.append(gid)
            rounds.append(obj("RoundModel", dict(base, childDependants=None, _name="", groups=arr(groups), emissions_=None),
                              _stamp_hex(r["stamp"]) if "stamp" in r else ""))
        income = "income:" + name  # its name isn't exported; only a change to it matters
        model.round_groups[("income", name)] = income
        k = obj("RoundSetModel", dict(base, childDependants=None, _name=name, rounds=arr(rounds), linkedIncomeSet=income),
                round_set_guid(name))
        model.round_roots[name] = k
        return k

    def round_roots(self, pkgs):
        """The RoundSetModel roots the packages name: (shipped set names RustTD6 plays, [(new set, shipped
        source set)] the packages clone, refusals)."""
        names, why, clones = [], [], []
        for p in pkgs:
            for key in ("patches", "modifiers"):
                for b in p.get(key) or []:
                    if not isinstance(b, dict) or str(b.get("rootType") or "").lower() != "roundsetmodel":
                        continue
                    rid, src = b.get("rootId"), b.get("sourceId")
                    if key == "modifiers":
                        why.append("modifier rules on a RoundSetModel aren't supported yet")
                    elif (src not in (None, "", rid) and src in RUSTTD6_ROUND_SETS and src in self.round_sets()
                          and rid not in self.round_sets() and rid not in RUSTTD6_ROUND_SETS
                          and isinstance(rid, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,95}", rid)):
                        if any(r == rid and s != src for r, s in clones):
                            why.append(f"makes the round set {rid!r} from two different sets")
                        elif (rid, src) not in clones:
                            clones.append((rid, src))  # a new set cloned from a shipped one (clone_round_set)
                    elif src not in (None, "", rid) or rid not in self.round_sets():
                        why.append(f"makes the round set {rid!r} (from {src!r}), which RustTD6 can't play")
                    elif rid not in RUSTTD6_ROUND_SETS:
                        why.append(f"edits the round set {rid!r}, which RustTD6 doesn't have")
                    elif rid not in names:
                        names.append(rid)
        return names, clones, sorted(set(why))

    def compile(self, model):
        """Compiled game data of `model` (its decoded set written to a temporary folder)."""
        tmp = tempfile.mkdtemp(prefix="official_mod_", dir=self.root)
        try:
            os.makedirs(os.path.join(tmp, "named"))
            with open(os.path.join(tmp, "named", "objects.jsonl"), "w", encoding="utf-8") as f:
                for i in sorted(model.objs):
                    if i not in model.round_ids:
                        f.write(json.dumps(model.objs[i]) + "\n")
            if model.values_changed:  # a list was rewritten: the values as they are now
                with open(os.path.join(tmp, "values.json"), "w", encoding="utf-8") as f:
                    json.dump(model.values, f)
            else:
                with open_decoded(os.path.join(self.root, "decoded", "values.json"), "rb") as src:
                    with open(os.path.join(tmp, "values.json"), "wb") as dst:
                        shutil.copyfileobj(src, dst)
            old = os.environ.get("RRBTD6_EXTRA_TOWERS")  # build_game_data exports a family mod's copies too
            os.environ["RRBTD6_EXTRA_TOWERS"] = ",".join(b for b, _ in model.family_bases.values())
            old_heroes = os.environ.get("RRBTD6_EXTRA_HEROES")  # ...and which of them copy a hero
            os.environ["RRBTD6_EXTRA_HEROES"] = ",".join(b for b, s in model.family_bases.values() if is_hero_source(model, s))
            try:
                return self.build(self.root, tmp, os.path.basename(tmp) + ".json")
            finally:
                for key, was in (("RRBTD6_EXTRA_TOWERS", old), ("RRBTD6_EXTRA_HEROES", old_heroes)):
                    if was is None:
                        os.environ.pop(key, None)
                    else:
                        os.environ[key] = was
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def convert(self, pkg):
        """(manifest, None) or (None, reasons)."""
        return self.convert_many([pkg], pkg)

    def convert_many(self, pkgs, head):
        """`pkgs` applied as the game applies them in this load order (apply_packages), as one
        RustTD6 mod described by `head`'s manifest: (manifest, None) or (None, reasons)."""
        many = len(pkgs) > 1
        why = []
        for p in pkgs:
            name = (p.get("manifest") or {}).get("name") or package_id(p) or "a mod"
            why += [f"{name}: {w}" if many else w for w in check(p)]
        if why:
            return None, why
        model = self.model()
        if self._base is None:
            self._base = self.compile(model)
        round_names, round_clones, why = self.round_roots(pkgs)
        if why:
            return None, why
        for n in round_names:
            self.round_set_records(model, n)
        # Written in place and put back afterwards (undo log), so one decoded set serves every mod.
        undo = []
        model.family_ops, model.family_bases = {}, {}
        clones, made, round_edits, round_sets_sets = {}, {}, [], []
        for rid, src in round_clones:  # a set cloned from a shipped one: its own records to apply the ops to
            self.round_set_records(model, src)
            made[rid] = clone_round_set(model, rid, src)
        CONSTANT_WRITES.clear()
        try:
            failed = apply_packages(pkgs, model, self.fields, undo, self.setters, self.chains, self.field_info,
                                    self.stored, self.getters, self.flags, self.enums)
            if failed:
                return None, failed
            unread = unread_writes(model, undo)
            if unread:
                return None, [f"changes {', '.join(unread)}, which RustTD6's game data doesn't read yet "
                              "(the game would change and RustTD6 wouldn't)"]
            modded = self.compile(model)
            post_mode_values(model, modded)
            clones = dict(model.family_bases)
            try:
                for n in round_names:
                    at = RUSTTD6_ROUND_SETS[n]
                    content = round_set_content(model, n, float(self.round_sets()[n].get("scale", 1.0)), f"round set {n}",
                                                modded.get("bloons"))
                    if len(at) == 1:
                        modded[at[0]] = content
                    else:
                        modded[at[0]][at[1]] = content
                for rid, src in round_clones:
                    content = round_set_content(model, rid, float(self.round_sets()[src].get("scale", 1.0)),
                                                f"round set {rid}", modded.get("bloons"))
                    shipped = self._base["rounds"] if src == "DefaultRoundSet" else self._base["round_sets"][src]
                    round_edits.append({"op": "round_set", "id": rid, "base": src})
                    round_sets_sets += diff(shipped, content, f"/round_sets/{rid}")
            except Unsupported as e:
                return None, [str(e)]
        finally:
            restore(undo)
            for rid, ids in made.items():
                drop_round_clone(model, rid, ids)
            model.family_ops, model.family_bases = {}, {}
            model.values_changed = False
        # A family mod's copies "<rootId>_<source>": the content `tower` edit clones the source tower with its
        # tiers and shop entry (mod_content.rs Edit::Tower), the copy's differences are plain Sets on top.
        family = family_edits(self._base, modded, clones)
        sets = [(p, v) for p, v in diff(self._base, modded) if not shop_synced(modded, p)]
        sets += family[1] + round_sets_sets  # (the `round_set` edits come first in the manifest)
        bad = sorted({p.split("/")[1] for p, _ in sets if p.split("/")[1] not in SET_ROOTS})
        if bad:
            return None, [f"changes {', '.join(bad)}, which RustTD6 content mods can't set yet"]
        if not sets and not family[0] and not round_edits:
            return None, ["changes nothing RustTD6's game data holds"]
        m = manifest_for(head, sets, family[0] + round_edits)
        # mod.json is written compact; 128 bytes spare for the folder id written into it (_emit).
        if len(json.dumps(m, separators=(",", ":")).encode()) + 128 > MAX_MANIFEST:
            return None, ["too many changes for one RustTD6 mod (4 MiB)"]
        # What it changes, before and after (the Mod Editor's summary, mod_editor.rs).
        self.last_changes = [[p, pointer(self._base, p), v] for p, v in sets[:CHANGES]]
        return m, None

    def _emit(self, mid, stamp, name, convert, report, before):
        """Writes mods/<mid> from convert() unless its stamp is unchanged; records the outcome."""
        folder = os.path.join(self.mods, mid)
        manifest = os.path.join(folder, "mod.json")
        source = stamp["source"]
        try:
            with open(os.path.join(folder, MARKER), encoding="utf-8") as f:
                previous = json.load(f)
            if isinstance(previous, dict):
                checksum = previous.pop("manifest_sha256", None)
                intact = False
                if previous == stamp and checksum and os.path.getsize(manifest) <= MAX_MANIFEST:
                    with open(manifest, "rb") as f:
                        intact = hashlib.sha256(f.read()).hexdigest() == checksum
                if intact:
                    entry = {"id": mid, "source": source, "unchanged": True}
                    changes = self._changes_before.get((source, stamp["sha256"], stamp["data"]))
                    if changes is not None:
                        entry.update(sha256=stamp["sha256"], data=stamp["data"], changes=changes)
                    report["imported"].append(entry)
                    return
        except (OSError, ValueError):
            pass
        if os.path.isdir(folder) and not os.path.exists(os.path.join(folder, MARKER)):
            report["skipped"].append({"source": source, "name": name, "why": [f"mods/{mid} exists and isn't an imported BTD6 mod"]})
            return
        known = before.get((source, stamp["sha256"], stamp["data"]))
        self.last_changes = None
        m, why = (None, known["why"]) if known else convert()
        if m is None:
            if os.path.exists(os.path.join(folder, MARKER)):
                shutil.rmtree(folder, ignore_errors=True)
            report["skipped"].append({"source": source, "name": name, "why": why, "sha256": stamp["sha256"],
                                      "data": stamp["data"]})
            return
        m["id"] = mid
        os.makedirs(folder, exist_ok=True)
        data = json.dumps(m, separators=(",", ":")).encode()
        marker = dict(stamp, manifest_sha256=hashlib.sha256(data).hexdigest())
        # Mark ownership first. If the second write fails, the next run repairs the mismatch.
        replace_import_file(os.path.join(folder, MARKER), json.dumps(marker).encode())
        replace_import_file(manifest, data)
        entry = {"id": mid, "source": source, "edits": len(m["content"])}
        if self.last_changes is not None:
            entry.update(sha256=stamp["sha256"], data=stamp["data"], changes=self.last_changes)
        report["imported"].append(entry)

    def run(self, sources):
        os.makedirs(self.mods, exist_ok=True)
        key = data_key(self.root)
        report, seen, by_id = {"imported": [], "skipped": []}, set(), {}
        # Packages left out last time, unchanged since (same file, same data): not converted again.
        try:
            with open(os.path.join(self.mods, REPORT), encoding="utf-8") as f:
                last = json.load(f)
            before = {(s.get("source"), s.get("sha256"), s.get("data")): s for s in last.get("skipped", [])}
            self._changes_before = {(s.get("source"), s.get("sha256"), s.get("data")): s["changes"]
                                    for s in last.get("imported", []) if isinstance(s.get("changes"), list)}
        except (OSError, ValueError, AttributeError):
            before = {}
        for path in source_files(sources):
            with open(path, "rb") as f:
                raw = f.read()
            digest = hashlib.sha256(raw).hexdigest()
            try:
                pkg = read_package(raw)
            except NotAPackage:
                continue  # a challenge or odyssey the player made (PlayerCreations holds those too)
            except (ValueError, UnicodeDecodeError) as e:
                report["skipped"].append({"source": path, "why": [str(e)]})
                continue
            by_id.setdefault(package_id(pkg), (pkg, digest))
            mid = slug((pkg["manifest"].get("id") or pkg["manifest"].get("name") or os.path.basename(path)))
            if mid in seen:  # (two sources with one package id: a draft and its published copy)
                mid = slug(f"{mid[5:]}-{hashlib.sha256(path.encode()).hexdigest()[:8]}")
            seen.add(mid)
            self._emit(mid, {"source": path, "sha256": digest, "data": key}, pkg["manifest"].get("name"),
                       lambda pkg=pkg: self.convert(pkg), report, before)
        # The mods switched on in BTD6's Mod Manager, together in its load order (2+ of them: one
        # mod plays exactly as its own import).
        order = None
        if self.profile:
            try:
                with open(self.profile, "rb") as f:
                    order = load_order(decode_profile(f.read()))
            except Exception:  # (an unreadable profile: no combined mod)
                order = None
        if order and len(order) >= 2:
            mid = slug(COMBINED_ID)
            if mid in seen:
                mid = slug(COMBINED_ID + "-mods")
            seen.add(mid)
            found = [by_id.get(i) for i in order]
            names = [(x[0]["manifest"].get("name") or i) if x else i for i, x in zip(order, found)]
            digest = hashlib.sha256(json.dumps([[i, x[1] if x else None] for i, x in zip(order, found)]).encode()).hexdigest()
            stamp = {"source": self.profile, "sha256": digest, "data": key}
            name = f"BTD6 Mod Manager ({len(order)} mods)"
            missing = [i for i, x in zip(order, found) if x is None]
            if missing:
                report["skipped"].append({"source": self.profile, "name": name, "why": [
                    f"{i} is switched on in BTD6's Mod Manager but isn't in its save folder" for i in missing]})
            else:
                head = {"manifest": {"id": COMBINED_ID, "name": name, "version": "1", "description":
                                     "The mods switched on in BTD6's Mod Manager, together, in its load order: "
                                     + ", ".join(names) + "."}}
                self._emit(mid, stamp, name, lambda: self.convert_many([x[0] for x in found], head), report, before)
        # A source that is gone takes its generated folder with it.
        for d in os.listdir(self.mods):
            if d not in seen and os.path.exists(os.path.join(self.mods, d, MARKER)):
                shutil.rmtree(os.path.join(self.mods, d), ignore_errors=True)
        replace_import_file(os.path.join(self.mods, REPORT), json.dumps(report, indent=1).encode())
        return report


def main():
    if len(sys.argv) >= 3 and sys.argv[1] == "show":
        with open(sys.argv[2], "rb") as f:
            pkg = read_package(f.read())
        print(json.dumps(pkg["manifest"], indent=1))
        print("operations:", sum(1 for _ in operations(pkg)), "modifier bundles:", len(pkg.get("modifiers") or []))
        print("\n".join(check(pkg)) or "importable (if its guids match this game data)")
        return
    if len(sys.argv) >= 3 and sys.argv[1] == "catalog":
        print(write_catalog(sys.argv[2]))
        return
    if len(sys.argv) < 3 or sys.argv[1] != "import":
        raise SystemExit(__doc__)
    root = sys.argv[2]
    args = sys.argv[3:]
    mods = args[args.index("--mods") + 1] if "--mods" in args else os.path.join(os.path.dirname(os.path.abspath(root)), "mods")
    sources = [args[i + 1] for i, a in enumerate(args) if a == "--source"] or (
        default_sources() + community_sources(root) + created_sources(root))
    if not os.path.exists(os.path.join(root, "game_model", "sim_guids.bytes")):
        raise SystemExit("No game_model/sim_guids.bytes: the game data is older than BTD6 58.0 (rerun setup)")
    report = Importer(root, mods, profile=default_profile()).run(sources)
    print(f"{len(report['imported'])} imported, {len(report['skipped'])} skipped")


if __name__ == "__main__":
    main()
