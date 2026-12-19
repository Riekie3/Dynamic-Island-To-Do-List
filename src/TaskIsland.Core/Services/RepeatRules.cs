using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>
/// Dates of repeating tasks (docs/V1.2-BUILD.md, B1). Pure. A date-only task counts as due at 09:00
/// (<see cref="DueLabel.DueMoment"/>), so "is this still to come" uses the same moment as the reminders.
/// </summary>
public static class RepeatRules
{
    private const int LastYear = 9990;

    public static string Label(RepeatRule rule) => rule.ToString();

    /// <summary>
    /// The next due date after <paramref name="due"/> in the series whose moment is still later than
    /// <paramref name="nowLocal"/>: a task ticked late jumps to the next date still to come instead of piling up the missed
    /// ones. The time of day is kept. Monthly and yearly tasks use <paramref name="anchorDay"/> (the day the series started
    /// on), so the 31st returns after a short month. Null when the date would pass the year 9990.
    /// </summary>
    public static DateTime? Next(RepeatRule rule, int anchorDay, DateTime due, bool hasTime, DateTime nowLocal)
    {
        anchorDay = Math.Clamp(anchorDay, 1, 31);
        var d = Start(rule, due, nowLocal);
        // Every step moves forward by at least a day, so this ends. Daily, weekdays and weekly start close to now and take a
        // handful of steps; monthly and yearly walk from the due date (about 24,000 monthly steps from year 1).
        while (true)
        {
            var next = Step(rule, anchorDay, d);
            if (next is null) return null;
            d = next.Value;
            if (DueLabel.DueMoment(d, hasTime) > nowLocal) return d;
        }
    }

    /// <summary>
    /// The first date from <paramref name="fromDate"/> on that fits the rule and is still to come at
    /// <paramref name="nowLocal"/> (without a <paramref name="time"/> the task counts as due at 09:00). Monthly and yearly
    /// start on <paramref name="fromDate"/> itself.
    /// </summary>
    public static DateTime First(RepeatRule rule, DateTime fromDate, TimeSpan? time, DateTime nowLocal)
    {
        var d = fromDate.Date + (time ?? TimeSpan.Zero);
        if (rule is RepeatRule.Monthly or RepeatRule.Yearly) return d;
        while (true)
        {
            bool fits = rule != RepeatRule.Weekdays || IsWeekday(d);
            if (fits && DueLabel.DueMoment(d, time is not null) > nowLocal) return d;
            d = d.AddDays(rule == RepeatRule.Weekly ? 7 : 1);
        }
    }

    /// <summary>A date on the series close to now, so a task that was due years ago does not need years of steps.</summary>
    private static DateTime Start(RepeatRule rule, DateTime due, DateTime nowLocal)
    {
        int behind = (nowLocal.Date - due.Date).Days;
        switch (rule)
        {
            case RepeatRule.Daily:
            case RepeatRule.Weekdays when behind > 7:
                // Any day close to now belongs to the series (Weekdays: the step skips the weekend).
                return behind > 7 ? due.AddDays(behind - 3) : due;
            case RepeatRule.Weekly when behind > 14:
                return due.AddDays((behind / 7 - 1) * 7);
            default:
                return due;
        }
    }

    private static DateTime? Step(RepeatRule rule, int anchorDay, DateTime d)
    {
        if (d.Year >= LastYear) return null;
        switch (rule)
        {
            case RepeatRule.Daily:
                return d.AddDays(1);
            case RepeatRule.Weekdays:
                var n = d.AddDays(1);
                while (!IsWeekday(n)) n = n.AddDays(1);
                return n;
            case RepeatRule.Weekly:
                return d.AddDays(7);
            case RepeatRule.Monthly:
                int year = d.Month == 12 ? d.Year + 1 : d.Year, month = d.Month == 12 ? 1 : d.Month + 1;
                return Build(d, year, month, anchorDay);
            default: // Yearly
                return Build(d, d.Year + 1, d.Month, anchorDay);
        }
    }

    private static DateTime Build(DateTime like, int year, int month, int anchorDay) =>
        new(year, month, Math.Min(anchorDay, DateTime.DaysInMonth(year, month)), like.Hour, like.Minute, like.Second, like.Kind);

    private static bool IsWeekday(DateTime d) => d.DayOfWeek is not (DayOfWeek.Saturday or DayOfWeek.Sunday);
}
