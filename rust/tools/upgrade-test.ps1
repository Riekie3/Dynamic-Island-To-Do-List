# Upgrade test: 1.2.1 installed, then 2.0.0 over it. Uses TEST builds of both installers (own app id, folder, data
# folder, registry key and app lock), so the TaskIsland on this PC is never touched. Needs publish\win-x64 (1.2.1) and
# tools\release.ps1. Run it unseen:  tools\hidden.ps1 -Command "powershell -NoProfile -ExecutionPolicy Bypass -File ..."
$ErrorActionPreference = 'Stop'
$rust = Split-Path $PSScriptRoot -Parent
$repo = Split-Path $rust -Parent
. "$repo\tools\ui-tests\uia.ps1"
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
'@
$script:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') {
    if ($ok) { "PASS  $name" } else { $script:fails++; "FAIL  $name  $detail" }
}
function Scope([string]$s) {
    [uint64]$h = 2166136261
    foreach ($c in $s.ToUpperInvariant().ToCharArray()) { $h = $h -bxor [uint64][int]$c; $h = ($h * 16777619) % 4294967296 }
    '{0:x8}' -f $h
}
function Db([string]$sql) {
    python -I -W ignore -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" (Join-Path $root 'Data\taskisland.db') $sql
}
function RunValue { (Get-ItemProperty -Path "HKCU:\$runKey" -Name TaskIsland -ErrorAction SilentlyContinue).TaskIsland }
function Entry { Get-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{$guid}_is1" -ErrorAction SilentlyContinue }
function Files { @(Get-ChildItem $appDir -Recurse -Force | ForEach-Object { $_.FullName.Substring($appDir.Length + 1) } | Sort-Object) }
function TestApps { @(Get-Process TaskIsland -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith("$appDir\", 'OrdinalIgnoreCase') }) }
function StopTestApps { TestApps | ForEach-Object { Stop-Process -Id $_.Id -Force }; Start-Sleep -Milliseconds 1000 }
function Launch {
    $p = Start-Process "$appDir\TaskIsland.exe" -PassThru
    Start-Sleep -Seconds 8
    $script:TIProc = $p
}
function Setup([string]$exe, [string]$logName) {
    $p = Start-Process $exe -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$work\$logName`"" -PassThru -Wait
    $p.ExitCode
}
function Uninstall {
    $u = (Entry).UninstallString.Trim('"')
    Start-Process $u -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES' -Wait
    foreach ($i in 1..60) { if (-not (Entry) -and -not (Test-Path $appDir)) { return }; Start-Sleep -Milliseconds 500 }
}

$work = Join-Path $env:TEMP 'ti-upgrade-test'
$root = Join-Path $work 'data'
$appDir = Join-Path $env:LOCALAPPDATA 'Programs\TaskIsland Test'
$guid = 'B5E2C7A4-6F1D-4E3B-9A80-2D7C41F0E9B6'
$runKey = 'Software\TaskIsland-Test\Run'
$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\TaskIsland Test.lnk'
$env:TASKISLAND_ROOT = $root
$env:TASKISLAND_RUNKEY = $runKey

if (Entry) { StopTestApps; Uninstall }
if (Test-Path $appDir) { throw "$appDir exists without a test install entry; look at it by hand" }
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $work | Out-Null
Remove-ItemProperty -Path "HKCU:\$runKey" -Name TaskIsland -ErrorAction SilentlyContinue

$iscc = Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'
if (-not (Test-Path $iscc)) { $iscc = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }
$defines = "/DAppIdGuid=$guid", '/DAppTitle=TaskIsland Test', "/DAppMutexName=Local\TaskIsland-7F3A9C2E-SingleInstance-$(Scope $root)",
    "/DRunKey=$runKey", "/DDataDir=$root"
& $iscc /Q @defines '/DOutName=old' "/O$work" "$repo\installer\TaskIsland.iss"
if ($LASTEXITCODE) { throw 'the old test installer did not build' }
& $iscc /Q @defines '/DOutName=new' "/O$work" "$rust\installer\TaskIsland.iss"
if ($LASTEXITCODE) { throw 'the new test installer did not build' }

try {
    '--- 1. the old version, used for a while'
    Check 'old version installs' ((Setup "$work\old.exe" 'install-old.log') -eq 0)
    $oldCount = (Files).Count
    Launch; StopTestApps
    python -I -W ignore "$repo\tools\ui-tests\seed_p5.py" "$root\Data\taskisland.db" - - '1:Keep me one:864000' '2:Keep me two:864000' | Out-Null
    Launch
    $run = RunValue
    Check 'old version registered Start with Windows' ($run -eq "`"$appDir\TaskIsland.exe`" --startup") "$run"
    $tasks = Db 'select Title,ListId from Tasks order by Id'
    $lists = Db 'select Name from Lists order by Id'
    $schema = Db 'pragma user_version'

    '--- 2. the new installer while the old one runs'
    Check 'refused while the old version runs' ((Setup "$work\new.exe" 'refused-old.log') -ne 0 -and (Files).Count -eq $oldCount)
    StopTestApps

    '--- 3. upgrade'
    Check 'upgrade installs' ((Setup "$work\new.exe" 'upgrade.log') -eq 0)
    $now = Files
    $want = 'e_sqlite3.dll', 'LICENSE', 'TaskIsland.Brain.dll', 'TaskIsland.exe', 'THIRD-PARTY-NOTICES.txt', 'unins000.dat', 'unins000.exe' | Sort-Object
    Check "nothing left over ($oldCount files before, $($now.Count) now)" (($now -join ',') -eq ($want -join ',')) ($now -join ', ')
    "      size now: $([math]::Round((Get-ChildItem $appDir -Recurse | Measure-Object Length -Sum).Sum / 1MB, 1)) MB"
    Check 'one entry in Apps, version 2.0.0' ((Entry).DisplayVersion -eq '2.0.0') (Entry).DisplayVersion
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($startMenu).TargetPath
    Check 'Start menu entry points to the program' ($link -eq "$appDir\TaskIsland.exe") "$link"
    Check 'Start with Windows entry unchanged' ((RunValue) -eq $run)

    '--- 4. the new version on the old data'
    Launch
    Check 'new version runs' ((TestApps).Count -eq 1)
    Check 'Start with Windows still right after a start' ((RunValue) -eq $run) "$(RunValue)"
    $main = [Ti.Win]::FindWindowExW([IntPtr]::Zero, [IntPtr]::Zero, 'TaskIsland.Main', [NullString]::Value)
    $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($main, [ref]$owner)
    if ($owner -eq $script:TIProc.Id) { [void][Ti.Win]::PostMessage($main, 0x464, [IntPtr]1, [IntPtr]0x202); Start-Sleep -Seconds 2 }
    Check 'the panel shows the old task' (@(Find-TILike '*Keep me one*').Count -gt 0)
    Check 'tasks, lists and database version unchanged' ((Db 'select Title,ListId from Tasks order by Id') -eq $tasks -and (Db 'select Name from Lists order by Id') -eq $lists -and (Db 'pragma user_version') -eq $schema)
    $log = Get-Content "$root\Logs\taskisland-$(Get-Date -Format yyyyMMdd).log" -Raw
    Check 'log: 2.0.0 started' ($log -match 'start 2\.0\.0')
    Check 'log: no errors' (-not ($log -match '\[(ERR|ERROR|FATAL)\]| ERR | ERROR ')) (($log -split "`n" | Select-String 'ERR' | Select-Object -First 3) -join ' / ')
    Check 'no crash file' (-not (Test-Path "$root\Logs\crash-rust.log"))
    Check 'installer refuses while the new version runs' ((Setup "$work\new.exe" 'refused-new.log') -ne 0)
    StopTestApps
    Check 'installing 2.0.0 again works' ((Setup "$work\new.exe" 'again.log') -eq 0 -and ((Files) -join ',') -eq ($want -join ','))

    '--- 5. uninstall'
    Uninstall
    Check 'program folder gone' (-not (Test-Path $appDir))
    Check 'Start menu entry gone' (-not (Test-Path $startMenu))
    Check 'Start with Windows entry gone' (-not (RunValue))
    Check 'tasks kept' ((Db 'select Title,ListId from Tasks order by Id') -eq $tasks)

    '--- 6. going back to 1.2.1 over 2.0.0'
    Check 'install 2.0.0, then 1.2.1 over it' ((Setup "$work\new.exe" 'back-new.log') -eq 0 -and (Setup "$work\old.exe" 'back-old.log') -eq 0)
    $extra = @(Files | Where-Object { $_ -in 'TaskIsland.Brain.dll', 'THIRD-PARTY-NOTICES.txt' })
    "      files of 2.0.0 still there after going back: $($extra -join ', ')"
    Launch
    Check '1.2.1 runs again on the same tasks' ((TestApps).Count -eq 1 -and (Db 'select Title,ListId from Tasks order by Id') -eq $tasks)
    StopTestApps
    Uninstall
    Check 'uninstall removes both versions'' files' (-not (Test-Path $appDir))
}
catch { $script:fails++; "FAIL  stopped: $_" }
finally {
    StopTestApps
    if (Entry) { Uninstall }
    Remove-Item -Path 'HKCU:\Software\TaskIsland-Test\Run' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:fails) { "upgrade test: $($script:fails) failure(s). Logs: $work"; exit 1 } else { 'upgrade test: all passed' }
