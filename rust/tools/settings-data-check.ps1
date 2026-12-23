# R7.4: every question of the Data page. Esc, the close button and Cancel must leave the data as it was; one "yes" of
# each still works; a file that cannot be written shows the C# message. UI Automation and posted messages only, so it
# runs unseen with tools/hidden.ps1. Temporary folder; stops only what it started. Pictures in rust\shots\dialogs.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
$old = (Resolve-Path (Join-Path $PSScriptRoot '..\..\tools\ui-tests')).Path
. (Join-Path $old 'uia.ps1')
$data = Join-Path $env:TEMP 'ti-data-check'
$files = Join-Path $env:TEMP 'ti-data-files'
$shots = Join-Path $PSScriptRoot '..\shots\dialogs'
Remove-Item $data, $files -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $shots, $files | Out-Null
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Data'
$env:TASKISLAND_DIALOG_SHOTS = (Resolve-Path $shots).Path
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr SendMessageW(System.IntPtr h, uint m, System.IntPtr w, string l);
'@
$script:failed = 0
$started = @()
$dots = [string][char]0x2026

function Check([string]$what, [bool]$ok, [string]$more = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $more"; $script:failed++ }
}
function Db([string]$sql) {
    $out = & python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); r=c.execute(sys.argv[2]).fetchall(); c.commit(); print('|'.join(str(v) for row in r for v in row))" (Join-Path $data 'Data\taskisland.db') $sql
    "$out"
}
# What a "no" must not change: lists, tasks, the settings a reset would change, and the backup files.
function State {
    (Db 'select Id,Name,ColorHex from Lists order by Id') + '#' + (Db 'select Id,ListId,Title,IsCompleted,DeletedAt from Tasks order by Id') + '#' +
    (Db "select SettingKey,SettingValue from Settings where SettingKey in ('Theme','SelectedListId','DefaultListId','FirstRunCompleted') order by 1") + '#' +
    ((Get-ChildItem (Join-Path $data 'Backups') -File -Recurse -ErrorAction SilentlyContinue | ForEach-Object Name | Sort-Object) -join ',')
}
function Windows-Of([string]$class) {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, $class, [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { return }
        $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -eq $script:TIProc.Id) { $h }
    }
}
function Wait-Window([string]$class, [bool]$open = $true) {
    foreach ($i in 1..100) {
        $all = @(Windows-Of $class)
        if (($all.Count -gt 0) -eq $open) { Start-Sleep -Milliseconds 500; if ($open) { return $all[0] } else { return $true } }
        Start-Sleep -Milliseconds 100
    }
    $false
}
function Run {
    $p = Start-Process $exe -ArgumentList '--pop-seconds', '3600', '--settings', 'data' -PassThru
    $null = $p.Handle
    $script:started += $p
    $script:TIProc = $p
    foreach ($i in 1..100) { Start-Sleep -Milliseconds 100; if (Find-TI 'TaskIsland Settings' 'Window') { break } }
    Start-Sleep -Milliseconds 800
    $p
}
function Stop-Run($p) { Start-Sleep -Milliseconds 500; if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force; $p.WaitForExit() } }
function Press([string]$name) {
    $e = $null
    foreach ($i in 1..30) { $e = Find-TI $name 'Button'; if ($e) { break }; Start-Sleep -Milliseconds 100 }
    if (-not $e) { throw "not found: button '$name'" }
    $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 700
}
function Has([string]$like) { [bool](Get-TIAll | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1) }
function Status([string]$like) { foreach ($i in 1..50) { if (Has $like) { return $true }; Start-Sleep -Milliseconds 100 }; $false }
function Say-No([string]$how) {
    $d = Wait-Window 'TaskIsland.Dialog'
    if ($d -eq $false) { return $false }
    switch ($how) {
        'Esc' { [void][Ti.Win]::PostMessage($d, 0x100, [IntPtr]27, [IntPtr]::Zero) }
        'close' { [void][Ti.Win]::PostMessage($d, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
        'Cancel' { Press 'Cancel' }
    }
    [void](Wait-Window 'TaskIsland.Dialog' $false)
    $true
}
# The Windows file picker: the name is put into its box and its own button is pressed. No name: it is closed.
function Picker([string]$path) {
    $h = Wait-Window '#32770'
    if ($h -eq $false) { return $false }
    if (-not $path) {
        [void][Ti.Win]::PostMessage($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
        return (Wait-Window '#32770' $false)
    }
    $all = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll($script:Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    # On the hidden screen the box is a plain window to UI Automation: its text is set by message.
    $edit = $all | Where-Object { $_.Current.ClassName -eq 'Edit' -and $_.Current.AutomationId -match '^(1001|1148)$' } | Select-Object -First 1
    [void][Ti.Win]::SendMessageW([IntPtr]$edit.Current.NativeWindowHandle, 0xC, [IntPtr]::Zero, $path)
    if ($script:folderSeen -eq $null) { $script:folderSeen = [bool]($all | Where-Object { $_.Current.Name -eq 'Address: Downloads' }) }
    Start-Sleep -Milliseconds 300
    # IDOK
    [void][Ti.Win]::PostMessage($h, 0x111, [IntPtr]1, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 800
    # "Replace it?" for a file that is already there.
    $all = @(Windows-Of '#32770')
    foreach ($w in $all) { if ($w -ne $h) { [void][Ti.Win]::PostMessage($w, 0x466, [IntPtr]6, [IntPtr]::Zero); Start-Sleep -Milliseconds 800 } }
    Wait-Window '#32770' $false
}
function Unchanged([string]$what, [string]$was) { Start-Sleep -Milliseconds 500; $now = State; Check "$what - nothing changed" ($now -eq $was) "`n      was $was`n      now $now" }

try {
    $p = Run
    Stop-Run $p
    & python -I (Join-Path $old 'seed.py') (Join-Path $data 'Data\taskisland.db') | Out-Null
    $first = Db 'select Id from Lists order by SortOrder limit 1'
    & python -I (Join-Path $old 'setkey.py') (Join-Path $data 'Data\taskisland.db') SelectedListId $first
    & python -I (Join-Path $old 'setkey.py') (Join-Path $data 'Data\taskisland.db') RemindersEnabled false
    & python -I (Join-Path $old 'setkey.py') (Join-Path $data 'Data\taskisland.db') Theme Light
    $p = Run
    $hows = 'Esc', 'close', 'Cancel'

    foreach ($how in $hows) {
        foreach ($pair in @(@("Clear completed$dots", 'Clear completed tasks?'), @("Delete all$dots", 'Delete all backups?'), @("Reset everything$dots", 'Reset TaskIsland?'))) {
            $was = State
            Press $pair[0]
            $asked = Has $pair[1]
            Check "$($pair[1]) is asked ($how)" $asked
            [void](Say-No $how)
            Unchanged "$($pair[1]) $how" $was
        }
        $was = State
        Press "Export JSON$dots"
        Check "Export asks which lists ($how)" (Has 'Which lists do you want to export?')
        [void](Say-No $how)
        Check "no file picker after $how" (@(Windows-Of '#32770').Count -eq 0)
        Unchanged "Export $how" $was
    }

    # pickers closed
    foreach ($button in "Back up now$dots", "Import JSON$dots", "Restore$dots") {
        $was = State
        Press $button
        Check "$button opens a file picker and closes" ((Picker '') -eq $true)
        Check "$button - no question after a closed picker" (@(Windows-Of 'TaskIsland.Dialog').Count -eq 0)
        Unchanged "$button picker closed" $was
    }

    # export and back up for real
    $json = Join-Path $files 'export.json'
    Press "Export JSON$dots"; Press 'All lists'
    [void](Picker $json)
    Check 'export writes the file' ((Status 'Exported to *') -and (Test-Path $json))
    Check 'the save picker starts in Downloads' $script:folderSeen
    $copy = Join-Path $files 'manual.db'
    Press "Back up now$dots"
    [void](Picker $copy)
    Check 'back up now writes the file' ((Status 'Backup saved to *') -and (Test-Path $copy))

    # a file that cannot be written: held open by this script
    $held = Join-Path $files 'held.json'
    Set-Content $held 'x'
    $lock = [IO.File]::Open($held, 'Open', 'Read', 'Read')
    try {
        Press "Export JSON$dots"; Press 'All lists'
        [void](Picker $held)
        Check 'a file that cannot be written shows the message word for word' (Status 'Windows blocked saving here (Controlled folder access may be on). Choose another folder, such as Downloads.')
    }
    finally { $lock.Close(); if (@(Windows-Of '#32770').Count) { [void](Picker '') } }

    # import: both questions, every "no"
    foreach ($how in $hows) {
        $was = State
        Press "Import JSON$dots"
        [void](Picker $json)
        Check "Import asks merge or replace ($how)" (Has '*Merge adds what is missing*')
        [void](Say-No $how)
        Unchanged "Import $how" $was
        Press "Import JSON$dots"
        [void](Picker $json)
        Press 'Replace everything'
        Check "Replace asks again ($how)" (Has 'Replace everything?')
        [void](Say-No $how)
        Unchanged "Replace $how" $was
        Press "Restore$dots"
        [void](Picker $copy)
        Check "Restore asks ($how)" (Has 'Restore this backup?')
        [void](Say-No $how)
        Unchanged "Restore $how" $was
    }

    # one "yes" of each
    $count = Db 'select count(*) from Tasks where DeletedAt is null'
    Press "Import JSON$dots"; [void](Picker $json); Press 'Merge'
    Check 'merge skips what is there' (Status 'Imported 0, skipped * duplicates*')
    [void](Db "delete from Tasks where Id=(select min(Id) from Tasks)")
    Press "Restore$dots"; [void](Picker $copy); Press 'Restore'
    Check 'restore brings the tasks back' ((Status 'Restored. Your previous data was kept as *') -and (Db 'select count(*) from Tasks where DeletedAt is null') -eq $count)
    Press "Clear completed$dots"; Press 'Clear'
    Check 'clear completed clears and offers Undo' ((Status 'Cleared * completed task*') -and [bool](Find-TI 'Undo' 'Button'))
    Press 'Undo'
    Start-Sleep -Milliseconds 800
    Check 'Undo brings them back' ((Db 'select count(*) from Tasks where DeletedAt is null') -eq $count)
    Stop-Run $p
    $log = Get-Content (Join-Path $data 'Logs\*.log') -Raw
    Check 'the only error in the log is the file that was held' (@([regex]::Matches($log, ' ERROR ')).Count -le 1 -and $log -notmatch 'unhandled exception')
}
catch { "  FAIL stopped: $_ (line $($_.InvocationInfo.ScriptLineNumber))"; $script:failed++ }
finally {
    foreach ($one in $started) { if (-not $one.HasExited) { Stop-Process -Id $one.Id -Force } }
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Data' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\TASKISLAND_ROOT, Env:\TASKISLAND_RUNKEY, Env:\TASKISLAND_DIALOG_SHOTS -ErrorAction SilentlyContinue
}
if ($script:failed) { "data check: $script:failed failure(s)"; exit 1 } else { 'data check: all passed' }
