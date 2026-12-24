# R5.5: the focus pill in the running app: hover, Pause, Resume, +5 min, Stop, the end with Done, an end while closed, a
# reminder in between. Sessions are written to a temporary database; only the program it started is stopped. The real
# mouse and keyboard are not used, so it can run on a hidden screen (tools/hidden.ps1).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-focus-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Focus'
$db = Join-Path $data 'Data\taskisland.db'
$auto = [Windows.Automation.AutomationElement]
$scope = [Windows.Automation.TreeScope]
$failed = 0
$script:p = $null
function Check([string]$what, [bool]$ok, [string]$detail = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $detail"; $script:failed++ }
}
function Sql([string]$sql) {
    python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r)); c.commit()" $db $sql
}
function All {
    $mine = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $script:p.Id)
    foreach ($top in $auto::RootElement.FindAll($scope::Children, $mine)) {
        $top.FindAll($scope::Descendants, [Windows.Automation.Condition]::TrueCondition)
    }
}
function Find([string]$name, [string]$type = '') {
    All | Where-Object { $_.Current.Name -eq $name -and ($type -eq '' -or $_.Current.ControlType.ProgrammaticName -eq "ControlType.$type") } | Select-Object -First 1
}
function Rows { (All | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.CheckBox' } | ForEach-Object { $_.Current.Name }) -join ',' }
function Press([string]$name, [string]$type = 'Button') {
    $e = Find $name $type
    if (-not $e) { throw "not found: $type '$name'" }
    $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 500
}
function Tick([string]$name) {
    $e = Find $name 'CheckBox'
    if (-not $e) { throw "not found: CheckBox '$name'" }
    $pattern = $null
    if ($e.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) { $pattern.Toggle() }
    else { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
    Start-Sleep -Milliseconds 500
}
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, out RECT r);
public struct RECT { public int Left, Top, Right, Bottom; }
'@
[void][Ti.Win]::SetProcessDPIAware()
function Window {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, 'TaskIsland.Island', [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { return $h }
        $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -eq $script:p.Id) { return $h }
    }
}
function Island { (All | Where-Object { $_.Current.Name -like 'TaskIsland*:*' } | Select-Object -First 1).Current.Name }
# The pointer is held on the island by a message only test builds know, so the real mouse is not used.
function Hover([bool]$on) { [void][Ti.Win]::PostMessage((Window), 0x82F0, [IntPtr][int]$on, [IntPtr]::Zero); Start-Sleep -Milliseconds 900 }
function Wait-Until([scriptblock]$cond, [int]$seconds = 15) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) { if (& $cond) { return $true }; Start-Sleep -Milliseconds 300 }
    return $false
}
function Stamp([datetime]$t) { $t.ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ss.0000000Z") }
function Session { Sql "select SettingValue from Settings where SettingKey='FocusState'" }
function Start-App {
    $script:p = Start-Process $exe -ArgumentList '--full-motion', '--pop-seconds', '3600' -PassThru
    [void](Wait-Until { (Window) -ne [IntPtr]::Zero -and (Island) })
    Start-Sleep -Milliseconds 900
}
function Stop-App {
    if ($script:p -and -not $script:p.HasExited) { Stop-Process -Id $script:p.Id; $script:p.WaitForExit(5000) | Out-Null }
}
# A fresh set of tasks, with a session for "Buy milk" that ends in $seconds (25 minutes planned).
function Fresh([int]$seconds, [string]$dueIn = '') {
    Stop-App
    if (Test-Path $data) { Remove-Item $data -Recurse -Force }
    Start-App; Stop-App
    if ($dueIn) { python -I "$seeds\seed_focus.py" $db $dueIn | Out-Null } else { python -I "$seeds\seed_focus.py" $db | Out-Null }
    $task = Sql "select Id from Tasks where Title='Buy milk'"
    $ends = (Get-Date).AddSeconds($seconds)
    $value = "focus1|$task|$(Stamp (Get-Date))|$(Stamp $ends)|-|25"
    python -I "$seeds\setkey.py" $db FocusState $value
    python -I "$seeds\setkey.py" $db CollapseOnClickOutside false
}

try {
    # ---- the buttons ----
    Fresh 1400
    Start-App
    Check 'a running session is restored' ((Island) -like 'TaskIsland focus: * minutes left, Buy milk') (Island)
    Check 'at rest there are no buttons' (-not (Find 'Pause focus' 'Button'))
    Hover $true
    Check 'under the mouse: Pause, +5 min, Stop' ([bool]((Find 'Pause focus' 'Button') -and (Find 'Add 5 minutes' 'Button') -and (Find 'Stop focus' 'Button')))
    Press 'Pause focus'
    Check 'pause is saved' ((Session).Split('|')[4] -ne '-') (Session)
    Check 'the button turns into Resume and the name says paused' ([bool](Find 'Resume focus' 'Button') -and (Island) -like '*, paused, *') (Island)
    Press 'Resume focus'
    Check 'resume clears the stored time left' ((Session).Split('|')[4] -eq '-') (Session)
    Press 'Add 5 minutes'
    Check '+5 min adds to the planned minutes' ((Session).Split('|')[5] -eq '30') (Session)
    Hover $false
    Check 'mouse away: back to the small pill' (-not (Find 'Pause focus' 'Button') -and (Island) -like 'TaskIsland focus:*') (Island)
    Hover $true
    Press 'Stop focus'
    Start-Sleep -Milliseconds 500
    Check 'Stop ends the session' ((Session) -eq '' -and (Island) -notlike '*focus*') "$(Session) / $(Island)"
    Check 'and takes its buttons off the island, the mouse still on it' (-not (Find 'Stop focus' 'Button'))
    Hover $false

    # ---- the end ----
    Fresh 9
    Start-App
    Check 'when it ends the pill offers Done, Another and Close' (Wait-Until { (Find 'Another 25 minutes' 'Button') -and (Find 'Done' 'Button') -and (Find 'Close' 'Button') } 20) (Island)
    Press 'Done'
    Check 'Done ticks the task' (Wait-Until { (Sql "select IsCompleted from Tasks where Title='Buy milk'") -eq '1' })
    Check 'the finished session is in the history' ((Sql "select Minutes from FocusLog") -eq '25') (Sql "select Minutes from FocusLog")

    # ---- ended while the app was closed ----
    Fresh -60
    Start-App
    Check 'found ended at the start: the pill says so' (Wait-Until { [bool](Find 'Another 25 minutes' 'Button') } 12) (Island)
    Check 'and the minutes were logged' ((Sql "select count(*) from FocusLog") -eq '1')

    # ---- a reminder takes the pill and gives it back ----
    Fresh 600 '20'
    Start-App
    Check 'the reminder takes the pill' (Wait-Until { [bool](Find 'Snooze 10 minutes' 'Button') } 40) (Island)
    Check 'when it ends the focus pill is back' (Wait-Until { (Island) -like 'TaskIsland focus:*' -and -not (Find 'Snooze 10 minutes' 'Button') } 25) (Island)
}
finally {
    Stop-App
    Start-Sleep -Milliseconds 300
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Focus' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "focus check FAILED: $failed"; exit 1 }
'focus check passed'
