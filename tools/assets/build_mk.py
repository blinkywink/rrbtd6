"""Build game_mk.json for a set of Monkey Knowledge items (the clone's owned ones).

    python -I tools/assets/build_mk.py <local_extracted> <items.json> [--out game/<file>.json]

items.json is a JSON list of knowledge names. Runs mk_mutate.py on <root>/decoded with those items
active (-> <root>/decoded_mk_engine), then build_game_data.py with RRBTD6_DECODED /
RRBTD6_GAME_JSON (-> <root>/game/game_mk.json), and writes <root>/game/game_mk.key: the sorted item
names, one per line, which the clone compares with the profile's before using game_mk.json. Takes
about 20 seconds; the clone plays on game.json meanwhile. Output is proprietary game data: keep it
local. With --out: that file (relative to <root>) instead, and no key file.
"""
import json
import os
import shutil
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    root, items = sys.argv[1], sys.argv[2]
    dest = sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else None
    names = sorted(set(json.load(open(items, encoding="utf-8"))))
    out = os.path.join(root, "decoded_mk_engine")
    py = sys.executable
    pack = os.path.join(HERE, "pack_storage.py")
    # decoded/ is stored zstd-packed (pack_storage.py): expand it for the build, pack it again after.
    subprocess.run([py, "-I", pack, "--unpack", root, "--sub", "decoded"], check=True, stdout=subprocess.DEVNULL)
    try:
        build(root, items, dest, names, out, py)
    finally:
        # decoded_mk_engine is rebuilt from decoded on every run: nothing reads it afterwards.
        shutil.rmtree(out, ignore_errors=True)
        subprocess.run([py, "-I", pack, root, "--sub", "decoded", "--sub", "game"], stdout=subprocess.DEVNULL)


def build(root, items, dest, names, out, py):
    subprocess.run([py, "-I", os.path.join(HERE, "mk_mutate.py"), root, out, "--active", items], check=True,
                   stdout=subprocess.DEVNULL)
    tail = open(os.path.join(root, "game_model", "sim_model.bytes"), "rb").read()[-4:]
    root_idx = struct.unpack("<i", tail)[0]
    env = dict(os.environ, RRBTD6_DECODED=out, RRBTD6_GAME_JSON="game_mk.json.tmp")
    subprocess.run([py, "-I", os.path.join(HERE, "build_game_data.py"), root, "tutorial", str(root_idx)], check=True,
                   env=env, stdout=subprocess.DEVNULL)
    game = os.path.join(root, "game")
    if dest:
        os.makedirs(os.path.dirname(os.path.join(root, dest)), exist_ok=True)
        os.replace(os.path.join(game, "game_mk.json.tmp"), os.path.join(root, dest))
        print(f"{dest} for {len(names)} knowledge items")
        return
    os.replace(os.path.join(game, "game_mk.json.tmp"), os.path.join(game, "game_mk.json"))
    with open(os.path.join(game, "game_mk.key"), "w", encoding="utf-8") as f:
        f.write("\n".join(names) + "\n")
    print(f"game_mk.json for {len(names)} knowledge items")


if __name__ == "__main__":
    main()
