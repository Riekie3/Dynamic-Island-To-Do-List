using System.Collections.Specialized;
using System.ComponentModel;
using System.Text.Json;
using System.Windows.Media;
using TaskIsland.App.ViewModels;
using TaskIsland.Core.Services;

namespace TaskIsland.Brain;

/// <summary>
/// The panel message. Any change of the view models marks it dirty; <see cref="Flush"/> sends one whole picture at the end
/// of a call, and nothing when the picture is the same as the last one.
/// </summary>
public sealed partial class Brain
{
    private readonly HashSet<INotifyPropertyChanged> _watched = new(ReferenceEqualityComparer.Instance);
    private readonly HashSet<INotifyCollectionChanged> _watchedCollections = new(ReferenceEqualityComparer.Instance);
    private string _lastPanel = "";

    /// <summary>Subscribes before the first load, so no row is missed.</summary>
    private void HookPanel()
    {
        Watch(_vm);
        Watch(_vm.Chips);
        Watch(_vm.Tasks);
        _focus.Changed += () => _dirty = true;
    }

    private void Changed(object? sender, PropertyChangedEventArgs e)
    {
        _dirty = true;
        // A card that has just opened has lists of its own to watch.
        if (ReferenceEquals(sender, _vm)) WatchCard();
    }

    private void Watch(object item)
    {
        if (item is INotifyPropertyChanged p && _watched.Add(p)) p.PropertyChanged += Changed;
        if (item is INotifyCollectionChanged c && _watchedCollections.Add(c)) c.CollectionChanged += CollectionChanged;
        if (item is TaskItemViewModel row)
        {
            row.LeaveHandler = kind => LeaveAsync(row, kind);
            Watch(row.StepRows);
            Watch(row.EditSteps);
            Watch(row.ListChoices);
            foreach (var r in row.RepeatChoices) Watch(r);
        }
        if (item is System.Collections.IEnumerable items and INotifyCollectionChanged)
            foreach (var one in items) Watch(one!);
    }

    private void Unwatch(object item)
    {
        if (item is INotifyPropertyChanged p && _watched.Remove(p)) p.PropertyChanged -= Changed;
        if (item is INotifyCollectionChanged c && _watchedCollections.Remove(c)) c.CollectionChanged -= CollectionChanged;
        if (item is not TaskItemViewModel row) return;
        row.LeaveHandler = null;
        foreach (var list in new System.Collections.IEnumerable[] { row.StepRows, row.EditSteps, row.ListChoices })
        {
            foreach (var one in list) Unwatch(one!);
            Unwatch((object)list);
        }
        foreach (var r in row.RepeatChoices) Unwatch(r);
    }

    private void CollectionChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        _dirty = true;
        if (e.Action == NotifyCollectionChangedAction.Move) return;
        if (e.Action == NotifyCollectionChangedAction.Reset)
        {
            // Cleared: drop rows that are gone, so they can be freed.
            foreach (var row in _watched.OfType<TaskItemViewModel>().Where(r => !_vm.Tasks.Contains(r)).ToList()) Unwatch(row);
            return;
        }
        foreach (var old in e.OldItems ?? Array.Empty<object>()) Unwatch(old!);
        foreach (var item in e.NewItems ?? Array.Empty<object>()) Watch(item!);
    }

    private void WatchCard()
    {
        if (_vm.ListEditor is { } editor)
        {
            Watch(editor);
            Watch(editor.Swatches);
        }
        if (_vm.DeleteList is { } delete)
        {
            Watch(delete);
            Watch(delete.Targets);
        }
        if (_vm.Week is { } week)
        {
            Watch(week);
            Watch(week.Bars);
        }
    }

    /// <summary>One picture of the whole panel after all changes of a call, never one per changed value.</summary>
    public void Flush()
    {
        SendState();
        SendSettingsPage();
        if (!_dirty || _vm is null) return;
        _dirty = false;
        var json = JsonSerializer.Serialize(Panel(), Wire.Default.PanelDto);
        if (json == _lastPanel) return;
        _lastPanel = json;
        Host.Send(json);
    }

    private PanelDto Panel()
    {
        var vm = _vm;
        var chips = vm.Chips.Select(c => new ChipDto(c.Id, c.Name, Hex(c.ColorBrush), c.Count, c.IsSelected, c.IsAll, c.IsToday,
            c.IsBuiltIn, !c.IsBuiltIn && vm.CanMoveList(c, -1), !c.IsBuiltIn && vm.CanMoveList(c, 1))).ToList();
        var search = vm.SearchQuery;
        return new PanelDto("panel",
            new PillDto(vm.PillText, vm.PillFraction, vm.AllDone, vm.HasOverdue, vm.HasTopTask ? vm.TopTaskTitle : null,
                Hex(vm.TopTaskBrush)),
            new HeaderDto(vm.ScopeOutstanding, vm.ScopeOutstanding == 0),
            chips,
            vm.Filter.ToString(),
            new ScopeDto(vm.SelectedListId, vm.CanReorder),
            new QuickAddDto(vm.NewTitle, vm.NewPriority.ToString(), vm.ShowQuickAddList, vm.QuickAddListId, vm.QuickAddListName,
                Hex(vm.QuickAddListBrush)),
            vm.HasTypedDate ? vm.TypedDateText : null,
            new FooterDto(vm.FooterText, vm.ScopeFraction),
            vm.IsEmpty ? new EmptyDto(vm.EmptyTitle, vm.EmptyHint) : null,
            new SearchDto(vm.IsSearching, vm.SearchText),
            vm.Tasks.Select(t => Row(t, search)).ToList(),
            Bars(),
            Card());
    }

    private static RowDto Row(TaskItemViewModel t, string search)
    {
        bool playEnter = t.PlayEnter;
        t.PlayEnter = false; // read once, as TaskRow does
        return new RowDto(t.Id, t.Title, Marks(t.Title, search), t.IsCompleted, t.Priority.ToString(), t.ListName,
            Hex(t.ListBrush), t.ShowListName, t.ShowMetaLine, t.HasDue ? t.DueText : null, t.IsOverdue,
            t.HasSnooze ? t.SnoozeText : null, t.HasRepeat ? t.RepeatText : null, t.GroupHeading, playEnter, t.HasSteps,
            t.StepsLabel, t.StepsAutomationName, t.IsStepsExpanded,
            t.StepRows.Select(s => new StepDto(s.Id, s.Title, s.IsDone, Marks(s.Title, search))).ToList(),
            t.IsEditing ? Edit(t) : null);
    }

    private static List<RangeDto> Marks(string text, string query) =>
        query.Length == 0 ? [] : TaskSearch.Matches(text, query).Select(m => new RangeDto(m.Start, m.Length)).ToList();

    private static EditDto Edit(TaskItemViewModel t) => new(t.EditTitle, t.EditNotes,
        t.EditDate is { } d ? d.ToString("yyyy-MM-dd", System.Globalization.CultureInfo.InvariantCulture) : null, t.EditDateText,
        t.EditTime, t.EditPriority.ToString(), Choices(t.ListChoices),
        t.RepeatChoices.Select(r => new RepeatDto(r.Label, r.IsSelected)).ToList(),
        t.EditSteps.Select(s => new DraftDto(s.Id, s.Title, s.IsDone)).ToList(), t.EditError);

    private static List<ChoiceDto> Choices(IEnumerable<ListChoiceViewModel> choices) =>
        choices.Select(c => new ChoiceDto(c.Id, c.Name, Hex(c.Brush), c.IsSelected)).ToList();

    private BarsDto Bars()
    {
        var vm = _vm;
        FocusBarDto? focus = null;
        if (_focus.Session is { } s)
            focus = new FocusBarDto(s.TaskId, _focus.TaskTitle, _focus.ListId, s.IsPaused,
                new DateTimeOffset(DateTime.SpecifyKind(s.EndsUtc, DateTimeKind.Utc)).ToUnixTimeMilliseconds(),
                s.PausedLeft?.TotalSeconds ?? 0, s.PlannedMinutes);
        return new BarsDto(
            vm.HasUndo ? new UndoBarDto(vm.UndoText) : null,
            vm.HasNotice ? new NoticeBarDto(vm.NoticeText, vm.NoticeIsError, vm.HasNoticeAction ? vm.NoticeActionText : null) : null,
            vm.HasReminderBar ? new ReminderBarDto(vm.ReminderBarText, vm.ReminderBarCanDone, vm.ReminderBarCanSnooze) : null,
            focus);
    }

    private CardDto? Card()
    {
        var vm = _vm;
        if (!vm.HasOverlay) return null;
        return new CardDto(
            vm.ListEditor is { } e
                ? new ListEditorDto(e.Title, e.ConfirmText, e.Name, e.ColorHex,
                    e.Swatches.Select(s => new SwatchDto(s.Hex, s.IsSelected)).ToList(), e.Error)
                : null,
            vm.DeleteList is { } d
                ? new DeleteListDto(d.Question, d.HasTasks, d.MoveTasks, d.DeleteTasks, d.MoveText, d.DeleteText, Choices(d.Targets))
                : null,
            vm.Confirm is { } c ? new ConfirmDto(c.Title, c.Message, c.CancelText, c.ConfirmText, c.IsDestructive) : null,
            vm.Week is { } w
                ? new WeekDto(w.Title, w.Range, w.Headline, w.Excited, w.HasStreak ? w.StreakText : null,
                    w.HasFocus ? w.FocusText : null, w.HasNote ? w.Note : null, w.CanGoEarlier, w.CanGoLater,
                    w.Bars.Select(b => new WeekBarDto(b.Letter, b.Count, b.Height, b.IsToday, b.Label)).ToList())
                : null);
    }

    private static string Hex(Brush brush)
    {
        var c = ((SolidColorBrush)brush).Color;
        return $"#{c.R:X2}{c.G:X2}{c.B:X2}";
    }
}
