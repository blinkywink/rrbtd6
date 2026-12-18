#!/usr/bin/env python3
"""Builds renderer/src/settings_fixtures.json: one old settings.json "advanced" object for every
version of the Advanced struct (renderer/src/advanced.rs) in main's git history, for the settings
migration tests (renderer/src/settings_migrations.rs).

Each fixture sets every field that version had to a value a player could have saved, unlike
today's default where the field still exists, so a test can tell a kept value from a reset one.

    python3 tools/settings_fixtures.py [git-ref]    (default origin/main; needs full history)
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILE = "renderer/src/advanced.rs"


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True, check=True).stdout


def fields(source):
    """The struct's fields and their types, in order."""
    body = re.search(r"pub struct Advanced\s*\{(.*?)\n\}", source, re.S).group(1)
    body = re.sub(r"//[^\n]*", "", body)
    return dict(re.findall(r"pub\s+(\w+)\s*:\s*([^,]+?)\s*,", body + ","))


def bool_defaults(source):
    """Today's default for each bool field (the Default impl's `name: true|false`)."""
    impl = re.search(r"impl Default for Advanced\s*\{(.*?)\n\}", source, re.S).group(1)
    return {k: v == "true" for k, v in re.findall(r"(\w+)\s*:\s*(true|false)\b", impl)}


# A saved value for each non-bool field: inside the ranges `Advanced::load` clamps to, and not
# today's default.
NUMBERS = {
    "effects_scale": 0.5, "stereo": 0.5, "render_scale": 0.5, "range_circle": 2, "fps_cap": 144,
    "msaa": 2, "window_size": [1600, 900], "window_mode": 2, "fullscreen_preference": 1,
    "bloon_scale": 1.5, "boss_scale": 0.75, "tower_scale": 2.0,
}


def value(name, kind, defaults):
    if kind == "bool":
        # The opposite of today's default; a field gone today: true.
        return not defaults.get(name, False)
    if name in NUMBERS:
        return NUMBERS[name]
    sys.exit(f"settings_fixtures.py: no saved value for {name}: {kind}; add one to NUMBERS")


def main():
    ref = sys.argv[1] if len(sys.argv) > 1 else "origin/main"
    defaults = bool_defaults(git("show", f"{ref}:{FILE}"))
    fixtures, last = [], None
    for line in git("log", "--reverse", "--format=%h %ad", "--date=short", ref, "--", FILE).splitlines():
        commit, date = line.split()
        found = fields(git("show", f"{commit}:{FILE}"))
        if found == last:
            continue
        last = found
        fixtures.append({"commit": commit, "date": date,
                         "advanced": {k: value(k, t, defaults) for k, t in found.items()}})
    out = ROOT / "renderer/src/settings_fixtures.json"
    out.write_text(json.dumps(fixtures, indent=1) + "\n")
    print(f"{len(fixtures)} versions of Advanced written to {out.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
