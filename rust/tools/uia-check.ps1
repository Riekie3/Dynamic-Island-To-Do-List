# R2.8: finds the island the way a screen reader does (UI Automation), presses it, and finds the panel.
# Starts the built Debug program on a temporary data folder and stops it again (by its own process id).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$data = Join-Path $env:TEMP ("ti-uia-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Uia'
$auto = [Windows.Automation.AutomationElement]
$p = Start-Process $exe -ArgumentList '--full-motion' -PassThru
$failed = 0
function Test-That([string]$what, [bool]$ok) {
    if ($ok) { "  ok   $what" } else { "  FAIL $what"; $script:failed++ }
}
function Find-Named($parent, $scope, [string]$pattern) {
    foreach ($i in 1..50) {
        $all = $parent.FindAll($scope, [Windows.Automation.Condition]::TrueCondition)
        foreach ($e in $all) {
            if ($e.Current.ProcessId -eq $p.Id -and $e.Current.Name -like $pattern) { return $e }
        }
        Start-Sleep -Milliseconds 100
    }
}
try {
    Start-Sleep -Seconds 2
    $window = Find-Named $auto::RootElement ([Windows.Automation.TreeScope]::Children) 'TaskIsland'
    Test-That 'the island window is found by the name TaskIsland' ($null -ne $window)
    $island = Find-Named $window ([Windows.Automation.TreeScope]::Descendants) 'TaskIsland: *'
    Test-That "the island says what it shows: '$($island.Current.Name)'" ($null -ne $island)
    $box = $island.Current.BoundingRectangle
    Test-That "it has a place on the screen: $([int]$box.Width) x $([int]$box.Height)" ($box.Width -gt 50 -and $box.Height -gt 20)
    $island.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    $panel = Find-Named $window ([Windows.Automation.TreeScope]::Descendants) 'TaskIsland: to-do panel'
    Test-That 'pressing it opens the panel' ($null -ne $panel)
}
finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id }
    $p.WaitForExit(5000) | Out-Null
    Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
}
if ($failed) { "$failed checks failed"; exit 1 }
'screen reader check passed'
