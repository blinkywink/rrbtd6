"""Writes the home page's progress summary and the Progress page from website/progress.json.

    python website/build_progress.py

The home page (everything between the <!-- progress:start --> and <!-- progress:end --> markers in
website/public/index.html) gets a line on how matching works, the summary card (percentage, counts,
date, overall bar) and a link to the Progress page. website/public/progress/index.html gets the same
card with the rows that don't match yet, and under it a bar per area of the
whole game (rough estimates out of ten) and a block per section (Towers, Heroes, Maps, ...) with a row
and bar per item (recorded
scenarios that match the real game frame by frame; website/count_progress.py fills them), and a bar
per area (a rough estimate out of ten of the whole area, including what no recording covers yet).

The Progress page also shows each section's share of matching runs over time (website/progress_history.json,
kept by progress_history.py from the git history of progress.json) and links each section to its list of
recording sets, website/public/progress/sets/ (each set's counts in website/regression_last.txt, grouped as
count_progress.py groups them). /progress.js lets a section's rows be sorted; without it they keep their order.
"""
import datetime
import html
import json
import os
import re
import sys


HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)  # the script's folder, also under python -I
import site_shell  # noqa: E402
import count_progress  # noqa: E402
PAGE = os.path.join(HERE, "public", "index.html")
START, END = "<!-- progress:start -->", "<!-- progress:end -->"


def row(name, done, total, count, state="", sort=False):
    bar = f'<span class="pbar"><i style="--p:{100 * done / total:.0f}%"></i></span>' if total else '<span class="pbar"></span>'
    # (Sortable rows carry their numbers for /progress.js.)
    data = f' data-done="{done}" data-total="{total}"' if sort else ""
    return (f'      <li class="prow {state}"{data}><span class="pname">{html.escape(name)}</span>{bar}'
            f'<span class="pcount">{count}</span></li>')


def slug(title):
    """A section's anchor on the recording sets page ("Bloon types & BADs" -> "bloon-types-bads")."""
    return re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")


def day_text(iso):
    d = datetime.date.fromisoformat(iso)
    return f"{d.day} {d:%B %Y}"


def spark(points, first, last):
    """A small line of a section's matching share over time: points are (day, share 0..1); first and
    last are the history's first and last days, so every line shares one time axis."""
    span = max((last - first).days, 1)
    xy = " ".join(f"{100 * (d - first).days / span:.1f},{22 - 20 * p:.1f}" for d, p in points)
    return (f'<svg class="spark" viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true">'
            f'<polyline points="{xy}"/></svg>')


def history_block(days, titles):
    """The Over time list: all runs, then each section the page shows, its share then and now."""
    if len(days) < 2:
        return []
    first, last = datetime.date.fromisoformat(days[0]["date"]), datetime.date.fromisoformat(days[-1]["date"])
    lines = ['      <h3 class="sub" id="history">Over time <span>(share of recorded runs that match, '
             f'{day_text(days[0]["date"])} to {day_text(days[-1]["date"])})</span></h3>',
             '      <ul class="prows phist">']
    series = [("All recorded runs", [(d["date"], d["totals"]) for d in days])]
    series += [(t, [(d["date"], d["sections"][t]) for d in days if t in d["sections"]]) for t in titles]
    for name, values in series:
        points = [(datetime.date.fromisoformat(day), m / r) for day, (m, r) in values if r]
        if not points:
            continue
        then, now = points[0][1], points[-1][1]
        label = f"{name}: {then:.0%} on {day_text(values[0][0])}, {now:.0%} now"
        lines.append(f'        <li class="prow" aria-label="{html.escape(label, quote=True)}"><span class="pname">{html.escape(name)}</span>'
                     f'{spark(points, first, last)}<span class="pcount">{then:.0%} → {now:.0%}</span></li>')
    lines.append("      </ul>")
    return lines


def recording_sets(regression_text):
    """Each section's recording sets from a regression summary ("== <set>: <m>/<t> match"), as
    count_progress.py groups them: {section: [(set, row name, matching, total)]}, in page order."""
    reg = {}
    for line in regression_text.splitlines():
        m = re.match(r"== (\S+): (\d+)/(\d+) match", line.strip())
        if m and int(m.group(3)):
            reg[m.group(1)] = (int(m.group(2)), int(m.group(3)))
    cp = count_progress
    out = {"Towers": [], "Heroes": []}
    alias_of = {a: name for name, aliases in cp.ALIAS.items() for a in aliases}
    for name, sets in cp.TOWERS:
        for k in sets + [a for a, n in alias_of.items() if n == name]:
            if k in reg:
                out["Towers"].append((k, name, *reg[k]))
    for name, key in cp.HEROES:
        if key in reg:
            out["Heroes"].append((key, name, *reg[key]))
    tower_sets = {k for _, ks in cp.TOWERS for k in ks} | {k for _, k in cp.HEROES} | set(cp.ALIAS_SETS)
    for k in sorted(reg):
        if k in tower_sets or k.startswith("_") or k.endswith("_old") or "_old_" in k or "probe" in k:
            continue
        title = next((t for t, rx in cp.GROUPS if re.search(rx, k)), cp.OTHER)
        out.setdefault(title, []).append((k, cp.nice(k) or cp.OTHER, *reg[k]))
    order = ["Towers", "Heroes"] + [t for t, _ in cp.GROUPS] + [cp.OTHER]
    return {t: out[t] for t in order if out.get(t)}


def sets_page(sets, updated):
    out = ['  <section id="recording-sets" class="block">', "    <h1>Recording sets</h1>",
           '    <p class="intro">The recordings behind each row of the <a href="/progress/">Progress</a> page, by set: '
           f"how many runs in each set matched the real game frame by frame in the last full replay (counted {day_text(updated)}). "
           "A tower's or hero's row on the Progress page also counts its runs in other sets, so its numbers differ.</p>",
           '    <div class="progress-all">']
    for title, rows in sets.items():
        d, t = sum(r[2] for r in rows), sum(r[3] for r in rows)
        out.append(f'      <h3 class="sub" id="{slug(title)}">{html.escape(title)} <span>({d}/{t} match, {len(rows)} sets)</span></h3>')
        out.append('      <ul class="prows sortable">')
        for k, name, m, n in rows:
            out.append(f'        <li class="prow{" done" if m == n else ""}" data-done="{m}" data-total="{n}">'
                       f'<span class="pname">{html.escape(name)} <code class="pset">{html.escape(k)}</code></span>'
                       f'<span class="pbar"><i style="--p:{100 * m / n:.0f}%"></i></span><span class="pcount">{m}/{n}</span></li>')
        out.append("      </ul>")
    out.append("    </div>")
    out.append("  </section>")
    out.append('  <script src="/progress.js" defer></script>')
    return "\n".join(out)


def build(data, full, days=(), sets=None):
    sections = data["sections"]
    rows_all = [r for _, rows in sections for r in rows]
    # Unique recordings (count_progress.py's totals; the Towers / Heroes rows overlap the rest).
    done, total = data.get("totals") or (sum(r[1] for r in rows_all), sum(r[2] for r in rows_all))
    towers = next(rows for title, rows in sections if title == "Towers")
    finished = sum(1 for t in towers if t[2] and t[1] == t[2])
    state = lambda d, t: "done" if t and d == t else ("none" if t == 0 else "")
    out = []
    out.append('  <section id="progress" class="block">')
    out.append("    <h1>Progress</h1>" if full else "    <h2>Progress</h2>")
    day = datetime.date.fromisoformat(data["updated"])
    pct = f"{100 * done / total:.0f}%"
    out.append('    <p class="intro">Runs recorded in the real game are replayed in RustTD6 and compared frame by frame.</p>')
    out.append('    <div class="psummary">')
    out.append(f'      <div class="psummary-top"><span class="ppct">{pct}</span><p><strong>{done} of {total}</strong> recorded runs match'
               f'<span>{finished} of {len(towers)} towers exact · updated {day.day} {day:%B %Y}</span></p></div>')
    out.append(f'      <span class="pbar"><i style="--p:{pct}"></i></span>')
    left = [(title, name, rd, rt) for title, rows in sections for name, rd, rt in rows if rt and rd < rt]
    if not full:
        out.append("    </div>")
        out.append('    <p class="more-link"><a class="pill-link" href="/progress/">See every tower, hero and map <span aria-hidden="true">→</span></a></p>')
        out.append("  </section>")
        return "\n".join(out)
    if left:
        out.append('      <p class="todo-label">Still to match</p>')
        out.append('      <ul class="todo">')
        for title, name, rd, rt in left:
            label = f"{name} ({title})" if name == "Heroes" else name
            out.append(f'        <li>{html.escape(label)} <span>{rt - rd} left</span></li>')
        out.append("      </ul>")
    out.append("    </div>")
    out.append('    <div class="progress-all">')
    out.extend(history_block(list(days), [title for title, _ in sections]))
    out.append('      <h3 class="sub">The whole game <span>(rough estimates out of 10)</span></h3>')
    out.append('      <ul class="prows">')
    for name, n in data["areas"]:
        out.append("  " + row(name, n, 10, f"{n}/10"))
    out.append("      </ul>")
    for title, rows in sections:
        d = sum(r[1] for r in rows)
        t = sum(r[2] for r in rows)
        link = (f' <a class="psets" href="/progress/sets/#{slug(title)}">recording sets</a>'
                if sets and title in sets else "")
        out.append(f'      <h3 class="sub">{html.escape(title)} <span>({d}/{t} match)</span>{link}</h3>' if t else
                   f'      <h3 class="sub">{html.escape(title)} <span>(not recorded yet)</span>{link}</h3>')
        out.append('      <ul class="prows sortable">')
        for name, rd, rt in rows:
            out.append("  " + row(name, rd, rt, f"{rd}/{rt}" if rt else "not recorded yet", state(rd, rt), sort=True))
        out.append("      </ul>")
    out.append("    </div>")
    out.append("  </section>")
    out.append('  <script src="/progress.js" defer></script>')
    return "\n".join(out)


def inputs():
    """What the pages are built from: progress.json, its history and the last regression's sets."""
    def read(name):
        path = os.path.join(HERE, name)
        if not os.path.exists(path):
            return None
        with open(path, encoding="utf-8") as f:
            return f.read()
    data = json.loads(read("progress.json"))
    history = read("progress_history.json")
    days = json.loads(history)["days"] if history else []
    regression = read("regression_last.txt")
    return data, days, recording_sets(regression) if regression else {}


def main():
    data, days, sets = inputs()
    page = open(PAGE, encoding="utf-8").read()
    a, b = page.index(START), page.index(END)
    page = page[:a + len(START)] + "\n" + build(data, False) + "\n  " + page[b:]
    with open(PAGE, "w", encoding="utf-8", newline="\n") as f:
        f.write(page)
    print("wrote", PAGE)
    site_shell.write("/progress/", "Progress | RustTD6",
                     "How closely RustTD6 matches the real Bloons TD 6 today: every tower, hero, map and mode, "
                     "from runs recorded in the real game and replayed frame by frame.", build(data, True, days, sets))
    site_shell.write("/progress/sets/", "Recording sets | RustTD6",
                     "The recordings behind RustTD6's Progress page, by set, with how many match the real game.",
                     sets_page(sets, data["updated"]))


if __name__ == "__main__":
    main()
