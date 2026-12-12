# Builds every example mod with the current Rust SDK (tools/modsdk-rs) and bakes the manifests.
# The PowerShell twin of build_all.sh, for Windows shells where `sh` scripts don't run.
#
#   powershell -ExecutionPolicy Bypass -File tools\mod_examples\build_all.ps1            # all examples
#   powershell -ExecutionPolicy Bypass -File tools\mod_examples\build_all.ps1 ricochet orbit-camera
#
# Needs a Rust toolchain with the wasm32-unknown-unknown target
# (`rustup target add wasm32-unknown-unknown`) and Python 3 on PATH (`py`, `python`, or set RRBTD6_PYTHON).
# RTD6_WASM_TOOLCHAIN=<dir with rustup\ and cargo\ inside> points at another toolchain.
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = (Resolve-Path (Join-Path $here "..\..")).Path
if ($env:RTD6_WASM_TOOLCHAIN) {
    $env:RUSTUP_HOME = Join-Path $env:RTD6_WASM_TOOLCHAIN "rustup"
    $env:CARGO_HOME = Join-Path $env:RTD6_WASM_TOOLCHAIN "cargo"
    $env:PATH = (Join-Path $env:CARGO_HOME "bin") + ";" + $env:PATH
}
$py = if ($env:RRBTD6_PYTHON) { $env:RRBTD6_PYTHON } elseif (Get-Command py -ErrorAction SilentlyContinue) { "py" } elseif (Get-Command python -ErrorAction SilentlyContinue) { "python" } else { "python3" }
if ($args.Count -gt 0) {
    $examples = @($args)
} else {
    $examples = @(Get-ChildItem -Directory $here | Where-Object { Test-Path (Join-Path $_.FullName "mod.py") } | ForEach-Object { $_.Name })
}
foreach ($e in $examples) {
    $dir = Join-Path $here $e
    if (-not (Test-Path (Join-Path $dir "mod.py"))) { Write-Host "no such example: $e"; exit 1 }
    if (Test-Path (Join-Path $dir "Cargo.toml")) {
        Write-Host "== ${e}: cargo build (wasm32)"
        Push-Location $dir
        try {
            cargo build --release --target wasm32-unknown-unknown --quiet
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        } finally { Pop-Location }
    }
    Write-Host "== ${e}: modsdk build"
    & $py -I (Join-Path $root "tools\modsdk.py") build (Join-Path $dir "mod.py") --out (Join-Path $dir "out\mod.json") | Out-Null
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
Write-Host "built: $($examples.Count) examples"
