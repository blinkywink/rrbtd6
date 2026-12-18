"""Turns `cargo deny --format json check` output into a short Markdown summary.

Used by .github/workflows/deps.yml, which writes it to the job summary. Reads the JSON lines
cargo-deny prints on stderr (one diagnostic or summary object per line) and prints one table row
per finding: severity, what it is, the crate and version, the advisory title, and the fix when
cargo-deny names one. Lines that aren't JSON (cargo's own messages) are skipped, so a missing or
broken file gives a short note, never a traceback: the job is warn-only.

    python3 tools/deny_summary.py deny.json
"""
import json
import re
import sys


def findings(lines):
    """Yields (severity, kind, crate, title, fix) for each diagnostic in cargo-deny's JSON lines."""
    for line in lines:
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if not isinstance(item, dict) or item.get("type") != "diagnostic":
            continue
        fields = item.get("fields") or {}
        advisory = fields.get("advisory") or {}
        labels = fields.get("labels") or []
        span = labels[0].get("span", "") if labels and isinstance(labels[0], dict) else ""
        crate = " ".join(span.split()[:2])
        kind = advisory.get("id") or fields.get("code") or ""
        title = (advisory.get("title") or fields.get("message") or "").strip()
        fix = ""
        for note in fields.get("notes") or []:
            match = re.match(r"Solution: Upgrade to (.+?)(?: \(try .*)?$", str(note))
            if match:
                fix = "upgrade to " + match.group(1)
            elif "version requirements that preclude updating" in str(note) and not fix:
                fix = "no fix within the current version requirement"
        yield fields.get("severity", ""), kind, crate, title, fix


def cell(text):
    return str(text).replace("|", "\\|").replace("\n", " ")


def summary(lines):
    rows = list(findings(lines))
    out = ["## cargo deny (warn only)", ""]
    if not rows:
        out.append("No findings.")
        return "\n".join(out) + "\n"
    out.append(f"{len(rows)} finding(s). This check never fails the build yet; see deny.toml.")
    out += ["", "| Severity | Finding | Crate | Title | Fix |", "|---|---|---|---|---|"]
    for row in rows:
        out.append("| " + " | ".join(cell(part) for part in row) + " |")
    return "\n".join(out) + "\n"


def main(argv):
    if len(argv) != 2:
        print("usage: deny_summary.py <cargo deny json output>", file=sys.stderr)
        return 2
    try:
        with open(argv[1], encoding="utf-8", errors="replace") as f:
            text = summary(f)
    except OSError as e:
        text = f"## cargo deny (warn only)\n\nNo output to summarise ({e.strerror}).\n"
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
