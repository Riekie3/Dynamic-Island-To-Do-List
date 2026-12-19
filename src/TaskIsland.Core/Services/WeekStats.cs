using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>One week of the summary card. <see cref="Days"/> is Monday to Sunday.</summary>
public sealed record WeekSummary(DateTime WeekStart, IReadOnlyList<int> Days, int Total, int PreviousTotal, int FocusMinutes, int Streak);

/// <summary>
/// The numbers behind "This week" (docs/V1.2-BUILD.md, F2). Pure logic. Days are local dates: a tick at 23:59 and one at
/// 00:01 are two days. A week runs Monday to Sunday.
/// </summary>
public static class WeekStats
{
    private const int StreakGuardDays = 3650;

    /// <summary>Monday 00:00 (local) of the week that is <paramref name="weekOffset"/> weeks before the one containing <paramref name="nowLocal"/>.</summary>
    public static DateTime WeekStart(DateTime nowLocal, int weekOffset = 0)
    {
        int back = ((int)nowLocal.DayOfWeek + 6) % 7;   // Monday = 0 ... Sunday = 6
        return nowLocal.Date.AddDays(-back - 7 * weekOffset);
    }

    /// <param name="doneUtc">Every tick moment (UTC).</param>
    /// <param name="focus">Every focus session.</param>
    /// <param name="nowLocal">Local now.</param>
    /// <param name="weekOffset">0 = this week, 1 = last week, and so on.</param>
    /// <param name="toLocal">UTC to local time; the system time zone when null (tests pass their own).</param>
    public static WeekSummary Compute(IEnumerable<DateTime> doneUtc, IEnumerable<FocusEntry> focus, DateTime nowLocal,
        int weekOffset = 0, Func<DateTime, DateTime>? toLocal = null)
    {
        toLocal ??= u => DateTime.SpecifyKind(u, DateTimeKind.Utc).ToLocalTime();
        var perDay = new Dictionary<DateTime, int>();
        foreach (var d in doneUtc)
        {
            var day = toLocal(d).Date;
            perDay[day] = perDay.GetValueOrDefault(day) + 1;
        }

        var start = WeekStart(nowLocal, Math.Max(0, weekOffset));
        var days = new int[7];
        for (int i = 0; i < 7; i++) days[i] = perDay.GetValueOrDefault(start.AddDays(i));
        int previous = 0;
        for (int i = 1; i <= 7; i++) previous += perDay.GetValueOrDefault(start.AddDays(-i));

        int minutes = 0;
        foreach (var f in focus)
        {
            var day = toLocal(f.StartedUtc).Date;
            if (day >= start && day < start.AddDays(7)) minutes += f.Minutes;
        }

        return new WeekSummary(start, days, days.Sum(), previous, minutes, Streak(perDay.Keys, nowLocal));
    }

    /// <summary>
    /// Days with at least one tick, walking back from today. Today without a tick does not break it. A Saturday or Sunday
    /// without a tick is skipped (not counted); with a tick it counts. The first weekday before today without a tick ends it.
    /// Counting also stops <see cref="StreakGuardDays"/> days (about ten years) back.
    /// </summary>
    public static int Streak(IEnumerable<DateTime> daysWithTicks, DateTime nowLocal)
    {
        var ticks = daysWithTicks.Select(d => d.Date).ToHashSet();
        if (ticks.Count == 0) return 0;
        var oldest = ticks.Min();
        var today = nowLocal.Date;
        int streak = 0;
        for (int i = 0; i < StreakGuardDays; i++)
        {
            var day = today.AddDays(-i);
            if (day < oldest) break;
            if (ticks.Contains(day)) streak++;
            else if (i > 0 && day.DayOfWeek is not (DayOfWeek.Saturday or DayOfWeek.Sunday)) break;
        }
        return streak;
    }
}

/// <summary>The words on the weekly card (plain English, short).</summary>
public static class WeekText
{
    /// <summary>"18 done, 4 more than last week", "Nothing done yet this week".</summary>
    public static string Headline(WeekSummary w, int offset)
    {
        string than = offset == 0 ? "last week" : "the week before";
        if (w.Total == 0) return offset == 0 ? "Nothing done yet this week" : "Nothing done this week";
        int diff = w.Total - w.PreviousTotal;
        string compare = diff > 0 ? $", {diff} more than {than}" : diff < 0 ? $", {-diff} fewer than {than}" : $", the same as {than}";
        return $"{w.Total} done{compare}";
    }

    /// <summary>"25 min", "2 h", "2 h 15 min".</summary>
    public static string Minutes(int minutes)
    {
        int h = minutes / 60, m = minutes % 60;
        return h == 0 ? $"{m} min" : m == 0 ? $"{h} h" : $"{h} h {m} min";
    }
}
