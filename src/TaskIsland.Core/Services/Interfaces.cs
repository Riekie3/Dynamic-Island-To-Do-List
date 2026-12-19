using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>What ticking or unticking changed besides the task itself.</summary>
public sealed record TickResult(long? NextTaskId = null, DateTime? NextDue = null, bool NextHasTime = false,
    bool NextRemoved = false);

/// <summary>Task storage (PLAN.md section 4.2). Every call is committed immediately.</summary>
public interface ITaskRepository
{
    /// <summary>All tasks of all lists, ordered by Id. Filtering and display order live in <see cref="TaskSorter"/>.</summary>
    Task<IReadOnlyList<TaskItem>> GetAllAsync(bool includeDeleted = false);

    /// <summary>Adds a task at the end of its (list, priority) group.</summary>
    Task<TaskItem> AddAsync(long listId, string title, Priority priority, DateTime? due = null,
        bool dueHasTime = false, string? description = null, RepeatRule? repeat = null);

    /// <summary>Inserts a complete task, keeping its timestamps (used by import). Id and SortOrder are assigned.</summary>
    Task<TaskItem> InsertAsync(TaskItem item);

    /// <summary>Moves the task to the end of its priority group in another list.</summary>
    Task MoveToListAsync(long id, long targetListId);

    /// <summary>
    /// Saves title, description, priority, due date and list. A changed priority or list moves the task to the end of
    /// its new group; a changed due date clears both "reminder shown" marks. Completion is not changed here.
    /// </summary>
    /// <param name="steps">Null leaves the steps alone; a list replaces them in the same transaction (Id 0 = new, missing ids
    /// are deleted, order = list order).</param>
    Task UpdateAsync(TaskItem item, IReadOnlyList<TaskStep>? steps = null);

    /// <summary>Ticks or unticks one step. Also stamps the task's UpdatedAt.</summary>
    Task SetStepDoneAsync(long stepId, bool done);

    /// <summary>
    /// Snooze: the reminder of these open tasks comes back at <paramref name="untilLocal"/>. One transaction; tasks that are
    /// done, deleted, gone or have no due date are skipped. Sets SnoozedUntil, clears ReminderShownAt, stamps UpdatedAt.
    /// </summary>
    Task SnoozeAsync(IReadOnlyList<long> ids, DateTime untilLocal);

    /// <summary>
    /// The one way to tick or untick a task (checkbox, reminder "Done", focus "Done"): everything that goes with it happens
    /// in a single transaction. Ticking or unticking a task that is already in that state changes nothing.
    /// </summary>
    Task<TickResult> SetCompletedAsync(long id, bool completed);

    Task SoftDeleteAsync(long id);
    Task RestoreAsync(long id);
    /// <summary>Permanently removes all soft-deleted tasks.</summary>
    Task PurgeDeletedAsync();

    /// <summary>Stores the given order (index = SortOrder) for one (list, priority) group in one transaction.</summary>
    Task ReorderAsync(long listId, Priority group, IReadOnlyList<long> orderedIds);

    /// <summary>Soft-deletes completed tasks (all lists, or one list) so the action can be undone. Returns the count.</summary>
    Task<int> ClearCompletedAsync(long? listId = null);

    /// <summary>Clears exactly these completed tasks (the Today view clears what it shows). Returns how many were removed.</summary>
    Task<int> ClearCompletedAsync(IReadOnlyList<long> ids);

    Task MarkReminderShownAsync(long id);

    /// <summary>Marks the early reminder as shown (or deliberately skipped) so it never fires twice, also after a restart.</summary>
    Task MarkEarlyReminderShownAsync(long id);

    /// <summary>Replaces every list and task with the imported data in one transaction (JSON import "Replace").</summary>
    Task ReplaceAllAsync(TransferData data);
}

/// <summary>List (group) storage (PLAN.md section 4.6).</summary>
public interface ITodoListRepository
{
    Task<IReadOnlyList<TodoList>> GetAllAsync();
    Task<TodoList> CreateAsync(string name, string colorHex);
    Task RenameAsync(long id, string name);
    Task SetColorAsync(long id, string colorHex);
    Task ReorderAsync(IReadOnlyList<long> orderedIds);

    /// <summary>
    /// Deletes a list. <paramref name="moveTasksToListId"/> null deletes its tasks too. The last remaining list cannot
    /// be deleted.
    /// </summary>
    Task DeleteAsync(long id, long? moveTasksToListId);
}

/// <summary>
/// History for the weekly summary and the focus timer. Ticks are written by the task repository (inside the tick's own
/// transaction); this reads them and stores focus sessions. The history is not tied to tasks, so it survives "Clear completed".
/// </summary>
public interface IActivityLog
{
    /// <summary>Moments (UTC) at which tasks were ticked, from (inclusive) to (exclusive), oldest first.</summary>
    Task<IReadOnlyList<DateTime>> GetDoneAsync(DateTime fromUtc, DateTime toUtc);

    /// <summary>Focus sessions that started from (inclusive) to (exclusive), oldest first.</summary>
    Task<IReadOnlyList<FocusEntry>> GetFocusAsync(DateTime fromUtc, DateTime toUtc);

    /// <summary>Adds one focus session. Minutes below 1 are ignored.</summary>
    Task AddFocusAsync(long taskId, DateTime startedUtc, int minutes);

    /// <summary>The earliest tick or focus session, or null when there is no history yet.</summary>
    Task<DateTime?> GetOldestAsync();

    /// <summary>When the history started, if the app was upgraded with tasks already in it (older cleared tasks are not counted); else null.</summary>
    Task<DateTime?> GetStartedAsync();
}

public interface ISettingsStore
{
    Task<string?> GetAsync(string key);
    Task SetAsync(string key, string value);
    Task<IReadOnlyDictionary<string, string>> GetAllAsync();
    Task<AppSettings> LoadAsync();
    /// <summary>Writes every setting in one transaction.</summary>
    Task SaveAsync(AppSettings settings);
}
