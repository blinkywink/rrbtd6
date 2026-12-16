import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

TOOL=Path(__file__).resolve().parents[1]/'mod_model.py'

def module(name):
    spec=importlib.util.spec_from_file_location(name,Path(__file__).resolve().parents[1].joinpath(name+'.py'))
    value=importlib.util.module_from_spec(spec);spec.loader.exec_module(value);return value

model=module('mod_model')
sdk=module('modsdk')

class ModelTests(unittest.TestCase):
    def test_starter_has_native_animated_geometry_and_socket_wired_manifest(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)/'throwbot';model.template(root)
            meta=json.loads((root/'assets/robot/meta.json').read_text())
            self.assertEqual(meta['anims'][1]['name'],'RobotAttack')
            self.assertEqual(meta['mod_socket']['muzzle'],[4,8,6])
            self.assertEqual((root/'assets/robot/anim.bin').stat().st_size,sum(a['frames'] for a in meta['anims'])*meta['vertex_count']*24)
            sdk.Mod.author_directory=root
            mod=sdk.Mod('throwbot','Test');mod.tower('robot').model('robot')
            edit=mod.manifest['content'][1]
            self.assertEqual(edit['op'],'tower_model');self.assertEqual(edit['asset'],'mod:throwbot/robot')
            self.assertEqual(edit['release'],.15)
            with self.assertRaises(ValueError):mod.model('../secret')

    def test_obj_import_handles_uv_seams_triangulation_and_negative_indices(self):
        with tempfile.TemporaryDirectory() as temp:
            path=Path(temp)/'mesh.obj'
            path.write_text('v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nf -4/1 -3/1 -2/1 -1/1\n')
            vertices,indices=model.obj(path)
            self.assertEqual(indices,[0,1,2,0,2,3]);self.assertEqual(len(vertices),4)
            path.write_text('v 0 0 0\nf 0 1 1\n')
            with self.assertRaises(ValueError):model.obj(path)

    def test_bad_pose_or_socket_fails_before_writing_output(self):
        with tempfile.TemporaryDirectory() as temp:
            out=Path(temp)/'output';vertices=[(0,0,0,0,0)]
            for clips,kwargs in [([('Attack',[],60,False)],{}),([('Attack',[[(0,0,0)]],60,False)],{'release':float('nan')})]:
                with self.assertRaises(ValueError):model.bake(out,vertices,[0,0,0],clips,**kwargs)
                self.assertFalse(out.exists())

    def test_obj_mistakes_name_the_file_and_line(self):
        with tempfile.TemporaryDirectory() as temp:
            path=Path(temp)/'mesh.obj'
            for text,line,words in [('v 0 0 0\nv 1 0 zero\n',2,'could not convert'),('v 0 0\n',1,'three numbers'),
                                    ('v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 5\n',4,'vertex 5 is out of bounds (the file has 3 so far)'),
                                    ('v 0 0 0\nv 1 0 0\nf 1 2\n',3,'at least three corners'),
                                    ('v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1/1 2/1 3/1\n',4,'texture coordinate 1 is out of bounds')]:
                path.write_text(text)
                with self.assertRaises(ValueError) as caught:model.obj(path)
                self.assertTrue(str(caught.exception).startswith(f'{path}, line {line}: '),caught.exception)
                self.assertIn(words,str(caught.exception))
            path.write_text('# only points\nv 0 0 0\n')
            with self.assertRaisesRegex(ValueError,'no faces found'):model.obj(path)
            # A comment in another code page (an exporter's object name) is not a reason to fail.
            path.write_bytes(b'# caf\xe9\nv 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 3\n')
            self.assertEqual(model.obj(path)[1],[0,1,2])

    def test_command_line_reports_one_line_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp)/'Mes mod\u00e8les \u65e5\u672c';root.mkdir()
            good=root/'robot.obj';good.write_text('v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 3\n')
            bad=root/'bad.obj';bad.write_text('v 0 0 0\nf 1 1 9\n')
            out=root/'out'
            def run(*args):
                return subprocess.run([sys.executable,'-X','utf8','-I',str(TOOL),*map(str,args)],capture_output=True,text=True,encoding='utf-8')
            for args,words in [(['import',bad,'--out',out],f'mod_model: {bad}, line 2: vertex 9 is out of bounds'),
                               (['import',root/'none.obj','--out',out],f"mod_model: no such file: {root/'none.obj'}"),
                               (['import',good,'--out',out,'--texture',root/'skin.png'],'mod_model: no such file:'),
                               (['import',good,'--out',out,'--attack',bad],'line 2'),
                               (['import',good,'--out',out,'--fps',0],'mod_model: Clips need')]:
                result=run(*args)
                self.assertEqual(result.returncode,1,result.stderr);self.assertIn(words,result.stderr)
                self.assertNotIn('Traceback',result.stderr);self.assertFalse(out.exists())
            result=run('import',good,'--out',out)
            self.assertEqual((result.returncode,result.stderr),(0,''))
            self.assertEqual(json.loads((out/'meta.json').read_text())['vertex_count'],3)

if __name__=='__main__':unittest.main()
