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
    # The p4 scripts look at the usual test key themselves; the others get their own.
    $env:TASKISLAND_RUNKEY = if ('__NAME__' -like 'p4*') { '' } else { 'Software\TaskIsland-Test\OldUi' }
    # These three assume no task falls due while they run; a reminder pill would cover the island (time of day).
    $db = Join-Path $Root 'Data\taskisland.db'
    if (('__NAME__' -in 'steps', 'week', 'today_search') -and (Test-Path $db)) { python -I (Join-Path '__UI__' 'setkey.py') $db 'RemindersEnabled' 'false' | Out-Null }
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
'@.Replace('__EXE__', $exe.Path).Replace('__NAME__', $Name).Replace('__UI__', $old.Path)
# p4a, p4b, p4f: what the mouse does to the tray icon, and the menu it opens, are Windows messages to the program's main
# window; the keys of the old script are posted messages too, so these can run on a hidden screen.
$p4 = @'
Add-Type -Namespace Ti -Name Old -MemberDefinition @"
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern System.IntPtr SendMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
[DllImport("user32.dll")] public static extern int GetMenuItemCount(System.IntPtr menu);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetMenuStringW(System.IntPtr menu, uint item, System.Text.StringBuilder s, int n, uint flags);
"@
function Of([string]$class) {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [Ti.Old]::FindWindowExW([IntPtr]::Zero, $h, $class, [NullString]::Value)
        if ($h -eq [IntPtr]::Zero) { return $h }
        $owner = 0; [void][Ti.Old]::GetWindowThreadProcessId($h, [ref]$owner)
        if ($owner -eq $script:TIProc.Id) { return $h }
    }
}
function Post([uint32]$m, [int]$w, [int]$l) { [void][Ti.Old]::PostMessage((Of 'TaskIsland.Main'), $m, [IntPtr]$w, [IntPtr]$l) }
function Tray([int]$mouseMsg) { Post 0x464 1 $mouseMsg; Start-Sleep -Milliseconds 900 }
function Tray-Menu([string]$item) {
    Tray 0x205
    $w = Of '#32768'
    if ($w -eq [IntPtr]::Zero) { return $false }
    $menu = [Ti.Old]::SendMessage($w, 0x1E1, [IntPtr]::Zero, [IntPtr]::Zero)
    $names = @(foreach ($i in 0..([Ti.Old]::GetMenuItemCount($menu) - 1)) {
        $s = New-Object System.Text.StringBuilder 200
        [void][Ti.Old]::GetMenuStringW($menu, $i, $s, 200, 0x400)
        if ($s.Length) { "$s" }
    })
    $at = -1
    foreach ($i in 0..($names.Count - 1)) { if ($names[$i] -like $item) { $at = $i; break } }
    if ($at -lt 0) { Post 0x100 0x1B 1; return $false }
    foreach ($i in 0..$at) { Post 0x100 0x28 1; Start-Sleep -Milliseconds 120 }
    Post 0x100 0x0D 1
    Start-Sleep -Milliseconds 900
    return $true
}
function Island-Hwnd { Of 'TaskIsland.Main' }
function Island-Visible { [Ti.Old]::IsWindowVisible((Of 'TaskIsland.Island')) }
# The global shortcut: what Windows posts to the window that registered it (id 0x7A01).
function Hotkey { Post 0x312 0x7A01 0; Start-Sleep -Milliseconds 900 }
'@
$text = Get-Content -Raw -Encoding UTF8 (Join-Path $old "$Name.ps1")
$text = $text.Replace('$sp = $PSScriptRoot', "`$sp = '$($old.Path)'")
# The script's own versions of the two are renamed so that the ones swapped in below stay in force.
$text = $text.Replace('function Tray-Menu(', 'function Old-Tray-Menu(')
# listswitcher drives the Settings window itself; the older scripts keep the stand-ins.
if ($Name -ne 'listswitcher') { $text = $text.Replace('function Seg(', 'function Old-Seg(') }
$text = $text.Replace('. "$sp\uia.ps1"', ". `"`$sp\uia.ps1`"`r`n$swap")
# p5c and p5d use the tray menu to reach Settings and Hide: they get the real messages, as the p4 scripts do.
$real = $Name -like 'p4*' -or $Name -in 'p5c', 'p5d', 'listswitcher'
if (-not $real) { $text = $text.Replace('Tray 0x203', 'Open-Panel') }
# No Settings window yet: the lines that open its Appearance page are left out.
if ($Name -ne 'listswitcher') { $text = $text -replace "(?m)^\(Find-TI 'Appearance' 'RadioButton'\).*$", '' }
if ($real) {
    # Their own helpers give way to the ones above, which follow the helpers of uia.ps1.
    $text = $text -replace '(?m)^function (Tray|Tray-Menu|Island-Hwnd|Island-Visible)\b', 'function Old-$1'
    $text = $text.Replace("function Log {", "$p4`r`nfunction Log {")
    if ($Name -in 'p5d', 'listswitcher') { $text = $text.Replace('$root = "$env:TEMP', "$p4`r`n`$root = `"`$env:TEMP") }
    $text = $text.Replace('"$exe`" --startup', '"$exe`" --startup').Replace('D:\Rie\Claude\TaskIsland\src\TaskIsland.App\bin\Debug\net10.0-windows\TaskIsland.exe', $exe.Path)
    $text = $text.Replace('Get-Process TaskIsland ', 'Get-Process TaskIslandRust ')
    # p4a: the shortcut is posted, not typed; Exit is picked in the panel's own menu.
    $text = $text.Replace("[System.Windows.Forms.SendKeys]::SendWait('^%t'); Start-Sleep -Milliseconds 900", 'Hotkey')
    $text = $text.Replace("`$more.SetFocus(); Start-Sleep -Milliseconds 200", "Invoke-TI 'More options'")
    $text = $text.Replace("[System.Windows.Forms.SendKeys]::SendWait('+{F10}'); Start-Sleep -Milliseconds 600", 'Start-Sleep -Milliseconds 600')
}
if ($Name -eq 'p4c') {
    # The dialog's buttons are pressed by message (they are numbered from 100), the file name is put into the picker
    # instead of being typed. "Open data folder" (E2) is left out: it opens an Explorer window on the user's screen.
    $press = @'
function Press($e) {
    if (-not $e) { return }
    $name = $e.Current.Name
    $id = if ($name -eq 'Exit') { 102 } elseif ($name -like 'Restore*') { 101 } else { 100 }
    [void][Ti.Old]::PostMessage((Of '#32770'), 0x466, [IntPtr]$id, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 800
}
'@
    $pick = @'
if ($picker) {
    # The picker opens in the Backups folder: the file is picked in its list.
    $file = $picker.FindAll($script:Tree::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
        Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.ListItem' -and $_.Current.Name -like 'manual-good*' } | Select-Object -First 1
    "info  the picker lists the backup: $([bool]$file)"
    $file.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Seconds 2
}
'@
    $text = $text -replace '(?m)^function Press\(', 'function Old-Press('
    $text = $text.Replace("function Log {", "$press`r`nfunction Log {")
    $text = $text -replace '(?s)# 2\) Open data folder.*?(?=# 3\) Restore)', "`$`$p = Start-TI `$`$root @()`r`n`$`$null = Restore-Btn -Wait`r`n"
    $text = $text -replace '(?s)if \(\$picker -and \(Get-FgTitle\).*?(?=\$ok = Wait-Find)', ($pick.Replace('$', '$$') + "`r`n")
}
if ($Name -like 'p6*') {
    # The island has its own window class here.
    $text = $text.Replace("'HwndWrapper*'", "'TaskIsland.Island'")
}
if ($Name -eq 'update') {
    # The tray is reached by window messages here, the version is the program's, and Esc is posted to the island.
    $text = $text -replace '(?m)^function Tray\(', 'function Old-Tray('
    $text = $text.Replace('function Fresh {', "$p4`r`nfunction Fresh {")
    $version = [regex]::Match((Get-Content -Raw (Join-Path $PSScriptRoot '..\Cargo.toml')), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    $text = $text -replace '(?m)^\$current = .*$', "`$`$current = '$version'"
    $text = $text.Replace("Keys '{ESC}'", "[void][Ti.Old]::PostMessage((Of 'TaskIsland.Island'), 0x100, [IntPtr]27, [IntPtr]1)")
}
$run = Join-Path $env:TEMP "ti-old-$Name.ps1"
Set-Content -Path $run -Value $text -Encoding UTF8
try { & $run }
finally {
    # Only programs started from this build folder, by id.
    Get-Process TaskIslandRust -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe.Path } | ForEach-Object { Stop-Process -Id $_.Id }
    Remove-Item $run -ErrorAction SilentlyContinue
}
