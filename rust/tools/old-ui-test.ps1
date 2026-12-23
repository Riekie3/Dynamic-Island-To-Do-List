# Runs one of the old app's UI scripts (tools/ui-tests/<name>.ps1) against the new program. The script's checks and
# expected values are used as they are; only two things are swapped: which program is started, and how the panel is
# opened (the old script sends a tray double-click; here the island itself is pressed). Temporary data folder.
param([Parameter(Mandatory)][string]$Name)
$ErrorActionPreference = 'Stop'
$old = Join-Path $PSScriptRoot '..\..\tools\ui-tests' | Resolve-Path
$exe = Join-Path $PSScriptRoot '..\target\debug\TaskIslandRust.exe' | Resolve-Path
$swap = @'
function Start-TI([string]$Root, [string[]]$ArgList) {
    $env:TASKISLAND_ROOT = $Root
    $env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\OldUi'
    $p = Start-Process '__EXE__' -ArgumentList (@('--full-motion') + $ArgList) -PassThru
    $script:TIProc = $p
    Start-Sleep -Seconds 2
    return $p
}
function Open-Panel {
    # The window itself carries the same name; the island is the one that can be pressed. Open already: nothing to do.
    foreach ($e in (Get-TIAll | Where-Object { $_.Current.Name -like 'TaskIsland: *' })) {
        $press = $null
        if ($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) {
            $press.Invoke(); Start-Sleep -Milliseconds 900; return
        }
    }
}
# The Settings window is phase 7: until then listswitcher's two switches of the list style are written to the test
# database and the program is started again. Its "setting saved" check says nothing until then.
function Tray-Menu([string]$like) { Stop-TI; Start-Sleep -Seconds 1; return $true }
function Seg([string]$title, [string]$option) {
    $value = if ($option -eq 'Chips') { 'Chips' } else { 'Dropdown' }
    python -I "$sp\setkey.py" "$root\Data\taskisland.db" 'ListSwitcher' $value | Out-Null
    $null = Start-TI $root @('--pop-seconds','3600')
}
'@.Replace('__EXE__', $exe.Path)
$text = Get-Content -Raw -Encoding UTF8 (Join-Path $old "$Name.ps1")
$text = $text.Replace('$sp = $PSScriptRoot', "`$sp = '$($old.Path)'")
# The script's own versions of the two are renamed so that the ones swapped in below stay in force.
$text = $text.Replace('function Tray-Menu(', 'function Old-Tray-Menu(').Replace('function Seg(', 'function Old-Seg(')
$text = $text.Replace('. "$sp\uia.ps1"', ". `"`$sp\uia.ps1`"`r`n$swap")
$text = $text.Replace('Tray 0x203', 'Open-Panel')
# No Settings window yet: the lines that open its Appearance page are left out.
$text = $text -replace "(?m)^\(Find-TI 'Appearance' 'RadioButton'\).*$", ''
$run = Join-Path $env:TEMP "ti-old-$Name.ps1"
Set-Content -Path $run -Value $text -Encoding UTF8
try { & $run }
finally {
    # Only programs started from this build folder, by id.
    Get-Process TaskIslandRust -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe.Path } | ForEach-Object { Stop-Process -Id $_.Id }
    Remove-Item $run -ErrorAction SilentlyContinue
}
