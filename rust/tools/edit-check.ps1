# R4.4: the edit form, used as a person would: screen-reader names to press, the keyboard to type. Sends keys only
# while its own window is in front. Temporary data folder; stops only the program it started.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type -Namespace TI -Name Fg -MemberDefinition '[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);'
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-edit-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Edit'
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
function Named([string]$name) { @(All | Where-Object { $_.Current.Name -eq $name }) }
function Press([string]$name) {
    $e = Named $name | Select-Object -First 1
    if (-not $e) { throw "not found: '$name'" }
    $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 600
}
function Keys([string]$keys) {
    $front = 0
    [void][TI.Fg]::GetWindowThreadProcessId([TI.Fg]::GetForegroundWindow(), [ref]$front)
    if ($front -ne $script:p.Id) { throw 'TaskIsland is not in front; refusing to send keys' }
    [System.Windows.Forms.SendKeys]::SendWait($keys)
    Start-Sleep -Milliseconds 600
}
function Value($element) { $element.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value }
function Steps { (Named 'Step' | ForEach-Object { Value $_ }) -join '/' }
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
# The rows come in the order of the list: the first "Edit task" is the first row's.
function Edit-First { Press 'Edit task' }
try {
    Start-App
    Stop-App
    python -I (Join-Path $seeds 'seed_today.py') $db | Out-Null
    Sql "delete from Tasks where Title <> 'Buy milk'" | Out-Null
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('CollapseOnClickOutside','false')" | Out-Null
    Start-App

    Edit-First
    Check 'the form is open with the title' ((Value (Named 'Task title' | Select-Object -First 1)) -eq 'Buy milk')
    Keys 'Buy oat milk'
    Check 'the title box had the keyboard, all of it selected' ((Value (Named 'Task title' | Select-Object -First 1)) -eq 'Buy oat milk')

    Press 'Add a step'
    Keys 'Get bread'
    Keys '{ENTER}'
    Check 'Enter in a step adds the next one' ((Named 'Step').Count -eq 2 -and (Named 'Save task').Count -eq 1) (Steps)
    Keys 'Get eggs'
    Keys '{ENTER}'
    Keys '{ENTER}'
    Check 'Enter in an empty step adds nothing' ((Named 'Step').Count -eq 3) (Steps)
    Keys '{BACKSPACE}'
    Check 'Backspace in an empty step removes it' ((Steps) -eq 'Get bread/Get eggs') (Steps)
    Keys 'x'
    Check 'the keyboard went to the step before' ((Steps) -eq 'Get bread/Get eggsx') (Steps)
    Keys '{BACKSPACE}'
    Keys '%{UP}'
    Check 'Alt+Up moves the step' ((Steps) -eq 'Get eggs/Get bread') (Steps)

    Press 'Due date'
    Check 'the date pop-up opens' ((Named 'Due tomorrow').Count -eq 1)
    Press 'Due tomorrow'
    Check 'picking a date closes it' ((Named 'Due tomorrow').Count -eq 0)
    Press 'Priority High'
    Press 'Repeat Monthly'
    Press 'List Office Work'
    Press 'Save task'
    Start-Sleep -Milliseconds 500
    Check 'the form closes on Save' ((Named 'Save task').Count -eq 0)
    $task = Sql "select Title, ListId, Priority, RepeatRule, substr(DueDate,1,10) from Tasks"
    $tomorrow = (Get-Date).AddDays(1).ToString('yyyy-MM-dd')
    Check 'title, list, priority, repeat and date are saved' ($task -eq "Buy oat milk|2|0|Monthly|$tomorrow") $task
    $saved = Sql "select group_concat(Title,'/') from (select Title from Steps order by SortOrder)"
    Check 'steps are saved in their order' ($saved -eq 'Get eggs/Get bread') $saved

    Edit-First
    Keys 'Never saved'
    Press 'Cancel edit'
    Check 'Cancel drops the change' ((Sql 'select Title from Tasks') -eq 'Buy oat milk')
    Edit-First
    Keys '{ESC}'
    Check 'Esc closes the form, the panel stays' ((Named 'Save task').Count -eq 0 -and (Named 'Add a new task').Count -eq 1)
    Edit-First
    Keys 'Saved by Enter{ENTER}'
    Check 'Enter in the title saves' ((Sql 'select Title from Tasks') -eq 'Saved by Enter') (Sql 'select Title from Tasks')
    Check 'the program is still running' (-not $script:p.HasExited)
}
finally {
    Stop-App
    Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
}
if ($failed) { "$failed checks failed"; exit 1 }
'edit check passed'
