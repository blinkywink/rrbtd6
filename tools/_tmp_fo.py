"""Print the field offsets (decimal; hex in brackets) of every type whose name ends with an argument.

    python tools/_tmp_fo.py Behaviors.Lightning ProjectileBehavior
"""
import json
import sys

d = json.load(open('research/dumps/field_offsets.json'))
for k, v in d.items():
    if any(k.endswith(a) for a in sys.argv[1:]):
        print(k, ', '.join(f'{n}={o}[{o:#x}]' for n, o in v))
