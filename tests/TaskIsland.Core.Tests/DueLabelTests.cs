using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class DueLabelTests
{
    // Monday 2 Nov 2026, 10:30 local.
    private static readonly DateTime Now = new(2026, 11, 2, 10, 30, 0);

    [Fact]
    public void Today_with_time_in_the_future()
    {
        Assert.Equal("Today 5:00 PM", DueLabel.Format(new DateTime(2026, 11, 2, 17, 0, 0), true, false, Now));
    }

    [Fact]
    public void Yesterday_date_only_is_overdue()
    {
        Assert.Equal("Overdue · Yesterday", DueLabel.Format(new DateTime(2026, 11, 1), false, false, Now));
    }

    [Fact]
    public void Date_only_today_is_not_late_until_tomorrow_even_after_09_00()
    {
        // Choice D8: a task for today without a time turns red the next day (the 09:00 reminder moment is unchanged).
        Assert.False(DueLabel.IsOverdue(new DateTime(2026, 11, 2), false, false, Now));                 // today, 10:30
        Assert.False(DueLabel.IsOverdue(new DateTime(2026, 11, 2), false, false, Now.Date.AddHours(23).AddMinutes(59)));
        Assert.True(DueLabel.IsOverdue(new DateTime(2026, 11, 2), false, false, Now.Date.AddDays(1)));   // tomorrow 00:00
        Assert.Equal("Today", DueLabel.Format(new DateTime(2026, 11, 2), false, false, Now));
        Assert.Equal(new DateTime(2026, 11, 2, 9, 0, 0), DueLabel.DueMoment(new DateTime(2026, 11, 2), false));
    }

    [Fact]
    public void A_task_with_a_time_is_late_as_soon_as_the_time_passes()
    {
        Assert.True(DueLabel.IsOverdue(new DateTime(2026, 11, 2, 10, 0, 0), true, false, Now));
        Assert.False(DueLabel.IsOverdue(new DateTime(2026, 11, 2, 11, 0, 0), true, false, Now));
        Assert.Equal("Overdue · Today 10:00 AM", DueLabel.Format(new DateTime(2026, 11, 2, 10, 0, 0), true, false, Now));
    }

    [Fact]
    public void Completed_tasks_are_never_overdue()
    {
        Assert.Equal("Yesterday", DueLabel.Format(new DateTime(2026, 11, 1), false, true, Now));
    }

    [Theory]
    [InlineData(2026, 11, 3, "Tomorrow")]
    [InlineData(2026, 11, 5, "Thu")]
    [InlineData(2026, 11, 20, "20 Nov")]
    [InlineData(2027, 1, 4, "4 Jan 2027")]
    public void Future_days(int y, int m, int d, string expected)
    {
        Assert.Equal(expected, DueLabel.Format(new DateTime(y, m, d), false, false, Now));
    }
}
