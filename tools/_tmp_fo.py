import json, re
res = []
with open('local_extracted/decoded/named/objects.jsonl', encoding='utf-8') as f:
    for line in f:
        if '"isImmuneToSlow": true' not in line:
            continue
        o = json.loads(line)
        # find the object holding it
        def walk(x, path):
            if isinstance(x, dict):
                if x.get('isImmuneToSlow') is True:
                    res.append((x.get('name') or x.get('_name') or x.get('baseId') or x.get('id'), x.get('isMoab'), x.get('isBoss')))
                for k, v in x.items():
                    walk(v, path)
            elif isinstance(x, list):
                for v in x:
                    walk(v, path)
        walk(o, '')
print(len(res), res[:20])
