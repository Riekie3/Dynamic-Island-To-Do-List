# Makes a trial copy of TaskIsland that runs on a COPY of your tasks, so you can try a new build without risk.
#   powershell -File tools\trial.ps1
# 1. builds with publish.ps1 (skip with -NoBuild when publish\win-x64 is already up to date),
# 2. makes publish\trial\ with its own data folder (publish\trial\data), never the real %LocalAppData%\TaskIsland,
# 3. copies the NEWEST taskisland-*.db backup of the real Backups folder into it (read only: the live database file and the
#    real app are never touched),
# 4. writes "Start trial.cmd", which sets TASKISLAND_ROOT and starts the trial copy.
# Close the real TaskIsland before you start the trial: both would use the same shortcut key and the same place on screen.
param(
    [string]$BackupsDir = (Join-Path $env:LOCALAPPDATA 'TaskIsland\Backups'),
    [string]$AppDir,
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (-not $AppDir) { $AppDir = Join-Path $root 'publish\win-x64' }
if (-not $NoBuild) { & (Join-Path $PSScriptRoot 'publish.ps1'); if ($LASTEXITCODE -ne 0) { throw 'publish failed' } }
if (-not (Test-Path (Join-Path $AppDir 'TaskIsland.exe'))) { throw "No TaskIsland.exe in $AppDir. Run without -NoBuild." }

$latest = if (Test-Path $BackupsDir) {
    Get-ChildItem $BackupsDir -Filter 'taskisland-*.db' -File | Sort-Object LastWriteTime -Descending | Select-Object -First 1
}
if (-not $latest) { throw "No taskisland-*.db backup found in $BackupsDir. Open the real app once so it makes a daily backup." }

$trial = Join-Path $root 'publish\trial'
# Keep the trial's own data between runs only when asked: a fresh copy of your tasks each time is the point.
if (Test-Path $trial) { Remove-Item $trial -Recurse -Force }
$app = Join-Path $trial 'app'
$dataDir = Join-Path $trial 'data\Data'
New-Item -ItemType Directory -Force $app, $dataDir | Out-Null
Copy-Item (Join-Path $AppDir '*') $app -Recurse -Force
Copy-Item $latest.FullName (Join-Path $dataDir 'taskisland.db')

$cmd = @'
@echo off
rem Trial copy of TaskIsland on a COPY of your tasks (see tools\trial.ps1). Close the real TaskIsland first.
set TASKISLAND_ROOT=%~dp0data
start "" "%~dp0app\TaskIsland.exe"
'@
Set-Content -Path (Join-Path $trial 'Start trial.cmd') -Value $cmd -Encoding ASCII

Write-Host "Trial ready: $trial"
Write-Host "Your tasks copied from: $($latest.Name) ($($latest.LastWriteTime))"
Write-Host "1. Close the real TaskIsland (tray icon, Exit).  2. Double-click 'Start trial.cmd' in that folder."
Write-Host "Changes in the trial are thrown away the next time you run this script; your real data is not touched."
