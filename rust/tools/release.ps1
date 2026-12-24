# Builds the released program (the real names and data folder), the installer and the portable zip in rust\target\final.
# Run tools\check.ps1 first. Installs and starts nothing.
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $rust -Parent
$final = Join-Path $rust 'target\final'
$stage = Join-Path $final 'stage'
$env:PATH = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer;$env:PATH"
# Its own target folder: the test build in rust\target\release stays what it was.
$env:CARGO_TARGET_DIR = Join-Path $final 'cargo'
$version = (Select-String -Path "$rust\Cargo.toml" -Pattern '^version = "([0-9.]+)"').Matches[0].Groups[1].Value

dotnet publish "$rust\brain" -c Release -o "$final\brain" --nologo -v q
if ($LASTEXITCODE) { throw 'the C# half did not build' }
cargo build --release -p ti-app --features final-identity --manifest-path "$rust\Cargo.toml"
if ($LASTEXITCODE) { throw 'the Rust half did not build' }

Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "$final\cargo\release\TaskIslandRust.exe" "$stage\TaskIsland.exe"
Copy-Item "$final\brain\TaskIsland.Brain.dll", "$final\brain\e_sqlite3.dll" $stage
Copy-Item "$repo\LICENSE" "$stage\LICENSE"
Copy-Item "$rust\THIRD-PARTY-NOTICES.txt" $stage

$zip = Join-Path $final "TaskIsland-$version-win-x64-portable.zip"
Remove-Item $zip -Force -ErrorAction SilentlyContinue
Compress-Archive -Path "$stage\*", "$rust\installer\PORTABLE.txt" -DestinationPath $zip -CompressionLevel Optimal

$iscc = Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
if (-not (Test-Path $iscc)) { $iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }
& $iscc /Q "/DAppVersion=$version" "/DNumVersion=$version.0" "$rust\installer\TaskIsland.iss"
if ($LASTEXITCODE) { throw "ISCC failed ($LASTEXITCODE)" }

Get-ChildItem $final -File | Where-Object { $_.Name -like "*$version*" } |
    ForEach-Object { "{0}  {1:N1} MB  {2}" -f $_.Name, ($_.Length / 1MB), (Get-FileHash $_.FullName).Hash }
