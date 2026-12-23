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
    /// <summary>What each watched list held last: a cleared list does not say what it lost.</summary>
    private readonly Dictionary<object, HashSet<object>> _watchedLists = new(ReferenceEqualityComparer.Instance);
    /// <summary>The parts of the open card.</summary>
    private object[] _card = [];
    private string _lastPanel = "";

    /// <summary>Subscribes before the first load, so no row is missed.</summary>
    private void HookPanel()
    {
        Watch(_vm);
        Watch(_vm.Chips);
        Watch(_vm.Tasks);
        _focus.Changed += () => _dirty = true;
        _updates.Changed += () => _dirty = true;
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
        if (item is TaskItemViewModel row)
        {
            row.LeaveHandler = kind => LeaveAsync(row, kind);
            foreach (var part in Parts(row)) Watch(part);
        }
        if (item is not INotifyCollectionChanged c || _watchedLists.ContainsKey(c)) return;
        var items = Items(c);
        _watchedLists[c] = items;
        c.CollectionChanged += CollectionChanged;
        foreach (var one in items) Watch(one);
    }

    private void Unwatch(object item)
    {
        if (item is INotifyPropertyChanged p && _watched.Remove(p)) p.PropertyChanged -= Changed;
        if (item is TaskItemViewModel row)
        {
            row.LeaveHandler = null;
            foreach (var part in Parts(row)) Unwatch(part);
        }
        if (item is not INotifyCollectionChanged c || !_watchedLists.Remove(c, out var items)) return;
        c.CollectionChanged -= CollectionChanged;
        foreach (var one in items) Unwatch(one);
    }

    private static object[] Parts(TaskItemViewModel row) => [row.StepRows, row.EditSteps, row.ListChoices, .. row.RepeatChoices];

    private static HashSet<object> Items(object list) =>
        new(((System.Collections.IEnumerable)list).Cast<object>(), ReferenceEqualityComparer.Instance);

    private void CollectionChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        _dirty = true;
        if (e.Action == NotifyCollectionChangedAction.Move || sender is null || !_watchedLists.TryGetValue(sender, out var had)) return;
        if (e.Action == NotifyCollectionChangedAction.Reset)
        {
            var now = Items(sender);
            _watchedLists[sender] = now;
            foreach (var gone in had.Where(o => !now.Contains(o))) Unwatch(gone);
            foreach (var item in now) Watch(item);
            return;
        }
        foreach (var old in e.OldItems ?? Array.Empty<object>())
            if (had.Remove(old!)) Unwatch(old!);
        foreach (var item in e.NewItems ?? Array.Empty<object>())
            if (had.Add(item!)) Watch(item!);
    }

    /// <summary>Watches the card that is open now and lets go of the one before it.</summary>
    private void WatchCard()
    {
        object?[] parts =
        [
            _vm.ListEditor, _vm.ListEditor?.Swatches, _vm.DeleteList, _vm.DeleteList?.Targets, _vm.Week, _vm.Week?.Bars,
        ];
        object[] now = [.. parts.OfType<object>()];
        foreach (var gone in _card.Where(o => !now.Contains(o, ReferenceEqualityComparer.Instance))) Unwatch(gone);
        _card = now;
        foreach (var part in now) Watch(part);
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
                Hex(vm.TopTaskBrush), _updates.Offered?.Version.ToString(3)),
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
                s.PausedLeft?.TotalSeconds ?? 0, s.PlannedMinutes,
                s.MinutesLeft(DateTime.UtcNow), s.Fraction(DateTime.UtcNow), FocusWords.Left(s.MinutesLeft(DateTime.UtcNow), s.IsPaused));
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
