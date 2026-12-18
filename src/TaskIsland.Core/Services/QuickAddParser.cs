using System.Text.RegularExpressions;
using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>What the quick-add box understood: the title without the date words, the due date and the repeat.</summary>
public sealed record QuickAddResult(string Title, DateTime? Due, bool HasTime, RepeatRule? Repeat, bool Matched)
{
    public static QuickAddResult None(string text) => new(text.Trim(), null, false, null, false);
}

/// <summary>
/// Reads English dates, times and repeats out of a new task's text ("Call supplier tomorrow 3pm"). No AI and no internet:
/// a few patterns, each with a time limit. Pure and unit-tested against the table in docs/V1.2-BUILD.md (B4). A guess that
/// could be wrong (a plain number, "May" without a day, a weekday in the middle of a name) is left alone; the preview line
/// always shows the owner what will happen.
/// </summary>
public static partial class QuickAddParser
{
    /// <summary>Longest text that is looked at (a task title is at most 500 characters).</summary>
    public const int MaxLength = 500;

    private const string Weekdays = "monday|tuesday|wednesday|thursday|friday|saturday|sunday";
    private const string Weekdays3 = "mon|tue|wed|thu|fri|sat|sun";
    private const string Months = "january|february|march|april|may|june|july|august|september|october|november|december|"
        + "jan|feb|mar|apr|jun|jul|aug|sep|oct|nov|dec";
    private const string End = @"(?![\w'’])";   // a whole word, and not "today's"
    private const RegexOptions Opts = RegexOptions.IgnoreCase | RegexOptions.CultureInvariant;
    private static readonly string[] Day3 = Weekdays3.Split('|');
    private static readonly string[] Month3 = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

    [GeneratedRegex(@"\bevery (day|weekday|week|month|year|" + Weekdays + "|" + Weekdays3 + ")" + End, Opts, 50)]
    private static partial Regex EveryRx();

    [GeneratedRegex(@"\b(\d{1,2})(?:[:.](\d\d))? ?(am|pm)" + End, Opts, 50)]
    private static partial Regex AmPmRx();

    [GeneratedRegex(@"(?:\b(at) )?(?<![\d:/.])(\d{1,2}):(\d\d)(?![\d:])", Opts, 50)]
    private static partial Regex ClockRx();

    [GeneratedRegex(@"\bin (\d{1,4}) (minutes?|mins?|hours?)" + End, Opts, 50)]
    private static partial Regex InTimeRx();

    [GeneratedRegex(@"\b(today|tonight|tomorrow|tmrw|tmr)" + End, Opts, 50)]
    private static partial Regex DayWordRx();

    [GeneratedRegex(@"\bin (\d{1,3}) (days?|weeks?)" + End, Opts, 50)]
    private static partial Regex InDaysRx();

    [GeneratedRegex(@"\b(\d{1,2})(?:st|nd|rd|th)? (" + Months + @")(?: (\d{4}))?" + End, Opts, 50)]
    private static partial Regex DayMonthRx();

    [GeneratedRegex(@"(?<![\d/])(\d{1,2})/(\d{1,2})(?:/(\d{4}))?(?![\d/])", Opts, 50)]
    private static partial Regex SlashDateRx();

    [GeneratedRegex(@"(?:\b(next) )?\b(" + Weekdays + "|" + Weekdays3 + ")" + End, Opts, 50)]
    private static partial Regex WeekdayRx();

    [GeneratedRegex(@"\b(on|by|due|next|every) $", Opts, 50)]
    private static partial Regex AnchorWordRx();

    [GeneratedRegex(@"\b(at|on|by|due)\s*$", Opts, 50)]
    private static partial Regex TrailingSmallWordRx();

    [GeneratedRegex(@"\b(at|on|by|due)\s+$", Opts, 50)]
    private static partial Regex SmallWordBeforeRx();

    [GeneratedRegex(@"\s+", Opts, 50)]
    private static partial Regex SpacesRx();

    // A day candidate: where it is, the date, and how sure it is ("anchored" = needs on/by/due/next/every before it or the
    // end of the text; "short" = a three-letter weekday, which only counts after one of those words).
    private enum Anchor { None, Anchored, Short }
    private sealed record Candidate(Match Match, DateTime Day, Anchor Anchor, bool Tonight);

    public static QuickAddResult Parse(string? text, DateTime nowLocal)
    {
        text ??= "";
        if (text.Length > MaxLength || text.Trim().Length == 0) return QuickAddResult.None(text);
        try { return ParseCore(text, nowLocal) ?? QuickAddResult.None(text); }
        catch (RegexMatchTimeoutException) { return QuickAddResult.None(text); }
    }

    private static QuickAddResult? ParseCore(string s, DateTime now)
    {
        var used = new List<(int Start, int End)>();
        bool Free(Match m) => used.All(u => m.Index + m.Length <= u.Start || m.Index >= u.End);
        void Use(Match m) => used.Add((m.Index, m.Index + m.Length));

        // repeat
        RepeatRule? repeat = null;
        int? repeatWeekday = null;
        if (EveryRx().Match(s) is { Success: true } every)
        {
            Use(every);
            string word = every.Groups[1].Value.ToLowerInvariant();
            repeat = word switch
            {
                "day" => RepeatRule.Daily,
                "weekday" => RepeatRule.Weekdays,
                "week" => RepeatRule.Weekly,
                "month" => RepeatRule.Monthly,
                "year" => RepeatRule.Yearly,
                _ => RepeatRule.Weekly,
            };
            if (repeat == RepeatRule.Weekly && word is not "week") repeatWeekday = Array.IndexOf(Day3, word[..3]);
        }

        // time
        TimeSpan? time = null;
        DateTime? relative = null;
        foreach (Match m in AmPmRx().Matches(s))
        {
            int h = int.Parse(m.Groups[1].Value), min = m.Groups[2].Success ? int.Parse(m.Groups[2].Value) : 0;
            if (h is < 1 or > 12 || min > 59 || !Free(m)) continue;
            time = new TimeSpan(h % 12 + (m.Groups[3].Value.Equals("pm", StringComparison.OrdinalIgnoreCase) ? 12 : 0), min, 0);
            Use(m);
            break;
        }
        if (time is null)
        {
            foreach (Match m in ClockRx().Matches(s))
            {
                int h = int.Parse(m.Groups[2].Value), min = int.Parse(m.Groups[3].Value);
                if (h > 23 || min > 59 || !(m.Groups[2].Value.Length == 2 || m.Groups[1].Success) || !Free(m)) continue;
                time = new TimeSpan(h, min, 0);
                Use(m);
                break;
            }
        }
        if (time is null && InTimeRx().Match(s) is { Success: true } rel)
        {
            int n = int.Parse(rel.Groups[1].Value);
            bool hours = rel.Groups[2].Value.StartsWith("h", StringComparison.OrdinalIgnoreCase);
            if (n >= 1 && n <= (hours ? 72 : 1440))
            {
                var from = new DateTime(now.Year, now.Month, now.Day, now.Hour, now.Minute, 0);
                relative = hours ? from.AddHours(n) : from.AddMinutes(n);
                Use(rel);
            }
        }

        // day candidates
        var candidates = new List<Candidate>();
        foreach (Match m in DayWordRx().Matches(s))
        {
            string w = m.Groups[1].Value.ToLowerInvariant();
            candidates.Add(new(m, now.Date.AddDays(w is "today" or "tonight" ? 0 : 1), Anchor.None, w == "tonight"));
        }
        foreach (Match m in InDaysRx().Matches(s))
        {
            int n = int.Parse(m.Groups[1].Value);
            bool weeks = m.Groups[2].Value.StartsWith("w", StringComparison.OrdinalIgnoreCase);
            if (n >= 1 && n <= (weeks ? 52 : 365)) candidates.Add(new(m, now.Date.AddDays(n * (weeks ? 7 : 1)), Anchor.None, false));
        }
        foreach (Match m in DayMonthRx().Matches(s))
        {
            int month = Array.IndexOf(Month3, m.Groups[2].Value[..3].ToLowerInvariant()) + 1;
            if (MakeDate(int.Parse(m.Groups[1].Value), month, m.Groups[3].Success ? m.Groups[3].Value : null, now) is { } d)
                candidates.Add(new(m, d, month is 3 or 5 ? Anchor.Anchored : Anchor.None, false));
        }
        foreach (Match m in SlashDateRx().Matches(s))
        {
            if (m.Value == "24/7") continue;
            int month = int.Parse(m.Groups[2].Value);
            if (month is >= 1 and <= 12
                && MakeDate(int.Parse(m.Groups[1].Value), month, m.Groups[3].Success ? m.Groups[3].Value : null, now) is { } d)
                candidates.Add(new(m, d, Anchor.Anchored, false));
        }
        foreach (Match m in WeekdayRx().Matches(s))
        {
            string word = m.Groups[2].Value.ToLowerInvariant();
            int index = Array.IndexOf(Day3, word[..3]);
            int today = ((int)now.DayOfWeek + 6) % 7;   // Monday = 0
            var d = m.Groups[1].Success
                ? now.Date.AddDays(-today + 7 + index)                      // next <weekday>: in the next Monday-to-Sunday week
                : now.Date.AddDays(((index - today - 1) % 7 + 7) % 7 + 1);  // the next such day after today
            candidates.Add(new(m, d, word.Length == 3 ? Anchor.Short : Anchor.Anchored, false));
        }

        DateTime? day = null;
        bool tonight = false;
        foreach (var c in candidates.OrderByDescending(c => c.Match.Index))   // when two days match, the last one counts
        {
            if (!Free(c.Match)) continue;
            if (c.Anchor != Anchor.None)
            {
                bool after = AnchorWordRx().IsMatch(s[..c.Match.Index]) || c.Match.Value.StartsWith("next ", StringComparison.OrdinalIgnoreCase);
                string rest = TrailingSmallWordRx().Replace(Blank(s, used)[(c.Match.Index + c.Match.Length)..], "").Trim();
                if (!after && (c.Anchor == Anchor.Short || rest.Length > 0)) continue;
            }
            day = c.Day;
            tonight = c.Tonight;
            Use(c.Match);
            break;
        }
        if (used.Count == 0) return null;
        if (tonight && time is null) time = TimeSpan.FromHours(20);

        // the date and time
        DateTime due;
        bool hasTime = true;
        if (relative is { } r) due = r;
        else if (repeat is { } rule && day is null)
        {
            var baseDay = now.Date;
            if (repeatWeekday is { } wd) baseDay = baseDay.AddDays((wd - ((int)now.DayOfWeek + 6) % 7 + 7) % 7);
            due = RepeatRules.First(rule, baseDay, time, now);
            hasTime = time is not null;
        }
        else if (day is { } dd)
        {
            due = dd + (time ?? TimeSpan.Zero);
            hasTime = time is not null;
        }
        else
        {
            due = now.Date + time!.Value;
            if (due <= now) due = due.AddDays(1);
        }

        // the title: the matched words go, together with a small word right before them
        string title = BuildTitle(s, used);
        return title.Length == 0 ? null : new QuickAddResult(title, due, hasTime, repeat, true);
    }

    private static string BuildTitle(string s, List<(int Start, int End)> used)
    {
        string o = s;
        foreach (var (start, end) in used.OrderByDescending(u => u.Start))
        {
            string before = SmallWordBeforeRx().Replace(o[..start], "");
            o = before + " " + o[end..];
        }
        return SpacesRx().Replace(o, " ").Trim(' ', ',', '-', '–');
    }

    private static string Blank(string s, List<(int Start, int End)> used)
    {
        var chars = s.ToCharArray();
        foreach (var (start, end) in used) Array.Fill(chars, ' ', start, end - start);
        return new string(chars);
    }

    /// <summary>A real date, or null (31/2). Without a year: this year, or next year when that date has passed.</summary>
    private static DateTime? MakeDate(int day, int month, string? year, DateTime now)
    {
        try
        {
            if (year is not null) return new DateTime(int.Parse(year), month, day);
            var d = new DateTime(now.Year, month, day);
            return d >= now.Date ? d : new DateTime(now.Year + 1, month, day);
        }
        catch (ArgumentOutOfRangeException)
        {
            return null;
        }
    }
}
