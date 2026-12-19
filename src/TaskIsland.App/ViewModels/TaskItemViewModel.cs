using System.Collections.ObjectModel;
using System.Globalization;
using System.Windows.Media;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>How a row leaves the list: collapses and fades (deleted) or slides out (filtered away, moved to another list).</summary>
public enum RowLeave { Delete, SlideOut }

/// <summary>What a row needs from the view model that owns it.</summary>
public interface ITaskRowHost
{
    bool CanReorder { get; }
    void RowCompletedChanged(TaskItemViewModel row);
    void BeginEdit(TaskItemViewModel row);
    Task SaveEditAsync(TaskItemViewModel row);
    void CancelEdit(TaskItemViewModel row);
    Task DeleteAsync(TaskItemViewModel row);
    Task StepAsync(TaskItemViewModel row, int direction);
    /// <summary>Starts a focus session on this task. <paramref name="saveFirst"/>: the edit form is open, save it first.</summary>
    Task StartFocusAsync(TaskItemViewModel row, bool saveFirst);
    void NoteTyping();
    /// <summary>Steps are folded away until the owner unfolds them; the choice is remembered per task until the app closes.</summary>
    bool AreStepsUnfolded(long taskId);
    void SetStepsUnfolded(long taskId, bool unfolded);
    Task SetStepDoneAsync(TaskItemViewModel row, StepRowViewModel step);
}

/// <summary>
/// One task row: display state plus the inline-edit draft (PLAN.md sections 6.4 and 6.5). The due label is computed
/// when the row is built or updated (no per-second bindings).
/// </summary>
public sealed partial class TaskItemViewModel : ObservableObject
{
    private readonly ITaskRowHost _host;
    private bool _silent;

    public TaskItemViewModel(TaskItem model, TodoList? list, bool showListName, DateTime nowLocal, ITaskRowHost host)
    {
        _host = host;
        Model = model;
        Update(model, list, showListName, nowLocal);
    }

    public TaskItem Model { get; private set; }
    public long Id => Model.Id;
    public long ListId => Model.ListId;

    /// <summary>Set by the view when the row is realised, so the view model can wait for a leave animation to finish.</summary>
    public Func<RowLeave, Task>? LeaveHandler { get; set; }

    /// <summary>Consumed by the view: play the fade-in / slide-in once (new row, restored row, row moved by a priority change).</summary>
    public bool PlayEnter { get; set; }

    public Task PlayLeaveAsync(RowLeave kind) => LeaveHandler?.Invoke(kind) ?? Task.CompletedTask;

    public bool CanReorder => _host.CanReorder;

    [ObservableProperty] private string _title = "";
    [ObservableProperty] private Priority _priority = Priority.Medium;
    [ObservableProperty] private string _listName = "";
    [ObservableProperty] private Brush _listBrush = Brushes.Transparent;
    [ObservableProperty] private bool _showListName;
    partial void OnShowListNameChanged(bool value) => OnPropertyChanged(nameof(ShowMetaLine));
    /// <summary>The line under the title that holds the list name and the "2/5" steps button.</summary>
    public bool ShowMetaLine => ShowListName || HasSteps;

    // ---- steps under the row (docs/V1.2-BUILD.md, E3) ----
    public ObservableCollection<StepRowViewModel> StepRows { get; } = [];
    [ObservableProperty] private bool _hasSteps;
    [ObservableProperty] private string _stepsLabel = "";
    [ObservableProperty] private string _stepsAutomationName = "";
    [ObservableProperty] private bool _isStepsExpanded;
    partial void OnHasStepsChanged(bool value) => OnPropertyChanged(nameof(ShowMetaLine));

    /// <summary>Unfolds or folds the steps (click, or Right / Left arrow). Rows without steps ignore it.</summary>
    public void SetStepsExpanded(bool expanded)
    {
        expanded &= HasSteps;
        if (IsStepsExpanded == expanded) return;
        IsStepsExpanded = expanded;
        _host.SetStepsUnfolded(Id, expanded);
    }

    [RelayCommand]
    private void ToggleSteps() => SetStepsExpanded(!IsStepsExpanded);

    private void ShowSteps(IReadOnlyList<TaskStep> steps)
    {
        int done = steps.Count(s => s.IsDone);
        HasSteps = steps.Count > 0;
        StepsLabel = $"{done}/{steps.Count}";
        StepsAutomationName = $"Steps, {done} of {steps.Count} done";
        // Same steps as before: update in place so an unfolded list does not blink; otherwise rebuild it.
        if (StepRows.Count == steps.Count && StepRows.Select(r => r.Id).SequenceEqual(steps.Select(s => s.Id)))
        {
            for (int i = 0; i < steps.Count; i++)
            {
                StepRows[i].Title = steps[i].Title;
                StepRows[i].SetDoneSilently(steps[i].IsDone);
            }
        }
        else
        {
            StepRows.Clear();
            foreach (var s in steps) StepRows.Add(new StepRowViewModel(s.Id, s.Title, s.IsDone, OnStepToggled));
        }
        IsStepsExpanded = HasSteps && _host.AreStepsUnfolded(Id);
    }

    private void OnStepToggled(StepRowViewModel step) => _ = _host.SetStepDoneAsync(this, step);

    /// <summary>After a step was saved: show the new count without reloading the whole list.</summary>
    public void ApplyStepDone(long stepId, bool done)
    {
        Model.Steps = Model.Steps.Select(s => s.Id == stepId ? s with { IsDone = done } : s).ToList();
        ShowSteps(Model.Steps);
    }
    [ObservableProperty] private bool _hasDue;
    [ObservableProperty] private string _dueText = "";
    [ObservableProperty] private bool _isOverdue;
    [ObservableProperty] private bool _isCompleted;
    [ObservableProperty] private bool _hasSnooze;
    [ObservableProperty] private string _snoozeText = "";
    /// <summary>"Overdue" or "Today" on the first row of each group in the Today view; empty everywhere else.</summary>
    [ObservableProperty] private string _groupHeading = "";
    public bool HasGroupHeading => GroupHeading.Length > 0;
    partial void OnGroupHeadingChanged(string value) => OnPropertyChanged(nameof(HasGroupHeading));
    /// <summary>The words of the current search, for the highlight on the title (empty outside search).</summary>
    [ObservableProperty] private string _highlightQuery = "";
    [ObservableProperty] private bool _hasRepeat;
    [ObservableProperty] private string _repeatText = "";

    /// <summary>The task is not ticked (a ticked task cannot start a focus session).</summary>
    public bool IsOpenTask => !IsCompleted;

    partial void OnIsCompletedChanged(bool value)
    {
        OnPropertyChanged(nameof(IsOpenTask));
        if (_silent) return;
        _host.RowCompletedChanged(this);
    }

    /// <summary>Puts the tick back (or sets it) without telling the owner, for example after a failed save.</summary>
    public void SetCompletedSilently(bool value)
    {
        _silent = true;
        IsCompleted = value;
        _silent = false;
    }

    public void Update(TaskItem model, TodoList? list, bool showListName, DateTime nowLocal)
    {
        Model = model;
        Title = model.Title;
        Priority = model.Priority;
        ListName = list?.Name ?? "";
        ListBrush = BrushCache.Frozen(BrushCache.Parse(list?.ColorHex ?? TodoList.DefaultColor), 1.0);
        ShowListName = showListName;
        SetCompletedSilently(model.IsCompleted);
        HasDue = model.DueDate is not null;
        // The repeat shows next to the due date of an open task; a finished one no longer repeats on screen.
        HasRepeat = model.RepeatRule is not null && model.DueDate is not null && !model.IsCompleted;
        RepeatText = model.RepeatRule is { } rule ? RepeatRules.Label(rule) : "";
        ShowSteps(model.Steps);
        UpdateDue(nowLocal);
        OnPropertyChanged(nameof(CanReorder));
    }

    public void UpdateDue(DateTime nowLocal)
    {
        // "Snoozed to 3:10 PM" while a snooze is still ahead (the due refresh stops at that moment to clear it).
        bool snoozed = Model is { DueDate: not null, IsCompleted: false, SnoozedUntil: { } until } && until > nowLocal;
        HasSnooze = snoozed;
        SnoozeText = snoozed ? SnoozeRules.Label(Model.SnoozedUntil!.Value, nowLocal) : "";
        if (Model.DueDate is not { } due)
        {
            DueText = "";
            IsOverdue = false;
            return;
        }
        DueText = DueLabel.Format(due, Model.DueHasTime, Model.IsCompleted, nowLocal);
        IsOverdue = DueLabel.IsOverdue(due, Model.DueHasTime, Model.IsCompleted, nowLocal);
    }

    // ---- inline edit (PLAN.md section 6.5) ----

    public ObservableCollection<ListChoiceViewModel> ListChoices { get; } = [];

    [ObservableProperty] private bool _isEditing;
    [ObservableProperty] private string _editTitle = "";
    [ObservableProperty] private string _editNotes = "";
    [ObservableProperty] private DateTime? _editDate;
    [ObservableProperty] private string _editTime = "";
    [ObservableProperty] private Priority _editPriority = Priority.Medium;
    [ObservableProperty] private long _editListId;
    [ObservableProperty] private string _editError = "";
    [ObservableProperty] private string _editDateText = "No date";
    [ObservableProperty] private RepeatRule? _editRepeat;

    /// <summary>The steps of the open edit form. Saved together with the task; Cancel drops them.</summary>
    public ObservableCollection<StepDraftViewModel> EditSteps { get; } = [];

    /// <summary>Adds an empty step after <paramref name="after"/> (or at the end). Returns null when the task already has 50.</summary>
    public StepDraftViewModel? AddStep(StepDraftViewModel? after = null)
    {
        if (EditSteps.Count >= TaskStep.MaxSteps)
        {
            EditError = $"A task can have at most {TaskStep.MaxSteps} steps.";
            return null;
        }
        var draft = new StepDraftViewModel(0, "", false);
        int at = after is null ? EditSteps.Count : EditSteps.IndexOf(after) + 1;
        EditSteps.Insert(Math.Clamp(at, 0, EditSteps.Count), draft);
        return draft;
    }

    /// <summary>Removes a step and returns the one before it (or the one after, or null when none are left).</summary>
    public StepDraftViewModel? RemoveStep(StepDraftViewModel step)
    {
        int i = EditSteps.IndexOf(step);
        if (i < 0) return null;
        EditSteps.RemoveAt(i);
        if (EditSteps.Count == 0) return null;
        return EditSteps[Math.Max(0, i - 1)];
    }

    /// <summary>Moves a step one place up (-1) or down (+1). Returns false at the ends.</summary>
    public bool MoveStep(StepDraftViewModel step, int direction)
    {
        int i = EditSteps.IndexOf(step), j = i + direction;
        if (i < 0 || j < 0 || j >= EditSteps.Count) return false;
        EditSteps.Move(i, j);
        return true;
    }

    /// <summary>The steps as they will be saved: empty rows dropped, titles trimmed.</summary>
    public List<TaskStep> StepsToSave() =>
        EditSteps.Where(s => s.Title.Trim().Length > 0).Select(s => new TaskStep(s.Id, s.Title.Trim(), s.IsDone)).ToList();

    public IReadOnlyList<RepeatChoiceViewModel> RepeatChoices { get; } =
        [new(null), new(RepeatRule.Daily), new(RepeatRule.Weekdays), new(RepeatRule.Weekly), new(RepeatRule.Monthly), new(RepeatRule.Yearly)];

    partial void OnEditRepeatChanged(RepeatRule? value)
    {
        foreach (var c in RepeatChoices) c.IsSelected = c.Rule == value;
    }

    public bool IsEditHigh => EditPriority == Priority.High;
    public bool IsEditMedium => EditPriority == Priority.Medium;
    public bool IsEditLow => EditPriority == Priority.Low;
    public bool HasEditDate => EditDate is not null;

    partial void OnEditPriorityChanged(Priority value)
    {
        OnPropertyChanged(nameof(IsEditHigh));
        OnPropertyChanged(nameof(IsEditMedium));
        OnPropertyChanged(nameof(IsEditLow));
    }

    partial void OnEditDateChanged(DateTime? value)
    {
        EditDateText = value is { } d ? d.ToString("ddd d MMM yyyy", CultureInfo.InvariantCulture) : "No date";
        OnPropertyChanged(nameof(HasEditDate));
    }

    partial void OnEditTitleChanged(string value)
    {
        if (IsEditing) _host.NoteTyping();
    }

    /// <summary>Fills the draft from the task and offers the given lists.</summary>
    public void StartEdit(IEnumerable<TodoList> lists)
    {
        EditTitle = Model.Title;
        EditNotes = Model.Description ?? "";
        EditPriority = Model.Priority;
        EditDate = Model.DueDate?.Date;
        EditTime = Model.DueDate is { } d && Model.DueHasTime ? DueInput.FormatTime(d) : "";
        EditListId = Model.ListId;
        EditError = "";
        EditRepeat = Model.RepeatRule;
        OnEditRepeatChanged(EditRepeat);
        EditSteps.Clear();
        foreach (var st in Model.Steps) EditSteps.Add(new StepDraftViewModel(st.Id, st.Title, st.IsDone));
        ListChoices.Clear();
        foreach (var l in lists)
            ListChoices.Add(new ListChoiceViewModel(l.Id, l.Name, BrushCache.Frozen(BrushCache.Parse(l.ColorHex), 1.0))
            { IsSelected = l.Id == Model.ListId });
        IsEditing = true;
    }

    public void EndEdit()
    {
        IsEditing = false;
        EditError = "";
        EditSteps.Clear();
    }

    [RelayCommand]
    private void Edit() => _host.BeginEdit(this);

    [RelayCommand(AllowConcurrentExecutions = true)]
    private Task DeleteAsync() => _host.DeleteAsync(this);

    [RelayCommand(AllowConcurrentExecutions = true)]
    private Task SaveEditAsync() => _host.SaveEditAsync(this);

    [RelayCommand]
    private void CancelEdit() => _host.CancelEdit(this);

    /// <summary>Row menu "Start focus".</summary>
    [RelayCommand(AllowConcurrentExecutions = true)]
    private Task StartFocus() => _host.StartFocusAsync(this, saveFirst: false);

    /// <summary>The button in the edit form: saves the task, then starts the focus session.</summary>
    [RelayCommand(AllowConcurrentExecutions = true)]
    private Task SaveAndStartFocus() => _host.StartFocusAsync(this, saveFirst: true);

    [RelayCommand]
    private void SetEditPriority(Priority priority) => EditPriority = priority;

    [RelayCommand]
    private void ChooseList(ListChoiceViewModel? choice)
    {
        if (choice is null) return;
        EditListId = choice.Id;
        foreach (var c in ListChoices) c.IsSelected = c.Id == choice.Id;
    }

    [RelayCommand]
    private void SetDate(DateTime? date) => EditDate = date;

    [RelayCommand]
    private void ClearDue()
    {
        EditDate = null;
        EditTime = "";
        EditRepeat = null;   // a repeating task needs a due date
    }

    [RelayCommand]
    private void SetEditRepeat(RepeatChoiceViewModel? choice)
    {
        if (choice is null) return;
        EditRepeat = choice.Rule;
        if (choice.Rule is not null && EditDate is null) EditDate = DateTime.Today;
    }

    [RelayCommand(AllowConcurrentExecutions = true)]
    private Task StepAsync(string? direction) => _host.StepAsync(this, direction == "Up" ? -1 : 1);
}
