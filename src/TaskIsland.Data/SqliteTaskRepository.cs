using Microsoft.Data.Sqlite;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Data;

public sealed class SqliteTaskRepository(Database db, IClock clock) : ITaskRepository
{
    public async Task<IReadOnlyList<TaskItem>> GetAllAsync(bool includeDeleted = false)
    {
        await using var conn = await db.OpenAsync();
        await using var cmd = conn.Cmd(null,
            $"SELECT {Sql.TaskColumns} FROM Tasks WHERE (@all = 1 OR DeletedAt IS NULL) ORDER BY Id",
            ("@all", includeDeleted ? 1 : 0));
        var list = new List<TaskItem>();
        await using var r = await cmd.ExecuteReaderAsync();
        while (await r.ReadAsync()) list.Add(Sql.ReadTask(r));
        await r.CloseAsync();
        await AttachStepsAsync(conn, null, list);
        return list;
    }

    /// <summary>One query for the steps of all the given tasks (never one per task).</summary>
    private static async Task AttachStepsAsync(SqliteConnection conn, SqliteTransaction? tx, List<TaskItem> tasks)
    {
        if (tasks.Count == 0) return;
        var byTask = new Dictionary<long, List<TaskStep>>();
        await using (var cmd = conn.Cmd(tx, "SELECT TaskId, Id, Title, IsDone FROM Steps ORDER BY TaskId, SortOrder, Id"))
        await using (var r = await cmd.ExecuteReaderAsync())
            while (await r.ReadAsync())
            {
                long taskId = r.GetInt64(0);
                if (!byTask.TryGetValue(taskId, out var steps)) byTask[taskId] = steps = [];
                steps.Add(new TaskStep(r.GetInt64(1), r.GetString(2), r.GetInt32(3) != 0));
            }
        if (byTask.Count == 0) return;
        foreach (var t in tasks)
            if (byTask.TryGetValue(t.Id, out var steps)) t.Steps = steps;
    }

    public async Task<TaskItem> AddAsync(long listId, string title, Priority priority, DateTime? due = null,
        bool dueHasTime = false, string? description = null, RepeatRule? repeat = null)
    {
        var now = clock.UtcNow;
        return await InsertAsync(new TaskItem
        {
            ListId = listId,
            Title = title,
            Priority = priority,
            DueDate = due,
            DueHasTime = due is not null && dueHasTime,
            Description = description,
            RepeatRule = repeat,
            CreatedAt = now,
            UpdatedAt = now,
        });
    }

    public async Task<TaskItem> InsertAsync(TaskItem item)
    {
        var title = ValidateTitle(item.Title);
        var description = ValidateDescription(item.Description);
        ValidateRepeat(item);
        var steps = ValidateSteps(item.Steps);
        int? anchor = item.RepeatRule is null ? null : item.RepeatAnchorDay ?? item.DueDate!.Value.Day;
        var snoozedUntil = item.DueDate is null ? null : Sql.LocalText(item.SnoozedUntil);
        var created = item.CreatedAt == default ? clock.UtcNow : item.CreatedAt;
        var updated = item.UpdatedAt == default ? created : item.UpdatedAt;

        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        long id = await InsertCoreAsync(conn, tx, item, title, description, created, updated, anchor, snoozedUntil);
        await WriteStepsAsync(conn, tx, id, steps);
        await tx.CommitAsync();
        return await GetAsync(conn, null, id) ?? throw new InvalidOperationException("The new task could not be read back.");
    }

    /// <summary>Writes one task row inside the caller's transaction (also used when ticking a repeating task) and returns its id.</summary>
    private static async Task<long> InsertCoreAsync(SqliteConnection conn, SqliteTransaction tx, TaskItem item, string title,
        string? description, DateTime created, DateTime updated, int? anchor, string? snoozedUntil)
    {
        long order = await NextOrderAsync(conn, tx, item.ListId, item.Priority);
        return (await conn.ScalarAsync<long>(tx, """
            INSERT INTO Tasks (ListId, Title, Description, Priority, IsCompleted, CreatedAt, UpdatedAt, CompletedAt,
                               DueDate, DueHasTime, SortOrder, SnoozedUntil, RepeatRule, RepeatAnchorDay)
            VALUES (@list, @title, @desc, @prio, @done, @created, @updated, @completedAt, @due, @hasTime, @order,
                    @snooze, @rule, @anchor);
            SELECT last_insert_rowid();
            """,
            ("@list", item.ListId), ("@title", title), ("@desc", description), ("@prio", (int)item.Priority),
            ("@done", item.IsCompleted ? 1 : 0), ("@created", IsoDate.ToUtcString(created)),
            ("@updated", IsoDate.ToUtcString(updated)),
            ("@completedAt", item.IsCompleted ? Sql.Text(item.CompletedAt ?? updated) : null),
            ("@due", item.DueDate is { } d ? IsoDate.ToLocalString(d, item.DueHasTime) : null),
            ("@hasTime", item.DueDate is not null && item.DueHasTime ? 1 : 0), ("@order", order),
            ("@snooze", snoozedUntil), ("@rule", Sql.RuleText(item.RepeatRule)), ("@anchor", anchor)));
    }

    public async Task MoveToListAsync(long id, long targetListId)
    {
        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        var prio = await conn.ScalarAsync<int?>(tx, "SELECT Priority FROM Tasks WHERE Id = @id", ("@id", id))
            ?? throw new InvalidOperationException("Task not found.");
        long order = await NextOrderAsync(conn, tx, targetListId, (Priority)prio);
        await conn.ExecAsync(tx, "UPDATE Tasks SET ListId = @list, SortOrder = @order, UpdatedAt = @now WHERE Id = @id",
            ("@list", targetListId), ("@order", order), ("@now", IsoDate.ToUtcString(clock.UtcNow)), ("@id", id));
        await tx.CommitAsync();
    }

    public async Task UpdateAsync(TaskItem item, IReadOnlyList<TaskStep>? steps = null)
    {
        var title = ValidateTitle(item.Title);
        var description = ValidateDescription(item.Description);
        ValidateRepeat(item);
        var newSteps = steps is null ? null : ValidateSteps(steps);

        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        TaskItem old;
        await using (var cmd = conn.Cmd(tx, $"SELECT {Sql.TaskColumns} FROM Tasks WHERE Id = @id", ("@id", item.Id)))
        await using (var r = await cmd.ExecuteReaderAsync())
        {
            if (!await r.ReadAsync()) throw new InvalidOperationException("Task not found.");
            old = Sql.ReadTask(r);
        }

        long order = old.SortOrder;
        if (old.ListId != item.ListId || old.Priority != item.Priority)
            order = await NextOrderAsync(conn, tx, item.ListId, item.Priority);

        bool hasTime = item.DueDate is not null && item.DueHasTime;
        bool dueChanged = old.DueDate != item.DueDate || old.DueHasTime != hasTime;

        // The anchor day is the day of the month the series started on. It is taken again when the rule or the due *date*
        // changes (a changed time of day keeps it), and dropped together with the rule.
        int? anchor = null;
        if (item.RepeatRule is not null)
        {
            bool restart = old.RepeatRule != item.RepeatRule || old.DueDate?.Date != item.DueDate?.Date
                || old.RepeatAnchorDay is null;
            anchor = restart ? item.DueDate!.Value.Day : old.RepeatAnchorDay;
        }

        await conn.ExecAsync(tx, """
            UPDATE Tasks SET ListId = @list, Title = @title, Description = @desc, Priority = @prio,
                             DueDate = @due, DueHasTime = @hasTime, SortOrder = @order, UpdatedAt = @now,
                             ReminderShownAt = CASE WHEN @dueChanged = 1 THEN NULL ELSE ReminderShownAt END,
                             EarlyReminderShownAt = CASE WHEN @dueChanged = 1 THEN NULL ELSE EarlyReminderShownAt END,
                             SnoozedUntil = CASE WHEN @dueChanged = 1 THEN NULL ELSE SnoozedUntil END,
                             RepeatRule = @rule, RepeatAnchorDay = @anchor
            WHERE Id = @id
            """,
            ("@list", item.ListId), ("@title", title), ("@desc", description), ("@prio", (int)item.Priority),
            ("@due", item.DueDate is { } d ? IsoDate.ToLocalString(d, hasTime) : null), ("@hasTime", hasTime ? 1 : 0),
            ("@order", order), ("@now", IsoDate.ToUtcString(clock.UtcNow)), ("@dueChanged", dueChanged ? 1 : 0),
            ("@rule", Sql.RuleText(item.RepeatRule)), ("@anchor", anchor), ("@id", item.Id));
        if (newSteps is not null) await WriteStepsAsync(conn, tx, item.Id, newSteps);
        await tx.CommitAsync();
    }

    public async Task SetStepDoneAsync(long stepId, bool done)
    {
        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        var taskId = await conn.ScalarAsync<long?>(tx, "SELECT TaskId FROM Steps WHERE Id = @id", ("@id", stepId));
        if (taskId is null) return;   // the step is already gone (edited elsewhere): nothing to do
        await conn.ExecAsync(tx, "UPDATE Steps SET IsDone = @d WHERE Id = @id", ("@d", done ? 1 : 0), ("@id", stepId));
        await conn.ExecAsync(tx, "UPDATE Tasks SET UpdatedAt = @now WHERE Id = @id",
            ("@now", IsoDate.ToUtcString(clock.UtcNow)), ("@id", taskId.Value));
        await tx.CommitAsync();
    }

    /// <summary>Makes the stored steps of a task equal to the list: Id 0 (or an id that is not this task's) is new, ids missing
    /// from the list are deleted, the order is the list order.</summary>
    private static async Task WriteStepsAsync(SqliteConnection conn, SqliteTransaction tx, long taskId, IReadOnlyList<TaskStep> steps)
    {
        var existing = new HashSet<long>();
        await using (var cmd = conn.Cmd(tx, "SELECT Id FROM Steps WHERE TaskId = @t", ("@t", taskId)))
        await using (var r = await cmd.ExecuteReaderAsync())
            while (await r.ReadAsync()) existing.Add(r.GetInt64(0));

        var keep = steps.Where(s => s.Id > 0 && existing.Contains(s.Id)).Select(s => s.Id).ToHashSet();
        foreach (var id in existing.Where(id => !keep.Contains(id)))
            await conn.ExecAsync(tx, "DELETE FROM Steps WHERE Id = @id", ("@id", id));

        for (int i = 0; i < steps.Count; i++)
        {
            var s = steps[i];
            if (keep.Contains(s.Id))
                await conn.ExecAsync(tx, "UPDATE Steps SET Title = @t, IsDone = @d, SortOrder = @o WHERE Id = @id",
                    ("@t", s.Title), ("@d", s.IsDone ? 1 : 0), ("@o", i), ("@id", s.Id));
            else
                await conn.ExecAsync(tx, "INSERT INTO Steps (TaskId, Title, IsDone, SortOrder) VALUES (@task, @t, @d, @o)",
                    ("@task", taskId), ("@t", s.Title), ("@d", s.IsDone ? 1 : 0), ("@o", i));
        }
    }

    /// <summary>At most <see cref="TaskStep.MaxSteps"/> steps of 1 to <see cref="TaskStep.MaxStepLength"/> characters (trimmed).</summary>
    internal static List<TaskStep> ValidateSteps(IReadOnlyList<TaskStep>? steps)
    {
        if (steps is null || steps.Count == 0) return [];
        if (steps.Count > TaskStep.MaxSteps)
            throw new ArgumentException($"A task can have at most {TaskStep.MaxSteps} steps.", nameof(steps));
        var list = new List<TaskStep>(steps.Count);
        foreach (var s in steps)
        {
            var t = (s.Title ?? "").Trim();
            if (t.Length is < 1 or > TaskStep.MaxStepLength)
                throw new ArgumentException($"A step must be 1 to {TaskStep.MaxStepLength} characters.", nameof(steps));
            list.Add(s with { Title = t });
        }
        return list;
    }

    public async Task<TickResult> SetCompletedAsync(long id, bool completed)
    {
        var now = IsoDate.ToUtcString(clock.UtcNow);
        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        var task = await GetAsync(conn, tx, id) ?? throw new InvalidOperationException("Task not found.");
        if (task.IsCompleted == completed) return new TickResult();

        await conn.ExecAsync(tx, """
            UPDATE Tasks SET IsCompleted = @done, CompletedAt = @at, UpdatedAt = @now,
                             SnoozedUntil = CASE WHEN @done = 1 THEN NULL ELSE SnoozedUntil END
            WHERE Id = @id
            """,
            ("@done", completed ? 1 : 0), ("@at", completed ? now : null), ("@now", now), ("@id", id));

        // The history line for the weekly summary: ticking adds one, unticking takes the newest one of this task away again.
        if (completed)
            await conn.ExecAsync(tx, "INSERT INTO DoneLog (TaskId, DoneAt) VALUES (@id, @now)", ("@id", id), ("@now", now));
        else
            await conn.ExecAsync(tx,
                "DELETE FROM DoneLog WHERE Id = (SELECT MAX(Id) FROM DoneLog WHERE TaskId = @id)", ("@id", id));

        var result = completed ? await CreateNextAsync(conn, tx, task) : await RemoveNextAsync(conn, tx, task);
        await tx.CommitAsync();
        return result;
    }

    /// <summary>
    /// Ticking a repeating task creates the next one in the same transaction (a crash cannot leave a ticked task without its
    /// successor). The copy keeps list, title, notes, priority, rule, anchor and the time of day; it is open, not snoozed and
    /// has no reminder marks. The ticked task keeps its rule and remembers the copy in NextTaskId.
    /// </summary>
    private async Task<TickResult> CreateNextAsync(SqliteConnection conn, SqliteTransaction tx, TaskItem task)
    {
        if (task.RepeatRule is not { } rule || task.DueDate is not { } due) return new TickResult();
        int anchor = task.RepeatAnchorDay ?? due.Day;
        if (RepeatRules.Next(rule, anchor, due, task.DueHasTime, clock.Now) is not { } nextDue) return new TickResult();

        var now = clock.UtcNow;
        long nextId = await InsertCoreAsync(conn, tx, new TaskItem
        {
            ListId = task.ListId, Priority = task.Priority, DueDate = nextDue, DueHasTime = task.DueHasTime, RepeatRule = rule,
        }, task.Title, task.Description, now, now, anchor, snoozedUntil: null);
        await WriteStepsAsync(conn, tx, nextId, task.Steps.Select(s => new TaskStep(0, s.Title, false)).ToList());
        await conn.ExecAsync(tx, "UPDATE Tasks SET NextTaskId = @next WHERE Id = @id", ("@next", nextId), ("@id", task.Id));
        return new TickResult(nextId, nextDue, task.DueHasTime);
    }

    /// <summary>
    /// Unticking (a mis-click) takes the created next task away again if the user has not touched it. If they have (edited,
    /// snoozed, ticked), it stays, and the old task stops repeating so two series cannot run side by side.
    /// </summary>
    private static async Task<TickResult> RemoveNextAsync(SqliteConnection conn, SqliteTransaction tx, TaskItem task)
    {
        if (task.NextTaskId is not { } nextId) return new TickResult();
        var next = await GetAsync(conn, tx, nextId);
        bool untouched = next is null || next.DeletedAt is not null
            || (!next.IsCompleted && next.UpdatedAt == next.CreatedAt && next.SnoozedUntil is null);
        if (untouched)
        {
            await conn.ExecAsync(tx, "DELETE FROM Tasks WHERE Id = @id", ("@id", nextId));
            await conn.ExecAsync(tx, "UPDATE Tasks SET NextTaskId = NULL WHERE Id = @id", ("@id", task.Id));
            return new TickResult(NextRemoved: true);
        }
        await conn.ExecAsync(tx,
            "UPDATE Tasks SET NextTaskId = NULL, RepeatRule = NULL, RepeatAnchorDay = NULL WHERE Id = @id", ("@id", task.Id));
        return new TickResult();
    }

    public async Task SoftDeleteAsync(long id)
    {
        var now = IsoDate.ToUtcString(clock.UtcNow);
        await using var conn = await db.OpenAsync();
        await conn.ExecAsync(null, "UPDATE Tasks SET DeletedAt = @now, UpdatedAt = @now WHERE Id = @id AND DeletedAt IS NULL",
            ("@now", now), ("@id", id));
    }

    public async Task RestoreAsync(long id)
    {
        await using var conn = await db.OpenAsync();
        await conn.ExecAsync(null, "UPDATE Tasks SET DeletedAt = NULL, UpdatedAt = @now WHERE Id = @id",
            ("@now", IsoDate.ToUtcString(clock.UtcNow)), ("@id", id));
    }

    public async Task PurgeDeletedAsync()
    {
        await using var conn = await db.OpenAsync();
        await conn.ExecAsync(null, "DELETE FROM Tasks WHERE DeletedAt IS NOT NULL");
    }

    public async Task ReorderAsync(long listId, Priority group, IReadOnlyList<long> orderedIds)
    {
        if (orderedIds.Distinct().Count() != orderedIds.Count)
            throw new ArgumentException("The order contains the same task twice.", nameof(orderedIds));

        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        for (int i = 0; i < orderedIds.Count; i++)
        {
            int n = await conn.ExecAsync(tx,
                "UPDATE Tasks SET SortOrder = @i WHERE Id = @id AND ListId = @list AND Priority = @prio",
                ("@i", i), ("@id", orderedIds[i]), ("@list", listId), ("@prio", (int)group));
            if (n == 0)
                throw new ArgumentException($"Task {orderedIds[i]} is not in that list and priority group.", nameof(orderedIds));
        }
        await tx.CommitAsync();
    }

    public async Task<int> ClearCompletedAsync(long? listId = null)
    {
        var now = IsoDate.ToUtcString(clock.UtcNow);
        await using var conn = await db.OpenAsync();
        return await conn.ExecAsync(null, """
            UPDATE Tasks SET DeletedAt = @now, UpdatedAt = @now
            WHERE IsCompleted = 1 AND DeletedAt IS NULL AND (@list IS NULL OR ListId = @list)
            """, ("@now", now), ("@list", listId));
    }

    public async Task<int> ClearCompletedAsync(IReadOnlyList<long> ids)
    {
        if (ids.Count == 0) return 0;
        var now = IsoDate.ToUtcString(clock.UtcNow);
        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        int n = 0;
        foreach (var id in ids.Distinct())
            n += await conn.ExecAsync(tx, """
                UPDATE Tasks SET DeletedAt = @now, UpdatedAt = @now
                WHERE Id = @id AND IsCompleted = 1 AND DeletedAt IS NULL
                """, ("@now", now), ("@id", id));
        await tx.CommitAsync();
        return n;
    }

    public async Task SnoozeAsync(IReadOnlyList<long> ids, DateTime untilLocal)
    {
        if (ids.Count == 0) return;
        var now = IsoDate.ToUtcString(clock.UtcNow);
        var until = IsoDate.ToLocalString(untilLocal, hasTime: true);
        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();
        foreach (var id in ids.Distinct())
            await conn.ExecAsync(tx, """
                UPDATE Tasks SET SnoozedUntil = @until, ReminderShownAt = NULL, UpdatedAt = @now
                WHERE Id = @id AND IsCompleted = 0 AND DeletedAt IS NULL AND DueDate IS NOT NULL
                """, ("@until", until), ("@now", now), ("@id", id));
        await tx.CommitAsync();
    }

    public async Task MarkReminderShownAsync(long id)
    {
        await using var conn = await db.OpenAsync();
        await conn.ExecAsync(null, "UPDATE Tasks SET ReminderShownAt = @now WHERE Id = @id",
            ("@now", IsoDate.ToUtcString(clock.UtcNow)), ("@id", id));
    }

    public async Task MarkEarlyReminderShownAsync(long id)
    {
        await using var conn = await db.OpenAsync();
        await conn.ExecAsync(null, "UPDATE Tasks SET EarlyReminderShownAt = @now WHERE Id = @id",
            ("@now", IsoDate.ToUtcString(clock.UtcNow)), ("@id", id));
    }

    public async Task ReplaceAllAsync(TransferData data)
    {
        var now = IsoDate.ToUtcString(clock.UtcNow);
        await using var conn = await db.OpenAsync();
        await using var tx = await conn.BeginAsync();

        await conn.ExecAsync(tx, "DELETE FROM Tasks");
        await conn.ExecAsync(tx, "DELETE FROM Lists");
        await conn.ExecAsync(tx, "DELETE FROM DoneLog");
        await conn.ExecAsync(tx, "DELETE FROM FocusLog");
        await conn.ExecAsync(tx, "DELETE FROM Settings WHERE SettingKey = 'ActivityLogSince'");

        var ids = new Dictionary<string, long>(StringComparer.OrdinalIgnoreCase);
        var lists = data.Lists.OrderBy(l => l.SortOrder).ToList();
        if (lists.Count == 0) lists.Add(new TransferList("Personal", TodoList.DefaultColor, 0));
        int order = 0;
        foreach (var l in lists)
        {
            ids[l.Name] = await conn.ScalarAsync<long>(tx, """
                INSERT INTO Lists (Name, ColorHex, SortOrder, CreatedAt, UpdatedAt) VALUES (@n, @c, @o, @now, @now);
                SELECT last_insert_rowid();
                """, ("@n", l.Name), ("@c", l.Color), ("@o", order++), ("@now", now));
        }
        long firstListId = ids[lists[0].Name];

        var counters = new Dictionary<(long, int), int>();
        foreach (var t in data.Tasks.OrderBy(t => t.SortOrder))
        {
            long listId = t.List is null ? firstListId : ids[t.List];
            int next = counters.GetValueOrDefault((listId, (int)t.Priority));
            counters[(listId, (int)t.Priority)] = next + 1;
            long taskId = await conn.ScalarAsync<long>(tx, """
                INSERT INTO Tasks (ListId, Title, Description, Priority, IsCompleted, CreatedAt, UpdatedAt, CompletedAt,
                                   DueDate, DueHasTime, SortOrder, SnoozedUntil, RepeatRule, RepeatAnchorDay)
                VALUES (@list, @title, @desc, @prio, @done, @created, @updated, @completedAt, @due, @hasTime, @order,
                        @snooze, @rule, @anchor);
                SELECT last_insert_rowid();
                """,
                ("@list", listId), ("@title", t.Title), ("@desc", t.Description), ("@prio", (int)t.Priority),
                ("@done", t.IsCompleted ? 1 : 0), ("@created", IsoDate.ToUtcString(t.CreatedAt)),
                ("@updated", IsoDate.ToUtcString(t.UpdatedAt)), ("@completedAt", Sql.Text(t.CompletedAt)),
                ("@due", t.DueDate is { } d ? IsoDate.ToLocalString(d, t.DueHasTime) : null),
                ("@hasTime", t.DueDate is not null && t.DueHasTime ? 1 : 0), ("@order", next),
                ("@snooze", t.DueDate is null ? null : Sql.LocalText(t.SnoozedUntil)),
                ("@rule", t.DueDate is null ? null : Sql.RuleText(t.Repeat)),
                ("@anchor", t.DueDate is null || t.Repeat is null ? null : t.RepeatAnchorDay ?? t.DueDate.Value.Day));
            if (t.Steps is { Count: > 0 })
                await WriteStepsAsync(conn, tx, taskId,
                    ValidateSteps(t.Steps.Select(st => new TaskStep(0, st.Title, st.Done)).ToList()));
        }
        await tx.CommitAsync();
    }

    private static async Task<TaskItem?> GetAsync(SqliteConnection conn, SqliteTransaction? tx, long id)
    {
        await using var cmd = conn.Cmd(tx, $"SELECT {Sql.TaskColumns} FROM Tasks WHERE Id = @id", ("@id", id));
        TaskItem? item;
        await using (var r = await cmd.ExecuteReaderAsync())
            item = await r.ReadAsync() ? Sql.ReadTask(r) : null;
        if (item is null) return null;
        await using var scmd = conn.Cmd(tx, "SELECT Id, Title, IsDone FROM Steps WHERE TaskId = @t ORDER BY SortOrder, Id", ("@t", id));
        await using var sr = await scmd.ExecuteReaderAsync();
        var steps = new List<TaskStep>();
        while (await sr.ReadAsync()) steps.Add(new TaskStep(sr.GetInt64(0), sr.GetString(1), sr.GetInt32(2) != 0));
        if (steps.Count > 0) item.Steps = steps;
        return item;
    }

    private static async Task<long> NextOrderAsync(SqliteConnection conn, SqliteTransaction tx, long listId, Priority priority) =>
        await conn.ScalarAsync<long?>(tx, "SELECT MAX(SortOrder) FROM Tasks WHERE ListId = @list AND Priority = @prio",
            ("@list", listId), ("@prio", (int)priority)) + 1 ?? 0;

    internal static string ValidateTitle(string? title)
    {
        var t = (title ?? "").Trim();
        if (t.Length is < 1 or > TaskItem.MaxTitleLength)
            throw new ArgumentException($"The title must be 1 to {TaskItem.MaxTitleLength} characters.", nameof(title));
        return t;
    }

    private static void ValidateRepeat(TaskItem item)
    {
        if (item.RepeatRule is not null && item.DueDate is null)
            throw new ArgumentException("A repeating task needs a due date.", nameof(item));
    }

    private static string? ValidateDescription(string? description)
    {
        if (string.IsNullOrWhiteSpace(description)) return null;
        if (description.Length > TaskItem.MaxDescriptionLength)
            throw new ArgumentException($"The notes can be at most {TaskItem.MaxDescriptionLength} characters.", nameof(description));
        return description;
    }
}
