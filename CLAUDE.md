# RustTD6: instructions for Claude sessions

Read `docs/dev/HANDOFF.md` first (short: status, priorities, owner rules, a map of where research
lives). Read other docs only for the section your task needs: `grep -rn "<term>" docs/dev` first,
then open that part with a line range. Don't read whole large files (`docs/dev/history/*`,
`research/heroes.md`, `OFFICIAL_MODS.md`, `BTD6_58_IMPACT.md`, decompiles) end to end.

## Usage budget: completed, verified work per unit of weekly usage

- **One main agent.** Use a subagent only when its separate context really pays off (a wide
  search whose file dumps you don't need, a self-contained job you can brief in a paragraph).
  At most **one** subagent at a time. Subagents never start other agents. Don't replace a finished
  subagent with a new one automatically; don't give two agents overlapping work.
- **No reprompt loops.** No hourly/recurring crons or Stop hooks that keep a session working
  unattended unless the owner asks for one for a specific job. Finish the task, report, stop.
- **Pick the cheapest model that will do it right** (agent definitions in `.claude/agents/`):
  - `scout` (Haiku): find files, search docs/decompiles, extract the relevant research, summarise
    logs, simple mechanical edits.
  - `implementer` (Sonnet): routine code, UI work, ordinary bugs, tests, extraction changes, doc
    restructuring, moderate investigations.
  - `sim-researcher` (Opus): hard reverse engineering, subtle sim mismatches, determinism,
    architecture, difficult debugging.
  Escalate when the cheaper model struggles; don't retry a hard task on a weak model. Don't spawn
  any agent for something a couple of direct tool calls do. The main agent reviews consequential
  subagent changes and owns architectural consistency.
- **Brief subagents narrowly:** goal, the exact files/sections/decompile paths, what's already ruled
  out, done-criteria. Ask for <= 200 words back: changed files, verification run, blockers.
- **Keep tool output small:** targeted reads (line ranges), `grep -n`/`head`, `| tail` on builds.
  Unit tests: `sh tools/check.sh` (one line per test file, failure tails only; `--rust` adds
  cargo tests, `--only <name>`). Recordings: `sh tools/rec/compare.sh <sets>` (prints one summary
  line per set; per-set counts persist in `website/regression_last.txt`); `--brief` lists only the
  differing names; for a before/after check save the "before" output and run the "after" with
  `RRBTD6_BASELINE=<before file>`, which prints only "newly differ" / "newly match". Never paste
  full logs.
- **Effort:** the agents set their own (`scout` low, `implementer` medium, `sim-researcher`
  default). For routine main-session work (docs, UI tweaks, publishing) a lower effort in the app's
  model picker is enough; keep high effort for sim/RE work.
- **Use existing research before investigating:** HANDOFF's map, `docs/dev/research/`,
  `docs/dev/history/sim-fixes-done.md` (grep the P-NAME / method / address), `research/dumps/decomp/`.
- **Write findings down once:** a one-line status in HANDOFF, details in the topic file. Checkpoint
  small so a compaction doesn't lose work and the next session doesn't rediscover it.
- Verification stays as strict as before (regression must not drop, decomp-backed rules, tests
  before commits). Run the expensive parts (full regression, clean setup benches, recordings)
  only when the change can affect them.

## Quality bar (unchanged)

Exact gameplay (decompile + recordings), visual/UI fidelity, deterministic co-op, performance,
reliable setup on Windows/macOS/Linux, frequent recoverable checkpoints. No speculative
implementations; intended differences only in `docs/DEVIATIONS.md`. No game assets in the public
repo.
