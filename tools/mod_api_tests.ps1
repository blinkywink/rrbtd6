# The mod API v2 test suite: the PowerShell twin of mod_api_tests.sh (see docs/dev/MOD_API_V2_TESTS.md).
#
#   powershell -ExecutionPolicy Bypass -File tools\mod_api_tests.ps1           # build the examples, run all four parts
#   powershell -ExecutionPolicy Bypass -File tools\mod_api_tests.ps1 -Quick    # only the host tests that need nothing extracted or built
#
# Needs a Rust toolchain with the wasm32-unknown-unknown target, Python 3, and for the full run the
# game data extracted into local_extracted\ (setup).
param([switch]$Quick)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) "..")).Path
Set-Location $root
if ($Quick) { cargo test --bin btd6-game mod; exit $LASTEXITCODE }
if (-not (Test-Path "local_extracted\game\game.json")) {
    Write-Host "local_extracted\game\game.json is missing: run setup first (the API tests that play real games need it)"
    exit 1
}
$py = if ($env:RRBTD6_PYTHON) { $env:RRBTD6_PYTHON } elseif (Get-Command py -ErrorAction SilentlyContinue) { "py" } elseif (Get-Command python -ErrorAction SilentlyContinue) { "python" } else { "python3" }
$fails = 0

Write-Host "== 1/4 examples (every one built with the current SDK)"
& (Join-Path $root "tools\mod_examples\build_all.ps1")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "== 2/4 Rust SDK (native)"
cargo test --manifest-path tools\modsdk-rs\Cargo.toml --quiet
if ($LASTEXITCODE -ne 0) { $fails++ }

Write-Host "== 3/4 Python SDK"
& $py -I tools\tests\test_modsdk.py
if ($LASTEXITCODE -ne 0) { $fails++ }

Write-Host "== 4/4 host: manifest, content, entities, events, statuses, visuals, projectiles, input, camera,"
Write-Host "          shaders, presentation, versus, heroes, co-op agreement, and every example mod"
# (The ignored ones need the extracted game data or built examples; the ones left out are timings,
# probes and one-off prints, run on their own.)
cargo test --bin btd6-game mod -- --include-ignored `
    --skip mod_bench --skip mod_hook_cost --skip bulk_read_costs --skip presentation_frame_cost `
    --skip presentation_interface_cost --skip rhai_presentation_cost --skip wasm_checksum_cost `
    --skip sim_only_mod_digest --skip live_catalog_lists_installs_and_caches_art --skip compose_cached_packages `
    --skip print_trusted_keys --skip vorbis_matches_fmod_decode --skip portal_monkey_mod_behaves_end_to_end
if ($LASTEXITCODE -ne 0) { $fails++ }
exit $fails
