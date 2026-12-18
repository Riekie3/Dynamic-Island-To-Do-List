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
