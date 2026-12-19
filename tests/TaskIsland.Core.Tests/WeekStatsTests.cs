using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class WeekStatsTests
{
    // Wednesday 2026-12-16, 15:00 local. The tests use a fixed +8 h zone so they do not depend on this machine's time zone.
    private static readonly DateTime Wed = new(2026, 12, 16, 15, 0, 0);
    private static DateTime ToLocal(DateTime utc) => utc.AddHours(8);
    private static DateTime Utc(int month, int day, int hour = 12, int minute = 0) =>
        new DateTime(2026, month, day, hour, minute, 0, DateTimeKind.Unspecified).AddHours(-8);

    private static WeekSummary Week(DateTime[] done, int offset = 0, FocusEntry[]? focus = null, DateTime? now = null) =>
        WeekStats.Compute(done, focus ?? [], now ?? Wed, offset, ToLocal);

    private static int Streak(params DateTime[] done) => Week(done).Streak;

    [Fact]
    public void The_week_starts_on_monday()
    {
        Assert.Equal(new DateTime(2026, 12, 14), WeekStats.WeekStart(Wed));
        Assert.Equal(new DateTime(2026, 12, 14), WeekStats.WeekStart(new DateTime(2026, 12, 14, 0, 0, 1)));
        Assert.Equal(new DateTime(2026, 12, 14), WeekStats.WeekStart(new DateTime(2026, 12, 20, 23, 59, 0)));   // Sunday
        Assert.Equal(new DateTime(2026, 12, 7), WeekStats.WeekStart(Wed, 1));
        Assert.Equal(new DateTime(2026, 12, 21), WeekStats.WeekStart(new DateTime(2026, 12, 21, 9, 0, 0)));
    }

    [Fact]
    public void Counts_are_per_local_day_monday_to_sunday()
    {
        var w = Week([Utc(12, 14), Utc(12, 14, 13), Utc(12, 16), Utc(12, 20, 20)]);
        Assert.Equal([2, 0, 1, 0, 0, 0, 1], w.Days.ToArray());
        Assert.Equal(4, w.Total);
        Assert.Equal(new DateTime(2026, 12, 14), w.WeekStart);
    }

    [Fact]
    public void A_tick_at_2359_and_one_at_0001_are_two_days()
    {
        var w = Week([Utc(12, 15, 23, 59), Utc(12, 16, 0, 1)]);
        Assert.Equal([0, 1, 1, 0, 0, 0, 0], w.Days.ToArray());
    }

    [Fact]
    public void The_day_is_the_local_day_not_the_utc_day()
    {
        // 15:30 UTC is 23:30 local on Tuesday the 15th; 16:30 UTC is 00:30 local on Wednesday the 16th (zone +8 h).
        var w = Week([new DateTime(2026, 12, 15, 16, 30, 0), new DateTime(2026, 12, 15, 15, 30, 0)]);
        Assert.Equal([0, 1, 1, 0, 0, 0, 0], w.Days.ToArray());
    }

    [Fact]
    public void The_total_of_the_week_before_is_reported()
    {
        var w = Week([Utc(12, 14), Utc(12, 9), Utc(12, 10), Utc(12, 13), Utc(12, 6), Utc(12, 4)]);
        Assert.Equal(1, w.Total);
        Assert.Equal(3, w.PreviousTotal);   // Dec 7 to 13; Dec 6 and Dec 4 are two weeks back
    }

    [Fact]
    public void An_earlier_week_shows_its_own_days_and_the_week_before_that()
    {
        var done = new[] { Utc(12, 9), Utc(12, 10), Utc(12, 3) };
        var last = Week(done, offset: 1);
        Assert.Equal(new DateTime(2026, 12, 7), last.WeekStart);
        Assert.Equal(2, last.Total);
        Assert.Equal(1, last.PreviousTotal);
    }

    [Fact]
    public void Focus_minutes_count_in_the_week_they_started()
    {
        var focus = new[]
        {
            new FocusEntry(1, Utc(12, 14), 25), new FocusEntry(2, Utc(12, 16), 15),
            new FocusEntry(3, Utc(12, 13), 60),   // last week
        };
        Assert.Equal(40, Week([], focus: focus).FocusMinutes);
        Assert.Equal(60, Week([], offset: 1, focus: focus).FocusMinutes);
    }

    [Fact]
    public void A_week_with_nothing_is_all_zero()
    {
        var w = Week([]);
        Assert.Equal([0, 0, 0, 0, 0, 0, 0], w.Days.ToArray());
        Assert.Equal((0, 0, 0, 0), (w.Total, w.PreviousTotal, w.FocusMinutes, w.Streak));
    }

    // ---- streak (today is Wednesday) ----

    [Fact] public void Monday_and_Tuesday_make_2() => Assert.Equal(2, Streak(Utc(12, 14), Utc(12, 15)));
    [Fact] public void Monday_Tuesday_and_today_make_3() => Assert.Equal(3, Streak(Utc(12, 14), Utc(12, 15), Utc(12, 16)));
    [Fact] public void Only_Monday_makes_0_because_Tuesday_is_missing() => Assert.Equal(0, Streak(Utc(12, 14)));
    [Fact] public void Nothing_makes_0() => Assert.Equal(0, Streak());

    [Fact]
    public void The_weekend_without_a_tick_is_skipped_and_not_counted() =>
        Assert.Equal(4, Streak(Utc(12, 16), Utc(12, 15), Utc(12, 14), Utc(12, 11)));   // last Friday

    [Fact]
    public void A_saturday_with_a_tick_counts() =>
        Assert.Equal(5, Streak(Utc(12, 16), Utc(12, 15), Utc(12, 14), Utc(12, 11), Utc(12, 12)));

    [Fact]
    public void A_sunday_with_a_tick_counts_and_a_missing_saturday_is_skipped() =>
        Assert.Equal(5, Streak(Utc(12, 16), Utc(12, 15), Utc(12, 14), Utc(12, 13), Utc(12, 11)));

    [Fact]
    public void A_missing_weekday_ends_the_streak() =>
        Assert.Equal(3, Streak(Utc(12, 16), Utc(12, 15), Utc(12, 14), Utc(12, 10)));   // Friday Dec 11 has no tick

    [Fact]
    public void Several_ticks_on_one_day_count_once() =>
        Assert.Equal(2, Streak(Utc(12, 14), Utc(12, 14, 13), Utc(12, 15), Utc(12, 15, 14)));

    [Fact]
    public void On_a_weekend_without_a_tick_today_the_streak_runs_from_friday()
    {
        var sunday = new DateTime(2026, 12, 20, 10, 0, 0);
        var s = WeekStats.Streak([new DateTime(2026, 12, 18), new DateTime(2026, 12, 17)], sunday);
        Assert.Equal(2, s);
    }

    [Fact]
    public void On_a_monday_without_a_tick_the_streak_continues_from_friday()
    {
        var monday = new DateTime(2026, 12, 21, 9, 0, 0);
        Assert.Equal(1, WeekStats.Streak([new DateTime(2026, 12, 18)], monday));
        Assert.Equal(0, WeekStats.Streak([new DateTime(2026, 12, 17)], monday));   // Friday is a weekday without a tick
    }

    [Fact]
    public void The_streak_does_not_depend_on_the_week_shown()
    {
        var done = new[] { Utc(12, 14), Utc(12, 15), Utc(12, 16) };
        Assert.Equal(3, Week(done, offset: 0).Streak);
        Assert.Equal(3, Week(done, offset: 2).Streak);
    }
}

public class WeekTextTests
{
    private static WeekSummary W(int total, int previous) => new(new DateTime(2026, 12, 14), [0, 0, 0, 0, 0, 0, 0], total, previous, 0, 0);

    [Theory]
    [InlineData(18, 14, 0, "18 done, 4 more than last week")]
    [InlineData(3, 7, 0, "3 done, 4 fewer than last week")]
    [InlineData(5, 5, 0, "5 done, the same as last week")]
    [InlineData(5, 0, 0, "5 done, 5 more than last week")]
    [InlineData(0, 4, 0, "Nothing done yet this week")]
    [InlineData(0, 4, 1, "Nothing done this week")]
    [InlineData(6, 2, 2, "6 done, 4 more than the week before")]
    public void The_headline(int total, int previous, int offset, string expected) =>
        Assert.Equal(expected, WeekText.Headline(W(total, previous), offset));

    [Theory]
    [InlineData(1, "1 min")]
    [InlineData(25, "25 min")]
    [InlineData(60, "1 h")]
    [InlineData(135, "2 h 15 min")]
    public void Minutes_read_in_plain_words(int minutes, string expected) => Assert.Equal(expected, WeekText.Minutes(minutes));
}
