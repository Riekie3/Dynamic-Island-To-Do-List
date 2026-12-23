# The native DLL gives the same answers as normal .NET. Needs check.ps1 to have built the brain and the scenarios.
$ErrorActionPreference = 'Stop'
$rust = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$repo = Split-Path $rust -Parent
$work = Join-Path $env:TEMP 'taskisland-parity'
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
$fixture = Join-Path $repo 'tests\TaskIsland.Data.Tests\Fixtures\taskisland-1.1.0.db'
foreach ($side in 'managed', 'native') {
    New-Item -ItemType Directory -Force (Join-Path $work "$side\Data") | Out-Null
    Copy-Item $fixture (Join-Path $work "$side\Data\taskisland.db")
}
dotnet run --project $PSScriptRoot -c Release -- (Join-Path $work 'managed') (Join-Path $work 'managed.txt')
if ($LASTEXITCODE -ne 0) { throw 'the normal .NET side failed' }
$env:TASKISLAND_PARITY_OUT = Join-Path $work 'native.txt'
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Scenarios'
try {
    & (Join-Path $rust 'target\debug\examples\scenarios.exe') '_parity' (Join-Path $work 'native')
    if ($LASTEXITCODE -ne 0) { throw 'the native side failed' }
} finally { Remove-Item Env:\TASKISLAND_PARITY_OUT }
$a = [IO.File]::ReadAllLines((Join-Path $work 'managed.txt'))
$b = [IO.File]::ReadAllLines((Join-Path $work 'native.txt'))
$different = 0
for ($i = 0; $i -lt [Math]::Max($a.Count, $b.Count); $i++) {
    if ($a[$i] -cne $b[$i]) {
        $different++
        if ($different -le 15) { "differs at line $($i + 1):"; "  .NET:   $($a[$i])"; "  native: $($b[$i])" }
    }
}
"$($a.Count) answers from .NET, $($b.Count) from the DLL, $different different"
if ($different) { exit 1 }
