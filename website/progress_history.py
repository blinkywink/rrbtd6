"""Keeps website/progress_history.json: each section's match counts on each day progress.json changed,
for the Progress page's history (build_progress.py reads it; the page needs no git at build time).

    python website/progress_history.py            # add (or replace) the entry for progress.json's day
    python website/progress_history.py --from-git # rebuild it from every committed progress.json

Run the first after count_progress.py, before build_progress.py. The second needs the full git history
of website/progress.json (a shallow clone has only the last version: `git fetch --unshallow`).
One entry per day: the last version written that day. Only names and counts, as on the page.
"""
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROGRESS = os.path.join(HERE, "progress.json")
HISTORY = os.path.join(HERE, "progress_history.json")
HOW = ("python website/progress_history.py after count_progress.py adds today's entry; "
       "--from-git rebuilds every entry from the git history of website/progress.json.")


def entry(data):
    """One day's counts from a progress.json: {"date", "totals": [matched, recorded], "sections": {title: [matched, recorded]}}.
    Reads every shape the file has had: `sections` (since 2026-11-28) and the older `towers` list."""
    sections = data.get("sections")
    if sections is None and "towers" in data:
        sections = [["Towers", data["towers"]]]
    out = {}
    for title, rows in sections or []:
        out[title] = [sum(int(r[1]) for r in rows), sum(int(r[2]) for r in rows)]
    totals = data.get("totals") or [sum(v[0] for v in out.values()), sum(v[1] for v in out.values())]
    return {"date": data["updated"], "totals": [int(totals[0]), int(totals[1])], "sections": out}


def merge(days, new):
    """The list with `new` in place of the entry for its day, sorted by day."""
    kept = [d for d in days if d["date"] != new["date"]]
    return sorted(kept + [new], key=lambda d: d["date"])


def from_git(repo=os.path.join(HERE, "..")):
    """An entry per day from every commit that changed progress.json, oldest first (the newest of a day wins)."""
    shas = subprocess.run(["git", "-C", repo, "log", "--reverse", "--format=%H", "--", "website/progress.json"],
                          capture_output=True, text=True, check=True).stdout.split()
    days = []
    for sha in shas:
        text = subprocess.run(["git", "-C", repo, "show", f"{sha}:website/progress.json"],
                              capture_output=True, text=True, check=True).stdout
        try:
            days = merge(days, entry(json.loads(text)))
        except (ValueError, KeyError, TypeError, IndexError):
            continue  # a version that didn't parse (it was fixed in a later commit)
    return days


def load():
    if not os.path.exists(HISTORY):
        return []
    with open(HISTORY, encoding="utf-8") as f:
        return json.load(f)["days"]


def save(days):
    with open(HISTORY, "w", encoding="utf-8", newline="\n") as f:
        json.dump({"_how": HOW, "days": days}, f, indent=1)
        f.write("\n")


def main(argv):
    if "--from-git" in argv:
        days = from_git()
        if len(days) < 2:
            sys.exit("progress_history: git has only one version of progress.json here (a shallow clone?): "
                     "git fetch --unshallow, then run this again")
    else:
        days = load()
    with open(PROGRESS, encoding="utf-8") as f:
        days = merge(days, entry(json.load(f)))
    save(days)
    print(f"wrote {HISTORY}: {len(days)} days, {days[0]['date']} to {days[-1]['date']}")


if __name__ == "__main__":
    main(sys.argv[1:])
