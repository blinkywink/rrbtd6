"""Assemble the site GitHub Pages serves: public/ as-is, with the security policy added to every
page as <meta> tags (Pages can't send custom headers; frame-ancestors only works as a header).

A page's own inline <script> blocks (the docs pages' one in <head>, which sets the language, API
and "js" class before the first paint) are allowed by their SHA-256 alone, so the policy stays
script-src 'self' for everything else. Inline event handlers (onclick="...") aren't allowed at all.

Usage: python website/build_pages.py OUT_DIR
"""
import base64
import hashlib
import pathlib
import re
import shutil
import sys

POLICY = ("default-src 'self'; img-src 'self' data:; script-src 'self'{hashes}; "
          "connect-src 'self'; style-src 'self' 'unsafe-inline'; "
          "base-uri 'self'; form-action 'none'")
CHARSET = '<meta charset="utf-8">'
TAGS = ('\n<meta http-equiv="Content-Security-Policy" content="{policy}">'
        '\n<meta name="referrer" content="strict-origin-when-cross-origin">')
# A <script> with no src: its text, exactly as the browser hashes it.
INLINE_SCRIPT = re.compile(r"<script(?![^>]*\bsrc=)[^>]*>(.*?)</script>", re.S | re.I)


def script_hash(text):
    return "'sha256-" + base64.b64encode(hashlib.sha256(text.encode("utf-8")).digest()).decode() + "'"


def policy(html):
    """The page's policy: 'self' plus the hash of each of its own inline scripts."""
    hashes = sorted({script_hash(s) for s in INLINE_SCRIPT.findall(html)})
    return POLICY.format(hashes="".join(" " + h for h in hashes))


def secure(html):
    """The page with its policy and referrer tags after <meta charset>; None when it has none."""
    if CHARSET not in html:
        return None
    return html.replace(CHARSET, CHARSET + TAGS.format(policy=policy(html)), 1)


def build(out):
    public = pathlib.Path(__file__).resolve().parent / "public"
    out = pathlib.Path(out).resolve()
    if out == public or public in out.parents:
        sys.exit("OUT_DIR must be outside website/public")
    shutil.rmtree(out, ignore_errors=True)
    shutil.copytree(public, out)
    pages = sorted(out.rglob("*.html"))
    for page in pages:
        html = secure(page.read_text(encoding="utf-8"))
        if html is None:
            sys.exit(f"{page.relative_to(out)}: no {CHARSET} to put the policy after")
        page.write_text(html, encoding="utf-8", newline="")
    return out, pages


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__.strip().splitlines()[-1])
    out, pages = build(sys.argv[1])
    print(f"built {out} ({len(pages)} pages)")
