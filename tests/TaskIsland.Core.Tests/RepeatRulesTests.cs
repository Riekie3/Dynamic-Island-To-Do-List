using System.Globalization;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class RepeatRulesTests
{
    private static (DateTime Value, bool HasTime) Parse(string s)
    {
        bool time = s.Contains(' ');
        return (DateTime.ParseExact(s, time ? "yyyy-MM-dd HH:mm" : "yyyy-MM-dd", CultureInfo.InvariantCulture), time);
    }

    private static string Format(DateTime d, bool time) => d.ToString(time ? "yyyy-MM-dd HH:mm" : "yyyy-MM-dd", CultureInfo.InvariantCulture);

    // The table in docs/V1.2-BUILD.md (B1).
    [Theory]
    [InlineData("Daily", 16, "2026-12-16", "2026-12-16 10:00", "2026-12-17")]
    [InlineData("Daily", 16, "2026-12-16", "2026-12-16 08:00", "2026-12-17")]
    [InlineData("Daily", 15, "2026-12-15", "2026-12-16 08:00", "2026-12-16")]
    [InlineData("Daily", 10, "2026-12-10 08:00", "2026-12-16 10:00", "2026-12-17 08:00")]
    [InlineData("Daily", 10, "2026-12-10 20:00", "2026-12-16 10:00", "2026-12-16 20:00")]
    [InlineData("Daily", 18, "2026-12-18", "2026-12-16 10:00", "2026-12-19")]
    [InlineData("Daily", 1, "1900-01-01", "2026-12-16 10:00", "2026-12-17")]
    [InlineData("Weekdays", 18, "2026-12-18", "2026-12-18 10:00", "2026-12-21")]
    [InlineData("Weekdays", 19, "2026-12-19", "2026-12-16 10:00", "2026-12-21")]
    [InlineData("Weekdays", 14, "2026-12-14", "2026-12-19 10:00", "2026-12-21")]
    [InlineData("Weekly", 2, "2026-12-02 15:00", "2026-12-16 10:00", "2026-12-16 15:00")]
    [InlineData("Weekly", 2, "2026-12-02", "2026-12-16 10:00", "2026-12-23")]
    [InlineData("Weekly", 25, "2026-12-25", "2026-12-16 10:00", "2027-01-01")]
    [InlineData("Monthly", 31, "2026-12-31", "2026-12-31 10:00", "2027-01-31")]
    [InlineData("Monthly", 31, "2027-01-31", "2027-01-31 10:00", "2027-02-28")]
    [InlineData("Monthly", 31, "2027-02-28", "2027-02-28 10:00", "2027-03-31")]
    [InlineData("Monthly", 30, "2027-02-28", "2027-02-28 10:00", "2027-03-30")]
    [InlineData("Monthly", 5, "2026-09-05", "2026-12-16 10:00", "2027-01-05")]
    [InlineData("Yearly", 29, "2028-02-29", "2028-02-29 10:00", "2029-02-28")]
    [InlineData("Yearly", 29, "2031-02-28", "2031-02-28 10:00", "2032-02-29")]
    [InlineData("Yearly", 25, "2020-12-25", "2026-12-16 10:00", "2026-12-25")]
    public void Next_date(string rule, int anchor, string due, string now, string expected)
    {
        var (dueValue, hasTime) = Parse(due);
        var next = RepeatRules.Next(Enum.Parse<RepeatRule>(rule), anchor, dueValue, hasTime, Parse(now + (now.Contains(' ') ? "" : " 00:00")).Value);
        Assert.NotNull(next);
        Assert.Equal(expected, Format(next.Value, hasTime));
    }

    [Fact]
    public void A_daily_task_due_in_1900_returns_at_once_and_a_monthly_one_does_too()
    {
        var now = new DateTime(2026, 12, 16, 10, 0, 0);
        var sw = System.Diagnostics.Stopwatch.StartNew();
        Assert.Equal(new DateTime(2026, 12, 17), RepeatRules.Next(RepeatRule.Daily, 1, new DateTime(1900, 1, 1), false, now));
        Assert.Equal(new DateTime(2026, 12, 17), RepeatRules.Next(RepeatRule.Weekdays, 1, new DateTime(1900, 1, 1), false, now));
        Assert.Equal(new DateTime(2026, 12, 23), RepeatRules.Next(RepeatRule.Weekly, 3, new DateTime(1900, 1, 3), false, now));
        Assert.Equal(new DateTime(2027, 1, 1), RepeatRules.Next(RepeatRule.Monthly, 1, new DateTime(1900, 1, 1), false, now));
        Assert.Equal(new DateTime(2027, 1, 1), RepeatRules.Next(RepeatRule.Yearly, 1, new DateTime(1900, 1, 1), false, now));
        Assert.True(sw.ElapsedMilliseconds < 500);
    }

    [Fact]
    public void Past_the_last_year_there_is_no_next_date()
    {
        Assert.Null(RepeatRules.Next(RepeatRule.Yearly, 1, new DateTime(9990, 1, 1), false, new DateTime(2026, 1, 1)));
        Assert.Null(RepeatRules.Next(RepeatRule.Daily, 1, new DateTime(9990, 12, 31), false, new DateTime(2026, 1, 1)));
    }

    [Fact]
    public void Random_cases_are_always_later_than_due_and_now_and_keep_the_time_of_day()
    {
        var rnd = new Random(12345);
        var rules = Enum.GetValues<RepeatRule>();
        for (int i = 0; i < 1000; i++)
        {
            var rule = rules[rnd.Next(rules.Length)];
            bool hasTime = rnd.Next(2) == 0;
            var due = new DateTime(2000, 1, 1).AddDays(rnd.Next(0, 9000)).AddMinutes(hasTime ? rnd.Next(0, 24 * 60) : 0);
            var now = new DateTime(2026, 1, 1).AddMinutes(rnd.Next(0, 60 * 24 * 800));
            int anchor = rnd.Next(1, 32);

            var next = RepeatRules.Next(rule, anchor, due, hasTime, now);

            Assert.NotNull(next);
            Assert.True(next > due, $"{rule} {anchor} {due} {now} -> {next}");
            Assert.True(DueLabel.DueMoment(next.Value, hasTime) > now, $"{rule} {anchor} {due} {now} -> {next}");
            Assert.Equal(due.TimeOfDay, next.Value.TimeOfDay);
            if (rule == RepeatRule.Weekdays) Assert.True(next.Value.DayOfWeek is not (DayOfWeek.Saturday or DayOfWeek.Sunday));
        }
    }

    private static readonly DateTime Wed = new(2026, 12, 16, 10, 0, 0);

    [Theory]
    [InlineData(RepeatRule.Daily, 20, "2026-12-16 20:00")]      // later today
    [InlineData(RepeatRule.Daily, null, "2026-12-17 00:00")]    // a date-only task counts as 09:00, which has passed
    [InlineData(RepeatRule.Weekdays, 17, "2026-12-16 17:00")]
    [InlineData(RepeatRule.Weekly, 20, "2026-12-16 20:00")]
    [InlineData(RepeatRule.Monthly, null, "2026-12-16 00:00")] // monthly and yearly start on the day given
    [InlineData(RepeatRule.Yearly, 8, "2026-12-16 08:00")]
    public void First_date(RepeatRule rule, int? hour, string expected)
    {
        var first = RepeatRules.First(rule, Wed, hour is { } h ? TimeSpan.FromHours(h) : null, Wed);
        Assert.Equal(DateTime.ParseExact(expected, "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture), first);
    }

    [Fact]
    public void First_weekday_skips_the_weekend_and_first_weekly_steps_by_a_week()
    {
        var sat = new DateTime(2026, 12, 19);
        Assert.Equal(new DateTime(2026, 12, 21), RepeatRules.First(RepeatRule.Weekdays, sat, null, Wed));
        // "every wednesday" from this Wednesday at 8 AM: that moment has passed, so next week.
        Assert.Equal(new DateTime(2026, 12, 23, 8, 0, 0), RepeatRules.First(RepeatRule.Weekly, Wed.Date, TimeSpan.FromHours(8), Wed));
    }

    [Fact]
    public void Labels_are_the_rule_names()
    {
        Assert.Equal(["Daily", "Weekdays", "Weekly", "Monthly", "Yearly"], Enum.GetValues<RepeatRule>().Select(RepeatRules.Label).ToArray());
    }
}
