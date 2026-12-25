"""Author RustTD6 mods in Python; emit data consumed by the native client.

python tools/modsdk.py build path/to/mod.py --out mods/my-mod/mod.json
The author script receives Mod in its globals and must leave an instance named mod.
Python author scripts run only on explicit build. Optional embedded Rhai event scripts run in the client.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy

# A mod is LESS than this in all: manifest plus resources (coop/src/mods.rs MAX_MOD_BYTES).
MAX_MOD_BYTES = 10 * 1024 * 1024
MOD_TOO_BIG = "A mod is at most 10 MiB in all: manifest plus resources"


class Projectile:
    def __init__(self, path, fields):
        self.path, self.fields = path, fields


class Tower:
    def __init__(self, mod, identifier):
        self.mod, self.id = mod, identifier

    def shop(self, *, before=None, after=None, index=None, visible=None, category=None):
        """Position this tower anywhere in the native shop, hide it, or change its category."""
        if sum(v is not None for v in (before,after,index))>1:
            raise ValueError("Choose before, after, or index")
        categories={"primary":1,"military":2,"magic":4,"support":8}
        if isinstance(category,str):category=categories[category.lower()]
        edit=dict(op="shop",tower=self.id)
        for key,value in [("before",before),("after",after),("index",index),("visible",visible),("category",category)]:
            if value is not None:edit[key]=value.id if isinstance(value,Tower) else value
        self.mod.manifest["content"].append(edit)
        return self

    def stats(self, **fields):
        for key,value in fields.items():self.mod.set(f"/towers/{self.id}/{key}",value)
        return self

    def model(self, asset, *, tiers=None):
        """Use a baked model and its Muzzle/release timing for the selected tiers."""
        token = self.mod.model(asset)
        meta = json.loads((self.mod.directory / "assets" / asset / "meta.json").read_text(encoding="utf-8"))
        socket = meta.get("mod_socket", {})
        muzzle, release = socket.get("muzzle", [0, 8, 5]), socket.get("release", .15)
        import math
        if len(muzzle) != 3 or not all(isinstance(v, (int, float)) and math.isfinite(v) for v in muzzle) or not isinstance(release, (int, float)) or not math.isfinite(release) or not 0 <= release <= 5:
            raise ValueError("Invalid exported muzzle or release timing")
        if tiers is None:
            self.mod.manifest["content"].append(dict(op="tower_model", tower=self.id, asset=token, muzzle=muzzle, release=release))
            return self
        self.mod.set(f"/towers/{self.id}/model", token)
        for tier in tiers:
            if not re.fullmatch(r"[0-5]{3}", tier):
                raise ValueError("Use three-digit tier keys such as 000 or 100")
            self.weapon(tier=tier, eject=[-muzzle[0], muzzle[2], muzzle[1]], animation_offset=release)
        return self

    def upgrade(self, path, tier, *, name=None, description=None, icon=None, cost=None, xp=None, stats=None, weapon=None, projectile=None, model=None, _create=False):
        """Edit an upgrade and all later/crosspath states. Paths 0–2, tiers 1-9; on a hero, path 0 and
        tier = the level (1: every level, up to its last), priced by `xp` instead of `cost`.
        Values are absolute replacements; later calls override earlier calls.
        """
        if not isinstance(path, int) or not 0 <= path < 3 or not isinstance(tier, int) or not 1 <= tier <= (99 if path == 0 else 9):
            raise ValueError("Paths 0–2, tiers 1-9 (a hero's levels: path 0, tier = level); extra paths are not implemented yet")
        edit=dict(op="upgrade_patch", tower=self.id, path=path, tier=tier)
        if xp is not None:
            edit["xp"] = xp
        if _create:
            edit["create"] = True
        if name is not None:
            edit["name"] = name
        if icon is not None:
            edit["icon"] = icon
        if description is not None:
            if name is None:
                raise ValueError("Pass name=... when setting upgrade description=...")
            self.mod.text({f"{name} Description": description})
        if isinstance(projectile, Projectile):
            edit["projectile_from"]=projectile.path
            projectile=projectile.fields
        for key,value in [("cost",cost),("stats",stats),("weapon",weapon),("projectile",projectile)]:
            if value is not None:edit[key]=value
        if model is not None:
            edit["model"]=self.mod.model(model)
            socket=json.loads((self.mod.directory/"assets"/model/"meta.json").read_text(encoding="utf-8")).get("mod_socket",{})
            edit["muzzle"]=socket.get("muzzle",[0,8,5]);edit["release"]=socket.get("release",.15)
        self.mod.manifest["content"].append(edit)
        return self

    def add_tier(self, path, tier, *, name, cost, **changes):
        """Extend a tower's selected path with the next tier, from tier 6 through 9."""
        if type(tier) is not int or tier not in range(6, 10):
            raise ValueError("Added tiers must be consecutive, from 6 through 9")
        if not name or cost is None:
            raise ValueError("An added tier needs a name and cost")
        return self.upgrade(path, tier, name=name, cost=cost, _create=True, **changes)

    def crosspath(self, *, paths=None, high=None, above=None, states=None):
        """This tower's crosspath rule: at most `paths` paths used, `high` of them above tier `above`
        (left out: the current; at first the game's 2 / 1 / 2). Combinations the rule newly allows
        get states copied from `states` ({"550": "500"}) or their nearest one. Call it before the
        upgrade / ability edits that should reach those states."""
        edit = dict(op="crosspath", tower=self.id)
        for key, value in (("paths", paths), ("high", high), ("above", above), ("states", states)):
            if value is not None:
                edit[key] = value
        self.mod.manifest["content"].append(edit)
        return self

    def hero_level(self, level, **fields):
        """Edit hero level `level` and every later one (name=, xp=, stats=, weapon=, projectile=, ...)."""
        return self.upgrade(0, level, **fields)

    def xp_scale(self, scale):
        """A hero's xp curve speed: xp it gains x `scale` (the game's own HeroModel.xpScale)."""
        self.mod.set(f"/tower_tiers/{self.id}/hero/xp_scale", float(scale))
        return self

    def edit_ability(self, name, *, tier=0, path=0, copy_from=None, **fields):
        """Add or change ability `name` in every state from (`path`, `tier`) on (a hero: tier = level;
        0: every state). An existing one changes only where it is; a new one copies `copy_from` (a JSON
        pointer to an ability) or starts with just a name. `custom_tag=` makes `on_ability` fire."""
        edit = dict(op="ability", tower=self.id, path=path, tier=tier, name=name)
        if copy_from is not None:
            edit["from"] = copy_from
        if fields:
            edit["patch"] = fields
        self.mod.manifest["content"].append(edit)
        return self

    def remove_ability(self, name, *, tier=0, path=0):
        """Remove ability `name` from every state from (`path`, `tier`) on."""
        self.mod.manifest["content"].append(dict(op="ability", tower=self.id, path=path, tier=tier, name=name, remove=True))
        return self

    def ability(self, *, tiers, name, cooldown=30.0, custom_tag=None, icon=None, upgrade=None, between_rounds=False, ready=False):
        """Add a scripted or native ability entry to one or more upgrade tier keys (e.g. ['040', '050'])."""
        ab = {"name": name, "cooldown": float(cooldown), "between_rounds": bool(between_rounds), "ready": bool(ready)}
        if custom_tag is not None:
            ab["custom_tag"] = custom_tag
        if icon is not None:
            ab["icon"] = icon
        if upgrade is not None:
            ab["upgrade"] = upgrade
        for tier in tiers:
            self.mod.insert(f"/tower_tiers/{self.id}/tiers/{tier}/abilities", 0, dict(ab))
        return self

    def projectile(self, template=None, *, tier="000", attack=0, weapon=0, **fields):
        if template is not None:
            if not isinstance(template, Projectile):
                raise TypeError("Expected a projectile created by mod.projectile")
            self.mod.copy(template.path, f"/tower_tiers/{self.id}/tiers/{tier}/attacks/{attack}/weapons/{weapon}/projectile")
            fields = {**template.fields, **fields}
        for key, value in fields.items():
            self.mod.set(f"/tower_tiers/{self.id}/tiers/{tier}/attacks/{attack}/weapons/{weapon}/projectile/{key}", value)
        return self

    def weapon(self, *, tier="000", attack=0, weapon=0, **fields):
        for key, value in fields.items():
            self.mod.set(f"/tower_tiers/{self.id}/tiers/{tier}/attacks/{attack}/weapons/{weapon}/{key}", value)
        return self


# mods/README.md, "Input" (renderer/src/mod_input.rs KEYS / RESERVED_KEYS).
INPUT_KEYS = (set("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789") | {f"F{n}" for n in range(1, 13)} | {f"Num{n}" for n in range(10)}
              | {"Space", "Enter", "Tab", "Backspace", "Escape", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Up", "Down",
                 "Left", "Right", "Minus", "Equal", "Comma", "Period", "Slash", "Semicolon", "Apostrophe", "LeftBracket", "RightBracket",
                 "Backslash", "Grave", "NumEnter", "LeftShift", "RightShift", "LeftCtrl", "RightCtrl", "LeftAlt", "RightAlt", "LeftMeta", "RightMeta"})
RESERVED_KEYS = {"Escape", "Enter", "NumEnter", "F1", "F2", "F3", "F4", "F5", "F6", "F11",
                 "LeftShift", "RightShift", "LeftCtrl", "RightCtrl", "LeftAlt", "RightAlt", "LeftMeta", "RightMeta"}


# The mod API versions the game loads (renderer/src/modding.rs API_VERSION is the newest): a manifest
# with any other api_version, or one that isn't a whole number, is refused when the game loads it.
API_VERSIONS = (1, 2)


class Mod:
    author_directory = Path(".")
    def __init__(self, identifier, name, version="1.0.0", description="", api_version=1):
        if not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,63}", identifier):
            raise ValueError("Use a lowercase mod ID, starting with a letter or digit")
        if type(api_version) is not int or api_version not in API_VERSIONS:
            raise ValueError(f"api_version is {' or '.join(map(str, API_VERSIONS))} (a number), not {api_version!r}")
        self.id = identifier
        self.directory = self.author_directory
        self.manifest = dict(api_version=api_version, id=identifier, name=name, version=version,
                             description=description, content=[])

    def model(self, asset):
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", asset) or not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", self.id):
            raise ValueError("Model and mod folder IDs use letters, digits, underscores and hyphens")
        if self.directory.name != self.id:
            raise ValueError("Put model mods in a folder matching the mod ID")
        if not (self.directory / "assets" / asset / "meta.json").is_file():
            raise ValueError(f"Bake assets/{asset} first with tools/mod_model.py")
        return f"mod:{self.id}/{asset}"

    def asset_png(self, rel):
        """Reference a PNG inside this mod's assets/ folder (e.g. 'icons/portal.png')."""
        if not (self.directory / "assets" / rel).is_file():
            raise ValueError(f"Missing assets/{rel}")
        return f"mod:{self.id}/{rel}"

    def icon_file(self, rel, source=None):
        """An icon for statuses' visuals and scripts' show() (api_version 2): a PNG at
        assets/<folder>/<file>.png, at most 256 x 256 and 256 KiB. `source` copies it there."""
        if self.manifest["api_version"] < 2: raise ValueError("Icons need api_version=2")
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}/[A-Za-z0-9_-]{1,60}\.png", rel): raise ValueError("An icon is <folder>/<file>.png")
        if self.directory.name != self.id: raise ValueError("Put mods with icons in a folder matching the mod ID")
        path = self.directory / "assets" / rel
        if source is not None:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(Path(source).read_bytes())
        if not path.is_file(): raise ValueError(f"Missing assets/{rel}")
        data = path.read_bytes()
        if len(data) > 256 * 1024 or data[:8] != b"\x89PNG\r\n\x1a\n" or max(int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")) > 256:
            raise ValueError(f"assets/{rel} must be a PNG up to 256 x 256 and 256 KiB")
        icons = self.manifest.setdefault("icons", [])
        if rel not in icons:
            if len(icons) >= 32: raise ValueError("A mod lists at most 32 icons")
            icons.append(rel)
        return rel

    SHADER_TARGETS = ("sprites", "particles", "map", "post", "models")

    def shader_hook(self, target, fragment, *, about=None):
        """A GLSL fragment hook for one of the game world's shader targets (api_version 2; the game's
        renderer/src/mod_shaders.rs). `fragment` is <folder>/<file>.glsl under this mod's assets/,
        defining `vec4 rtd6_fragment(vec4 stock)`. At most 16 KiB per hook, 64 KiB in all. Mods
        supply fragment hooks only (vertex hooks were removed). The game checks the GLSL itself when
        a match loads; a hook it refuses draws the stock shader and the Mods screen says why.
        Targets: sprites, particles, map, post, models."""
        if self.manifest["api_version"] < 2: raise ValueError("Shaders need api_version=2")
        if target not in self.SHADER_TARGETS: raise ValueError(f"A shader target is one of {', '.join(self.SHADER_TARGETS)}")
        if self.directory.name != self.id: raise ValueError("Put mods with shaders in a folder matching the mod ID")
        shaders = self.manifest.setdefault("shaders", {"targets": {}})
        if target in shaders["targets"]: raise ValueError(f"{target} already has a hook")
        rel = fragment
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}/[A-Za-z0-9_.-]{1,59}\.glsl", rel) or rel.split("/")[1].startswith("."):
            raise ValueError("A shader file is <folder>/<file>.glsl")
        path = self.directory / "assets" / rel
        if not path.is_file(): raise ValueError(f"Missing assets/{rel}")
        data = path.read_bytes()
        if len(data) > 16 * 1024: raise ValueError(f"assets/{rel} is over 16 KiB")
        if b"\0" in data: raise ValueError(f"assets/{rel} contains a NUL byte")
        data.decode("utf-8")
        hooks = {"fragment": rel}
        shaders["targets"][target] = hooks
        files = {r for h in shaders["targets"].values() for r in h.values()}
        if sum((self.directory / "assets" / r).stat().st_size for r in files) > 64 * 1024:
            raise ValueError("A mod's shader files are at most 64 KiB in all")
        if about is not None:
            if len(about) > 200 or any(ord(c) < 32 for c in about): raise ValueError("about is at most 200 characters, one line")
            shaders["about"] = about
        return self

    def shader_data(self, name, width, height=1, filter=None):
        """A data texture the mod's shader hooks read (`<name>_at`, `<name>_slot`, `<name>_uv`) and
        its script's presentation module fills (`wasm_script(..., present=)`; the sim module and Rhai
        scripts have no shader calls, so a texture never lags co-op's batches): RGBA8, each side
        1-1024, at most 4 per mod and 4096 texels in all. `filter`: "nearest" (default) or "linear"."""
        shaders = self.manifest.get("shaders")
        if shaders is None: raise ValueError("Add a shader_hook first")
        if not re.fullmatch(r"[a-z][a-z0-9_]{0,23}", name): raise ValueError("A data name is a-z first, then a-z 0-9 _, at most 24")
        if not (1 <= width <= 1024 and 1 <= height <= 1024): raise ValueError("Each side is 1 to 1024")
        if filter not in (None, "nearest", "linear"): raise ValueError('filter is "nearest" or "linear"')
        data = shaders.setdefault("data", [])
        if len(data) >= 4 or any(d["name"] == name for d in data): raise ValueError("At most 4 data textures, each named once")
        if sum(d["size"][0] * (d["size"][1] if len(d["size"]) > 1 else 1) for d in data) + width * height > 4096:
            raise ValueError("At most 4096 texels (16 KiB) in all")
        data.append(dict(name=name, size=[width, height], **({"filter": filter} if filter else {})))
        return self

    def shader_uniform(self, name):
        """A vec4 uniform the hooks read by `name` and the presentation module sets (`shader_uniform`); at most 8."""
        shaders = self.manifest.get("shaders")
        if shaders is None: raise ValueError("Add a shader_hook first")
        if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]{0,23}", name) or name.lower().startswith("rtd6"): raise ValueError("A uniform name is a letter first, then letters, digits and _")
        uniforms = shaders.setdefault("uniforms", [])
        if len(uniforms) >= 8 or name in uniforms: raise ValueError("At most 8 uniforms, each named once")
        uniforms.append(name)
        return self

    def text(self, entries):
        """Add or override localization text keys (tower names, upgrade titles and '<Name> Description')."""
        self.manifest["content"].append(dict(op="text", entries=dict(entries)))
        return self

    def _relate_mod(self, field, identifier):
        if not isinstance(identifier, str) or not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,63}", identifier):
            raise ValueError("Expected a lowercase mod ID")
        entries = self.manifest.get(field, [])
        if identifier == self.id or identifier in entries or len(entries) >= 32:
            raise ValueError(f"{field} expects a new mod ID other than this mod's own ID, up to 32")
        opposite = {"conflicts": "requires", "requires": "conflicts"}.get(field)
        if opposite and identifier in self.manifest.get(opposite, []):
            raise ValueError(f"Mod {identifier} cannot be both required and incompatible")
        self.manifest.setdefault(field, []).append(identifier)
        return self

    def require_mod(self, identifier):
        """Require another enabled mod to load before this one."""
        return self._relate_mod("requires", identifier)

    def load_after(self, identifier):
        """Load after another mod when it is enabled."""
        return self._relate_mod("load_after", identifier)

    def conflict_with(self, identifier):
        """Prevent this mod and an incompatible mod from loading together."""
        return self._relate_mod("conflicts", identifier)

    def set(self, path, value):
        self.manifest["content"].append(dict(op="set", path=path, value=value))
        return self

    def raise_limit(self, tower, field, to, *, has=None, when=None):
        """Raises `field` to at least `to` in every object of the tower's states that has `has` (left
        out: `field` itself), however deep. `when` 0 leaves it alone: give it a setting for a switch."""
        edit = dict(op="raise", tower=tower, field=field, to=to)
        if has is not None: edit["has"] = has
        if when is not None: edit["when"] = when
        self.manifest["content"].append(edit)
        return self

    def insert(self, path, index, value):
        """Insert a native attack, weapon, ability, round group, or another array entry."""
        self.manifest["content"].append(dict(op="insert",path=path,index=index,value=value))
        return self

    def remove(self, path, index):
        self.manifest["content"].append(dict(op="remove",path=path,index=index))
        return self

    def setting(self, name, label, *, default, min, max, step=1, description=None, section=None):
        """A number setting of this mod's own on the Mods screen. Returns the reference to put wherever
        content takes a number: `mod.upgrade_rules(max_total=mod.setting("max_tiers", "Max Tiers",
        default=15, min=7, max=15))`, or as a value of `mod.set`."""
        if not re.fullmatch(r"[a-z][a-z0-9_]{0,31}", name) or name in ("starting_cash", "starting_lives"):
            raise ValueError("A setting's name is 1-32 of a-z, 0-9 and _, starting with a letter (not starting_cash or starting_lives)")
        if not all(type(v) is int for v in (default, min, max, step)): raise ValueError("A setting's default, min, max and step are whole numbers")
        if step < 1 or min > max or not min <= default <= max or (default - min) % step:
            raise ValueError("A setting's default is from min to max, in steps of step")
        if not 1 <= len(label) <= 48: raise ValueError("A setting's label is 1-48 characters")
        settings = self.manifest.setdefault("settings", {})
        own = [k for k in settings if k not in ("starting_cash", "starting_lives")]
        if name not in settings and len(own) >= 16: raise ValueError("A mod has at most 16 settings of its own")
        entry = dict(min=min, max=max, step=step, default=default, label=label)
        if description is not None:
            if not 1 <= len(description) <= 240: raise ValueError("A setting's description is 1-240 characters")
            entry["description"] = description
        if section is not None:
            if not 1 <= len(section) <= 48: raise ValueError("A setting's section is 1-48 characters")
            entry["section"] = section
        settings[name] = entry
        return {"$setting": name}

    @staticmethod
    def _limits(what, fields):
        ranges = dict(max_paths=(1, 3), above_tier=(0, 5), max_above=(0, 3), max_total=(1, 15))
        out = {}
        for key, value in fields.items():
            if value is None: continue
            if key not in ranges: raise ValueError(f"{what}: unknown limit {key}")
            low, high = ranges[key]
            ref = isinstance(value, dict) and list(value) == ["$setting"]
            if not ref and not (type(value) is int and low <= value <= high):
                raise ValueError(f"{what}: {key} is {low}-{high} or a mod.setting(...)")
            out[key] = value
        return out

    def upgrade_rules(self, *, max_paths=None, above_tier=None, max_above=None, max_total=None, power_pro=None, towers=None):
        """Which upgrade combinations every non-hero tower may buy (BTD6: max_paths=2, above_tier=2,
        max_above=1, no max_total). `power_pro` and `towers={"BeastHandler": {...}}` take the same
        limits for Powers Pro towers and named towers. One enabled mod may set them."""
        if any(c.get("op") == "upgrade_rules" for c in self.manifest["content"]): raise ValueError("A mod sets upgrade_rules once")
        op = dict(op="upgrade_rules", **self._limits("upgrade_rules", dict(max_paths=max_paths, above_tier=above_tier, max_above=max_above, max_total=max_total)))
        if power_pro is not None: op["power_pro"] = self._limits("power_pro", dict(power_pro))
        if towers is not None: op["towers"] = {tower: self._limits(tower, dict(limits)) for tower, limits in towers.items()}
        self.manifest["content"].append(op)
        return self

    def generate_tiers(self, *, towers=None, max_total=None, path_priority=None, **fields):
        """Builds the upgrade states the game lacks (5-5-3...) by merging the ones it has, for `towers`
        (default: every non-hero tower with three paths), up to `max_total` upgrades (default 15).
        `path_priority={"BombShooter": [2, 1, 0], "default": [0, 2, 1]}`; other fields of the operation
        (`merge`, `fixes`, `attack_displays`) pass through as written."""
        op = dict(op="generate_tiers")
        if towers is not None:
            towers = list(towers)
            if not towers or not all(isinstance(t, str) for t in towers): raise ValueError("generate_tiers: towers is a list of tower IDs")
            op["towers"] = towers
        op.update(self._limits("generate_tiers", dict(max_total=max_total)))
        if path_priority is not None:
            for tower, order in path_priority.items():
                if sorted(order) != [0, 1, 2]: raise ValueError(f"generate_tiers: {tower}'s path order lists 0, 1 and 2 once each")
            op["path_priority"] = {tower: list(order) for tower, order in path_priority.items()}
        op.update(fields)
        self.manifest["content"].append(op)
        return self

    def fusion(self, **rules):
        """Lets towers be fused (the `fuse_towers` command; api_version 2 scripts decide who and when).
        Fields as in mods/README.md, "Tower fusion": `shots_per_second`, `absorb_frames`, `fly_tier`,
        `fly`, `colors`, `upgrades` and `recipes`."""
        known = {"shots_per_second", "absorb_frames", "fly_tier", "fly", "colors", "recipes", "upgrades"}
        if set(rules) - known: raise ValueError(f"fusion: no field {', '.join(sorted(set(rules) - known))}")
        self.manifest["content"].append(dict(op="fusion", **rules))
        return self

    def copy(self, source, target):
        self.manifest["content"].append(dict(op="copy", **{"from": source}, path=target))
        return self

    def projectile(self, name, *, base_tower="DartMonkey", base_tier="000", attack=0, weapon=0, **fields):
        # A build-time template; at runtime each weapon holds native compiled projectile data.
        return Projectile(f"/tower_tiers/{base_tower}/tiers/{base_tier}/attacks/{attack}/weapons/{weapon}/projectile", fields)

    def existing_tower(self, identifier):
        """Get an editable handle without cloning a tower."""
        return Tower(self,identifier)

    def _present(self, name, present):
        """A script's presentation module (a .wasm exporting on_frame, or a .rhai file defining it), copied into
        assets/scripts/; returns the manifest's `present` entry."""
        if self.manifest["api_version"] < 2: raise ValueError("A presentation module needs api_version=2")
        pdata=(self.directory/present).read_bytes()
        if str(present).endswith(".rhai"):
            try: text=pdata.decode("utf-8")
            except UnicodeDecodeError: raise ValueError("A Rhai presentation module is UTF-8 text of at most 32 KiB that defines fn on_frame(dt)") from None
            if len(pdata)>32*1024 or not re.search(r"\bfn\s+on_frame\s*\(",text) or pdata[:4]==b"\0asm":
                raise ValueError("A Rhai presentation module is UTF-8 text of at most 32 KiB that defines fn on_frame(dt)")
            pmodule=f"assets/scripts/{name}.present.rhai"
        else:
            if pdata[:4]!=b"\0asm" or len(pdata)>1<<20:raise ValueError("Not a Wasm presentation module of at most 1 MiB")
            pmodule=f"assets/scripts/{name}.present.wasm"
        (self.directory/pmodule).parent.mkdir(parents=True,exist_ok=True)
        (self.directory/pmodule).write_bytes(pdata)
        return dict(module=pmodule,digest=hashlib.sha256(pdata).hexdigest())

    def script(self, name, source=None, *, file=None, tick_interval=60, present=None):
        """Embed Rhai event code; the client compiles it once when a match loads. present: an optional
        presentation module (api_version 2), as in `wasm_script`: its `publish(blob)` and `to_present(blob)`
        feed it, and a Rhai script may have a Rhai one."""
        if (source is None)==(file is None):raise ValueError("Supply source or file")
        if file is not None:source=(self.directory/file).read_text(encoding="utf-8")
        if not isinstance(source,str) or len(source.encode("utf-8"))>32768:raise ValueError("Script exceeds 32 KiB")
        if not isinstance(tick_interval,int) or not 1<=tick_interval<=3600:raise ValueError("tick_interval must be 1–3600 simulation ticks")
        edit=dict(op="script",id=name,source=source,tick_interval=tick_interval)
        if present is not None: edit["present"]=self._present(name,present)
        self.manifest["content"].append(edit)
        return self

    def wasm_script(self, name, *, file, tick_interval=60, present=None):
        """Add a module built for wasm32 (tools/modsdk-rs; api_version 2). It is copied into this mod's
        assets/scripts/, which co-op sends to other players with the rest of assets/.
        present: an optional presentation module run on each player's machine every rendered frame:
        a separate wasm32 build that exports on_frame (a .wasm file), or Rhai source defining
        on_frame(dt) (a .rhai file, at most 32 KiB; about 8-10x slower than Wasm, 5,000 operations a
        frame, `this` keeps its state)."""
        if self.manifest["api_version"] < 2: raise ValueError("Wasm scripts need api_version=2")
        data=(self.directory/file).read_bytes()
        if data[:4]!=b"\0asm" or len(data)>1<<20:raise ValueError("Not a Wasm module of at most 1 MiB")
        if not isinstance(tick_interval,int) or not 1<=tick_interval<=3600:raise ValueError("tick_interval must be 1–3600 simulation ticks")
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,59}",name):raise ValueError("A script name is letters, digits, - and _")
        module=f"assets/scripts/{name}.wasm"
        (self.directory/module).parent.mkdir(parents=True,exist_ok=True);(self.directory/module).write_bytes(data)
        edit=dict(op="script",id=name,module=module,digest=hashlib.sha256(data).hexdigest(),tick_interval=tick_interval)
        if present is not None: edit["present"]=self._present(name,present)
        self.manifest["content"].append(edit)
        return self

    STATUS_IMMUNITY = ("lead", "black", "white", "purple", "frozen", "camo", "fortified", "regrow", "moab")

    def status(self, status_id, *, on, duration, max_stacks=1, reapply="refresh", tick=0, tick_damage_per_stack=0,
               inherit=False, immune=(), modify=None, per_stack=False, visual=None):
        """Declare an engine-tracked status (api_version 2; mods/README.md, "Statuses"). Scripts
        apply it with apply(ref, id, ...); the game counts it down, ticks it and ends it."""
        if self.manifest["api_version"] < 2: raise ValueError("Statuses need api_version=2")
        if not re.fullmatch(r"[a-z0-9_-]{1,32}", status_id): raise ValueError("A status ID is 1-32 lowercase letters, digits, - and _")
        if on not in ("bloon", "tower"): raise ValueError("on is 'bloon' or 'tower'")
        if not 0 < duration <= 3600: raise ValueError("duration is above 0 and at most 3600 seconds")
        if reapply not in ("refresh", "add_refresh", "longest", "ignore"): raise ValueError("reapply is refresh, add_refresh, longest or ignore")
        if not 1 <= max_stacks <= 1000: raise ValueError("max_stacks is 1-1000")
        if tick and not 1 / 60 <= tick <= 3600: raise ValueError("tick is 0 or 1/60 to 3600 seconds")
        if tick_damage_per_stack and (not tick or on != "bloon"): raise ValueError("tick_damage_per_stack needs a tick, on bloons")
        if any(i not in self.STATUS_IMMUNITY for i in immune): raise ValueError(f"immune names are {', '.join(self.STATUS_IMMUNITY)}")
        allowed = ("speed", "damage_taken_add", "damage_taken_mult") if on == "bloon" else ("range", "rate", "damage", "pierce")
        if any(k not in allowed for k in (modify or {})): raise ValueError(f"{on} statuses modify {', '.join(allowed)}")
        if on == "tower" and (inherit or immune): raise ValueError("inherit and immune are for bloon statuses")
        statuses = self.manifest.setdefault("statuses", [])
        if any(s["id"] == status_id for s in statuses): raise ValueError(f"Status {status_id} is declared twice")
        if len(statuses) >= 32: raise ValueError("A mod declares at most 32 statuses")
        entry = dict(id=status_id, on=on, duration=duration, reapply=reapply)
        if max_stacks != 1: entry["max_stacks"] = max_stacks
        if tick: entry["tick"] = tick
        if tick_damage_per_stack: entry["tick_damage_per_stack"] = tick_damage_per_stack
        if inherit: entry["inherit"] = True
        if immune: entry["immune"] = list(immune)
        if modify: entry["modify"] = dict(modify)
        if per_stack: entry["per_stack"] = True
        if visual:
            if any(k not in ("tint", "icon", "bar", "color", "effect") for k in visual): raise ValueError("visual has tint, icon, bar, color, effect")
            if any(k in visual and not re.fullmatch(r"#[0-9a-fA-F]{6}", visual[k]) for k in ("tint", "color")): raise ValueError("Colours are #rrggbb")
            if visual.get("bar", "stacks") not in ("stacks", "time"): raise ValueError("bar is 'stacks' or 'time'")
            if visual.get("effect", "ring") not in ("ring", "sparkle"): raise ValueError("effect is 'ring' or 'sparkle'")
            if "icon" in visual and visual["icon"] not in self.manifest.get("icons", []): self.icon_file(visual["icon"])
            entry["visual"] = dict(visual)
        statuses.append(entry)
        return self

    def spawn_template(self, name, from_, **overrides):
        """Declare a projectile template scripts spawn with spawn_projectile (api_version 2;
        mods/README.md, "Projectiles"). `from_` is a Power's projectile (RoadSpikes, GlueTrap,
        MoabMine, CamoTrap, CashDrop) or a JSON pointer to one in the game data; `overrides` are
        merged into it (each field must exist on it). To hide its art, also pass
        display="#empty": a stationary projectile with no display is drawn as a burst disc, e.g.
        spawn_template("spikes", "RoadSpikes", pierce_sprites=[], display="#empty")."""
        if self.manifest["api_version"] < 2: raise ValueError("Projectile templates need api_version=2")
        if not re.fullmatch(r"[A-Za-z0-9_.-]{1,64}", name): raise ValueError("A template name is 1-64 letters, digits, _ - .")
        if not (from_.startswith(("/tower_tiers/", "/heroes/", "/power_projectiles/")) or re.fullmatch(r"[A-Za-z0-9_.-]{1,64}", from_)):
            raise ValueError("from_ is a Power's name (RoadSpikes) or a JSON pointer into tower_tiers, heroes or power_projectiles")
        templates = self.manifest.setdefault("projectiles", [])
        if any(t["name"] == name for t in templates): raise ValueError(f"Projectile template {name} is declared twice")
        if len(templates) >= 64: raise ValueError("A mod declares at most 64 projectile templates")
        entry = dict(name=name, **{"from": from_})
        if overrides: entry["projectile"] = dict(overrides)
        templates.append(entry)
        return self

    def input(self, *, claim_keys=(), claim_mouse=(), mouse_move=False, stick_keys=()):
        """Key and mouse events (api_version 2; mods/README.md, "Input"): scripts export on_key /
        on_mouse. `claim_keys` (names such as "B", "Space", "Num5") and `claim_mouse` ("right",
        "middle") are left alone by the game during a match (mouse: over the map) and their events
        go to this mod only; `mouse_move` also delivers moves to on_mouse. `stick_keys`: four of
        the claimed keys, up, left, down and right, that a controller's left stick holds."""
        if self.manifest["api_version"] < 2: raise ValueError("input needs api_version=2")
        keys, mouse = list(claim_keys), list(claim_mouse)
        for k in keys:
            if k not in INPUT_KEYS: raise ValueError(f"Unknown key {k!r}")
            if k in RESERVED_KEYS: raise ValueError(f"{k} is the game's own key; it can't be claimed")
        for b in mouse:
            if b not in ("right", "middle"): raise ValueError(f"claim_mouse takes right or middle, not {b!r}")
        if len(keys) > 16 or len(set(keys)) != len(keys) or len(set(mouse)) != len(mouse): raise ValueError("At most 16 keys, each once")
        stick = list(stick_keys)
        if stick and (len(stick) != 4 or any(k not in keys for k in stick)): raise ValueError("stick_keys are four of claim_keys: up, left, down and right")
        entry = {}
        if keys: entry["claim_keys"] = keys
        if mouse: entry["claim_mouse"] = mouse
        if mouse_move: entry["mouse_move"] = True
        if stick: entry["stick_keys"] = stick
        self.manifest["input"] = entry
        return self

    def tower(self, name, base="DartMonkey", **patch):
        identifier = f"{self.id}-{name}"
        self.manifest["content"].append(dict(op="tower", id=identifier, base=base, patch=patch))
        return Tower(self, identifier)

    @staticmethod
    def member(tower, count, tiers="000", *, count_by=0, tiers_by=1, reach=None):
        """One line of a squad's roster: `count` of the game's `tower` at `tiers`. Each is one value, or a list
        by the squad's tier (0 to 5) on path `count_by` / `tiers_by`; a short list's last value goes on.
        `reach` times its range and its buffs' radius."""
        def six(v):
            v = list(v) if isinstance(v, (list, tuple)) else [v]
            if not 1 <= len(v) <= 6: raise ValueError("count and tiers take 1 to 6 values")
            return v + [v[-1]] * (6 - len(v))
        entry = dict(tower=tower.id if isinstance(tower, Tower) else tower, count=six(count), tiers=six(tiers), count_by=count_by, tiers_by=tiers_by)
        if reach is not None: entry["reach"] = reach
        return entry

    def squad(self, name, base, roster, *, title=None, description=None, radius=24, share=20, price=100, category=None, upgrades=((), (), ()), crosspath=None):
        """A shop tower that is a whole group of the game's towers, placed, aimed, upgraded and sold as one.
        `base` lends the shop entry its art, `roster` is a list of `Mod.member(...)` (leaders first: they
        stand in the middle), `radius` the ground it takes. It costs what its members cost in the player's
        own game data, divided by `share`, times `price` per cent. `upgrades` has three paths of up to five
        (title, description, icon) each, `icon` an upgrade of the game's whose icon it shows;
        `crosspath` is (paths, high, above) as in `Tower.crosspath`."""
        identifier = f"{self.id}-{name}"
        if len(upgrades) != 3: raise ValueError("A squad has three upgrade paths (empty ones are fine)")
        names, texts = [], {}
        for p, path in enumerate(upgrades):
            names.append([])
            for t, (label, about, icon) in enumerate(path):
                key = f"{name}{p + 1}{t + 1}-{icon}"
                names[-1].append(key)
                texts[key] = label
                texts[f"{key} Description"] = about
        if title: texts[identifier] = title
        if description: texts[f"{identifier} Description"] = description
        edit = dict(op="squad", id=identifier, base=base, radius=radius, share=share, price=price, roster=roster, upgrades=names)
        if category is not None:
            edit["set"] = {"primary": 1, "military": 2, "magic": 4, "support": 8}[category] if isinstance(category, str) else category
        if crosspath is not None: edit["crosspath"] = list(crosspath)
        self.manifest["content"].append(edit)
        if texts: self.text(texts)
        return Tower(self, identifier)

    def shop_only(self, towers, *, heroes=True, hero_share=None, hero_price=None):
        """Leaves only `towers` (and the hero, unless heroes=False) in the shop, in this order. With
        `hero_share` and `hero_price` (per cent) the hero and its levels cost as a squad's member does."""
        edit = dict(op="shop_only", towers=[t.id if isinstance(t, Tower) else t for t in towers], heroes=heroes)
        if hero_share is not None: edit["hero_share"] = hero_share
        if hero_price is not None: edit["hero_price"] = hero_price
        self.manifest["content"].append(edit)
        return self

    def crowd(self, count, *, gap=0.0, moab_gap=0.0):
        """Each bloon a round sends becomes `count`, which pay together what it paid alone; lives grow as
        much. A group is made longer where its bloons would come closer than `gap` seconds."""
        self.manifest["content"].append(dict(op="crowd", count=count, gap=gap, moab_gap=moab_gap))
        return self

    def world(self, scale, *, lanes=1, gap=0.0):
        """Makes every map `scale` times larger (1 to 5) while towers and bloons keep their size, and splits
        each track into `lanes` side by side, `gap` apart."""
        self.manifest["content"].append(dict(op="world", scale=scale, lanes=lanes, gap=gap))
        return self

    def bloon(self, name, base="Red", **patch):
        identifier = f"{self.id}-{name}"
        self.manifest["content"].append(dict(op="bloon", id=identifier, base=base, patch=patch))
        return identifier

    def mode(self, name, base="Medium", **patch):
        identifier = f"{self.id}-{name}"
        self.manifest["content"].append(dict(op="mode", id=identifier, base=base, patch=patch))
        return identifier

    def all_modes(self, **patch):
        self.manifest["content"].append(dict(op="all_modes", patch=patch))
        return self

    def menu(self, page, path, *, text=None, visible=None):
        edit = dict(op="menu", page=page, path=path)
        if text is not None:
            edit["text"] = text
        if visible is not None:
            edit["visible"] = bool(visible)
        self.manifest["content"].append(edit)
        return self

    def map(self, id, name, difficulty, model, data):
        """Register a playable map (the `map` content op). `id` is your part of its ID (the op's id is
        '<mod id>-<id>'), `model` a baked model folder under assets/ (it needs a meta.json and a
        preview.png) or a 'mod:<mod id>/<folder>' key, `data` the map geometry (path, paths, areas, terrain)."""
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", id): raise ValueError("A map ID uses letters, digits, underscores and hyphens")
        key = model if model.startswith("mod:") else self.model(model)
        folder = self.directory / "assets" / key.split("/", 1)[1]
        if not (folder / "preview.png").is_file(): raise ValueError(f"A map model needs assets/{folder.name}/preview.png (also the terrain picture)")
        self.manifest["content"].append(dict(op="map", id=f"{self.id}-{id}", definition=dict(name=name, difficulty=difficulty, model=key, data=data)))
        return self

    def check_size(self, manifest_bytes, out, shipped):
        """A mod is under MAX_MOD_BYTES in all: the manifest plus every file under the output
        folder's assets/ (what the game and co-op read) and the modules and icons about to be
        copied there, plus the icon and gallery pictures the manifest names."""
        sizes = {}
        assets = out / "assets"
        if assets.is_dir():
            for f in assets.rglob("*"):
                if f.is_file() and not f.is_symlink():
                    sizes[f.relative_to(out).as_posix()] = f.stat().st_size
        for rel in shipped:
            sizes[rel] = (self.directory / rel).stat().st_size
        for rel in [self.manifest.get("icon", "icon.png"), *self.manifest.get("gallery", [])]:
            if not rel.startswith("assets/") and (out / rel).is_file():
                sizes[rel] = (out / rel).stat().st_size
        if manifest_bytes + sum(sizes.values()) >= MAX_MOD_BYTES:
            raise ValueError(MOD_TOO_BIG)

    def write(self, path):
        # The game's limits (renderer/src/modding.rs, coop/src/mods.rs): MAX_CONTENT_EDITS, MAX_MANIFEST,
        # MAX_MOD_BYTES.
        if len(self.manifest["content"]) > 100_000:
            raise ValueError("At most 100,000 content edits per mod")
        data = json.dumps(self.manifest, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
        if len(data.encode("utf-8")) > 4 * 1024 * 1024:
            raise ValueError("Manifest exceeds 4 MiB")
        path = Path(path)
        # Modules, icons and shader files travel with the manifest.
        modules = [edit.get("module") for edit in self.manifest["content"]] + [edit.get("present", {}).get("module") for edit in self.manifest["content"]]
        shaders = [f"assets/{r}" for h in self.manifest.get("shaders", {}).get("targets", {}).values() for r in h.values()]
        shipped = [m for m in modules + [f"assets/{icon}" for icon in self.manifest.get("icons", [])] + sorted(set(shaders)) if m]
        self.check_size(len(data.encode("utf-8")), path.parent, shipped)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data, encoding="utf-8")
        for module in shipped:
            if module and (path.parent / module).resolve() != (self.directory / module).resolve():
                (path.parent / module).parent.mkdir(parents=True, exist_ok=True)
                (path.parent / module).write_bytes((self.directory / module).read_bytes())
        return path


def _author_line(error, script):
    """The author script's line an SDK call failed on ("mod.py, line 12: "), or ""."""
    import traceback
    script = str(Path(script).resolve())
    for frame in reversed(traceback.extract_tb(error.__traceback__)):
        try:
            same = str(Path(frame.filename).resolve()) == script
        except OSError:
            same = False
        if same:
            return f"{Path(script).name}, line {frame.lineno}: "
    return ""


def _explain(error):
    """One plain line for an authoring mistake the SDK reported."""
    if isinstance(error, FileNotFoundError) and error.filename:
        missing = Path(error.filename)
        text = f"can't find {missing}"
        if missing.suffix == ".wasm":
            text += (". A Wasm module is built before the mod (a Rust one: `cargo build --release --target"
                     " wasm32-unknown-unknown` in its crate folder); build it, then build the mod again")
        return text
    if isinstance(error, OSError):
        return f"{error.strerror or error}" + (f": {error.filename}" if error.filename else "")
    return str(error) or type(error).__name__


def main():
    import sys
    # A folder name the console can't show (a non-ASCII user name on a Windows code page) is printed
    # with escapes instead of stopping the build after the mod was written.
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(errors="backslashreplace")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["build"])
    parser.add_argument("script", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--traceback", action="store_true", help="show the full Python traceback for an SDK error")
    args = parser.parse_args()
    if not args.script.is_file():
        parser.error(f"no such mod script: {args.script}")
    Mod.author_directory = args.script.resolve().parent
    try:
        namespace = runpy.run_path(str(args.script), init_globals={"Mod": Mod})
        mod = namespace.get("mod")
        if not isinstance(mod, Mod):
            parser.error("The script must define mod = Mod(...)")
        written = mod.write(args.out or args.script.parent / "mod.json")
    except (ValueError, OSError) as error:
        # What the SDK raises for a mistake in the mod (a bad id, a value out of range, a missing
        # file). Anything else is a bug in the script itself and keeps Python's traceback.
        if args.traceback:
            raise
        print(f"modsdk: {_author_line(error, args.script)}{_explain(error)}", file=sys.stderr)
        print("modsdk: mod.json was not written (add --traceback for the Python details)", file=sys.stderr)
        raise SystemExit(1)
    print(written)


if __name__ == "__main__":
    main()
