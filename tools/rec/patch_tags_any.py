#!/usr/bin/env python3
"""Rewrite a FilterWithTagsModel's tag list in built game data to one "A|B" require_tags entry
(P-TAGSANY: FilterWithTags passes a bloon with any of its tags) without rebuilding it:
tools/assets/build_game_data.py exports it that way from now on.

    python -I tools/rec/patch_tags_any.py <game.json> [<more .json> ...]

On the 58.x data the only multi-tag non-inclusive FilterWithTagsModel is Ezili's Heartstopper
["Grow", "Purple"] (36 lists per file); no FilterWithTagModel pair makes that list, so the text
rewrite is exact. Files are rewritten in place, formatting kept.
"""

import re
import sys

PAT = re.compile(r'("require_tags":\s*\[\s*)"Grow",\s*"Purple"(\s*\])')

for path in sys.argv[1:]:
    with open(path, encoding="utf-8", newline="") as f:
        s = f.read()
    s, n = PAT.subn(r'\1"Grow|Purple"\2', s)
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(s)
    print(path, n)
