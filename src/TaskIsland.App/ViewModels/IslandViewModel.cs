using System.Collections.ObjectModel;
using System.Windows.Media;
using System.Windows.Threading;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.App.Controls;
using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.Core.Mascot;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.App.ViewModels;

/// <summary>
/// State behind the pill and the panel, working against the real repositories (PLAN.md sections 4 and 6.4). Every action
/// is awaited against the database first and the UI follows only on success; on failure the error is logged, the UI is
/// reloaded from the database (which reverts it) and an inline notice is shown. Operations run one at a time
/// (<see cref="RunAsync"/>), so the in-memory copy is always the database's.
/// </summary>
public sealed partial class IslandViewModel : ObservableObject, ITaskRowHost
{
    private static readonly Color AllColor = Color.FromRgb(0x2F, 0x8C, 0xFF);
    private static readonly Color TodayColor = Color.FromRgb(0xFF, 0x9F, 0x0A);
    private static readonly TimeSpan UndoTime = TimeSpan.FromSeconds(5);
    private static readonly TimeSpan NoticeTime = TimeSpan.FromSeconds(6);
    private static readonly TimeSpan SlideOutDelay = TimeSpan.FromSeconds(2);

    private readonly ITaskRepository _tasksRepo;
    private readonly ITodoListRepository _listsRepo;
    private readonly ISettingsStore _settingsStore;
    private readonly AppSettings _settings;
    private readonly IClock _clock;
    private readonly BackupService _backup;
    private readonly IActivityLog _activity;
    private readonly FocusService _focus;
    private readonly UpdateService _updates;
    private readonly ReactionDirector _director;
    private readonly SemaphoreSlim _gate = new(1, 1);
    private readonly TickStreak _streak = new();
    private readonly HashSet<long> _lingering = [];
    private readonly Dictionary<long, DispatcherTimer> _lingerTimers = [];
    private readonly DispatcherTimer _undoTimer, _noticeTimer, _dueRefresh;
    private List<TodoList> _lists = [];
    private List<TaskItem> _tasks = [];
    private Dictionary<long, TaskItem> _tasksById = [];
    private readonly List<(string Text, List<long> Ids)> _undoBatches = [];
    private DateTime _lastDay;
    private bool _internalSelect;

    public IslandViewModel(ITaskRepository tasks, ITodoListRepository lists, ISettingsStore settingsStore,
        AppSettings settings, IClock clock, BackupService backup, ReactionDirector director, IActivityLog activity, FocusService focus, UpdateService updates)
    {
        _tasksRepo = tasks;
        _listsRepo = lists;
        _settingsStore = settingsStore;
        _settings = settings;
        _clock = clock;
        _backup = backup;
        _director = director;
        _activity = activity;
        _focus = focus;
        _updates = updates;
        _filter = settings.CurrentFilter;
        _selectedListId = settings.SelectedListId;
        _quickAddListId = settings.DefaultListId;
        Chips.Add(new ListChipViewModel(0, "All", AllColor) { IsSelected = _selectedListId == 0 });
        // Today is a view, not a list: it sits right after All and has its own colour.
        Chips.Add(new ListChipViewModel(TaskScope.TodayId, "Today", TodayColor) { ColorHex = "#FF9F0A", IsSelected = _selectedListId == TaskScope.TodayId });
        _lastDay = _clock.Now.Date;
        _undoTimer = OneShot(UndoTime, () => _ = ExpireUndoAsync());
        _noticeTimer = OneShot(NoticeTime, HideNotice);
        // Replaced by the real interval as soon as the first reload counts the tasks; a sane one-shot until then.
        _dueRefresh = OneShot(TimeSpan.FromMinutes(1), RefreshTimeSensitiveState);
    }

    public ObservableCollection<ListChipViewModel> Chips { get; } = [];
    public ObservableCollection<TaskItemViewModel> Tasks { get; } = [];

    /// <summary>Raised when Add is pressed with an empty title (the view shakes the input).</summary>
    public event EventHandler? AddRejected;

    /// <summary>Raised after every reload with the active (not deleted) tasks of all lists; reminders recompute from it.</summary>
    public event Action<IReadOnlyList<TaskItem>>? DataChanged;

    /// <summary>Raised once when the local date changes while the app runs (midnight or a clock change).</summary>
    public event Action? DayChanged;

    [ObservableProperty] private TaskFilter _filter;
    [ObservableProperty] private long _selectedListId;
    [ObservableProperty] private string _newTitle = "";
    [ObservableProperty] private Priority _newPriority = Priority.Medium;
    [ObservableProperty] private long _quickAddListId;
    [ObservableProperty] private string _quickAddListName = "";
    [ObservableProperty] private Brush _quickAddListBrush = BrushCache.Frozen(AllColor, 1);

    // Selected-list scope (header badge, footer, progress bar, empty state)
    [ObservableProperty] private int _scopeOutstanding;
    [ObservableProperty] private string _footerText = "";
    [ObservableProperty] private double _scopeFraction;
    [ObservableProperty] private bool _isEmpty;
    [ObservableProperty] private string _emptyTitle = "";
    [ObservableProperty] private string _emptyHint = "";

    // Pill scope (PillCountScope)
    [ObservableProperty] private string _pillText = "";
    [ObservableProperty] private double _pillFraction;
    [ObservableProperty] private bool _allDone;
    [ObservableProperty] private bool _hasOverdue;
    [ObservableProperty] private bool _hasTopTask;
    [ObservableProperty] private string _topTaskTitle = "";
    [ObservableProperty] private Brush _topTaskBrush = BrushCache.Frozen(AllColor, 1);

    // Notices: Undo bar and inline messages above the footer
    [ObservableProperty] private bool _hasUndo;
    [ObservableProperty] private string _undoText = "";
    [ObservableProperty] private bool _hasNotice;
    [ObservableProperty] private string _noticeText = "";
    [ObservableProperty] private bool _noticeIsError;
    /// <summary>A notice may carry one link-style button ("See summary").</summary>
    [ObservableProperty] private string _noticeActionText = "";
    private Action? _noticeAction;
    public bool HasNoticeAction => NoticeActionText.Length > 0;
    partial void OnNoticeActionTextChanged(string value) => OnPropertyChanged(nameof(HasNoticeAction));

    /// <summary>In All lists and in Today a new task goes to the list picked on the quick-add chip.</summary>
    public bool ShowQuickAddList => SelectedListId <= 0;

    /// <summary>What the panel shows now: all lists, one list, or Today.</summary>
    private TaskScope Scope() => TaskScope.FromId(SelectedListId, _clock.Now);

    /// <summary>Dragging is allowed in the Active filter of a single list only (PLAN.md section 6.4).</summary>
    public bool CanReorder => Filter == TaskFilter.Active && SelectedListId > 0 && !IsSearching;

    /// <summary>The row whose edit form is open (only one at a time).</summary>
    public TaskItemViewModel? Editing { get; private set; }

    // ---- start-up and reload ----

    /// <summary>Loads lists and tasks. Soft-deleted rows left over from a previous run are removed for good first.</summary>
    public async Task InitializeAsync()
    {
        await _gate.WaitAsync();
        try
        {
            await _tasksRepo.PurgeDeletedAsync();
            await ReloadAsync();
        }
        finally
        {
            _gate.Release();
        }
    }

    private async Task ReloadAsync(RowLeave? leave = null, ISet<long>? enter = null)
    {
        _lists = (await _listsRepo.GetAllAsync()).ToList();
        _tasks = (await _tasksRepo.GetAllAsync()).ToList();
        _tasksById = _tasks.ToDictionary(t => t.Id);
        if (_lists.Count > 0 && _settings.DefaultListId != 0 && _lists.All(l => l.Id != _settings.DefaultListId))
            _settings.DefaultListId = _lists[0].Id;
        // Only a real list can be "gone"; Today (-1) and All (0) always exist.
        if (SelectedListId > 0 && _lists.All(l => l.Id != SelectedListId)) SelectListInternal(0);
        if (_lists.All(l => l.Id != QuickAddListId)) QuickAddListId = DefaultListId();
        RebuildChips();
        UpdateQuickAddList();
        RefreshCounts();
        await ReconcileAsync(leave, enter);
        RefreshReminderBar();
        DataChanged?.Invoke(_tasks);
    }

    /// <summary>
    /// Reloads lists and tasks after something outside the view model changed the data (Settings: list changes, import,
    /// restore, clear completed). <paramref name="reloadSettings"/> also re-reads the default list and the selection, which an
    /// import "Replace" or a restore changes in the database.
    /// </summary>
    public async Task RefreshAsync(bool reloadSettings = false)
    {
        await _gate.WaitAsync();
        try
        {
            CancelTransientUi();
            if (reloadSettings)
            {
                var fresh = await _settingsStore.LoadAsync();
                _settings.DefaultListId = fresh.DefaultListId;
                SelectListInternal(fresh.SelectedListId);
                QuickAddListId = DefaultListId();
            }
            await ReloadAsync();
        }
        finally
        {
            _gate.Release();
        }
    }

    /// <summary>Settings → Lists: the default list or the pill count scope changed.</summary>
    public async Task ListSettingsChangedAsync()
    {
        await _gate.WaitAsync();
        try
        {
            if (_lists.Any(l => l.Id == _settings.DefaultListId)) QuickAddListId = _settings.DefaultListId;
            RefreshCounts();
            UpdateQuickAddList();
        }
        finally
        {
            _gate.Release();
        }
    }

    /// <summary>Open task count per list id (Settings → Lists).</summary>
    public int TaskCount(long listId) => _tasks.Count(t => t.ListId == listId);

    /// <summary>Every task that is not deleted, as last loaded (reminders start from it).</summary>
    public IReadOnlyList<TaskItem> AllTasks => _tasks;

    /// <summary>Name of a list, or null when it no longer exists.</summary>
    public string? ListName(long listId) => _lists.FirstOrDefault(l => l.Id == listId)?.Name;

    /// <summary>A reminder was clicked: show that list (or All lists) in the Active view.</summary>
    public void ShowList(long? listId)
    {
        long id = listId is { } l && _lists.Any(x => x.Id == l) ? l : 0;
        if (Filter != TaskFilter.Active) Filter = TaskFilter.Active;
        if (SelectedListId != id) SelectedListId = id;
    }

    /// <summary>An unexpected error was caught by the global handler (PLAN.md section 7.10): a small notice and the Sad face.</summary>
    public void ReportUnexpectedError()
    {
        ShowNotice("Something went wrong. It was written to the log; your tasks are safe.", error: true);
        _director.Request(Reaction.Sad);
    }

    private long DefaultListId() =>
        _lists.Any(l => l.Id == _settings.DefaultListId) ? _settings.DefaultListId : _lists.Count > 0 ? _lists[0].Id : 0;

    /// <summary>
    /// Runs one operation at a time. A failure is logged, shown as an inline notice with the Sad face, and the UI is
    /// reloaded from the database, which reverts anything the failed action had changed on screen.
    /// </summary>
    private async Task<bool> RunAsync(string what, Func<Task> op)
    {
        await _gate.WaitAsync();
        try
        {
            HideNotice();
            await op();
            return true;
        }
        catch (Exception ex)
        {
            FileLogger.Error($"{what} failed", ex);
            ShowNotice(Friendly(ex, what), error: true);
            _director.Request(Reaction.Sad);
            try { await ReloadAsync(); }
            catch (Exception ex2) { FileLogger.Error("reload after a failure also failed", ex2); }
            return false;
        }
        finally
        {
            _gate.Release();
        }
    }

    /// <summary>Messages written for the user (validation in the repositories) pass through; anything else gets a plain sentence.</summary>
    private static string Friendly(Exception ex, string what) =>
        ex is ArgumentException or InvalidOperationException && !ex.Message.Contains("SQLite", StringComparison.OrdinalIgnoreCase)
            ? ex.Message
            : $"Couldn't {what}. Nothing was changed.";

    // ---- filter and list selection ----

    partial void OnFilterChanged(TaskFilter value)
    {
        _settings.CurrentFilter = value;
        OnPropertyChanged(nameof(CanReorder));
        _ = PersistAsync(AppSettings.Keys.CurrentFilter, value.ToString());
        CancelAllLingering();
        _ = RunAsync("show that view", () => { RefreshCounts(); return ReconcileAsync(); });
    }

    partial void OnSelectedListIdChanged(long value)
    {
        _settings.SelectedListId = value;
        OnPropertyChanged(nameof(ShowQuickAddList));
        OnPropertyChanged(nameof(CanReorder));
        foreach (var chip in Chips) chip.IsSelected = chip.Id == value;
        UpdateTyped();
        if (IsSearching) EndSearchCore();   // picking a list or Today ends the search (the reconcile below shows it)
        if (_internalSelect) return;
        _ = PersistAsync(AppSettings.Keys.SelectedListId, value.ToString());
        CancelAllLingering();
        _ = RunAsync("show that list", () => { RefreshCounts(); return ReconcileAsync(); });
    }

    /// <summary>Changes the selection from inside an operation (which already holds the gate).</summary>
    private void SelectListInternal(long id)
    {
        _internalSelect = true;
        SelectedListId = id;
        _internalSelect = false;
        _ = PersistAsync(AppSettings.Keys.SelectedListId, id.ToString());
    }

    private async Task PersistAsync(string key, string value)
    {
        try { await _settingsStore.SetAsync(key, value); }
        catch (Exception ex) { FileLogger.Warn($"could not save setting {key}: {ex.Message}"); }
    }

    [RelayCommand]
    private void SelectList(ListChipViewModel? chip)
    {
        if (chip is not null) SelectedListId = chip.Id;
    }

    /// <summary>
    /// Ctrl+0 shows All lists; Ctrl+1…9 the first to ninth real list (Today sits between, so digit 1 is Chips[2]).
    /// Ctrl+D shows Today.
    /// </summary>
    public void SelectChipAt(int digit)
    {
        int index = digit == 0 ? 0 : digit + 1;
        if (index >= 0 && index < Chips.Count) SelectedListId = Chips[index].Id;
    }

    public void SelectToday() => SelectedListId = TaskScope.TodayId;

    public void SelectNextChip(int step)
    {
        int i = Chips.ToList().FindIndex(c => c.Id == SelectedListId);
        if (i < 0) i = 0;
        SelectedListId = Chips[((i + step) % Chips.Count + Chips.Count) % Chips.Count].Id;
    }

    [RelayCommand]
    private void SetFilter(string? name)
    {
        if (Enum.TryParse<TaskFilter>(name, out var f)) Filter = f;
    }

    // ---- quick add ----

    /// <summary>Quick-add chip: High → Medium → Low → High.</summary>
    [RelayCommand]
    private void CyclePriority() => NewPriority = NewPriority switch
    {
        Priority.High => Priority.Medium,
        Priority.Medium => Priority.Low,
        _ => Priority.High,
    };

    [RelayCommand]
    private void SetPriority(Priority priority) => NewPriority = priority;

    public void SetQuickAddList(long id)
    {
        QuickAddListId = id;
        UpdateQuickAddList();
    }

    private void UpdateQuickAddList()
    {
        var l = _lists.FirstOrDefault(x => x.Id == QuickAddListId);
        if (l is null) return;
        QuickAddListName = l.Name;
        QuickAddListBrush = BrushCache.Frozen(BrushCache.Parse(l.ColorHex), 1);
    }

    partial void OnNewTitleChanged(string value)
    {
        if (value.Length > 0) _director.Keep(Reaction.Focused);
        else { _ignoreTyped = false; _ignoreTodayDefault = false; }
        UpdateTyped();
    }

    // ---- dates typed into the add box ("Call supplier tomorrow 3pm") ----

    private bool _ignoreTyped;
    /// <summary>The cross was pressed in Today: this one task gets no date at all.</summary>
    private bool _ignoreTodayDefault;
    [ObservableProperty] private bool _hasTypedDate;
    [ObservableProperty] private string _typedDateText = "";

    /// <summary>What the add box understands from the text right now (nothing after the owner pressed the cross).</summary>
    private QuickAddResult Typed(string text) => _ignoreTyped ? QuickAddResult.None(text) : QuickAddParser.Parse(text, _clock.Now);

    /// <summary>A task added in Today without a typed date is due today (the preview line says "Today"; the cross removes it).</summary>
    private bool TodayDefaultApplies(QuickAddResult typed) =>
        SelectedListId == TaskScope.TodayId && !_ignoreTodayDefault && typed.Due is null && NewTitle.Trim().Length > 0;

    private void UpdateTyped()
    {
        var typed = Typed(NewTitle);
        if (TodayDefaultApplies(typed))
        {
            HasTypedDate = true;
            TypedDateText = "Today";
            return;
        }
        HasTypedDate = typed.Matched;
        TypedDateText = typed is { Matched: true, Due: { } due }
            ? DueLabel.Format(due, typed.HasTime, isCompleted: true, _clock.Now)   // "completed" only hides the Overdue prefix
              + (typed.Repeat is { } rule ? " · " + RepeatRules.Label(rule) : "")
            : "";
    }

    /// <summary>The cross on the preview line: keep the words as typed, no date.</summary>
    [RelayCommand]
    private void IgnoreTypedDate()
    {
        _ignoreTyped = true;
        _ignoreTodayDefault = true;
        UpdateTyped();
    }

    [RelayCommand(AllowConcurrentExecutions = true)]
    private async Task AddAsync()
    {
        var typedText = NewTitle.Trim();
        if (typedText.Length == 0)
        {
            AddRejected?.Invoke(this, EventArgs.Empty);
            return;
        }
        var typed = Typed(typedText);
        var title = typed.Matched ? typed.Title : typedText;
        if (title.Length > TaskItem.MaxTitleLength) title = title[..TaskItem.MaxTitleLength];
        // In Today a task without a typed date is due today (no time).
        DateTime? due = typed.Due;
        bool hasTime = typed.HasTime;
        if (TodayDefaultApplies(typed)) { due = _clock.Now.Date; hasTime = false; }
        long listId = SelectedListId > 0 ? SelectedListId : QuickAddListId;
        var priority = NewPriority;
        await RunAsync("add the task", async () =>
        {
            if (_lists.All(l => l.Id != listId))
                throw new InvalidOperationException("That list no longer exists. Pick another list.");
            var added = await _tasksRepo.AddAsync(listId, title, priority, due, hasTime, null, typed.Repeat);
            if (NewTitle.Trim() == typedText) NewTitle = "";
            await ReloadAsync(enter: new HashSet<long> { added.Id });
            _director.Request(Reaction.Wink);
            // Added to a place this view does not show (a later date in Today): say where it went.
            if (!IsSearching && _tasksById.TryGetValue(added.Id, out var stored) && !InScope(stored))
                ShowNotice("Added to " + WhereText(stored), error: false);
        });
    }

    // ---- ticking, with the 2 s slide-out ----

    void ITaskRowHost.RowCompletedChanged(TaskItemViewModel row) => _ = ToggleAsync(row, row.IsCompleted);

    private async Task ToggleAsync(TaskItemViewModel row, bool completed)
    {
        bool ok = await RunAsync(completed ? "tick the task" : "untick the task",
            () => TickCoreAsync(row.Id, row.Priority == Priority.High, completed));
        if (!ok) row.SetCompletedSilently(!completed);
    }

    /// <summary>
    /// The one tick path (the checkbox and the reminder's Done button both use it): database, 2 s linger, reload, the
    /// face reaction and the "Next: ..." notice. Call it inside <see cref="RunAsync"/>.
    /// </summary>
    private async Task TickCoreAsync(long id, bool high, bool completed)
    {
        var tick = await _tasksRepo.SetCompletedAsync(id, completed);
        if (!completed) _streak.Undo();

        // Does the row still belong in this view? If not it lingers for 2 s (tick + strikethrough), then slides out.
        // In search results a ticked row stays where it is (no linger); the results hold open and completed tasks.
        bool belongs = IsSearching || Filter == TaskFilter.All || (Filter == TaskFilter.Active) == !completed;
        if (belongs) CancelLinger(id);
        else if (_settings.CompletedFadeOut) StartLinger(id);
        else CancelLinger(id);

        // The next task of a repeating one slides in by itself (it is not the ticked row, which lingers for 2 s).
        await ReloadAsync(enter: tick.NextTaskId is { } next ? new HashSet<long> { next } : null);
        if (completed) ReactToTick(high);
        if (tick.NextDue is { } nextDue)
            ShowNotice("Next: " + DueLabel.Format(nextDue, tick.NextHasTime, false, _clock.Now), error: false);
        else if (tick.NextRemoved)
            ShowNotice("The next one was removed", error: false);
    }

    private void ReactToTick(bool high)
    {
        bool streak = _streak.Record(_clock.UtcNow);
        var reaction = ScopeOutstanding == 0 ? Reaction.Excited
            : high || streak ? Reaction.Love
            : Reaction.Happy;
        _director.Request(reaction);
    }

    private bool InScope(TaskItem t) => Scope().Contains(t);

    /// <summary>"Personal, due Fri": where a task went when it leaves the view.</summary>
    private string WhereText(TaskItem t)
    {
        string list = ListName(t.ListId) ?? "that list";
        if (t.DueDate is not { } due) return list;
        string text = DueLabel.Format(due, t.DueHasTime, isCompleted: true, _clock.Now);
        return $"{list}, due {(text is "Tomorrow" or "Today" or "Yesterday" ? text.ToLowerInvariant() : text)}";
    }

    private void StartLinger(long id)
    {
        _lingering.Add(id);
        if (_lingerTimers.TryGetValue(id, out var old)) old.Stop();
        var timer = OneShot(SlideOutDelay, () => _ = FinishLingerAsync(id));
        _lingerTimers[id] = timer;
        timer.Start();
    }

    private void CancelLinger(long id)
    {
        _lingering.Remove(id);
        if (_lingerTimers.Remove(id, out var t)) t.Stop();
    }

    private void CancelAllLingering()
    {
        foreach (var t in _lingerTimers.Values) t.Stop();
        _lingerTimers.Clear();
        _lingering.Clear();
    }

    private async Task FinishLingerAsync(long id)
    {
        await RunAsync("update the list", async () =>
        {
            if (!_lingering.Remove(id)) return; // cancelled meanwhile
            _lingerTimers.Remove(id);
            await ReconcileAsync(RowLeave.SlideOut);
        });
    }

    // ---- delete and Undo ----

    async Task ITaskRowHost.DeleteAsync(TaskItemViewModel row)
    {
        await RunAsync("delete the task", async () =>
        {
            if (Editing == row) CancelEditCore(row);
            await _tasksRepo.SoftDeleteAsync(row.Id);
            CancelLinger(row.Id);
            await ReloadAsync(leave: RowLeave.Delete);
            ShowUndo("Task deleted", [row.Id]);
        });
    }

    // Every delete in the 5 s window is its own batch: Undo brings back the newest one, an earlier one stays undoable
    // until the timer ends (the timer restarts with each delete).
    private void ShowUndo(string text, List<long> ids)
    {
        _undoBatches.Add((text, ids));
        UndoText = text;
        HasUndo = true;
        _undoTimer.Stop();
        _undoTimer.Start();
    }

    [RelayCommand(AllowConcurrentExecutions = true)]
    private async Task UndoAsync()
    {
        _undoTimer.Stop();
        if (_undoBatches.Count == 0) { HasUndo = false; return; }
        var ids = _undoBatches[^1].Ids;
        _undoBatches.RemoveAt(_undoBatches.Count - 1);
        if (_undoBatches.Count > 0)
        {
            UndoText = _undoBatches[^1].Text;   // the previous delete can still be undone
            _undoTimer.Start();
        }
        else HasUndo = false;
        if (ids.Count == 0) return;
        await RunAsync("restore the tasks", async () =>
        {
            foreach (var id in ids) await _tasksRepo.RestoreAsync(id);
            await ReloadAsync(enter: ids.ToHashSet());
        });
    }

    /// <summary>The 5 s are over: the deleted tasks go for good.</summary>
    private async Task ExpireUndoAsync()
    {
        HasUndo = false;
        _undoBatches.Clear();
        await RunAsync("remove the deleted tasks", () => _tasksRepo.PurgeDeletedAsync());
    }

    /// <summary>Drops the Undo bar without restoring anything (the whole database was replaced or reset).</summary>
    public void CancelUndo()
    {
        _undoTimer.Stop();
        _undoBatches.Clear();
        HasUndo = false;
    }

    // ---- clear completed (Settings -> Data) ----

    /// <summary>Completed tasks in all lists.</summary>
    public int CompletedCount => _tasks.Count(t => t.IsCompleted);

    /// <summary>Settings -> Data -> Clear completed tasks (after its own confirmation): all lists, with the Undo bar.</summary>
    public async Task<int> ClearAllCompletedAsync()
    {
        int cleared = 0;
        await RunAsync("clear the completed tasks", async () =>
        {
            var ids = _tasks.Where(t => t.IsCompleted).Select(t => t.Id).ToList();
            cleared = await _tasksRepo.ClearCompletedAsync();
            await ReloadAsync(leave: RowLeave.SlideOut);
            if (cleared > 0) ShowUndo(cleared == 1 ? "1 completed task cleared" : $"{cleared} completed tasks cleared", ids);
        });
        return cleared;
    }

    // ---- clear completed ----

    [RelayCommand]
    private void ClearCompleted()
    {
        if (IsSearching)
        {
            ShowNotice("Close the search first, then clear completed tasks.", error: false);
            return;
        }
        var done = _tasks.Where(t => t.IsCompleted && InScope(t)).ToList();
        if (done.Count == 0)
        {
            ShowNotice("No completed tasks to clear.", error: false);
            return;
        }
        string where = SelectedListId == TaskScope.TodayId ? "finished today"
            : SelectedListId == 0 ? "in all lists" : $"in {_lists.FirstOrDefault(l => l.Id == SelectedListId)?.Name}";
        Confirm = new ConfirmViewModel(
            "Clear completed tasks?",
            $"{done.Count} completed {(done.Count == 1 ? "task" : "tasks")} {where} will be removed. You can undo this for 5 seconds.",
            "Clear", isDestructive: true, ClearCompletedCoreAsync);
    }

    private async Task ClearCompletedCoreAsync()
    {
        var ids = _tasks.Where(t => t.IsCompleted && InScope(t)).Select(t => t.Id).ToList();
        await RunAsync("clear the completed tasks", async () =>
        {
            // Today clears exactly the rows it shows; a list or All lists clears by list.
            int n = SelectedListId == TaskScope.TodayId
                ? await _tasksRepo.ClearCompletedAsync(ids)
                : await _tasksRepo.ClearCompletedAsync(SelectedListId == 0 ? (long?)null : SelectedListId);
            await ReloadAsync(leave: RowLeave.SlideOut);
            if (n > 0) ShowUndo(n == 1 ? "1 completed task cleared" : $"{n} completed tasks cleared", ids);
        });
    }

    // ---- inline edit ----

    void ITaskRowHost.BeginEdit(TaskItemViewModel row)
    {
        if (Editing is { } other && other != row) CancelEditCore(other);
        Editing = row;
        row.StartEdit(_lists);
        _director.Keep(Reaction.Focused);
    }

    void ITaskRowHost.CancelEdit(TaskItemViewModel row) => CancelEditCore(row);

    private void CancelEditCore(TaskItemViewModel row)
    {
        row.EndEdit();
        if (Editing == row) Editing = null;
    }

    /// <summary>Esc / collapse: drops an open edit form and any dialog card without saving.</summary>
    public void CancelTransientUi()
    {
        if (Editing is { } r) CancelEditCore(r);
        Week = null;
        ListEditor = null;
        DeleteList = null;
        Confirm = null;
    }

    async Task ITaskRowHost.SaveEditAsync(TaskItemViewModel row)
    {
        var title = row.EditTitle.Trim();
        if (title.Length is < 1 or > TaskItem.MaxTitleLength)
        {
            row.EditError = $"The title must be 1 to {TaskItem.MaxTitleLength} characters.";
            return;
        }
        var notes = row.EditNotes.Trim();
        if (notes.Length > TaskItem.MaxDescriptionLength)
        {
            row.EditError = $"Notes can be at most {TaskItem.MaxDescriptionLength} characters.";
            return;
        }
        var dueError = DueInput.Compose(row.EditDate, row.EditTime, out var due, out var hasTime);
        if (dueError is not null)
        {
            row.EditError = dueError;
            return;
        }

        if (row.EditRepeat is not null && due is null)
        {
            row.EditError = "A repeating task needs a due date.";
            return;
        }

        var steps = row.StepsToSave();
        if (steps.Any(st => st.Title.Length > TaskStep.MaxStepLength))
        {
            row.EditError = $"A step can be at most {TaskStep.MaxStepLength} characters.";
            return;
        }

        bool saved = await RunAsync("save the task", async () =>
        {
            var item = row.Model.Clone();
            bool priorityChanged = item.Priority != row.EditPriority;
            bool listChanged = item.ListId != row.EditListId;
            item.Title = title;
            item.Description = notes.Length == 0 ? null : notes;
            item.Priority = row.EditPriority;
            item.ListId = row.EditListId;
            item.DueDate = due;
            item.DueHasTime = hasTime;
            item.RepeatRule = row.EditRepeat;
            if (_lists.All(l => l.Id != item.ListId))
                throw new InvalidOperationException("That list no longer exists. Pick another list.");

            await _tasksRepo.UpdateAsync(item, steps);
            CancelEditCore(row);
            // A different single list is on screen: the row slides out after saving. A new priority fades the row in at its new place.
            if (priorityChanged && !listChanged) row.PlayEnter = true;
            await ReloadAsync(leave: RowLeave.SlideOut);
            if (!IsSearching && !InScope(item)) ShowNotice("Moved to " + WhereText(item), error: false);
        });
        if (!saved && row.IsEditing) row.EditError = NoticeText;
    }

    // ---- reorder (drag, or Alt+Up / Alt+Down) ----

    /// <summary>Ids of the rows shown in this row's (list, priority) group, top to bottom.</summary>
    public List<long> GroupIds(long listId, Priority priority) =>
        Tasks.Where(r => r.ListId == listId && r.Priority == priority && !r.Model.IsCompleted).Select(r => r.Id).ToList();

    public Task MoveAsync(TaskItemViewModel row, int insertIndex)
    {
        var ids = GroupIds(row.ListId, row.Priority);
        var order = ReorderRules.Move(ids, row.Id, insertIndex);
        return order is null ? Task.CompletedTask : ApplyOrderAsync(row.ListId, row.Priority, order);
    }

    Task ITaskRowHost.StepAsync(TaskItemViewModel row, int direction)
    {
        if (!CanReorder) return Task.CompletedTask;
        var order = ReorderRules.Step(GroupIds(row.ListId, row.Priority), row.Id, direction);
        return order is null ? Task.CompletedTask : ApplyOrderAsync(row.ListId, row.Priority, order);
    }

    private Task ApplyOrderAsync(long listId, Priority priority, IReadOnlyList<long> visibleOrder) =>
        RunAsync("reorder the tasks", async () =>
        {
            // The visible tasks get the new order; the group's other tasks (done ones) follow in their old order.
            var rest = _tasks.Where(t => t.ListId == listId && t.Priority == priority && !visibleOrder.Contains(t.Id))
                .OrderBy(t => t.SortOrder).ThenBy(t => t.Id).Select(t => t.Id);
            await _tasksRepo.ReorderAsync(listId, priority, visibleOrder.Concat(rest).ToList());
            await ReloadAsync();
        });

    void ITaskRowHost.NoteTyping() => _director.Keep(Reaction.Focused);

    // ---- steps under a row ----

    private readonly HashSet<long> _stepsUnfolded = [];

    bool ITaskRowHost.AreStepsUnfolded(long taskId) => _stepsUnfolded.Contains(taskId);

    void ITaskRowHost.SetStepsUnfolded(long taskId, bool unfolded)
    {
        if (unfolded) _stepsUnfolded.Add(taskId); else _stepsUnfolded.Remove(taskId);
    }

    /// <summary>Saves one ticked step and refreshes just that row (no reload, so an unfolded list stays as it is).</summary>
    async Task ITaskRowHost.SetStepDoneAsync(TaskItemViewModel row, StepRowViewModel step)
    {
        bool done = step.IsDone;
        bool saved = await RunAsync("save the step", async () =>
        {
            await _tasksRepo.SetStepDoneAsync(step.Id, done);
            row.ApplyStepDone(step.Id, done);
        });
        if (!saved) step.SetDoneSilently(!done);
    }

    // ---- one-shot notices ----

    private void ShowNotice(string text, bool error, string? actionText = null, Action? action = null)
    {
        NoticeText = text;
        NoticeIsError = error;
        NoticeActionText = actionText ?? "";
        _noticeAction = action;
        HasNotice = true;
        _noticeTimer.Stop();
        _noticeTimer.Start();
    }

    private void HideNotice()
    {
        _noticeTimer.Stop();
        HasNotice = false;
        _noticeAction = null;
    }

    [RelayCommand]
    private void DismissNotice() => HideNotice();

    private static DispatcherTimer OneShot(TimeSpan interval, Action tick)
    {
        var t = new DispatcherTimer(DispatcherPriority.Normal) { Interval = interval };
        t.Tick += (_, _) => { t.Stop(); tick(); };
        return t;
    }

    // ---- reconciling the visible rows with the data ----

    /// <summary>The tasks to show now. A row that was just ticked (or unticked) stays for its 2 s even though it no longer matches.</summary>
    private IReadOnlyList<TaskItem> VisibleTasks()
    {
        if (IsSearching) return SearchRows();   // every list, open first, then completed
        var scope = Scope();
        if (_lingering.Count == 0) return TaskSorter.Apply(_tasks, Filter, scope, _lists);
        var projected = _tasks.Select(t =>
        {
            if (!_lingering.Contains(t.Id)) return t;
            var c = t.Clone();
            c.IsCompleted = Filter != TaskFilter.Active;
            c.CompletedAt ??= c.UpdatedAt;
            return c;
        });
        return TaskSorter.Apply(projected, Filter, scope, _lists).Select(t => _tasksById[t.Id]).ToList();
    }

    /// <summary>
    /// Makes <see cref="Tasks"/> match the data with the fewest changes: rows that left animate out first, new rows are
    /// inserted, moved rows are moved, the rest are updated in place (so animations on them are not interrupted).
    /// </summary>
    private async Task ReconcileAsync(RowLeave? leave = null, ISet<long>? enter = null)
    {
        var nowLocal = _clock.Now;
        var listsById = _lists.ToDictionary(l => l.Id);
        bool showList = SelectedListId <= 0 || IsSearching;
        var desired = VisibleTasks();
        var wanted = desired.Select(t => t.Id).ToHashSet();

        var gone = Tasks.Where(r => !wanted.Contains(r.Id)).ToList();
        if (gone.Count > 0)
        {
            if (leave is { } kind && !(MotionPolicy.Current?.IsReduced ?? true))
                await Task.WhenAll(gone.Select(r => r.PlayLeaveAsync(kind)));
            foreach (var r in gone) Tasks.Remove(r);
        }

        var rows = Tasks.ToDictionary(r => r.Id);
        for (int i = 0; i < desired.Count; i++)
        {
            var t = desired[i];
            listsById.TryGetValue(t.ListId, out var list);
            if (i < Tasks.Count && Tasks[i].Id == t.Id)
            {
                Tasks[i].Update(t, list, showList, nowLocal);
                continue;
            }
            if (rows.TryGetValue(t.Id, out var existing))
            {
                // A moved row gets a new view model: WPF keeps one UI Automation node per item, and that node goes stale
                // when the same item is given a new container (screen readers would then see an empty row).
                bool priorityChanged = existing.Priority != t.Priority;
                Tasks.RemoveAt(Tasks.IndexOf(existing));
                var moved = new TaskItemViewModel(t, list, showList, nowLocal, this) { PlayEnter = priorityChanged };
                Tasks.Insert(i, moved);
                rows[t.Id] = moved;
            }
            else
            {
                var row = new TaskItemViewModel(t, list, showList, nowLocal, this);
                if (enter?.Contains(t.Id) == true) row.PlayEnter = true;
                Tasks.Insert(i, row);
                rows[t.Id] = row;
            }
        }

        bool today = SelectedListId == TaskScope.TodayId;
        if (!IsSearching) _searchFound = _searchShown = desired.Count;
        if (IsSearching)
        {
            EmptyTitle = _activeQuery.Length == 0 ? "Search all lists" : "Nothing found";
            EmptyHint = _activeQuery.Length == 0 ? "Words from a title or notes" : "Try fewer or other words";
            FooterText = FoundText();
        }
        else
        EmptyTitle = today ? (Filter == TaskFilter.Completed ? "Nothing finished yet today" : "Nothing due today")
            : Filter == TaskFilter.Completed ? "Nothing completed yet." : $"All done in {ScopeName()}";
        if (!IsSearching)
            EmptyHint = today ? (Filter == TaskFilter.Completed ? "" : "Enjoy your day")
                : Filter == TaskFilter.Completed ? "" : "Add something new above.";
        IsEmpty = Tasks.Count == 0;
        ApplyHeadings();
        foreach (var r in Tasks) r.HighlightQuery = SearchQuery;
    }

    /// <summary>"Overdue" / "Today" above the first row of each group, only in Today with the Active filter.</summary>
    private void ApplyHeadings()
    {
        bool on = SelectedListId == TaskScope.TodayId && Filter == TaskFilter.Active && !IsSearching;
        string? previous = null;
        foreach (var r in Tasks)
        {
            string group = on ? (r.IsOverdue ? "Overdue" : "Today") : "";
            r.GroupHeading = on && group != previous ? group : "";
            previous = group;
        }
    }

    private string ScopeName() =>
        SelectedListId == TaskScope.TodayId ? "Today"
        : SelectedListId > 0 && _lists.FirstOrDefault(l => l.Id == SelectedListId) is { } l ? l.Name : "all lists";

    /// <summary>
    /// Recomputes everything that depends on the clock: the rows' due labels and overdue styling, the counts and the
    /// pill's overdue dot (PLAN.md section 6.4). The timer stops at each change point rather than polling; this is also
    /// called after a wake or a clock change so a missed tick cannot leave the labels stale.
    /// </summary>
    public void RefreshTimeSensitiveState()
    {
        var nowLocal = _clock.Now;
        foreach (var row in Tasks) row.UpdateDue(nowLocal);
        ApplyHeadings();
        RefreshCounts();

        // Today depends on the date and on which tasks are late (late ones come first): when the rows should be another set
        // or order now (midnight, a task became late), reconcile them. Nothing happens when they are already right.
        if (SelectedListId == TaskScope.TodayId && !Tasks.Select(r => r.Id).SequenceEqual(VisibleTasks().Select(t => t.Id)))
            _ = RunAsync("refresh Today", () => ReconcileAsync());

        if (nowLocal.Date != _lastDay)
        {
            _lastDay = nowLocal.Date;
            DayChanged?.Invoke();
        }
    }

    /// <summary>Arms the one-shot refresh for the next due moment or the next local midnight, whichever is first.</summary>
    private void ArmDueRefresh(DateTime nowLocal)
    {
        _dueRefresh.Stop();
        var wait = DueRefresh.NextMoment(_tasks, nowLocal) - nowLocal;
        if (wait <= TimeSpan.Zero) wait = TimeSpan.FromMilliseconds(250);
        _dueRefresh.Interval = wait;
        _dueRefresh.Start();
    }

    private void RefreshCounts()
    {
        var nowLocal = _clock.Now;
        var scope = Scope();
        var s = TaskStats.Compute(_tasks, scope);
        ScopeOutstanding = s.Outstanding;
        ScopeFraction = s.Total == 0 ? 0 : s.Percent / 100.0;
        FooterText = IsSearching ? FoundText() : $"{s.Total} total · {s.Completed} done · {s.Percent}%";

        foreach (var chip in Chips)
            chip.Count = TaskStats.Compute(_tasks,
                chip.IsAll ? TaskScope.All : chip.IsToday ? TaskScope.Today(nowLocal) : TaskScope.List(chip.Id)).Outstanding;

        var pillScope = _settings.PillCountScope switch
        {
            PillCountScope.SelectedList => scope,
            PillCountScope.Today => TaskScope.Today(nowLocal),
            _ => TaskScope.All,
        };
        var p = TaskStats.Compute(_tasks, pillScope);
        AllDone = p.Outstanding == 0;
        PillText = p.Outstanding switch { 0 => "All done", 1 => "1 task", var n => $"{n} tasks" };
        PillFraction = p.Total == 0 ? 1 : p.Percent / 100.0;

        var active = TaskSorter.Apply(_tasks, TaskFilter.Active, pillScope, _lists);
        HasOverdue = active.Any(t => t.DueDate is { } d && DueLabel.IsOverdue(d, t.DueHasTime, false, nowLocal));
        var top = active.FirstOrDefault();
        HasTopTask = top is not null;
        TopTaskTitle = top?.Title ?? "";
        if (top is not null && _lists.FirstOrDefault(l => l.Id == top.ListId) is { } tl)
            TopTaskBrush = BrushCache.Frozen(BrushCache.Parse(tl.ColorHex), 1);

        ArmDueRefresh(nowLocal);
    }
}
