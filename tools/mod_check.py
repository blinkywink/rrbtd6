"""Check a hand-written RustTD6 mod.json against mods/mod.schema.json, with no extra installs.

python tools/mod_check.py mods/my-mod            (the folder, or its mod.json)
Prints one line per mistake, saying where it is and what is allowed there, and exits 1 if there are any.
The game's own check when the mod loads is still the one that counts; this catches most mistakes sooner.
"""
import argparse
import json
from pathlib import Path
import re
import sys

SCHEMA = Path(__file__).resolve().parents[1] / "mods" / "mod.schema.json"
TYPES = {"object": dict, "array": list, "string": str, "boolean": bool, "null": type(None)}


def kind(value):
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, (int, float)):
        return "number"
    return next(name for name, python in TYPES.items() if isinstance(value, python))


def is_type(value, name):
    if name == "number":
        return isinstance(value, (int, float)) and not isinstance(value, bool)
    if name == "integer":
        return (isinstance(value, int) and not isinstance(value, bool)) or (isinstance(value, float) and value.is_integer())
    return isinstance(value, TYPES[name]) and not (name != "boolean" and isinstance(value, bool))


def same(a, b):
    """JSON equality: true is not 1, though Python says it is."""
    return a == b and isinstance(a, bool) == isinstance(b, bool)


def show(value):
    text = json.dumps(value, ensure_ascii=False)
    return text if len(text) <= 60 else text[:57] + "..."


def names(values):
    return ", ".join(show(value) for value in values)


def tag(branches):
    """The key whose fixed value tells a oneOf's forms apart (content's "op", a fix action's "do")."""
    keys = None
    for branch in branches:
        fixed = {key for key, rule in branch.get("properties", {}).items() if "const" in rule}
        keys = fixed if keys is None else keys & fixed
    return next(iter(sorted(keys)), None) if keys else None


def check(value, rule, where, root):
    """Every mistake in value under this schema rule, as (where, message) pairs."""
    found = []
    def bad(message, at=where):
        found.append((at, message))
    if "$ref" in rule:
        target = root
        for part in rule["$ref"].lstrip("#/").split("/"):
            target = target.get(part) if isinstance(target, dict) else None
        if target is None:
            bad(f"can't be checked: the schema points at {rule['$ref']}, which it doesn't define")
        else:
            found += check(value, target, where, root)
    if "type" in rule:
        allowed = rule["type"] if isinstance(rule["type"], list) else [rule["type"]]
        if not any(is_type(value, name) for name in allowed):
            bad(f"must be {' or '.join(allowed)}, not {kind(value)} ({show(value)})")
            return found
    if "const" in rule and not same(value, rule["const"]):
        bad(f"must be {show(rule['const'])}, not {show(value)}")
    if "enum" in rule and not any(same(value, option) for option in rule["enum"]):
        bad(f"must be one of {names(rule['enum'])}, not {show(value)}")
    if isinstance(value, str):
        if len(value) < rule.get("minLength", 0):
            bad("must not be empty" if rule["minLength"] == 1 else f"must be at least {rule['minLength']} characters long")
        if len(value) > rule.get("maxLength", len(value)):
            bad(f"must be at most {rule['maxLength']} characters long (it has {len(value)})")
        if "pattern" in rule and not re.search(rule["pattern"], value):
            bad(f"{show(value)} doesn't have the allowed form {rule['pattern']}")
    if is_type(value, "number"):
        if "minimum" in rule and value < rule["minimum"]:
            bad(f"must be {rule['minimum']} or more, not {value}")
        if "maximum" in rule and value > rule["maximum"]:
            bad(f"must be {rule['maximum']} or less, not {value}")
        if "exclusiveMinimum" in rule and value <= rule["exclusiveMinimum"]:
            bad(f"must be more than {rule['exclusiveMinimum']}, not {value}")
    if isinstance(value, list):
        if len(value) < rule.get("minItems", 0):
            bad(f"needs at least {rule['minItems']} entr{'y' if rule['minItems'] == 1 else 'ies'} (it has {len(value)})")
        if len(value) > rule.get("maxItems", len(value)):
            bad(f"takes at most {rule['maxItems']} entries (it has {len(value)})")
        if rule.get("uniqueItems") and any(item in value[:index] for index, item in enumerate(value)):
            bad("lists the same entry twice")
        first = rule.get("prefixItems", [])
        for index, item in enumerate(value):
            if index < len(first):
                found += check(item, first[index], f"{where}[{index}]", root)
            elif "items" in rule:
                found += check(item, rule["items"], f"{where}[{index}]", root)
    if isinstance(value, dict):
        known = rule.get("properties", {})
        missing = [key for key in rule.get("required", []) if key not in value]
        if missing:
            bad(f"is missing {names(missing)}")
        if len(value) < rule.get("minProperties", 0):
            bad(f"needs at least {rule['minProperties']} key{'s' * (rule['minProperties'] != 1)}")
        if len(value) > rule.get("maxProperties", len(value)):
            bad(f"takes at most {rule['maxProperties']} keys (it has {len(value)})")
        extra = rule.get("additionalProperties", True)
        for key, item in value.items():
            at = f"{where}.{key}" if where else key
            if "propertyNames" in rule:
                found += [(where, f"key {message}") for _, message in check(key, rule["propertyNames"], at, root)]
            if key in known:
                found += check(item, known[key], at, root)
            elif extra is False:
                hint = f"; allowed here: {', '.join(sorted(known))}" if known else ""
                bad(f"has a key the game doesn't know: {show(key)}{hint}")
            elif isinstance(extra, dict):
                found += check(item, extra, at, root)
    if "if" in rule and not check(value, rule["if"], where, root):
        found += check(value, rule.get("then", {}), where, root)
    if "oneOf" in rule:
        found += one_of(value, rule["oneOf"], where, root)
    return found


def one_of(value, branches, where, root):
    key = tag(branches)
    if key:
        if not isinstance(value, dict):
            return [(where, f"must be an object with {show(key)}, not {kind(value)} ({show(value)})")]
        options = [branch["properties"][key]["const"] for branch in branches]
        if key not in value:
            return [(where, f"is missing {show(key)}; it is one of {names(options)}")]
        if value[key] not in options:
            return [(where, f"has an unknown {show(key)}: {show(value[key])}; it is one of {names(options)}")]
        return check(value, branches[options.index(value[key])], where, root)
    results = [check(value, branch, where, root) for branch in branches]
    passed = results.count([])
    if passed == 1:
        return []
    if passed > 1:
        return [(where, "fits more than one allowed form; give only one of them")]
    # Nearest form first: one whose mistakes are deeper inside the value is the one the author meant.
    inside = [result for result in results if all(at != where for at, _ in result)]
    if inside:
        return min(inside, key=len)
    return [(where, "fits none of the allowed forms: " + "; or ".join(result[0][1] for result in results))]


def load(path):
    """The mod.json at path (a file, or a mod folder), or raise ValueError saying what is wrong with the file."""
    path = Path(path)
    file = path / "mod.json" if path.is_dir() else path
    try:
        text = file.read_bytes().decode("utf-8-sig")
    except FileNotFoundError:
        raise ValueError(f"no such file: {file}") from None
    except OSError as error:
        raise ValueError(f"can't read {file}: {error.strerror or error}") from None
    except UnicodeDecodeError:
        raise ValueError(f"{file} isn't UTF-8 text; save it as UTF-8") from None
    try:
        return file, json.loads(text)
    except json.JSONDecodeError as error:
        raise ValueError(f"{file}, line {error.lineno}, column {error.colno}: not valid JSON ({error.msg})") from None


def problems(manifest, schema):
    return [f"{where or 'mod.json'}: {message}" for where, message in check(manifest, schema, "", schema)]


def main(argv=None):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(errors="backslashreplace")
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("mod", nargs="+", help="a mod folder or its mod.json")
    parser.add_argument("--schema", type=Path, default=SCHEMA, help="the schema to check against (default: mods/mod.schema.json)")
    args = parser.parse_args(argv)
    try:
        schema = json.loads(args.schema.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"mod_check: can't read the schema {args.schema}: {error}", file=sys.stderr)
        return 2
    failed = False
    for mod in args.mod:
        try:
            file, manifest = load(mod)
        except ValueError as error:
            print(f"mod_check: {error}", file=sys.stderr)
            failed = True
            continue
        found = problems(manifest, schema)
        failed |= bool(found)
        print(f"{file}: {len(found)} problem{'s' * (len(found) != 1)}" if found else f"{file}: OK")
        for line in found:
            print(f"  {line}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
