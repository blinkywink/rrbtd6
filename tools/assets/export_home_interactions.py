"""Export original home interaction clips and their native BoxColliders. Local assets only.

Also the Seasonal group's (Settings > Map Decorations): its click animations (pop-up monkeys,
pumpkins, graves, presents, firecrackers) with the settings that show them ("events"), and
event_manifest.json, their idle loops: each such pop-up's Animator default-state clip and every
PlayableAnimatorSimple there that is not skinned vegetation (export_home_vegetation.py), so none
stays in its bind pose; with each click animation its PlayInteractableEffects ("effects", as
effects.json's: home_click_effects.py). The removed objects' (export_model.SWAP_REMOVED, event / quest monkeys,
daily chest, gift box) stay out."""
import glob, json, sys
from pathlib import Path
import UnityPy

game,root=sys.argv[1:3];root=Path(root);cab='CAB-613509f63417784aa3960cd4dc66a279'
sys.argv=[sys.argv[0],game,str(root/'models/mainmenu'),'scene','ui_scenes_all_']
import export_model as em
bundle=glob.glob(str(Path(em.AA)/'ui_scenes_all_*.bundle'))[0]
env=UnityPy.load(bundle);em._envs[Path(bundle).name]=env
af=next(o.assets_file for o in env.objects if o.assets_file.name==cab)
em.EVENTS.update(em.event_rules(env))
names=em.monoscript_names()
sys.argv=[sys.argv[0],game,str(root/'effects')]
import export_particles as ep
sys.argv=[sys.argv[0],game,str(root/'models/mainmenu'),'ui_scenes_all_','unused']
import export_animated as aa
import home_click_effects as hce
exported=set()
REMOVED=("DailyChest","GiftBox","EventMonkey","CoopEventMonkey","PatchQuestMonkey","QuestMonkey")
SEASONAL='MainMenuWorld/Seasonal/'
def seasonal_events(tid,path):
    """The settings that show a Seasonal object (None: not one, or never shown)."""
    if not path.startswith(SEASONAL) or any(r in path for r in REMOVED):return None
    ev=em.event_visibility(af,tid)
    return ev if ev and 0 not in ev else None
def default_clip(pptr):
    """The clip of an Animator controller's default state (None: no motion there)."""
    ctrl=em.resolve(af,pptr)
    if ctrl is None or ctrl.type.name!='AnimatorController':return None
    t=ctrl.read_typetree();sm=t['m_Controller']['m_StateMachineArray'][0];sm=sm.get('data',sm)
    st=sm['m_StateConstantArray'][sm['m_DefaultState']];st=st.get('data',st)
    for bt in st['m_BlendTreeConstantArray']:
        bt=bt.get('data',bt)
        for n in bt['m_NodeArray']:
            n=n.get('data',n)
            if 0<=n['m_ClipID']<len(t['m_AnimationClips']):
                return em.resolve(ctrl.assets_file,t['m_AnimationClips'][n['m_ClipID']]).read_typetree()['m_Name']
    return None
idles=[]
def transform(go):return next(af.objects[c['component']['m_PathID']] for c in go['m_Component'] if af.objects[c['component']['m_PathID']].type.name=='Transform')
def info(tid):
    names=[];active=True
    while tid:
        t=af.objects[tid].read_typetree();g=af.objects[t['m_GameObject']['m_PathID']].read_typetree();names.append(g['m_Name']);active &=bool(g['m_IsActive']);tid=t['m_Father']['m_PathID']
    return '/'.join(reversed(names)),active
entries=[]
for obj in af.objects.values():
    if obj.type.name!='MonoBehaviour':continue
    settings=obj.read_typetree()
    if 'triggerAnimationLength' not in settings or not settings.get('m_Enabled',1):continue
    go=af.objects[settings['m_GameObject']['m_PathID']].read_typetree();tr=transform(go);path,active=info(tr.path_id)
    events=None
    if not active:
        events=seasonal_events(tr.path_id,path)
        if events is None:continue
    collider=next((af.objects[c['component']['m_PathID']].read_typetree() for c in go['m_Component'] if af.objects[c['component']['m_PathID']].type.name=='BoxCollider'),None)
    if not collider or not collider['m_Enabled']:continue
    target=tr
    if settings['animator']['m_PathID']:
        a=af.objects[settings['animator']['m_PathID']].read_typetree();target=transform(af.objects[a['m_GameObject']['m_PathID']].read_typetree())
    else:
        # PlayInteractableClip.Start (VERIFIED-DECOMP @0x180be22a0): GetComponent<Animator>().
        a=next((af.objects[c['component']['m_PathID']].read_typetree() for c in go['m_Component']
                if af.objects[c['component']['m_PathID']].type.name=='Animator'),None)
    target_path,_=info(target.path_id)
    clip=em.resolve(af,settings['animationClip']).read_typetree();m=clip['m_MuscleClip']
    entries.append({'path':target_path,'collider_path':path,'center':[collider['m_Center'][a] for a in 'xyz'],
        'size':[abs(collider['m_Size'][a]) for a in 'xyz'],'world':em.world_matrix(af,tr.path_id).T.flatten().tolist(),
        'duration':m['m_StopTime']-m['m_StartTime'],'no_interrupt':bool(settings['noInterrupt']),'clip':clip['m_Name'],
        # No controller: nothing poses the rig until the first click (Start builds the clip's
        # PlayableGraph without playing it; OnInteract @0x180be2040 plays it and it's never
        # stopped), so it rests in its scene pose and holds the clip's end after a click.
        'controller':bool(a and a['m_Controller']['m_PathID'])})
    if events is not None:
        entries[-1]['events']=events
        # Its PlayInteractableEffects (the Ninja's puff, Bomb Shooter's muzzle flashes, firecracker
        # sparks; the Interactive group's: export_home_buttons.py effects.json).
        behaviours=[af.objects[x['component']['m_PathID']] for x in go['m_Component']]
        behaviours=[b.read_typetree() for b in behaviours if b.type.name=='MonoBehaviour']
        fx=[hce.click_effect(env,af,b,tr.path_id,em,aa,ep,exported) for b in behaviours if hce.is_click_effect(b)]
        if fx:entries[-1]['effects']=fx
        target_go=af.objects[target.read_typetree()['m_GameObject']['m_PathID']].read_typetree()
        animator=next((af.objects[c['component']['m_PathID']].read_typetree() for c in target_go['m_Component']
                       if af.objects[c['component']['m_PathID']].type.name=='Animator'),None)
        idle=default_clip(animator['m_Controller']) if animator else None
        if idle and idle!=clip['m_Name']:
            idles.append({'path':target_path,'clip':idle,'events':events})
# Seasonal PlayableAnimatorSimple loops (skinned grass and pine trees: export_home_vegetation.py).
for obj in af.objects.values():
    if obj.type.name!='MonoBehaviour':continue
    settings=obj.read_typetree()
    if 'dontPlayOnInit' not in settings or settings['dontPlayOnInit'] or not settings.get('m_Enabled',1):continue
    go=af.objects[settings['m_GameObject']['m_PathID']].read_typetree();tr=transform(go);path,_=info(tr.path_id)
    events=seasonal_events(tr.path_id,path)
    if events is None or '/Grass' in path or 'PineTree' in path:continue
    clip=em.resolve(af,settings['animationClip'])
    if clip is None:continue
    idles=[i for i in idles if i['path']!=path]
    idles.append({'path':path,'clip':clip.read_typetree()['m_Name'],'events':events})
# (One model per subtree: an idle nested in another one's subtree, e.g. a pop-up's scarf, stays
# part of it, as the base island's.)
idles=[i for i in idles if not any(i['path'].startswith(o['path']+'/') for o in idles)]
idles.sort(key=lambda x:x['path'])
for i,entry in enumerate(idles):
    entry['directory']=f'event_idle_{i}'
entries.sort(key=lambda x:x['collider_path'])
for i,entry in enumerate(entries):
    entry['directory']=f'interact_{i}'
# One load of the scene bundle for all of them.
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model_batch import run as run_models
import shutil
anim_root=root/'models/mainmenu_anim'
# (v 2: folders made before export_model.resolve read the cached scene bundle's .sharedAssets lack
# those renderers: made again.)
def source(e,interact):return {'path':e['path'],'clip':e['clip'],'interact':interact,'v':2}
# The folders are numbered in list order, and a finished folder isn't exported again: once the
# list changed (a new entry before it), interact_4 kept the Easter Boomerang's model where the
# Christmas Bomb Shooter's belongs. Each folder names its source; another one's is exported again.
jobs=[(e,True) for e in entries]+[(e,False) for e in idles]
for e,interact in jobs:
    folder=anim_root/e['directory']
    try:same=json.loads((folder/'source.json').read_text(encoding='utf-8'))==source(e,interact)
    except (OSError,ValueError):same=False
    if not same:shutil.rmtree(folder,ignore_errors=True)
run_models(game,[[str(root/'models/mainmenu_anim'/e['directory']),'ui_scenes_all_',f'scene:{cab}|'+e['path'],
                  {'RRBTD6_ANIM_INTERACT':'1','RRBTD6_ANIM_CLIP':e['clip']}] for e in entries]
           +[[str(root/'models/mainmenu_anim'/e['directory']),'ui_scenes_all_',f'scene:{cab}|'+e['path'],
              {'RRBTD6_ANIM_CLIP':e['clip']}] for e in idles])
for e,interact in jobs:
    folder=anim_root/e['directory']
    if folder.is_dir():(folder/'source.json').write_text(json.dumps(source(e,interact)),encoding='utf-8')
(root/'models/mainmenu_anim/event_manifest.json').write_text(json.dumps(idles,indent=1))
(root/'models/mainmenu_anim/interactions.json').write_text(json.dumps(entries,indent=1))
print('Exported',len(entries),'original home interactions,',len(idles),'Seasonal idle loops')
