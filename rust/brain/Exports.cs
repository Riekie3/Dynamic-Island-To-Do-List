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

// What Rust draws. Plain data, written by generated code (no reflection, which a native build does not allow).
public sealed record RowDto(long Id, string Title, string Due, bool Done, bool Overdue, string Priority);
public sealed record PanelDto(string Ev, string Pill, string Footer, string Notice, List<RowDto> Rows);

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower)]
[JsonSerializable(typeof(PanelDto))]
public sealed partial class Wire : JsonSerializerContext;

/// <summary>The functions of TaskIsland.Brain.dll. All are called on Rust's UI thread; none lets an exception out.</summary>
public static unsafe class Exports
{
    private static Brain? _brain;
    internal static IntPtr NoticeWindow;

    [UnmanagedCallersOnly(EntryPoint = "ti_init", CallConvs = [typeof(CallConvCdecl)])]
    public static int Init(HostTable* table, byte* json, int length)
    {
        Host.Attach(*table);
        var options = Parse(json, length);
        return Guard(() =>
        {
            NoticeWindow = (IntPtr)options["notice_hwnd"]!.GetValue<long>();
            _brain = new Brain();
            _ = _brain.StartAsync(options);
        }) ? 0 : 1;
    }

    /// <summary>One command. Its results arrive as events, now or later.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_call", CallConvs = [typeof(CallConvCdecl)])]
    public static void Call(byte* json, int length)
    {
        var command = Parse(json, length);
        Guard(() => _brain!.Do(command));
        _brain!.Flush();
    }

    /// <summary>A question with an answer that needs no waiting. Returns the length written, or -1.</summary>
    [UnmanagedCallersOnly(EntryPoint = "ti_query", CallConvs = [typeof(CallConvCdecl)])]
    public static int Query(byte* json, int length, byte* answer, int size)
    {
        var question = Parse(json, length);
        byte[]? bytes = null;
        Guard(() => bytes = Encoding.UTF8.GetBytes(_brain!.Answer(question).ToJsonString()));
        if (bytes is null || bytes.Length > size) return -1;
        bytes.CopyTo(new Span<byte>(answer, size));
        return bytes.Length;
    }

    [UnmanagedCallersOnly(EntryPoint = "ti_pump", CallConvs = [typeof(CallConvCdecl)])]
    public static void Pump()
    {
        Guard(Host.Pump);
        _brain?.Flush();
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
            FileLogger.Error("unexpected error", ex);
            Host.Send(new JsonObject { ["ev"] = "error", ["text"] = ex.Message }.ToJsonString());
            return false;
        }
    }
}

/// <summary>Puts the parts together as App.xaml.cs does, turns commands into calls and changes into events.</summary>
public sealed class Brain
{
    private readonly Dictionary<int, TaskCompletionSource> _leaving = [];
    private IslandViewModel _vm = null!;
    private SettingsViewModel _settingsVm = null!;
    private IslandWindow _window = null!;
    private int _leaveToken;
    private bool _dirty;

    public async Task StartAsync(JsonNode options)
    {
        try
        {
            var paths = new AppPaths(options["root"]!.GetValue<string>());
            TaskIsland.App.App.TestRoot = true;
            TaskIsland.App.Assembly.Version = options["version"]!.GetValue<string>(); // before UpdateService is made
            FileLogger.Init(paths.LogsDir);
            var clock = new SystemClock();
            var db = new Database(paths);
            var backup = new BackupService(db, clock);
            db.BeforeUpgrade = from => backup.BackupBeforeUpgradeAsync(from);
            await db.InitializeAsync();
            var store = new SqliteSettingsStore(db);
            var settings = await store.LoadAsync();
            var tasks = new SqliteTaskRepository(db, clock);
            var lists = new SqliteTodoListRepository(db, clock);
            // Without this the scenario has no animations on a PC where Windows' own animation effects are off.
            if (options["full_motion"]?.GetValue<bool>() == true) settings.FollowWindowsAnimations = false;
            var motion = new MotionPolicy(settings.AnimationsEnabled) { FollowWindowsAnimations = settings.FollowWindowsAnimations };
            var director = new ReactionDirector(settings, motion, startupLaunch: true);
            var focus = new FocusService(store, settings, clock, new SqliteActivityLog(db));
            var updates = new UpdateService(store, settings, clock);
            var reminders = new ReminderService(tasks, settings, clock);
            _vm = new IslandViewModel(tasks, lists, store, settings, clock, backup, director, new SqliteActivityLog(db), focus, updates);
            _window = new IslandWindow((IntPtr)options["hwnd"]!.GetValue<long>());
            var recovery = new RecoveryCoordinator(_window, settings, director, reminders, _vm, backup, store, new TrayIconService(),
                new IslandPositioner(settings), focus);
            var applier = new SettingsApplier(settings, store, _window, recovery, reminders, director, motion, _vm);

            _vm.PropertyChanged += (_, _) => _dirty = true;
            _vm.Tasks.CollectionChanged += (_, e) =>
            {
                _dirty = true;
                foreach (TaskItemViewModel row in e.NewItems ?? Array.Empty<object>())
                {
                    row.PropertyChanged += (_, _) => _dirty = true;
                    row.LeaveHandler = kind => LeaveAsync(row, kind);
                }
            };
            director.ReactionStarted += (reaction, _) => Host.Send(new JsonObject { ["ev"] = "face", ["name"] = reaction.ToString() }.ToJsonString());
            await _vm.InitializeAsync();
            // After the lists are loaded. The real app makes it when the Settings window opens and drops it when that closes.
            _settingsVm = new SettingsViewModel(settings, applier, _vm, tasks, lists, store, backup, new DataMaintenanceService(db, backup),
                new ImportService(tasks, lists, store), paths, clock, updates, focus);
            director.Start();
            recovery.Attach();
            Host.Send("""{"ev":"ready"}""");
            Flush();
        }
        catch (Exception ex)
        {
            FileLogger.Crash("start-up failed", ex);
            Host.Send(new JsonObject { ["ev"] = "start_failed", ["text"] = ex.Message }.ToJsonString());
        }
    }

    /// <summary>The logic waits until the row has slid away. Rust answers with "leave_done"; if it does not, go on after a second.</summary>
    private Task LeaveAsync(TaskItemViewModel row, RowLeave kind)
    {
        int token = ++_leaveToken;
        var done = new TaskCompletionSource();
        _leaving[token] = done;
        Host.Send(new JsonObject { ["ev"] = "row_leave", ["id"] = row.Id, ["kind"] = kind.ToString(), ["token"] = token }.ToJsonString());
        return Task.WhenAny(done.Task, Task.Delay(1000));
    }

    public void Do(JsonNode c)
    {
        TaskItemViewModel Row() => _vm.Tasks.First(t => t.Id == c["id"]!.GetValue<long>());
        switch (c["cmd"]!.GetValue<string>())
        {
            case "add": _vm.NewTitle = c["text"]!.GetValue<string>(); _vm.AddCommand.Execute(null); break;
            case "tick": Row().IsCompleted = c["on"]!.GetValue<bool>(); break;
            case "delete": Row().DeleteCommand.Execute(null); break;
            case "undo": _vm.UndoCommand.Execute(null); break;
            case "leave_done": if (_leaving.Remove(c["token"]!.GetValue<int>(), out var t)) t.TrySetResult(); break;
            case "export": _settingsVm.ExportJsonCommand.Execute(null); break;
            case "new_list": _settingsVm.NewListCommand.Execute(null); break;
            case var other: throw new ArgumentException($"Unknown command {other}");
        }
    }

    public JsonNode Answer(JsonNode q) => q["q"]!.GetValue<string>() switch
    {
        "version" => new JsonObject { ["version"] = _settingsVm.AppVersion },
        "list_name" => new JsonObject { ["error"] = DialogWindow.NameCheck?.Invoke(q["name"]!.GetValue<string>()) },
        var other => throw new ArgumentException($"Unknown question {other}"),
    };

    /// <summary>One picture of the whole panel after all changes of a call, never one per changed value.</summary>
    public void Flush()
    {
        if (!_dirty) return;
        _dirty = false;
        var rows = _vm.Tasks.Select(t => new RowDto(t.Id, t.Title, t.DueText, t.IsCompleted, t.IsOverdue, t.Priority.ToString())).ToList();
        Host.Send(JsonSerializer.Serialize(new PanelDto("panel", _vm.PillText, _vm.FooterText, _vm.NoticeText, rows), Wire.Default.PanelDto));
    }
}
