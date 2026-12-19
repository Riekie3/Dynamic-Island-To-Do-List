using System.Globalization;

namespace TaskIsland.Core.Services;

/// <summary>
/// One focus session on one task (docs/V1.2-BUILD.md, F4). Pure data and arithmetic; the app's FocusService owns the timer.
/// While running, <see cref="EndsUtc"/> is the end; while paused, <see cref="PausedLeft"/> is what was left. Nothing here reads
/// the clock: every method takes "now", so it is easy to test and survives the PC sleeping.
/// </summary>
public sealed record FocusSession(long TaskId, DateTime StartedUtc, DateTime EndsUtc, TimeSpan? PausedLeft, int PlannedMinutes)
{
    public const int MaxPlannedMinutes = 24 * 60;
    private const string Tag = "focus1";

    public static FocusSession Start(long taskId, int minutes, DateTime utcNow)
    {
        minutes = Math.Clamp(minutes, 1, MaxPlannedMinutes);
        return new FocusSession(taskId, utcNow, utcNow.AddMinutes(minutes), null, minutes);
    }

    public bool IsPaused => PausedLeft is not null;

    /// <summary>Stops the clock. Pausing a paused or a finished session changes nothing.</summary>
    public FocusSession Pause(DateTime utcNow)
    {
        if (IsPaused) return this;
        var left = Left(utcNow);
        return left <= TimeSpan.Zero ? this : this with { PausedLeft = left };
    }

    /// <summary>Starts the clock again with the time that was left.</summary>
    public FocusSession Resume(DateTime utcNow) =>
        PausedLeft is { } left ? this with { PausedLeft = null, EndsUtc = utcNow + left } : this;

    /// <summary>Adds minutes to what is left (also while paused); the planned total grows with it so the ring stays honest.</summary>
    public FocusSession AddMinutes(int minutes, DateTime utcNow)
    {
        if (minutes < 1) return this;
        int planned = Math.Min(MaxPlannedMinutes, PlannedMinutes + minutes);
        int added = planned - PlannedMinutes;
        if (added <= 0) return this;
        return PausedLeft is { } left
            ? this with { PausedLeft = left + TimeSpan.FromMinutes(added), PlannedMinutes = planned }
            : this with { EndsUtc = EndsUtc.AddMinutes(added), PlannedMinutes = planned };
    }

    /// <summary>Time left, never negative and never more than the planned time (a clock set back cannot stretch it).</summary>
    public TimeSpan Left(DateTime utcNow)
    {
        var left = PausedLeft ?? EndsUtc - utcNow;
        var cap = TimeSpan.FromMinutes(PlannedMinutes);
        return left < TimeSpan.Zero ? TimeSpan.Zero : left > cap ? cap : left;
    }

    /// <summary>Minutes left, rounded up: 25, 24, ... 1, and 0 = finished.</summary>
    public int MinutesLeft(DateTime utcNow) => (int)Math.Ceiling(Left(utcNow).TotalMinutes - 1e-9);

    public bool IsFinished(DateTime utcNow) => !IsPaused && Left(utcNow) <= TimeSpan.Zero;

    /// <summary>0 at the start, 1 at the end.</summary>
    public double Fraction(DateTime utcNow) =>
        Math.Clamp(1.0 - Left(utcNow).TotalSeconds / (PlannedMinutes * 60.0), 0, 1);

    /// <summary>
    /// How long until <see cref="MinutesLeft"/> changes (zero when finished, infinite while paused). The one-shot timer
    /// waits this long, so nothing runs in between.
    /// </summary>
    public TimeSpan NextChange(DateTime utcNow)
    {
        if (IsPaused) return Timeout.InfiniteTimeSpan;
        int minutes = MinutesLeft(utcNow);
        if (minutes <= 0) return TimeSpan.Zero;
        return Left(utcNow) - TimeSpan.FromMinutes(minutes - 1);
    }

    /// <summary>The whole minutes spent so far (planned time minus what is left, floor); what a stopped session logs.</summary>
    public int MinutesDone(DateTime utcNow) =>
        Math.Clamp((int)Math.Floor((TimeSpan.FromMinutes(PlannedMinutes) - Left(utcNow)).TotalMinutes + 1e-9), 0, PlannedMinutes);

    // ---- one line of text, so the whole state is saved in a single write ----

    public string Serialize() => string.Join('|', Tag, TaskId.ToString(CultureInfo.InvariantCulture),
        IsoDate.ToUtcString(StartedUtc), IsoDate.ToUtcString(EndsUtc),
        PausedLeft is { } p ? ((long)p.TotalMilliseconds).ToString(CultureInfo.InvariantCulture) : "-",
        PlannedMinutes.ToString(CultureInfo.InvariantCulture));

    /// <summary>Reads what <see cref="Serialize"/> wrote. Anything else (empty, damaged, from a newer version) is no session.</summary>
    public static FocusSession? TryParse(string? text)
    {
        if (string.IsNullOrWhiteSpace(text)) return null;
        var parts = text.Split('|');
        if (parts.Length != 6 || parts[0] != Tag) return null;
        if (!long.TryParse(parts[1], NumberStyles.Integer, CultureInfo.InvariantCulture, out var taskId) || taskId < 0) return null;
        if (!IsoDate.TryParseUtc(parts[2], out var started) || !IsoDate.TryParseUtc(parts[3], out var ends)) return null;
        if (!int.TryParse(parts[5], NumberStyles.Integer, CultureInfo.InvariantCulture, out var planned)
            || planned is < 1 or > MaxPlannedMinutes) return null;
        TimeSpan? paused = null;
        if (parts[4] != "-")
        {
            if (!long.TryParse(parts[4], NumberStyles.Integer, CultureInfo.InvariantCulture, out var ms) || ms < 0
                || ms > planned * 60_000L) return null;
            paused = TimeSpan.FromMilliseconds(ms);
        }
        return new FocusSession(taskId, started, ends, paused, planned);
    }
}

/// <summary>The words on the focus pill and in the notices (plain English, short).</summary>
public static class FocusWords
{
    /// <summary>"Focus finished: Write report", or "Focus finished at 3:25 PM" when it ended while the PC slept or the app was closed.</summary>
    public static string Finished(string title, DateTime endedLocal, bool whileAway) =>
        whileAway
            ? "Focus finished at " + endedLocal.ToString("h:mm tt", System.Globalization.CultureInfo.InvariantCulture)
            : "Focus finished: " + title;

    /// <summary>"24 min" or "24 min (paused)".</summary>
    public static string Left(int minutes, bool paused) => paused ? $"{minutes} min (paused)" : $"{minutes} min";
}
