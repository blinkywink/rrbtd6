"""The home page's head, header and footer around another page's content, so the site's other pages
(Progress, What's new) share one look and one menu without a template language.

    top, bottom = shell("/progress/", "Progress | RustTD6", "One-line description.")
    html = top + "\n" + content + "\n" + bottom
"""
import html
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = os.path.join(HERE, "public", "index.html")
MAIN, END = '<main id="main">', "</main>"


def shell(path, title, description):
    page = open(HOME, encoding="utf-8").read()
    top, bottom = page[:page.index(MAIN) + len(MAIN)], page[page.index(END):]
    url = "https://rusttd6.com" + path
    desc = html.escape(description, quote=True)
    for pattern, new in [
        (r"<title>[^<]*</title>", f"<title>{html.escape(title)}</title>"),
        (r'(<meta name="description" content=")[^"]*', r"\g<1>" + desc),
        (r'(<link rel="canonical" href=")[^"]*', r"\g<1>" + url),
        (r'(<meta property="og:title" content=")[^"]*', r"\g<1>" + html.escape(title, quote=True)),
        (r'(<meta property="og:description" content=")[^"]*', r"\g<1>" + desc),
        (r'(<meta property="og:url" content=")[^"]*', r"\g<1>" + url),
    ]:
        top, n = re.subn(pattern, lambda m, new=new: m.expand(new), top, count=1)
        if n != 1:
            raise SystemExit(f"site_shell: {pattern} not found in public/index.html")
    # The menu's link to this page stays lit, as the home page's does for the section being read.
    link = f'<a href="{path}">'
    if link not in top:
        raise SystemExit(f"site_shell: no menu link to {path} in public/index.html")
    top = top.replace(link, f'<a href="{path}" aria-current="page">')
    return top, bottom


def write(path, title, description, content):
    top, bottom = shell(path, title, description)
    out = os.path.join(HERE, "public", path.strip("/"), "index.html")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write(top + "\n\n" + content + "\n\n" + bottom)
    print("wrote", out)
