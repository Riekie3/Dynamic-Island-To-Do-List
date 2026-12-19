# Update check (docs/V1.2-BUILD.md, G5). Temporary data folder, Debug build, a small Python server on 127.0.0.1 stands in for GitHub
# (the Debug build reads TASKISLAND_UPDATE_URL, only for http://127.0.0.1:...). Part 2 asks the real GitHub once.
# Scenarios: newer, same, broken JSON, 404, slow (15 s), 5 MB, redirect, draft; Skip this version; the question card
# (No and Yes); the daily timer with a shortened start delay; nothing connects while the check is off.
# Run the Debug build first (dotnet build), close other Debug copies of TaskIsland.
$sp = $PSScriptRoot
. "$sp\uia.ps1"
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$root\Data\taskisland.db" $sql }
function DbExec([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute(sys.argv[2]); c.commit()" "$root\Data\taskisland.db" $sql }
function Texts { @(Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Text' } | ForEach-Object { $_.Current.Name }) }
function Has-Text([string]$like) { @(Texts | Where-Object { $_ -like $like }).Count -ge 1 }
function Wait-Until([scriptblock]$cond, [int]$seconds = 15) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { if (& $cond) { return $true }; Start-Sleep -Milliseconds 300 }; return $false }
function Connections { @(Get-NetTCPConnection -OwningProcess $script:TIProc.Id -ErrorAction SilentlyContinue | Where-Object { $_.RemoteAddress -notin @('0.0.0.0', '::', '127.0.0.1', '::1') }) }
Add-Type -Namespace TS -Name W -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
public delegate bool EnumProc(System.IntPtr h, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder s, int n);
'@
function Tray([int]$msg) {
    $cb = [TS.W+EnumProc] { param($h, $l)
        $x = 0; [void][TS.W]::GetWindowThreadProcessId($h, [ref]$x)
        if ($x -eq $script:TIProc.Id) { $sb = New-Object System.Text.StringBuilder 256; [void][TS.W]::GetClassName($h, $sb, 256); if ($sb.ToString() -like 'WindowsForms*') { [void][TS.W]::PostMessage($h, 0x800, [IntPtr]0, [IntPtr]$msg) } }
        $true }
    [void][TS.W]::EnumWindows($cb, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Fresh {
    Stop-TI; Start-Sleep -Milliseconds 800
    if (Test-Path $root) { Remove-Item $root -Recurse -Force }
    $env:TASKISLAND_UPDATE_URL = $null; $env:TASKISLAND_UPDATE_DELAY_SECONDS = $null
    $p = Start-TI $root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Seconds 1
    DbExec "insert or replace into Settings(SettingKey,SettingValue) values('CollapseOnClickOutside','false')"
    DbExec "delete from Settings where SettingKey='UpdateAskAfter'"   # as after an upgrade from 1.1.0: the question is due at once
}
function Keys([string]$keys) { if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }; [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 800 }
function Mode([string]$m) { Set-Content -Path $modeFile -Value $m -NoNewline }

$root = "$env:TEMP\TaskIslandUpdate"
$modeFile = "$env:TEMP\TaskIslandUpdateMode.txt"; Mode 'newer'; Remove-Item "$modeFile.log" -ErrorAction SilentlyContinue
$port = 18765
$props = Get-Content "$sp\..\..\Directory.Build.props" -Raw
$current = [regex]::Match($props, '<Version>([^<]+)</Version>').Groups[1].Value
$server = Start-Process python -ArgumentList @('-I', "$sp\update_server.py", $port, $modeFile, $current) -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 1
try {
    # ---- 1. Settings > About: each reply ----
    Fresh
    $env:TASKISLAND_UPDATE_URL = "http://127.0.0.1:$port/latest"
    $p = Start-TI $root @('--pop-seconds','3600','--settings','about')
    Check 'About says tasks never leave the PC and the check is on request' (Has-Text 'Your tasks never leave this PC*asks GitHub once a day*')
    Check 'nothing connected before any check (check is off)' ((Connections).Count -eq 0 -and (@(Get-Content "$modeFile.log" -ErrorAction SilentlyContinue)).Count -eq 0)
    Check 'the daily switch is off' ((Find-TI 'Check once a day' 'CheckBox').Current.Name -eq 'Check once a day' -and (Get-TIChecked 'Check once a day') -eq $false) ''

    function CheckNow { Invoke-TI 'Check for updates'; Start-Sleep -Milliseconds 300 }
    Mode 'newer'; CheckNow
    Check 'newer: says 99.0.0 is available' (Wait-Until { Has-Text '99.0.0 is available.' } 8) ((Texts | Select-Object -Last 12) -join '; ')
    Check 'newer: shows the notes as plain text' (Has-Text 'What is new*first thing*')
    Check 'newer: Open download page and Skip this version are there' ((Find-TI 'Open download page' 'Button') -ne $null -and (Find-TI 'Skip this version' 'Button') -ne $null)
    $lg = Get-Content "$modeFile.log" -Raw
    Check 'the request carried only the user agent TaskIsland and no cookie' ($lg -match 'UA=TaskIsland' -and $lg -match 'cookie=None')
    Mode 'same'; CheckNow
    Check 'same: you have the latest version' (Wait-Until { Has-Text "You have the latest version ($current)." } 8) ((Texts | Select-Object -Last 12) -join '; ')
    Check 'same: the download buttons are gone' ((Find-TI 'Open download page' 'Button') -eq $null)
    Mode 'broken'; CheckNow
    Check 'broken JSON: could not reach GitHub' (Wait-Until { Has-Text 'Could not reach GitHub*' } 8)
    Mode 'notfound'; CheckNow
    Check '404: could not reach GitHub' (Wait-Until { Has-Text 'Could not reach GitHub*' } 8)
    Mode 'redirect'; CheckNow
    Check 'a redirect is not followed: could not reach GitHub' (Wait-Until { Has-Text 'Could not reach GitHub*' } 8)
    Mode 'draft'; CheckNow
    Check 'a draft release is ignored: could not reach GitHub' (Wait-Until { Has-Text 'Could not reach GitHub*' } 8)
    Mode 'prerelease'; CheckNow
    Check 'a pre-release is ignored: could not reach GitHub' (Wait-Until { Has-Text 'Could not reach GitHub*' } 8)
    Mode 'big'; CheckNow
    Check '5 MB reply: could not reach GitHub (1 MB limit)' (Wait-Until { Has-Text 'Could not reach GitHub*' } 12)
    Check 'the app still answers after the 5 MB reply' ((Find-TI 'Check for updates' 'Button') -ne $null)
    Mode 'slow'; $t0 = Get-Date; CheckNow
    Check 'slow reply: gives up after about 10 s' ((Wait-Until { Has-Text 'Could not reach GitHub*' } 14) -and ((Get-Date) - $t0).TotalSeconds -lt 14) (((Get-Date) - $t0).TotalSeconds)
    Mode 'newer'; CheckNow
    Check 'newer again' (Wait-Until { Has-Text '99.0.0 is available.' } 8)
    Invoke-TI 'Skip this version'; Start-Sleep -Milliseconds 600
    Check 'Skip this version: remembered in the database' ((Db "select SettingValue from Settings where SettingKey='SkippedVersion'") -eq '99.0.0')
    Check 'and the page says you chose to skip it' (Has-Text '99.0.0 is available. You chose to skip it.')
    Check 'last try time is saved' ((Db "select SettingValue from Settings where SettingKey='LastUpdateCheckAt'") -match '^\d{4}-')
    Check 'still nothing is scheduled: the daily switch stayed off' ((Db "select ifnull(SettingValue,'') from Settings where SettingKey='UpdateCheckEnabled'") -ne 'true')

    # ---- 2. the question card ----
    Fresh
    $env:TASKISLAND_UPDATE_URL = "http://127.0.0.1:$port/latest"; Mode 'newer'; Remove-Item "$modeFile.log" -ErrorAction SilentlyContinue
    $p = Start-TI $root @('--pop-seconds','3600')
    Tray 0x203
    Check 'the first panel opening asks the question' (Wait-Until { Has-Text 'Check for new versions?' } 6) ((Texts | Select-Object -First 8) -join '; ')
    Check 'the question says nothing about you is sent' (Has-Text '*Nothing about you or your tasks is sent*')
    Invoke-TI 'No'; Start-Sleep -Milliseconds 800
    Check 'No: asked, and the check stays off' ((Db "select SettingValue from Settings where SettingKey='UpdateAsked'") -eq 'true' -and (Db "select SettingValue from Settings where SettingKey='UpdateCheckEnabled'") -eq 'false')
    Check 'after No the card is gone' (-not (Has-Text 'Check for new versions?'))
    Stop-TI; Start-Sleep -Milliseconds 800
    $p = Start-TI $root @('--pop-seconds','3600'); Tray 0x203
    Check 'it is not asked again' (-not (Has-Text 'Check for new versions?'))
    Check 'and nothing connected, nothing reached the server' ((Connections).Count -eq 0 -and -not (Test-Path "$modeFile.log"))

    Fresh
    $env:TASKISLAND_UPDATE_URL = "http://127.0.0.1:$port/latest"; $env:TASKISLAND_UPDATE_DELAY_SECONDS = '3'; Mode 'newer'; Remove-Item "$modeFile.log" -ErrorAction SilentlyContinue
    $p = Start-TI $root @('--pop-seconds','3600'); Tray 0x203
    Check 'asked again on a fresh copy' (Wait-Until { Has-Text 'Check for new versions?' } 6)
    Invoke-TI 'Yes'; Start-Sleep -Milliseconds 800
    Check 'Yes: checking is switched on' ((Db "select SettingValue from Settings where SettingKey='UpdateCheckEnabled'") -eq 'true')
    Check 'the daily check ran by itself (shortened start delay)' (Wait-Until { Test-Path "$modeFile.log" } 12)
    Start-Sleep -Seconds 2
    Keys '{ESC}'; Start-Sleep -Milliseconds 800   # close the panel
    Tray 0x203                                    # and open it again
    Check 'the panel says one line: TaskIsland 99.0.0 is available' (Wait-Until { Has-Text 'TaskIsland 99.0.0 is available' } 6) ((Texts | Select-Object -First 10) -join '; ')
    Check 'the notice has a Details button' ((Find-TI 'Details' 'Button') -ne $null)
    Check 'the time of the try is saved and the next one is 24 hours away (only one request so far)' ((@(Get-Content "$modeFile.log")).Count -eq 1)
    Stop-TI; Start-Sleep -Milliseconds 800
    $p = Start-TI $root @('--pop-seconds','3600'); Tray 0x203
    Check 'after a restart the 24 hours still count (no second request)' ((@(Get-Content "$modeFile.log")).Count -eq 1)
    Check 'the same version is not announced twice' (-not (Has-Text 'TaskIsland 99.0.0 is available'))

    # ---- 3. the real GitHub, once ----
    Fresh
    $p = Start-TI $root @('--pop-seconds','3600','--settings','about')
    Check 'real address: nothing connected while the check is off' ((Connections).Count -eq 0)
    $seen = @{}
    Invoke-TI 'Check for updates'
    $end = (Get-Date).AddSeconds(8)
    while ((Get-Date) -lt $end) { foreach ($c in (Connections)) { $seen["$($c.RemoteAddress):$($c.RemotePort)"] = $true }; Start-Sleep -Milliseconds 100 }
    $hosts = @($seen.Keys | ForEach-Object { ($_ -split ':')[-1] } | Sort-Object -Unique)
    "info  remote endpoints seen during the check: $($seen.Keys -join ', ')"
    Check 'real address: one remote address, port 443' (@($seen.Keys | ForEach-Object { ($_ -replace ':\d+$','') } | Sort-Object -Unique).Count -le 2 -and $seen.Count -ge 1 -and $hosts.Count -eq 1 -and $hosts[0] -eq '443') ($seen.Keys -join ', ')
    "info  answer: " + ((Texts | Where-Object { $_ -like '*version*' -or $_ -like 'Could not*' } | Select-Object -First 3) -join ' | ')
    Start-Sleep -Seconds 12
    Check 'real address: the connection is closed again after the check' ((Connections | Where-Object { $_.State -eq 'Established' }).Count -eq 0)
}
finally {
    Stop-TI
    Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
    $env:TASKISLAND_UPDATE_URL = $null; $env:TASKISLAND_UPDATE_DELAY_SECONDS = $null
}
if ($global:fails -eq 0) { 'ALL PASSED' } else { "$($global:fails) FAILED" }
