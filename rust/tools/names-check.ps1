# R4.8: every name a screen reader hears, state by state, in both programs. Lists what the new one misses. Temporary
# data folders; stops only the programs it started. Keys are sent only while TaskIsland is in front.
$ErrorActionPreference = 'Stop'
$ui = (Resolve-Path (Join-Path $PSScriptRoot '..\..\tools\ui-tests')).Path
. (Join-Path $ui 'uia.ps1')
Add-Type -Namespace TB -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l); public delegate bool EnumProc(System.IntPtr h, System.IntPtr l); [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, System.IntPtr l); [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder s, int n);'
[void][TB.W]::SetProcessDPIAware()
$exes = @{
    old = (Resolve-Path (Join-Path $PSScriptRoot '..\..\src\TaskIsland.App\bin\Debug\net10.0-windows\TaskIsland.exe')).Path
    new = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
}
function Open-Panel([string]$which) {
    if ($which -eq 'new') {
        $island = Get-TIAll | Where-Object { $_.Current.Name -like 'TaskIsland: *' } | Select-Object -First 1
        $island.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    } else {
        $cb = [TB.W+EnumProc] { param($h, $l)
            $x = 0; [void][TB.W]::GetWindowThreadProcessId($h, [ref]$x)
            if ($x -eq $script:TIProc.Id) { $sb = New-Object System.Text.StringBuilder 256; [void][TB.W]::GetClassName($h, $sb, 256); if ($sb.ToString() -like 'WindowsForms*') { [void][TB.W]::PostMessage($h, 0x800, [IntPtr]0, [IntPtr]0x203) } }
            $true }
        [void][TB.W]::EnumWindows($cb, [IntPtr]::Zero)
    }
    Start-Sleep -Milliseconds 1500
}
# 'Type|Name' of everything that has a name.
function Names {
    Start-Sleep -Milliseconds 500
    Get-TIAll | Where-Object { $_.Current.Name -and $_.Current.ControlType.ProgrammaticName -notmatch 'Window|Pane' -and
            $_.Current.Name -notlike 'WeekBar {*' -and
            # Icon-font characters and the old program's wrappers, which only carry a class name.
            $_.Current.Name -notmatch '^[\uE000-\uF8FF]+$' -and $_.Current.Name -notlike 'TaskIsland.App.ViewModels.*' } |
        ForEach-Object { '{0}|{1}' -f ($_.Current.ControlType.ProgrammaticName -replace 'ControlType\.', ''), $_.Current.Name } |
        Sort-Object -Unique
}
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Key([string]$keys) {
    if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }
    [System.Windows.Forms.SendKeys]::SendWait($keys)
    Start-Sleep -Milliseconds 700
}
function Step([string]$state, [scriptblock]$do) {
    try { & $do; $script:seen["$script:which/$state"] = @(Names) }
    catch { "  $script:which/$state could not be reached: $_" | Write-Host }
    Start-Sleep -Milliseconds 300
}
function Back([scriptblock]$do) { try { & $do } catch { "  $script:which could not go back: $_" | Write-Host }; Start-Sleep -Milliseconds 600 }
$script:seen = @{}
foreach ($w in 'old', 'new') {
    $script:which = $w
    $root = Join-Path $env:TEMP ("ti-names-" + [guid]::NewGuid().ToString('N'))
    $env:TASKISLAND_ROOT = $root
    $env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Names'
    $db = "$root\Data\taskisland.db"
    function Restart([string]$switcher) {
        Stop-TI; Start-Sleep -Seconds 1
        python -I (Join-Path $ui 'setkey.py') $db 'ListSwitcher' $switcher | Out-Null
        $script:TIProc = Start-Process $exes[$script:which] -ArgumentList '--pop-seconds', '3600' -PassThru; Start-Sleep -Seconds 4
        Open-Panel $script:which
    }
    try {
        $script:TIProc = Start-Process $exes[$w] -PassThru; Start-Sleep -Seconds 4; Stop-TI; Start-Sleep -Seconds 1
        python -I (Join-Path $ui 'seed_today.py') $db | Out-Null
        python -I (Join-Path $ui 'seed_steps.py') $db | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'CollapseOnClickOutside' 'false' | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'RemindersEnabled' 'false' | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'SelectedListId' '0' | Out-Null
        Restart 'Chips'
        Step 'panel' { }
        Step 'steps open' { Invoke-TI 'Steps, 1 of 3 done' 'Button' }
        Back { Invoke-TI 'Steps, 1 of 3 done' 'Button' }
        Step 'edit form' { (Find-TI 'Pay rent' 'CheckBox').SetFocus(); Start-Sleep -Milliseconds 300; Key '{F2}' }
        Step 'date popup' { Invoke-TI 'Due date' 'Button' }
        Back { Key '{ESC}' }
        Back { Invoke-TI 'Cancel edit' 'Button' }
        Step 'more menu' { Invoke-TI 'More options' 'Button' }
        Step 'clear completed' { Invoke-TI 'Clear completed' 'MenuItem' }
        Back { Invoke-TI 'Cancel' 'Button' }
        Step 'this week' { Invoke-TI 'More options' 'Button'; Invoke-TI 'This week' 'MenuItem' }
        Back { Invoke-TI 'Close summary' 'Button' }
        Step 'new list' { Invoke-TI 'New list' 'Button' }
        Back { Invoke-TI 'Cancel list' 'Button' }
        Step 'search' { Invoke-TI 'Search' 'Button'; Set-TIText 'Search all lists' 'rent' }
        Back { Invoke-TI 'Close search' 'Button' }
        Restart 'Dropdown'
        $lists = { (@(Find-TILike 'Lists: *') | Select-Object -First 1).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 700 }
        Step 'list drop-down' $lists
        Step 'list options' { Invoke-TI 'List options' 'Button' }
        Step 'delete list' { Invoke-TI 'Delete list' 'MenuItem' }
        Back { Invoke-TI 'Cancel delete list' 'Button' }
    }
    finally {
        Stop-TI
        Start-Sleep -Milliseconds 500
        Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
        Remove-Item 'HKCU:\Software\TaskIsland-Test\Names' -Recurse -Force -ErrorAction SilentlyContinue
    }
}
$missing = 0
foreach ($state in 'panel', 'steps open', 'edit form', 'date popup', 'more menu', 'clear completed', 'this week', 'new list', 'search', 'list drop-down', 'list options', 'delete list') {
    $old = $script:seen["old/$state"]; $new = $script:seen["new/$state"]
    if (-not $old -or -not $new) { "== $state : NOT COMPARED"; $missing++; continue }
    if ($state -in 'clear completed', 'this week', 'new list', 'delete list') {
        $behind = $script:seen["old/panel"] + $script:seen["old/list drop-down"]
        $old = @($old | Where-Object { $behind -notcontains $_ })
    }
    $newNames = $new | ForEach-Object { ($_ -split '\|', 2)[1] }
    # A control must be there with the same type; a plain text only has to be heard somewhere.
    $gone = @($old | Where-Object {
            $type, $name = $_ -split '\|', 2
            if ($type -eq 'Text' -or $type -eq 'Image') { -not ($newNames | Where-Object { $_.Contains($name.TrimEnd([char]0x2026)) }) }
            else { $new -notcontains $_ }
        })
    "== $state : $($old.Count) old, $($new.Count) new, $($gone.Count) missing"
    $gone | ForEach-Object { "   missing  $_" }
    $new | Where-Object { $old -notcontains $_ -and $_ -notlike 'Text|*' } | ForEach-Object { "   extra    $_" }
    $missing += $gone.Count
}
"$missing missing"
