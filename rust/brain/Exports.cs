using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;
using System.Windows.Interop;
using Microsoft.Win32;
using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.App.ViewModels;
using TaskIsland.App.Views;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.Brain;

/// <summary>The functions of TaskIsland.Brain.dll. All are called on Rust's UI thread; none lets an exception out.</summary>
public static unsafe class Exports
{
    private static Brain? _brain;
    /// <summary>Shows "something went wrong" in the panel.</summary>
    internal static Action? UnexpectedError;
    internal static IntPtr NoticeWindow;

    /// <summary>Returns 0 = goes on, 1 = failed or the user chose Exit, 2 = another TaskIsland was asked to open.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_init", CallConvs = [typeof(CallConvCdecl)])]
    public static int Init(HostTable* table, byte* json, int length)
    {
        Host.Attach(*table);
        int result = Brain.Failed;
        Guard(() =>
        {
            var options = Parse(json, length);
            NoticeWindow = (IntPtr)options["notice_hwnd"]!.GetValue<long>();
            _brain = new Brain();
            result = _brain.Start(options);
        });
        return result;
    }

    /// <summary>One command. Its results arrive as events, now or later.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_call", CallConvs = [typeof(CallConvCdecl)])]
    public static void Call(byte* json, int length)
    {
        Guard(() => _brain!.Do(Parse(json, length)));
        // A dialog the command opened may have ended the program meanwhile.
        Guard(() => _brain?.Flush());
    }

    /// <summary>A question with an answer that needs no waiting. Returns the length written, or -1.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_query", CallConvs = [typeof(CallConvCdecl)])]
    public static int Query(byte* json, int length, byte* answer, int size)
    {
        byte[]? bytes = null;
        Guard(() => bytes = Encoding.UTF8.GetBytes(_brain!.Answer(Parse(json, length)).ToJsonString()));
        if (bytes is null || bytes.Length > size) return -1;
        bytes.CopyTo(new Span<byte>(answer, size));
        return bytes.Length;
    }

    [UnmanagedCallersOnly(EntryPoint = "ti_pump", CallConvs = [typeof(CallConvCdecl)])]
    public static void Pump()
    {
        Guard(Host.Pump);
        Guard(() => _brain?.Flush());
    }

    /// <summary>Saves what is open, stops the timers, closes the database, releases the lock. The last call.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_shutdown", CallConvs = [typeof(CallConvCdecl)])]
    public static void Shutdown(int code)
    {
        Guard(() => _brain?.Shutdown(code));
        _brain = null;
        UnexpectedError = null;
    }

    /// <summary>A window message for the hotkey, power, session and full-screen code. Returns 1 when it was used.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_message", CallConvs = [typeof(CallConvCdecl)])]
    public static int Message(nint hwnd, int msg, nint w, nint l)
    {
        bool handled = false;
        Guard(() =>
        {
            handled = HwndSource.Dispatch(hwnd, msg, w, l);
            if (hwnd != NoticeWindow) SystemEvents.OnMessage(msg, w);
        });
        return handled ? 1 : 0;
    }

    private static JsonNode Parse(byte* json, int length) => JsonNode.Parse(new ReadOnlySpan<byte>(json, length))!;

    /// <summary>An exception that leaves an exported function ends the program, so every entry goes through here.</summary>
    internal static bool Guard(Action action)
    {
        try { action(); return true; }
        catch (Exception ex)
        {
            FileLogger.Crash("unhandled exception on the UI thread", ex);
            Host.Send(new JsonObject { ["ev"] = "error", ["text"] = ex.Message }.ToJsonString());
            try { UnexpectedError?.Invoke(); }
            catch (Exception second) { FileLogger.Error("could not show the error notice", second); }
            return false;
        }
    }
}
