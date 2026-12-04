#!/usr/bin/env python3
"""Print every field whose key contains a word, inside one tower tier of game.json.

  python tools/rec/peek_tower.py Skywarden 0,0,0 pierce
  python tools/rec/peek_tower.py DartlingGunner 0,5,0 pierce [game.json path]

Walks the whole file for a tier object named <tower> with tiers == [a,b,c] (the first match) and
prints "path = value" for each key containing the word (case-insensitive).
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def find(node, name, tiers):
    if isinstance(node, dict):
        if node.get("name") == name and node.get("tiers") == tiers:
            return node
        for v in node.values():
            r = find(v, name, tiers)
            if r is not None:
                return r
    elif isinstance(node, list):
        for v in node:
            r = find(v, name, tiers)
            if r is not None:
                return r
    return None


def walk(node, word, path, out):
    if isinstance(node, dict):
        for k, v in node.items():
            if word in k.lower() and not isinstance(v, (dict, list)):
                out.append("%s.%s = %s" % (path, k, v))
            walk(v, word, "%s.%s" % (path, k), out)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            walk(v, word, "%s[%d]" % (path, i), out)


def main():
    name, tiers, word = sys.argv[1], [int(x) for x in sys.argv[2].split(",")], sys.argv[3].lower()
    path = Path(sys.argv[4]) if len(sys.argv) > 4 else ROOT / "local_extracted/game/game.json"
    node = find(json.load(open(path)), name, tiers)
    if node is None:
        print("not found")
        return
    out = []
    walk(node, word, "tier", out)
    print("\n".join(out[:40]))


main()
