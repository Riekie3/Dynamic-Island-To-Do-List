# R4.2: adds a task using only the names a screen reader sees. Starts the built Debug program on a temporary data
# folder and stops it again (by its own process id).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$data = Join-Path $env:TEMP ("ti-quickadd-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\QuickAdd'
$auto = [Windows.Automation.AutomationElement]
$scope = [Windows.Automation.TreeScope]
$p = Start-Process $exe -ArgumentList '--full-motion' -PassThru
$failed = 0
function Test-That([string]$what, [bool]$ok) {
    if ($ok) { "  ok   $what" } else { "  FAIL $what"; $script:failed++ }
}
# The element with this name in our own window or pop-ups; waits up to 5 s.
function Find-Ours([string]$name, [int]$tries = 50) {
    foreach ($i in 1..$tries) {
        $mine = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $p.Id)
        foreach ($top in $auto::RootElement.FindAll($scope::Children, $mine)) {
            $named = New-Object Windows.Automation.PropertyCondition($auto::NameProperty, $name)
            $found = $top.FindFirst($scope::Descendants, $named)
            if ($found) { return $found }
        }
        Start-Sleep -Milliseconds 100
    }
}
function Press($element) { $element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Box-Text { (Find-Ours 'Add a new task').GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value }
try {
    Start-Sleep -Seconds 2
    $island = $null
    foreach ($i in 1..50) {
        $mine = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $p.Id)
        foreach ($top in $auto::RootElement.FindAll($scope::Children, $mine)) {
            foreach ($e in $top.FindAll($scope::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
                if ($e.Current.Name -like 'TaskIsland: *') { $island = $e }
            }
        }
        if ($island) { break }
        Start-Sleep -Milliseconds 100
    }
    Press $island
    $box = Find-Ours 'Add a new task'
    Test-That 'the add box is found by its name' ($null -ne $box)
    $box.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('Call Ali tomorrow 3pm')
    Start-Sleep -Milliseconds 400
    Test-That 'the words are in the box' ((Box-Text) -eq 'Call Ali tomorrow 3pm')
    Test-That 'the date was understood' ($null -ne (Find-Ours 'Ignore the date' 10))
    Press (Find-Ours 'Add task')
    Start-Sleep -Milliseconds 500
    Test-That 'the box is empty after adding' ((Box-Text) -eq '')
    Test-That 'the date line is gone' ($null -eq (Find-Ours 'Ignore the date' 3))
    Press (Find-Ours 'Add task')
    Start-Sleep -Milliseconds 300
    Test-That 'adding nothing keeps the program running' (-not $p.HasExited)
}
finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
    $p.WaitForExit(5000) | Out-Null
}
$rows = & python -I -c "import sqlite3,sys; print(*sqlite3.connect(sys.argv[1]).execute(\`"select Title, DueDate is not null and DueHasTime = 1 from Tasks where Title like 'Call Ali%'\`"), sep='')" (Join-Path $data 'Data\taskisland.db')
Test-That "the task is saved once, without the date words, with a due time: $rows" ($rows -eq "('Call Ali', 1)")
Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
if ($failed) { "$failed checks failed"; exit 1 }
'quick add check passed'
