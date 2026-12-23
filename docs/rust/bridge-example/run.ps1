# Builds both halves, runs the scenario in a new temporary folder and prints the result. Takes about a minute.
param([string]$Out = (Join-Path $env:TEMP 'taskisland-bridge-example'))
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$bin = Join-Path $Out 'bin'
# The AOT linker step looks for vswhere.exe on the PATH.
$env:PATH = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer;$env:PATH"
$env:CARGO_TARGET_DIR = Join-Path $Out 'target'

# Both halves are independent, so they build at the same time.
$rust = Start-Process cargo "build --release --quiet --manifest-path `"$PSScriptRoot\host\Cargo.toml`"" -PassThru -NoNewWindow
$null = $rust.Handle
dotnet publish "$PSScriptRoot\brain" -c Release -o $bin --nologo -v q
$csharp = $LASTEXITCODE
$rust.WaitForExit()
if ($csharp) { throw 'the C# half did not build' }
if ($rust.ExitCode) { throw 'the Rust half did not build' }
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'release\bridge-example.exe') $bin -Force

$root = Join-Path $Out ('data-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory $root | Out-Null
$log = Join-Path $root 'out.txt'
$p = Start-Process "$bin\bridge-example.exe" "`"$root`"" -PassThru -NoNewWindow -RedirectStandardOutput $log
$null = $p.Handle
for ($i = 0; $i -lt 200 -and -not $p.HasExited; $i++) {
    Start-Sleep -Milliseconds 100
    if (Select-String -Path $log -Pattern '^RESULT' -Quiet) { break }
}
if (-not $p.HasExited) {
    Start-Sleep 1
    $p.Refresh()
    'memory after the scenario: {0:N1} MB private, {1:N1} MB working set' -f ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB)
    if (-not $p.WaitForExit(15000)) { $p.Kill(); 'FAIL did not end by itself' }
}
Get-Content $log -Encoding UTF8
"exit code $($p.ExitCode)"
Get-ChildItem $bin -Include *.dll, *.exe -Recurse | ForEach-Object { '{0,-24} {1,6:N1} MB' -f $_.Name, ($_.Length / 1MB) }
"data and log: $root"
