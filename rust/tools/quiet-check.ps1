# R5.7: at rest (panel closed, Companion off) nothing happens for 60 seconds: no picture, no repeating timer, and the
# brain is woken only for planned one-shots. A test build writes a line for each (TASKISLAND_TRACE). Nothing is clicked,
# so it can run on a hidden screen. Temporary data folder; stops only the program it started. Takes about 80 seconds.
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-quiet-" + [guid]::NewGuid().ToString('N'))
$trace = Join-Path $data 'trace.txt'
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Quiet'
$p = $null
try {
    $p = Start-Process $exe -ArgumentList '--pop-seconds', '3600' -PassThru
    Start-Sleep -Seconds 4
    Stop-Process -Id $p.Id; $p.WaitForExit(5000) | Out-Null
    python -I "$seeds\setkey.py" (Join-Path $data 'Data\taskisland.db') Companion Off
    $env:TASKISLAND_TRACE = $trace
    $p = Start-Process $exe -ArgumentList '--full-motion', '--pop-seconds', '3600' -PassThru
    # The start's own pictures, and Efficiency mode 10 seconds after the island has come to rest.
    Start-Sleep -Seconds 18
    $before = @(Get-Content $trace).Count
    Start-Sleep -Seconds 60
    $new = @(Get-Content $trace | Select-Object -Skip $before)
    "  lines before the quiet minute: $before; during it: $($new.Count)"
    if ($new.Count) { $new | Group-Object | ForEach-Object { "    $($_.Count) x $($_.Name)" } }
    $frames = @($new | Where-Object { $_ -eq 'frame' }).Count
    $timers = @($new | Where-Object { $_ -like 'timer *' }).Count
    $pumps = @($new | Where-Object { $_ -like 'pump*' }).Count
    $running = @(Get-Content $trace | Where-Object { $_ -like 'timer frames *' } | Select-Object -Last 1) -eq 'timer frames on'
    if ($frames -or $timers -or $running -or $pumps -gt 2) { "quiet check FAILED: $frames frames, $timers timer changes, $pumps wakes, frame timer running: $running"; exit 1 }
    "quiet check passed: no frame, no repeating timer, $pumps wake(s) in 60 s"
}
finally {
    Remove-Item Env:\TASKISLAND_TRACE -ErrorAction SilentlyContinue
    if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id; $p.WaitForExit(5000) | Out-Null }
    Start-Sleep -Milliseconds 300
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Quiet' -Recurse -Force -ErrorAction SilentlyContinue
}
