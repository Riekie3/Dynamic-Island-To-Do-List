# R7.3 (the list part of the adapted p5b): the dialogs behind the Settings window, driven by UI Automation and posted keys.
# Every "no" (Esc, the close button, Cancel) must leave the data as it was, and a reminder must come while a dialog is
# open. No mouse, no foreground, so it runs unseen with tools/hidden.ps1. Temporary folder; stops only what it started.
# Pictures of the dialogs land in rust\shots\dialogs.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
. (Join-Path $PSScriptRoot '..\..\tools\ui-tests\uia.ps1')
$data = Join-Path $env:TEMP 'ti-dialogs-check'
$shots = Join-Path $PSScriptRoot '..\shots\dialogs'
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $shots | Out-Null
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Dialogs'
$env:TASKISLAND_DIALOG_SHOTS = (Resolve-Path $shots).Path
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowEnabled(System.IntPtr h);
'@
$script:failed = 0
$started = @()

function Check([string]$what, [bool]$ok, [string]$more = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $more"; $script:failed++ }
}
function Db([string]$sql) {
    $out = & python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); r=c.execute(sys.argv[2]).fetchall(); c.commit(); print('|'.join(str(v) for row in r for v in row))" (Join-Path $data 'Data\taskisland.db') $sql
    "$out"
}
function Log { Get-Content (Join-Path $data 'Logs\*.log') -Raw -ErrorAction SilentlyContinue }
function Window-Of([string]$class) {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, $class, [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { return $h }
        $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -eq $script:TIProc.Id) { return $h }
    }
}
function Wait-Dialog([bool]$open = $true) {
    foreach ($i in 1..80) {
        $h = Window-Of 'TaskIsland.Dialog'
        if (($h -ne [IntPtr]::Zero) -eq $open) { Start-Sleep -Milliseconds 400; return $h }
        Start-Sleep -Milliseconds 100
    }
    $h
}
function Run {
    $p = Start-Process $exe -ArgumentList '--pop-seconds', '3600', '--settings', 'lists' -PassThru
    $null = $p.Handle
    $script:started += $p
    $script:TIProc = $p
    foreach ($i in 1..100) { Start-Sleep -Milliseconds 100; if (Find-TI 'TaskIsland Settings' 'Window') { break } }
    Start-Sleep -Milliseconds 800
    $p
}
function Stop-Run($p) { Start-Sleep -Milliseconds 500; if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force; $p.WaitForExit() } }
function Buttons([string]$name) {
    @(Get-TIAll | Where-Object { $_.Current.Name -eq $name -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' })
}
function Press($element) {
    $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 600
}
function Click-Button([string]$name, [int]$at = 0) {
    foreach ($i in 1..20) { $found = Buttons $name; if ($found.Count -gt $at) { break }; Start-Sleep -Milliseconds 100 }
    if ($found.Count -le $at) { throw "not found: button '$name' #$at" }
    Press $found[$at]
}
function Has([string]$like) { [bool](Get-TIAll | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1) }
function Key($h, [int]$vk) { [void][Ti.Win]::PostMessage($h, 0x100, [IntPtr]$vk, [IntPtr]::Zero) }
function Cross($h) { [void][Ti.Win]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
function Lists { Db 'select Name, ColorHex from Lists order by SortOrder' }
function Choose-No([string]$how, $h) {
    switch ($how) { 'Esc' { Key $h 27 } 'close' { Cross $h } 'Cancel' { Click-Button 'Cancel' } }
}

try {
    # a first start makes the database; then one reminder due soon, and reminders without a lead time
    $p = Run
    Stop-Run $p
    $first = Db 'select Id from Lists order by SortOrder limit 1'
    $p = Run
    $before = Lists

    Click-Button ('New list' + [char]0x2026)
    $d = Wait-Dialog
    Check 'the new-list dialog opens' ($d -ne [IntPtr]::Zero)
    Check 'and holds the Settings window' (-not [Ti.Win]::IsWindowEnabled((Window-Of 'TaskIsland.Settings')))
    Check 'and the island' (-not [Ti.Win]::IsWindowEnabled((Window-Of 'TaskIsland.Island')))
    Set-TIText 'List name' 'personal'
    Start-Sleep -Milliseconds 500
    Check 'a name already there is said while typing' (Has '*already exists*')
    Click-Button 'Create'
    Check 'and Create keeps the dialog open' ((Window-Of 'TaskIsland.Dialog') -ne [IntPtr]::Zero -and (Lists) -eq $before)
    Set-TIText 'List name' 'Errands'
    Click-Button 'Colour #3DDC84'
    Click-Button 'Create'
    [void](Wait-Dialog $false)
    Check 'the new list is made with its colour' ((Lists) -like '*Errands|#3DDC84*') (Lists)
    Check 'the Settings window takes input again' ([Ti.Win]::IsWindowEnabled((Window-Of 'TaskIsland.Settings')))
    Check 'and so does the island' ([Ti.Win]::IsWindowEnabled((Window-Of 'TaskIsland.Island')))

    foreach ($how in 'Esc', 'close', 'Cancel') {
        $was = Lists
        Click-Button ('New list' + [char]0x2026)
        $d = Wait-Dialog
        Set-TIText 'List name' 'Never'
        Choose-No $how $d
        [void](Wait-Dialog $false)
        Check "new list, $how - nothing made" ((Window-Of 'TaskIsland.Dialog') -eq [IntPtr]::Zero -and (Lists) -eq $was) (Lists)
    }

    Click-Button 'Rename or change colour' 0
    $d = Wait-Dialog
    Set-TIText 'List name' 'Home'
    Key $d 13
    [void](Wait-Dialog $false)
    Check 'Enter saves a rename' ((Lists) -like 'Home|*') (Lists)

    # an empty list: every "no", then yes
    foreach ($how in 'Esc', 'close', 'Cancel') {
        $was = Lists
        $trash = Buttons 'Delete'
        Press $trash[$trash.Count - 1]
        $d = Wait-Dialog
        Check "delete dialog opens ($how)" (Has 'Delete "Errands"?')
        Choose-No $how $d
        [void](Wait-Dialog $false)
        Check "delete list, $how - nothing deleted" ((Lists) -eq $was) (Lists)
    }
    $trash = Buttons 'Delete'
    Press $trash[$trash.Count - 1]
    $d = Wait-Dialog
    Key $d 13
    Start-Sleep -Milliseconds 500
    Check 'Enter does not delete' ((Window-Of 'TaskIsland.Dialog') -ne [IntPtr]::Zero -and (Lists) -like '*Errands*')
    Click-Button 'Delete list'
    [void](Wait-Dialog $false)
    Check 'the empty list is deleted' ((Lists) -notlike '*Errands*') (Lists)
    Check 'a backup was made first' (@(Get-ChildItem (Join-Path $data 'Backups') -Filter 'pre-delete-*' -Recurse).Count -ge 1)

    # a list with tasks: move them
    Stop-Run $p
    $second = Db 'select Id from Lists order by SortOrder limit 1 offset 1'
    $now = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss')
    foreach ($title in 'one', 'two') {
        [void](Db "insert into Tasks (ListId,Title,Priority,IsCompleted,CreatedAt,UpdatedAt,SortOrder) values ($second,'$title',1,0,'$now','$now',1)")
    }
    $p = Run
    $count = Db 'select count(*) from Tasks'
    $trash = Buttons 'Delete'
    Press $trash[1]
    $d = Wait-Dialog
    Check 'the dialog offers to move the tasks' (Has 'Move its 2 tasks to another list')
    Click-Button 'Delete list'
    [void](Wait-Dialog $false)
    Check 'the tasks are moved, none lost' ((Db 'select count(*) from Tasks') -eq $count -and (Db "select count(*) from Tasks where ListId=$second and DeletedAt is null") -eq '0')
    Check 'the last list cannot be deleted' (-not (Buttons 'Delete')[0].Current.IsEnabled)

    # a reminder comes while a dialog is open
    Stop-Run $p
    $due = (Get-Date).AddMinutes(1)
    [void](Db "update Tasks set DueDate='$($due.ToString('yyyy-MM-ddTHH:mm:00'))', DueHasTime=1 where Title='one'")
    $p = Run
    Click-Button ('New list' + [char]0x2026)
    $d = Wait-Dialog
    $from = (Log).Length
    $seen = $false
    foreach ($i in 1..900) {
        if ((Log).Substring($from) -match '(?i)reminder') { $seen = $true; break }
        Start-Sleep -Milliseconds 100
    }
    Check 'a reminder fires while the dialog is open' $seen
    Check 'and the dialog is still there' ((Window-Of 'TaskIsland.Dialog') -eq $d)

    # the program ends while the dialog is open
    $was = Lists
    $main = Window-Of 'TaskIsland.Main'
    [void][Ti.Win]::PostMessage($main, 0x16, [IntPtr]1, [IntPtr]::Zero)
    Check 'the program ends with a dialog open' ($p.WaitForExit(8000))
    Check 'and nothing changed' ((Lists) -eq $was)
    Check 'no error in the log' (-not ((Log) -match ' ERROR |unhandled exception|unreadable|unknown setting'))
}
catch { "  FAIL stopped: $_ ($($_.InvocationInfo.ScriptLineNumber))"; $script:failed++ }
finally {
    foreach ($one in $started) { if (-not $one.HasExited) { Stop-Process -Id $one.Id -Force } }
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Dialogs' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\TASKISLAND_ROOT, Env:\TASKISLAND_RUNKEY, Env:\TASKISLAND_DIALOG_SHOTS -ErrorAction SilentlyContinue
}
if ($script:failed) { "dialog check: $script:failed failure(s)"; exit 1 } else { 'dialog check: all passed' }
