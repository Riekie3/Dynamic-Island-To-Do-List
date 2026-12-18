# Snooze and Done on reminders (docs/V1.2-BUILD.md, C5). Temporary data folders, Debug build, one app per case.
# Run the Debug build first (dotnet build) and close other Debug copies of TaskIsland. Keep the mouse still while it runs.
$sp = $PSScriptRoot
. "$sp\uia.ps1"
Add-Type -Namespace SZ -Name W -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
public delegate bool EnumProc(System.IntPtr h, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, System.IntPtr e);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
'@
[void][SZ.W]::SetProcessDPIAware()
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Tray([int]$msg) {
    $cb = [SZ.W+EnumProc] { param($h, $l)
        $x = 0; [void][SZ.W]::GetWindowThreadProcessId($h, [ref]$x)
        if ($x -eq $script:TIProc.Id) { $sb = New-Object System.Text.StringBuilder 256; [void][SZ.W]::GetClassName($h, $sb, 256); if ($sb.ToString() -like 'WindowsForms*') { [void][SZ.W]::PostMessage($h, 0x800, [IntPtr]0, [IntPtr]$msg) } }
        $true }
    [void][SZ.W]::EnumWindows($cb, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$script:root\Data\taskisland.db" $sql }
function Press($e) { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 900 }
function Wait-For([string]$name, [string]$type = 'Button', [int]$seconds = 25) {
    $t0 = Get-Date
    while (((Get-Date) - $t0).TotalSeconds -lt $seconds) { $e = Find-TI $name $type; if ($e) { return $e }; Start-Sleep -Milliseconds 250 }
    return $null
}
# One app on a fresh data folder: $pill = ReminderPillAlert, $tasks = seed specs "list:title:seconds".
function Start-Case([string]$name, [string]$pill, [string[]]$tasks) {
    $script:root = "$env:TEMP\TaskIslandSnooze_$name"
    if (Test-Path $script:root) { Remove-Item $script:root -Recurse -Force }
    $null = Start-TI $script:root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Milliseconds 800
    python -I "$sp\seed_p5.py" "$script:root\Data\taskisland.db" - $pill @tasks | Out-Null
    python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('ReminderAlertWidthPercent','0')); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('CollapseOnClickOutside','false')); c.commit()" "$script:root\Data\taskisland.db"
    $script:fgBefore = Get-FgTitle
    $null = Start-TI $script:root @('--pop-seconds','3600')
}

# 1. Done on one due task.
Start-Case 'done' 'true' @('1:Snooze test done:4')
$done = Wait-For 'Done'
Check 'one due task shows Done' ($done -ne $null)
Check 'and the three snoozes' ((Find-TI 'Snooze 10 minutes' 'Button') -ne $null -and (Find-TI 'Snooze 1 hour' 'Button') -ne $null -and (Find-TI 'Snooze until tomorrow' 'Button') -ne $null)
Check 'the window in front stays in front' ((Get-FgTitle) -eq $script:fgBefore) "before='$script:fgBefore' now='$(Get-FgTitle)'"
if ($done) { Press $done }
Check 'Done ticks the task' ((Db "select IsCompleted from Tasks where Title='Snooze test done'") -eq '1')
Check 'the buttons are gone again' ((Find-TI 'Done' 'Button') -eq $null)
Stop-TI

# 2. 10 minutes.
Start-Case 'ten' 'true' @('1:Snooze test ten:4')
$b = Wait-For 'Snooze 10 minutes'
if ($b) { Press $b }
$mins = Db "select round((julianday(SnoozedUntil)-julianday('now','localtime'))*1440) from Tasks where Title='Snooze test ten'"
Check 'snoozed about 10 minutes ahead' ([int][double]$mins -in 9,10) "minutes=$mins"
Check 'task still open, reminder mark cleared' ((Db "select IsCompleted||','||(ReminderShownAt is null) from Tasks where Title='Snooze test ten'") -eq '0,1')
Check 'buttons gone after the click' ((Find-TI 'Snooze 1 hour' 'Button') -eq $null)
Stop-TI

# 3. Tomorrow 9:00.
Start-Case 'tomorrow' 'true' @('1:Snooze test tomorrow:4')
$b = Wait-For 'Snooze until tomorrow'
if ($b) { Press $b }
$want = (Get-Date).Date.AddDays(1).ToString('yyyy-MM-ddT09:00:00')
Check 'snoozed to tomorrow 09:00' ((Db "select SnoozedUntil from Tasks where Title='Snooze test tomorrow'") -eq $want) (Db "select SnoozedUntil from Tasks where Title='Snooze test tomorrow'")
Stop-TI

# 4. Two tasks together: no Done, three snoozes, both snoozed by one click.
Start-Case 'two' 'true' @('1:Snooze test A:4', '1:Snooze test B:4')
$b = Wait-For 'Snooze 1 hour'
Check 'two tasks: no Done button' ($b -ne $null -and (Find-TI 'Done' 'Button') -eq $null)
if ($b) { Press $b }
Check 'one click snoozes both' ((Db "select count(*) from Tasks where SnoozedUntil is not null") -eq '2')
Stop-TI

# 5. A press on a button released beside it neither clicks it nor opens the panel nor moves the island.
Start-Case 'press' 'true' @('1:Snooze test press:4')
$b = Wait-For 'Snooze 10 minutes'
if ($b) {
    $win = (Get-TIWindow).Current.BoundingRectangle
    $r = $b.Current.BoundingRectangle
    $x = [int]($r.Left + $r.Width / 2); $y = [int]($r.Top + $r.Height / 2)
    $offBefore = Db "select ifnull((select SettingValue from Settings where SettingKey='HorizontalOffset'),'0')||','||ifnull((select SettingValue from Settings where SettingKey='TopMargin'),'0')"
    [void][SZ.W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
    [SZ.W]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 200            # left down on the button
    foreach ($i in 1..8) { [void][SZ.W]::SetCursorPos($x + $i * 12, $y + $i * 6); Start-Sleep -Milliseconds 40 }
    [SZ.W]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 800            # up, beside it
    $win2 = (Get-TIWindow).Current.BoundingRectangle
    Check 'the panel did not open' ((Find-TI 'Add a new task' 'Edit') -eq $null)
    Check 'the task was not snoozed' ((Db "select count(*) from Tasks where SnoozedUntil is not null") -eq '0')
    Check 'the island did not move' ($win.Left -eq $win2.Left -and $win.Top -eq $win2.Top) "$($win.Left),$($win.Top) -> $($win2.Left),$($win2.Top)"
    Check 'the place was not changed' ((Db "select ifnull((select SettingValue from Settings where SettingKey='HorizontalOffset'),'0')||','||ifnull((select SettingValue from Settings where SettingKey='TopMargin'),'0')") -eq $offBefore)
} else { Check 'the buttons showed up for the press test' $false }
Stop-TI

# 6. The panel offers the same buttons for a reminder that was not on the pill.
Start-Case 'bar' 'false' @('1:Snooze test bar:4')
Start-Sleep -Seconds 9
Tray 0x203
$d = Wait-For 'Reminder Done' 'Button' 8
Check 'panel shows the reminder bar' ($d -ne $null)
$h = Find-TI 'Reminder snooze 1 hour' 'Button'
if ($h) { Press $h }
$mins = Db "select round((julianday(SnoozedUntil)-julianday('now','localtime'))*1440) from Tasks where Title='Snooze test bar'"
Check 'bar snooze 1 hour works' ([int][double]$mins -in 59,60) "minutes=$mins"
Check 'bar is gone after the action' ((Find-TI 'Reminder Done' 'Button') -eq $null)
Check 'the row says Snoozed to ...' ((@(Find-TILike 'Snoozed to *')).Count -ge 1)
Stop-TI

if ($global:fails -eq 0) { 'ALL PASSED' } else { "$global:fails FAILED" }
