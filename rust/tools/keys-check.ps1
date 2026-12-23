# R4.8: the panel by keyboard only: add, tick, edit, reorder, delete, undo. Keys are sent only while TaskIsland is in
# front. Temporary data folder; stops only the program it started.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-keys-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Keys'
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
function Start-App {
    $script:p = Start-Process $exe -ArgumentList '--full-motion', '--pop-seconds', '3600' -PassThru
    foreach ($i in 1..50) {
        Start-Sleep -Milliseconds 100
        $island = All | Where-Object { $_.Current.Name -like 'TaskIsland: *' } | Select-Object -First 1
        if ($island) { break }
    }
    $island.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 900
}
function Stop-App {
    if ($script:p -and -not $script:p.HasExited) { Stop-Process -Id $script:p.Id; $script:p.WaitForExit(5000) | Out-Null }
}
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace Ti -Name Fg -MemberDefinition '[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);'
function Key([string]$keys) {
    $id = 0; [void][Ti.Fg]::GetWindowThreadProcessId([Ti.Fg]::GetForegroundWindow(), [ref]$id)
    if ($id -ne $script:p.Id) { throw 'TaskIsland is not in front; refusing to send keys' }
    [System.Windows.Forms.SendKeys]::SendWait($keys)
    Start-Sleep -Milliseconds 600
}
function Focused { $f = $auto::FocusedElement.Current; '{0} {1}' -f ($f.ControlType.ProgrammaticName -replace 'ControlType\.', ''), $f.Name }
# Tab until the keyboard is on this one.
function TabTo([string]$what) {
    foreach ($i in 1..60) { if ((Focused) -eq $what) { return }; Key "{TAB}" }
    throw "Tab never reached '$what' (at '$(Focused)')"
}
function Order { Sql "select group_concat(Title,'+') from (select Title from Tasks where IsCompleted=0 order by SortOrder, Id)" }
try {
    Start-App
    Stop-App
    Sql "delete from Tasks" | Out-Null
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('CollapseOnClickOutside','false')" | Out-Null
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('SelectedListId','0')" | Out-Null
    Start-App
    "  focus when the panel opens: $(Focused)"

    Key '^1'
    TabTo 'Edit Add a new task'
    Key 'First{ENTER}'
    Key 'Second{ENTER}'
    Check 'add: typing and Enter' ((Order) -eq 'First+Second') (Order)

    TabTo 'CheckBox Second'
    Key '%{UP}'
    Check 'reorder: Alt+Up' ((Order) -eq 'Second+First') (Order)

    TabTo 'CheckBox Second'
    Key '{F2}'
    "  focus in the form: $(Focused)"
    Key '{END} edited{ENTER}'
    Check 'edit: F2, type, Enter' ((Order) -eq 'Second edited+First') (Order)

    TabTo 'CheckBox Second edited'
    Key '{DEL}'
    # The task is only removed from the database when the Undo bar goes, so the list is what is looked at.
    Check 'delete: Delete' ($null -eq (Find 'Second edited' 'CheckBox') -and $null -ne (Find 'First' 'CheckBox')) (Rows)
    TabTo 'Button Undo'
    Key ' '
    Check 'undo: Tab to Undo, Space' ($null -ne (Find 'Second edited' 'CheckBox')) (Rows)

    TabTo 'CheckBox First'
    Key ' '
    Check 'tick: Space' ((Sql "select IsCompleted from Tasks where Title='First'") -eq '1')

    Key '^f'
    Check 'Ctrl+F opens the search' ((Focused) -eq 'Edit Search all lists') (Focused)
    Key '{ESC}'
    Check 'Esc ends the search' ($null -eq (Find 'Search all lists' 'Edit') -and $null -ne (Find 'Add a new task' 'Edit'))
    TabTo 'Edit Add a new task'
    Key 'half typed'
    Key '{ESC}'
    Check 'Esc clears typed text first' ($null -ne (Find 'Add a new task' 'Edit'))
    Key '{ESC}'
    Start-Sleep -Milliseconds 600
    Check 'then Esc closes the panel' ($null -eq (Find 'Add a new task' 'Edit'))
} finally {
    Stop-App
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item "HKCU:\Software\TaskIsland-Test\Keys" -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "$failed check(s) FAILED"; exit 1 }
'keys check passed'
