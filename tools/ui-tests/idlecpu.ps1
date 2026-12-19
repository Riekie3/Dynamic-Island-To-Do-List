# Idle CPU of a Release build with the panel closed (docs/V1.2-BUILD.md, F7 and H2). Temporary data folder.
# usage: idlecpu.ps1 -Exe <path to TaskIsland.exe> -Name <label> [-Seconds 300] [-Focus]
# -Focus: a 60-minute focus session is already saved in the database, so the island shows the focus pill.
# Prints the CPU time the process used over the window, as a share of one core, and its memory. Keep the mouse away from the
# top of the screen while it runs.
param([Parameter(Mandatory)][string]$Exe, [string]$Name = 'run', [int]$Seconds = 300, [switch]$Focus)
$sp = $PSScriptRoot
$root = "$env:TEMP\TaskIslandIdle-$Name"
if (Test-Path $root) { Remove-Item $root -Recurse -Force }
$env:TASKISLAND_ROOT = $root
$p = Start-Process $Exe -PassThru; Start-Sleep -Seconds 4; Stop-Process -Id $p.Id -Force; Start-Sleep -Milliseconds 800
if ($Focus) { python -I "$sp\seed_idlefocus.py" "$root\Data\taskisland.db" | Out-Null }
$p = Start-Process $Exe -PassThru
Start-Sleep -Seconds 20   # start-up work and the first prewarm are over
$x = Get-Process -Id $p.Id
$cpu0 = $x.TotalProcessorTime.TotalMilliseconds; $t0 = Get-Date
Start-Sleep -Seconds $Seconds
$x.Refresh()
$cpu1 = $x.TotalProcessorTime.TotalMilliseconds; $secs = ((Get-Date) - $t0).TotalSeconds
$used = $cpu1 - $cpu0
"{0,-14} cpu {1,8:N1} ms over {2:N0} s = {3:N4} % of one core; {4:N1} MB private, {5:N1} MB working set, {6} threads" -f $Name, $used, $secs, ($used / ($secs * 10)), ($x.PrivateMemorySize64 / 1MB), ($x.WorkingSet64 / 1MB), $x.Threads.Count
Stop-Process -Id $p.Id -Force
