#!/usr/bin/env python3
"""Top-level keys of game.json files with their serialized size: python tools/rec/json_keys.py a.json [b.json]"""
import json
import sys

docs = [json.load(open(p)) for p in sys.argv[1:]]
keys = sorted(set().union(*[d.keys() for d in docs]))
for k in keys:
    print("%-28s" % k + "".join("%12s" % (len(json.dumps(d[k])) if k in d else "-") for d in docs))
