# Runs a command line on a desktop that is never shown, so that test windows do not appear on the screen.
# Returns its exit code; output goes to -Log.
param([Parameter(Mandatory)][string]$Command, [Parameter(Mandatory)][string]$Log, [string]$Folder = (Get-Location).Path)
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class HiddenRun {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SI { public int cb; public string r, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, System.Text.StringBuilder cmd, IntPtr pa, IntPtr ta, bool inherit, int flags, IntPtr env, string dir, ref SI si, out PI pi);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out int code);
    public static int Run(string desktop, string command, string folder) {
        if (CreateDesktopW(desktop, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero) throw new Exception("desktop " + Marshal.GetLastWin32Error());
        var si = new SI(); si.cb = Marshal.SizeOf(typeof(SI)); si.desktop = desktop; PI pi;
        if (!CreateProcessW(null, new System.Text.StringBuilder(command), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, folder, ref si, out pi)) throw new Exception("process " + Marshal.GetLastWin32Error());
        WaitForSingleObject(pi.p, 0xFFFFFFFF); int code; GetExitCodeProcess(pi.p, out code); return code;
    }
}
'@
exit [HiddenRun]::Run("ti-hidden-$PID", "cmd.exe /d /s /c `"$Command > `"$Log`" 2>&1`"", $Folder)
