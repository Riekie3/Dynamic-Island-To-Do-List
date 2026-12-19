# Focus timer (docs/V1.2-BUILD.md, F5 to F7). Temporary data folder, Debug build, sessions shortened with --focus-seconds.
# Starts a session from the edit form, hovers the pill for its buttons, pause / resume / +5 min, restart with a running and a
# paused session, the end (pill with Done / Another / Close), an end that happened while the app was closed, ticking the task,
# a second start (Confirm card) and a reminder that takes the pill and gives it back. Run the Debug build first (dotnet build),
# close other Debug copies of TaskIsland and keep the mouse still (the script moves it onto the pill itself).
$sp = $PSScriptRoot
. "$sp\uia.ps1"
Add-Type -AssemblyName System.Drawing
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$root\Data\taskisland.db" $sql }
function Click([string]$name, [string]$type = 'Button') { Invoke-TI $name $type }
function Keys([string]$keys) { if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }; [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 600 }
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
function HoverPill { $r = (Get-TIWindow).Current.BoundingRectangle; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.X + $r.Width / 2)), ([int]($r.Y + 14)); Start-Sleep -Milliseconds 1400 }
function MouseAway { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point 20, 700; Start-Sleep -Milliseconds 1200 }
# The pill has no automation name of its own that UI Automation can read; the minutes text on the focus pill is the sign.
function PillText { $e = Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Text' -and $_.Current.Name -match '^\d+ min( \(paused\)| .+)?$' } | Select-Object -First 1; if ($e) { $e.Current.Name } else { '' } }
function AlertShown([string]$like) { @(Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Text' -and $_.Current.Name -like $like }).Count -ge 1 }
function Wait-Until([scriptblock]$cond, [int]$seconds = 15) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { if (& $cond) { return $true }; Start-Sleep -Milliseconds 400 }; return $false }
function Open-Panel { Tray 0x203 }
function Start-App([string[]]$extra = @('--focus-seconds','120')) { $script:p = Start-TI $root (@('--pop-seconds','3600') + $extra) }
function Start-FocusOn([string]$title) {
    Click 'All'
    $row = Find-TI $title 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
    Keys '{F2}'; Start-Sleep -Milliseconds 600
    Click 'Start focus on this task'; Start-Sleep -Milliseconds 1200
}
function Fresh([string]$dueIn = '') {
    Stop-TI; Start-Sleep -Milliseconds 800
    if (Test-Path $root) { Remove-Item $root -Recurse -Force }
    $p = Start-TI $root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Seconds 1
    if ($dueIn) { python -I "$sp\seed_focus.py" "$root\Data\taskisland.db" $dueIn | Out-Null } else { python -I "$sp\seed_focus.py" "$root\Data\taskisland.db" | Out-Null }
    python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('CollapseOnClickOutside','false')); c.commit()" "$root\Data\taskisland.db"
}

$root = "$env:TEMP\TaskIslandFocus"

# ---- 1. start from the edit form ----
Fresh
Start-App @('--focus-seconds','120')
Open-Panel
Check 'panel is open' ((Find-TI 'Add a new task' 'Edit') -ne $null)
Start-FocusOn 'Buy milk'
Check 'the panel closed and the island shows the focus pill' ((Find-TI 'Add a new task' 'Edit') -eq $null -and (PillText) -like '* min') (PillText)
Check 'the session is saved as one setting' ((Db "select SettingValue from Settings where SettingKey='FocusState'") -like 'focus1|*') (Db "select SettingValue from Settings where SettingKey='FocusState'")

# ---- 2. hover: buttons ----
HoverPill
Check 'hover shows Pause, +5 min and Stop' ((Find-TI 'Pause focus' 'Button') -ne $null -and (Find-TI 'Add 5 minutes' 'Button') -ne $null -and (Find-TI 'Stop focus' 'Button') -ne $null)
Click 'Pause focus'; Start-Sleep -Milliseconds 800
Check 'pause is saved (time left stored)' ((Db "select SettingValue from Settings where SettingKey='FocusState'").Split('|')[4] -ne '-') (Db "select SettingValue from Settings where SettingKey='FocusState'")
Check 'the button turns into Resume and the name says paused' ((Find-TI 'Resume focus' 'Button') -ne $null -and (PillText) -like '*(paused)*') (PillText)
Click 'Resume focus'; Start-Sleep -Milliseconds 800
Check 'resume clears the stored time left' ((Db "select SettingValue from Settings where SettingKey='FocusState'").Split('|')[4] -eq '-')
Click 'Add 5 minutes'; Start-Sleep -Milliseconds 800
Check '+5 min adds to the planned minutes' ((Db "select SettingValue from Settings where SettingKey='FocusState'").Split('|')[5] -eq '7') (Db "select SettingValue from Settings where SettingKey='FocusState'")
MouseAway
Check 'mouse away: back to the small pill, no buttons' ((Find-TI 'Pause focus' 'Button') -eq $null -and (PillText) -match '^\d+ min$') (PillText)

# ---- 3. restart with a running session, then with a paused one ----
Stop-TI; Start-Sleep -Milliseconds 800
Start-App @('--focus-seconds','120'); $null = Wait-Until { (PillText) -ne '' }   # the startup face covers the pill for a few seconds
Check 'a running session continues after a restart' ((PillText) -match '^\d+ min') (PillText)
HoverPill; Click 'Pause focus'; Start-Sleep -Milliseconds 800; MouseAway
Stop-TI; Start-Sleep -Milliseconds 800
Start-App @('--focus-seconds','120'); $null = Wait-Until { (PillText) -ne '' }   # the startup face covers the pill for a few seconds
Check 'a paused session stays paused after a restart' ((PillText) -like '*(paused)*') (PillText)
HoverPill
Check 'and offers Resume' ((Find-TI 'Resume focus' 'Button') -ne $null)

# ---- 4. a second start asks first ----
MouseAway
Open-Panel
Click 'All'
$row = Find-TI 'Pay rent' 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
Keys '{F2}'; Start-Sleep -Milliseconds 600
Click 'Start focus on this task'; Start-Sleep -Milliseconds 800
Check 'the Confirm card asks before replacing the running session' ((@(Find-TILike 'Start a new focus session?')).Count -ge 1 -and (Find-TI 'Add a new task' 'Edit') -ne $null)
Click 'Cancel'; Start-Sleep -Milliseconds 600
Check 'Cancel keeps the old session' ((Db "select SettingValue from Settings where SettingKey='FocusState'") -like 'focus1|1|*' -or (Db "select count(*) from Settings where SettingKey='FocusState' and SettingValue like 'focus1|%'") -eq '1')
Start-Sleep -Milliseconds 300   # Cancel on the card also closes the edit form behind it

# ---- 5. ticking the task ends its session ----
$tick = Find-TI 'Buy milk' 'CheckBox'
if ($tick) { Toggle-TI 'Buy milk'; Start-Sleep -Milliseconds 900 }
Check 'ticking the task stops the session' ((Db "select SettingValue from Settings where SettingKey='FocusState'") -eq '') (Db "select SettingValue from Settings where SettingKey='FocusState'")

# ---- 6. the end of a session ----
Fresh
Start-App @('--focus-seconds','6')
Open-Panel
Start-FocusOn 'Buy milk'
Check 'the session runs' ((PillText) -match '^\d+ min')
Check 'when it ends the pill says so with Done, Another and Close' (Wait-Until { (Find-TI 'Another 25 minutes' 'Button') -ne $null } 14) ((Dump-TI | Select-Object -First 8) -join '; ')
Check 'the pill has Done and Close too' ((Find-TI 'Done' 'Button') -ne $null -and (Find-TI 'Close' 'Button') -ne $null)
Check 'the finished session is written to FocusLog (1 minute)' ((Db "select Minutes from FocusLog") -eq '1') (Db "select Minutes from FocusLog")
Check 'no session is saved any more' ((Db "select SettingValue from Settings where SettingKey='FocusState'") -eq '')
Click 'Done'; Start-Sleep -Milliseconds 1000
Check 'Done ticks the task' ((Db "select IsCompleted from Tasks where Title='Buy milk'") -eq '1')
Check 'the tick is in the history' ((Db "select count(*) from DoneLog") -eq '1')
Check 'the pill goes back to the normal notch' (Wait-Until { (PillText) -eq '' } 12) (PillText)

# ---- 7. an end that happened while the app was closed ----
Fresh
Start-App @('--focus-seconds','5')
Open-Panel
Start-FocusOn 'Pay rent'
Stop-TI; Start-Sleep -Seconds 9
Start-App @('--focus-seconds','5')
Check 'found ended at start: the pill says when it finished' (Wait-Until { @(Find-TILike 'Focus finished at*').Count -ge 1 -or @(Find-TILike '*Focus finished at*').Count -ge 1 } 12) ((Dump-TI | Select-Object -First 8) -join '; ')
Check 'and the minutes were logged' ((Db "select count(*) from FocusLog") -eq '1')

# ---- 8. a reminder takes the pill and gives it back ----
Fresh '40'
Start-App @('--focus-seconds','300')
Open-Panel
Start-FocusOn 'Buy milk'
Check 'the focus pill is up before the reminder' ((PillText) -match '^\d+ min')
Check 'the reminder takes the pill' (Wait-Until { AlertShown '*Plan holiday*' } 50) (PillText)
Check 'when its alert ends the focus pill is back' (Wait-Until { (PillText) -match '^\d+ min' } 20) (PillText)

# ---- 9. Stop before the end logs the whole minutes done (needs a real minute) ----
Fresh
Start-App @('--focus-seconds','180')
Open-Panel
Start-FocusOn 'Buy milk'
Start-Sleep -Seconds 63
HoverPill; Click 'Stop focus'; Start-Sleep -Milliseconds 900; MouseAway
Check 'Stop after a little over a minute logs 1 minute' ((Db "select Minutes from FocusLog") -eq '1') (Db "select Minutes from FocusLog")
Check 'and the session is gone' ((Db "select SettingValue from Settings where SettingKey='FocusState'") -eq '' -and (PillText) -eq '')

# ---- 10. Reset drops a running session and its minutes do not land in the emptied history ----
Fresh
Start-App @('--focus-seconds','180','--settings','data')
Open-Panel
Start-FocusOn 'Buy milk'
Start-Sleep -Seconds 63   # one whole minute is done, so a plain Stop would log it
Invoke-TI ('Reset everything' + [char]0x2026); Start-Sleep -Milliseconds 900
Invoke-TI 'Reset everything'; Start-Sleep -Seconds 3
Check 'Reset: no session is saved' ((Db "select ifnull(SettingValue,'') from Settings where SettingKey='FocusState'") -eq '') (Db "select SettingValue from Settings where SettingKey='FocusState'")
Check 'Reset: the history stays empty (no focus minutes land in it)' ((Db "select count(*) from FocusLog") -eq '0') (Db "select count(*) from FocusLog")
Check 'Reset: the pill is gone' ((PillText) -eq '')

Stop-TI
if ($global:fails -eq 0) { 'ALL PASSED' } else { "$($global:fails) FAILED" }
