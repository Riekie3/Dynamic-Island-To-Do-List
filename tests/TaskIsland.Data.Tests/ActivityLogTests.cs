using Microsoft.Data.Sqlite;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.Data.Tests;

/// <summary>Database version 5: DoneLog and FocusLog (docs/V1.2-BUILD.md, F1).</summary>
public class ActivityLogTests
{
    private const long P = TestDb.PersonalId;
    private static readonly DateTime Far = new(2100, 1, 1, 0, 0, 0, DateTimeKind.Utc);
    private static readonly DateTime Past = new(2000, 1, 1, 0, 0, 0, DateTimeKind.Utc);

    private static async Task<long> Count(TestDb t, string table) => await t.ScalarAsync<long>($"SELECT COUNT(*) FROM {table}");

    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    public async Task Upgrading_copies_completed_tasks_into_the_log_and_notes_when_it_started(int from)
    {
        var root = Path.Combine(Path.GetTempPath(), "TaskIsland-act-" + Guid.NewGuid().ToString("N"));
        try
        {
            var paths = new AppPaths(root);
            paths.EnsureCreated();
            await using (var conn = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = paths.DatabasePath, Pooling = false }.ToString()))
            {
                await conn.OpenAsync();
                foreach (var m in Migrations.All.Where(m => m.Version <= from)) await Database.ExecAsync(conn, m.Sql);
                await Database.ExecAsync(conn, """
                    INSERT INTO Tasks (ListId, Title, IsCompleted, CreatedAt, UpdatedAt, CompletedAt)
                      VALUES (1, 'done a', 1, '2026-11-01T08:00:00.0000000Z', '2026-11-02T08:00:00.0000000Z', '2026-11-02T08:00:00.0000000Z');
                    INSERT INTO Tasks (ListId, Title, IsCompleted, CreatedAt, UpdatedAt, CompletedAt)
                      VALUES (1, 'done b', 1, '2026-11-01T08:00:00.0000000Z', '2026-11-03T09:30:00.0000000Z', '2026-11-03T09:30:00.0000000Z');
                    INSERT INTO Tasks (ListId, Title, IsCompleted, CreatedAt, UpdatedAt)
                      VALUES (1, 'open', 0, '2026-11-01T08:00:00.0000000Z', '2026-11-01T08:00:00.0000000Z');
                    INSERT INTO Tasks (ListId, Title, IsCompleted, CreatedAt, UpdatedAt, CompletedAt, DeletedAt)
                      VALUES (1, 'deleted', 1, '2026-11-01T08:00:00.0000000Z', '2026-11-03T09:30:00.0000000Z', '2026-11-03T09:30:00.0000000Z', '2026-11-04T09:30:00.0000000Z');
                    """ + $"PRAGMA user_version = {from};");
            }
            var db = new Database(paths);
            await db.InitializeAsync();
            var log = new SqliteActivityLog(db);
            var done = await log.GetDoneAsync(Past, Far);
            Assert.Equal([new DateTime(2026, 11, 2, 8, 0, 0, DateTimeKind.Utc), new DateTime(2026, 11, 3, 9, 30, 0, DateTimeKind.Utc)], done.ToArray());
            Assert.NotNull(await log.GetStartedAsync());
            Assert.Equal(new DateTime(2026, 11, 2, 8, 0, 0, DateTimeKind.Utc), await log.GetOldestAsync());
        }
        finally
        {
            SqliteConnection.ClearAllPools();
            try { Directory.Delete(root, true); } catch (IOException) { }
        }
    }

    [Fact]
    public async Task A_fresh_database_has_empty_logs_and_no_start_note()
    {
        using var t = await TestDb.CreateAsync();
        Assert.Equal(0, await Count(t, "DoneLog"));
        Assert.Equal(0, await Count(t, "FocusLog"));
        Assert.Null(await t.Activity.GetStartedAsync());
        Assert.Null(await t.Activity.GetOldestAsync());
    }

    [Fact]
    public async Task Ticking_adds_a_line_with_the_tick_moment_and_unticking_takes_it_away()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal([t.Clock.UtcNow], (await t.Activity.GetDoneAsync(Past, Far)).ToArray());
        await t.Tasks.SetCompletedAsync(a.Id, false);
        Assert.Equal(0, await Count(t, "DoneLog"));
    }

    [Fact]
    public async Task Ticking_twice_in_a_row_adds_one_line()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        Assert.Equal(1, await Count(t, "DoneLog"));
        await t.Tasks.SetCompletedAsync(a.Id, false);
        await t.Tasks.SetCompletedAsync(a.Id, false);
        Assert.Equal(0, await Count(t, "DoneLog"));
    }

    [Fact]
    public async Task Unticking_removes_only_the_newest_line_of_that_task()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        var b = await t.Tasks.AddAsync(P, "b", Priority.Medium);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        t.Clock.Advance(TimeSpan.FromHours(1));
        await t.Tasks.SetCompletedAsync(b.Id, true);
        t.Clock.Advance(TimeSpan.FromHours(1));
        await t.Tasks.SetCompletedAsync(a.Id, false);
        t.Clock.Advance(TimeSpan.FromHours(1));
        await t.Tasks.SetCompletedAsync(a.Id, true);
        t.Clock.Advance(TimeSpan.FromHours(1));
        await t.Tasks.SetCompletedAsync(a.Id, false);   // takes away the second tick of a, never b's line
        Assert.Equal(1, await t.ScalarAsync<long>("SELECT COUNT(*) FROM DoneLog WHERE TaskId = " + b.Id));
        Assert.Equal(1, await Count(t, "DoneLog"));
    }

    [Fact]
    public async Task Ticking_a_repeating_task_logs_the_tick_not_the_new_task()
    {
        using var t = await TestDb.CreateAsync();
        var rep = await t.Tasks.InsertAsync(new TaskItem
            { ListId = P, Title = "rep", DueDate = new DateTime(2026, 11, 1, 9, 0, 0), DueHasTime = true, RepeatRule = RepeatRule.Daily });
        var tick = await t.Tasks.SetCompletedAsync(rep.Id, true);
        Assert.Equal(1, await Count(t, "DoneLog"));
        Assert.Equal(rep.Id, await t.ScalarAsync<long>("SELECT TaskId FROM DoneLog"));
        await t.Tasks.SetCompletedAsync(rep.Id, false);   // the untouched next task goes away, and so does the line
        Assert.Equal(0, await Count(t, "DoneLog"));
        Assert.NotNull(tick.NextTaskId);
    }

    [Fact]
    public async Task The_history_survives_clear_completed_and_a_purge()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        await t.Tasks.ClearCompletedAsync();
        await t.Tasks.PurgeDeletedAsync();
        Assert.Empty(await t.Tasks.GetAllAsync(includeDeleted: true));
        Assert.Equal(1, await Count(t, "DoneLog"));
        Assert.Single(await t.Activity.GetDoneAsync(Past, Far));
    }

    [Fact]
    public async Task Deleting_a_list_keeps_the_history()
    {
        using var t = await TestDb.CreateAsync();
        var list = await t.Lists.CreateAsync("Temp", "#112233");
        var a = await t.Tasks.InsertAsync(new TaskItem { ListId = list.Id, Title = "a" });
        await t.Tasks.SetCompletedAsync(a.Id, true);
        await t.Lists.DeleteAsync(list.Id, null);
        Assert.Equal(1, await Count(t, "DoneLog"));
    }

    [Fact]
    public async Task Reset_to_first_run_empties_both_logs()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        await t.Activity.AddFocusAsync(a.Id, t.Clock.UtcNow, 25);
        await new DataMaintenanceService(t.Db, t.Backup).ResetToFirstRunAsync();
        Assert.Equal(0, await Count(t, "DoneLog"));
        Assert.Equal(0, await Count(t, "FocusLog"));
    }

    [Fact]
    public async Task Replacing_everything_empties_both_logs_and_importing_completed_tasks_adds_no_lines()
    {
        using var t = await TestDb.CreateAsync();
        var a = await t.Tasks.AddAsync(P, "a", Priority.Medium);
        await t.Tasks.SetCompletedAsync(a.Id, true);
        await t.Activity.AddFocusAsync(a.Id, t.Clock.UtcNow, 25);
        var created = new DateTime(2026, 3, 1, 9, 0, 0, DateTimeKind.Utc);
        var data = new TransferData([new("Personal", "#1E90FF", 0)],
            [new(null, "imported done", null, Priority.Medium, true, created, created, created, null, false, 0)]);
        await t.Import.ImportAsync(data, ImportMode.Replace);
        Assert.Equal(0, await Count(t, "DoneLog"));
        Assert.Equal(0, await Count(t, "FocusLog"));
        await t.Import.ImportAsync(new TransferData([new("Personal", "#1E90FF", 0)],
            [new(null, "another done", null, Priority.Medium, true, created, created, created, null, false, 0)]), ImportMode.Merge);
        Assert.Equal(0, await Count(t, "DoneLog"));
    }

    [Fact]
    public async Task Done_moments_are_read_from_inclusive_to_exclusive_oldest_first()
    {
        using var t = await TestDb.CreateAsync();
        var start = t.Clock.UtcNow;
        foreach (var h in new[] { 2, 0, 1 })
        {
            var task = await t.Tasks.AddAsync(P, "t" + h, Priority.Medium);
            t.Clock.UtcNow = start.AddHours(h);
            await t.Tasks.SetCompletedAsync(task.Id, true);
        }
        var got = await t.Activity.GetDoneAsync(start, start.AddHours(2));
        Assert.Equal([start, start.AddHours(1)], got.ToArray());
    }

    [Fact]
    public async Task Focus_sessions_are_stored_and_read_by_start_time()
    {
        using var t = await TestDb.CreateAsync();
        var s = t.Clock.UtcNow;
        await t.Activity.AddFocusAsync(7, s, 25);
        await t.Activity.AddFocusAsync(8, s.AddDays(1), 10);
        await t.Activity.AddFocusAsync(9, s.AddDays(2), 0);    // below one minute: ignored
        var got = await t.Activity.GetFocusAsync(s, s.AddDays(2));
        Assert.Equal([new FocusEntry(7, s, 25), new FocusEntry(8, s.AddDays(1), 10)], got.ToArray());
        Assert.Equal(2, await Count(t, "FocusLog"));
        Assert.Equal(s, await t.Activity.GetOldestAsync());
    }

    [Fact]
    public async Task The_log_tables_have_no_foreign_keys()
    {
        using var t = await TestDb.CreateAsync();
        // A line for a task that does not exist is fine: the history is not tied to the tasks.
        await t.Activity.AddFocusAsync(424242, t.Clock.UtcNow, 5);
        await using var conn = await t.Db.OpenAsync();
        await Database.ExecAsync(conn, "INSERT INTO DoneLog (TaskId, DoneAt) VALUES (424242, '2026-11-01T08:00:00.0000000Z')");
        Assert.Equal(1, await Count(t, "DoneLog"));
    }
}
