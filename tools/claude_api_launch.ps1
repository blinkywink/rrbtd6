# claude_api_launch.ps1: run one Claude Code job on the Anthropic API credits of the Console
# organization linked to the owner's Max plan, with the key pasted into a masked popup.
#
# Why `claude -p`: Max plan API credits cover only non-interactive Claude Code (`claude -p`, the
# Agent SDK) started with an API key from the linked Console organization, not interactive Claude
# Code or the desktop app (support.claude.com/en/articles/17154008). With -p, ANTHROPIC_API_KEY is
# always used when present (code.claude.com/docs/en/iam).
#
# The key lives only in this PowerShell process's memory and its child claude.exe's environment:
# never written to disk, a log, the console or the clipboard, and cleared when the run ends.
# Normal Claude Max use (the desktop app, `claude`) is untouched: nothing global changes.
# Started from the desktop shortcut "RustTD6 Claude (API credits)" (made by -InstallShortcut).
param([switch]$InstallShortcut, [switch]$Auto, [Alias('Lane')][string]$AutoLane = 'any', [Alias('Model')][string]$AutoModel = 'sonnet', [Alias('Total')][double]$AutoTotal = 100, [switch]$ForgetKey, [switch]$UseClaudeCode)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$stateDir = Join-Path $env:LOCALAPPDATA 'RustTD6Claude'
New-Item -ItemType Directory -Force $stateDir | Out-Null
$orgFile = Join-Path $stateDir 'org_id.txt'          # not secret: the org the key belongs to
$sessionFile = Join-Path $stateDir 'last_session.txt' # not secret: last API run's session id
$ledger = Join-Path $stateDir 'ledger.txt'          # shared spend of all lanes, one USD amount per line; delete the file to start a new budget
$keyFile = Join-Path $stateDir 'key.dat'             # only if 'Remember' was ticked: Windows DPAPI, readable only by this Windows user on this PC
if ($ForgetKey) { Remove-Item $keyFile -ErrorAction SilentlyContinue; Write-Host 'Saved key removed.'; return }

if ($InstallShortcut) {
    $lnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'RustTD6 Claude (API credits).lnk'
    $sh = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
    $sh.TargetPath = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"
    $sh.Arguments = "-NoProfile -STA -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    $sh.WorkingDirectory = $repo
    $sh.Save()
    Write-Host "Shortcut: $lnk"
    return
}

# A click in a console window starts a text selection ("Select" in the title) that freezes the
# script at its next output until Esc: turn QuickEdit off for this window so a stray click can't stall runs.
try {
    Add-Type -Namespace RTD -Name Con -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern IntPtr GetStdHandle(int h);
[DllImport("kernel32.dll")] public static extern bool GetConsoleMode(IntPtr h, out uint m);
[DllImport("kernel32.dll")] public static extern bool SetConsoleMode(IntPtr h, uint m);
'@
    $h = [RTD.Con]::GetStdHandle(-10); $m = 0
    if ([RTD.Con]::GetConsoleMode($h, [ref]$m)) { [void][RTD.Con]::SetConsoleMode($h, ($m -band (-bnot 0x40)) -bor 0x80) }
} catch {}
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

function Show-Box($text, $buttons = 'OK', $icon = 'Information') {
    if ($Auto) { Write-Host "[$icon] $text"; return 'No' }
    [System.Windows.Forms.MessageBox]::Show($text, 'RustTD6 Claude (API credits)', $buttons, $icon)
}

function Get-Shared {
    $s = 0.0; if (Test-Path $ledger) { foreach ($l in (Get-Content $ledger)) { $v = 0.0; if ([double]::TryParse($l.Trim(), [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$v)) { $s += $v } } }
    return $s
}
function Get-LaneNote($n) {
    $base = " You are on the [$n] lane: take only chunks tagged [$n]; other runs work the other lanes at the same time, so touch only your chunk's files and line, never revert or commit another run's changes."
    if ($n -eq 'read') { return $base + " The [read] lane only reads decompiles and writes notes/docs/tools scenario lists: never edit renderer/src/*.rs; when a finding needs a port, write the exact port plan in the topic file and add a new [research] chunk for it." }
    if ($n -eq 'research') { return $base + " You are the only lane that edits renderer/src/game.rs (ports of decompile-backed fixes). Recordings dated before 2026-12-01 were made on 57.4: prefer leads that show on a 58.0 recording (find -newermt 2026-12-01) and mark 57.4-only leads stale without porting. When no [research] chunk is left, take the oldest port plan written by the [read] lane (open-issues.md, current-notes.md, research/towers/*.md) and port it: save a baseline first (`sh tools/rec/compare.sh --brief <sets> > baseline.txt`), make the change tagged HYPOTHESIS P-NAME, rerun with RRBTD6_BASELINE=baseline.txt on every set the change can touch plus `cargo test -j 2 -p btd6-game`, and keep it only if nothing newly differs; otherwise revert and write why in the notes. Use only recordings already on disk." }
    return $base
}
$claude = Join-Path $env:USERPROFILE '.local\bin\claude.exe'
if (-not (Test-Path $claude)) { $c = Get-Command claude -ErrorAction SilentlyContinue; if ($c) { $claude = $c.Source } }
if (-not (Test-Path $claude)) { Show-Box 'claude.exe not found.' 'OK' 'Error' | Out-Null; return }

$rememberKey = $false
if ($Auto) {
    if (-not (Test-Path $keyFile)) { Write-Host 'No saved key: run once with the popup and tick Remember.'; return }
    $sec = (Get-Content $keyFile -Raw).Trim() | ConvertTo-SecureString
    $apiKey = [Runtime.InteropServices.Marshal]::PtrToStringBSTR([Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec))
    $prompt = "Read CLAUDE.md and docs/dev/HANDOFF.md. Take the first unchecked chunk of HANDOFF's 'Unattended queue' (58.0 ONLY: never use a recording dated before 2026-12-01 14:42 and skip any [~] PARKED chunk), finish it following CLAUDE.md, commit only your own paths with tools/checkpoint.sh, put details in the topic file under docs/dev/research (never append to an existing HANDOFF line; at most one new short HANDOFF line), make one commit per finished unit of work rather than per sentence, then stop and summarise in under 150 words. A chunk marked [x] is done: skip it and take the next unchecked one (any lane). If your lane has no unchecked chunk, write 2-4 new chunks for it from the open items in docs/dev/research/sim/open-issues.md, docs/dev/research/sim/current-notes.md or docs/dev/research/mods-import.md, then take the first; reply only NOTHING_LEFT if those files hold no open item that needs neither the owner, a new recording nor the real game."
    $modelName = $AutoModel; $maxUsd = [string]$AutoTotal
    $laneName = $AutoLane
    $resume = [pscustomobject]@{ Checked = $false }
    if ($laneName -ne 'any') {
        $prompt += (Get-LaneNote $laneName)
        $sessionFile = Join-Path $stateDir "last_session_$laneName.txt"
    }
} else {
# ---- the popup ----
$form = New-Object System.Windows.Forms.Form
$form.Text = 'RustTD6 Claude (API credits)'; $form.Size = New-Object System.Drawing.Size(560, 430)
$form.StartPosition = 'CenterScreen'; $form.FormBorderStyle = 'FixedDialog'; $form.MaximizeBox = $false; $form.TopMost = $true
function Add-Label($text, $y) { $l = New-Object System.Windows.Forms.Label; $l.Text = $text; $l.Location = "16,$y"; $l.AutoSize = $true; $form.Controls.Add($l) }
Add-Label 'Anthropic API key (from the Console org linked to your Max plan):' 12
$key = New-Object System.Windows.Forms.TextBox; $key.UseSystemPasswordChar = $true; $key.Location = '16,32'; $key.Width = 510
$form.Controls.Add($key)
Add-Label 'Task for Claude:' 66
$task = New-Object System.Windows.Forms.TextBox; $task.Multiline = $true; $task.ScrollBars = 'Vertical'
$task.Location = '16,86'; $task.Size = '510,110'
$task.Text = "Read CLAUDE.md and docs/dev/HANDOFF.md. Take the first unchecked chunk of HANDOFF's 'Unattended queue' (58.0 ONLY: never use a recording dated before 2026-12-01 14:42 and skip any [~] PARKED chunk), finish it following CLAUDE.md, commit only your own paths with tools/checkpoint.sh, put details in the topic file under docs/dev/research (never append to an existing HANDOFF line; at most one new short HANDOFF line), make one commit per finished unit of work rather than per sentence, then stop and summarise in under 150 words. A chunk marked [x] is done: skip it and take the next unchecked one (any lane). If your lane has no unchecked chunk, write 2-4 new chunks for it from the open items in docs/dev/research/sim/open-issues.md, docs/dev/research/sim/current-notes.md or docs/dev/research/mods-import.md, then take the first; reply only NOTHING_LEFT if those files hold no open item that needs neither the owner, a new recording nor the real game."
$form.Controls.Add($task)
Add-Label 'Model:' 210
$model = New-Object System.Windows.Forms.ComboBox; $model.DropDownStyle = 'DropDownList'; $model.Location = '70,206'; $model.Width = 120
'sonnet', 'haiku', 'opus' | ForEach-Object { [void]$model.Items.Add($_) }; $model.SelectedIndex = 0
$form.Controls.Add($model)
Add-Label 'Total to spend (USD):' 210
$form.Controls[$form.Controls.Count - 1].Location = '210,210'
$budget = New-Object System.Windows.Forms.NumericUpDown; $budget.Location = '370,206'; $budget.Width = 70
$budget.DecimalPlaces = 2; $budget.Minimum = 0.25; $budget.Maximum = 100; $budget.Increment = 5; $budget.Value = 100
$form.Controls.Add($budget)
$lane = New-Object System.Windows.Forms.ComboBox; $lane.DropDownStyle = 'DropDownList'; $lane.Location = '450,206'; $lane.Width = 76
'lane: any', 'lane: mods', 'lane: research', 'lane: read' | ForEach-Object { [void]$lane.Items.Add($_) }; $lane.SelectedIndex = 0
$form.Controls.Add($lane)
$resume = New-Object System.Windows.Forms.CheckBox; $resume.Text = 'Continue the last API-credit session (keeps its context)'
$resume.Location = '16,244'; $resume.AutoSize = $true; $resume.Enabled = (Test-Path $sessionFile)
$form.Controls.Add($resume)
Add-Label "Promotional credits are used first. Keep auto-reload OFF and a spend limit set in the Console`n(platform.claude.com/settings/billing and /settings/spend-limits) so nothing else can be charged." 276
$ok = New-Object System.Windows.Forms.Button; $ok.Text = 'Confirm'; $ok.Location = '350,340'; $ok.Width = 80; $ok.DialogResult = 'OK'
$cancel = New-Object System.Windows.Forms.Button; $cancel.Text = 'Cancel'; $cancel.Location = '446,340'; $cancel.Width = 80; $cancel.DialogResult = 'Cancel'
$form.Controls.AddRange(@($ok, $cancel)); $form.AcceptButton = $ok; $form.CancelButton = $cancel
$remember = New-Object System.Windows.Forms.CheckBox; $remember.Text = 'Remember the key on this PC (encrypted for this Windows user only) so Claude can start runs without a paste'
$remember.Location = '16,306'; $remember.AutoSize = $true; $remember.Checked = (Test-Path $keyFile)
$form.Controls.Add($remember)
$form.Add_Shown({ $key.Focus() })
if ($form.ShowDialog() -ne 'OK' -or -not $key.Text.Trim()) { $key.Text = ''; return }

$apiKey = $key.Text.Trim(); $key.Text = ''
$prompt = $task.Text; $modelName = [string]$model.SelectedItem; $maxUsd = [string]$budget.Value
# Two windows can run at once on different lanes (HANDOFF's Unattended queue tags each chunk).
$laneName = ([string]$lane.SelectedItem) -replace '^lane: ', ''
if ($laneName -ne 'any') {
    $prompt += (Get-LaneNote $laneName)
    $sessionFile = Join-Path $stateDir "last_session_$laneName.txt"
}
$rememberKey = $remember.Checked
$form.Dispose()
}

try {
    # A paste often carries quotes, spaces or a line break, or a whole "ANTHROPIC_API_KEY=..." line.
    $apiKey = ($apiKey -replace '^\s*(\$env:)?ANTHROPIC_API_KEY\s*=\s*', '') -replace '[\s"''`]', ''
    if ($apiKey -match '^apikey_') {
        Show-Box "That is the key's ID from the Console's list, not the key itself.`nThe secret key (it starts with sk-ant-api03-) is shown only once, when the key is created: create a new key at platform.claude.com > Settings > API keys, copy it from that dialog and paste it here. Nothing was run." 'OK' 'Error' | Out-Null
        return
    }
    # Key formats change (sk-ant-api03-, sk-ant-usr...): let the API decide, except for the two
    # kinds that can't be used here (a Claude login token, an Admin API key).
    if ($apiKey -notmatch '^sk-ant-' -or $apiKey -match '^sk-ant-(oat|admin)') {
        # Only the start is shown (e.g. sk-ant-oat01 is a Claude login token, not an API key).
        $start = if ($apiKey.Length -ge 12) { $apiKey.Substring(0, 12) } else { "(only $($apiKey.Length) characters)" }
        Show-Box "That isn't an Anthropic API key (a Claude login token sk-ant-oat or an Admin key sk-ant-admin can't be used): it starts with $start.`nCreate one at platform.claude.com > Settings > API keys, in the organization linked to your Max plan. Nothing was run." 'OK' 'Error' | Out-Null
        return
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    # ---- which organization does this key bill? (GET /v1/models: free, no tokens) ----
    try {
        $resp = Invoke-WebRequest -UseBasicParsing -Uri 'https://api.anthropic.com/v1/models?limit=1' -Method Get `
            -Headers @{ 'x-api-key' = $apiKey; 'anthropic-version' = '2023-06-01' }
        $org = [string]$resp.Headers['anthropic-organization-id']
    } catch {
        $code = $null; $why = $_.Exception.Message
        try {
            $code = [int]$_.Exception.Response.StatusCode
            $err = ($_.ErrorDetails.Message | ConvertFrom-Json).error
            if ($err) { $why = "$($err.type): $($err.message)" }
        } catch {}
        $hint = switch ($code) {
            401 { "The key isn't valid: it may have been disabled or deleted, or copied incompletely. Make a new one at platform.claude.com > Settings > API keys." }
            403 { "The key's organization or workspace isn't allowed to use the API (check the organization in the Console)." }
            $null { "No answer from api.anthropic.com (network, proxy or firewall)." }
            default { "" }
        }
        Show-Box "The API refused the key (HTTP $code).`n$why`n`n$hint`nNothing was run." 'OK' 'Error' | Out-Null
        return
    }
    if (-not $org) { Show-Box 'The API did not report an organization id. Nothing was run.' 'OK' 'Error' | Out-Null; return }
    $known = if (Test-Path $orgFile) { (Get-Content $orgFile -Raw).Trim() } else { '' }
    if ($known -and $known -ne $org) {
        Show-Box "This key belongs to organization $org, not the one confirmed before ($known). Nothing was run.`nDelete $orgFile to confirm a different organization." 'OK' 'Warning' | Out-Null
        return
    }
    if (-not $known) {
        $a = Show-Box "This key bills Console organization:`n`n$org`n`nCheck it is the organization linked to your Max plan (platform.claude.com > Settings > Organization).`nRun Claude on it?" 'YesNo' 'Question'
        if ($a -ne 'Yes') { return }
        Set-Content -Path $orgFile -Value $org -Encoding ascii
    }
    if (-not $Auto) {
        # Saved only after the API accepted the key and its organization was confirmed.
        if ($rememberKey) { (ConvertTo-SecureString $apiKey -AsPlainText -Force | ConvertFrom-SecureString) | Set-Content -Path $keyFile -Encoding ascii }
        else { Remove-Item $keyFile -ErrorAction SilentlyContinue }
    }

    # ---- run claude -p on the API key only ----
    $env:ANTHROPIC_API_KEY = $apiKey
    $apiKey = $null
    # Anything that would win over ANTHROPIC_API_KEY (code.claude.com/docs/en/iam precedence).
    foreach ($v in 'ANTHROPIC_AUTH_TOKEN', 'CLAUDE_CODE_OAUTH_TOKEN', 'CLAUDE_CODE_USE_BEDROCK', 'CLAUDE_CODE_USE_VERTEX', 'CLAUDE_CODE_USE_FOUNDRY') {
        Remove-Item "Env:$v" -ErrorAction SilentlyContinue
    }
    $env:CLAUDE_CODE_SUBAGENT_MODEL = 'haiku'
    $base = @('-p', $prompt, '--model', $modelName, '--fallback-model', 'haiku',
              '--output-format', 'json', '--permission-mode', 'acceptEdits',
              '--allowedTools', 'Bash(git:*)', 'Bash(sh tools/*)', 'Bash(cargo:*)', 'Bash(python:*)', 'Bash(grep:*)', 'Bash(ls:*)', 'Bash(head:*)', 'Bash(tail:*)', 'Bash(wc:*)', 'Read', 'Edit', 'Write', 'Glob', 'Grep')
    Set-Location $repo
    # A series of short runs, each a fresh session (cheap: CLAUDE.md + the short HANDOFF) capped at
    # $perRun, until the total is spent, the API refuses for billing, Claude reports NOTHING_LEFT,
    # or two runs in a row commit nothing (no burning credits without progress).
    $total = [double]$maxUsd; $perRun = 5.0; $spent = 0.0; $idle = 0; $n = 0
    $first = $resume.Checked
    while ((Get-Shared) + 0.25 -lt $total) {
        $n++
        $cap = [Math]::Min($perRun, $total - (Get-Shared))
        $cargs = $base + @('--max-budget-usd', ('{0:N2}' -f $cap))
        if ($first) { $cargs += @('--resume', (Get-Content $sessionFile -Raw).Trim()); $first = $false }
        $head = (git rev-parse HEAD)
        Write-Host ("Run {0}: {1}, up to `${2:N2} (all lanes spent `${3:N2} of `${4:N2}) on organization {5} ..." -f $n, $modelName, $cap, (Get-Shared), $total, $org)
        if ($UseClaudeCode) { $raw = & $claude @cargs 2>&1 | Out-String }
        else {
            # Claude Code (claude -p, the Agent SDK) is refused by the promo API credit; the plain Messages API
            # is not, so tools/sdk_runner/agent.mjs runs the job on the API directly (same JSON result shape).
            $pf = Join-Path $stateDir "prompt_$laneName.txt"; Set-Content -Path $pf -Value $prompt -Encoding utf8
            $raw = & node (Join-Path $repo 'tools\sdk_runner\agent.mjs') --prompt-file $pf --model $modelName --max-usd ('{0:N2}' -f $cap) 2>&1 | Out-String
        }
        $exit = $LASTEXITCODE
        $result = $null; try { $result = $raw | ConvertFrom-Json } catch {}
        if ($result) {
            if ($result.session_id) { Set-Content -Path $sessionFile -Value $result.session_id -Encoding ascii }
            $spent += [double]$result.total_cost_usd
            Add-Content -Path $ledger -Value ([double]$result.total_cost_usd).ToString('F4', [Globalization.CultureInfo]::InvariantCulture)
            Write-Host ''; Write-Host $result.result
            Write-Host ("Cost: `${0:N2}  turns: {1}  total so far: `${2:N2}" -f $result.total_cost_usd, $result.num_turns, $spent); Write-Host ''
        } else {
            Write-Host $raw
        }
        if ((-not $result -and $raw -match 'credit balance|spend limit|enforced_spend_limit|insufficient') -or ($result -and $result.stop -eq 'billing')) {
            Show-Box ("The API refused for billing reasons (credits used up or spend limit reached) after `${0:N2}. Stopped.`nSwitch back to the desktop app when your Max allowance resets." -f $spent) 'OK' 'Warning' | Out-Null
            break
        }
        if ($result -and $result.result -match 'NOTHING_LEFT') { Write-Host 'Claude reports nothing left it can do without you. Stopped.'; break }
        if ($exit -ne 0 -and -not $result) { Write-Host "claude exited with code $exit. Stopped."; break }
        if ((git rev-parse HEAD) -eq $head) { $idle++ } else { $idle = 0 }
        if ($idle -ge 3) { Write-Host 'Three runs in a row committed nothing. Stopped to save credits.'; break }
    }
    Write-Host ("Done: {0} runs, `${1:N2} spent." -f $n, $spent)
} finally {
    Remove-Item Env:ANTHROPIC_API_KEY -ErrorAction SilentlyContinue
    $apiKey = $null
    [GC]::Collect()
}
if (-not $Auto) { Write-Host ''; Read-Host 'Press Enter to close' }
