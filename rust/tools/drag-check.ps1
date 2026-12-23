# R4.7: dragging rows and list chips, by mouse messages posted to the program's own window, so the real mouse is
# never moved. While a drag runs the program also hears the real mouse, so the check stops with exit code 2 when that
# was moved meanwhile: leave the mouse alone for 15 seconds. Temporary data folder; stops only the program it started. -Shot saves a picture in mid-drag.
param([switch]$Shot)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe'
$seeds = Join-Path $PSScriptRoot '..\..\tools\ui-tests'
$data = Join-Path $env:TEMP ("ti-drag-" + [guid]::NewGuid().ToString('N'))
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Drag'
$db = Join-Path $data 'Data\taskisland.db'
$auto = [Windows.Automation.AutomationElement]
$scope = [Windows.Automation.TreeScope]
$failed = 0
$disturbed = $false
$script:p = $null
function Check([string]$what, [bool]$ok, [string]$detail = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $detail"; $script:failed++ }
}
function Sql([string]$sql) {
    python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('|'.join(str(x) for r in c.execute(sys.argv[2]).fetchall() for x in r)); c.commit()" $db $sql
}
function All {
    $mine = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $script:p.Id)
    foreach ($top in $auto::RootElement.FindAll($scope::Children, $mine)) {
        $top.FindAll($scope::Descendants, [Windows.Automation.Condition]::TrueCondition)
    }
}
function Find([string]$name, [string]$type = '') {
    All | Where-Object { $_.Current.Name -eq $name -and ($type -eq '' -or $_.Current.ControlType.ProgrammaticName -eq "ControlType.$type") } | Select-Object -First 1
}
function Rows { (All | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.CheckBox' } | ForEach-Object { $_.Current.Name }) -join ',' }
function Press([string]$name, [string]$type = 'Button') {
    $e = Find $name $type
    if (-not $e) { throw "not found: $type '$name'" }
    $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 500
}
function Tick([string]$name) {
    $e = Find $name 'CheckBox'
    if (-not $e) { throw "not found: CheckBox '$name'" }
    $pattern = $null
    if ($e.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) { $pattern.Toggle() }
    else { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
    Start-Sleep -Milliseconds 500
}
function Start-App {
    $script:p = Start-Process $exe -ArgumentList '--full-motion', '--pop-seconds', '3600' -PassThru
    foreach ($i in 1..50) {
        Start-Sleep -Milliseconds 100
        $island = All | Where-Object { $_.Current.Name -like 'TaskIsland: *' } | Select-Object -First 1
        if ($island) { break }
    }
    $island.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 900
}
function Stop-App {
    if ($script:p -and -not $script:p.HasExited) { Stop-Process -Id $script:p.Id; $script:p.WaitForExit(5000) | Out-Null }
}
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace Ti -Name Drag -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, out RECT r);
public struct RECT { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
public struct POINT { public int X, Y; }
'@
[void][Ti.Drag]::SetProcessDPIAware()
$script:hwnd = [IntPtr]::Zero
function Window {
    $mine = New-Object Windows.Automation.PropertyCondition($auto::ProcessIdProperty, $script:p.Id)
    [IntPtr]($auto::RootElement.FindFirst($scope::Children, $mine).Current.NativeWindowHandle)
}
function Origin { $r = New-Object Ti.Drag+RECT; [void][Ti.Drag]::GetWindowRect((Window), [ref]$r); $r }
function Post([int]$msg, [int]$keys, [int]$x, [int]$y) {
    $o = Origin
    $l = [IntPtr]((($y - $o.Top) -shl 16) -bor (($x - $o.Left) -band 0xFFFF))
    [void][Ti.Drag]::PostMessage((Window), $msg, [IntPtr]$keys, $l)
    Start-Sleep -Milliseconds 40
}
function Mouse { $p = New-Object Ti.Drag+POINT; [void][Ti.Drag]::GetCursorPos([ref]$p); "$($p.X),$($p.Y)" }
function Drag([int]$fromX, [int]$fromY, [int]$toX, [int]$toY, [string]$picture = '', [switch]$Escape) {
    $mouse = Mouse
    Post 0x200 0 $fromX $fromY
    Post 0x201 1 $fromX $fromY
    foreach ($i in 1..10) { Post 0x200 1 ([int]($fromX + ($toX - $fromX) * $i / 10)) ([int]($fromY + ($toY - $fromY) * $i / 10)) }
    Start-Sleep -Milliseconds 400
    if ($picture -and $Shot) {
        $o = Origin
        $bmp = New-Object Drawing.Bitmap(($o.Right - $o.Left), ($o.Bottom - $o.Top))
        $g = [Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($o.Left, $o.Top, 0, 0, $bmp.Size)
        $bmp.Save((Join-Path $PSScriptRoot "..\shots\$picture.png"))
        $g.Dispose(); $bmp.Dispose()
    }
    if ($Escape) { [void][Ti.Drag]::PostMessage((Window), 0x100, [IntPtr]0x1B, [IntPtr]1); Start-Sleep -Milliseconds 200 }
    Post 0x202 0 $toX $toY
    if ((Mouse) -ne $mouse) { $script:disturbed = $true; throw 'the real mouse was moved during a drag: nothing is proved, run it again' }
    Start-Sleep -Milliseconds 900
}
function Box([string]$name, [string]$type) {
    $e = Find $name $type
    if (-not $e) { throw "not found: $type '$name'" }
    $e.Current.BoundingRectangle
}
# Drags the body of one task row (right of its box) onto a point of another.
function DragRow([string]$from, [string]$to, [double]$part, [string]$picture = '', [switch]$Escape) {
    $a = Box $from 'CheckBox'; $b = Box $to 'CheckBox'
    $x = [int]($a.Right + 90)
    Drag $x ([int]($a.Top + $a.Height / 2)) $x ([int]($b.Top + $b.Height * $part)) $picture -Escape:$Escape
}
function Order { Sql "select group_concat(Title,'+') from (select Title from Tasks where ListId=2 and IsCompleted=0 order by SortOrder, Id)" }
function ListOrder { Sql "select group_concat(Name,'+') from (select Name from Lists order by SortOrder, Id)" }
try {
    Start-App
    Stop-App
    python -I (Join-Path $seeds 'seed_today.py') $db | Out-Null
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('CollapseOnClickOutside','false')" | Out-Null
    # The made-up tasks are late by now: without this a reminder covers the island at start.
    Sql "insert or replace into Settings(SettingKey,SettingValue) values('RemindersEnabled','false')" | Out-Null
    Start-App
    Press 'Office Work'
    $start = Order
    Check 'three open tasks to start with' ($start -eq 'Late report+Plan holiday+Call supplier about contract') $start

    DragRow 'Late report' 'Plan holiday' 1.3 'drag-row'
    $now = Order
    Check 'dragging a row below the next one saves the new order' ($now -eq 'Plan holiday+Late report+Call supplier about contract') $now
    Check 'and the list shows it' ((Rows) -eq 'Plan holiday,Late report,Call supplier about contract') (Rows)
    Check 'the drag did not tick anything' ((Sql 'select count(*) from Tasks where IsCompleted=1') -eq '1')

    DragRow 'Call supplier about contract' 'Plan holiday' -0.3
    $now = Order
    Check 'dragging the last row to the front' ($now -eq 'Call supplier about contract+Plan holiday+Late report') $now

    DragRow 'Late report' 'Call supplier about contract' 0.0 -Escape
    Check 'Esc during a drag changes nothing' ((Order) -eq $now) (Order)
    Check 'and the panel stays' ($null -ne (Find 'Add a new task' 'Edit'))

    $before = ListOrder
    $a = Box 'Office Work' 'Button'; $b = Box 'Personal' 'Button'
    Drag ([int]($a.Left + $a.Width / 2)) ([int]($a.Top + $a.Height / 2)) ([int]($b.Left + 6)) ([int]($b.Top + $b.Height / 2)) 'drag-chip'
    $after = ListOrder
    Check 'dragging a list chip in front saves the new order' ($before -eq 'Personal+Office Work' -and $after -eq 'Office Work+Personal') "$before -> $after"
    Check 'the drag did not count as a click on All' ((Rows) -notlike '*Buy milk*') (Rows)
} catch {
    if (-not $disturbed) { throw }
    "$_"
    exit 2
} finally {
    Stop-App
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item "HKCU:\Software\TaskIsland-Test\Drag" -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "$failed check(s) FAILED"; exit 1 }
'drag check passed'
