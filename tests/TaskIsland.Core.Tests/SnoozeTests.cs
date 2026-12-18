using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using static TaskIsland.Core.Tests.TestData;

namespace TaskIsland.Core.Tests;

public class SnoozeRulesTests
{
    [Theory]
    [InlineData(SnoozeChoice.TenMinutes, "2026-12-16 10:07:42", "2026-12-16 10:17:00")]
    [InlineData(SnoozeChoice.TenMinutes, "2026-12-16 23:55:10", "2026-12-17 00:05:00")]
    [InlineData(SnoozeChoice.OneHour, "2026-12-16 10:07:42", "2026-12-16 11:07:00")]
    [InlineData(SnoozeChoice.OneHour, "2026-12-31 23:30:00", "2027-01-01 00:30:00")]
    [InlineData(SnoozeChoice.Tomorrow, "2026-12-16 10:07:42", "2026-12-17 09:00:00")]
    [InlineData(SnoozeChoice.Tomorrow, "2026-12-16 02:00:00", "2026-12-17 09:00:00")]   // after midnight it is still "tomorrow", not today
    [InlineData(SnoozeChoice.Tomorrow, "2026-12-31 20:00:00", "2027-01-01 09:00:00")]
    public void Until(SnoozeChoice choice, string now, string expected) =>
        Assert.Equal(DateTime.Parse(expected), SnoozeRules.Until(choice, DateTime.Parse(now)));

    [Fact]
    public void Every_choice_is_in_the_future()
    {
        var now = new DateTime(2026, 12, 16, 10, 0, 59);
        foreach (var c in Enum.GetValues<SnoozeChoice>()) Assert.True(SnoozeRules.Until(c, now) > now);
    }
}

public class SnoozeSchedulerTests
{
    private static readonly DateTime Due = new(2026, 12, 16, 9, 0, 0);
    private static readonly DateTime Snooze = new(2026, 12, 16, 9, 10, 0);

    private static TaskItem Snoozed(long id = 1)
    {
        var t = Task(id, due: Due, hasTime: true);
        t.SnoozedUntil = Snooze;
        return t;
    }

    [Fact]
    public void The_reminder_moment_is_the_snooze_time_or_else_the_due_moment()
    {
        Assert.Equal(Snooze, ReminderScheduler.GetReminderMoment(Snoozed()));
        Assert.Equal(Due, ReminderScheduler.GetReminderMoment(Task(1, due: Due, hasTime: true)));
        Assert.Equal(new DateTime(2026, 12, 16, 9, 0, 0), ReminderScheduler.GetReminderMoment(Task(1, due: Due.Date)));
        Assert.Null(ReminderScheduler.GetReminderMoment(Task(1)));
    }

    [Fact]
    public void A_snooze_without_a_due_date_means_nothing()
    {
        var t = Task(1);
        t.SnoozedUntil = Snooze;
        Assert.Null(ReminderScheduler.GetReminderMoment(t));
    }

    [Fact]
    public void A_snoozed_task_is_not_overdue_for_the_scheduler_before_the_snooze_time()
    {
        Assert.Empty(ReminderScheduler.GetOverdue([Snoozed()], new DateTime(2026, 12, 16, 9, 5, 0)));
        var due = ReminderScheduler.GetOverdue([Snoozed()], new DateTime(2026, 12, 16, 9, 10, 0));
        Assert.Equal(Snooze, Assert.Single(due).Moment);
    }

    [Fact]
    public void The_next_upcoming_reminder_is_the_snooze_time()
    {
        var next = ReminderScheduler.GetNextUpcoming([Snoozed()], new DateTime(2026, 12, 16, 9, 5, 0));
        Assert.Equal(Snooze, next!.Moment);
        Assert.False(next.Early);
    }

    [Fact]
    public void The_early_reminder_and_the_due_moment_do_not_move_with_a_snooze()
    {
        var t = Snoozed();
        Assert.Equal(Due, ReminderScheduler.GetDueMoment(t));
        Assert.Equal(Due.AddMinutes(-30), ReminderScheduler.GetEarlyMoment(t, 30));
    }

    [Fact]
    public void Marks_follow_the_snooze_time_for_the_due_reminder_and_the_due_time_for_the_early_one()
    {
        var shown = Snoozed();
        shown.ReminderShownAt = T0;
        shown.EarlyReminderShownAt = T0;

        var due = new Dictionary<long, DateTime> { [1] = Snooze };
        ReminderMarks.Reconcile(due, [shown], early: false);
        Assert.Equal(Snooze, due[1]);

        var early = new Dictionary<long, DateTime> { [1] = Due };
        ReminderMarks.Reconcile(early, [shown], early: true);
        Assert.Equal(Due, early[1]);

        var stale = new Dictionary<long, DateTime> { [1] = Due };   // a mark made before the snooze
        ReminderMarks.Reconcile(stale, [shown], early: false);
        Assert.Empty(stale);
    }

    [Fact]
    public void Due_refresh_stops_at_a_future_snooze_time_of_an_open_task_only()
    {
        var now = new DateTime(2026, 12, 16, 9, 5, 0);
        var open = Snoozed();
        Assert.Equal(Snooze, DueRefresh.NextMoment([open], now));

        var done = Snoozed(2);
        done.IsCompleted = true;
        Assert.Equal(now.Date.AddDays(1), DueRefresh.NextMoment([done], now));

        var past = Snoozed(3);
        past.SnoozedUntil = new DateTime(2026, 12, 16, 9, 1, 0);
        Assert.Equal(now.Date.AddDays(1), DueRefresh.NextMoment([past], now));
    }
}
