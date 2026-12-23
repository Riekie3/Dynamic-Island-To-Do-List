using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json.Nodes;
using System.Windows.Threading;

namespace TaskIsland.Brain;

/// <summary>The functions Rust hands over at start. Field order is part of the contract with bridge.rs.</summary>
[StructLayout(LayoutKind.Sequential)]
public unsafe struct HostTable
{
    /// <summary>One JSON event. Rust copies it into a queue and returns; it never calls back from inside.</summary>
    public delegate* unmanaged<byte*, int, void> Event;
    /// <summary>"Call ti_pump soon." The only function that may be called from any thread.</summary>
    public delegate* unmanaged<void> Wake;
    /// <summary>The one timer: call ti_pump in this many milliseconds; -1 stops it.</summary>
    public delegate* unmanaged<int, void> SetTimer;
    /// <summary>A question that needs an answer now (dialogs). Rust writes JSON into the buffer and returns its length.</summary>
    public delegate* unmanaged<byte*, int, byte*, int, int> Ask;
}

/// <summary>Everything the logic says to the Rust side goes through here.</summary>
public static unsafe class Host
{
    private const int AnswerSize = 1024 * 1024;
    private static HostTable _t;
    private static readonly ConcurrentQueue<(SendOrPostCallback, object?)> Queue = new();

    public static void Attach(HostTable table)
    {
        _t = table;
        SynchronizationContext.SetSynchronizationContext(new UiContext());
    }

    public static void Send(string json)
    {
        var bytes = Encoding.UTF8.GetBytes(json);
        fixed (byte* p = bytes) _t.Event(p, bytes.Length);
    }

    public static JsonNode Ask(JsonNode question)
    {
        var bytes = Encoding.UTF8.GetBytes(question.ToJsonString());
        var answer = new byte[AnswerSize];
        int n;
        fixed (byte* p = bytes)
        fixed (byte* a = answer) n = _t.Ask(p, bytes.Length, a, answer.Length);
        if (n <= 0 || n > answer.Length) throw new InvalidOperationException("The window did not answer.");
        return JsonNode.Parse(answer.AsSpan(0, n))!;
    }

    public static void Post(Action action) => Post(_ => action(), null);

    private static void Post(SendOrPostCallback d, object? state)
    {
        Queue.Enqueue((d, state));
        _t.Wake();
    }

    /// <summary>Runs what is waiting and the timers that are due, then tells Rust when the next one is.</summary>
    public static void Pump()
    {
        while (Queue.TryDequeue(out var work)) Exports.Guard(() => work.Item1(work.Item2));
        DispatcherTimer.RunDue();
        ArmTimer();
    }

    public static void ArmTimer() => _t.SetTimer(DispatcherTimer.MillisecondsToNext());

    /// <summary>Makes every "await" in the linked files continue on the UI thread, as WPF's dispatcher does.</summary>
    private sealed class UiContext : SynchronizationContext
    {
        public override void Post(SendOrPostCallback d, object? state) => Host.Post(d, state);
        public override void Send(SendOrPostCallback d, object? state) => throw new NotSupportedException();
        public override SynchronizationContext CreateCopy() => this;
    }
}
