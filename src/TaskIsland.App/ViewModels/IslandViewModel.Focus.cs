using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>Starting a focus session from a row, and what the panel says when one ends (docs/V1.2-BUILD.md, F5 and F6).</summary>
public sealed partial class IslandViewModel
{
    /// <summary>A session started from the panel: the panel closes so the focus pill shows.</summary>
    public event Action? FocusStarted;

    async Task ITaskRowHost.StartFocusAsync(TaskItemViewModel row, bool saveFirst)
    {
        if (row.IsCompleted) return;
        if (saveFirst)
        {
            await ((ITaskRowHost)this).SaveEditAsync(row);
            if (row.IsEditing) return;   // the form was not valid: the message is shown there
        }
        var task = _tasksById.GetValueOrDefault(row.Id) ?? row.Model;
        if (_focus.IsActive)
        {
            Confirm = new ConfirmViewModel("Start a new focus session?",
                $"\"{_focus.TaskTitle}\" is still running. The time so far is saved.", "Start new", isDestructive: false,
                () => StartFocusCoreAsync(task));
            return;
        }
        await StartFocusCoreAsync(task);
    }

    private async Task StartFocusCoreAsync(TaskItem task)
    {
        bool ok = await RunAsync("start the focus session",
            () => _focus.StartAsync(task.Id, task.Title, task.ListId, _settings.FocusMinutes));
        if (ok) FocusStarted?.Invoke();
    }

    /// <summary>"Done" on the finished-focus pill: the same tick path as the checkbox.</summary>
    public async Task DoneFromFocusAsync(long taskId)
    {
        if (_tasksById.GetValueOrDefault(taskId) is not { IsCompleted: false, DeletedAt: null } task) return;
        await RunAsync("mark the task done", () => TickCoreAsync(task.Id, task.Priority == Priority.High, completed: true));
    }

    /// <summary>"Another 25 min" on the finished-focus pill.</summary>
    public async Task AnotherFocusAsync(long taskId)
    {
        if (_tasksById.GetValueOrDefault(taskId) is not { IsCompleted: false, DeletedAt: null } task) return;
        await RunAsync("start the focus session",
            () => _focus.StartAsync(task.Id, task.Title, task.ListId, _settings.FocusMinutes));
    }

    /// <summary>A session ended while the panel was open (or the pill alert is off): a notice with a Done button.</summary>
    public void ShowFocusFinished(FocusEnd end)
    {
        string text = FocusWords.Finished(end.Title, end.EndedUtc.ToLocalTime(), end.WhileAway);
        ShowNotice(text, error: false, actionText: "Done", action: () => _ = DoneFromFocusAsync(end.TaskId));
    }
}
