"""Export the game's jukebox (AudioJukeBox.musicTrackData, referenced by Assets/Data/GameData.asset)
to local_extracted/ui/runtime/jukebox.json: every music track in the game's order with its loc key,
whether it's free (the rest are Trophy Store items) and whether the jukebox lists it.

Usage: python -I tools/assets/export_jukebox.py <game install>
"""
import glob
import json
import os
import sys

import UnityPy

GAME = sys.argv[1]
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
bundle = json.load(open("local_extracted/all_container_paths.json"))["Assets/Data/GameData.asset"].rsplit("_", 1)[0]
scripts = glob.glob(os.path.join(AA, "*_monoscripts_*.bundle"))
if not scripts:
    scripts = glob.glob(os.path.join(os.path.dirname(AA), "Half", "*_monoscripts_*.bundle"))
env = UnityPy.load(*(glob.glob(os.path.join(AA, bundle + "_*.bundle")) + scripts))

# Resolve Trophy Store music via its actual itemTarget pointer, not display names.
wallets = {}
for pointer in env.container.values():
    obj = pointer.deref()
    if obj.type.name != "MonoBehaviour":
        continue
    t = obj.read_typetree()
    for item in t.get("itemTypes", []):
        target = item.get("itemTarget", {})
        if item.get("itemType") == 8 and target.get("m_PathID"):
            if target.get("m_FileID", 0):
                raise ValueError("Unexpected external Trophy Store music reference")
            wallets[(obj.assets_file.name, target["m_PathID"])] = t.get("walletIdOverride") or t["id"]

tracks = []
for o in env.objects:
    if o.type.name != "MonoBehaviour":
        continue
    try:
        t = o.read_typetree()
    except Exception:
        continue
    if "musicTrackData" not in t:
        continue
    for ref in t["musicTrackData"]:
        m = o.assets_file.objects[ref["m_PathID"]].read_typetree()
        tracks.append({"id": m["id"], "loc": m["locKey"], "free": bool(m["freeTrack"]),
                       "jukebox": not m["unavailableInJukeBox"],
                       "wallet": wallets.get((o.assets_file.name, ref["m_PathID"]), "")})
    break
os.makedirs("local_extracted/ui/runtime", exist_ok=True)
json.dump(tracks, open("local_extracted/ui/runtime/jukebox.json", "w"), indent=1)

# The menus' title theme (AudioJukeBox.mainTitleBGM: GetTitleTheme) and each boss's music
# (GameData.bosses BossList: BossData.musicTrack by BossType id, played while the boss is on the
# track: InGameMusicFactory.AddBossTrack / UpdateMusicFactory), as track ids.
def music_id(f, ref):
    return f.objects[ref["m_PathID"]].read_typetree()["id"] if ref and ref.get("m_PathID") else ""


music = {"title": "", "bosses": {}}
for o in env.objects:
    if o.type.name != "MonoBehaviour":
        continue
    try:
        t = o.read_typetree()
    except Exception:
        continue
    if "audioJukeBox" in t and "bosses" in t:
        f = o.assets_file
        music["title"] = music_id(f, f.objects[t["audioJukeBox"]["m_PathID"]].read_typetree().get("mainTitleBGM"))
        bosses = f.objects[t["bosses"]["m_PathID"]].read_typetree()
        music["bosses"] = {str(b["id"]): music_id(f, b.get("musicTrack")) for b in bosses["BossList"]["items"]}
        break
json.dump(music, open("local_extracted/ui/runtime/music.json", "w"), indent=1)
print("title", music["title"], "bosses", music["bosses"])
print(len(tracks), "tracks,", sum(t["free"] and t["jukebox"] for t in tracks), "free in the jukebox")
