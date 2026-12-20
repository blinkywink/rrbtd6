"""Bake original continuous home-world idle clips in scene coordinates; local assets only."""
import json
from pathlib import Path
import sys

game, root = sys.argv[1:3]
root = Path(root)
cab = 'CAB-613509f63417784aa3960cd4dc66a279'
entries = [
    ('dart', 'MainMenuWorld/Interactive/FountainAnimation/DartMonkeyPopUp/LOD_1', 'DartMonkeyPopupIdle'),
    ('coop', 'MainMenuWorld/Interactive/QuestMonkey/CoopEventMonkey/LOD_1', 'CoopMonkey@EventIdle'),
    ('patch', 'MainMenuWorld/Interactive/PatchQuestMonkeyGroup/PatchQuestMonkey/Container/PatchMonkey', 'Idle'),
    ('event_idle', 'MainMenuWorld/Interactive/QuestMonkey/EventMonkey/LOD_1', 'EventOffIdle'),
    ('ninja_idle', 'MainMenuWorld/Interactive/NinjaMonkeyPopUp/LOD_1', 'NinjaMonkeyPopUpIdle'),
    ('bomb_idle', 'MainMenuWorld/Interactive/BombShooterPopUp/LOD_1', 'Idle'),
    ('boomerang_idle', 'MainMenuWorld/Town/PalmTree (2)/LOD_1/PalmTree_Base_JNT/PalmTree_Trunk_JNT/PalmTree_TrunkMid_JNT/PalmTree_TrunkTop_JNT/BoomerangPopUp/LOD_1', 'Idle'),
]
# One load of the scene bundle for all of them. Exports keep the source loop flag: short
# non-looping idle clips hold their final pose, never the exported skin bind pose.
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model_batch import run as run_models
run_models(game,[[str(root/'models/mainmenu_anim'/key),'ui_scenes_all_',f'scene:{cab}|{path}',{'RRBTD6_ANIM_CLIP':clip}] for key,path,clip in entries])
manifest = [{'directory':key,'path':path,'clip':clip} for key,path,clip in entries]
(root/'models/mainmenu_anim/manifest.json').write_text(json.dumps(manifest,indent=1))

# The windmills are driven by a script, not an Animator clip: their source axis, speed and
# parent/rest transforms.
import glob
import UnityPy
sys.argv = [sys.argv[0],game,str(root/'models/mainmenu'),'scene','ui_scenes_all_']
import export_model as em
bundle = glob.glob(str(Path(em.AA)/'ui_scenes_all_*.bundle'))[0]
env = UnityPy.load(bundle)
em._envs[Path(bundle).name] = env
af = next(o.assets_file for o in env.objects if o.assets_file.name == cab)
def scene_path(tid):
    names=[]
    while tid:
        t=af.objects[tid].read_typetree()
        names.append(af.objects[t['m_GameObject']['m_PathID']].read_typetree()['m_Name'])
        tid=t['m_Father']['m_PathID']
    return '/'.join(reversed(names))
em.EVENTS.update(em.event_rules(env))
def active(tid):
    while tid:
        t=af.objects[tid].read_typetree()
        if not af.objects[t['m_GameObject']['m_PathID']].read_typetree()['m_IsActive']:return False
        tid=t['m_Father']['m_PathID']
    return True
# Every CustomRotationSimple that shows: the windmill's sails, the Map Decorations windmills'
# (Easter, Halloween, Christmas) and the Christmas windmill's peppermint. CustomRotationSimple.Update
# (VERIFIED-DECOMP @0x18051cab0) turns its own transform (`target` is unused there): localRotation =
# AngleAxis(angle + startingAngle, rotationAxis), angle += speed * deltaTime * 360; Start
# (@0x18051ca00): startingAngle = Random.Range(min, maxStartingOffset).
rotations=[]
for obj in af.objects.values():
    if obj.type.name!='MonoBehaviour':continue
    settings=obj.read_typetree()
    if 'rotationAxis' not in settings or not settings.get('m_Enabled',1) or not settings['isEnabled']:continue
    go=af.objects[settings['m_GameObject']['m_PathID']].read_typetree()
    transform=next(af.objects[c['component']['m_PathID']] for c in go['m_Component'] if af.objects[c['component']['m_PathID']].type.name=='Transform')
    path=scene_path(transform.path_id)
    if not path.startswith('MainMenuWorld/'):continue
    if not active(transform.path_id):
        ev=em.event_visibility(af,transform.path_id) if path.startswith('MainMenuWorld/Seasonal/') else None
        if not ev or 0 in ev:continue
    assert settings['useLocalCoordinates'],path
    t=transform.read_typetree()
    rotations.append({'path':path,'speed':settings['speed'],'axis':[settings['rotationAxis'][a] for a in 'xyz'],
          'offset':sorted([settings['minStartingOffset'],settings['maxStartingOffset']]),
          'position':[t['m_LocalPosition'][a] for a in 'xyz'],'scale':[t['m_LocalScale'][a] for a in 'xyz'],
          'parent':em.world_matrix(af,t['m_Father']['m_PathID']).T.flatten().tolist(),
          'rest':em.world_matrix(af,transform.path_id).T.flatten().tolist()})
rotations.sort(key=lambda r:r['path'])
(root/'models/mainmenu_anim/rotations.json').write_text(json.dumps(rotations,indent=1))

# The Town Hall clock hands follow the computer's clock (ClockTimeAnimator).
from export_home_clock import export_clock
export_clock(af,em,scene_path,root)

# Clouds are rigid meshes with PlayableAnimatorSimple curves. Keep the original
# cubic channels instead of baking long loops into thousands of vertex frames.
sys.argv=[sys.argv[0],game,str(root/'ui/runtime')]
from export_ui_runtime import curves
import zlib
rigid=[]
# The Sun Temple's head turn: its Animator's controller's default state (BgTempleHeadTurn, a 12 s
# loop at state speed 1; Animator update mode Normal). Its SwapEventTexture only swaps materials, so it
# turns under every Map Decorations setting.
def default_state(animator):
    ctrl=em.resolve(af,animator['m_Controller']);t=ctrl.read_typetree()
    sm=t['m_Controller']['m_StateMachineArray'][0];sm=sm.get('data',sm)
    st=sm['m_StateConstantArray'][sm['m_DefaultState']];st=st.get('data',st)
    for bt in st['m_BlendTreeConstantArray']:
        bt=bt.get('data',bt)
        for n in bt['m_NodeArray']:
            n=n.get('data',n)
            if 0<=n['m_ClipID']<len(t['m_AnimationClips']):
                return em.resolve(ctrl.assets_file,t['m_AnimationClips'][n['m_ClipID']]).read_typetree(),st['m_Speed']
    raise ValueError('no default clip')
for path in ('MainMenuWorld/Sky/CloudsForeground','MainMenuWorld/Sky/CloudsMidground','MainMenuWorld/Background/Temple'):
    tr=next(o for o in af.objects.values() if o.type.name=='Transform' and scene_path(o.path_id)==path)
    nodes=[];stack=[(tr.path_id,None)];hashes={}
    while stack:
        tid,parent=stack.pop();t=af.objects[tid].read_typetree();p=scene_path(tid)
        index=len(nodes);hashes[zlib.crc32(p[len(path):].lstrip('/').encode())]=index
        nodes.append({'path':p,'parent':parent,'position':[t['m_LocalPosition'][a] for a in 'xyz'],
                      'rotation':[t['m_LocalRotation'][a] for a in 'xyzw'],'scale':[t['m_LocalScale'][a] for a in 'xyz'],
                      'rest':em.world_matrix(af,tid).T.flatten().tolist(),'channels':[]})
        stack.extend((child['m_PathID'],index) for child in reversed(t['m_Children']))
    t=tr.read_typetree();go=af.objects[t['m_GameObject']['m_PathID']].read_typetree()
    settings=next((af.objects[c['component']['m_PathID']].read_typetree() for c in go['m_Component']
                  if af.objects[c['component']['m_PathID']].type.name=='MonoBehaviour'
                  and 'dontPlayOnInit' in af.objects[c['component']['m_PathID']].read_typetree()),None)
    if settings is None:
        animator=next(af.objects[c['component']['m_PathID']].read_typetree() for c in go['m_Component']
                      if af.objects[c['component']['m_PathID']].type.name=='Animator')
        assert animator['m_Enabled'] and animator['m_UpdateMode']==0
        clip,speed=default_state(animator)
    else:
        assert not settings['dontPlayOnInit'] and not settings['randomizeSpeed'] and not settings['randomStartTime']
        clip=em.resolve(af,settings['animationClip']).read_typetree();speed=settings['playbackSpeed']
    channels=curves(clip);index=0
    for binding in clip['m_ClipBindingConstant']['genericBindings']:
        count={1:3,2:4,3:3,4:3}.get(binding['attribute'],1) if binding['typeID']==4 else 1
        if binding['typeID']==4 and binding['path'] in hashes:
            nodes[hashes[binding['path']]]['channels'].append({'attribute':binding['attribute'],'curves':channels[index:index+count]})
        index+=count
    muscle=clip['m_MuscleClip']
    rigid.append({'nodes':nodes,'parent':em.world_matrix(af,t['m_Father']['m_PathID']).T.flatten().tolist(),
                  'start':muscle['m_StartTime'],'stop':muscle['m_StopTime'],'looped':bool(muscle['m_LoopTime']),
                  'speed':speed})
(root/'models/mainmenu_anim/rigid_clips.json').write_text(json.dumps(rigid,allow_nan=False))
