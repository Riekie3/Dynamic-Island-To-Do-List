using Microsoft.Data.Sqlite;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.Data.Tests;

/// <summary>Database version 4: the Steps table and how tasks read and write their steps (docs/V1.2-BUILD.md, E1).</summary>
public class StepsStorageTests
{
    private const long P = TestDb.PersonalId;

    private static List<TaskStep> Steps(params string[] titles) => titles.Select(t => new TaskStep(0, t, false)).ToList();
    private static async Task<TaskItem> Get(TestDb t, long id) => (await t.Tasks.GetAllAsync()).Single(x => x.Id == id);

    private static async Task<TaskItem> TaskWithSteps(TestDb t, params string[] titles)
    {
        var task = await t.Tasks.InsertAsync(new TaskItem { ListId = P, Title = "T", Steps = Steps(titles) });
        return task;
    }

    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    public async Task A_database_from_an_older_version_is_upgraded_and_keeps_its_tasks(int from)
    {
        var root = Path.Combine(Path.GetTempPath(), "TaskIsland-steps-" + Guid.NewGuid().ToString("N"));
        try
        {
            var paths = new AppPaths(root);
            paths.EnsureCreated();
            await using (var conn = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = paths.DatabasePath, Pooling = false }.ToString()))
            {
                await conn.OpenAsync();
                foreach (var m in Migrations.All.Where(m => m.Version <= from)) await Database.ExecAsync(conn, m.Sql);
                await Database.ExecAsync(conn, "INSERT INTO Tasks (ListId, Title, CreatedAt, UpdatedAt) " +
                    $"VALUES (1, 'old task', '2026-11-01T08:00:00.000Z', '2026-11-01T08:00:00.000Z'); PRAGMA user_version = {from};");
            }
            var db = new Database(paths);
            await db.InitializeAsync();
            var tasks = new SqliteTaskRepository(db, new FakeClock());
            var task = (await tasks.GetAllAsync()).Single();
            Assert.Equal("old task", task.Title);
            Assert.Empty(task.Steps);
            await tasks.UpdateAsync(task, Steps("first"));
            Assert.Equal(["first"], (await tasks.GetAllAsync()).Single().Steps.Select(s => s.Title).ToArray());
            await using var conn2 = await db.OpenAsync();
            Assert.Equal(Migrations.Latest, await Database.GetUserVersionAsync(conn2));
        }
        finally
        {
            SqliteConnection.ClearAllPools();
            try { Directory.Delete(root, true); } catch (IOException) { }
        }
    }

    [Fact]
    public async Task Steps_survive_insert_and_read_in_order()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "one", "two", "three");
        Assert.Equal(["one", "two", "three"], saved.Steps.Select(s => s.Title).ToArray());
        Assert.All(saved.Steps, s => Assert.True(s.Id > 0));
        Assert.Equal(["one", "two", "three"], (await Get(t, saved.Id)).Steps.Select(s => s.Title).ToArray());
    }

    [Fact]
    public async Task A_task_without_steps_has_an_empty_list()
    {
        using var t = await TestDb.CreateAsync();
        var plain = await t.Tasks.AddAsync(P, "plain", Priority.Medium);
        Assert.Empty((await Get(t, plain.Id)).Steps);
    }

    [Fact]
    public async Task Update_with_null_leaves_the_steps_alone()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "one", "two");
        saved.Title = "renamed";
        await t.Tasks.UpdateAsync(saved);
        var read = await Get(t, saved.Id);
        Assert.Equal("renamed", read.Title);
        Assert.Equal(2, read.Steps.Count);
    }

    [Fact]
    public async Task Update_with_a_list_adds_removes_renames_and_reorders_in_one_go()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "one", "two", "three");
        var s = saved.Steps;
        await t.Tasks.UpdateAsync(saved, [s[2], s[0] with { Title = "uno", IsDone = true }, new TaskStep(0, "four", false)]);
        var read = (await Get(t, saved.Id)).Steps;
        Assert.Equal(["three", "uno", "four"], read.Select(x => x.Title).ToArray());
        Assert.Equal([s[2].Id, s[0].Id], read.Take(2).Select(x => x.Id).ToArray());   // ids of kept steps stay
        Assert.True(read[1].IsDone);
        Assert.True(read[2].Id > 0 && read[2].Id != s[1].Id);
    }

    [Fact]
    public async Task Update_with_an_empty_list_removes_all_steps()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "one", "two");
        await t.Tasks.UpdateAsync(saved, []);
        Assert.Empty((await Get(t, saved.Id)).Steps);
        Assert.Equal(0, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
    }

    [Fact]
    public async Task A_step_id_that_belongs_to_another_task_is_stored_as_a_new_step()
    {
        using var t = await TestDb.CreateAsync();
        var a = await TaskWithSteps(t, "of a");
        var b = await TaskWithSteps(t, "of b");
        await t.Tasks.UpdateAsync(b, [a.Steps[0]]);
        Assert.Equal(["of a"], (await Get(t, a.Id)).Steps.Select(s => s.Title).ToArray());   // a is untouched
        Assert.Equal(["of a"], (await Get(t, b.Id)).Steps.Select(s => s.Title).ToArray());
        Assert.NotEqual(a.Steps[0].Id, (await Get(t, b.Id)).Steps[0].Id);
    }

    [Fact]
    public async Task Titles_are_trimmed()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "  spaced  ");
        Assert.Equal("spaced", saved.Steps[0].Title);
    }

    [Fact]
    public async Task Fifty_steps_are_fine_and_fifty_one_are_refused()
    {
        using var t = await TestDb.CreateAsync();
        var ok = await t.Tasks.InsertAsync(new TaskItem { ListId = P, Title = "ok", Steps = Steps(Enumerable.Range(1, 50).Select(i => "s" + i).ToArray()) });
        Assert.Equal(50, (await Get(t, ok.Id)).Steps.Count);
        await Assert.ThrowsAsync<ArgumentException>(() => t.Tasks.InsertAsync(new TaskItem
            { ListId = P, Title = "too many", Steps = Steps(Enumerable.Range(1, 51).Select(i => "s" + i).ToArray()) }));
        await Assert.ThrowsAsync<ArgumentException>(() => t.Tasks.UpdateAsync(ok, Steps(Enumerable.Range(1, 51).Select(i => "s" + i).ToArray())));
        Assert.Equal(50, (await Get(t, ok.Id)).Steps.Count);   // the refused update changed nothing
    }

    [Fact]
    public async Task Two_hundred_characters_are_fine_and_two_hundred_and_one_are_refused()
    {
        using var t = await TestDb.CreateAsync();
        var ok = await TaskWithSteps(t, new string('x', 200));
        Assert.Equal(200, (await Get(t, ok.Id)).Steps[0].Title.Length);
        await Assert.ThrowsAsync<ArgumentException>(() => t.Tasks.UpdateAsync(ok, Steps(new string('x', 201))));
        await Assert.ThrowsAsync<ArgumentException>(() => t.Tasks.UpdateAsync(ok, Steps("   ")));
        Assert.Equal(200, (await Get(t, ok.Id)).Steps[0].Title.Length);
    }

    [Fact]
    public async Task The_database_itself_refuses_a_step_that_is_too_long()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "x");
        await using var conn = await t.Db.OpenAsync();
        await Assert.ThrowsAsync<SqliteException>(() => Database.ExecAsync(conn,
            $"INSERT INTO Steps (TaskId, Title) VALUES ({saved.Id}, '{new string('y', 201)}')"));
        await Assert.ThrowsAsync<SqliteException>(() => Database.ExecAsync(conn,
            "INSERT INTO Steps (TaskId, Title) VALUES (9999, 'no such task')"));
    }

    [Fact]
    public async Task Ticking_a_step_changes_the_step_and_the_task_stamp()
    {
        using var t = await TestDb.CreateAsync();
        var saved = await TaskWithSteps(t, "one", "two");
        t.Clock.Advance(TimeSpan.FromMinutes(5));
        await t.Tasks.SetStepDoneAsync(saved.Steps[1].Id, true);
        var read = await Get(t, saved.Id);
        Assert.Equal(new[] { false, true }, read.Steps.Select(s => s.IsDone).ToArray());
        Assert.Equal(t.Clock.UtcNow, read.UpdatedAt);
        await t.Tasks.SetStepDoneAsync(saved.Steps[1].Id, false);
        Assert.All((await Get(t, saved.Id)).Steps, s => Assert.False(s.IsDone));
        await t.Tasks.SetStepDoneAsync(424242, true);   // a step that is gone: nothing happens
    }

    [Fact]
    public async Task Ticking_a_step_of_the_next_task_keeps_it_from_being_taken_away_on_untick()
    {
        using var t = await TestDb.CreateAsync();
        var due = new DateTime(2026, 11, 1, 9, 0, 0);
        var rep = await t.Tasks.InsertAsync(new TaskItem
            { ListId = P, Title = "rep", DueDate = due, DueHasTime = true, RepeatRule = RepeatRule.Daily, Steps = Steps("a") });
        var tick = await t.Tasks.SetCompletedAsync(rep.Id, true);
        var next = await Get(t, tick.NextTaskId!.Value);
        t.Clock.Advance(TimeSpan.FromMinutes(1));
        await t.Tasks.SetStepDoneAsync(next.Steps[0].Id, true);
        await t.Tasks.SetCompletedAsync(rep.Id, false);
        Assert.Contains(await t.Tasks.GetAllAsync(), x => x.Id == next.Id);   // touched, so it stays
    }

    [Fact]
    public async Task The_next_task_of_a_repeating_task_gets_the_steps_not_done()
    {
        using var t = await TestDb.CreateAsync();
        var rep = await t.Tasks.InsertAsync(new TaskItem
        {
            ListId = P, Title = "rep", DueDate = new DateTime(2026, 11, 1, 9, 0, 0), DueHasTime = true, RepeatRule = RepeatRule.Daily,
            Steps = [new TaskStep(0, "a", true), new TaskStep(0, "b", false)],
        });
        var tick = await t.Tasks.SetCompletedAsync(rep.Id, true);
        var next = await Get(t, tick.NextTaskId!.Value);
        Assert.Equal(["a", "b"], next.Steps.Select(s => s.Title).ToArray());
        Assert.All(next.Steps, s => Assert.False(s.IsDone));
        Assert.Equal(new[] { true, false }, (await Get(t, rep.Id)).Steps.Select(s => s.IsDone).ToArray());   // the ticked one keeps its own
        Assert.NotEqual(rep.Steps[0].Id, next.Steps[0].Id);
    }

    [Fact]
    public async Task Unticking_removes_the_untouched_next_task_together_with_its_steps()
    {
        using var t = await TestDb.CreateAsync();
        var rep = await t.Tasks.InsertAsync(new TaskItem
            { ListId = P, Title = "rep", DueDate = new DateTime(2026, 11, 1, 9, 0, 0), DueHasTime = true, RepeatRule = RepeatRule.Daily, Steps = Steps("a") });
        await t.Tasks.SetCompletedAsync(rep.Id, true);
        Assert.Equal(2, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
        await t.Tasks.SetCompletedAsync(rep.Id, false);
        Assert.Equal(1, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
    }

    [Fact]
    public async Task Purging_deleted_tasks_removes_their_steps()
    {
        using var t = await TestDb.CreateAsync();
        var gone = await TaskWithSteps(t, "a", "b");
        var kept = await TaskWithSteps(t, "c");
        await t.Tasks.SoftDeleteAsync(gone.Id);
        Assert.Equal(3, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));   // still there for Undo
        await t.Tasks.PurgeDeletedAsync();
        Assert.Equal(1, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
        Assert.Single((await Get(t, kept.Id)).Steps);
    }

    [Fact]
    public async Task Undo_of_a_delete_brings_the_steps_back()
    {
        using var t = await TestDb.CreateAsync();
        var task = await TaskWithSteps(t, "a", "b");
        await t.Tasks.SoftDeleteAsync(task.Id);
        Assert.Empty(await t.Tasks.GetAllAsync());
        Assert.Equal(2, (await t.Tasks.GetAllAsync(includeDeleted: true)).Single().Steps.Count);
        await t.Tasks.RestoreAsync(task.Id);
        Assert.Equal(["a", "b"], (await Get(t, task.Id)).Steps.Select(s => s.Title).ToArray());
    }

    [Fact]
    public async Task Deleting_a_list_removes_the_steps_of_its_tasks_but_moving_keeps_them()
    {
        using var t = await TestDb.CreateAsync();
        var l1 = await t.Lists.CreateAsync("Temp1", "#112233");
        var l2 = await t.Lists.CreateAsync("Temp2", "#112233");
        var a = await t.Tasks.InsertAsync(new TaskItem { ListId = l1.Id, Title = "a", Steps = Steps("x", "y") });
        var b = await t.Tasks.InsertAsync(new TaskItem { ListId = l2.Id, Title = "b", Steps = Steps("z") });
        await t.Lists.DeleteAsync(l1.Id, null);
        Assert.Equal(1, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
        await t.Lists.DeleteAsync(l2.Id, P);
        Assert.Equal(["z"], (await Get(t, b.Id)).Steps.Select(s => s.Title).ToArray());
    }

    [Fact]
    public async Task Reset_to_first_run_empties_the_table()
    {
        using var t = await TestDb.CreateAsync();
        await TaskWithSteps(t, "a", "b");
        var maintenance = new DataMaintenanceService(t.Db, t.Backup);
        await maintenance.ResetToFirstRunAsync();
        Assert.Equal(0, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
    }

    [Fact]
    public async Task Replacing_everything_removes_old_steps()
    {
        using var t = await TestDb.CreateAsync();
        await TaskWithSteps(t, "a", "b");
        await t.Tasks.ReplaceAllAsync(new TransferData([new TransferList("Personal", "#1E90FF", 0)], []));
        Assert.Equal(0, await t.ScalarAsync<long>("SELECT COUNT(*) FROM Steps"));
    }

    [Fact]
    public async Task Reading_all_tasks_uses_one_query_for_steps_and_attaches_them_to_the_right_task()
    {
        using var t = await TestDb.CreateAsync();
        var a = await TaskWithSteps(t, "a1", "a2");
        var plain = await t.Tasks.AddAsync(P, "plain", Priority.Medium);
        var b = await TaskWithSteps(t, "b1");
        var all = await t.Tasks.GetAllAsync();
        Assert.Equal(["a1", "a2"], all.Single(x => x.Id == a.Id).Steps.Select(s => s.Title).ToArray());
        Assert.Empty(all.Single(x => x.Id == plain.Id).Steps);
        Assert.Equal(["b1"], all.Single(x => x.Id == b.Id).Steps.Select(s => s.Title).ToArray());
    }
}
