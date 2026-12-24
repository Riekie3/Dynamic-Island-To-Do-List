# R4.5 and R4.6 pictures: both programs are driven the same way (delete a task, add one that leaves the view, search for
# nothing) and photographed from the screen: old left, new right. Temporary data folders.
$ErrorActionPreference = 'Stop'
$ui = (Resolve-Path (Join-Path $PSScriptRoot '..\..\tools\ui-tests')).Path
. (Join-Path $ui 'uia.ps1')
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace TB -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l); public delegate bool EnumProc(System.IntPtr h, System.IntPtr l); [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, System.IntPtr l); [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(System.IntPtr h, out int pid); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(System.IntPtr h, System.Text.StringBuilder s, int n);'
[void][TB.W]::SetProcessDPIAware()
$out = Join-Path $PSScriptRoot '..\shots'
New-Item -ItemType Directory -Force $out | Out-Null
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
# The panel: from its title row to its footer, centred on the screen.
function Shot {
    Start-Sleep -Milliseconds 600
    $width = 530; $height = 710
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap($width, $height)
    $g = [System.Drawing.Graphics]::FromImage($picture)
    $g.CopyFromScreen([int](($screen.Width - $width) / 2), 0, 0, 0, $picture.Size)
    $g.Dispose()
    $picture
}
$shots = @{}
foreach ($which in 'old', 'new') {
    $root = Join-Path $env:TEMP ("ti-bars-" + [guid]::NewGuid().ToString('N'))
    $env:TASKISLAND_ROOT = $root
    $env:TASKISLAND_RUNKEY = 'Software\TaskIsland-Test\Bars'
    $db = "$root\Data\taskisland.db"
    try {
        $script:TIProc = Start-Process $exes[$which] -PassThru; Start-Sleep -Seconds 4; Stop-TI; Start-Sleep -Seconds 1
        python -I (Join-Path $ui 'seed_today.py') $db | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'CollapseOnClickOutside' 'false' | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'RemindersEnabled' 'false' | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'Theme' 'Dark' | Out-Null
        python -I (Join-Path $ui 'setkey.py') $db 'SelectedListId' '-1' | Out-Null
        $script:TIProc = Start-Process $exes[$which] -ArgumentList '--pop-seconds', '3600' -PassThru; Start-Sleep -Seconds 4
        Open-Panel $which
        Set-TIText 'Add a new task' 'No date here'
        Invoke-TI 'Ignore the date' 'Button'
        Invoke-TI 'Add task' 'Button'
        (Find-TI 'Pay rent' 'CheckBox').SetFocus(); Start-Sleep -Milliseconds 300
        if ((Get-FgTitle) -ne $script:TIProc.Id) { throw 'TaskIsland is not in front; refusing to send keys' }
        [System.Windows.Forms.SendKeys]::SendWait('{DEL}')
        Start-Sleep -Milliseconds 400
        $shots["$which-bars"] = Shot
        Invoke-TI 'Search' 'Button'
        Set-TIText 'Search all lists' 'zzz'
        $shots["$which-search"] = Shot
        Invoke-TI 'Close search' 'Button'
        Invoke-TI 'More options' 'Button'; Invoke-TI 'Clear completed' 'MenuItem'
        Start-Sleep -Milliseconds 700
        $shots["$which-confirm"] = Shot
        Invoke-TI 'Cancel' 'Button'
        Invoke-TI 'More options' 'Button'; Invoke-TI 'This week' 'MenuItem'
        Start-Sleep -Milliseconds 1200
        $shots["$which-week"] = Shot
    }
    finally {
        Stop-TI
        Start-Sleep -Milliseconds 500
        Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
    }
}
foreach ($view in 'bars', 'search', 'confirm', 'week') {
    $left = $shots["old-$view"]; $right = $shots["new-$view"]
    $both = New-Object System.Drawing.Bitmap(($left.Width * 2 + 8), $left.Height)
    $g = [System.Drawing.Graphics]::FromImage($both)
    $g.Clear([System.Drawing.Color]::Magenta)
    $g.DrawImage($left, 0, 0, $left.Width, $left.Height)
    $g.DrawImage($right, $left.Width + 8, 0, $right.Width, $right.Height)
    $g.Dispose()
    $path = Join-Path $out "$view-screen-both.png"
    $both.Save($path)
    $path
}
