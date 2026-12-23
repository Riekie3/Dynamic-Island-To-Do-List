# R6.1: twenty starts and exits in a row. Each must end by itself with code 0, leave no process behind and add no crash
# entry to the Windows event log. Temporary data folder; runs unseen with tools/hidden.ps1.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe')).Path
$data = Join-Path $env:TEMP 'ti-exit-check'
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
$env:TASKISLAND_ROOT = $data
$env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Exit'
Add-Type -Namespace Ti -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
'@
$since = Get-Date
$bad = @()
try {
    foreach ($round in 1..20) {
        $p = Start-Process $exe -PassThru
        $null = $p.Handle
        $main = [IntPtr]::Zero
        foreach ($i in 1..80) {
            Start-Sleep -Milliseconds 100
            $h = [IntPtr]::Zero
            do {
                $h = [Ti.Win]::FindWindowExW([IntPtr]::Zero, $h, 'TaskIsland.Main', [NullString]::Value)
                $owner = 0; if ($h -ne [IntPtr]::Zero) { [void][Ti.Win]::GetWindowThreadProcessId($h, [ref]$owner) }
            } while ($h -ne [IntPtr]::Zero -and $owner -ne $p.Id)
            if ($h -ne [IntPtr]::Zero) { $main = $h; break }
        }
        Start-Sleep -Milliseconds 700
        # The end of the Windows session: the same save and release as Exit.
        [void][Ti.Win]::PostMessage($main, 0x16, [IntPtr]1, [IntPtr]::Zero)
        if (-not $p.WaitForExit(8000)) { $bad += "round $round did not end"; Stop-Process -Id $p.Id }
        elseif ($p.ExitCode -ne 0) { $bad += "round $round ended with $($p.ExitCode)" }
    }
    $log = Get-Content (Join-Path $data 'Logs\*.log') -Raw
    $starts = [regex]::Matches($log, 'exited \(code 0\)').Count
    "ends in the log: $starts of 20"
    if ($starts -ne 20) { $bad += 'not every end was logged' }
    if ($log -match ' ERROR ') { $bad += 'the log has errors' }
    $crashes = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = $since; Id = 1000, 1001, 1026 } -ErrorAction SilentlyContinue |
        Where-Object { $_.Message -match 'TaskIslandRust' })
    "crash entries in the event log: $($crashes.Count)"
    if ($crashes.Count) { $bad += 'the event log has crash entries' }
}
finally {
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\TaskIsland-Test\Exit' -Recurse -Force -ErrorAction SilentlyContinue
}
if ($bad) { "exit check FAILED:"; $bad; exit 1 }
'exit check passed'
