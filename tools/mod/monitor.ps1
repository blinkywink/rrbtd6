# The game's window on the second screen for a recording batch (tools/mod/record.sh).
#   monitor.ps1 move      -> moves the game's saved monitor / window spot to the first non-primary
#                            screen and prints the old values ("name=value;...") to restore later;
#                            prints nothing with one screen.
#   monitor.ps1 restore "<what move printed>"
# Unity keeps them in the game's PlayerPrefs (registry): UnitySelectMonitor_h* (the display a
# fullscreen game uses) and "Screenmanager Window Position X/Y_h*" (where a windowed game opens, in
# desktop coordinates).
param([string]$Action, [string]$Saved = "")
$prefs = 'HKCU:\Software\Ninja Kiwi\BloonsTD6'
$key = Get-Item $prefs -ErrorAction SilentlyContinue
if (-not $key) { exit 0 }
function Find-Name([string]$like) { $key.GetValueNames() | Where-Object { $_ -like $like } | Select-Object -First 1 }
if ($Action -eq 'restore') {
    foreach ($pair in ($Saved -split ';')) {
        if (-not $pair) { continue }
        $i = $pair.LastIndexOf('=')
        $name = $pair.Substring(0, $i)
        $value = [int]$pair.Substring($i + 1)
        Set-ItemProperty -Path $prefs -Name $name -Value $value -Type DWord
    }
    exit 0
}
Add-Type -AssemblyName System.Windows.Forms
$screens = [System.Windows.Forms.Screen]::AllScreens
if ($screens.Count -lt 2) { exit 0 }
$primary = $screens | Where-Object { $_.Primary } | Select-Object -First 1
$second = $screens | Where-Object { -not $_.Primary } | Select-Object -First 1
$mon = Find-Name 'UnitySelectMonitor_h*'
$px = Find-Name 'Screenmanager Window Position X_h*'
$py = Find-Name 'Screenmanager Window Position Y_h*'
$old = @()
if ($mon) { $old += "$mon=$([int]$key.GetValue($mon))" }
if ($px -and $py) {
    $ox = [int]$key.GetValue($px); $oy = [int]$key.GetValue($py)
    $old += "$px=$ox"; $old += "$py=$oy"
    # The same offset into the second screen as the window had on the primary (else 60, 60 in).
    $dx = $ox - $primary.Bounds.X; $dy = $oy - $primary.Bounds.Y
    if ($dx -lt 0 -or $dx -ge $second.Bounds.Width - 200) { $dx = 60 }
    if ($dy -lt 0 -or $dy -ge $second.Bounds.Height - 200) { $dy = 60 }
    Set-ItemProperty -Path $prefs -Name $px -Value ([int]($second.Bounds.X + $dx)) -Type DWord
    Set-ItemProperty -Path $prefs -Name $py -Value ([int]($second.Bounds.Y + $dy)) -Type DWord
}
if ($mon) {
    $idx = [array]::IndexOf($screens, $second)
    if ($idx -lt 1) { $idx = 1 }
    Set-ItemProperty -Path $prefs -Name $mon -Value $idx -Type DWord
}
Write-Output ($old -join ';')
