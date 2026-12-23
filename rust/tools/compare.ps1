# Takes the same pictures with the C# app and the Rust app and puts them side by side in rust\shots.
#   -Only mini,panel-dark   only these pictures     -CSharpOnly   only the C# reference pictures
# Runs on a made-up data folder. Uses the apps' own --snap (no screen capture).
param([string[]]$Only, [switch]$CSharpOnly, [switch]$NoBuild)
$ErrorActionPreference = 'Stop'

$rust = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $rust -Parent
$shots = Join-Path $rust 'shots'
$work = Join-Path $env:TEMP 'taskisland-compare'
$csExe = Join-Path $repo 'src\TaskIsland.App\bin\Debug\net10.0-windows\TaskIsland.exe'
$rsExe = Join-Path $rust 'target\debug\TaskIslandRust.exe'
$clock = [Diagnostics.Stopwatch]::StartNew()
New-Item -ItemType Directory -Force $shots | Out-Null

if (-not $NoBuild) {
    # One after the other: both write to the obj folders under src\.
    & dotnet build (Join-Path $repo 'src\TaskIsland.App') -c Debug --nologo -v q | Out-Null
    if ($LASTEXITCODE) { throw 'the C# app did not build' }
    if (-not $CSharpOnly) {
        $env:PATH = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer;$env:PATH"
        $env:CARGO_TARGET_DIR = Join-Path $rust 'target'
        & dotnet publish (Join-Path $rust 'brain') -c Release -p:TestBuild=true -o (Join-Path $rust 'target\brain') --nologo -v q | Out-Null
        if ($LASTEXITCODE) { throw 'the brain did not build' }
        & cargo build --quiet --manifest-path (Join-Path $rust 'Cargo.toml')
        if ($LASTEXITCODE) { throw 'the Rust app did not build' }
        Copy-Item (Join-Path $rust 'target\brain\*.dll') (Join-Path $rust 'target\debug') -Force
    }
}

function Start-App([string]$Exe, [string]$Root, [string[]]$AppArgs) {
    if ([string]::IsNullOrWhiteSpace($Root)) { throw 'refusing to start without a test data folder' }
    $env:TASKISLAND_ROOT = $Root
    try { $p = Start-Process $Exe -ArgumentList $AppArgs -PassThru; $null = $p.Handle; return $p }
    finally { Remove-Item Env:\TASKISLAND_ROOT }
}

# ---- one data folder with the sample tasks, copied for every picture ----
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
$template = Join-Path $work 'template'
$p = Start-App $csExe $template @('--startup', '--pop-seconds', '3600')
$log = Join-Path $template 'Logs\*.log'
for ($i = 0; $i -lt 100; $i++) {
    if ((Test-Path $log) -and (Select-String -Path $log -Pattern 'INFO started' -Quiet)) { break }
    Start-Sleep -Milliseconds 100
}
Start-Sleep -Milliseconds 500
Stop-Process -Id $p.Id -Force
$p.WaitForExit()
$db = Join-Path $template 'Data\taskisland.db'
& python -I -W ignore (Join-Path $repo 'tools\ui-tests\seed.py') $db | Out-Null
if ($LASTEXITCODE) { throw 'seeding failed' }
# the overdue sample task would put a reminder over the resting island
& python -I (Join-Path $repo 'tools\ui-tests\setkey.py') $db RemindersEnabled false
if ($LASTEXITCODE) { throw 'setting failed' }
# A paused session, so that the minutes on the focus pill are the same whenever the picture is taken.
$task = & python -I -c "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute('select Id from Tasks where IsCompleted=0 and DeletedAt is null order by Id').fetchone()[0])" $db
$focus = "focus1|$task|2026-01-01T00:00:00.0000000Z|2026-01-01T00:25:00.0000000Z|754000|25"

# ---- the pictures ----
$list = New-Object System.Collections.ArrayList
function Add-Shot([string]$Name, [string[]]$AppArgs, [switch]$Alone, [switch]$Settings, [int]$Delay = 2200, [string[]]$Set) {
    [void]$list.Add([pscustomobject]@{ Name = $Name; AppArgs = $AppArgs; Alone = [bool]$Alone; Settings = [bool]$Settings; Delay = $Delay; Set = $Set })
}
foreach ($t in 'dark', 'light') {
    Add-Shot "mini-$t" @('--theme', $t, '--demo', 'mini')
    Add-Shot "info-$t" @('--theme', $t, '--demo', 'info')
}
Add-Shot 'peek-dark' @('--theme', 'dark', '--demo', 'peek')
foreach ($t in 'dark', 'light') {
    Add-Shot "focus-$t" @('--theme', $t) -Delay 6500 -Set 'FocusState', $focus
}
Add-Shot 'focus-hover-dark' @('--theme', 'dark', '--demo', 'info') -Set 'FocusState', $focus
Add-Shot 'focus-nomascot-dark' @('--theme', 'dark', '--no-mascot') -Delay 6500 -Set 'FocusState', $focus
Add-Shot 'sleepy-dark' @('--theme', 'dark', '--demo', 'sleepy')
foreach ($f in 'Neutral', 'Happy', 'Laughing', 'Wink', 'Surprised', 'Curious', 'Sleepy', 'Thinking', 'Love', 'Excited', 'Focused', 'Sad') {
    Add-Shot "face-$($f.ToLower())" @('--theme', 'dark', '--demo', "face:$f") -Delay 1500
}
Add-Shot 'info-nomascot-dark' @('--theme', 'dark', '--demo', 'info', '--no-mascot')
# Panels one at a time: a second window taking the focus would close the first panel.
foreach ($t in 'dark', 'light') {
    foreach ($d in 'panel', 'edit', 'newlist', 'deletelist', 'calendar') {
        Add-Shot "$d-$t" @('--theme', $t, '--demo', $d) -Alone -Delay 2600
    }
}
Add-Shot 'panel-dropdown-dark' @('--theme', 'dark', '--demo', 'panel') -Alone -Delay 2600 -Set 'ListSwitcher', 'Dropdown'
Add-Shot 'panel-compact-dark' @('--theme', 'dark', '--demo', 'panel') -Alone -Delay 2600 -Set 'Density', 'Compact'
Add-Shot 'panel-today-dark' @('--theme', 'dark', '--demo', 'panel') -Alone -Delay 2600 -Set 'SelectedListId', '-1'
Add-Shot 'panel-nomascot-dark' @('--theme', 'dark', '--demo', 'panel', '--no-mascot') -Alone -Delay 2600
foreach ($t in 'dark', 'light') {
    foreach ($page in 'general', 'appearance', 'behaviour', 'lists', 'data', 'about') {
        Add-Shot "settings-$page-$t" @('--theme', $t, '--settings', $page) -Settings
    }
}
$wanted = @($list | Where-Object { -not $Only -or $Only -contains $_.Name })
if (-not $wanted) { throw "no picture has one of these names: $($Only -join ', ')" }

$apps = @(@{ Key = 'csharp'; Exe = $csExe })
if (-not $CSharpOnly) { $apps += @{ Key = 'rust'; Exe = $rsExe } }

function Start-Shot($Shot, $App) {
    $root = Join-Path $work "$($Shot.Name)-$($App.Key)"
    Copy-Item $template $root -Recurse
    if ($Shot.Set) {
        & python -I (Join-Path $repo 'tools\ui-tests\setkey.py') (Join-Path $root 'Data\taskisland.db') $Shot.Set[0] $Shot.Set[1]
        if ($LASTEXITCODE) { throw 'setting failed' }
    }
    $png = Join-Path $shots "$($Shot.Name)-$($App.Key).png"
    if (Test-Path $png) { Remove-Item $png }
    $common = @('--pop-seconds', '3600', '--full-motion', '--snap-delay', "$($Shot.Delay)")
    $switch = if ($Shot.Settings) { '--snap-settings' } else { '--snap' }
    $run = Start-App $App.Exe $root ($common + $Shot.AppArgs + @($switch, "`"$png`""))
    [pscustomobject]@{ Process = $run; Name = "$($Shot.Name) ($($App.Key))"; Png = $png }
}

$failed = New-Object System.Collections.ArrayList
function Wait-Shot($Running) {
    if (-not $Running.Process.WaitForExit(20000)) { Stop-Process -Id $Running.Process.Id -Force }
    if (-not (Test-Path $Running.Png)) { [void]$failed.Add($Running.Name) }
}

foreach ($app in $apps) {
    $queue = New-Object System.Collections.Queue
    foreach ($s in ($wanted | Where-Object { -not $_.Alone })) {
        $queue.Enqueue((Start-Shot $s $app))
        if ($queue.Count -ge 3) { Wait-Shot $queue.Dequeue() }
    }
    while ($queue.Count) { Wait-Shot $queue.Dequeue() }
    foreach ($s in ($wanted | Where-Object { $_.Alone })) { Wait-Shot (Start-Shot $s $app) }
}

# ---- side by side and the difference ----
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices;
public static class Shots {
    static byte[] Bytes(Bitmap b) {
        var d = b.LockBits(new Rectangle(0, 0, b.Width, b.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var a = new byte[d.Stride * b.Height]; Marshal.Copy(d.Scan0, a, 0, a.Length); b.UnlockBits(d); return a;
    }
    public static string Join(string left, string right, string both) {
        using (var a = new Bitmap(left)) using (var c = new Bitmap(right)) {
            using (var o = new Bitmap(a.Width + c.Width + 8, Math.Max(a.Height, c.Height))) {
                using (var g = Graphics.FromImage(o)) {
                    g.Clear(Color.Magenta);
                    g.DrawImage(a, new Rectangle(0, 0, a.Width, a.Height));
                    g.DrawImage(c, new Rectangle(a.Width + 8, 0, c.Width, c.Height));
                }
                o.Save(both, ImageFormat.Png);
            }
            if (a.Width != c.Width || a.Height != c.Height)
                return string.Format("size {0}x{1} vs {2}x{3}", a.Width, a.Height, c.Width, c.Height);
            byte[] x = Bytes(a), y = Bytes(c); long sum = 0; int far = 0;
            for (int i = 0; i < x.Length; i += 4) {
                int m = 0;
                for (int k = 0; k < 3; k++) { int v = Math.Abs(x[i + k] - y[i + k]); sum += v; if (v > m) m = v; }
                if (m > 24) far++;
            }
            int px = x.Length / 4;
            return string.Format("size {0}x{1}, average difference {2:0.00}, pixels far off {3:0.0}%", a.Width, a.Height, sum / (3.0 * px), 100.0 * far / px);
        }
    }
}
'@
if (-not $CSharpOnly) {
    foreach ($s in $wanted) {
        $l = Join-Path $shots "$($s.Name)-csharp.png"; $r = Join-Path $shots "$($s.Name)-rust.png"
        if ((Test-Path $l) -and (Test-Path $r)) { "{0,-26} {1}" -f $s.Name, [Shots]::Join($l, $r, (Join-Path $shots "$($s.Name)-both.png")) }
    }
}
if ($failed.Count) { "no picture from: $($failed -join ', ')" }
"$($wanted.Count) pictures per app in $([int]$clock.Elapsed.TotalSeconds) s  ->  $shots"
if ($failed.Count) { exit 1 }
