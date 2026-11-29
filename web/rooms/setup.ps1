# Sets up the room code service on your Cloudflare account, start to finish (README.md):
#   powershell -ExecutionPolicy Bypass -File web\rooms\setup.ps1
# Safe to run again: it skips what's already done and puts the latest version online.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

# Cloudflare's tool (npx.cmd: PowerShell's npx.ps1 drops the words after it).
$Npx = "npx.cmd"
function Invoke-Wrangler {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Words)
    & $Npx --yes wrangler@4 @Words
    if ($LASTEXITCODE -ne 0) { throw "wrangler $($Words -join ' ') failed (see above)" }
}

Write-Host "`n[1/4] Logging in to Cloudflare." -ForegroundColor Cyan
Write-Host "The first time, Cloudflare's tool downloads first: this can sit quiet for a minute or two." -ForegroundColor Cyan
Write-Host "Then a browser opens: log in and click Allow, then come back here." -ForegroundColor Cyan
Write-Host "No browser? Copy the long https://dash.cloudflare.com/oauth2/... link it prints into your browser.`n" -ForegroundColor Cyan
Invoke-Wrangler login

$toml = [IO.File]::ReadAllText("$PSScriptRoot\wrangler.toml")
if ($toml.Contains("PASTE_THE_DATABASE_ID_HERE")) {
    Write-Host "`n[2/4] Creating the database...`n" -ForegroundColor Cyan
    $out = & $Npx --yes wrangler@4 d1 create rusttd6-rooms 2>&1 | Out-String
    Write-Host $out
    if ($out -notmatch 'database_id"?\s*[=:]\s*"([0-9a-fA-F-]{36})"') { throw "Couldn't find the database id in that output" }
    [IO.File]::WriteAllText("$PSScriptRoot\wrangler.toml", $toml.Replace("PASTE_THE_DATABASE_ID_HERE", $Matches[1]))
} else {
    Write-Host "`n[2/4] The database is already set up.`n" -ForegroundColor Cyan
}

Write-Host "`n[3/4] Creating the table...`n" -ForegroundColor Cyan
Invoke-Wrangler d1 execute rusttd6-rooms --remote --file schema.sql --yes

Write-Host "`n[4/4] Putting it online. If it asks you to pick a workers.dev name, pick any name.`n" -ForegroundColor Cyan
Invoke-Wrangler deploy
# (Once more, quietly, to read its address.)
$out = & $Npx --yes wrangler@4 deploy 2>&1 | Out-String
if ($out -match '(https://rusttd6-rooms\.[A-Za-z0-9-]+\.workers\.dev)') {
    [IO.File]::WriteAllText("$PSScriptRoot\service-url.txt", $Matches[1])
    Write-Host "`nDone! The room code service is at $($Matches[1])" -ForegroundColor Green
    Write-Host "Tell Claude it's done: it reads the address from web\rooms\service-url.txt.`n" -ForegroundColor Green
} else {
    Write-Host $out
    Write-Host "`nIt's online, but I couldn't spot its address above. Copy the https://...workers.dev line to Claude." -ForegroundColor Yellow
}
