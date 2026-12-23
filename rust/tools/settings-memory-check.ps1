# R7.5: opening every page of Settings and closing it gives the memory back. Private bytes before and after, the window
# opened from the tray menu by posted messages; runs unseen with tools/hidden.ps1. Temporary folder.
param([switch]$GeneralOnly, [int]$Rounds = 5)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
. (Join-Path $PSScriptRoot '..\..\tools\ui-tests\uia.ps1')
$data = Join-Path $env:TEMP 'ti-memory-check'
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Memory'
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
'@
function Of([string]$class) {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, $class, [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { return $h }
        $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -eq $script:TIProc.Id) { return $h }
    }
}
function MB { $script:TIProc.Refresh(); [math]::Round($script:TIProc.PrivateMemorySize64 / 1MB, 1) }
function Open-Settings {
    # The tray icon's right click, then the menu entry "Settings..." by its place from the bottom (Exit is last).
    [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x464, [IntPtr]1, [IntPtr]0x205)
    Start-Sleep -Milliseconds 900
    foreach ($key in 0x26, 0x26, 0x0D) { [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x100, [IntPtr]$key, [IntPtr]1); Start-Sleep -Milliseconds 150 }
    foreach ($i in 1..50) { if ((Of 'TaskIsland.Settings') -ne [IntPtr]::Zero) { return $true }; Start-Sleep -Milliseconds 100 }
    $false
}
$p = Start-Process $exe -ArgumentList '--pop-seconds', '3600' -PassThru
$null = $p.Handle
$script:TIProc = $p
$failed = 0
try {
    Start-Sleep -Seconds 8
    "  info after the start: $(MB) MB"
    # The tray menu loads parts of Windows of its own the first time; it is not Settings, so it is opened and closed first.
    [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x464, [IntPtr]1, [IntPtr]0x205)
    Start-Sleep -Milliseconds 900
    [void][Ti.Win]::PostMessage((Of 'TaskIsland.Main'), 0x100, [IntPtr]27, [IntPtr]1)
    Start-Sleep -Seconds 3
    $start = MB
    "  info before the first opening: $start MB"
    $after = @()
    foreach ($round in 1..$Rounds) {
        if (-not (Open-Settings)) { throw 'Settings did not open from the tray menu' }
        Start-Sleep -Milliseconds 800
        # The pages are pressed in the sidebar with posted mouse messages (Appearance .. About, then General).
        if (-not $GeneralOnly) {
            foreach ($y in 111, 148, 186, 223, 261, 73, 261) {
                $at = [IntPtr](($y -shl 16) -bor 60)
                [void][Ti.Win]::PostMessage((Of 'TaskIsland.Settings'), 0x201, [IntPtr]1, $at)
                [void][Ti.Win]::PostMessage((Of 'TaskIsland.Settings'), 0x202, [IntPtr]::Zero, $at)
                Start-Sleep -Milliseconds 400
            }
        }
        $open = MB
        [void][Ti.Win]::PostMessage((Of 'TaskIsland.Settings'), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
        Start-Sleep -Seconds 4
        $now = MB
        $after += $now
        "  info round ${round}: open $open MB, closed $now MB"
    }
    $first = [math]::Round($after[0] - $start, 1)
    $rest = [math]::Round($after[-1] - $after[0], 1)
    "  info first opening and closing: +$first MB; from the first closing to the last: +$rest MB"
    if (-not $GeneralOnly) {
        if (-not (Open-Settings)) { throw 'Settings did not open again' }
        [void][Ti.Win]::PostMessage((Of 'TaskIsland.Settings'), 0x201, [IntPtr]1, [IntPtr]((261 -shl 16) -bor 60))
        [void][Ti.Win]::PostMessage((Of 'TaskIsland.Settings'), 0x202, [IntPtr]::Zero, [IntPtr]((261 -shl 16) -bor 60))
        Start-Sleep -Seconds 1
        if (Find-TI 'Check for updates' 'Button') { '  ok   the posted clicks do change pages' } else { '  FAIL the posted clicks did not reach the About page'; $failed++ }
    }
    if ([math]::Abs($first) -le 3) { '  ok   closing brings memory back to within 3 MB' } else { "  FAIL the first closing leaves $first MB"; $failed++ }
    if ($rest -le 3) { '  ok   it does not grow with each opening' } else { "  FAIL grows: $rest MB"; $failed++ }
}
catch { "  FAIL stopped: $_"; $failed++ }
finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Memory' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\TASKISLAND_ROOT, Env:\TASKISLAND_RUNKEY -ErrorAction SilentlyContinue
}
if ($failed) { "memory check: $failed failure(s)"; exit 1 } else { 'memory check: all passed' }
