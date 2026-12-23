# Starts the C# app and the brain on the same kind of new data folder and compares their logs, line by line, without
# times, process ids and folders. Both run with --startup. Build first (check.ps1 and dotnet build).
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $rust -Parent
$work = Join-Path $env:TEMP 'taskisland-logs'
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Scenarios'

function Get-Lines([string]$Root) {
    Get-ChildItem (Join-Path $Root 'Logs') -Filter *.log | Get-Content -Encoding UTF8 |
        Where-Object { $_ -match '^\d{4}-' } |
        ForEach-Object {
            ($_ -replace '^\S+ \S+ ', '' -replace '\bpid \d+', 'pid #' -replace [regex]::Escape($Root), '<root>' `
                -replace '(HKCU\\\S+).*', '$1' -replace '-\d{8}-\d{6}\S*\.db', '-<time>.db')
        }
}

function Run([string]$Exe, [string[]]$AppArgs, [string]$Root) {
    $env:TASKISLAND_ROOT = $Root
    try { $p = Start-Process $Exe -ArgumentList $AppArgs -PassThru -NoNewWindow }
    finally { Remove-Item Env:\TASKISLAND_ROOT }
    for ($i = 0; $i -lt 100; $i++) {
        $log = Join-Path $Root 'Logs\*.log'
        if ((Test-Path $log) -and (Select-String -Path $log -Pattern 'INFO\s+started' -Quiet)) { break }
        Start-Sleep -Milliseconds 100
    }
    Start-Sleep -Milliseconds 800
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
}

$cs = Join-Path $work 'csharp'
$rs = Join-Path $work 'brain'
Run (Join-Path $repo 'src\TaskIsland.App\bin\Debug\net10.0-windows\TaskIsland.exe') @('--startup') $cs
# The scenario program doubles as a small host for the brain.
Run (Join-Path $rust 'target\debug\examples\scenarios.exe') @('_log_start', "`"$rs`"") $rs
'--- C# app'; $a = Get-Lines $cs; $a
'--- brain';  $b = Get-Lines $rs; $b
