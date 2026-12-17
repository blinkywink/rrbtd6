"""Which of a BTD6 mod's writes RustTD6's game data never reads (the import's blind spot).

    python -I tools/assets/mod_read_audit.py <local_extracted> <package.json>... [--json out.json]

official_mods.py imports a mod by applying it to the decoded game model and diffing what
build_game_data.py compiles. A write to a field build_game_data.py never reads leaves no diff, so
the mod still imports (and is called exact) although the game would change and RustTD6 doesn't.
This runs each package's import with build_game_data.py in this process and every written model
node's fields tracked: a written top-level field that was never read is reported as dropped.
(Reads are an upper bound on use: "read" does not prove exact, "not read" proves dropped.)
Lists rewritten in values.json are reported separately (not traced). Nothing is written to mods/.
"""
import json
import os
import runpy
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import official_mods as om  # noqa: E402


# Fields the importer itself keeps in step (the dependency lists), not gameplay.
BOOKKEEPING = {"childDependants"}


class TrackDict(dict):
    """A node's fields; remembers which keys build_game_data.py looked at."""
    __slots__ = ("seen", "all")

    def __init__(self, *a):
        super().__init__(*a)
        self.seen, self.all = set(), False

    def __getitem__(self, k):
        self.seen.add(k)
        return super().__getitem__(k)

    def get(self, k, d=None):
        self.seen.add(k)
        return super().get(k, d)

    def __contains__(self, k):
        self.seen.add(k)
        return super().__contains__(k)

    def setdefault(self, k, d=None):
        self.seen.add(k)
        return super().setdefault(k, d)

    def pop(self, k, *d):
        self.seen.add(k)
        return super().pop(k, *d)

    def _everything(self):
        self.all = True

    def __iter__(self):
        self._everything()
        return super().__iter__()

    def keys(self):
        self._everything()
        return super().keys()

    def items(self):
        self._everything()
        return super().items()

    def values(self):
        self._everything()
        return super().values()

    def copy(self):
        self._everything()
        return dict(super().items())


class Audit:
    def __init__(self, root):
        self.root = root
        self.undo = None
        self.watch = {}      # obj i -> {field: (old, new)}
        self.meta = {}       # obj i -> (type, name) when written
        self.tracked = {}    # obj i -> TrackDict
        self.values_changed = False
        real_apply = om.apply_packages

        def apply(pkgs, model, fields=None, undo=None, *rest, **kw):
            self.undo, self.model = undo, model
            return real_apply(pkgs, model, fields, undo, *rest, **kw)
        om.apply_packages = apply
        self.imp = om.Importer(root, os.path.join(root, "_audit_mods_unused"), build=self.build)

    def writes(self):
        """(obj i, top-level field) -> (old, new) for every logged write that changed a value."""
        model = self.model
        owner = {}
        def walk(v, i, top):
            if isinstance(v, dict):
                owner[id(v)] = (i, top)
                for x in v.values():
                    walk(x, i, top)
            elif isinstance(v, list):
                for x in v:
                    walk(x, i, top)
        for i, o in model.objs.items():
            f = o.get("f")
            if isinstance(f, dict):
                owner[id(f)] = (i, None)
                for k, v in f.items():
                    walk(v, i, k)
        out = {}
        for d, k, old in self.undo or ():
            hit = owner.get(id(d))
            if hit is None:
                continue
            i, top = hit
            field = k if top is None else top
            new = d.get(k, om.ABSENT) if isinstance(d, dict) else om.ABSENT
            if old is om.ABSENT or new != old:
                out.setdefault(i, {}).setdefault(field, (old, new))
                f = model.objs[i].get("f") or {}
                self.meta[i] = (model.objs[i].get("type", "?"), f.get("_name") or f.get("name") or str(i))
        return out

    def build(self, root, decoded, name):
        tracing = bool(self.undo)
        self.watch = self.writes() if tracing else {}
        self.values_changed = tracing and bool(getattr(self.model, "values_changed", False))
        self.tracked = {}
        real_loads = json.loads

        def loads(s, *a, **kw):
            r = real_loads(s, *a, **kw)
            if isinstance(r, dict) and r.get("i") in self.watch and isinstance(r.get("f"), dict):
                t = TrackDict(r["f"])
                r["f"] = t
                self.tracked[r["i"]] = t
            return r
        with open(os.path.join(root, "game_model", "sim_model.bytes"), "rb") as f:
            f.seek(-4, os.SEEK_END)
            root_idx = int.from_bytes(f.read(4), "little", signed=True)
        env = {"RRBTD6_DECODED": decoded, "RRBTD6_GAME_JSON": name}
        saved_env = {k: os.environ.get(k) for k in env}
        saved_argv, saved_out = sys.argv, sys.stdout
        os.environ.update(env)
        sys.argv = ["build_game_data.py", root, "tutorial", str(root_idx)]
        json.loads = loads
        try:
            sys.stdout = open(os.devnull, "w")
            runpy.run_path(os.path.join(HERE, "build_game_data.py"), run_name="__main__")
        finally:
            sys.stdout.close()
            sys.stdout = saved_out
            json.loads = real_loads
            sys.argv = saved_argv
            for k, v in saved_env.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v
        path = os.path.join(root, "game", name)
        try:
            with open(path, encoding="utf-8") as f:
                return json.load(f)
        finally:
            os.remove(path)

    def dropped(self):
        """[(type, name, field, old, new)] written but never read."""
        out = []
        for i, fields in self.watch.items():
            t = self.tracked.get(i)
            typ, name = self.meta[i]
            for field, (old, new) in fields.items():
                if field in BOOKKEEPING or (t is not None and (t.all or field in t.seen)):
                    continue
                out.append((typ, name, field,
                            None if old is om.ABSENT else old, None if new is om.ABSENT else new))
        return out


def short(v):
    s = json.dumps(v, default=str)
    return s if len(s) <= 60 else s[:57] + "..."


def main():
    args = sys.argv[1:]
    out_json = None
    if "--json" in args:
        k = args.index("--json")
        out_json = args[k + 1]
        del args[k:k + 2]
    root, files = args[0], args[1:]
    audit = Audit(root)
    result = {}
    for path in files:
        with open(path, "rb") as f:
            pkg = om.read_package(f.read())
        name = (pkg.get("manifest") or {}).get("name") or os.path.basename(path)
        audit.undo = None
        manifest, why = audit.imp.convert(pkg)
        code = os.path.splitext(os.path.basename(path))[0]
        if manifest is None:
            result[code] = {"name": name, "imported": False, "why": why}
            print(f"{code} {name!r}: skipped ({'; '.join(why)[:150]})")
            continue
        drops = audit.dropped()
        nwrites = sum(len(v) for v in audit.watch.values())
        result[code] = {"name": name, "imported": True, "edits": len(manifest["content"]), "writes": nwrites,
                        "values_lists_rewritten": audit.values_changed,
                        "dropped": [list(d) for d in drops]}
        kinds = sorted({f"{t.rsplit('.', 1)[-1]}.{fld}" for t, _, fld, _, _ in drops})
        print(f"{code} {name!r}: {len(manifest['content'])} edits, {nwrites} field writes, {len(drops)} never read"
              + (f" ({', '.join(kinds[:8])}{' ...' if len(kinds) > 8 else ''})" if kinds else "")
              + (" [values lists rewritten: not traced]" if audit.values_changed else ""))
    if out_json:
        with open(out_json, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=1, default=str)


if __name__ == "__main__":
    main()
