using Microsoft.Data.Sqlite;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.Data.Tests;

/// <summary>Database version 3: SnoozedUntil, RepeatRule, RepeatAnchorDay, NextTaskId (docs/V1.2-BUILD.md, A2).</summary>
public class RepeatSnoozeStorageTests
{
    private const long P = TestDb.PersonalId;
    private static readonly DateTime Dec31 = new(2026, 12, 31, 9, 0, 0);

    private static TaskItem NewTask(DateTime? due = null, bool hasTime = false, RepeatRule? rule = null,
        int? anchor = null, DateTime? snooze = null) => new()
    {
        ListId = P, Title = "T", DueDate = due, DueHasTime = hasTime, RepeatRule = rule, RepeatAnchorDay = anchor, SnoozedUntil = snooze,
    };

    private static async Task<TaskItem> Get(TestDb t, long id) => (await t.Tasks.GetAllAsync()).Single(x => x.Id == id);

    [Fact]
    public async Task Every_new_field_survives_insert_and_read()
    {
        using var t = await TestDb.CreateAsync();
        var snooze = new DateTime(2026, 12, 31, 15, 10, 0);
        var saved = await t.Tasks.InsertAsync(NewTask(Dec31, true, RepeatRule.Monthly, 31, snooze));
        var read = await Get(t, saved.Id);
        Assert.Equal(snooze, read.SnoozedUntil);
        Assert.Equal(RepeatRule.Monthly, read.RepeatRule);
        Assert.Equal(31, read.RepeatAnchorDay);
        Assert.Null(read.NextTaskId);
    }

    [Fact]
    public async Task A_plain_task_has_all_new_fields_empty()
    {
        using var t = await TestDb.CreateAsync();
        var read = await Get(t, (await t.Tasks.AddAsync(P, "plain", Priority.Medium)).Id);
        Assert.Null(read.SnoozedUntil);
        Assert.Null(read.RepeatRule);
        Assert.Null(read.RepeatAnchorDay);
        Assert.Null(read.NextTaskId);
    }

    [Fact]
    public async Task Next_task_id_is_read_from_the_database()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await using (var conn = await t.Db.OpenAsync())
            await Database.ExecAsync(conn, $"UPDATE Tasks SET NextTaskId = 77 WHERE Id = {a.Id}");
        Assert.Equal(77, (await Get(t, a.Id)).NextTaskId);
    }

    [Theory]
    [InlineData("Fortnightly")]
    [InlineData("1")]
    [InlineData("daily")]   // names are case-sensitive: only what the app wrote counts
    [InlineData("")]
    [InlineData("Weekdays,Weekly")]   // Enum.TryParse would OR these into Monthly
    public async Task Unknown_rule_text_reads_as_never(string text)
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await using (var conn = await t.Db.OpenAsync())
            await Database.ExecAsync(conn, $"UPDATE Tasks SET RepeatRule = '{text}' WHERE Id = {a.Id}");
        Assert.Null((await Get(t, a.Id)).RepeatRule);
    }

    [Fact]
    public async Task Insert_takes_the_anchor_from_the_due_day_when_none_is_given()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await t.Tasks.InsertAsync(NewTask(new DateTime(2026, 12, 17), rule: RepeatRule.Weekly));
        Assert.Equal(17, saved.RepeatAnchorDay);
    }

    [Fact]
    public async Task Insert_keeps_a_given_anchor()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await t.Tasks.InsertAsync(NewTask(new DateTime(2027, 2, 28), rule: RepeatRule.Monthly, anchor: 31));
        Assert.Equal(31, saved.RepeatAnchorDay);
    }

    [Fact]
    public async Task Insert_without_a_rule_drops_a_stray_anchor()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await t.Tasks.InsertAsync(NewTask(Dec31, anchor: 5));
        Assert.Null(saved.RepeatAnchorDay);
    }

    [Fact]
    public async Task A_repeat_without_a_due_date_is_refused()
    {
        using var t = await TestDb.CreateAsync();
        var ex = await Assert.ThrowsAsync<ArgumentException>(() => t.Tasks.InsertAsync(NewTask(rule: RepeatRule.Daily)));
        Assert.Contains("needs a due date", ex.Message);
    }

    [Fact]
    public async Task A_snooze_without_a_due_date_is_ignored()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await t.Tasks.InsertAsync(NewTask(snooze: new DateTime(2026, 12, 31, 15, 0, 0)));
        Assert.Null(saved.SnoozedUntil);
    }

    // ---- update ----

    [Fact]
    public async Task Update_sets_the_anchor_when_a_rule_is_added()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(NewTask(new DateTime(2026, 12, 17)));
        task.RepeatRule = RepeatRule.Monthly;
        await t.Tasks.UpdateAsync(task);
        var read = await Get(t, task.Id);
        Assert.Equal(RepeatRule.Monthly, read.RepeatRule);
        Assert.Equal(17, read.RepeatAnchorDay);
    }

    [Fact]
    public async Task Update_keeps_the_anchor_when_only_the_time_changes()
    {
        using var t = await TestDb.CreateAsync();
        // A monthly task on the 31st that now sits on 28 February: the anchor must stay 31.
        var task = await t.Tasks.InsertAsync(NewTask(new DateTime(2027, 2, 28, 9, 0, 0), true, RepeatRule.Monthly, 31));
        task.DueDate = new DateTime(2027, 2, 28, 15, 30, 0);
        await t.Tasks.UpdateAsync(task);
        Assert.Equal(31, (await Get(t, task.Id)).RepeatAnchorDay);
    }

    [Fact]
    public async Task Update_takes_a_new_anchor_when_the_due_date_changes()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(NewTask(new DateTime(2027, 2, 28), rule: RepeatRule.Monthly, anchor: 31));
        task.DueDate = new DateTime(2027, 3, 10);
        await t.Tasks.UpdateAsync(task);
        Assert.Equal(10, (await Get(t, task.Id)).RepeatAnchorDay);
    }

    [Fact]
    public async Task Update_takes_a_new_anchor_when_the_rule_changes()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(NewTask(new DateTime(2027, 2, 28), rule: RepeatRule.Monthly, anchor: 31));
        task.RepeatRule = RepeatRule.Yearly;
        await t.Tasks.UpdateAsync(task);
        Assert.Equal(28, (await Get(t, task.Id)).RepeatAnchorDay);
    }

    [Fact]
    public async Task Update_with_no_rule_clears_rule_and_anchor_but_keeps_the_task()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(NewTask(Dec31, rule: RepeatRule.Daily));
        task.RepeatRule = null;
        await t.Tasks.UpdateAsync(task);
        var read = await Get(t, task.Id);
        Assert.Null(read.RepeatRule);
        Assert.Null(read.RepeatAnchorDay);
        Assert.Equal(Dec31.Date, read.DueDate!.Value.Date);
    }

    [Fact]
    public async Task Update_with_a_rule_but_no_due_date_is_refused_and_changes_nothing()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(NewTask(Dec31, rule: RepeatRule.Daily));
        task.DueDate = null;
        await Assert.ThrowsAsync<ArgumentException>(() => t.Tasks.UpdateAsync(task));
        Assert.NotNull((await Get(t, task.Id)).DueDate);
    }

    [Fact]
    public async Task Changing_the_due_date_clears_the_snooze()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(NewTask(Dec31, true, snooze: new DateTime(2026, 12, 31, 15, 0, 0)));
        task.DueDate = Dec31.AddDays(1);
        await t.Tasks.UpdateAsync(task);
        Assert.Null((await Get(t, task.Id)).SnoozedUntil);
    }

    [Fact]
    public async Task Saving_without_a_new_due_date_keeps_the_snooze()
    {
        using var t = await TestDb.CreateAsync();
        var snooze = new DateTime(2026, 12, 31, 15, 0, 0);
        var task = await t.Tasks.InsertAsync(NewTask(Dec31, true, snooze: snooze));
        task.Title = "renamed";
        task.SnoozedUntil = null;   // the copy held by the screen may be stale: the database value counts
        await t.Tasks.UpdateAsync(task);
        var read = await Get(t, task.Id);
        Assert.Equal("renamed", read.Title);
        Assert.Equal(snooze, read.SnoozedUntil);
    }
}

/// <summary>An upgrade from a real 1.1.0 database (schema 2) keeps every task and makes the safety copy.</summary>
public sealed class UpgradeFrom110Tests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "TaskIsland-110-" + Guid.NewGuid().ToString("N"));

    public void Dispose()
    {
        SqliteConnection.ClearAllPools();
        try { Directory.Delete(_root, true); } catch (IOException) { }
    }

    [Fact]
    public async Task A_1_1_0_database_is_upgraded_keeps_its_tasks_and_is_copied_first()
    {
        var paths = new AppPaths(_root);
        paths.EnsureCreated();
        var fixture = Path.Combine(AppContext.BaseDirectory, "Fixtures", "taskisland-1.1.0.db");
        File.Copy(fixture, paths.DatabasePath);

        var clock = new FakeClock();
        var db = new Database(paths);
        db.BeforeUpgrade = from => new BackupService(db, clock).BackupBeforeUpgradeAsync(from);
        await db.InitializeAsync();

        var tasks = await new SqliteTaskRepository(db, clock).GetAllAsync();
        Assert.Equal(7, tasks.Count);
        Assert.Equal(1, tasks.Count(x => x.IsCompleted));
        Assert.All(tasks, x => { Assert.Null(x.RepeatRule); Assert.Null(x.SnoozedUntil); Assert.Null(x.NextTaskId); });

        await using (var conn = await db.OpenAsync())
            Assert.Equal(Migrations.Latest, await Database.GetUserVersionAsync(conn));

        var copy = Assert.Single(Directory.GetFiles(paths.BackupsDir, "pre-upgrade-v2-*.db"));
        await using var c2 = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = copy, Mode = SqliteOpenMode.ReadOnly, Pooling = false }.ToString());
        await c2.OpenAsync();
        Assert.Equal(2, await Database.GetUserVersionAsync(c2));
        Assert.Equal(7, await c2.ScalarAsync<long>(null, "SELECT COUNT(*) FROM Tasks"));
    }
}

/// <summary>Ticking is one transaction and one method (docs/V1.2-BUILD.md, A3).</summary>
public class TickTests
{
    private const long P = TestDb.PersonalId;

    [Fact]
    public async Task Ticking_twice_keeps_the_first_completion_time()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(task.Id, true);
        var first = (await t.Tasks.GetAllAsync()).Single().CompletedAt;
        t.Clock.Advance(TimeSpan.FromHours(3));
        var again = await t.Tasks.SetCompletedAsync(task.Id, true);

        Assert.Equal(new TickResult(), again);
        var read = (await t.Tasks.GetAllAsync()).Single();
        Assert.Equal(first, read.CompletedAt);
        Assert.True(read.IsCompleted);
    }

    [Fact]
    public async Task Unticking_an_open_task_changes_nothing()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        var before = (await t.Tasks.GetAllAsync()).Single().UpdatedAt;
        t.Clock.Advance(TimeSpan.FromHours(1));
        await t.Tasks.SetCompletedAsync(task.Id, false);
        Assert.Equal(before, (await t.Tasks.GetAllAsync()).Single().UpdatedAt);
    }

    [Fact]
    public async Task Ticking_clears_the_snooze()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.InsertAsync(new TaskItem
        {
            ListId = P, Title = "a", DueDate = new DateTime(2026, 12, 20, 9, 0, 0), DueHasTime = true,
            SnoozedUntil = new DateTime(2026, 12, 20, 9, 10, 0),
        });
        await t.Tasks.SetCompletedAsync(task.Id, true);
        Assert.Null((await t.Tasks.GetAllAsync()).Single().SnoozedUntil);
    }

    [Fact]
    public async Task Unticking_restores_an_open_task_without_a_completion_time()
    {
        using var t = await TestDb.CreateAsync();
        var task = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(task.Id, true);
        await t.Tasks.SetCompletedAsync(task.Id, false);
        var read = (await t.Tasks.GetAllAsync()).Single();
        Assert.False(read.IsCompleted);
        Assert.Null(read.CompletedAt);
    }
}

/// <summary>Ticking a repeating task creates the next one; unticking takes it away again (docs/V1.2-BUILD.md, B2).</summary>
public class RepeatTickTests
{
    private const long P = TestDb.PersonalId;

    /// <summary>The fake clock shows this local time (the database keeps UTC).</summary>
    private static void SetNow(TestDb t, int y, int m, int d, int h = 10, int min = 0) =>
        t.Clock.UtcNow = new DateTime(y, m, d, h, min, 0, DateTimeKind.Local).ToUniversalTime();

    private static Task<TaskItem> Make(TestDb t, DateTime due, bool hasTime, RepeatRule rule, int? anchor = null, string title = "Water plants") =>
        t.Tasks.InsertAsync(new TaskItem
        {
            ListId = P, Title = title, Description = "notes", Priority = Priority.High, DueDate = due, DueHasTime = hasTime,
            RepeatRule = rule, RepeatAnchorDay = anchor,
        });

    private static async Task<List<TaskItem>> All(TestDb t) => (await t.Tasks.GetAllAsync(includeDeleted: true)).ToList();

    [Fact]
    public async Task Ticking_creates_the_next_task_with_the_same_content()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);

        var result = await t.Tasks.SetCompletedAsync(a.Id, true);

        var all = await All(t);
        Assert.Equal(2, all.Count);
        var old = all.Single(x => x.Id == a.Id);
        var next = all.Single(x => x.Id != a.Id);
        Assert.True(old.IsCompleted);
        Assert.Equal(RepeatRule.Daily, old.RepeatRule);       // the ticked one keeps its rule
        Assert.Equal(next.Id, old.NextTaskId);
        Assert.Equal(new TickResult(next.Id, new DateTime(2026, 12, 17, 8, 0, 0), true), result);
        Assert.False(next.IsCompleted);
        Assert.Equal("Water plants", next.Title);
        Assert.Equal("notes", next.Description);
        Assert.Equal(Priority.High, next.Priority);
        Assert.Equal(P, next.ListId);
        Assert.Equal(new DateTime(2026, 12, 17, 8, 0, 0), next.DueDate);
        Assert.True(next.DueHasTime);
        Assert.Equal(RepeatRule.Daily, next.RepeatRule);
        Assert.Equal(16, next.RepeatAnchorDay);
        Assert.Null(next.SnoozedUntil);
        Assert.Null(next.ReminderShownAt);
        Assert.Null(next.EarlyReminderShownAt);
        Assert.Null(next.NextTaskId);
        Assert.Equal(next.CreatedAt, next.UpdatedAt);
        Assert.Equal(t.Clock.UtcNow, next.CreatedAt);
    }

    [Fact]
    public async Task A_task_without_a_rule_makes_no_next_task()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "plain", Priority.Low, new DateTime(2026, 12, 16));
        var result = await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal(new TickResult(), result);
        Assert.Single(await All(t));
    }

    [Fact]
    public async Task A_late_tick_jumps_to_the_next_date_still_to_come()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16, 10);
        var a = await Make(t, new DateTime(2026, 12, 10, 20, 0, 0), true, RepeatRule.Daily);
        var result = await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal(new DateTime(2026, 12, 16, 20, 0, 0), result.NextDue);
        Assert.Equal(2, (await All(t)).Count);   // missed days are not piled up
    }

    [Fact]
    public async Task A_monthly_task_on_the_31st_returns_to_the_31st_after_a_short_month()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2027, 2, 28, 10);
        var a = await Make(t, new DateTime(2027, 2, 28), false, RepeatRule.Monthly, anchor: 31);
        var result = await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal(new DateTime(2027, 3, 31), result.NextDue);
        Assert.False(result.NextHasTime);
        Assert.Equal(31, (await All(t)).Single(x => x.Id == result.NextTaskId).RepeatAnchorDay);
    }

    [Fact]
    public async Task Unticking_removes_an_untouched_next_task_and_keeps_the_rule()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);
        await t.Tasks.SetCompletedAsync(a.Id, true);

        var result = await t.Tasks.SetCompletedAsync(a.Id, false);

        Assert.True(result.NextRemoved);
        var only = Assert.Single(await All(t));
        Assert.False(only.IsCompleted);
        Assert.Equal(RepeatRule.Daily, only.RepeatRule);
        Assert.Null(only.NextTaskId);
    }

    [Fact]
    public async Task Ticking_and_unticking_ten_times_leaves_one_open_task_and_no_extra_rows()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Weekly);
        for (int i = 0; i < 10; i++)
        {
            await t.Tasks.SetCompletedAsync(a.Id, true);
            await t.Tasks.SetCompletedAsync(a.Id, false);
        }
        var only = Assert.Single(await All(t));
        Assert.Equal(a.Id, only.Id);
        Assert.False(only.IsCompleted);
        // and one more tick still works normally
        await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal(2, (await All(t)).Count);
    }

    [Fact]
    public async Task Unticking_after_the_next_task_was_deleted_keeps_the_rule()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);
        var next = (await t.Tasks.SetCompletedAsync(a.Id, true)).NextTaskId!.Value;
        await t.Tasks.SoftDeleteAsync(next);
        await t.Tasks.PurgeDeletedAsync();

        var result = await t.Tasks.SetCompletedAsync(a.Id, false);

        Assert.True(result.NextRemoved);
        var only = Assert.Single(await All(t));
        Assert.Equal(RepeatRule.Daily, only.RepeatRule);
        Assert.Null(only.NextTaskId);
    }

    [Fact]
    public async Task Unticking_keeps_a_next_task_the_user_changed_and_ends_the_old_repeat()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);
        var nextId = (await t.Tasks.SetCompletedAsync(a.Id, true)).NextTaskId!.Value;
        t.Clock.Advance(TimeSpan.FromMinutes(5));
        var next = (await All(t)).Single(x => x.Id == nextId);
        next.Title = "Water the plants (renamed)";
        await t.Tasks.UpdateAsync(next);

        var result = await t.Tasks.SetCompletedAsync(a.Id, false);

        Assert.False(result.NextRemoved);
        var all = await All(t);
        Assert.Equal(2, all.Count);
        var old = all.Single(x => x.Id == a.Id);
        Assert.Null(old.RepeatRule);
        Assert.Null(old.RepeatAnchorDay);
        Assert.Null(old.NextTaskId);
        Assert.Equal(RepeatRule.Daily, all.Single(x => x.Id == nextId).RepeatRule);   // the kept one carries on
    }

    [Fact]
    public async Task Unticking_keeps_a_next_task_that_was_already_ticked()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);
        var nextId = (await t.Tasks.SetCompletedAsync(a.Id, true)).NextTaskId!.Value;
        await t.Tasks.SetCompletedAsync(nextId, true);

        await t.Tasks.SetCompletedAsync(a.Id, false);

        Assert.Equal(3, (await All(t)).Count);   // the old one, the ticked next one and its own next one
        Assert.Null((await All(t)).Single(x => x.Id == a.Id).RepeatRule);
    }

    [Fact]
    public async Task Reminder_marks_and_reordering_do_not_count_as_changes_by_the_user()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);
        var nextId = (await t.Tasks.SetCompletedAsync(a.Id, true)).NextTaskId!.Value;
        t.Clock.Advance(TimeSpan.FromHours(1));
        await t.Tasks.MarkReminderShownAsync(nextId);
        await t.Tasks.MarkEarlyReminderShownAsync(nextId);
        await t.Tasks.ReorderAsync(P, Priority.High, (await All(t)).Where(x => x.Priority == Priority.High).Select(x => x.Id).ToList());

        var result = await t.Tasks.SetCompletedAsync(a.Id, false);

        Assert.True(result.NextRemoved);
        Assert.Single(await All(t));
    }

    [Fact]
    public async Task A_failure_while_creating_the_next_task_leaves_the_task_unticked()
    {
        using var t = await TestDb.CreateAsync();
        SetNow(t, 2026, 12, 16);
        var a = await Make(t, new DateTime(2026, 12, 16, 8, 0, 0), true, RepeatRule.Daily);
        await using (var conn = await t.Db.OpenAsync())
            await Database.ExecAsync(conn,
                "CREATE TRIGGER no_copies BEFORE INSERT ON Tasks BEGIN SELECT RAISE(ABORT, 'insert refused'); END;");

        await Assert.ThrowsAnyAsync<Exception>(() => t.Tasks.SetCompletedAsync(a.Id, true));

        var only = Assert.Single(await All(t));
        Assert.False(only.IsCompleted);
        Assert.Null(only.CompletedAt);
        Assert.Null(only.NextTaskId);
    }

    [Fact]
    public async Task A_series_with_no_next_date_ticks_normally()
    {
        using var t = await TestDb.CreateAsync();
        var a = await Make(t, new DateTime(9990, 12, 31), false, RepeatRule.Yearly, anchor: 31);
        var result = await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal(new TickResult(), result);
        Assert.Single(await All(t));
    }
}

/// <summary>Adding a task with a typed date and repeat (docs/V1.2-BUILD.md, B5).</summary>
public class AddWithRepeatTests
{
    [Fact]
    public async Task Add_with_a_due_date_and_repeat_saves_both()
    {
        using var t = await TestDb.CreateAsync();
        var due = new DateTime(2026, 12, 18, 20, 0, 0);
        var added = await t.Tasks.AddAsync(TestDb.PersonalId, "Gym", Priority.Medium, due, true, null, RepeatRule.Weekly);
        Assert.Equal(RepeatRule.Weekly, added.RepeatRule);
        Assert.Equal(18, added.RepeatAnchorDay);
        Assert.Equal(due, added.DueDate);
        Assert.True(added.DueHasTime);
    }

    [Fact]
    public async Task Add_with_a_repeat_but_no_due_date_is_refused()
    {
        using var t = await TestDb.CreateAsync();
        await Assert.ThrowsAsync<ArgumentException>(() =>
            t.Tasks.AddAsync(TestDb.PersonalId, "Gym", Priority.Medium, null, false, null, RepeatRule.Daily));
        Assert.Empty(await t.Tasks.GetAllAsync());
    }
}

/// <summary>Snooze in the database (docs/V1.2-BUILD.md, C1).</summary>
public class SnoozeStorageTests
{
    private const long P = TestDb.PersonalId;
    private static readonly DateTime Due = new(2026, 12, 16, 9, 0, 0);

    private static Task<TaskItem> Timed(TestDb t, string title = "T") =>
        t.Tasks.InsertAsync(new TaskItem { ListId = P, Title = title, DueDate = Due, DueHasTime = true });

    private static async Task<TaskItem> Get(TestDb t, long id) => (await t.Tasks.GetAllAsync(includeDeleted: true)).Single(x => x.Id == id);

    [Fact]
    public async Task Snooze_sets_the_time_clears_the_shown_mark_and_stamps_the_change()
    {
        using var t = await TestDb.CreateAsync();
        var a = await Timed(t);
        await t.Tasks.MarkReminderShownAsync(a.Id);
        t.Clock.Advance(TimeSpan.FromMinutes(1));

        await t.Tasks.SnoozeAsync([a.Id], new DateTime(2026, 12, 16, 9, 10, 0));

        var read = await Get(t, a.Id);
        Assert.Equal(new DateTime(2026, 12, 16, 9, 10, 0), read.SnoozedUntil);
        Assert.Null(read.ReminderShownAt);
        Assert.Equal(t.Clock.UtcNow, read.UpdatedAt);
    }

    [Fact]
    public async Task Snooze_skips_done_deleted_missing_and_dateless_tasks_and_changes_the_rest()
    {
        using var t = await TestDb.CreateAsync();
        var open = await Timed(t, "open");
        var done = await Timed(t, "done");
        var gone = await Timed(t, "gone");
        var plain = await t.Tasks.AddAsync(P, "no date", Priority.Low);
        await t.Tasks.SetCompletedAsync(done.Id, true);
        await t.Tasks.SoftDeleteAsync(gone.Id);

        await t.Tasks.SnoozeAsync([open.Id, done.Id, gone.Id, plain.Id, 9999], new DateTime(2026, 12, 16, 9, 10, 0));

        Assert.NotNull((await Get(t, open.Id)).SnoozedUntil);
        Assert.Null((await Get(t, done.Id)).SnoozedUntil);
        Assert.Null((await Get(t, gone.Id)).SnoozedUntil);
        Assert.Null((await Get(t, plain.Id)).SnoozedUntil);
    }

    [Fact]
    public async Task Snooze_with_no_ids_does_nothing()
    {
        using var t = await TestDb.CreateAsync();
        await t.Tasks.SnoozeAsync([], new DateTime(2026, 12, 16, 9, 10, 0));
    }

    [Fact]
    public async Task Snoozing_twice_keeps_the_last_time()
    {
        using var t = await TestDb.CreateAsync();
        var a = await Timed(t);
        await t.Tasks.SnoozeAsync([a.Id], new DateTime(2026, 12, 16, 9, 10, 0));
        await t.Tasks.SnoozeAsync([a.Id], new DateTime(2026, 12, 17, 9, 0, 0));
        Assert.Equal(new DateTime(2026, 12, 17, 9, 0, 0), (await Get(t, a.Id)).SnoozedUntil);
    }

    /// <summary>What ReminderService does on every check, with the real scheduler, marks and repository.</summary>
    private sealed class Sim(TestDb t)
    {
        public Dictionary<long, DateTime> Notified = [];

        public async Task<List<long>> CheckAsync(DateTime now)
        {
            var tasks = await t.Tasks.GetAllAsync();
            ReminderMarks.Reconcile(Notified, tasks, early: false);
            var view = tasks.Select(x =>
            {
                var m = ReminderScheduler.GetReminderMoment(x);
                if (m is not null && Notified.TryGetValue(x.Id, out var mark) && mark == m) { var c = x.Clone(); c.ReminderShownAt ??= DateTime.UtcNow; return c; }
                return x;
            }).ToList();
            var fired = ReminderScheduler.GetOverdue(view, now).Where(r => !(Notified.TryGetValue(r.Task.Id, out var m) && m == r.Moment)).ToList();
            foreach (var r in fired)
            {
                Notified[r.Task.Id] = r.Moment;
                await t.Tasks.MarkReminderShownAsync(r.Task.Id);
            }
            return fired.Select(r => r.Task.Id).ToList();
        }
    }

    [Fact]
    public async Task The_whole_chain_fires_once_at_the_due_time_then_once_after_the_snooze()
    {
        using var t = await TestDb.CreateAsync();
        var a = await Timed(t);
        var sim = new Sim(t);

        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(-1)));                     // not yet
        Assert.Equal([a.Id], await sim.CheckAsync(Due));                            // fires at the due time
        Assert.Empty(await sim.CheckAsync(Due.AddSeconds(30)));                     // not again
        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(1)));

        await t.Tasks.SnoozeAsync([a.Id], Due.AddMinutes(11));                      // snoozed at 09:01 to 09:11
        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(1)));                      // reload: not fired before the time
        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(10).AddSeconds(59)));
        Assert.Equal([a.Id], await sim.CheckAsync(Due.AddMinutes(11)));             // fired once at the time
        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(11).AddSeconds(5)));       // not again after a reload
        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(30)));
    }

    [Fact]
    public async Task A_restart_after_the_snooze_time_fires_once_and_a_restart_before_it_does_not()
    {
        using var t = await TestDb.CreateAsync();
        var a = await Timed(t);
        var first = new Sim(t);
        await first.CheckAsync(Due);
        await t.Tasks.SnoozeAsync([a.Id], Due.AddMinutes(10));

        Assert.Empty(await new Sim(t).CheckAsync(Due.AddMinutes(5)));               // restart while snoozed
        var restarted = new Sim(t);
        Assert.Equal([a.Id], await restarted.CheckAsync(Due.AddHours(3)));          // app was closed past the time
        Assert.Empty(await new Sim(t).CheckAsync(Due.AddHours(3).AddMinutes(1)));   // and the next restart is quiet
    }

    [Fact]
    public async Task Changing_the_due_date_of_a_snoozed_task_makes_it_fire_at_the_new_due_time()
    {
        using var t = await TestDb.CreateAsync();
        var a = await Timed(t);
        await t.Tasks.SnoozeAsync([a.Id], Due.AddHours(5));
        var task = await Get(t, a.Id);
        task.DueDate = Due.AddHours(1);
        await t.Tasks.UpdateAsync(task);

        var sim = new Sim(t);
        Assert.Empty(await sim.CheckAsync(Due.AddMinutes(59)));
        Assert.Equal([a.Id], await sim.CheckAsync(Due.AddHours(1)));
    }
}

/// <summary>Clearing exactly the completed tasks the Today view shows (docs/V1.2-BUILD.md, D2).</summary>
public class ClearCompletedByIdsTests
{
    private const long P = TestDb.PersonalId;

    [Fact]
    public async Task Only_the_given_completed_tasks_are_cleared()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        var b = await t.Tasks.AddAsync(P, "b", Priority.Medium);
        var c = await t.Tasks.AddAsync(P, "c", Priority.Medium);   // open
        await t.Tasks.SetCompletedAsync(a.Id, true);
        await t.Tasks.SetCompletedAsync(b.Id, true);

        int n = await t.Tasks.ClearCompletedAsync([a.Id, c.Id, 9999]);

        Assert.Equal(1, n);                                          // c is open, 9999 does not exist
        var left = (await t.Tasks.GetAllAsync()).Select(x => x.Id).ToHashSet();
        Assert.DoesNotContain(a.Id, left);
        Assert.Contains(b.Id, left);                                 // completed but not asked for
        Assert.Contains(c.Id, left);
    }

    [Fact]
    public async Task An_empty_list_clears_nothing()
    {
        using var t = await TestDb.CreateAsync();
        Assert.Equal(0, await t.Tasks.ClearCompletedAsync(Array.Empty<long>()));
    }
}
