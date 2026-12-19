# rusttd6.com

Static home page (`public/index.html`, `public/styles.css`) and a separate mod API docs site
(`public/docs/`, its own `docs.css`), with self-hosted Luckiest Guy (headings), Inter (text) and Comic Neue (the wordmark, where Comic Sans
isn't installed).
Little JavaScript, none of it needed. The Download buttons (Windows, and Mac and Linux under it) link straight to the latest release's
files; `site.js` also opens the install steps for that system in a `<dialog>`. `site.js` marks the header link for the section being read,
and copies the mod example; and `docs/nav.js` keeps the docs sidebar's scroll between pages (the CSP allows same-origin
scripts only). Menus are CSS-only `<details>`. No
analytics, and no game art apart from the hero's silhouettes (also cut up as decorations), the cursor's shape (see Images), and
the Pleeeease Monkey emote on the room link's preview image (`public/join.png`, made by `build_join_card.py`; the owner's call).

The docs pages are generated from `build_docs.py` and committed as plain HTML; after editing a
page there, run `python website/build_docs.py`. `/mods/` redirects to `/docs/`; the example
downloads stay under `public/mods/`. The fonts are WOFF2 cut down to the characters the site uses;
the full TTFs are in `fonts-src/` and `python website/build_fonts.py` rebuilds them. Font licenses: `public/fonts/LuckiestGuy-LICENSE.txt` (Apache 2.0),
`public/fonts/Inter-OFL.txt` and `public/fonts/ComicNeue-OFL.txt` (SIL OFL).
`public/fonts/InterVariable.woff2` is Inter with every weight (Latin letters only), taken as is from the `@fontsource-variable/inter` package (SIL OFL, same license file).
The home page's about text uses it for a true semi-bold, because `fonts-src/Inter.ttf` holds the regular weight only.

## Other pages

`/progress/` and `/whats-new/` are the home page's head, header and footer around their own content
(`site_shell.py`), so the menu is edited once, in `public/index.html`, and both builders run again.
`python website/build_news.py` writes What's new from `news.json` (what is on the way, then each release, newest first);
add a release there when one is published.

`/mod-gallery/` (Mods) is a browser of the mods in the online catalogue,
[rusttd6-mods](https://github.com/blinkywink/rusttd6-mods), the list the game's Mods screen installs from. That
repository is its only source: the mod list, each mod's details, pictures and download all come from its `index.json`,
so a mod added there appears on the site without a change here. A tile is a wide thumbnail, a name and one line, and
opens that mod's details and its download. `python website/build_mods.py` builds it from `mods_catalog.json` (a copy of
that `index.json`) and the checked copies of the pictures in `public/mod-gallery/shots/` and `icons/`. A mod's
thumbnail is its first gallery picture, best drawn 16:9 at 1920 x 1080; a mod without a gallery gets a drawn card with
its name. `--refresh` fetches the catalogue and its pictures again; the website workflow does that on every deploy and
once a day.

## Progress section

The home page's Progress (the "Still to match" list, the whole-game estimates, and every tower and hero behind "Show every tower and hero") comes from `progress.json`: one block per section (Towers, Heroes, Maps, Monkey Knowledge,
Paragons & combos, Powers), each row recorded scenarios that match the real game / recorded, plus
other areas as rough estimates out of 10. `python website/count_progress.py` fills the sections from
the recording folders (counts only) and `website/regression_last.txt` (the `== set: m/n match`
lines of the last `tools/rec/compare.sh` run); then `python website/build_progress.py` rewrites the
part of `public/index.html` between the `progress:start` and `progress:end` markers. The home page gets the summary card and a link;
the full lists go to `public/progress/index.html`, which the same command writes.

The Progress page also shows each section's share of matching runs over time, from
`progress_history.json`: `python website/progress_history.py` (run after `count_progress.py`; publish.sh
does) adds the day's counts, and `--from-git` rebuilds it from every committed `progress.json` (needs the
full git history). Each section links to its recording sets on `public/progress/sets/index.html`
(set names and counts from `regression_last.txt`, grouped as `count_progress.py` groups them), and
`public/progress.js` adds the sort buttons above each list.

## Images

`public/social.png` is the link preview, from `social-card.html`; `sh tools/site_social_card.sh` regenerates it.
The hero's background, `public/hero/` (sky, drifting clouds and the island as separate layers), is
the client's main-menu island in flat blue silhouettes; `build_hero_silhouette.py` renders it (its
header has the command). The clouds beside the sections and the footer's island,
`public/decor/`, are single shapes cut from the same captures by `build_decor.py` (the island's
hills are drawn there, with those palms on them).
The cursor, `public/cursor/hand*.png`, is BTD6's `HandCursor` and `HandCursorDown` (from
`local_extracted/ui/`) traced as a smooth white hand with a navy outline by `build_cursor.py`
(its header has the command).

## Hosting

GitHub Pages serves the site at `rusttd6.com`: every push to `main` that touches `website/` runs
`.github/workflows/website.yml`, which builds with `python website/build_pages.py _site` and deploys
it. The build copies `public` as-is and adds the security policy (CSP and referrer policy) to every
page as `<meta>` tags, since Pages can't send custom headers. Pages serves `public/404.html` for
missing pages. The custom domain is set under the repository's Settings → Pages (`public/CNAME`
records it); `www` redirects to it.

## Preview

From the repository root:

```powershell
python -m http.server 4173 --bind 127.0.0.1 --directory website/public
```
