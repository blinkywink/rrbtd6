"""Extract native Home menu hit volumes; proprietary output remains local."""
import glob,json,sys
from pathlib import Path
import UnityPy
game,root=sys.argv[1:3];root=Path(root)
sys.argv=[sys.argv[0],game,str(root/'models/mainmenu'),'scene','ui_scenes_all_']
import export_model as em
bundle=glob.glob(str(Path(em.AA)/'ui_scenes_all_*.bundle'))[0]
env=UnityPy.load(bundle);em._envs[Path(bundle).name]=env
af=next(o.assets_file for o in env.objects if o.assets_file.name=='CAB-613509f63417784aa3960cd4dc66a279')
sys.argv=[sys.argv[0],game,str(root/'effects')]
import export_particles as ep
sys.argv=[sys.argv[0],game,str(root/'models/mainmenu'),'ui_scenes_all_','unused']
import export_animated as aa
import home_click_effects as hce
exported=set()
routes={'PatchQuestMonkey':'quests','GiftBox':'gift','DailyChest':'daily_reward','DigitalContent':'tv','EventMonkey':'events','CoopEventMonkey':'events','QuestMonkey':'events'}
buttons=[]
effects=[]
for obj in af.objects.values():
    if obj.type.name!='MonoBehaviour':continue
    s=obj.read_typetree()
    if not hce.is_click_effect(s):continue
    go=af.objects[s['m_GameObject']['m_PathID']].read_typetree()
    tr=next(af.objects[x['component']['m_PathID']] for x in go['m_Component'] if af.objects[x['component']['m_PathID']].type.name=='Transform')
    tid=tr.path_id;names=[];active=True
    while tid:
        t=af.objects[tid].read_typetree();g=af.objects[t['m_GameObject']['m_PathID']].read_typetree();names.append(g['m_Name']);active &=bool(g['m_IsActive']);tid=t['m_Father']['m_PathID']
    path='/'.join(reversed(names))
    if not active or not path.startswith('MainMenuWorld/Interactive/'):continue
    effects.append(dict(path=path,**hce.click_effect(env,af,s,tr.path_id,em,aa,ep,exported)))
for obj in af.objects.values():
    if obj.type.name!='BoxCollider':continue
    c=obj.read_typetree()
    if not c['m_Enabled']:continue
    go=af.objects[c['m_GameObject']['m_PathID']].read_typetree()
    tr=next(af.objects[x['component']['m_PathID']] for x in go['m_Component'] if af.objects[x['component']['m_PathID']].type.name=='Transform')
    tid=tr.path_id;names=[];active=True
    while tid:
        t=af.objects[tid].read_typetree();g=af.objects[t['m_GameObject']['m_PathID']].read_typetree()
        names.append(g['m_Name']);active &=bool(g['m_IsActive']);tid=t['m_Father']['m_PathID']
    path='/'.join(reversed(names))
    if not active or not path.startswith('MainMenuWorld/Interactive/'):continue
    action=next((routes[n.strip()] for n in names if n.strip() in routes),None)
    if not action:continue
    buttons.append(dict(path=path,action=action,world=em.world_matrix(af,tr.path_id).T.flatten().tolist(),
                        center=[c['m_Center'][a] for a in 'xyz'],size=[c['m_Size'][a] for a in 'xyz']))
out=root/'models/mainmenu_anim/buttons.json';out.write_text(json.dumps(buttons,indent=1))
(root/'models/mainmenu_anim/effects.json').write_text(json.dumps(effects,indent=1))
print('Home effects:',effects)
print('Home button volumes:',[(b['path'],b['action']) for b in buttons])
