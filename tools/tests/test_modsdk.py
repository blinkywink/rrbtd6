"""The Python author SDK emits data and optional embedded event source; Python never runs in the client."""
import importlib.util
import json
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("modsdk", ROOT / "tools/modsdk.py")
sdk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sdk)


class ModSdkTests(unittest.TestCase):
    def test_api_version_is_one_the_game_loads(self):
        for good in sdk.API_VERSIONS:
            self.assertEqual(sdk.Mod("ok", "Ok", api_version=good).manifest["api_version"], good)
        # The game refuses these when it loads the manifest; the SDK says so at build time instead.
        for bad in (0, 3, 99, "2", 2.0, True, None):
            with self.assertRaises(ValueError, msg=repr(bad)):
                sdk.Mod("ok", "Ok", api_version=bad)
        # The newest version is the game's own (renderer/src/modding.rs).
        game = (ROOT / "renderer/src/modding.rs").read_text(encoding="utf-8")
        newest = int(re.search(r"pub const API_VERSION\s*:\s*u32\s*=\s*(\d+)", game).group(1))
        self.assertEqual(sdk.API_VERSIONS, tuple(range(1, newest + 1)))

    def test_require_mod_records_a_valid_framework_id(self):
        mod = sdk.Mod("my-addon", "My Addon").require_mod("shared-framework")
        self.assertEqual(mod.manifest["requires"], ["shared-framework"])
        for invalid in ("my-addon", "Shared", "shared-framework"):
            with self.assertRaises(ValueError):
                mod.require_mod(invalid)

    def test_optional_ordering_and_conflicts(self):
        mod = sdk.Mod("my-addon", "My Addon").load_after("optional-mod").conflict_with("alternate")
        self.assertEqual(mod.manifest["load_after"], ["optional-mod"])
        self.assertEqual(mod.manifest["conflicts"], ["alternate"])
        with self.assertRaises(ValueError):
            mod.require_mod("alternate")
        with self.assertRaises(ValueError):
            mod.load_after("my-addon")

    def test_add_tier_emits_an_upgrade_for_an_existing_tower(self):
        mod = sdk.Mod("extra-darts", "Extra Darts")
        mod.existing_tower("DartMonkey").add_tier(
            0, 6, name="Master Spikes", description="Stronger spikes.", cost=4000,
            projectile={"damage": 25},
        )
        edit = mod.manifest["content"][-1]
        self.assertEqual((edit["tower"], edit["path"], edit["tier"]), ("DartMonkey", 0, 6))
        self.assertTrue(edit["create"])
        self.assertEqual(edit["projectile"], {"damage": 25})

    def test_quickstart_builds_with_no_third_party_dependencies(self):
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory) / "mod.json"
            subprocess.run([sys.executable, "-X", "utf8", "-I", str(ROOT / "tools/modsdk.py"), "build",
                            str(ROOT / "website/public/mods/quickstart.py"), "--out", str(destination)], check=True,
                           stdout=subprocess.DEVNULL)
            manifest = json.loads(destination.read_text(encoding="utf-8"))
            self.assertEqual(manifest["api_version"], 1)
            self.assertEqual(manifest["content"][0]["id"], "quickstart-dart")
            self.assertEqual(manifest["content"][1]["path"], "/tower_tiers/quickstart-dart/tiers/000/attacks/0/weapons/0/projectile/damage")
            self.assertNotIn("script", manifest)

    def test_squads_crowds_and_worlds(self):
        mod = sdk.Mod("m", "M", api_version=2)
        size = mod.setting("crowd", "Crowd", default=20, min=1, max=40)
        squad = mod.squad("guard", "DartMonkey", title="Guard", radius=20, share=size, category="military", crosspath=(3, 1, 2),
            roster=[mod.member("SuperMonkey", [0, 1], "100", count_by=2), mod.member("DartMonkey", 12, ["000", "002"], reach=2.0)],
            upgrades=([("More", "Twelve more.", "Sharp Shots")], [], []))
        mod.shop_only([squad], heroes=False).crowd(size, gap=0.03).world(4, lanes=5, gap=11)
        edit, text, shop, crowd, world = mod.manifest["content"]
        self.assertEqual((edit["id"], edit["set"], edit["crosspath"], edit["share"]), ("m-guard", 2, [3, 1, 2], {"$setting": "crowd"}))
        self.assertEqual(edit["roster"][0], {"tower": "SuperMonkey", "count": [0, 1, 1, 1, 1, 1], "tiers": ["100"] * 6, "count_by": 2, "tiers_by": 1})
        self.assertEqual((edit["roster"][1]["tiers"], edit["roster"][1]["reach"]), (["000"] + ["002"] * 5, 2.0))
        self.assertEqual(edit["upgrades"], [["guard11-Sharp Shots"], [], []])
        self.assertEqual(text["entries"], {"guard11-Sharp Shots": "More", "guard11-Sharp Shots Description": "Twelve more.", "m-guard": "Guard"})
        self.assertEqual(shop, {"op": "shop_only", "towers": ["m-guard"], "heroes": False})
        self.assertEqual((crowd["count"], world), ({"$setting": "crowd"}, {"op": "world", "scale": 4, "lanes": 5, "gap": 11}))
        with self.assertRaises(ValueError): mod.member("DartMonkey", [1] * 7)

    def test_settings_upgrade_rules_and_generated_tiers(self):
        mod = sdk.Mod("test", "Test")
        tiers = mod.setting("max_tiers", "Max Tiers", default=15, min=7, max=15, description="Upgrades in all")
        self.assertEqual(tiers, {"$setting": "max_tiers"})
        mod.upgrade_rules(max_paths=3, max_above=3, max_total=tiers, power_pro={"max_total": 9},
                          towers={"BeastHandler": {"max_paths": 2}})
        mod.generate_tiers(max_total=tiers, path_priority={"BombShooter": [2, 1, 0]})
        self.assertEqual(mod.manifest["settings"], {"max_tiers": {"min": 7, "max": 15, "step": 1, "default": 15,
                                                                  "label": "Max Tiers", "description": "Upgrades in all"}})
        self.assertEqual(mod.manifest["content"], [
            {"op": "upgrade_rules", "max_paths": 3, "max_above": 3, "max_total": {"$setting": "max_tiers"},
             "power_pro": {"max_total": 9}, "towers": {"BeastHandler": {"max_paths": 2}}},
            {"op": "generate_tiers", "max_total": {"$setting": "max_tiers"}, "path_priority": {"BombShooter": [2, 1, 0]}}])
        for bad in (lambda: mod.setting("Max", "x", default=1, min=0, max=2),
                    lambda: mod.setting("off_step", "x", default=1, min=0, max=4, step=2),
                    lambda: mod.setting("starting_cash", "x", default=1, min=0, max=2),
                    lambda: mod.upgrade_rules(max_paths=2),
                    lambda: sdk.Mod("b", "B").upgrade_rules(max_paths=4),
                    lambda: sdk.Mod("b", "B").upgrade_rules(towers={"DartMonkey": {"paths": 3}}),
                    lambda: mod.generate_tiers(path_priority={"default": [0, 1, 1]})):
            with self.assertRaises(ValueError):
                bad()

    def test_the_docs_settings_sample_builds_the_manifest_the_engine_test_parses(self):
        # The Python SDK page's sample (website/build_docs.py); renderer/src/modding.rs parses the same file.
        source = (ROOT / "website/build_docs.py").read_text(encoding="utf-8")
        start = source.index('mod = Mod("open-paths"')
        end = source.index("mod.generate_tiers(max_total=cap)", start) + len("mod.generate_tiers(max_total=cap)")
        scope = {"Mod": sdk.Mod}
        exec(source[start:end], scope)
        expected = json.loads((ROOT / "tools/tests/data/open_paths_mod.json").read_text(encoding="utf-8"))
        self.assertEqual(scope["mod"].manifest, expected)

    def test_reusable_projectile_templates_emit_native_copy_and_patch_operations(self):
        mod = sdk.Mod("test", "Test")
        bomb = mod.projectile("big-bomb", base_tower="BombShooter", damage=10)
        tower = mod.tower("dart")
        tower.projectile(bomb, pierce=30)
        edits = mod.manifest["content"]
        self.assertEqual(edits[1]["op"], "copy")
        self.assertIn("/BombShooter/", edits[1]["from"])
        self.assertTrue(edits[2]["path"].endswith("/projectile/damage"))
        self.assertEqual(edits[3]["value"], 30)

    def test_upgrade_helper_targets_a_real_upgrade_and_rejects_unsupported_paths(self):
        mod=sdk.Mod("test","Test")
        tower=mod.tower("dart")
        tower.upgrade(0,1,cost=150,stats={"range":40},weapon={"rate":.5},projectile={"damage":5})
        edit=mod.manifest["content"][1]
        self.assertEqual(edit["op"],"upgrade_patch");self.assertEqual(edit["tier"],1)
        self.assertEqual(edit["projectile"]["damage"],5)
        tower.upgrade(1,2,projectile=mod.projectile("bomb",base_tower="BombShooter",damage=10))
        self.assertIn("BombShooter",mod.manifest["content"][-1]["projectile_from"])
        self.assertEqual(mod.manifest["content"][-1]["projectile"]["damage"],10)
        with self.assertRaises(ValueError):tower.upgrade(3,1)
        with self.assertRaises(ValueError):tower.upgrade(1,10)
        tower.crosspath(high=2,states={"550":"500"})
        self.assertEqual(mod.manifest["content"][-1],{"op":"crosspath","tower":tower.id,"high":2,"states":{"550":"500"}})
        hero=mod.tower("quincy2",base="Quincy")
        hero.hero_level(10,xp=4000,stats={"range":60}).xp_scale(1.5)
        hero.edit_ability("Rapid Shot",cooldown=30.0).remove_ability("Storm of Arrows",tier=15)
        hero.edit_ability("Volley",tier=12,copy_from="/tower_tiers/Quincy/tiers/1000/abilities/1",custom_tag="volley")
        edits=mod.manifest["content"][-5:]
        self.assertEqual((edits[0]["op"],edits[0]["path"],edits[0]["tier"],edits[0]["xp"]),("upgrade_patch",0,10,4000))
        self.assertEqual(edits[1]["path"],"/tower_tiers/"+hero.id+"/hero/xp_scale")
        self.assertEqual((edits[2]["op"],edits[2]["tier"],edits[2]["patch"]),("ability",0,{"cooldown":30.0}))
        self.assertEqual((edits[3]["name"],edits[3]["remove"],edits[3]["tier"]),("Storm of Arrows",True,15))
        self.assertEqual((edits[4]["from"],edits[4]["patch"]),("/tower_tiers/Quincy/tiers/1000/abilities/1",{"custom_tag":"volley"}))

    def test_existing_towers_shop_and_embedded_scripts(self):
        mod=sdk.Mod("test","Test")
        mod.existing_tower("DartMonkey").shop(after="SniperMonkey",category="military")
        mod.script("mechanics",source="fn on_round_end(ctx) { [] }")
        edits=mod.manifest["content"]
        self.assertEqual(edits[0],dict(op="shop",tower="DartMonkey",after="SniperMonkey",category=2))
        self.assertEqual(edits[1]["op"],"script")
        self.assertEqual(edits[1]["tick_interval"],60)
        with self.assertRaises(ValueError):mod.existing_tower("DartMonkey").shop(before="A",after="B")
        with self.assertRaises(ValueError):mod.script("bad",source="",tick_interval=0)

    def test_downloadable_quickstart_builds(self):
        with tempfile.TemporaryDirectory() as directory:
            destination=Path(directory)/"mod.json"
            subprocess.run([sys.executable,"-X","utf8","-I",str(ROOT/"website/public/mods/modsdk.py"),"build",
                            str(ROOT/"website/public/mods/quickstart.py"),"--out",str(destination)],check=True,stdout=subprocess.DEVNULL)
            manifest=json.loads(destination.read_text(encoding="utf-8"))
            self.assertEqual(manifest["id"],"quickstart")
            self.assertTrue(manifest["content"])

    def test_a_mod_is_under_10_mib_in_all(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory) / "big"
            (folder / "assets/scripts").mkdir(parents=True)
            sdk.Mod.author_directory = folder
            mod = sdk.Mod("big", "Big")
            out = folder / "mod.json"
            size = len((json.dumps(mod.manifest, indent=2, ensure_ascii=False, allow_nan=False) + "\n").encode())
            (folder / "build").mkdir()
            (folder / "build/junk.bin").write_bytes(bytes(sdk.MAX_MOD_BYTES))  # not shipped: not counted
            blob = folder / "assets/scripts/a.wasm"
            blob.write_bytes(bytes(sdk.MAX_MOD_BYTES - 1 - size))  # just under
            mod.write(out)
            blob.write_bytes(bytes(sdk.MAX_MOD_BYTES - size))  # reaches the limit
            with self.assertRaisesRegex(ValueError, "at most 10 MiB in all"):
                mod.write(out)

    def test_wasm_script_with_a_presentation_module(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory) / "walk"
            folder.mkdir()
            (folder / "sim.wasm").write_bytes(b"\0asm\1\0\0\0")
            (folder / "present.wasm").write_bytes(b"\0asm\1\0\0\0")
            sdk.Mod.author_directory = folder
            mod = sdk.Mod("walk", "Walk", api_version=2)
            mod.wasm_script("walk", file="sim.wasm", present="present.wasm")
            edit = mod.manifest["content"][0]
            self.assertEqual(edit["module"], "assets/scripts/walk.wasm")
            self.assertEqual(edit["present"]["module"], "assets/scripts/walk.present.wasm")
            self.assertEqual(len(edit["present"]["digest"]), 64)
            self.assertTrue((folder / "assets/scripts/walk.present.wasm").is_file())
            with self.assertRaisesRegex(ValueError, "Not a Wasm presentation module"):
                (folder / "bad.wasm").write_bytes(b"nope")
                sdk.Mod("walk", "Walk", api_version=2).wasm_script("w", file="sim.wasm", present="bad.wasm")
            with self.assertRaisesRegex(ValueError, "api_version=2"):
                sdk.Mod("walk", "Walk").wasm_script("w", file="sim.wasm", present="present.wasm")
            # Rhai source works too (a .rhai file defining on_frame).
            (folder / "p.rhai").write_text("fn on_frame(dt) { overlay_text(8, 8, \"hi\", 0xffffff, 16); }")
            mod = sdk.Mod("walk", "Walk", api_version=2)
            mod.wasm_script("walk", file="sim.wasm", present="p.rhai")
            self.assertEqual(mod.manifest["content"][0]["present"]["module"], "assets/scripts/walk.present.rhai")
            self.assertTrue((folder / "assets/scripts/walk.present.rhai").is_file())
            (folder / "q.rhai").write_text("fn other() { }")
            with self.assertRaisesRegex(ValueError, "Rhai presentation module"):
                sdk.Mod("walk", "Walk", api_version=2).wasm_script("w", file="sim.wasm", present="q.rhai")

    def test_rhai_script_with_a_presentation_module(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory) / "walk"
            folder.mkdir()
            (folder / "p.rhai").write_text("fn on_frame(dt) { overlay_text(8, 8, \"hi\", 0xffffff, 16); }")
            sdk.Mod.author_directory = folder
            mod = sdk.Mod("walk", "Walk", api_version=2)
            mod.script("walk", "fn on_tick(ctx) { publish(blob()); [] }", present="p.rhai")
            edit = mod.manifest["content"][0]
            self.assertEqual((edit["op"], edit["present"]["module"]), ("script", "assets/scripts/walk.present.rhai"))
            self.assertNotIn("module", edit)
            self.assertTrue((folder / "assets/scripts/walk.present.rhai").is_file())
            with self.assertRaisesRegex(ValueError, "api_version=2"):
                sdk.Mod("walk", "Walk").script("w", "fn on_tick(ctx) { [] }", present="p.rhai")

    def test_authoring_errors_do_not_overwrite_existing_manifest(self):
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory) / "mod.json"
            destination.write_text("original")
            mod = sdk.Mod("test", "Test")
            mod.set("/start/cash", float("nan"))
            with self.assertRaises(ValueError):
                mod.write(destination)
            self.assertEqual(destination.read_text(), "original")
            with self.assertRaises(ValueError):
                sdk.Mod("../escape", "Bad")

    def test_sprite_tint_example_ships_its_shader(self):
        with tempfile.TemporaryDirectory() as directory:
            destination = Path(directory) / "sprite-tint" / "mod.json"
            subprocess.run([sys.executable, "-X", "utf8", "-I", str(ROOT / "tools/modsdk.py"), "build",
                            str(ROOT / "tools/mod_examples/sprite-tint/mod.py"), "--out", str(destination)], check=True,
                           stdout=subprocess.DEVNULL)
            manifest = json.loads(destination.read_text(encoding="utf-8"))
            self.assertEqual(manifest["api_version"], 2)
            self.assertEqual(manifest["shaders"]["targets"], {"sprites": {"fragment": "shaders/tint.glsl"}})
            self.assertEqual((destination.parent / "assets/shaders/tint.glsl").read_bytes(),
                             (ROOT / "tools/mod_examples/sprite-tint/assets/shaders/tint.glsl").read_bytes())

    def test_shader_hook_rules(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory) / "glow"
            (folder / "assets/shaders").mkdir(parents=True)
            (folder / "assets/shaders/a.glsl").write_text("vec4 rtd6_fragment(vec4 stock) { return stock; }\n")
            sdk.Mod.author_directory = folder
            try:
                with self.assertRaisesRegex(ValueError, "api_version=2"):
                    sdk.Mod("glow", "Glow").shader_hook("sprites", "shaders/a.glsl")
                mod = sdk.Mod("glow", "Glow", api_version=2)
                with self.assertRaisesRegex(ValueError, "target"):
                    mod.shader_hook("hud", "shaders/a.glsl")
                with self.assertRaises(TypeError):  # vertex hooks were removed
                    mod.shader_hook("sprites", "shaders/a.glsl", vertex="shaders/a.glsl")
                with self.assertRaisesRegex(ValueError, "Missing"):
                    mod.shader_hook("map", "shaders/b.glsl")
                (folder / "assets/shaders/big.glsl").write_bytes(b"x" * (16 * 1024 + 1))
                with self.assertRaisesRegex(ValueError, "16 KiB"):
                    mod.shader_hook("map", "shaders/big.glsl")
                mod.shader_hook("sprites", "shaders/a.glsl")
                with self.assertRaisesRegex(ValueError, "already"):
                    mod.shader_hook("sprites", "shaders/a.glsl")
                self.assertEqual(mod.manifest["shaders"], {"targets": {"sprites": {"fragment": "shaders/a.glsl"}}})
            finally:
                sdk.Mod.author_directory = Path(".")

    def test_status_glow_example_declares_data_and_uniforms(self):
        # Builds a copy of the example, with stand-in Wasm modules where its two built ones go: this checks
        # what mod.py declares, and must pass where the example's Rust has not been built (the release run).
        example = ROOT / "tools/mod_examples/status-glow"
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "source" / "status-glow"
            shutil.copytree(example / "assets", source / "assets", ignore=shutil.ignore_patterns("scripts"))
            shutil.copy(example / "mod.py", source / "mod.py")
            built = source / "target/wasm32-unknown-unknown/release"
            built.mkdir(parents=True)
            for name in ("status_glow_sim.wasm", "status_glow_present.wasm"):
                (built / name).write_bytes(b"\0asm\1\0\0\0")
            destination = Path(directory) / "out" / "status-glow" / "mod.json"
            subprocess.run([sys.executable, "-X", "utf8", "-I", str(ROOT / "tools/modsdk.py"), "build",
                            str(source / "mod.py"), "--out", str(destination)], check=True,
                           stdout=subprocess.DEVNULL)
            m = json.loads(destination.read_text(encoding="utf-8"))
            self.assertEqual(m["shaders"]["data"], [{"name": "glow", "size": [256, 1]}])
            self.assertEqual(m["shaders"]["uniforms"], ["Glow"])
            self.assertTrue((destination.parent / "assets/shaders/glow.glsl").is_file())

    def test_input_claims(self):
        mod = sdk.Mod("keys", "Keys", api_version=2)
        mod.input(claim_keys=["B", "Num5"], claim_mouse=["right"], mouse_move=True)
        self.assertEqual(mod.manifest["input"], {"claim_keys": ["B", "Num5"], "claim_mouse": ["right"], "mouse_move": True})
        mod.input()
        self.assertEqual(mod.manifest["input"], {})
        for kwargs, error in [(dict(claim_keys=["Escape"]), "can't be claimed"), (dict(claim_keys=["b"]), "Unknown key"),
                              (dict(claim_mouse=["left"]), "right or middle"), (dict(claim_keys=["B", "B"]), "each once")]:
            with self.assertRaisesRegex(ValueError, error):
                mod.input(**kwargs)
        with self.assertRaisesRegex(ValueError, "api_version=2"):
            sdk.Mod("old", "Old").input(claim_keys=["B"])

    def test_shader_data_limits(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory) / "glow"
            (folder / "assets/shaders").mkdir(parents=True)
            (folder / "assets/shaders/a.glsl").write_text("vec4 rtd6_fragment(vec4 stock) { return stock; }\n")
            sdk.Mod.author_directory = folder
            try:
                mod = sdk.Mod("glow", "Glow", api_version=2)
                with self.assertRaisesRegex(ValueError, "shader_hook first"):
                    mod.shader_data("a", 4)
                mod.shader_hook("sprites", "shaders/a.glsl")
                mod.shader_data("a", 64, 32).shader_data("b", 64, 32)
                with self.assertRaisesRegex(ValueError, "4096 texels"):
                    mod.shader_data("c", 1)
                with self.assertRaisesRegex(ValueError, "1 to 1024"):
                    mod.shader_data("d", 2048)
                for k in range(8):
                    mod.shader_uniform(f"U{k}")
                with self.assertRaisesRegex(ValueError, "At most 8"):
                    mod.shader_uniform("U8")
            finally:
                sdk.Mod.author_directory = Path(".")

    def test_map_helper_emits_the_map_op_and_needs_the_baked_model_and_preview(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory) / "arenas"
            (folder / "assets/pit").mkdir(parents=True)
            (folder / "assets/pit/meta.json").write_text("{}", encoding="utf-8")
            sdk.Mod.author_directory = folder
            try:
                mod = sdk.Mod("arenas", "Arenas")
                with self.assertRaisesRegex(ValueError, "preview.png"):
                    mod.map("pit", "Pit", 1, "pit", {"path": []})
                (folder / "assets/pit/preview.png").write_bytes(b"x")
                mod.map("pit", "Pit", 1, "pit", {"path": []})
                self.assertEqual(mod.manifest["content"][-1], {"op": "map", "id": "arenas-pit", "definition": {
                    "name": "Pit", "difficulty": 1, "model": "mod:arenas/pit", "data": {"path": []}}})
                with self.assertRaisesRegex(ValueError, "letters"):
                    mod.map("bad id", "Pit", 1, "pit", {})
            finally:
                sdk.Mod.author_directory = Path(".")

class CommandLineTests(unittest.TestCase):
    """`python tools/modsdk.py build ...` as a mod author runs it: plain errors, not tracebacks."""

    def build(self, folder, source, *extra, python_flags=("-X", "utf8", "-I"), env=None):
        script = Path(folder) / "mod.py"
        if source is not None:
            script.write_text(source, encoding="utf-8")
        return subprocess.run([sys.executable, *python_flags, str(ROOT / "tools/modsdk.py"), "build", str(script), *extra],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", env=env)

    def test_a_missing_script_is_a_usage_error(self):
        with tempfile.TemporaryDirectory() as folder:
            result = self.build(folder, None)
            self.assertEqual(result.returncode, 2)
            self.assertIn("no such mod script", result.stderr)
            self.assertNotIn("Traceback", result.stderr)

    def test_a_wasm_module_that_is_not_built_yet_says_so_with_the_script_line(self):
        with tempfile.TemporaryDirectory() as folder:
            source = 'mod = Mod("ricochet", "Ricochet", api_version=2)\n\nmod.wasm_script("ricochet", file="target/ricochet.wasm")\n'
            result = self.build(folder, source)
            self.assertEqual(result.returncode, 1)
            self.assertNotIn("Traceback", result.stderr)
            self.assertIn("mod.py, line 3: can't find", result.stderr)
            self.assertIn("ricochet.wasm", result.stderr)
            self.assertIn("cargo build --release --target wasm32-unknown-unknown", result.stderr)
            self.assertFalse((Path(folder) / "mod.json").exists())
            self.assertEqual(result.stdout, "")

    def test_an_sdk_validation_error_is_one_line_and_keeps_an_existing_manifest(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "mod.json").write_text("original", encoding="utf-8")
            result = self.build(folder, 'mod = Mod("test", "Test")\nmod.script("s", "fn on_tick(ctx) { [] }", tick_interval=0)\n')
            self.assertEqual(result.returncode, 1)
            self.assertNotIn("Traceback", result.stderr)
            self.assertIn("mod.py, line 2: tick_interval must be", result.stderr)
            self.assertEqual((Path(folder) / "mod.json").read_text(encoding="utf-8"), "original")
            # An error found while writing (no script line to point at) is still one line.
            result = self.build(folder, 'mod = Mod("test", "Test")\nmod.set("/start/cash", float("nan"))\n')
            self.assertEqual(result.returncode, 1)
            self.assertNotIn("Traceback", result.stderr)
            self.assertTrue(result.stderr.startswith("modsdk: "), result.stderr)
            self.assertEqual((Path(folder) / "mod.json").read_text(encoding="utf-8"), "original")

    def test_traceback_flag_and_script_bugs_keep_python_details(self):
        with tempfile.TemporaryDirectory() as folder:
            result = self.build(folder, 'mod = Mod("bad id", "Test")\n', "--traceback")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Traceback", result.stderr)
            # A bug in the author's own Python is not an SDK message: Python reports it.
            result = self.build(folder, 'mod = Mod("test", "Test")\nundefined_name\n')
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("NameError", result.stderr)

    def test_a_folder_with_spaces_and_non_ascii_letters_builds_even_on_an_ascii_console(self):
        with tempfile.TemporaryDirectory() as parent:
            folder = Path(parent) / "Jos\u00e9 \u00c5ngstr\u00f6m mods"
            folder.mkdir()
            result = self.build(folder, 'mod = Mod("test", "Test")\nmod.set("/start/cash", 900)\n')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads((folder / "mod.json").read_text(encoding="utf-8"))["id"], "test")
            # A console that cannot show the folder name (as a Windows code page can't for some
            # user names): the path is printed with escapes instead of failing after the write.
            (folder / "mod.json").unlink()
            import os
            env = dict(os.environ, PYTHONIOENCODING="ascii", PYTHONUTF8="0")
            result = self.build(folder, None, python_flags=(), env=env)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("mod.json", result.stdout)
            self.assertTrue((folder / "mod.json").is_file())


if __name__ == "__main__":
    unittest.main()
