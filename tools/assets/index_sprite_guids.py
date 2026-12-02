"""Index original Sprite GUIDs to exact container paths, preserving same-name variants.
Unity GUID text reverses the hexadecimal nibbles of each serialized GUID word.
Reads every bundle holding art (bundle_index.py "@assets": 58.0 moved 2,300 sprites from
asset_references_assets_all to asset_library_assets_all), one at a time.
"""
import json,os,sys
from pathlib import Path
os.environ['OPENBLAS_NUM_THREADS']='1'
import UnityPy
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import bundle_index
game,out=map(Path,sys.argv[1:3]);paths={}
bundles=bundle_index.expand(game,[bundle_index.ASSETS],out.parent)
if not bundles:raise SystemExit('no asset bundles found')
shadowed=0
for bundle in bundles:
    e=UnityPy.load(bundle);found={}
    for path,ref in e.container.items():
        obj=ref.deref() if hasattr(ref,'deref') else ref
        if obj.type.name!='Sprite':continue
        t=obj.read_typetree();key=t.get('m_RenderDataKey')
        if not key:continue
        guid=''.join(f'{key[0]["data["+str(i)+"]"]:08x}'[::-1] for i in range(4))
        if guid in found and found[guid]!=path:raise ValueError(f'Conflicting GUID {guid}: {found[guid]} and {path}')
        found[guid]=path
    # (A GUID in two bundles: the one listed first, the bundle holding the most art, keeps it.)
    for guid,path in found.items():
        if paths.setdefault(guid,path)!=path:shadowed+=1
    del e
if shadowed:print(shadowed,'Sprite GUIDs also in a later bundle under another path (first kept)')
out.parent.mkdir(parents=True,exist_ok=True);out.write_text(json.dumps(paths,indent=1),encoding='utf8')
print(len(paths),'exact Sprite GUID paths from',len(bundles),'bundles')
