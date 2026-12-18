# Today view and search (docs/V1.2-BUILD.md, D6). Temporary data folder, Debug build.
# Chips and drop-down, counts, headings, adding in Today, editing a task out of Today, Ctrl+D / Ctrl+1 / Ctrl+0, search with
# two words in another order, ticking in the results, Esc twice. Run the Debug build first (dotnet build) and close other
# Debug copies of TaskIsland. Keep the mouse still while it runs.
$sp = $PSScriptRoot
. "$sp\uia.ps1"
Add-Type -Namespace TS -Name W -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
public delegate bool EnumProc(System.IntPtr h, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, System.IntPtr l);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder s, int n);
'@
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Tray([int]$msg) {
    $cb = [TS.W+EnumProc] { param($h, $l)
        $x = 0; [void][TS.W]::GetWindowThreadProcessId($h, [ref]$x)
        if ($x -eq $script:TIProc.Id) { $sb = New-Object System.Text.StringBuilder 256; [void][TS.W]::GetClassName($h, $sb, 256); if ($sb.ToString() -like 'WindowsForms*') { [void][TS.W]::PostMessage($h, 0x800, [IntPtr]0, [IntPtr]$msg) } }
        $true }
    [void][TS.W]::EnumWindows($cb, [IntPtr]::Zero); Start-Sleep -Milliseconds 900
}
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$root\Data\taskisland.db" $sql }
function Click([string]$name, [string]$type = 'Button') { Invoke-TI $name $type }
function Keys([string]$keys) { if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }; [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 700 }
function Rows { (Get-TIRows) -join ',' }
function Count-Text([string]$name) { @(Get-TIAll | Where-Object { $_.Current.Name -eq $name -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Text' }).Count }

$root = "$env:TEMP\TaskIslandTodaySearch"
if (Test-Path $root) { Remove-Item $root -Recurse -Force }
$p = Start-TI $root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Seconds 1
python -I "$sp\seed_today.py" "$root\Data\taskisland.db" | Out-Null
python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('CollapseOnClickOutside','false')); c.commit()" "$root\Data\taskisland.db"
$p = Start-TI $root @('--pop-seconds','3600')
Tray 0x203
Check 'panel is open' ((Find-TI 'Add a new task' 'Edit') -ne $null)

# 1. Chips: All, Today, then the lists.
Check 'Today chip is there' ((Find-TI 'Today' 'Button') -ne $null)
$names = @(Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and $_.Current.Name -in 'All','Today','Personal','Office Work' } | ForEach-Object { $_.Current.Name })
Check 'order is All, Today, Personal, Office Work' (($names -join ',') -eq 'All,Today,Personal,Office Work') ($names -join ',')
Click 'All'
Check 'All shows the open tasks' ((Rows) -like '*Pay rent*' -and (Rows) -like '*Plan holiday*') (Rows)

# 2. Today: late and due today, nothing else; completed-today only under Completed.
Click 'Today'
Check 'Today shows late and due-today tasks only' ((Rows) -eq 'Late report,Pay rent') (Rows)
Check 'Overdue heading is shown' ((Count-Text 'Overdue') -ge 1)
Check 'Today saved as the selected view' ((Db "select SettingValue from Settings where SettingKey='SelectedListId'") -eq '-1') (Db "select SettingValue from Settings where SettingKey='SelectedListId'")
Click 'Completed' 'RadioButton'
Check 'Completed in Today: only what was finished today' ((Rows) -eq 'Finished today') (Rows)
Click 'Active' 'RadioButton'

# 3. Adding in Today: no date typed = due today, the preview says Today, the cross removes it.
Set-TIText 'Add a new task' 'Water plants'
Check 'preview says Today' ((@(Find-TILike 'Today')).Count -ge 1 -and (Find-TI 'Ignore the date' 'Button') -ne $null)
Click 'Add task'; Start-Sleep -Milliseconds 700
Check 'task is due today' ((Db "select substr(DueDate,1,10) from Tasks where Title='Water plants'") -eq (Get-Date).ToString('yyyy-MM-dd')) (Db "select DueDate from Tasks where Title='Water plants'")
Check 'it is in the Today list' ((Rows) -like '*Water plants*') (Rows)
Set-TIText 'Add a new task' 'No date here'
Click 'Ignore the date'
Click 'Add task'; Start-Sleep -Milliseconds 700
Check 'cross: no date for that task' ((Db "select ifnull(DueDate,'none') from Tasks where Title='No date here'") -eq 'none') (Db "select DueDate from Tasks where Title='No date here'")
Check 'it left the view with a notice' ((Rows) -notlike '*No date here*' -and (@(Find-TILike 'Added to *')).Count -ge 1) ((Find-TILike 'Added to *' | ForEach-Object { $_.Current.Name }) -join ',')
Set-TIText 'Add a new task' 'Send parcel tomorrow'
Click 'Add task'; Start-Sleep -Milliseconds 700
$note = (Find-TILike 'Added to Personal, due tomorrow*' | Select-Object -First 1)
Check 'later date: notice names the list and the day' ($note -ne $null) ((Find-TILike 'Added to *' | ForEach-Object { $_.Current.Name }) -join ',')

# 4. Editing a task out of Today.
$row = Find-TI 'Pay rent' 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
Keys '{F2}'; Start-Sleep -Milliseconds 500
Click 'Due date'; Start-Sleep -Milliseconds 500
Click 'Due tomorrow'
Click 'Save task'; Start-Sleep -Milliseconds 900
Check 'edited task left Today' ((Rows) -notlike '*Pay rent*') (Rows)
Check 'notice says Moved to' ((@(Find-TILike 'Moved to Personal, due tomorrow*')).Count -ge 1) ((Find-TILike 'Moved to *' | ForEach-Object { $_.Current.Name }) -join ',')

# 5. Shortcuts: Ctrl+1 first list, Ctrl+0 All, Ctrl+D Today.
Keys '^1'
Check 'Ctrl+1 is the first real list (Personal)' ((Db "select SettingValue from Settings where SettingKey='SelectedListId'") -eq '1') (Db "select SettingValue from Settings where SettingKey='SelectedListId'")
Keys '^0'
Check 'Ctrl+0 is All lists' ((Db "select SettingValue from Settings where SettingKey='SelectedListId'") -eq '0')
Keys '^d'
Check 'Ctrl+D is Today' ((Db "select SettingValue from Settings where SettingKey='SelectedListId'") -eq '-1')

# 6. Search: two words, any order, in titles and notes, over every list.
Click 'Search'
Check 'search box is open' ((Find-TI 'Search all lists' 'Edit') -ne $null)
Check 'list switcher and add box are hidden' ((Find-TI 'Personal' 'Button') -eq $null -and (Find-TI 'Add a new task' 'Edit') -eq $null)
Set-TIText 'Search all lists' 'invoice supplier'; Start-Sleep -Milliseconds 600
Check 'two words, other order, title and notes' ((Rows) -eq 'Call supplier about contract') (Rows)
Check 'footer counts the results' ((@(Find-TILike '1 found')).Count -ge 1)
Set-TIText 'Search all lists' 'invoice'; Start-Sleep -Milliseconds 600
Check 'one word finds both' ((((Get-TIRows) | Sort-Object) -join ',') -eq 'Call supplier about contract,Invoice customer') (Rows)
Check 'list name shows on the rows' ((Count-Text 'Office Work') -ge 1 -and (Count-Text 'Personal') -ge 1)
Set-TIText 'Search all lists' 'finished'; Start-Sleep -Milliseconds 600
Check 'finished tasks are searched too' ((Rows) -eq 'Finished today') (Rows)

# 7. Tick in the results: the row stays, the database changes.
Toggle-TI 'Finished today'; Start-Sleep -Milliseconds 800
Check 'tick works in results and the row stays' ((Db "select IsCompleted from Tasks where Title='Finished today'") -eq '0' -and (Rows) -eq 'Finished today') (Rows)

# 8. Esc order: first Esc closes the search, second Esc closes the panel.
Keys '{ESC}'
Check 'Esc closes the search, panel stays' ((Find-TI 'Add a new task' 'Edit') -ne $null -and (Find-TI 'Search all lists' 'Edit') -eq $null)
Check 'the view is Today again' ((Rows) -like '*Water plants*') (Rows)
Keys '{ESC}'; Start-Sleep -Milliseconds 800
Check 'second Esc closes the panel' ((Find-TI 'Add a new task' 'Edit') -eq $null)

# 9. Search words are not saved.
Check 'no search words in the settings' ((Db "select count(*) from Settings where SettingValue like '%invoice%' or SettingValue like '%finished%'") -eq '0')

Stop-TI

# 10. The drop-down style has Today too, and picking it works.
python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('ListSwitcher','Dropdown')); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('SelectedListId','0')); c.commit()" "$root\Data\taskisland.db"
$p = Start-TI $root @('--pop-seconds','3600')
Tray 0x203
$lb = @(Find-TILike 'Lists: *') | Select-Object -First 1
Check 'drop-down button is shown' ($lb -ne $null) 
Invoke-TI $lb.Current.Name 'Button'; Start-Sleep -Milliseconds 600
Check 'menu has All, Today and the lists' ((Find-TI 'New list from menu' 'Button') -ne $null -and (Find-TI 'Today' 'Button') -ne $null -and (Find-TI 'Personal' 'Button') -ne $null)
$more = @(Get-TIAll | Where-Object { $_.Current.Name -eq 'List options' }).Count
Check 'only the two real lists get a ... button' ($more -eq 2) "$more"
Invoke-TI 'Today' 'Button'; Start-Sleep -Milliseconds 700
Check 'picking Today shows it on the button' ((@(Find-TILike 'Lists: Today*')).Count -eq 1) ((Find-TILike 'Lists: *' | ForEach-Object { $_.Current.Name }) -join ',')
Check 'Today rows are shown' ((Rows) -like '*Water plants*') (Rows)
Stop-TI
if ($global:fails -eq 0) { 'ALL PASSED' } else { "$global:fails FAILED" }
