# The island goes to the same place in both apps: for four saved positions, the brain's "island placed" line and the
# C# app's on the same data folder are compared. Build first (check.ps1 and dotnet build).
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $rust -Parent
$work = Join-Path $env:TEMP 'taskisland-place'
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Scenarios'
$exe = Join-Path $repo 'src\TaskIsland.App\bin\Debug\net10.0-windows\TaskIsland.exe'

function Get-Placed([string]$Root) {
    Get-ChildItem (Join-Path $Root 'Logs') -Filter *.log | Get-Content -Encoding UTF8 |
        Where-Object { $_ -match 'island placed on' } | ForEach-Object { $_ -replace '^.*?island placed', 'island placed' }
}

$different = 0
foreach ($case in @(
        @{ Name = 'top middle'; Value = '0,0' }, @{ Name = 'left edge'; Value = '-10000,300' },
        @{ Name = 'bottom edge'; Value = '0,100000' }, @{ Name = 'free'; Value = '200,300' })) {
    $root = Join-Path $work ($case.Name -replace ' ', '-')
    $env:TASKISLAND_PLACE = $case.Value
    try { & (Join-Path $rust 'target\debug\examples\scenarios.exe') '_place' $root | Out-Null }
    finally { Remove-Item Env:\TASKISLAND_PLACE }
    if ($LASTEXITCODE -ne 0) { throw "the brain failed for $($case.Name)" }
    $brain = @(Get-Placed $root)[-1]
    Remove-Item (Join-Path $root 'Logs') -Recurse -Force
    $env:TASKISLAND_ROOT = $root
    try { $p = Start-Process $exe -ArgumentList '--startup' -PassThru }
    finally { Remove-Item Env:\TASKISLAND_ROOT }
    $app = $null
    for ($i = 0; $i -lt 100 -and -not $app; $i++) {
        Start-Sleep -Milliseconds 100
        if (Test-Path (Join-Path $root 'Logs')) { $app = @(Get-Placed $root)[0] }
    }
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force; $p.WaitForExit() }
    "--- $($case.Name)"; "  C#:    $app"; "  brain: $brain"
    if (-not $app -or $app -cne $brain) { $different++ }
}
"$different of 4 different"
if ($different) { exit 1 }
