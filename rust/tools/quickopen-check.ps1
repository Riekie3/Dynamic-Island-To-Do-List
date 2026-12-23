# R5.3: the panel is opened (a click posted to the island) and closed (WM_CLOSE, as Alt+F4 does) 20 times at random
# moments, so that moves are often turned round half way. The window must end small when closed and large when open.
# Posted messages only: the real mouse and keyboard are not used. Temporary data folder; stops only what it started.
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$data = Join-Path $env:TEMP ("ti-open-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\QuickOpen'
$failed = 0
function Check([string]$what, [bool]$ok, [string]$detail = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $detail"; $script:failed++ }
}
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, out RECT r);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out int pid);
'@
[void][Ti.Win]::SetProcessDPIAware()
$p = Start-Process $exe -ArgumentList '--full-motion', '--pop-seconds', '3600' -PassThru
try {
    $window = [IntPtr]::Zero
    foreach ($i in 1..60) {
        Start-Sleep -Milliseconds 100
        $h = [IntPtr]::Zero
        do {
            $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, 'TaskIsland.Island', [NullString]::Value)
            $owner = 0
            if ($h -ne [IntPtr]::Zero) { [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner) }
        } while ($h -ne [IntPtr]::Zero -and $owner -ne $p.Id)
        if ($h -ne [IntPtr]::Zero) { $window = $h; break }
    }
    if ($window -eq [IntPtr]::Zero) { throw 'the island window was not found' }
    Start-Sleep -Seconds 2
    function Size { $r = New-Object Ti.Win+RECT; [void][Ti.Win]::GetWindowRect($window, [ref]$r); "$($r.Right - $r.Left)x$($r.Bottom - $r.Top)" }
    # The middle of the small island: near the top, in the middle of the window.
    function Open-It {
        $r = New-Object Ti.Win+RECT; [void][Ti.Win]::GetWindowRect($window, [ref]$r)
        $at = [IntPtr]((12 -shl 16) -bor [int](($r.Right - $r.Left) / 2))
        [void][Ti.Win]::PostMessage($window, 0x200, [IntPtr]::Zero, $at)
        [void][Ti.Win]::PostMessage($window, 0x201, [IntPtr]1, $at)
        [void][Ti.Win]::PostMessage($window, 0x202, [IntPtr]::Zero, $at)
    }
    function Close-It { [void][Ti.Win]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
    $small = Size
    Open-It; Start-Sleep -Milliseconds 900
    $large = Size
    Check "a click opens it ($small to $large)" ($large -ne $small)
    Close-It; Start-Sleep -Milliseconds 900
    Check 'WM_CLOSE closes the panel and the program stays' ((Size) -eq $small -and -not $p.HasExited) (Size)
    $seed = Get-Random -Maximum 100000
    $null = Get-Random -SetSeed $seed
    foreach ($i in 1..20) {
        Open-It; Start-Sleep -Milliseconds (Get-Random -Minimum 10 -Maximum 450)
        Close-It; Start-Sleep -Milliseconds (Get-Random -Minimum 10 -Maximum 450)
    }
    Start-Sleep -Milliseconds 1500
    Check "20 quick rounds end small (seed $seed)" ((Size) -eq $small) (Size)
    foreach ($i in 1..20) {
        Close-It; Start-Sleep -Milliseconds (Get-Random -Minimum 10 -Maximum 450)
        Open-It; Start-Sleep -Milliseconds (Get-Random -Minimum 10 -Maximum 450)
    }
    Start-Sleep -Milliseconds 1500
    Check '20 quick rounds the other way end large' ((Size) -eq $large) (Size)
    $log = Get-Content (Join-Path $data 'Logs\*.log') -Raw
    Check 'nothing went wrong in the log' ($log -notmatch ' ERROR ')
}
finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id; $p.WaitForExit(5000) | Out-Null }
    Start-Sleep -Milliseconds 300
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\QuickOpen' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "quick open check FAILED: $failed"; exit 1 }
'quick open check passed'
