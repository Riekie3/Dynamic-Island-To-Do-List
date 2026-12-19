# This week card and the weekly note (docs/V1.2-BUILD.md, F3 and F7). Temporary data folder, Debug build.
# Seeds history (seed_week.py): this week Mon..today = 3,1,4,2,5 (days that already began), last week 14, two weeks back 6.
# Checks: the card from the More menu, the numbers, arrows (earlier / later, none past the oldest entry), Esc, a tick shows up in
# today's bar, the once-a-week note with "See summary", no second note, the setting that turns it off, and no note when last
# week had nothing. Run the Debug build first (dotnet build) and close other Debug copies of TaskIsland.
$sp = $PSScriptRoot
. "$sp\uia.ps1"
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$root\Data\taskisland.db" $sql }
function Click([string]$name, [string]$type = 'Button') { Invoke-TI $name $type }
function Keys([string]$keys) { if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }; [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 700 }
function Texts { @(Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Text' } | ForEach-Object { $_.Current.Name }) }
function Has-Text([string]$like) { @(Texts | Where-Object { $_ -like $like }).Count -ge 1 }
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
function Fresh([bool]$history = $true) {
    Stop-TI; Start-Sleep -Milliseconds 800
    if (Test-Path $root) { Remove-Item $root -Recurse -Force }
    $p = Start-TI $root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Seconds 1
    python -I "$sp\seed_today.py" "$root\Data\taskisland.db" | Out-Null
    if ($history) { python -I "$sp\seed_week.py" "$root\Data\taskisland.db" | Out-Null }
    python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('CollapseOnClickOutside','false')); c.commit()" "$root\Data\taskisland.db"
}
function Start-App { $script:p = Start-TI $root @('--pop-seconds','3600') }

$root = "$env:TEMP\TaskIslandWeek"
$today = Get-Date
$idx = (([int]$today.DayOfWeek) + 6) % 7                      # Monday = 0
$thisWeek = @(3,1,4,2,5,0,0); $total = 0; for ($i = 0; $i -le $idx; $i++) { $total += $thisWeek[$i] }
$diff = $total - 14
$expectHead = if ($diff -gt 0) { "$total done, $diff more than last week" } elseif ($diff -lt 0) { "$total done, $(-$diff) fewer than last week" } else { "$total done, the same as last week" }
$dayName = $today.ToString('ddd', [Globalization.CultureInfo]::InvariantCulture)

# ---- 1. the card ----
Fresh
Start-App
Tray 0x203
Check 'panel is open' ((Find-TI 'Add a new task' 'Edit') -ne $null)
Check 'the weekly note shows on the first opening of the week' (Has-Text 'Last week: 14 done') ((Texts | Select-Object -First 30) -join '; ')
Check 'the note has a See summary button' ((Find-TI 'See summary' 'Button') -ne $null)
Click 'See summary'; Start-Sleep -Milliseconds 700
Check 'See summary opens last week' ((Has-Text 'Last week') -and (Has-Text '14 done, 8 more than the week before')) ((Texts | Select-Object -First 30) -join '; ')
Check 'the card knows the dates' (Has-Text '* to *')
Click 'Later week'; Start-Sleep -Milliseconds 500
Check 'Later week goes to this week' ((Has-Text 'This week') -and (Has-Text $expectHead)) ((Texts | Select-Object -First 30) -join '; ')
Check 'there is no later week than this one' ((Find-TI 'Later week' 'Button').Current.IsEnabled -eq $false)
Check 'seven bars with their counts' (@(Get-TIAll | Where-Object { $_.Current.Name -match '^(Mon|Tue|Wed|Thu|Fri|Sat|Sun): \d+ done$' } ).Count -eq 7) ((Find-TILike '*: * done' | ForEach-Object { $_.Current.Name }) -join ',')
Check 'the bar of today has its count' (@(@(Find-TILike "${dayName}: * done")).Count -ge 1)
Check 'streak line is shown' (Has-Text 'Streak: * day*')
Check 'focus minutes are added up (25 + 50 + 60 = 2 h 15 min)' (Has-Text 'Focus: 2 h 15 min')
Click 'Earlier week'; Click 'Earlier week'; Start-Sleep -Milliseconds 500
Check 'two weeks back: 6 done' ((Has-Text 'Earlier week') -and (Has-Text '6 done*'))
Check 'no earlier week than the oldest entry' ((Find-TI 'Earlier week' 'Button').Current.IsEnabled -eq $false)
Check 'the card has no "cleared before 1.2.0" note on a new database' (-not (Has-Text 'Tasks cleared before*'))
Keys '{ESC}'
Check 'Esc closes the card, the panel stays' ((Find-TI 'Close summary' 'Button') -eq $null -and (Find-TI 'Add a new task' 'Edit') -ne $null)

# ---- 2. a tick shows up in today's bar ----
Click 'All'
$before = [int](Db "select count(*) from DoneLog")
Toggle-TI 'Buy milk'; Start-Sleep -Milliseconds 900
Check 'ticking adds a line to the history' (([int](Db "select count(*) from DoneLog")) -eq $before + 1)
Click 'More options'; Click 'This week' 'MenuItem'; Start-Sleep -Milliseconds 700
$todayBar = (Find-TILike "${dayName}: * done" | Select-Object -First 1).Current.Name
$todayCount = [int](($todayBar -split ': ')[1] -split ' ')[0]
$expectToday = $thisWeek[$idx] + 1
Check 'today bar counted the new tick' ($todayCount -eq $expectToday) "$todayBar (expected $expectToday)"
Click 'Close summary'; Start-Sleep -Milliseconds 400   # un-ticking taking the line away is covered by the unit tests (ActivityLogTests)

# ---- 3. only once a week ----
Keys '{ESC}'; Start-Sleep -Milliseconds 800
Check 'the week was remembered' ((Db "select SettingValue from Settings where SettingKey='LastWeeklyNote'") -match '^\d{4}-\d{2}-\d{2}$') (Db "select SettingValue from Settings where SettingKey='LastWeeklyNote'")
Tray 0x203; Start-Sleep -Milliseconds 600
Check 'opening the panel again shows no second note' (-not (Has-Text 'Last week: *'))

# ---- 4. the setting turns it off ----
Fresh
python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('WeeklyNote','false')); c.commit()" "$root\Data\taskisland.db"
Start-App
Tray 0x203
Check 'with the setting off there is no note' (-not (Has-Text 'Last week: *'))

# ---- 5. nothing last week: no note ----
Fresh $false
Start-App
Tray 0x203
Check 'no history, no note' (-not (Has-Text 'Last week: *'))
Click 'More options'; Click 'This week' 'MenuItem'; Start-Sleep -Milliseconds 700
Check 'an empty week says so' (Has-Text 'Nothing done yet this week')
Check 'and cannot go back' ((Find-TI 'Earlier week' 'Button').Current.IsEnabled -eq $false)

Stop-TI
if ($global:fails -eq 0) { 'ALL PASSED' } else { "$($global:fails) FAILED" }
