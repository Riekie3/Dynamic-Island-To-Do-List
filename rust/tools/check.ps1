# Checks the rebuild: formatting, warnings, Rust tests, the C# brain and the bridge scenarios. Ends with ALL GREEN.
#   -Full     also builds the C# solution and runs its 962 tests
#   -Release  also builds both halves for release (rust\target\release)
param([switch]$Full, [switch]$Release)
$ErrorActionPreference = 'Stop'

$rust = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $rust -Parent
$target = Join-Path $rust 'target'
$logs = Join-Path $target 'check'
New-Item -ItemType Directory -Force $logs | Out-Null
# The AOT linker step looks for vswhere.exe on the PATH.
$env:PATH = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer;$env:PATH"
$env:CARGO_TARGET_DIR = $target
$manifest = "--manifest-path `"$rust\Cargo.toml`""
$clock = [Diagnostics.Stopwatch]::StartNew()

function Start-Step([string]$Name, [string]$File, [string]$Arguments) {
    $out = Join-Path $logs "$Name.out.txt"
    $err = Join-Path $logs "$Name.err.txt"
    $p = Start-Process $File $Arguments -PassThru -NoNewWindow -WorkingDirectory $repo -RedirectStandardOutput $out -RedirectStandardError $err
    $null = $p.Handle   # without this PowerShell 5 loses the exit code
    [pscustomobject]@{ Name = $Name; Process = $p; Out = $out; Err = $err }
}

function Wait-Step($Step) {
    $Step.Process.WaitForExit()
    if ($Step.Process.ExitCode -ne 0) {
        Get-Content $Step.Out, $Step.Err -Encoding UTF8 | Select-Object -Last 60
        throw "$($Step.Name) failed"
    }
    "ok   $($Step.Name)  ($([int]$clock.Elapsed.TotalSeconds) s)"
}

function Copy-Brain([string]$From, [string[]]$To) {
    foreach ($dir in $To) {
        New-Item -ItemType Directory -Force $dir | Out-Null
        Copy-Item "$From\TaskIsland.Brain.dll", "$From\e_sqlite3.dll" $dir -Force
    }
}

Wait-Step (Start-Step 'format' cargo "fmt --all --check $manifest")
Wait-Step (Start-Step 'bindings' python "-I `"$rust\tools\check-bindings.py`"")
Wait-Step (Start-Step 'commands' python "-I `"$rust\tools\check-commands.py`"")

# The two builds are independent, so they run at the same time.
$brain = Start-Step 'brain' dotnet "publish `"$rust\brain`" -c Release -p:TestBuild=true -o `"$target\brain`" --nologo -v q"
$clippy = Start-Step 'clippy' cargo "clippy --workspace --all-targets $manifest -- -D warnings"
Wait-Step $brain
Wait-Step $clippy
# The window tests run on a desktop that is never shown, so nothing appears on the screen. One of them paints a framed
# window (also never shown), which fails there: it runs by itself on the normal desktop.
$log = Join-Path $logs 'rust-tests.out.txt'
& powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\hidden.ps1" -Command "cargo test --workspace $manifest -- --skip a_framed_window" -Log $log -Folder $repo
if ($LASTEXITCODE) { Get-Content $log | Select-Object -Last 60; throw 'rust-tests failed' }
"ok   rust-tests  ($([int]$clock.Elapsed.TotalSeconds) s)"
Wait-Step (Start-Step 'framed-window-test' cargo "test -p ti-ui --lib a_framed_window $manifest")

Copy-Brain "$target\brain" "$target\debug", "$target\debug\examples"
if (Test-Path "$rust\crates\ti-bridge\examples\scenarios\main.rs") {
    $scenarios = Start-Step 'scenarios' cargo "run --quiet -p ti-bridge --example scenarios $manifest"
    $scenarios.Process.WaitForExit()
    Get-Content $scenarios.Out -Encoding UTF8 | Where-Object { $_ -notmatch '^ok ' }
    Wait-Step $scenarios
}

if ($Release) {
    Wait-Step (Start-Step 'brain-release' dotnet "publish `"$rust\brain`" -c Release -o `"$target\brain-release`" --nologo -v q")
    Wait-Step (Start-Step 'rust-release' cargo "build --release --workspace $manifest")
    Copy-Brain "$target\brain-release" "$target\release"
}

if ($Full) {
    # After the brain: both builds write to the same obj folders under src\.
    Wait-Step (Start-Step 'csharp-build' dotnet "build TaskIsland.sln -c Debug --nologo")
    if (-not (Select-String -Path "$logs\csharp-build.out.txt" -Pattern '^\s*0 Warning\(s\)' -Quiet)) { throw 'the C# build has warnings' }
    $core = Start-Step 'core-tests' dotnet "test tests\TaskIsland.Core.Tests --nologo --no-build"
    $data = Start-Step 'data-tests' dotnet "test tests\TaskIsland.Data.Tests --nologo --no-build"
    Wait-Step $core
    Wait-Step $data
    Get-Content "$logs\core-tests.out.txt", "$logs\data-tests.out.txt" | Where-Object { $_ -match 'Passed!|Failed!' }
}

"ALL GREEN  ($([int]$clock.Elapsed.TotalSeconds) s)"
