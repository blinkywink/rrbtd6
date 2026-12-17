"""Writes the Mods gallery (website/public/mod-gallery/index.html): every RustTD6 mod there is.

    python website/build_mods.py              # rebuild the page from what is checked in
    python website/build_mods.py --refresh    # first fetch the catalogue's index.json again
    python website/build_mods.py --catalog ../rusttd6-mods/index.json   # or copy it from a checkout

Nothing on the page is written by hand. It lists, in this order:

- the online catalogue, https://github.com/blinkywink/rusttd6-mods (the list the game's Mods screen
  installs from). website/mods_catalog.json is a copy of that repository's index.json; --refresh
  fetches it again, and the website workflow does so on every deploy, so a mod added to the catalogue
  shows up here without touching this repository;
- the mods in this repository's mods/ folder that the catalogue doesn't have (their mod.json);
- the example mods under tools/mod_examples/ (the Mod(...) line of each mod.py).

Text only: the site's security policy loads no pictures from other sites, and the site carries no
game art, so the catalogue's icons and screenshots stay in the game's Mods screen.
"""
import argparse
import ast
import html
import json
import os
import re
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)  # the script's folder, also under python -I
import site_shell  # noqa: E402

ROOT = os.path.dirname(HERE)
SNAPSHOT = os.path.join(HERE, "mods_catalog.json")
CATALOG_REPO = "https://github.com/blinkywink/rusttd6-mods"
INDEX_URL = "https://raw.githubusercontent.com/blinkywink/rusttd6-mods/main/index.json"
SOURCE = "https://github.com/blinkywink/rrbtd6/tree/main/"
ID = re.compile(r"[a-z0-9][a-z0-9._-]{0,63}\Z")
# A catalogue download is a Release asset of the catalogue repository, and nothing else is linked.
DOWNLOAD = re.compile(r"https://github\.com/blinkywink/rusttd6-mods/releases/download/[A-Za-z0-9._/-]+\.zip\Z")
TAG = re.compile(r"[a-z0-9][a-z0-9 ._-]{0,23}\Z")
MAX_INDEX = 4 * 1024 * 1024


def clean(value, limit):
    """A catalogue or manifest text field as one line of plain text, or "" when it isn't usable."""
    if not isinstance(value, str):
        return ""
    value = " ".join(value.split())
    return value if len(value.encode("utf-8")) <= limit and value.isprintable() else ""


def entry(raw):
    """The fields a card shows, from a mod.json or a catalogue entry; None when it can't be listed."""
    if not isinstance(raw, dict) or not isinstance(raw.get("id"), str) or not ID.match(raw["id"]):
        return None
    name = clean(raw.get("name"), 80)
    if not name:
        return None
    tags = raw.get("tags") if isinstance(raw.get("tags"), list) else []
    return {
        "id": raw["id"],
        "name": name,
        "version": clean(raw.get("version"), 32),
        "author": clean(raw.get("author"), 64),
        "description": clean(raw.get("description"), 1024),
        "api": raw.get("api_version") if raw.get("api_version") in (1, 2) else None,
        "tags": [t for t in tags if isinstance(t, str) and TAG.match(t)][:6],
    }


def check_index(data):
    if not isinstance(data, dict) or data.get("index_version") != 1 or not isinstance(data.get("mods"), list):
        raise SystemExit("build_mods: not a catalogue index (index_version 1 and a mods list)")
    return data


def catalogue(data):
    mods, seen = [], set()
    for raw in check_index(data)["mods"]:
        mod = entry(raw)
        download = raw.get("download") if isinstance(raw, dict) else None
        if not mod or mod["id"] in seen or not isinstance(download, str) or not DOWNLOAD.match(download):
            print("build_mods: skipped a catalogue entry that can't be listed:",
                  repr(raw.get("id") if isinstance(raw, dict) else raw)[:80], file=sys.stderr)
            continue
        seen.add(mod["id"])
        mod["download"] = download
        mods.append(mod)
    return mods


def repository(skip):
    """mods/<folder>/mod.json in this repository, by name, without the ones the catalogue lists."""
    mods, base = [], os.path.join(ROOT, "mods")
    for folder in sorted(os.listdir(base)):
        path = os.path.join(base, folder, "mod.json")
        if not os.path.isfile(path):
            continue
        mod = entry(json.load(open(path, encoding="utf-8")))
        if mod and mod["id"] not in skip:
            mod["source"] = SOURCE + "mods/" + folder
            mods.append(mod)
    return sorted(mods, key=lambda m: m["name"].lower())


def examples():
    """tools/mod_examples/<folder>/mod.py: the id, name, api_version and description its Mod(...)
    call gives. The file is only parsed, never run."""
    mods, base = [], os.path.join(ROOT, "tools", "mod_examples")
    for folder in sorted(os.listdir(base)):
        path = os.path.join(base, folder, "mod.py")
        if not os.path.isfile(path):
            continue
        tree = ast.parse(open(path, encoding="utf-8").read(), path)
        for node in ast.walk(tree):
            if not (isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == "Mod"):
                continue
            try:
                args = [ast.literal_eval(a) for a in node.args[:2]]
                words = {k.arg: ast.literal_eval(k.value) for k in node.keywords if k.arg in ("description", "api_version", "author", "version")}
            except ValueError:
                continue
            if len(args) == 2:
                mod = entry({"id": args[0], "name": args[1], **words})
                if mod:
                    mod["source"] = SOURCE + "tools/mod_examples/" + folder
                    mods.append(mod)
                break
    return sorted(mods, key=lambda m: m["name"].lower())


def card(mod):
    e = html.escape
    meta = []
    if mod["version"]:
        meta.append("Version " + e(mod["version"]))
    if mod["author"]:
        meta.append("by " + e(mod["author"]))
    if mod["api"]:
        meta.append(f"Mod API {mod['api']}")
    out = [f'      <li class="modcard" id="{e(mod["id"], quote=True)}">', f"        <h3>{e(mod['name'])}</h3>"]
    if meta:
        out.append(f'        <p class="modmeta">{" · ".join(meta)}</p>')
    if mod["description"]:
        out.append(f"        <p>{e(mod['description'])}</p>")
    if mod["tags"]:
        out.append('        <p class="modtags">' + "".join(f"<span>{e(t)}</span>" for t in mod["tags"]) + "</p>")
    links = []
    if mod.get("download"):
        links.append(f'<a href="{e(mod["download"], quote=True)}" rel="noopener">Download zip</a>')
        links.append(f'<a href="{CATALOG_REPO}/tree/main/mods/{e(mod["id"], quote=True)}" target="_blank" rel="noopener">Files</a>')
    if mod.get("source"):
        links.append(f'<a href="{e(mod["source"], quote=True)}" target="_blank" rel="noopener">Source on GitHub</a>')
    out.append(f'        <p class="modlinks">{" ".join(links)}</p>')
    out.append("      </li>")
    return "\n".join(out)


def section(title, note, intro, mods):
    if not mods:
        return []
    return [f'    <h2 class="sub">{title} <span>({len(mods)}{note})</span></h2>', f'    <p class="intro">{intro}</p>',
            '    <ul class="modlist">'] + [card(m) for m in mods] + ["    </ul>"]


def build(data):
    listed = catalogue(data)
    ids = {m["id"] for m in listed}
    local = repository(ids)
    samples = [m for m in examples() if m["id"] not in ids | {m["id"] for m in local}]
    total = len(listed) + len(local) + len(samples)
    out = ['  <section id="mod-gallery" class="block">', "    <h1>Mods</h1>",
           f'    <p class="intro">Every RustTD6 mod there is right now: {total} in all. Mods are data and sandboxed scripts, '
           'so the game never runs a program from one. To make your own, start with the <a href="/docs/">Mod API docs</a>.</p>']
    out += section("In the game's catalogue", "", "Install these from the Mods screen in RustTD6: open Mods, pick one and press "
                   'Install. The game checks every download against the catalogue. <a href="/docs/mods-menu/#catalogue">How the catalogue works</a>',
                   listed)
    out += section("In the RustTD6 repository", "", "Not in the catalogue yet. To try one, copy its folder into your mods folder "
                   "(Mods, then Open Mods Folder) and press Reload Mods.", local)
    out += section("Examples for mod authors", ", source only", "Small mods written to show one part of the Mod API. They come as source: "
                   'build one with the SDK as <a href="/docs/quick-start/">Quick start</a> shows, or read it beside the docs.', samples)
    out.append(f'    <p class="more-link"><a class="pill-link" href="{CATALOG_REPO}" target="_blank" rel="noopener">'
               'List your mod in the catalogue <span aria-hidden="true">→</span></a></p>')
    out.append("  </section>")
    return "\n".join(out)


def refresh(source):
    """Copies the catalogue's index.json (INDEX_URL, or a file from a checkout) to mods_catalog.json."""
    if source:
        raw = open(source, "rb").read(MAX_INDEX + 1)
    else:
        with urllib.request.urlopen(INDEX_URL, timeout=30) as reply:
            raw = reply.read(MAX_INDEX + 1)
    if len(raw) > MAX_INDEX:
        raise SystemExit("build_mods: the catalogue index is over 4 MiB")
    data = check_index(json.loads(raw.decode("utf-8")))
    with open(SNAPSHOT, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print("wrote", SNAPSHOT)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--refresh", action="store_true", help="fetch the catalogue's index.json first")
    parser.add_argument("--catalog", metavar="INDEX_JSON", help="copy the catalogue's index.json from this file first")
    args = parser.parse_args()
    if args.refresh or args.catalog:
        refresh(args.catalog)
    data = json.load(open(SNAPSHOT, encoding="utf-8"))
    site_shell.write("/mod-gallery/", "Mods | RustTD6",
                     "Every RustTD6 mod: the ones the game installs from its catalogue, the ones in the repository, and the examples.",
                     build(data))


if __name__ == "__main__":
    main()
