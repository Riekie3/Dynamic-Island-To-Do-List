using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json.Nodes;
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
    private SettingsViewModel? _settingsVm;
    private IslandWindow _window = null!;
    private IslandPositioner _positioner = null!;
    private int _leaveToken;
    private bool _dirty;

    private SettingsViewModel SettingsVm => _settingsVm ??= new SettingsViewModel(_settings, _applier, _vm, _tasks, _lists, _store, _backup,
        new DataMaintenanceService(_db, _backup), new ImportService(_tasks, _lists, _store), _paths, _clock, _updates, _focus);

    private void HookIsland()
    {
        _director.ReactionStarted += (reaction, small) =>
            Send(new JsonObject { ["ev"] = "face", ["name"] = reaction.ToString(), ["small"] = small, ["ended"] = false });
        _director.ReactionEnded += small =>
            Send(new JsonObject { ["ev"] = "face", ["name"] = "", ["small"] = small, ["ended"] = true });
        _director.SleepyChanged += on => Send(new JsonObject { ["ev"] = "sleepy", ["on"] = on });
        _director.LifeTick += (move, small) => Send(new JsonObject { ["ev"] = "life", ["move"] = move.ToString(), ["small"] = small });
        _vm.FocusStarted += () => _window.Collapse();
        _vm.AddRejected += (_, _) => Send(new JsonObject { ["ev"] = "shake" });
        _vm.SearchFocusRequested += (_, _) => Send(new JsonObject { ["ev"] = "focus_search" });
    }
    private string _lastSettings = "", _lastMotion = "";

    /// <summary>All settings and whether things may move, each sent when it differs from what Rust last heard.</summary>
    private void SendState()
    {
        if (_vm is null || _motion is null) return;
        var values = new JsonObject();
        foreach (var (key, value) in _settings.ToDictionary()) values[key] = value;
        var settings = values.ToJsonString();
        if (settings != _lastSettings)
        {
            _lastSettings = settings;
            Send(new JsonObject { ["ev"] = "settings", ["values"] = values });
        }
        var motion = new JsonObject { ["ev"] = "motion", ["reduced"] = _motion.IsReduced, ["animations"] = _motion.AnimationsEnabled };
        if (motion.ToJsonString() is var m && m != _lastMotion)
        {
            _lastMotion = m;
            Host.Send(m);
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
