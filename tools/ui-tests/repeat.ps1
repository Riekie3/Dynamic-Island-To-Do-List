# Repeating tasks and typed dates (docs/V1.2-BUILD.md, B6). Temporary data folder, Debug build.
# Types dates into the add box, checks the preview line, adds, ticks and unticks a repeating task, and sets a repeat in the
# edit form. Run the Debug build first (dotnet build) and close other Debug copies of TaskIsland.
$sp = $PSScriptRoot
. "$sp\uia.ps1"
Add-Type -Namespace RP -Name W -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
public delegate bool EnumProc(System.IntPtr h, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder s, int n);
'@
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Tray([int]$msg) {
    $cb = [RP.W+EnumProc] { param($h, $l)
        $x = 0; [void][RP.W]::GetWindowThreadProcessId($h, [ref]$x)
        if ($x -eq $script:TIProc.Id) { $sb = New-Object System.Text.StringBuilder 256; [void][RP.W]::GetClassName($h, $sb, 256); if ($sb.ToString() -like 'WindowsForms*') { [void][RP.W]::PostMessage($h, 0x800, [IntPtr]0, [IntPtr]$msg) } }
        $true }
    [void][RP.W]::EnumWindows($cb, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$root\Data\taskisland.db" $sql }
function Click([string]$name, [string]$type = 'Button') { Invoke-TI $name $type }
function Add([string]$text) { Set-TIText 'Add a new task' $text; Click 'Add task'; Start-Sleep -Milliseconds 600 }

$root = "$env:TEMP\TaskIslandRepeat"
if (Test-Path $root) { Remove-Item $root -Recurse -Force }
$p = Start-TI $root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Seconds 1
python -I "$sp\seed.py" "$root\Data\taskisland.db" | Out-Null
# Start from an empty list so every new row is on screen (the panel only draws the rows that fit).
# The test must not lose the panel when another window takes the focus for a moment (click outside = off).
python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('delete from Tasks'); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('CollapseOnClickOutside','false')); c.commit()" "$root\Data\taskisland.db"
$p = Start-TI $root @('--pop-seconds','3600')
Tray 0x203
Check 'panel is open' ((Find-TI 'Add a new task' 'Edit') -ne $null)

# 1. The preview line follows the typed words.
Set-TIText 'Add a new task' 'Water plants every day 8pm'
Check 'preview shows time and repeat' ((@(Find-TILike '* 8:00 PM * Daily')).Count -eq 1) ((Find-TILike '*Daily*' | ForEach-Object { $_.Current.Name }) -join ',')
Check 'ignore button is there' ((Find-TI 'Ignore the date' 'Button') -ne $null)
Click 'Add task'; Start-Sleep -Milliseconds 700
Check 'add box is empty again' ((Get-TIText 'Add a new task') -eq '')
Check 'title without the date words' ((Db "select count(*) from Tasks where Title='Water plants' and DeletedAt is null") -eq '1')
Check 'repeat and time saved' ((Db "select RepeatRule||','||DueHasTime||','||substr(DueDate,12,5) from Tasks where Title='Water plants'") -eq 'Daily,1,20:00') (Db "select RepeatRule,DueHasTime,DueDate from Tasks where Title='Water plants'")
Check 'anchor day saved' ((Db "select RepeatAnchorDay=cast(substr(DueDate,9,2) as int) from Tasks where Title='Water plants'") -eq '1')
Check 'preview is gone after adding' ((Find-TI 'Ignore the date' 'Button') -eq $null)

# 2. The cross keeps the words as typed.
Set-TIText 'Add a new task' 'Pay bill tomorrow'
Check 'preview for tomorrow' ((@(Find-TILike 'Tomorrow')).Count -ge 1)
Click 'Ignore the date'
Check 'cross hides the preview' ((Find-TI 'Ignore the date' 'Button') -eq $null)
Click 'Add task'; Start-Sleep -Milliseconds 700
Check 'words kept, no date' ((Db "select Title||'|'||ifnull(DueDate,'none') from Tasks where Title like 'Pay bill%'") -eq 'Pay bill tomorrow|none') (Db "select Title,DueDate from Tasks where Title like 'Pay bill%'")

# 3. A plain sentence gets no preview.
Set-TIText 'Add a new task' 'Read chapter 12'
Check 'no preview for a number' ((Find-TI 'Ignore the date' 'Button') -eq $null)
Set-TIText 'Add a new task' ''

# 4. Tick: the next one appears with a bar; untick: it is removed again.
Toggle-TI 'Water plants'; Start-Sleep -Milliseconds 800
Check 'one done and one open after the tick' ((Db "select sum(IsCompleted)||'/'||count(*) from Tasks where Title='Water plants'") -eq '1/2') (Db "select IsCompleted,DueDate from Tasks where Title='Water plants'")
Check 'next task has the same rule' ((Db "select count(*) from Tasks where Title='Water plants' and IsCompleted=0 and RepeatRule='Daily'") -eq '1')
Check 'bar says what comes next' ((@(Find-TILike 'Next: *')).Count -ge 1)
Start-Sleep -Seconds 3
Click 'Completed' 'RadioButton'
Toggle-TI 'Water plants'; Start-Sleep -Milliseconds 800
Check 'untick removed the created task' ((Db "select count(*)||'/'||sum(IsCompleted) from Tasks where Title='Water plants'") -eq '1/0') (Db "select IsCompleted from Tasks where Title='Water plants'")
Check 'rule is kept' ((Db "select RepeatRule from Tasks where Title='Water plants'") -eq 'Daily')
Click 'Active' 'RadioButton'

# 5. The edit form: choose Monthly for a task without a date, by keyboard.
$row = Find-TI 'Pay bill tomorrow' 'CheckBox'
$row.SetFocus(); Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait('{F2}'); Start-Sleep -Milliseconds 800
Check 'edit form has the Repeat row' ((Find-TI 'Repeat Monthly' 'Button') -ne $null)
Click 'Repeat Monthly'
Click 'Save task'; Start-Sleep -Milliseconds 800
Check 'monthly saved and a date was set' ((Db "select RepeatRule||'|'||(DueDate is not null) from Tasks where Title='Pay bill tomorrow'") -eq 'Monthly|1') (Db "select RepeatRule,DueDate from Tasks where Title='Pay bill tomorrow'")
Check 'row shows the repeat' ((@(Find-TILike 'Monthly')).Count -ge 1)

# 6. Never turns it off again.
$row = Find-TI 'Pay bill tomorrow' 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait('{F2}'); Start-Sleep -Milliseconds 800
Click 'Repeat Never'; Click 'Save task'; Start-Sleep -Milliseconds 800
Check 'never clears the rule' ((Db "select ifnull(RepeatRule,'none')||'|'||ifnull(RepeatAnchorDay,'none') from Tasks where Title='Pay bill tomorrow'") -eq 'none|none')

Stop-TI
if ($global:fails -eq 0) { 'ALL PASSED' } else { "$global:fails FAILED" }
