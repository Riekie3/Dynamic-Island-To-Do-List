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
    $island = Get-TIAll | Where-Object { $_.Current.Name -like 'TaskIsland: *' } | Select-Object -First 1
    $island.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 900
}
'@.Replace('__EXE__', $exe.Path)
$text = Get-Content -Raw -Encoding UTF8 (Join-Path $old "$Name.ps1")
$text = $text.Replace('$sp = $PSScriptRoot', "`$sp = '$($old.Path)'")
$text = $text.Replace('. "$sp\uia.ps1"', ". `"`$sp\uia.ps1`"`r`n$swap")
$text = $text.Replace('Tray 0x203', 'Open-Panel')
$run = Join-Path $env:TEMP "ti-old-$Name.ps1"
Set-Content -Path $run -Value $text -Encoding UTF8
try { & $run }
finally {
    # Only programs started from this build folder, by id.
    Get-Process TaskIslandRust -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe.Path } | ForEach-Object { Stop-Process -Id $_.Id }
    Remove-Item $run -ErrorAction SilentlyContinue
}
