"""The Map Editor props' prefabs (local_extracted/map_editor/map_editor.json, export_map_editor.py) as
models: models/map_editor/<name> (model_batch, as the other prefab steps), and the ambient-effect
props (propSetType 3: AmbientFx*, prefabs without a mesh) as effects/<name> (export_particles.py).

    tools/.venv/Scripts/python.exe -I tools/assets/export_map_editor_models.py <game install> [name ...]

With names, only those props (for testing). Proprietary art: local use only.
"""
import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model_batch import run as run_models  # noqa: E402

GAME = sys.argv[1]
only = set(sys.argv[2:])
L = Path("local_extracted")
paths = json.loads((L / "all_container_paths.json").read_text(encoding="utf-8"))
props = json.loads((L / "map_editor" / "map_editor.json").read_text(encoding="utf-8"))["props"]
jobs, effects = [], []
for p in props:
    pf = p.get("prefab")
    if not pf or pf not in paths or (only and p["name"] not in only):
        continue
    if p["propSetType"] == 3:
        # (export_particles.py names the effect after the prefab: FxTumbleweed is AmbientFxTumbleweed.)
        if not (L / "effects" / Path(pf).stem / "effect.json").exists():
            effects.append(pf)
    else:
        jobs.append([str(L / "models" / "map_editor" / p["name"].strip()), paths[pf].rsplit("_", 1)[0], pf])
print(len(jobs), "prop models,", len(effects), "ambient effects", flush=True)
run_models(GAME, jobs)
for i in range(0, len(effects), 40):
    subprocess.run([sys.executable, "tools/assets/export_particles.py", GAME, str(L / "effects"), *effects[i:i + 40]], check=False)
