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
