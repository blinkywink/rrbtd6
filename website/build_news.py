"""Writes the What's new page (website/public/whats-new/index.html) from website/news.json.

    python website/build_news.py

news.json: "next" is what is in the code but not in a download yet, as [title, text] pairs;
"releases" is newest first, each with a version, a date and a list of notes. Text is plain; one
[words](/path/) link per line is turned into a link.
"""
import datetime
import html
import json
import os
import sys
import re


HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)  # the script's folder, also under python -I
import site_shell  # noqa: E402
LINK = re.compile(r"\[([^\]]+)\]\((/[^)\s]*|https://github\.com/blinkywink/[^)\s]*)\)")


def text(line):
    out, at = "", 0
    for m in LINK.finditer(line):
        out += html.escape(line[at:m.start()]) + f'<a href="{html.escape(m.group(2), quote=True)}">{html.escape(m.group(1))}</a>'
        at = m.end()
    return out + html.escape(line[at:])


def build(data):
    out = ['  <section id="whats-new" class="block">', "    <h1>What's new</h1>",
           '    <p class="intro">What has changed in RustTD6, newest first. RustTD6 updates itself: close it and open it again to get the latest version.</p>']
    if data.get("next"):
        out.append('    <h2 class="sub">On the way <span>(in the code, not in a download yet)</span></h2>')
        out.append('    <ul class="news">')
        for title, body in data["next"]:
            out.append(f"      <li><strong>{html.escape(title)}</strong><p>{text(body)}</p></li>")
        out.append("    </ul>")
    for r in data["releases"]:
        day = datetime.date.fromisoformat(r["date"])
        out.append(f'    <h2 class="sub">Version {html.escape(r["version"])} <span>({day.day} {day:%B %Y})</span></h2>')
        out.append('    <ul class="news">')
        for note in r["notes"]:
            out.append(f"      <li><p>{text(note)}</p></li>")
        out.append("    </ul>")
    out.append('    <p class="more-link"><a class="pill-link" href="https://github.com/blinkywink/rrbtd6/releases" target="_blank" rel="noopener">Every release on GitHub <span aria-hidden="true">→</span></a></p>')
    out.append("  </section>")
    return "\n".join(out)


def main():
    data = json.load(open(os.path.join(HERE, "news.json"), encoding="utf-8"))
    site_shell.write("/whats-new/", "What's new | RustTD6",
                     "What has changed in RustTD6: each release, and what is on the way.", build(data))


if __name__ == "__main__":
    main()
