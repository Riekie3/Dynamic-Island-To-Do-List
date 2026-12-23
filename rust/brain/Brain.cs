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
    private SettingsViewModel? _settingsVm;
    private IslandWindow _window = null!;
    private int _leaveToken;
    private bool _dirty;

    private SettingsViewModel SettingsVm => _settingsVm ??= new SettingsViewModel(_settings, _applier, _vm, _tasks, _lists, _store, _backup,
        new DataMaintenanceService(_db, _backup), new ImportService(_tasks, _lists, _store), _paths, _clock, _updates, _focus);

    /// <summary>Subscribes before the first load, so no row is missed.</summary>
    private void HookPanel()
    {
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
    }

    private void HookIsland() =>
        _director.ReactionStarted += (reaction, _) => Send(new JsonObject { ["ev"] = "face", ["name"] = reaction.ToString() });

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
            case "export": SettingsVm.ExportJsonCommand.Execute(null); break;
            case "new_list": SettingsVm.NewListCommand.Execute(null); break;
            case "alert_action": _window.RunAlertAction(c["index"]!.GetValue<int>()); break;
            case "notify_clicked": _tray.Clicked(); break;
            case "log": FileLogger.Warn(c["text"]!.GetValue<string>()); break;
#if DEBUG
            case "test_wake": TestWake(c["count"]!.GetValue<int>()); break;
#endif
            case var other: throw new ArgumentException($"Unknown command {other}");
        }
    }

    public JsonNode Answer(JsonNode q) => q["q"]!.GetValue<string>() switch
    {
        "version" => new JsonObject { ["version"] = SettingsVm.AppVersion },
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
