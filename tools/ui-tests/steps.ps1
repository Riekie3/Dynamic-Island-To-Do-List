# Steps (docs/V1.2-BUILD.md, E2 to E4). Temporary data folder, Debug build.
# Edit form: Enter adds a step, Backspace in an empty step removes it, Alt+Up / Alt+Down move it, empty rows are dropped,
# Cancel drops everything. Run the Debug build first (dotnet build), close other Debug copies of TaskIsland and keep the
# mouse still while it runs.
$sp = $PSScriptRoot
. "$sp\uia.ps1"
$global:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') { if ($ok) { "PASS  $name" } else { $global:fails++; "FAIL  $name  $detail" } }
function Db([string]$sql) { python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r))" "$root\Data\taskisland.db" $sql }
function Click([string]$name, [string]$type = 'Button') { Invoke-TI $name $type }
function Keys([string]$keys) { if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }; [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 600 }
function Rows { (Get-TIRows) -join ',' }
function StepBoxes { @(Get-TIAll | Where-Object { $_.Current.Name -eq 'Step' -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Edit' }) }
function StepTexts { (StepBoxes | ForEach-Object { $_.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value }) -join '/' }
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

$root = "$env:TEMP\TaskIslandSteps"
if (Test-Path $root) { Remove-Item $root -Recurse -Force }
$p = Start-TI $root @('--pop-seconds','3600'); Stop-TI; Start-Sleep -Seconds 1
python -I "$sp\seed_today.py" "$root\Data\taskisland.db" | Out-Null
python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('insert or replace into Settings(SettingKey,SettingValue) values(?,?)',('CollapseOnClickOutside','false')); c.commit()" "$root\Data\taskisland.db"
$p = Start-TI $root @('--pop-seconds','3600')
Tray 0x203
Check 'panel is open' ((Find-TI 'Add a new task' 'Edit') -ne $null)
Click 'All'

# ---- E2: the edit form ----
$row = Find-TI 'Buy milk' 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
Keys '{F2}'; Start-Sleep -Milliseconds 500
Check 'edit form has an Add a step button' ((Find-TI 'Add a step' 'Button') -ne $null)
Check 'no step boxes at the start' ((StepBoxes).Count -eq 0)
Click 'Add a step'; Start-Sleep -Milliseconds 400
Keys 'Get bread'
Keys '{ENTER}'
Check 'Enter in a step adds the next step and does not save' ((StepBoxes).Count -eq 2 -and (Find-TI 'Save task' 'Button') -ne $null) (StepTexts)
Keys 'Get eggs'
Keys '{ENTER}'
Check 'a third (empty) step is there' ((StepBoxes).Count -eq 3) (StepTexts)
Keys '{ENTER}'
Check 'Enter in an empty step adds nothing' ((StepBoxes).Count -eq 3) (StepTexts)
Keys '{BACKSPACE}'
Check 'Backspace in an empty step removes it' ((StepBoxes).Count -eq 2 -and (StepTexts) -eq 'Get bread/Get eggs') (StepTexts)
Keys 'x'
Check 'the cursor went to the step before (typing lands at its end)' ((StepTexts) -eq 'Get bread/Get eggsx') (StepTexts)
Keys '{BACKSPACE}'
Keys '%{UP}'
Check 'Alt+Up moves the step up' ((StepTexts) -eq 'Get eggs/Get bread') (StepTexts)
Keys '%{DOWN}'
Check 'Alt+Down moves it back' ((StepTexts) -eq 'Get bread/Get eggs') (StepTexts)
Keys '%{UP}'

# Cancel drops everything.
Click 'Cancel edit'; Start-Sleep -Milliseconds 500
Check 'Cancel saved no steps' ((Db "select count(*) from Steps") -eq '0') (Db "select count(*) from Steps")

# Do it again and save, with a stray empty row that must be dropped.
$row = Find-TI 'Buy milk' 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
Keys '{F2}'; Start-Sleep -Milliseconds 500
Check 'edit form starts empty again' ((StepBoxes).Count -eq 0)
Click 'Add a step'; Start-Sleep -Milliseconds 400
Keys 'Get bread'
Keys '{ENTER}'
Keys 'Get eggs'
Keys '%{UP}'
Click 'Add a step'; Start-Sleep -Milliseconds 400
Check 'three boxes, the last one empty' ((StepBoxes).Count -eq 3) (StepTexts)
Click 'Save task'; Start-Sleep -Milliseconds 900
Check 'saved: empty row dropped, order kept' ((Db "select group_concat(Title,'/') from (select Title from Steps order by SortOrder)") -eq 'Get eggs/Get bread') (Db "select group_concat(Title,'/') from Steps")

# Open it again: steps are in the form; tick one, remove one with the cross, save.
$row = Find-TI 'Buy milk' 'CheckBox'; $row.SetFocus(); Start-Sleep -Milliseconds 300
Keys '{F2}'; Start-Sleep -Milliseconds 500
Check 'saved steps come back in the form' ((StepTexts) -eq 'Get eggs/Get bread') (StepTexts)
$dones = @(Get-TIAll | Where-Object { $_.Current.Name -eq 'Step done' -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.CheckBox' })
Check 'one round check per step' ($dones.Count -eq 2)
$dones[0].GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle(); Start-Sleep -Milliseconds 300
$crosses = @(Get-TIAll | Where-Object { $_.Current.Name -eq 'Remove step' })
$crosses[1].GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 400
Check 'the cross removes a step' ((StepBoxes).Count -eq 1 -and (StepTexts) -eq 'Get eggs') (StepTexts)
Click 'Save task'; Start-Sleep -Milliseconds 900
Check 'second save: one step, ticked' ((Db "select Title||':'||IsDone from Steps") -eq 'Get eggs:1') (Db "select Title||':'||IsDone from Steps")

Stop-TI
if ($global:fails -eq 0) { 'ALL PASSED' } else { "$($global:fails) FAILED" }
