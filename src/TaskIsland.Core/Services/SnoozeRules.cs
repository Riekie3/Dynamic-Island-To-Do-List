namespace TaskIsland.Core.Services;

/// <summary>The three snooze buttons on a reminder.</summary>
public enum SnoozeChoice { TenMinutes, OneHour, Tomorrow }

/// <summary>When a snoozed reminder comes back (docs/V1.2-BUILD.md, C1). Pure; seconds are dropped.</summary>
public static class SnoozeRules
{
    public static readonly TimeSpan TomorrowAt = TimeSpan.FromHours(9);

    /// <summary>Local moment of the next reminder: now + 10 minutes, now + 1 hour, or tomorrow at 09:00.</summary>
    public static DateTime Until(SnoozeChoice choice, DateTime nowLocal)
    {
        var minute = new DateTime(nowLocal.Year, nowLocal.Month, nowLocal.Day, nowLocal.Hour, nowLocal.Minute, 0, nowLocal.Kind);
        return choice switch
        {
            SnoozeChoice.TenMinutes => minute.AddMinutes(10),
            SnoozeChoice.OneHour => minute.AddHours(1),
            SnoozeChoice.Tomorrow => nowLocal.Date.AddDays(1) + TomorrowAt,
            _ => throw new ArgumentOutOfRangeException(nameof(choice)),
        };
    }

    /// <summary>
    /// "Snoozed to 3:10 PM" (today) or "Snoozed to Tomorrow 9:00 AM" (another day): the row line and the bar text.
    /// </summary>
    public static string Label(DateTime untilLocal, DateTime nowLocal)
    {
        string when = untilLocal.Date == nowLocal.Date
            ? untilLocal.ToString("h:mm tt", System.Globalization.CultureInfo.InvariantCulture)
            : DueLabel.Format(untilLocal, hasTime: true, isCompleted: true, nowLocal);
        return "Snoozed to " + when;
    }
}
