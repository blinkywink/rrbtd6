"""UpgradeModel.xpCost (MonkeyButton.CanAcquireUpgrade) and UpgradeModel.icon sprite per upgrade name,
and the upgrade cards that show the ability badge.
Local extracted data only.
Usage: python -I export_upgrade_xp.py EXTRACTED
"""
import json
import re
import sys
from pathlib import Path

root=Path(sys.argv[1])
catalog={**json.loads((root/'catalog_sprites.json').read_text(encoding='utf8')),
         **json.loads((root/'catalog_sprite_paths.json').read_text(encoding='utf8'))}
costs={};icons={};paragon_portraits={}
objs={}
for line in (root/'decoded/named/objects.jsonl').open(encoding='utf8'):
    item=json.loads(line);objs[item['i']]=item
    if item['type']=='TowerModel' and item['f'].get('isParagon'):
        f=item['f']
        # The Paragon TowerModel's portrait (file names can predate the Paragon's current name).
        path=catalog.get(f.get('portrait') or '')
        if isinstance(path,str):paragon_portraits[f['baseId']]=Path(path).stem
        continue
    # (PowerProUpgradeModel: a Pro Power's upgrades, icons under UpgradeIcons/Powers/<Power>/.)
    if item['type'] not in ('UpgradeModel','PowerProUpgradeModel'):continue
    f=item['f']
    if item['type']=='UpgradeModel':costs[f['_name']]=f['xpCost']
    # The icon SpriteReference's GUID -> exported sprite file. Icons sharing a file name across
    # towers were exported with their folder as a prefix ("TackShooter__FasterShootingUpgradeIcon");
    # tier-code icons with the tower's name (Desperado/100UpgradeIcon: Desperado100UpgradeIcon).
    path=catalog.get(f.get('icon') or '')
    if isinstance(path,str):
        stem=Path(path).stem;folder=Path(path).parent.name
        icons[f['_name']]=next((n for n in (f'{folder}__{stem}',f'{folder}{stem}') if (root/'ui/upgrades'/(n+'.png')).exists()),stem)
values={int(k):v for k,v in json.loads((root/'decoded/values.json').read_text(encoding='utf8')).items()}


def deref(v):
    if isinstance(v,dict) and '$ref' in v:
        return objs.get(v['$ref']) or values.get(v['$ref'])
    return v


def items(v):
    c=deref(v)
    if isinstance(c,list):return c
    if isinstance(c,dict) and 'items' in c:return [objs.get(i) if i in objs else values.get(i) for i in c['items'] if i]
    return []


def descendants(model,seen):
    """Model.GetDescendants: its childDependants, recursively."""
    for ch in items(model['f'].get('childDependants')):
        if isinstance(ch,dict) and 'f' in ch and ch['i'] not in seen:
            seen.add(ch['i']);yield ch;yield from descendants(ch,seen)


# UpgradeScreen.PopulatePath gives each card the AbilityModels under the TowerModel it upgrades to
# (that path's tier, the others 0; a Beast Handler's also those under its BeastHandlerLeashModel's
# towerModel and towerModelSecond, from the second card on); PopulateParagon the base TowerModel's.
# UpgradeDetails.SetUpgrade turns abilityObject (AbilityImage) on when one of them isn't
# AbilityModel.IsPassive (activateOnLeak, activateOnPreLeak, activateOnLivesLost or
# activateOnRoundEnd). Listed by TowerModel name ("WizardMonkey-040"; "-000": the Paragon card).
badges=[]
for item in objs.values():
    f=item['f']
    if item['type']!='TowerModel' or not f.get('isTower') or f.get('isParagon') or f.get('isSubTower'):continue
    m=re.fullmatch(r'(.+)-(\d)(\d)(\d)',f.get('_name') or '')
    if not m or sorted(m.groups()[1:])[:2]!=['0','0']:continue
    models=[item]
    if f.get('baseId')=='BeastHandler' and max(m.groups()[1:])>'1':
        leash=next((b for b in items(f.get('behaviors')) if b and b.get('type')=='BeastHandlerLeashModel'),None)
        if leash:models+=[x for x in (deref(leash['f'].get('towerModel')),deref(leash['f'].get('towerModelSecond'))) if x]
    abilities=[d for x in models for d in descendants(x,set()) if d['type']=='AbilityModel']
    if any(not (a['f'].get('activateOnLeak') or a['f'].get('activateOnPreLeak') or a['f'].get('activateOnLivesLost')
                or a['f'].get('activateOnRoundEnd')) for a in abilities):
        badges.append(f['_name'])
(root/'ui/runtime/upgrade_xp.json').write_text(json.dumps(costs,indent=1),encoding='utf8')
(root/'ui/runtime/upgrade_icons.json').write_text(json.dumps(icons,indent=1),encoding='utf8')
(root/'ui/runtime/paragon_portraits.json').write_text(json.dumps(paragon_portraits,indent=1),encoding='utf8')
(root/'ui/runtime/upgrade_abilities.json').write_text(json.dumps(sorted(set(badges)),indent=1),encoding='utf8')
print(len(costs),'upgrade XP costs;',len(icons),'upgrade icons;',len(paragon_portraits),'Paragon portraits;',len(set(badges)),'ability badges')
