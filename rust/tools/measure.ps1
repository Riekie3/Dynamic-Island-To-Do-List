# R8.4: the numbers of the plan's section 1, C# Release beside Rust Release (dev-tools, the real brain), on copies of the
# same made-up data. Puts both islands on the screen for about ten minutes; do not use the mouse on them. Starts only its
# own copies, on temporary data folders, and stops them by process id.
param([int]$IdleSeconds = 300, [int]$Cycles = 200, [switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot
$repo = Split-Path $rust
$env:CARGO_TARGET_DIR = Join-Path $rust 'target'
$env:PATH = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer;$env:PATH"
$rsExe = Join-Path $rust 'target\release\TaskIslandRust.exe'
$csExe = Join-Path $repo 'src\TaskIsland.App\bin\Release\net10.0-windows\TaskIsland.exe'
if (-not $NoBuild) {
    & dotnet build (Join-Path $repo 'src\TaskIsland.App') -c Release --nologo -v q | Out-Null
    if ($LASTEXITCODE) { throw 'the C# app did not build' }
    & dotnet publish (Join-Path $rust 'brain') -c Release -o (Join-Path $rust 'target\brain-release') --nologo -v q | Out-Null
    if ($LASTEXITCODE) { throw 'the brain did not build' }
    Push-Location $rust; & cargo build -q --release -p ti-app --features dev-tools; Pop-Location
    if ($LASTEXITCODE) { throw 'the program did not build' }
    Copy-Item (Join-Path $rust 'target\brain-release\*.dll') (Join-Path $rust 'target\release') -Force
}
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class M {
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h, out int pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    public static IntPtr Find(int wanted, string prefix, bool visible) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            int pid; GetWindowThreadProcessId(h, out pid);
            if (pid != wanted || (visible && !IsWindowVisible(h))) return true;
            var s = new StringBuilder(128); GetClassName(h, s, 128);
            if (!s.ToString().StartsWith(prefix)) return true;
            found = h; return false;
        }, IntPtr.Zero);
        return found;
    }
}
'@
$work = Join-Path $env:TEMP 'ti-measure'
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Measure'
$apps = @(
    @{ Name = 'C#'; Exe = $csExe; Island = 'HwndWrapper'; Tray = 'WindowsForms'; Msg = 0x800; Wp = 0 },
    @{ Name = 'Rust'; Exe = $rsExe; Island = 'TaskIsland.Island'; Tray = 'TaskIsland.Main'; Msg = 0x464; Wp = 1 })
$started = New-Object System.Collections.ArrayList
function Start-App($app, [string]$data, [string[]]$more = @()) {
    $env:TASKISLAND_ROOT = Join-Path $work $data
    $p = if ($more.Count) { Start-Process $app.Exe -ArgumentList $more -PassThru } else { Start-Process $app.Exe -PassThru }
    [void]$started.Add($p); $p
}
function Stop-Own($p) { if (-not $p.HasExited) { Stop-Process -Id $p.Id; [void]$p.WaitForExit(5000) } }
function Mb($p) { $p.Refresh(); @{ Private = $p.PrivateMemorySize64 / 1MB; Working = $p.WorkingSet64 / 1MB } }
function Median($list) { $s = @($list | Sort-Object); [math]::Round($s[[int][math]::Floor($s.Count / 2)], 2) }

try {
    # One database, made by the C# app and filled by the old seed script; every run gets its own copy.
    $p = Start-App $apps[0] 'seed' @('--startup'); Start-Sleep -Seconds 4; Stop-Own $p; Start-Sleep -Seconds 1
    & python -I (Join-Path $repo 'tools\ui-tests\seed.py') (Join-Path $work 'seed\Data\taskisland.db') | Out-Null
    # At rest means no reminder pill popping up in the middle of a measurement.
    & python -I (Join-Path $repo 'tools\ui-tests\setkey.py') (Join-Path $work 'seed\Data\taskisland.db') 'RemindersEnabled' 'false' | Out-Null
    function Fresh-Copy([string]$name) { Copy-Item (Join-Path $work 'seed') (Join-Path $work $name) -Recurse }

    foreach ($app in $apps) {
        $times = @(); $private = @(); $working = @(); $open = @()
        Fresh-Copy "start-$($app.Name)"
        foreach ($i in 0..3) {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $p = Start-App $app "start-$($app.Name)"
            while ([M]::Find($p.Id, $app.Island, $true) -eq [IntPtr]::Zero) {
                if ($clock.ElapsedMilliseconds -gt 15000) { throw "$($app.Name): the island never showed" }
                Start-Sleep -Milliseconds 5
            }
            $ms = $clock.ElapsedMilliseconds
            Start-Sleep -Seconds 12
            # The first run is the warm-up.
            if ($i -gt 0) {
                $times += $ms; $m = Mb $p; $private += $m.Private; $working += $m.Working
                [void][M]::PostMessage([M]::Find($p.Id, $app.Tray, $false), $app.Msg, [IntPtr]$app.Wp, [IntPtr]0x203)
                Start-Sleep -Seconds 3
                $open += (Mb $p).Private
            }
            Stop-Own $p; Start-Sleep -Seconds 1
        }
        "$($app.Name): start to visible pill ms $($times -join ', ') (median $(Median $times))"
        "$($app.Name): private MB at rest $(($private | ForEach-Object { [math]::Round($_,1) }) -join ', ') (median $(Median $private))"
        "$($app.Name): working set MB at rest $(($working | ForEach-Object { [math]::Round($_,1) }) -join ', ') (median $(Median $working))"
        "$($app.Name): private MB with the panel open $(($open | ForEach-Object { [math]::Round($_,1) }) -join ', ') (median $(Median $open))"
    }

    # Idle CPU: both at once, three times.
    $used = @{ 'C#' = @(); 'Rust' = @() }
    foreach ($run in 1..3) {
        $both = foreach ($app in $apps) { Fresh-Copy "idle$run-$($app.Name)"; @{ Name = $app.Name; P = (Start-App $app "idle$run-$($app.Name)") } }
        Start-Sleep -Seconds 20
        foreach ($b in $both) { $b.P.Refresh(); $b.Before = $b.P.TotalProcessorTime }
        Start-Sleep -Seconds $IdleSeconds
        foreach ($b in $both) { $b.P.Refresh(); $used[$b.Name] += ($b.P.TotalProcessorTime - $b.Before).TotalMilliseconds / ($IdleSeconds * 10); Stop-Own $b.P }
        "idle run ${run}: C# $([math]::Round($used['C#'][-1], 3)) %, Rust $([math]::Round($used['Rust'][-1], 3)) % of one core over $IdleSeconds s"
    }
    "CPU at rest, median: C# $(Median $used['C#']) %, Rust $(Median $used['Rust']) %"

    # Growth over the openings (Rust only has the switch for it): after 2 openings against after $Cycles.
    function Cycle-Run([int]$n, [string]$tag) {
        $p = Start-App $apps[1] "cycle-$tag" @('--full-motion', '--pop-seconds', '3600', '--demo', "cycle:$n")
        $logs = Join-Path $work "cycle-$tag\Logs\*.log"
        $limit = [Diagnostics.Stopwatch]::StartNew()
        while (-not ((Test-Path $logs) -and (Select-String -Path $logs -Pattern 'cycles done' -Quiet))) {
            if ($limit.Elapsed.TotalSeconds -gt (30 + 2 * $n)) { throw 'the cycles did not finish' }
            Start-Sleep -Seconds 1
        }
        Start-Sleep -Seconds 5
        $mb = (Mb $p).Private; Stop-Own $p; $mb
    }
    $growth = @()
    foreach ($run in 1..3) {
        Fresh-Copy "cycle-a$run"; Fresh-Copy "cycle-b$run"
        $few = Cycle-Run 2 "a$run"; $many = Cycle-Run $Cycles "b$run"
        $growth += $many - $few
        "growth run ${run}: after 2 openings $([math]::Round($few,1)) MB, after $Cycles $([math]::Round($many,1)) MB"
    }
    "Rust: private MB growth over $Cycles openings, median $(Median $growth)"
    $files = 'TaskIslandRust.exe', 'TaskIsland.Brain.dll', 'e_sqlite3.dll' | ForEach-Object { Get-Item (Join-Path $rust "target\release\$_") }
    "installed size (three files): $([math]::Round(($files | Measure-Object Length -Sum).Sum / 1MB, 1)) MB"
}
finally {
    foreach ($p in $started) { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force } }
    Start-Sleep -Seconds 1
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Measure' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\TASKISLAND_ROOT, Env:\TASKISLAND_RUNKEY -ErrorAction SilentlyContinue
}
