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

/// <summary>Puts the parts together as App.xaml.cs does, turns commands into calls and changes into events.</summary>
public sealed partial class Brain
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
            case "log": FileLogger.Warn(c["text"]!.GetValue<string>()); break;
#if DEBUG
            case "test_wake": TestWake(c["count"]!.GetValue<int>()); break;
#endif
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

#if DEBUG
    /// <summary>Scenario only: asks for a pump from another thread many times; "woke" says how much of the work arrived.</summary>
    private static void TestWake(int count)
    {
        int arrived = 0;
        Task.Run(() =>
        {
            for (int i = 0; i < count; i++) Host.Post(() => arrived++);
            Host.Post(() => Host.Send(new JsonObject { ["ev"] = "woke", ["count"] = arrived }.ToJsonString()));
        });
    }
#endif
}
