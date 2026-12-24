# R6.1, R6.2: the tray icon's clicks and menu, Exit, and the end of the Windows session. The messages Windows sends for
# the mouse on the icon are posted to the program, so the real mouse is not used and it can run on a hidden screen
# (tools/hidden.ps1). Temporary data folder; stops only the program it started.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-tray-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Tray'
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
Add-Type -Namespace Ti -Name Menu -MemberDefinition @'
[DllImport("user32.dll")] public static extern System.IntPtr SendMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetMenuItemCount(System.IntPtr menu);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(System.IntPtr menu, uint item, System.Text.StringBuilder s, int n, uint flags);
[DllImport("user32.dll")] public static extern uint GetMenuState(System.IntPtr menu, uint item, uint flags);
'@
# A window of the program by its class (the menu's own window has the class #32768).
function Of([string]$class) {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, $class, [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { return $h }
        $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -eq $script:p.Id) { return $h }
    }
}
# What the mouse does to the tray icon: the message Windows sends the program for it.
function Tray([int]$mouse) { [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x464, [IntPtr]1, [IntPtr]$mouse); Start-Sleep -Milliseconds 900 }
function Click-Tray { Tray 0x202 }
function Menu-Items {
    $w = Of '#32768'
    if ($w -eq [IntPtr]::Zero) { return @() }
    $menu = [Ti.Menu]::SendMessage($w, 0x1E1, [IntPtr]::Zero, [IntPtr]::Zero)
    foreach ($i in 0..([Ti.Menu]::GetMenuItemCount($menu) - 1)) {
        $s = New-Object System.Text.StringBuilder 200
        [void][Ti.Menu]::GetMenuStringW($menu, $i, $s, 200, 0x400)
        if ($s.Length) { $grey = [Ti.Menu]::GetMenuState($menu, $i, 0x400) -band 1; if ($grey) { "$s (grey)" } else { "$s" } }
    }
}
# Opens the menu and picks by moving down to it, as the keyboard would.
function Pick([string]$item) {
    Tray 0x205
    $items = @(Menu-Items)
    $at = [array]::IndexOf($items, $item)
    if ($at -lt 0) { Check "the menu has $item" $false ($items -join ', '); Key 0x1B; return }
    foreach ($i in 0..$at) { Key 0x28 }
    Key 0x0D
    Start-Sleep -Milliseconds 700
}
function Key([int]$vk) { [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x100, [IntPtr]$vk, [IntPtr]1); Start-Sleep -Milliseconds 120 }
function Log { Get-Content (Join-Path $data 'Logs\*.log') -Raw }
function Open { [bool](Find 'Add a new task' 'Edit') }
function Shown { [Ti.Menu2]::IsWindowVisible((Window)) }
Add-Type -Namespace Ti -Name Menu2 -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);'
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
    Check 'the tray icon is asked for' ((Log) -match 'tray icon shown|tray icon could not be added')

    Click-Tray
    Check 'a click opens the panel' (Open)
    Click-Tray
    Check 'a second click closes it' (-not (Open))
    Tray 0x202; Tray 0x203; Tray 0x202
    Check 'a double-click opens it and it stays open' (Open)
    Click-Tray
    Check 'and a click closes it again' (-not (Open))

    Tray 0x205
    $items = @(Menu-Items)
    Check 'the menu' (($items -join '|') -eq ('Open TaskIsland|Expand|Hide|Pause visibility|Settings' + [char]0x2026 + '|Exit')) ($items -join '|')
    Key 0x1B

    Pick 'Hide'
    Check 'Hide hides the island' (-not (Shown))
    Pick 'Show'
    Check 'Show brings it back' (Shown)
    Pick 'Pause visibility'
    Check 'Pause hides it' (-not (Shown))
    Tray 0x205
    Check 'while paused Show/Hide is grey and Resume is offered' (@(Menu-Items) -contains 'Hide (grey)' -and @(Menu-Items) -contains 'Resume visibility') (@(Menu-Items) -join '|')
    Key 0x1B
    Pick 'Resume visibility'
    Check 'Resume brings it back' (Shown)
    Pick 'Expand'
    Check 'Expand opens the panel' (Open)
    Pick 'Collapse'
    Check 'Collapse closes it' (-not (Open))
    Pick 'Expand'
    Press 'More options'
    Press 'Settings' 'MenuItem'
    Start-Sleep -Milliseconds 800
    Check 'Settings in the panel menu closes the panel and opens the window' (-not (Open) -and (Of 'TaskIsland.Settings') -ne [IntPtr]::Zero)
    [void][Ti.Win]::PostMessage((Of 'TaskIsland.Settings'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 600
    Check 'the log names what was done' ((Log) -match 'notch hidden by the user' -and (Log) -match 'visibility resumed')

    # The shortcut, and lock and unlock, as Windows tells them to the program.
    function Tell([int]$m, [int]$w) { [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), $m, [IntPtr]$w, [IntPtr]::Zero); Start-Sleep -Milliseconds 1200 }
    Tell 0x312 0x7A01
    Check 'the shortcut opens the panel' (Open)
    Tell 0x312 0x7A01
    Check 'and closes it' (-not (Open))
    Click-Tray
    Tell 0x2B1 7
    Check 'locking the PC closes the panel' (-not (Open))
    Tell 0x2B1 8
    Check 'unlocking is noticed and the island is there' ((Log) -match 'session: SessionUnlock' -and (Log) -match 'recovery done' -and (Shown))

    Pick 'Exit'
    Check 'Exit ends the program' ($script:p.WaitForExit(5000))
    Check 'saying so in the log' ((Log) -match 'exit requested' -and (Log) -match 'exited \(code 0\)')
    Check 'nothing went wrong in the log' ((Log) -notmatch ' ERROR ')

    # Windows shutting down: the program saves and ends by itself.
    Start-App
    [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x16, [IntPtr]1, [IntPtr]::Zero)
    Check 'the end of the Windows session ends it' ($script:p.WaitForExit(5000))
    Check 'after saving' (@([regex]::Matches((Log), 'exited \(code 0\)')).Count -eq 2)
}
finally {
    Stop-App
    Start-Sleep -Milliseconds 300
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Tray' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "tray check FAILED: $failed"; exit 1 }
'tray check passed'
