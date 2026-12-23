# R4.3: the task rows, driven by screen-reader names only (the row parts of tools/ui-tests/steps.ps1 and
# today_search.ps1). Temporary data folder; stops only the program it started.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-rows-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Rows'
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
try {
    Start-App
    Stop-App
    python -I (Join-Path $seeds 'seed_today.py') $db | Out-Null
    python -I (Join-Path $seeds 'seed_steps.py') $db | Out-Null
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('CollapseOnClickOutside','false')" | Out-Null
    # The made-up tasks are late by now: without this a reminder covers the island at start.
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('RemindersEnabled','false')" | Out-Null
    Start-App

    Check 'All shows the open tasks' ((Rows) -like '*Pay rent*' -and (Rows) -like '*Plan holiday*') (Rows)
    Press 'Today'
    Check 'Today shows late and due-today tasks only' ((Rows) -eq 'Late report,Pay rent') (Rows)
    Check 'Overdue heading is there' ($null -ne (Find 'Overdue'))
    Press 'All'

    Check 'Pay rent has a steps button, 1 of 3' ($null -ne (Find 'Steps, 1 of 3 done' 'Button'))
    Check 'steps are folded at the start' ($null -eq (Find 'Step b' 'CheckBox'))
    Press 'Steps, 1 of 3 done'
    Check 'pressing it unfolds the steps' ($null -ne (Find 'Step b' 'CheckBox'))
    Tick 'Step b'
    Check 'ticking a step saves it' ((Sql "select IsDone from Steps where Title='Step b'") -eq '1')
    Check 'the count updates' ($null -ne (Find 'Steps, 2 of 3 done' 'Button'))
    Press 'Steps, 2 of 3 done'
    Check 'pressing again folds them' ($null -eq (Find 'Step b' 'CheckBox'))

    Tick 'Plan holiday'
    Check 'ticking a task saves it' ((Sql "select IsCompleted from Tasks where Title='Plan holiday'") -eq '1')
    Start-Sleep -Seconds 4
    Check 'the ticked row leaves the Active list' ((Rows) -notlike '*Plan holiday*') (Rows)

    $before = @(All | Where-Object { $_.Current.Name -eq 'Delete task' }).Count
    $delete = All | Where-Object { $_.Current.Name -eq 'Delete task' } | Select-Object -First 1
    $delete.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Seconds 2
    $after = @(All | Where-Object { $_.Current.Name -eq 'Delete task' }).Count
    Check 'Delete takes the row away' ($after -eq $before - 1) "$before -> $after"
    Check 'the program is still running' (-not $script:p.HasExited)
}
finally {
    Stop-App
    Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
}
if ($failed) { "$failed checks failed"; exit 1 }
'rows check passed'
