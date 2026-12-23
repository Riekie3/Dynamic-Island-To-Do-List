using System.Globalization;
using System.Text.Json.Nodes;
using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.App.ViewModels;
using TaskIsland.App.Views;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Brain;

/// <summary>
/// One command for each thing a view can do, one answer for each thing a view asks. Rows, lists and steps are named by
/// id (steps of the edit form by position). An id that is no longer there is ignored with a log line.
/// </summary>
public sealed partial class Brain
{
    public void Do(JsonNode c)
    {
        string cmd = c["cmd"]!.GetValue<string>();
        long Id(string name = "id") => c[name]!.GetValue<long>();
        int Int(string name) => c[name]!.GetValue<int>();
        string Text(string name = "text") => c[name]!.GetValue<string>();
        bool On() => c["on"]!.GetValue<bool>();

        void WithRow(Action<TaskItemViewModel> act)
        {
            if (_vm.Tasks.FirstOrDefault(t => t.Id == Id()) is { } row) act(row);
            else Missing(cmd, Id());
        }
        void WithChip(Action<ListChipViewModel> act)
        {
            if (_vm.Chips.FirstOrDefault(x => x.Id == Id()) is { } chip) act(chip);
            else Missing(cmd, Id());
        }
        void WithEdit(Action<TaskItemViewModel> act)
        {
            if (_vm.Editing is { } row) act(row);
            else FileLogger.Warn($"{cmd}: no task is being edited");
        }
        void WithDraft(Action<TaskItemViewModel, StepDraftViewModel> act) => WithEdit(row =>
        {
            int i = Int("index");
            if (i >= 0 && i < row.EditSteps.Count) act(row, row.EditSteps[i]);
            else Missing(cmd, i);
        });

        switch (cmd)
        {
            // Quick add.
            case "new_title": _vm.NewTitle = Text(); break;
            case "add":
                if (c["text"] is { } typed) _vm.NewTitle = typed.GetValue<string>();
                _vm.AddCommand.Execute(null);
                break;
            case "ignore_typed_date": _vm.IgnoreTypedDateCommand.Execute(null); break;
            case "cycle_priority": _vm.CyclePriorityCommand.Execute(null); break;
            case "set_priority": _vm.SetPriorityCommand.Execute(Parse<Priority>(Text("priority"))); break;
            case "quick_add_list": _vm.SetQuickAddList(Id()); break;

            // Lists, filter, search.
            case "select_list": WithChip(x => _vm.SelectListCommand.Execute(x)); break;
            case "select_chip": _vm.SelectChipAt(Int("digit")); break;
            case "select_today": _vm.SelectToday(); break;
            case "select_next_chip": _vm.SelectNextChip(Int("step")); break;
            case "set_filter": _vm.SetFilterCommand.Execute(Text("filter")); break;
            case "start_search": _vm.StartSearch(); break;
            case "search_text": _vm.SearchText = Text(); break;
            case "end_search": _vm.EndSearch(); break;

            // Rows.
            case "tick": WithRow(r => r.IsCompleted = On()); break;
            case "delete": WithRow(r => r.DeleteCommand.Execute(null)); break;
            case "undo": _vm.UndoCommand.Execute(null); break;
            case "leave_done": if (_leaving.Remove(Int("token"), out var waiting)) waiting.TrySetResult(); break;
            case "move_task": WithRow(r => _ = _vm.MoveAsync(r, Int("slot"))); break;
            case "step_task": WithRow(r => r.StepCommand.Execute(Int("direction") < 0 ? "Up" : "Down")); break;
            case "set_steps_expanded": WithRow(r => r.SetStepsExpanded(On())); break;
            case "toggle_steps": WithRow(r => r.ToggleStepsCommand.Execute(null)); break;
            case "tick_step":
                WithRow(r =>
                {
                    if (r.StepRows.FirstOrDefault(s => s.Id == Id("step")) is { } step) step.IsDone = On();
                    else Missing(cmd, Id("step"));
                });
                break;
            case "start_focus": WithRow(r => r.StartFocusCommand.Execute(null)); break;
            case "save_and_focus": WithRow(r => r.SaveAndStartFocusCommand.Execute(null)); break;

            // The edit form.
            case "begin_edit": WithRow(r => r.EditCommand.Execute(null)); break;
            case "cancel_edit": WithEdit(r => r.CancelEditCommand.Execute(null)); break;
            case "save_edit": WithEdit(r => r.SaveEditCommand.Execute(null)); break;
            case "edit_text":
                WithEdit(r =>
                {
                    switch (Text("field"))
                    {
                        case "title": r.EditTitle = Text(); break;
                        case "notes": r.EditNotes = Text(); break;
                        case "time": r.EditTime = Text(); break;
                        default: FileLogger.Warn($"edit_text: unknown field {Text("field")}"); break;
                    }
                });
                break;
            case "set_edit_priority": WithEdit(r => r.SetEditPriorityCommand.Execute(Parse<Priority>(Text("priority")))); break;
            case "set_edit_list":
                WithEdit(r => r.ChooseListCommand.Execute(r.ListChoices.FirstOrDefault(l => l.Id == Id("list"))));
                break;
            case "set_edit_date":
                WithEdit(r => r.SetDateCommand.Execute(c["date"] is { } day
                    ? DateTime.ParseExact(day.GetValue<string>(), "yyyy-MM-dd", CultureInfo.InvariantCulture)
                    : (DateTime?)null));
                break;
            case "clear_due": WithEdit(r => r.ClearDueCommand.Execute(null)); break;
            case "set_edit_repeat":
                WithEdit(r =>
                {
                    int i = Int("index");
                    if (i >= 0 && i < r.RepeatChoices.Count) r.SetEditRepeatCommand.Execute(r.RepeatChoices[i]);
                });
                break;
            case "step_text": WithDraft((_, step) => step.Title = Text()); break;
            case "step_draft_done": WithDraft((_, step) => step.IsDone = On()); break;
            case "add_step":
                // "after" is the position to add under; without it the step goes to the end.
                WithEdit(r => r.AddStep(c["after"] is { } after && after.GetValue<int>() is var at && at >= 0 && at < r.EditSteps.Count
                    ? r.EditSteps[at] : null));
                break;
            case "remove_step": WithDraft((r, step) => r.RemoveStep(step)); break;
            case "move_step": WithDraft((r, step) => r.MoveStep(step, Int("direction"))); break;

            // List cards.
            case "card_new_list": _vm.NewListCommand.Execute(null); break;
            case "rename_list": WithChip(x => _vm.RenameListCommand.Execute(x)); break;
            case "delete_list_card": WithChip(x => _vm.OpenDeleteListCommand.Execute(x)); break;
            case "move_list": WithChip(x => _ = _vm.MoveListAsync(x, Int("direction"))); break;
            case "move_list_to": WithChip(x => _ = _vm.MoveListToAsync(x, Int("slot"))); break;
            case "set_list_color": WithChip(x => _ = _vm.SetListColorAsync(x, Text("color"))); break;
            case "list_editor_name": if (_vm.ListEditor is { } editor) editor.Name = Text(); break;
            case "pick_swatch":
                if (_vm.ListEditor is { } picking)
                    picking.PickSwatchCommand.Execute(picking.Swatches.FirstOrDefault(s => s.Hex == Text("color")));
                break;
            case "save_list_editor": _vm.SaveListEditorCommand.Execute(null); break;
            case "choose_target":
                if (_vm.DeleteList is { } choosing)
                    choosing.ChooseTargetCommand.Execute(choosing.Targets.FirstOrDefault(t => t.Id == Id()));
                break;
            case "choose_move": _vm.DeleteList?.ChooseMoveCommand.Execute(null); break;
            case "choose_delete": _vm.DeleteList?.ChooseDeleteCommand.Execute(null); break;
            case "confirm_delete_list": _vm.ConfirmDeleteListCommand.Execute(null); break;
            case "cancel_overlay": _vm.CancelOverlayCommand.Execute(null); break;
            case "confirm_yes": _vm.ConfirmYesCommand.Execute(null); break;
            case "confirm_no": _vm.ConfirmNoCommand.Execute(null); break;

            // The panel menu and the week card.
            case "clear_completed": _vm.ClearCompletedCommand.Execute(null); break;
            case "open_week": _vm.OpenWeekCommand.Execute(null); break;
            case "week_earlier": _vm.Week?.EarlierCommand.Execute(null); break;
            case "week_later": _vm.Week?.LaterCommand.Execute(null); break;
            case "close_week": _vm.Week?.CloseCommand.Execute(null); break;

            // Bars.
            case "dismiss_notice": _vm.DismissNoticeCommand.Execute(null); break;
            case "notice_action": _vm.NoticeActionCommand.Execute(null); break;
            case "dismiss_reminder": _vm.DismissReminderBarCommand.Execute(null); break;
            case "reminder_done": _vm.ReminderBarDoneCommand.Execute(null); break;
            case "reminder_snooze": _vm.ReminderBarSnoozeCommand.Execute(Parse<SnoozeChoice>(Text("choice"))); break;

            // The window.
            case "window_state":
                _window.IsVisible = c["visible"]!.GetValue<bool>();
                _window.IsPaused = c["paused"]!.GetValue<bool>();
                _window.IsUserHidden = c["hidden"]!.GetValue<bool>();
                _window.IsFullScreenHidden = c["full_screen"]!.GetValue<bool>();
                _window.IsExpanded = c["expanded"]!.GetValue<bool>();
                break;
            case "suppress": _director.SetSuppressed(Parse<Suppression>(Text("reason")), On()); break;
            case "request_face": _director.Request(Parse<Core.Mascot.Reaction>(Text("name"))); break;
            case "keep_face": _director.Keep(Parse<Core.Mascot.Reaction>(Text("name"))); break;
            // The mouse on the island (IslandWindow.xaml.cs: OnHostMouseEnter, Expand).
            case "hover": if (_director.Current is null) _director.RequestHover(); break;
            case "interaction": _director.NoteInteraction(); break;
            // Efficiency mode while the island rests (IslandWindow.xaml.cs: Rested, OnHostMouseEnter, Expand).
            case "efficiency":
                _efficiency ??= new EfficiencyMode();
                if (On()) _efficiency.ScheduleOn(); else _efficiency.Off();
                break;
            // The buttons of the focus pill.
            case "focus_pause": _ = _focus.PauseAsync(); break;
            case "focus_resume": _ = _focus.ResumeAsync(); break;
            case "focus_add": _ = _focus.AddMinutesAsync(Int("minutes")); break;
            case "focus_stop": _ = _focus.StopAsync(); break;
            case "face_end": _director.End(); break;
            case "show_list": _vm.ShowList(c["id"] is { } list ? list.GetValue<long>() : null); break;
            case "toggle_pause": _window.TogglePause(); break;
            case "cancel_transient": _vm.CancelTransientUi(); break;
            case "panel_opened": _vm.PanelOpened(); break;
            case "save_position": SavePosition(Int("offset"), Int("top")); break;
            // While the island is dragged: the place follows, nothing is saved.
            case "preview_position":
                _settings.HorizontalOffset = Int("offset");
                _settings.TopMargin = Int("top");
                break;
            case "alert_action": _window.RunAlertAction(Int("alert"), Int("index")); break;
            case "alert_handed_over": _window.HandOverAlert(Int("alert")); break;
            case "notify_clicked": _tray.Clicked(); break;

            // Settings.
            case "settings_open": OpenSettings(); break;
            case "settings_close": CloseSettings(); break;
            case "set": SetSetting(Text("key"), c["value"]!); break;
            case "export" or "import" or "backup_now" or "restore" or "open_data_folder" or "delete_all_backups" or "reset"
                or "clear_all_completed" or "open_link" or "check_updates" or "open_update_page" or "skip_update"
                or "rebind_hotkey" or "new_list" or "edit_list" or "list_up" or "list_down" or "delete_list":
                SettingsButton(cmd, c);
                break;

            case "log": FileLogger.Warn(Text()); break;
#if DEBUG
            case "test_wake": TestWake(Int("count")); break;
#endif
            default: throw new ArgumentException($"Unknown command {cmd}");
        }
    }

    /// <summary>Reminder pill width in design units (IslandWindow.xaml.cs, which the island draws at 0.8 of this size).</summary>
    private double AlertDesignWidth()
    {
        const double compactScale = 0.8;
        double compact = Math.Min(_settings.NotchWidth + 200, 420);
        var m = _positioner.Monitor;
        if (m is null || _settings.ReminderAlertWidthPercent <= 0) return compact;
        var edge = _positioner.LastPlacement?.Pill.Edge ?? Core.Services.IslandEdge.None;
        double dip = Core.Services.IslandPlacement.AlertWidthDip(IslandPositioner.Bounds(m), m.Scale,
            _settings.ReminderAlertWidthPercent, _settings.HorizontalOffset, IslandPositioner.PanelWidthDip, compact * compactScale, edge);
        return Math.Round(dip / compactScale);
    }

    public JsonNode Answer(JsonNode q)
    {
        string what = q["q"]!.GetValue<string>();
        long Id() => q["id"]!.GetValue<long>();
        switch (what)
        {
            case "version": return new JsonObject { ["version"] = TaskIsland.App.Assembly.Version };
            case "list_name": return new JsonObject { ["error"] = DialogWindow.NameCheck?.Invoke(q["name"]!.GetValue<string>()) };
            case "group_ids":
                {
                    var ids = new JsonArray();
                    if (_vm.Tasks.FirstOrDefault(t => t.Id == Id()) is { } row)
                        foreach (var id in _vm.GroupIds(row.ListId, row.Priority)) ids.Add((JsonNode)id);
                    return new JsonObject { ["ids"] = ids };
                }
            case "opening":
                {
                    // Which way the panel opens, and how tall it may be there (IslandWindow.xaml.cs: Expand).
                    double wanted = q["height"]!.GetValue<double>();
                    bool up = _positioner.ShouldOpenUp(wanted);
                    return new JsonObject { ["open_up"] = up, ["limit"] = _positioner.PanelHeightLimit(up, wanted) };
                }
            case "alert_width": return new JsonObject { ["width"] = AlertDesignWidth() };
            case "can_move_list":
                return new JsonObject
                {
                    ["ok"] = _vm.Chips.FirstOrDefault(x => x.Id == Id()) is { } chip && !chip.IsBuiltIn
                        && _vm.CanMoveList(chip, q["direction"]!.GetValue<int>()),
                };
            case "place":
                {
                    bool expanded = q["expanded"]!.GetValue<bool>(), up = q["open_up"]!.GetValue<bool>();
                    var placement = q["width"] is { } w
                        ? _positioner.Compute(expanded, up, w.GetValue<double>())
                        : _positioner.Compute(expanded, up);
                    if (placement is null) return new JsonObject { ["ok"] = false };
                    var window = placement.Window.Bounds;
                    var monitor = placement.MonitorBounds;
                    return new JsonObject
                    {
                        ["ok"] = true,
                        ["scale"] = placement.Monitor.Scale,
                        ["window"] = Rect(window.Left, window.Top, window.Width, window.Height),
                        ["monitor"] = Rect(monitor.Left, monitor.Top, monitor.Width, monitor.Height),
                        ["bottom_anchored"] = placement.Window.BottomAnchored,
                        ["compact_centre"] = placement.Window.CompactCentreDip,
                        ["pill"] = new JsonObject
                        {
                            ["left"] = placement.Pill.LeftDip, ["top"] = placement.Pill.TopDip,
                            ["width"] = placement.Pill.WidthDip, ["height"] = placement.Pill.HeightDip,
                            ["edge"] = placement.Pill.Edge.ToString(),
                        },
                    };
                }
#if DEBUG
            case "test_memory": return new JsonObject
                {
                    ["bytes"] = GC.GetTotalMemory(forceFullCollection: true), ["watched"] = _watched.Count + _watchedLists.Count,
                };
            case "test_parity":
                {
                    // Waits here on purpose: a test asks, nothing is on screen.
                    var root = q["root"]!.GetValue<string>();
                    var lines = Task.Run(() => TaskIsland.Parity.Questions.RunAsync(root)).GetAwaiter().GetResult();
                    var answers = new JsonArray();
                    foreach (var line in lines) answers.Add((JsonNode)line);
                    return new JsonObject { ["lines"] = answers };
                }
#endif
            case "snap":
                {
                    if (_positioner.Monitor is not { } m) return new JsonObject { ["ok"] = false };
                    var bounds = IslandPositioner.Bounds(m);
                    var (width, height) = _positioner.RestingPill();
                    // As the drag of IslandWindow: 24 DIP from an edge sticks to it. Left and top are DIPs on the monitor.
                    var pill = IslandPlacement.Snap(bounds, m.Scale, width, height,
                        q["left"]!.GetValue<double>(), q["top"]!.GetValue<double>(), 24);
                    var (offset, top) = IslandPlacement.OffsetsFor(bounds, m.Scale, pill);
                    return new JsonObject { ["ok"] = true, ["offset"] = offset, ["top"] = top, ["edge"] = pill.Edge.ToString() };
                }
            default: throw new ArgumentException($"Unknown question {what}");
        }
    }

    private static JsonObject Rect(int left, int top, int width, int height) =>
        new() { ["left"] = left, ["top"] = top, ["width"] = width, ["height"] = height };

    private static T Parse<T>(string name) where T : struct, Enum => Enum.Parse<T>(name);

    private static void Missing(string command, long id) => FileLogger.Warn($"{command}: {id} is not there, ignored");

    private void SavePosition(int offset, int top)
    {
        _settings.HorizontalOffset = offset;
        _settings.TopMargin = top;
        _ = Save();

        async Task Save()
        {
            try
            {
                await _store.SetAsync(AppSettings.Keys.HorizontalOffset, offset.ToString(CultureInfo.InvariantCulture));
                await _store.SetAsync(AppSettings.Keys.TopMargin, top.ToString(CultureInfo.InvariantCulture));
            }
            catch (Exception ex) { FileLogger.Error("could not save the island position", ex); }
        }
    }
}
