# Gate A: the checks on a Release build with the test options (feature dev-tools).
# Starts only its own copies of TaskIslandRust.exe, on temporary data folders, and stops them by process id.
param([int]$Cycles = 50)
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot
$env:CARGO_TARGET_DIR = Join-Path $rust 'target'
$vs = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer"
if (Test-Path $vs) { $env:PATH = "$vs;$env:PATH" }

& dotnet publish (Join-Path $rust 'brain') -c Release -p:TestBuild=true -o (Join-Path $rust 'target\brain') --nologo -v q | Out-Null
if ($LASTEXITCODE) { throw 'the brain did not build' }
Push-Location $rust
& cargo build -q --release -p ti-app --features dev-tools
Pop-Location
if ($LASTEXITCODE) { throw 'the program did not build' }
$out = Join-Path $rust 'target\release'
Copy-Item (Join-Path $rust 'target\brain\*.dll') $out -Force
$exe = Join-Path $out 'TaskIslandRust.exe'

Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Native {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public static int ProcessOf(int x, int y) {
        int pid; GetWindowThreadProcessId(WindowFromPoint(new Point { X = x, Y = y }), out pid); return pid;
    }
    public static IntPtr Island(int wanted) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            int pid; GetWindowThreadProcessId(h, out pid);
            if (pid != wanted) return true;
            var s = new StringBuilder(64); GetClassName(h, s, 64);
            if (s.ToString() != "TaskIsland.Island") return true;
            found = h; return false;
        }, IntPtr.Zero);
        return found;
    }
}
'@
[void][Native]::SetProcessDPIAware()

$work = Join-Path $env:TEMP ('ti-gate-a-' + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\GateA'
function Start-Island([string]$data, [string[]]$more) {
    $env:TASKISLAND_ROOT = Join-Path $work $data
    $args = @('--full-motion', '--pop-seconds', '3600') + $more
    Start-Process $exe -ArgumentList $args -PassThru
}
function Get-Mb($p) {
    $g = Get-Process -Id $p.Id
    [pscustomobject]@{ Private = [math]::Round($g.PrivateMemorySize64 / 1MB, 1); Working = [math]::Round($g.WorkingSet64 / 1MB, 1) }
}
function Stop-Own($p) { if (-not $p.HasExited) { Stop-Process -Id $p.Id; $p.WaitForExit(5000) | Out-Null } }

try {
    # ---- start to visible pill (the first run creates the data, so it is not counted) ----
    $times = @()
    foreach ($i in 0..5) {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $p = Start-Island 'start' @()
        $visible = $false
        while ($clock.ElapsedMilliseconds -lt 10000) {
            $h = [Native]::Island($p.Id)
            if ($h -ne [IntPtr]::Zero -and [Native]::IsWindowVisible($h)) { $visible = $true; break }
            Start-Sleep -Milliseconds 5
        }
        if (-not $visible) { throw 'the island never showed' }
        if ($i -gt 0) { $times += $clock.ElapsedMilliseconds }
        Start-Sleep -Milliseconds 500
        Stop-Own $p
    }
    $sorted = $times | Sort-Object
    "start to visible pill, ms: $($times -join ', ')  (middle $($sorted[2]))"

    # ---- at rest: click-through, memory, CPU ----
    $p = Start-Island 'rest' @()
    Start-Sleep -Seconds 10
    $h = [Native]::Island($p.Id)
    $r = New-Object Native+Rect
    [void][Native]::GetWindowRect($h, [ref]$r)
    $centre = [int](($r.Left + $r.Right) / 2)
    "window: $($r.Right - $r.Left) x $($r.Bottom - $r.Top) at $($r.Left),$($r.Top)"
    # The pill is 96 x 26 DIP; in pixels at this screen's scale:
    $scale = ($r.Right - $r.Left) / 452
    $half = [int](48 * $scale); $tall = [int](26 * $scale)
    "on the pill: own window = $([Native]::ProcessOf($centre, $r.Top + 12) -eq $p.Id)"
    $beside = @(
        @('20 px left of it', ($centre - $half - 20), ($r.Top + 12)),
        @('20 px right of it', ($centre + $half + 20), ($r.Top + 12)),
        @('20 px below it', $centre, ($r.Top + $tall + 20)))
    foreach ($b in $beside) {
        "$($b[0]): goes to the window underneath = $([Native]::ProcessOf($b[1], $b[2]) -ne $p.Id)"
    }
    $rest = Get-Mb $p
    "at rest: private $($rest.Private) MB, working set $($rest.Working) MB"
    $before = (Get-Process -Id $p.Id).TotalProcessorTime
    Start-Sleep -Seconds 60
    $used = ((Get-Process -Id $p.Id).TotalProcessorTime - $before).TotalMilliseconds
    "CPU over 60 s at rest: $([math]::Round($used / 600, 3)) % of one core ($([int]$used) ms)"
    Stop-Own $p

    # ---- open and close ----
    # Memory is read at rest, after the run: during a run the panel may be open.
    function Invoke-Cycles([int]$n) {
        $p = Start-Island "cycle$n" @('--demo', "cycle:$n")
        $logs = Join-Path $work "cycle$n\Logs\*.log"
        $limit = [Diagnostics.Stopwatch]::StartNew()
        do {
            if ($limit.Elapsed.TotalSeconds -gt (20 + 2 * $n)) { throw 'the cycles did not finish' }
            Start-Sleep -Seconds 1
        } until ((Test-Path $logs) -and (Select-String -Path $logs -Pattern 'cycles done' -Quiet))
        Start-Sleep -Seconds 5
        $mb = Get-Mb $p
        Stop-Own $p
        $mb.Private
    }
    $few = Invoke-Cycles 2
    $many = Invoke-Cycles $Cycles
    "private MB at rest: after 2 openings $few, after $Cycles $many, growth $([math]::Round($many - $few, 1)) MB"
    $logs = Join-Path $work "cycle$Cycles\Logs\*.log"
    $rates = Select-String -Path $logs -Pattern 'frames: (\d+) in (\d+) ms' | ForEach-Object {
        $n = [int]$_.Matches[0].Groups[1].Value; $ms = [int]$_.Matches[0].Groups[2].Value
        # n pictures span n - 1 gaps
        if ($n -gt 4 -and $ms -gt 0) { [math]::Round(1000 * ($n - 1) / $ms, 1) }
    } | Sort-Object
    "frames a second while moving, $($rates.Count) movements: lowest $($rates[0]), middle $($rates[[int]($rates.Count / 2)]), highest $($rates[-1])"

    "installed size: $([math]::Round(((Get-ChildItem $exe, (Join-Path $out '*.dll') | Measure-Object Length -Sum).Sum) / 1MB, 1)) MB"
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
