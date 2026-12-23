# While a dialog is open the island goes on moving, and what the brain says when the panel opens is there at once.
# Own copies of the program on temporary data folders, stopped by process id. The real mouse is not used.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$setkey = Join-Path $PSScriptRoot '..\..\tools\ui-tests\setkey.py'
$work = Join-Path $env:TEMP ('ti-dialog-' + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Dialog'
$auto = [Windows.Automation.AutomationElement]
$scope = [Windows.Automation.TreeScope]
$script:failed = 0
function Check([string]$what, [bool]$ok, [string]$detail = '') {
    if ($ok) { "  ok   $what $detail" } else { "  FAIL $what $detail"; $script:failed++ }
}
function Start-App([string]$data, [string[]]$more) {
    $env:TASKISLAND_ROOT = Join-Path $work $data
    Start-Process $exe -ArgumentList (@('--full-motion', '--pop-seconds', '3600') + $more) -PassThru
}
function Stop-App($p) { if (-not $p.HasExited) { Stop-Process -Id $p.Id; $p.WaitForExit(5000) | Out-Null } }
function All($p) {
    $mine = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $p.Id)
    foreach ($top in $auto::RootElement.FindAll($scope::Children, $mine)) {
        $top.FindAll($scope::Descendants, [Windows.Automation.Condition]::TrueCondition)
    }
}
try {
    $dialog = Start-App 'dialog' @('--demo', 'dialog')
    $panel = Start-App 'panel' @()
    Start-Sleep -Seconds 4
    $line = Get-Content (Join-Path $work 'dialog\Logs\*.log') | Select-String 'a dialog was open: (\d+) frames'
    $frames = if ($line) { [int]$line.Matches[0].Groups[1].Value } else { 0 }
    Check 'the island moves while a dialog is open' ($frames -ge 20) "($frames frames)"
    Check 'the program goes on after the dialog' (-not $dialog.HasExited)
    Stop-App $dialog

    Stop-App $panel
    $db = Join-Path $work 'panel\Data\taskisland.db'
    foreach ($row in @('UpdateAsked', 'false'), @('UpdateAskAfter', '2026-01-01T00:00:00')) { & python -I $setkey $db $row[0] $row[1] }
    $panel = Start-App 'panel' @()
    foreach ($i in 1..50) {
        Start-Sleep -Milliseconds 100
        $island = All $panel | Where-Object { $_.Current.Name -like 'TaskIsland: *' } | Select-Object -First 1
        if ($island) { break }
    }
    $island.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 600
    $names = (All $panel | ForEach-Object { $_.Current.Name }) -join '|'
    Check 'the update question is there as soon as the panel is' ($names -like '*Check for new versions*') $(if ($names -notlike '*Check for*') { $names })
}
finally {
    foreach ($p in $dialog, $panel) { if ($p) { Stop-App $p } }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
if ($script:failed) { "$($script:failed) checks failed"; exit 1 }
'dialog check passed'
