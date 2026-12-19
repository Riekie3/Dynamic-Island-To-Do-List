using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>What the reminder buttons (Done, 10 min, 1 hour, Tomorrow) do (docs/V1.2-BUILD.md, C2).</summary>
public sealed partial class IslandViewModel
{
    /// <summary>Open, undeleted tasks of a notice that still exist (a task may have been ticked or deleted since it fired).</summary>
    private List<TaskItem> OpenTasksOf(ReminderNotice notice) =>
        (notice.TaskIds ?? [])
        .Select(id => _tasksById.GetValueOrDefault(id))
        .OfType<TaskItem>()
        .Where(t => !t.IsCompleted && t.DeletedAt is null)
        .ToList();

    /// <summary>The "Done" button: the same path as the checkbox, so a repeating task makes its next one.</summary>
    public async Task DoneFromReminderAsync(ReminderNotice notice)
    {
        var tasks = OpenTasksOf(notice);
        if (tasks.Count == 0) return;
        await RunAsync("mark the task done", async () =>
        {
            foreach (var t in tasks)
                await TickCoreAsync(t.Id, t.Priority == Priority.High, completed: true);
        });
    }

    /// <summary>A snooze button: the reminder of every open task in the notice comes back later.</summary>
    public async Task SnoozeFromReminderAsync(ReminderNotice notice, SnoozeChoice choice)
    {
        var tasks = OpenTasksOf(notice).Where(t => t.DueDate is not null).ToList();
        if (tasks.Count == 0) return;
        var until = SnoozeRules.Until(choice, _clock.Now);
        await RunAsync("snooze the reminder", async () =>
        {
            await _tasksRepo.SnoozeAsync(tasks.Select(t => t.Id).ToList(), until);
            await ReloadAsync();
            ShowNotice(SnoozeRules.Label(until, _clock.Now), error: false);
        });
    }
}

// ---- the reminder bar inside the open panel (docs/V1.2-BUILD.md, C4) ----
public sealed partial class IslandViewModel
{
    /// <summary>A reminder that was not shown on the pill is offered in the panel for this long after it fired.</summary>
    private static readonly TimeSpan ReminderBarLife = TimeSpan.FromMinutes(10);

    private ReminderNotice? _barNotice;
    private DateTime _barShownUtc;

    [ObservableProperty] private bool _hasReminderBar;
    [ObservableProperty] private string _reminderBarText = "";
    /// <summary>Done is offered for one due task or an early reminder; the snoozes for everything that is already due.</summary>
    [ObservableProperty] private bool _reminderBarCanDone;
    [ObservableProperty] private bool _reminderBarCanSnooze;

    /// <summary>
    /// A reminder fired while the panel was open, or with the pill alert off, or was waiting behind another one: show it
    /// above the Undo bar with the same actions as the pill. A newer due reminder joins the one already there.
    /// </summary>
    public void ShowReminderBar(ReminderNotice notice)
    {
        var open = OpenTasksOf(notice);
        if (open.Count == 0) return;
        var ids = open.Select(t => t.Id).ToList();
        bool early = notice.Early;
        // The bar is narrow (four buttons): a single task shows only its title, not "Due now: ...".
        string text = early ? notice.Text : notice.PillText;
        if (_barNotice is { } old && !old.Early && !early && OpenTasksOf(old).Count > 0)
        {
            ids = OpenTasksOf(old).Select(t => t.Id).Union(ids).ToList();
            if (ids.Count > 1) text = $"⏰ {ids.Count} tasks due";
        }
        _barNotice = notice with { TaskIds = ids, Text = text };
        _barShownUtc = _clock.UtcNow;
        ReminderBarText = text;
        ReminderBarCanDone = early || ids.Count == 1;
        ReminderBarCanSnooze = !early;
        HasReminderBar = true;
    }

    /// <summary>The panel opens: an offer older than 10 minutes is gone.</summary>
    public void PanelOpened()
    {
        if (HasReminderBar && _clock.UtcNow - _barShownUtc > ReminderBarLife) HideReminderBar();
        _ = CheckWeeklyNoteAsync();
    }

    private void HideReminderBar()
    {
        _barNotice = null;
        HasReminderBar = false;
    }

    /// <summary>After every reload: the bar goes when none of its tasks is open any more (ticked, deleted, snoozed away).</summary>
    private void RefreshReminderBar()
    {
        if (_barNotice is not { } n) return;
        var open = OpenTasksOf(n);
        if (open.Count == 0) { HideReminderBar(); return; }
        // A task that was snoozed (to a later time) is no longer waiting for an answer.
        if (!n.Early && open.All(t => t.SnoozedUntil is { } s && s > _clock.Now)) HideReminderBar();
    }

    [RelayCommand]
    private async Task ReminderBarDone()
    {
        if (_barNotice is not { } n) return;
        HideReminderBar();
        await DoneFromReminderAsync(n);
    }

    [RelayCommand]
    private async Task ReminderBarSnooze(SnoozeChoice choice)
    {
        if (_barNotice is not { } n) return;
        HideReminderBar();
        await SnoozeFromReminderAsync(n, choice);
    }

    [RelayCommand]
    private void DismissReminderBar() => HideReminderBar();
}
