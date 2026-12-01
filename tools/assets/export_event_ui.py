"""Prepare original event layouts/art for local builds; live rules use the CDN at runtime.

Usage: python export_event_ui.py GAME ROOT [--stage DIR | --post]
--stage DIR: only the dumps, the scenes' prefab dumps into DIR (moved into ui/prefabs by the
caller); --post: only what follows them. extract_all runs the dumps beside the co-op menus and the
rest after them, so the co-op menus' sprite passes (export_menu_chrome reads every prefab dump,
both update sprites/MenuChrome/_borders.json) see what a run one after the other would.
"""
import os
from pathlib import Path
import subprocess
import sys

game,root=map(Path,sys.argv[1:3]);tools=Path(__file__).resolve().parent
stage=Path(sys.argv[4]) if sys.argv[3:4]==['--stage'] else None
post=sys.argv[3:4]==['--post']
prefabs=stage or root/'ui/prefabs'
env=dict(os.environ,RRBTD6_UI_BUNDLES='*_monoscripts_*.bundle;ui_scenes_all_*.bundle;sprite_atlases_assets_all_*.bundle;localization_assets_all_*.bundle')
def run(script,*args):subprocess.run([sys.executable,str(tools/script),*map(str,args)],env=env,check=True)
scenes=['DailyChallengeUI','RaceEventUI','ChallengeRulesUI','BossEventUI','BossEventPlayUI','OdysseyEventUI','CollectionEventUI','SocialSeasonsEventUI','SocialSeasonsGoalsUI','BossRushMapUI']
sys.path.insert(0,str(tools))
from run_together import together
def job(script,*args,bundles):return [sys.executable,str(tools/script),*map(str,args)],dict(env,RRBTD6_UI_BUNDLES=bundles)
refs='*_monoscripts_*.bundle;asset_references_assets_all_*.bundle;sprite_atlases_assets_all_*.bundle;localization_assets_all_*.bundle'
# Independent (each writes its own files): side by side where memory allows.
if not post:
    together([job('dump_ui_prefab.py',game,prefabs,*[f'scenefile:Assets/UI - New/Scenes/{scene}.unity={scene}' for scene in scenes],bundles=env['RRBTD6_UI_BUNDLES']),
              job('export_ui_runtime.py',game,root/'ui/runtime',*scenes,bundles='*_monoscripts_*.bundle;ui_scenes_all_*.bundle'),
              job('dump_ui_prefab.py',game,prefabs,'Assets/UI - New/Prefabs/Store/Loot/SmallBaseLootItem.prefab','Assets/UI - New/Prefabs/Store/Loot/SmallTrophyLootItem.prefab','Assets/UI - New/InGameUi/Prefabs/RaceUi.prefab',bundles=refs)])
if stage:
    sys.exit(0)
env['RRBTD6_UI_BUNDLES']=refs
run('resolve_ui_sprites.py',game,root,'asset_references_assets_all_*.bundle',*scenes,'SmallBaseLootItem','SmallTrophyLootItem','RaceUi')
run('export_menu_chrome.py',game,root)

run('export_social_season_art.py',game,root)
run('export_season_goals.py',root)
