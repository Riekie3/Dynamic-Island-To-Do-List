# R7.2 (adapted p5b): every row of General, Appearance, Behaviour and the two pickers of Lists is changed through UI
# Automation in the debug build; each change must reach the database at once and still be shown after a restart. No mouse,
# no keys, no foreground, so it runs unseen with tools/hidden.ps1. Temporary folder; stops only what it started.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
. (Join-Path $PSScriptRoot '..\..\tools\ui-tests\uia.ps1')
$data = Join-Path $env:TEMP 'ti-settings-check'
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Settings'
$script:failed = 0
$started = @()

function Check([string]$what, [bool]$ok, [string]$more = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $more"; $script:failed++ }
}
function Log { Get-Content (Join-Path $data 'Logs\*.log') -Raw -ErrorAction SilentlyContinue }
function Settings {
    $out = & python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print('\n'.join(k+'='+str(v) for k,v in c.execute('select SettingKey,SettingValue from Settings')))" (Join-Path $data 'Data\taskisland.db')
    $map = @{}
    foreach ($line in $out) { $k, $v = $line -split '=', 2; $map[$k] = $v }
    $map
}
function Run {
    $p = Start-Process $exe -ArgumentList '--pop-seconds', '3600', '--settings', 'general' -PassThru
    $null = $p.Handle
    $script:started += $p
    $script:TIProc = $p
    foreach ($i in 1..100) {
        Start-Sleep -Milliseconds 100
        if (Find-TI 'TaskIsland Settings' 'Window') { break }
    }
    Start-Sleep -Milliseconds 800
    $p
}
# The window is told to close, then the program is ended: what the brain saves late has been saved by then.
function End($p) { Start-Sleep -Milliseconds 700; if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force; $p.WaitForExit() } }
function Pattern($e, $pattern) { $e.GetCurrentPattern($pattern::Pattern) }
function Named([string]$name, [string]$type) {
    foreach ($i in 1..20) {
        $e = Find-TI $name $type
        if ($e) { return $e }
        Start-Sleep -Milliseconds 100
    }
    throw "not found: $type '$name'"
}
function Page([string]$name) {
    (Pattern (Named $name 'RadioButton') ([System.Windows.Automation.SelectionItemPattern])).Select()
    Start-Sleep -Milliseconds 400
}
function Segments([string]$title) {
    @(Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.RadioButton' -and $_.Current.Name -like "${title}: *" })
}
function Chosen($e) { (Pattern $e ([System.Windows.Automation.SelectionItemPattern])).Current.IsSelected }
function Shown([string]$name, [string]$kind) {
    switch ($kind) {
        'toggle' { "$((Pattern (Named $name 'CheckBox') ([System.Windows.Automation.TogglePattern])).Current.ToggleState)" }
        'segment' { (Segments $name | Where-Object { Chosen $_ }).Current.Name }
        'slider' { "$([math]::Round((Pattern (Named $name 'Slider') ([System.Windows.Automation.RangeValuePattern])).Current.Value, 2))" }
        'combo' { (Pattern (Named $name 'ComboBox') ([System.Windows.Automation.ValuePattern])).Current.Value }
    }
}
function Change([string]$name, [string]$kind, $to) {
    switch ($kind) {
        'toggle' { (Pattern (Named $name 'CheckBox') ([System.Windows.Automation.TogglePattern])).Toggle() }
        'segment' {
            $other = Segments $name | Where-Object { -not (Chosen $_) } | Select-Object -First 1
            (Pattern $other ([System.Windows.Automation.SelectionItemPattern])).Select()
        }
        'slider' { (Pattern (Named $name 'Slider') ([System.Windows.Automation.RangeValuePattern])).SetValue($to) }
        'combo' {
            (Pattern (Named $name 'ComboBox') ([System.Windows.Automation.ExpandCollapsePattern])).Expand()
            Start-Sleep -Milliseconds 500
            $items = @(Get-TIAll | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.MenuItem' })
            if ($to -ge $items.Count) { throw "the list of '$name' has $($items.Count) entries" }
            (Pattern $items[$to] ([System.Windows.Automation.InvokePattern])).Invoke()
        }
    }
    Start-Sleep -Milliseconds 700
}

# page, row, kind, what to set (slider value or entry number)
$rows = @(
    , @('General', 'Start with Windows', 'toggle', $null)
    , @('General', 'Open expanded when I start it', 'toggle', $null)
    , @('General', 'Collapse when I click outside', 'toggle', $null)
    , @('General', 'Collapse with Esc', 'toggle', $null)
    , @('General', 'Always show the notch', 'toggle', $null)
    , @('Appearance', 'Theme', 'segment', $null)
    , @('Appearance', 'Accent colour', 'segment', $null)
    , @('Appearance', 'Row size', 'segment', $null)
    , @('Appearance', 'Lists at the top', 'segment', $null)
    , @('Appearance', 'Notch width', 'slider', 240)
    , @('Appearance', 'Horizontal position', 'slider', 120)
    , @('Appearance', 'Vertical position', 'slider', 20)
    , @('Appearance', 'Panel opacity', 'slider', 0.8)
    , @('Appearance', 'Show the mascot face', 'toggle', $null)
    , @('Appearance', 'Face pops up on its own', 'segment', $null)
    , @('Appearance', 'Companion', 'segment', $null)
    , @('Appearance', 'Animations', 'toggle', $null)
    , @('Appearance', 'Follow the Windows animation setting', 'toggle', $null)
    , @('Behaviour', 'Show on display', 'combo', 1)
    , @('Behaviour', 'Hide in full-screen apps', 'toggle', $null)
    , @('Behaviour', 'Collapse by itself', 'combo', 1)
    , @('Behaviour', 'Come back after sleep or lock', 'toggle', $null)
    , @('Behaviour', 'Show the next task when I hover', 'toggle', $null)
    , @('Behaviour', 'Slide out ticked tasks', 'toggle', $null)
    , @('Behaviour', 'Focus session length', 'segment', $null)
    , @('Behaviour', 'Weekly summary note', 'toggle', $null)
    , @('Behaviour', 'Remind me before the due time', 'combo', 4)
    , @('Behaviour', 'Reminder width', 'combo', 0)
    , @('Behaviour', 'Blink a red border', 'toggle', $null)
    , @('Behaviour', 'Widen the island when a reminder fires', 'toggle', $null)
    , @('Behaviour', 'Reminders', 'toggle', $null)
    , @('Lists', 'Default list', 'combo', 1)
    , @('Lists', 'The notch counts', 'segment', $null)
)

try {
    $p = Run
    Check 'the window opens' ([bool](Find-TI 'TaskIsland Settings' 'Window'))
    Check 'and is logged' ((Log) -match 'settings window opened')
    $page = 'General'
    $expected = @()
    foreach ($row in $rows) {
        $where, $name, $kind, $to = $row
        try {
            if ($where -ne $page) { Page $where; $page = $where }
            $old = Settings
            $was = Shown $name $kind
            Change $name $kind $to
            $now = Shown $name $kind
            $new = Settings
            $keys = @($new.Keys | Where-Object { $new[$_] -ne $old[$_] -and $_ -notmatch '^(Last|Tip|Weekly(Note)?Shown)' })
            Check "$where / $name acts at once: '$was' -> '$now' ($(($keys | ForEach-Object { "$_=$($new[$_])" }) -join ', '))" (($now -ne $was) -and ($keys.Count -ge 1))
            $expected += , @($where, $name, $kind, $now)
        }
        catch { Check "$where / $name" $false "$_" }
    }
    Page 'Behaviour'
    Check 'the reminder pickers are greyed while reminders are off' (-not (Named 'Remind me before the due time' 'ComboBox').Current.IsEnabled)
    $log = Log
    Check 'the theme changed at once' ($log -match 'theme applied: Light')
    Check 'the row size changed at once' ($log -match 'appearance applied: density Compact')
    Check 'the island moved at once' ($log -match 'island placed .* at 828,0 ')
    Check 'full-screen watching stopped' ($log -match 'full-screen detection stopped')
    End $p

    $p = Run
    $page = 'General'
    foreach ($row in $expected) {
        $where, $name, $kind, $want = $row
        try {
            if ($where -ne $page) { Page $where; $page = $where }
            $got = Shown $name $kind
            Check "$where / $name is still '$want' after a restart" ($got -eq $want) "shows '$got'"
        }
        catch { Check "$where / $name after a restart" $false "$_" }
    }

    # a second "Settings" shows one window; closing frees it and the program stays
    Check 'one window' ((@(Get-TIAll | Where-Object { $_.Current.Name -eq 'TaskIsland Settings' -and $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Window' })).Count -eq 1)
    (Pattern (Named 'TaskIsland Settings' 'Window') ([System.Windows.Automation.WindowPattern])).Close()
    Start-Sleep -Seconds 2
    Check 'closing removes the window' (-not (Find-TI 'TaskIsland Settings' 'Window'))
    Check 'and is logged' ((Log) -match 'settings window closed')
    Check 'the program stays' (-not $p.HasExited)
    End $p
    Check 'no error in the log' (-not ((Log) -match ' ERROR |unhandled exception|unreadable|unknown setting'))
}
finally {
    foreach ($one in $started) { if (-not $one.HasExited) { Stop-Process -Id $one.Id -Force } }
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Settings' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:\TASKISLAND_ROOT, Env:\TASKISLAND_RUNKEY -ErrorAction SilentlyContinue
}
if ($script:failed) { "settings check: $script:failed failure(s)"; exit 1 } else { 'settings check: all passed' }
