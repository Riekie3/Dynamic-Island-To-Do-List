# R5.6: dragging the resting island by mouse messages posted to the program's own window, so the real mouse is never
# moved (it can run on a hidden screen, tools/hidden.ps1). Temporary data folder; stops only the program it started.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-place-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Place'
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
function Rect { $r = New-Object Ti.Win+RECT; [void][Ti.Win]::GetWindowRect((Window), [ref]$r); $r }
# A posted mouse message at a point of the screen, turned into the window's own coordinates as they are now.
function Post([int]$msg, [int]$keys, [int]$x, [int]$y) {
    $o = Rect
    $l = [IntPtr]((($y - $o.Top) -shl 16) -bor (($x - $o.Left) -band 0xFFFF))
    [void][Ti.Win]::PostMessage((Window), $msg, [IntPtr]$keys, $l)
}
function Grab { $o = Rect; @([int](($o.Left + $o.Right) / 2), [int]($o.Top + 16)) }
function Carry([int]$dx, [int]$dy, [switch]$Cancel) {
    $x, $y = Grab
    Post 0x200 0 $x $y
    Post 0x201 1 $x $y
    foreach ($i in 1..10) { Post 0x200 1 ([int]($x + $dx * $i / 10)) ([int]($y + $dy * $i / 10)); Start-Sleep -Milliseconds 40 }
    Start-Sleep -Milliseconds 500
    # WM_CANCELMODE takes the mouse away, as Alt+Tab or the lock screen do.
    if ($Cancel) { [void][Ti.Win]::PostMessage((Window), 0x1F, [IntPtr]::Zero, [IntPtr]::Zero) }
    else { Post 0x202 0 ($x + $dx) ($y + $dy) }
    Start-Sleep -Milliseconds 900
}
function Saved { "$(Sql "select SettingValue from Settings where SettingKey='HorizontalOffset'"),$(Sql "select SettingValue from Settings where SettingKey='TopMargin'")" }
function Where-Is { $r = Rect; "$($r.Left),$($r.Top)" }
function Log { Get-Content (Join-Path $data 'Logs\*.log') -Raw }
function Start-App {
    $script:p = Start-Process $exe -ArgumentList '--full-motion', '--pop-seconds', '3600' -PassThru
    foreach ($i in 1..60) { Start-Sleep -Milliseconds 100; if ((Window) -ne [IntPtr]::Zero) { break } }
    Start-Sleep -Seconds 2
}
function Stop-App {
    if ($script:p -and -not $script:p.HasExited) { Stop-Process -Id $script:p.Id; $script:p.WaitForExit(5000) | Out-Null }
}

try {
    Start-App
    $home0 = Where-Is
    $saved0 = Saved
    Carry 300 200 -Cancel
    Check 'mouse taken away: the island goes back and nothing is saved' ((Where-Is) -eq $home0 -and (Saved) -eq $saved0) "$(Where-Is) $(Saved)"
    Check 'the log says cancelled' ((Log) -match 'island drag cancelled')

    Carry 300 200
    $there = Where-Is
    Check 'a drag moves the island' ($there -ne $home0) $there
    Check 'and the place is saved' ((Saved) -ne $saved0) (Saved)
    Check 'the log says where to' ((Log) -match 'island moved: offset -?\d+, top \d+, edge ')
    Check 'a drag does not open the panel' (-not (Find 'Add a new task' 'Edit'))

    Stop-App
    Start-App
    Check 'the place is kept after a restart' ((Where-Is) -eq $there) "$(Where-Is) / $there"

    $x, $y = Grab
    Post 0x200 0 $x $y; Post 0x201 1 $x $y; Post 0x200 1 ($x + 3) $y; Post 0x202 0 ($x + 3) $y
    Start-Sleep -Milliseconds 1200
    Check 'a press that hardly moves is a click' ([bool](Find 'Add a new task' 'Edit'))
    Check 'nothing went wrong in the log' ((Log) -notmatch ' ERROR ')
}
finally {
    Stop-App
    Start-Sleep -Milliseconds 300
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Place' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "place check FAILED: $failed"; exit 1 }
'place check passed'
