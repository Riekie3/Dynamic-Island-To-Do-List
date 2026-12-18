using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using static TaskIsland.Core.Tests.TestData;

namespace TaskIsland.Core.Tests;

public class TaskScopeTests
{
    private static readonly DateTime Now = new(2026, 12, 16, 10, 0, 0);

    /// <summary>A moment on the given local date, as the UTC value the database stores.</summary>
    private static DateTime LocalToUtc(int day, int hour) => new DateTime(2026, 12, day, hour, 0, 0, DateTimeKind.Local).ToUniversalTime();

    [Fact]
    public void Default_scope_is_all_lists()
    {
        Assert.True(default(TaskScope).IsAll);
        Assert.True(default(TaskScope).Contains(Task(1)));
    }

    [Theory]
    [InlineData(0, true, false)]
    [InlineData(-1, false, true)]
    [InlineData(5, false, false)]
    [InlineData(-7, true, false)]
    public void From_id(long id, bool isAll, bool isToday)
    {
        var s = TaskScope.FromId(id, Now);
        Assert.Equal(isAll, s.IsAll);
        Assert.Equal(isToday, s.IsToday);
        Assert.Equal(id > 0 ? id : null, s.ListId);
    }

    [Fact]
    public void Deleted_tasks_are_in_no_scope()
    {
        var gone = Task(1, deletedAt: T0);
        Assert.False(TaskScope.All.Contains(gone));
        Assert.False(TaskScope.List(1).Contains(gone));
        Assert.False(TaskScope.Today(Now).Contains(Task(2, due: Now.Date, deletedAt: T0)));
    }

    [Fact]
    public void A_list_scope_holds_only_that_list()
    {
        Assert.True(TaskScope.List(2).Contains(Task(1, listId: 2)));
        Assert.False(TaskScope.List(2).Contains(Task(2, listId: 1)));
    }

    [Theory]
    [InlineData(2026, 12, 15, 0, true)]    // yesterday, date only
    [InlineData(2026, 11, 1, 0, true)]     // long ago
    [InlineData(2026, 12, 16, 0, true)]    // today, date only
    [InlineData(2026, 12, 16, 23, true)]   // today, later
    [InlineData(2026, 12, 17, 0, false)]   // tomorrow
    public void Today_holds_open_tasks_due_today_or_earlier(int y, int m, int d, int hour, bool expected)
    {
        var due = new DateTime(y, m, d, hour, 0, 0);
        Assert.Equal(expected, TaskScope.Today(Now).Contains(Task(1, due: due, hasTime: hour > 0)));
    }

    [Fact]
    public void Today_does_not_hold_open_tasks_without_a_due_date()
    {
        Assert.False(TaskScope.Today(Now).Contains(Task(1)));
    }

    [Fact]
    public void Today_holds_tasks_completed_today_whatever_their_due_date()
    {
        var scope = TaskScope.Today(Now);
        Assert.True(scope.Contains(Task(1, done: true, completedAt: LocalToUtc(16, 8))));
        Assert.True(scope.Contains(Task(2, done: true, completedAt: LocalToUtc(16, 8), due: new DateTime(2026, 12, 30))));
        Assert.False(scope.Contains(Task(3, done: true, completedAt: LocalToUtc(15, 23))));
        Assert.False(scope.Contains(Task(4, done: true, completedAt: LocalToUtc(17, 1))));
    }

    [Fact]
    public void Today_orders_late_tasks_first_then_by_due_moment_then_priority_then_id()
    {
        var tasks = new[]
        {
            Task(1, due: new DateTime(2026, 12, 16, 18, 0, 0), hasTime: true, priority: Priority.Low),
            Task(2, due: new DateTime(2026, 12, 16, 14, 0, 0), hasTime: true),
            Task(3, due: new DateTime(2026, 12, 15), hasTime: false),                                   // yesterday: late
            Task(4, due: new DateTime(2026, 12, 16, 8, 0, 0), hasTime: true),                           // earlier today: late
            Task(5, due: new DateTime(2026, 12, 16, 18, 0, 0), hasTime: true, priority: Priority.High), // same moment as 1, higher priority
            Task(6, due: new DateTime(2026, 12, 17), hasTime: false),                                   // tomorrow: not in Today
        };
        var ids = TaskSorter.Apply(tasks, TaskFilter.Active, TaskScope.Today(Now), [Personal]).Select(t => t.Id).ToArray();
        Assert.Equal([3L, 4L, 2L, 5L, 1L], ids);
    }

    [Fact]
    public void Today_completed_view_lists_what_was_finished_today_newest_first()
    {
        var tasks = new[]
        {
            Task(1, done: true, completedAt: LocalToUtc(16, 7)),
            Task(2, done: true, completedAt: LocalToUtc(16, 9)),
            Task(3, done: true, completedAt: LocalToUtc(15, 20)),
        };
        var ids = TaskSorter.Apply(tasks, TaskFilter.Completed, TaskScope.Today(Now), [Personal]).Select(t => t.Id).ToArray();
        Assert.Equal([2L, 1L], ids);
    }

    [Fact]
    public void The_old_list_id_overloads_still_give_the_same_answers()
    {
        var tasks = new[] { Task(1, listId: 1), Task(2, listId: 2), Task(3, listId: 2, done: true) };
        Assert.Equal(
            TaskSorter.Apply(tasks, TaskFilter.All, 2L, [Personal, Office]).Select(t => t.Id),
            TaskSorter.Apply(tasks, TaskFilter.All, TaskScope.List(2), [Personal, Office]).Select(t => t.Id));
        Assert.Equal(TaskStats.Compute(tasks, 2L), TaskStats.Compute(tasks, TaskScope.List(2)));
        Assert.Equal(TaskStats.Compute(tasks), TaskStats.Compute(tasks, TaskScope.All));
    }

    [Fact]
    public void Today_counts()
    {
        var tasks = new[]
        {
            Task(1, due: new DateTime(2026, 12, 15)),                              // open, late
            Task(2, due: new DateTime(2026, 12, 16, 15, 0, 0), hasTime: true),     // open
            Task(3, due: new DateTime(2026, 12, 20)),                              // not today
            Task(4, done: true, completedAt: LocalToUtc(16, 8)),                   // done today
            Task(5, done: true, completedAt: LocalToUtc(10, 8)),                   // done earlier
        };
        var s = TaskStats.Compute(tasks, TaskScope.Today(Now));
        Assert.Equal(3, s.Total);
        Assert.Equal(1, s.Completed);
        Assert.Equal(2, s.Outstanding);
        Assert.Equal(33, s.Percent);
    }
}
