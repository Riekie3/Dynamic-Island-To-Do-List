# R6.3: the program's messages when it cannot start: a damaged database (the three choices), and the brain's DLL
# missing. The dialog's buttons are pressed by posted messages, so it runs unseen with tools/hidden.ps1. Temporary
# folders; stops only the programs it started.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
$data = Join-Path $env:TEMP 'ti-start-check'
$copy = Join-Path $env:TEMP 'ti-start-copy'
Remove-Item $data, $copy -Recurse -Force -ErrorAction SilentlyContinue
New-Item (Join-Path $data 'Data'), $copy -ItemType Directory -Force | Out-Null
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Start'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
'@
$failed = 0
function Check([string]$what, [bool]$ok, [string]$more = '') {
    if ($ok) { "  ok   $what" } else { "  FAIL $what $more"; $script:failed++ }
}
function Dialog($p) {
    foreach ($i in 1..100) {
        $h = [IntPtr]::Zero
        while ($true) {
            $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, '#32770', [NullString]::Value)
            if ($h -eq [IntPtr]::Zero) { break }
            $owner = 0; [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner)
            if ($owner -eq $p.Id) { Start-Sleep -Milliseconds 500; return $h }
        }
        Start-Sleep -Milliseconds 100
    }
    [IntPtr]::Zero
}
function Words($h) {
    if ($h -eq [IntPtr]::Zero) { return '' }
    $all = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Subtree, [System.Windows.Automation.Condition]::TrueCondition)
    ($all | ForEach-Object { $_.Current.Name }) -join ' | '
}
function Log { Get-Content (Join-Path $data 'Logs\*.log') -Raw }
$started = @()
function Run([string]$program) {
    $p = Start-Process $program -PassThru
    $null = $p.Handle
    $script:started += $p
    $p
}
try {
    Set-Content (Join-Path $data 'Data\taskisland.db') ('this file is damaged and is not a database any more ' * 20) -NoNewline
    $before = (Get-FileHash (Join-Path $data 'Data\taskisland.db')).Hash
    $p = Run $exe
    $d = Dialog $p
    $words = Words $d
    Check 'a damaged database shows the dialog' ($words -match "can't open your tasks") $words
    Check 'with its three choices' ($words -match 'Open data folder' -and $words -match 'Restore from backup' -and $words -match 'Exit') $words
    # TDM_CLICK_BUTTON; the buttons are numbered from 100.
    [void][Ti.Win]::PostMessage($d, 0x466, [IntPtr]102, [IntPtr]::Zero)
    Check 'Exit ends the program' ($p.WaitForExit(8000))
    Check 'with code 1' ($p.ExitCode -eq 1) "$($p.ExitCode)"
    Check 'the damaged file is untouched' ((Get-FileHash (Join-Path $data 'Data\taskisland.db')).Hash -eq $before)
    Check 'and the log says why' ((Log) -match 'database could not be opened at start-up' -and (Log) -match 'database dialog: Exit')

    # Restore: the Windows file picker opens; cancelling it shows the first dialog again.
    $p = Run $exe
    $d = Dialog $p
    [void][Ti.Win]::PostMessage($d, 0x466, [IntPtr]101, [IntPtr]::Zero)
    Start-Sleep -Seconds 2
    $picker = Dialog $p
    Check 'Restore opens the file picker' ((Words $picker) -match 'Choose a TaskIsland backup')
    [void][Ti.Win]::PostMessage($picker, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep -Seconds 2
    $d = Dialog $p
    Check 'cancelling it asks again' ((Words $d) -match "can't open your tasks")
    [void][Ti.Win]::PostMessage($d, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    Check 'closing the dialog ends the program' ($p.WaitForExit(8000))

    # The brain's DLL missing: a copy of the program alone.
    Copy-Item $exe $copy
    $p = Run (Join-Path $copy 'TaskIslandRust.exe')
    $d = Dialog $p
    $words = Words $d
    Check 'without the brain it says which file is missing' ($words -match 'TaskIsland.Brain.dll' -and $words -match 'Install TaskIsland again') $words
    [void][Ti.Win]::PostMessage($d, 0x111, [IntPtr]2, [IntPtr]::Zero)
    [void][Ti.Win]::PostMessage($d, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
    Check 'and ends with code 1' ($p.WaitForExit(8000) -and $p.ExitCode -eq 1)
}
finally {
    foreach ($s in $started) { if (-not $s.HasExited) { Stop-Process -Id $s.Id; $s.WaitForExit(5000) | Out-Null } }
    Start-Sleep -Milliseconds 300
    Remove-Item $data, $copy -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Start' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { "start check FAILED: $failed"; exit 1 }
'start check passed'
