# Tower Fusion

A **Fuse** button at the bottom left (or the key left of `1`): click the tower to keep, then the one
it absorbs. They lift off, spin together, flash and slam down as one tower with one attack. Every
upgrade the absorbed tower had changes that attack. A fused tower can absorb more, or be absorbed.

- Hover the second tower first: a panel says what the merge gives.
- Right click, Escape or the button again puts it away. 30 seconds between fusions, for each player.
- Any two towers, heroes and fused towers too, but not two heroes. There is no balance cap. Past 120
  shots a second a tower fires fewer, stronger shots, which only saves frames.
- From round 31 on, extra bloons come for every fusion made so far. Without fusions, none do.

| File | What it is |
| --- | --- |
| `fusions.json` | The hand-made fusions, one to a line: a name and what it adds. Change these. |
| `fusion.rhai` | The button, the two picks, the wait, the harder rounds. |
| `mod.py` | Puts the two into `out/mod.json`. |

How the game merges upgrades it has no line for, and every field of a line: `mods/README.md`,
"Tower fusion". Build (no Rust needed): `sh tools/mod_examples/build_all.sh fusion`, or in PowerShell
`powershell -ExecutionPolicy Bypass -File tools\mod_examples\build_all.ps1 fusion`. Then copy this
folder into the Mods folder (Mods > Open Mods Folder), press Reload Mods and switch it on.

Which of the game's upgrades are handled, partly and not, on your own data (PowerShell):

```powershell
$env:RRBTD6_FUSION_REPORT="$PWD\fusion.md"; cargo test -p btd6-game fusion_report
```
