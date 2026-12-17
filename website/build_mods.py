"""Writes the Mods gallery (website/public/mod-gallery/index.html): every mod in the RustTD6 mod
catalogue, as a tile each (a wide thumbnail, name, one line). A tile opens that mod's sheet: what it
does and how to get it.

    python website/build_mods.py              # rebuild the page from what is checked in
    python website/build_mods.py --refresh    # first fetch the catalogue's index.json and pictures again
    python website/build_mods.py --catalog ../rusttd6-mods/index.json   # or copy them from a checkout

The page has one source: the mod catalogue, https://github.com/blinkywink/rusttd6-mods, the list the
game's Mods screen installs from. The mod list, each mod's details, its pictures and its download all
come from that repository's index.json; nothing on the page is written by hand. A mod added there
shows up here without touching this repository: website/mods_catalog.json is only a copy of that
index.json, --refresh fetches it again, and the website workflow does so on every deploy and daily.

Pictures are the mod's own, the ones the game's Mods screen shows: its gallery (up to 8 PNGs, each at
most 2048 x 2048 and 4 MiB) and its icon. A mod's thumbnail is its first gallery picture, so a 16:9 one
drawn at 1920 x 1080 is what fills a tile; the sheet shows the whole gallery. A mod without a gallery
gets a drawn 16:9 card with its name. The pictures are checked against the size and SHA-256 the index
gives and copied to public/mod-gallery/icons/ and shots/, since the site's security policy loads no
pictures from other sites. The sheets open with CSS (:target), no script.
"""
import argparse
import hashlib
import html
import json
import os
import re
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)  # the script's folder, also under python -I
import site_shell  # noqa: E402

SNAPSHOT = os.path.join(HERE, "mods_catalog.json")
CATALOG_REPO = "https://github.com/blinkywink/rusttd6-mods"
INDEX_URL = "https://raw.githubusercontent.com/blinkywink/rusttd6-mods/main/index.json"
ID = re.compile(r"[a-z0-9][a-z0-9._-]{0,63}\Z")
# A catalogue download is a Release asset of the catalogue repository, and nothing else is linked.
DOWNLOAD = re.compile(r"https://github\.com/blinkywink/rusttd6-mods/releases/download/[A-Za-z0-9._/-]+\.zip\Z")
TAG = re.compile(r"[a-z0-9][a-z0-9 ._-]{0,23}\Z")
MAX_INDEX = 4 * 1024 * 1024
# A catalogue icon is a PNG in the catalogue repository's mods/<id>/ folder.
ICON_URL = re.compile(r"https://raw\.githubusercontent\.com/blinkywink/rusttd6-mods/main/(mods/[a-z0-9._-]+/[A-Za-z0-9._/-]+\.png)\Z")
MAX_ICON, MAX_ICON_SIDE = 4 * 1024 * 1024, 512
MAX_SHOTS, MAX_SHOT_SIDE = 8, 2048    # the game's gallery limits
OUT = os.path.join(HERE, "public", "mod-gallery")
ICONS, SHOTS = os.path.join(OUT, "icons"), os.path.join(OUT, "shots")
# The game's accent names (mod.json "accent"), and the colours a tile without an icon is drawn in.
ACCENTS = {"teal": ("#3fc1b0", "#1d5f9a"), "purple": ("#a877f2", "#4a3aa8"), "blue": ("#58a6ff", "#2456c7"),
           "green": ("#6fd46a", "#1f7f6a"), "orange": ("#ffb14a", "#c8552d"), "red": ("#ff7a6b", "#a8324f"),
           "pink": ("#ff8fc7", "#a03a9a"), "gold": ("#ffd35a", "#c07a1c")}
PALETTE = sorted(ACCENTS)


def png(data, side=MAX_ICON_SIDE):
    """True for a whole-looking PNG no larger than a mod icon (or, with side, a gallery picture) may be."""
    return (isinstance(data, bytes) and 24 < len(data) <= MAX_ICON and data[:8] == b"\x89PNG\r\n\x1a\n"
            and 0 < int.from_bytes(data[16:20], "big") <= side and 0 < int.from_bytes(data[20:24], "big") <= side)


def art(raw):
    """The pictures a catalogue entry names: (item, where its checked copy is kept, largest side)."""
    mod = entry(raw)
    if not mod:
        return []
    gallery = raw.get("gallery") if isinstance(raw.get("gallery"), list) else []
    return ([(raw.get("icon"), os.path.join(ICONS, mod["id"] + ".png"), MAX_ICON_SIDE)]
            + [(g, os.path.join(SHOTS, f"{mod['id']}-{n}.png"), MAX_SHOT_SIDE) for n, g in enumerate(gallery[:MAX_SHOTS], 1)])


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
        "accent": raw.get("accent") if raw.get("accent") in ACCENTS else None,
        "icon": None,
        "shots": [],
    }


def short(text, limit=64):
    """One line for a tile: the first sentence, cut at a clause or a word when that is still long."""
    first = re.split(r"(?<=[.!?])\s", text, maxsplit=1)[0].rstrip(".")
    if len(first) <= limit:
        return first
    for mark in (":", ";", ","):
        head = first.split(mark, 1)[0]
        if 16 <= len(head) <= limit:
            return head
    return first[:limit].rsplit(" ", 1)[0].rstrip(",;:") + "…"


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
        for n, (item, path, side) in enumerate(art(raw)):
            if isinstance(item, dict) and os.path.isfile(path):   # the copy --refresh checked and saved
                data = open(path, "rb").read()
                if png(data, side) and hashlib.sha256(data).hexdigest() == item.get("sha256"):
                    if n == 0:
                        mod["icon"] = data
                    else:
                        mod["shots"].append(data)
        mods.append(mod)
    return mods


def colours(mod):
    accent = mod["accent"] or PALETTE[int(hashlib.sha256(mod["id"].encode()).hexdigest(), 16) % len(PALETTE)]
    return accent, ACCENTS[accent]


def thumb(mod, shot=1):
    """A 16:9 picture: the mod's gallery picture, or a drawn card (its name on its accent colour, or on
    a colour picked by its id) when it has no gallery."""
    e = html.escape
    if mod["shots"]:
        return f'<img class="modthumb" src="/mod-gallery/shots/{e(mod["id"], quote=True)}-{shot}.png" width="1920" height="1080" alt="" loading="lazy">'
    accent, (top, bottom) = colours(mod)
    grad = "modgrad-" + accent
    lines = [""]
    for word in mod["name"].split():        # the name on up to two lines
        if lines[-1] and len(lines[-1]) + len(word) > 11 and len(lines) < 2:
            lines.append(word)
        else:
            lines[-1] = (lines[-1] + " " + word).strip()
    size = min(40, int(270 / (0.6 * max(len(line) for line in lines))))    # the widest line fits 270 of 320
    first = 90 - (len(lines) - 1) * size * 0.55 + size * 0.35
    text = "".join(f'<text x="160" y="{first + n * size * 1.1:.0f}" text-anchor="middle" font-family="Luckiest Guy, sans-serif" font-size="{size}" fill="#fff">{e(line)}</text>'
                   for n, line in enumerate(lines))
    return (f'<svg class="modthumb" viewBox="0 0 320 180" role="img" aria-hidden="true"><defs><linearGradient id="{grad}" x1="0" y1="0" x2="1" y2="1">'
            f'<stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient></defs>'
            f'<rect width="320" height="180" fill="url(#{grad})"/>'
            '<circle cx="268" cy="28" r="74" fill="#fff" opacity=".1"/><circle cx="40" cy="176" r="96" fill="#000" opacity=".1"/>'
            f'{text}</svg>')


def icon(mod, size):
    """The mod's own square icon as a small mark, when it ships one."""
    if not mod["icon"]:
        return ""
    return f'<img class="modicon" src="/mod-gallery/icons/{html.escape(mod["id"], quote=True)}.png" width="{size}" height="{size}" alt="" loading="lazy">'


def tile(mod):
    e = html.escape
    line = short(mod["description"]) if mod["description"] else "A RustTD6 mod"
    return (f'      <li><a class="modtile" href="#mod-{e(mod["id"], quote=True)}"><span class="modshot">{thumb(mod)}{icon(mod, 44)}</span>'
            f'<strong>{e(mod["name"])}</strong><span>{e(line)}</span></a></li>')


def sheet(mod):
    """The mod's details and how to get it, shown over the page while its tile's link is the target."""
    e = html.escape
    ident = e(mod["id"], quote=True)
    meta = []
    if mod["version"]:
        meta.append("Version " + e(mod["version"]))
    if mod["author"]:
        meta.append("by " + e(mod["author"]))
    if mod["api"]:
        meta.append(f"Mod API {mod['api']}")
    out = [f'    <article class="modsheet" id="mod-{ident}" aria-labelledby="mod-{ident}-name">',
           '      <a class="modsheet-shade" href="#browse" aria-label="Close" tabindex="-1"></a>',
           '      <div class="modsheet-box">',
           '        <a class="modsheet-close" href="#browse">Close</a>',
           '        <div class="modshots">' + "".join(thumb(mod, n) for n in range(1, max(1, len(mod["shots"])) + 1)) + "</div>",
           f'        <div class="modsheet-head">{icon(mod, 56)}<div><h2 id="mod-{ident}-name">{e(mod["name"])}</h2>'
           f'<p class="modmeta">{" · ".join(meta)}</p></div></div>']
    if mod["description"]:
        out.append(f"        <p>{e(mod['description'])}</p>")
    if mod["tags"]:
        out.append('        <p class="modtags">' + "".join(f"<span>{e(t)}</span>" for t in mod["tags"]) + "</p>")
    out.append(f'        <p class="modget"><a class="modbutton" href="{e(mod["download"], quote=True)}" rel="noopener">Download</a> '
               f'<a href="{CATALOG_REPO}/tree/main/mods/{ident}" target="_blank" rel="noopener">Files on GitHub</a></p>')
    out.append('        <p class="modhow">Easiest in the game: open <strong>Mods</strong>, pick it and press <strong>Install</strong>. '
               'With the zip: unpack it into your mods folder (<strong>Mods</strong>, then <strong>Open Mods Folder</strong>) and press <strong>Reload Mods</strong>.</p>')
    out += ["      </div>", "    </article>"]
    return "\n".join(out)


def build(data):
    mods = catalogue(data)
    count = "1 mod" if len(mods) == 1 else f"{len(mods)} mods"
    out = ['  <section id="mod-gallery" class="block">', "    <h1>Mods</h1>",
           f'    <p class="intro">{count} so far, the same list the game\'s Mods screen shows. Pick one to see what it does and get it. '
           'Want to make your own? Start with the <a href="/docs/">Mod API docs</a>.</p>',
           '    <ul class="modgrid">'] + [tile(m) for m in mods] + ["    </ul>",
           f'    <p class="more-link"><a class="pill-link" href="{CATALOG_REPO}" target="_blank" rel="noopener">'
           'Add your mod to the catalogue <span aria-hidden="true">→</span></a></p>']
    out += [sheet(m) for m in mods]
    out.append("  </section>")
    return "\n".join(out)


def tidy(data):
    """Leaves in icons/ and shots/ only the pictures the listed mods use."""
    icons, shots = set(), set()
    for mod in catalogue(data):
        if mod["icon"]:
            icons.add(mod["id"] + ".png")
        shots.update(f"{mod['id']}-{n}.png" for n in range(1, len(mod["shots"]) + 1))
    for folder, keep in ((ICONS, icons), (SHOTS, shots)):
        os.makedirs(folder, exist_ok=True)
        for leaf in os.listdir(folder):
            if leaf not in keep:
                os.remove(os.path.join(folder, leaf))


def fetch(url, limit):
    with urllib.request.urlopen(url, timeout=30) as reply:
        return reply.read(limit + 1)


def refresh(source):
    """Copies the catalogue's index.json (INDEX_URL, or a file from a checkout) to mods_catalog.json."""
    raw = open(source, "rb").read(MAX_INDEX + 1) if source else fetch(INDEX_URL, MAX_INDEX)
    if len(raw) > MAX_INDEX:
        raise SystemExit("build_mods: the catalogue index is over 4 MiB")
    data = check_index(json.loads(raw.decode("utf-8")))
    with open(SNAPSHOT, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print("wrote", SNAPSHOT)
    # Each listed mod's icon and gallery, kept only when they are the PNGs the index describes
    # (catalogue() checks again); a gallery picture that isn't ends the mod's gallery there.
    os.makedirs(ICONS, exist_ok=True)
    os.makedirs(SHOTS, exist_ok=True)
    for raw in data["mods"]:
        for item, path, side in art(raw):
            url = ICON_URL.match(item["url"]) if isinstance(item, dict) and isinstance(item.get("url"), str) else None
            if not url or ".." in url.group(1):
                continue
            try:
                body = open(os.path.join(os.path.dirname(os.path.abspath(source)), *url.group(1).split("/")), "rb").read(MAX_ICON + 1) if source else fetch(item["url"], MAX_ICON)
            except OSError as err:
                print(f"build_mods: no {os.path.basename(path)}: {err}", file=sys.stderr)
                continue
            if png(body, side) and len(body) == item.get("size") and hashlib.sha256(body).hexdigest() == item.get("sha256"):
                with open(path, "wb") as f:
                    f.write(body)
            else:
                print(f"build_mods: {os.path.basename(path)} isn't the PNG the index describes; it is left out", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--refresh", action="store_true", help="fetch the catalogue's index.json first")
    parser.add_argument("--catalog", metavar="INDEX_JSON", help="copy the catalogue's index.json from this file first")
    args = parser.parse_args()
    if args.refresh or args.catalog:
        refresh(args.catalog)
    data = json.load(open(SNAPSHOT, encoding="utf-8"))
    tidy(data)
    site_shell.write("/mod-gallery/", "Mods | RustTD6",
                     "Browse the RustTD6 mods: what each one does and how to get it.",
                     build(data))


if __name__ == "__main__":
    main()
