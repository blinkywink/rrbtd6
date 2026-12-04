# watch_batch.ps1: keep the unattended state-scenario batch (tools/rec/after_batch.sh) recording.
# Run every 10 minutes by the scheduled task "RustTD6 recording watchdog" (made with -Install,
# removed with -Uninstall or automatically once the batch logs "== done"). Log: %TEMP%\watch_batch.log
#   - after_batch not running and the batch not finished: drop the names already recorded
#     ("<name>: ... done: ok" in states58.log) from tools/update/missing_states.txt and restart it
#     with RESUME=1 (no re-sort, no re-generation).
#   - after_batch running but neither BloonsTD6 nor a new recording for 20 minutes: a hung launch
#     (powershell Start-Process of the steam:// URI, see the record-launch-hang note): kill that
#     powershell so record.sh carries on.
param([switch]$Install, [switch]$Uninstall)
$ErrorActionPreference = 'Continue'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$task = 'RustTD6 recording watchdog'
$wlog = Join-Path $env:TEMP 'watch_batch.log'
function Say($m) { Add-Content -Path $wlog -Value ("{0:MM-dd HH:mm} {1}" -f (Get-Date), $m) }

if ($Install) {
    $ps = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
    schtasks /Create /F /TN $task /SC MINUTE /MO 10 /TR "`"$ps`" -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$PSCommandPath`"" | Out-Null
    Say 'installed'; Write-Host "scheduled task '$task' every 10 min"; return
}
if ($Uninstall) { schtasks /Delete /F /TN $task | Out-Null; Say 'uninstalled'; return }

$slog = Join-Path $env:TEMP 'states58.log'
if (-not (Test-Path $slog)) { Say 'no states58.log'; return }
$lines = Get-Content $slog
$start = -1
for ($i = $lines.Count - 1; $i -ge 0; $i--) { if ($lines[$i] -match '^== recording \d+ state scenarios') { $start = $i; break } }
if ($start -ge 0 -and ($lines[$start..($lines.Count - 1)] | Where-Object { $_ -match '^== done' })) {
    Say 'batch finished: removing the watchdog'; schtasks /Delete /F /TN $task | Out-Null; return
}
if ($lines | Where-Object { $_ -match '^!! stopping: only' } | Select-Object -Last 1) {
    if ($lines[-1] -match '^!! stopping|^== done') { Say 'stopped for disk space: not restarting'; return }
}

$procs = Get-CimInstance Win32_Process
$batch = $procs | Where-Object { $_.CommandLine -match 'after_batch\.sh' }
if (-not $batch) {
    $done = @{}
    foreach ($l in $lines) { if ($l -match '^([a-z0-9_]+): .*done: ok') { $done[$Matches[1]] = 1 } }
    $list = Join-Path $repo 'tools\update\missing_states.txt'
    $names = Get-Content $list | ForEach-Object { $_.Trim() } | Where-Object { $_ -and -not $done.ContainsKey($_) }
    if (-not $names) { Say 'nothing left to record'; schtasks /Delete /F /TN $task | Out-Null; return }
    [IO.File]::WriteAllText($list, (($names -join "`n") + "`n"))
    Start-Process 'C:\Program Files\Git\bin\bash.exe' -ArgumentList '-c', '"cd /c/Users/Admin/Desktop/rrbtd6 && RESUME=1 bash tools/rec/after_batch.sh"' -WindowStyle Minimized
    Say "after_batch was not running: restarted with $($names.Count) names left ($($done.Count) done)"
    return
}

# Running: is it making progress?
$game = $procs | Where-Object { $_.Name -eq 'BloonsTD6.exe' }
$recDir = Join-Path $repo 'research\dumps\recordings'
$newest = Get-ChildItem $recDir -Filter '*.rec' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
$quiet = if ($newest) { ((Get-Date) - $newest.LastWriteTime).TotalMinutes } else { 999 }
$logQuiet = ((Get-Date) - (Get-Item $slog).LastWriteTime).TotalMinutes
if (-not $game -and $quiet -gt 20 -and $logQuiet -gt 20) {
    $hung = $procs | Where-Object { $_.Name -eq 'powershell.exe' -and $_.CommandLine -match 'Start-Process' -and $_.CommandLine -match 'steam://' }
    foreach ($h in $hung) { Stop-Process -Id $h.ProcessId -Force -ErrorAction SilentlyContinue; Say "killed hung launch powershell $($h.ProcessId)" }
    if (-not $hung) { Say "no game and no new recording for $([int]$quiet) min, no hung launch found" }
} else {
    Say ("ok: game {0}, newest recording {1:N0} min ago" -f ($(if ($game) { 'running' } else { 'not running' })), $quiet)
}
