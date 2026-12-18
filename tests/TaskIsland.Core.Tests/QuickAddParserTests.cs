using System.Globalization;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class QuickAddParserTests
{
    /// <summary>Wednesday 16 December 2026, 10:00 (the clock the table in docs/V1.2-BUILD.md uses).</summary>
    private static readonly DateTime Now = new(2026, 12, 16, 10, 0, 0);

    // The table in docs/V1.2-BUILD.md (B4): text, title, due ("" = none), repeat ("" = none). "no match" keeps the text.
    [Theory]
    [InlineData("Call supplier tomorrow 3pm", "Call supplier", "2026-12-17 15:00", "")]
    [InlineData("Call Ali tomorrow about the lease", "Call Ali about the lease", "2026-12-17", "")]
    [InlineData("Buy milk today", "Buy milk", "2026-12-16", "")]
    [InlineData("Movie tonight", "Movie", "2026-12-16 20:00", "")]
    [InlineData("Movie tonight 9pm", "Movie", "2026-12-16 21:00", "")]
    [InlineData("Pay bill tmr", "Pay bill", "2026-12-17", "")]
    [InlineData("Send report friday", "Send report", "2026-12-18", "")]
    [InlineData("Send report by friday", "Send report", "2026-12-18", "")]
    [InlineData("Meeting on fri 2pm", "Meeting", "2026-12-18 14:00", "")]
    [InlineData("Gym wednesday", "Gym", "2026-12-23", "")]
    [InlineData("Review next monday", "Review", "2026-12-21", "")]
    [InlineData("Review next friday", "Review", "2026-12-25", "")]
    [InlineData("Renew pass in 3 days", "Renew pass", "2026-12-19", "")]
    [InlineData("Check stock in 2 weeks", "Check stock", "2026-12-30", "")]
    [InlineData("Party 25 dec", "Party", "2026-12-25", "")]
    [InlineData("Party 25th December at the office", "Party at the office", "2026-12-25", "")]
    [InlineData("Tax 30 april", "Tax", "2027-04-30", "")]
    [InlineData("Trip 25 december 2027", "Trip", "2027-12-25", "")]
    [InlineData("Birthday 2 may", "Birthday", "2027-05-02", "")]
    [InlineData("Dinner 25/12", "Dinner", "2026-12-25", "")]
    [InlineData("Dinner 25/12/2027 7.30pm", "Dinner", "2027-12-25 19:30", "")]
    [InlineData("Pay rent on 1/1", "Pay rent", "2027-01-01", "")]
    [InlineData("Standup at 3pm", "Standup", "2026-12-16 15:00", "")]
    [InlineData("Standup at 9:05", "Standup", "2026-12-17 09:05", "")]
    [InlineData("Standup 15:00", "Standup", "2026-12-16 15:00", "")]
    [InlineData("Call back 9am", "Call back", "2026-12-17 09:00", "")]
    [InlineData("Lunch 12pm", "Lunch", "2026-12-16 12:00", "")]
    [InlineData("Backup 12am", "Backup", "2026-12-17 00:00", "")]
    [InlineData("Tea in 30 minutes", "Tea", "2026-12-16 10:30", "")]
    [InlineData("Pick up parcel in 2 hours", "Pick up parcel", "2026-12-16 12:00", "")]
    [InlineData("Vitamins every day 8pm", "Vitamins", "2026-12-16 20:00", "Daily")]
    [InlineData("Vitamins every day", "Vitamins", "2026-12-17", "Daily")]
    [InlineData("Timesheet every weekday 5pm", "Timesheet", "2026-12-16 17:00", "Weekdays")]
    [InlineData("Gym every wednesday 8pm", "Gym", "2026-12-16 20:00", "Weekly")]
    [InlineData("Report every friday", "Report", "2026-12-18", "Weekly")]
    [InlineData("Pay rent every month", "Pay rent", "2026-12-16", "Monthly")]
    [InlineData("Pay rent every month on 1/1", "Pay rent", "2027-01-01", "Monthly")]
    [InlineData("Renew domain every year 25 dec", "Renew domain", "2026-12-25", "Yearly")]
    [InlineData("Read today's news", "no match", "", "")]
    [InlineData("Monday report", "no match", "", "")]
    [InlineData("Enjoy the sun", "no match", "", "")]
    [InlineData("Option 2 may work", "no match", "", "")]
    [InlineData("March 4 people to the gate", "no match", "", "")]
    [InlineData("Buy 1/2 kg sugar", "no match", "", "")]
    [InlineData("Support 24/7", "no match", "", "")]
    [InlineData("Room 301", "no match", "", "")]
    [InlineData("Read John 3:16", "no match", "", "")]
    [InlineData("Split 50/50", "no match", "", "")]
    [InlineData("Weekly report", "no match", "", "")]
    [InlineData("tomorrow", "no match", "", "")]
    [InlineData("Feb 31/2", "no match", "", "")]
    public void Table(string text, string title, string due, string repeat)
    {
        var r = QuickAddParser.Parse(text, Now);
        if (title == "no match")
        {
            Assert.False(r.Matched);
            Assert.Equal(text.Trim(), r.Title);
            Assert.Null(r.Due);
            Assert.Null(r.Repeat);
            return;
        }
        Assert.True(r.Matched);
        Assert.Equal(title, r.Title);
        Assert.NotNull(r.Due);
        bool hasTime = due.Contains(' ');
        Assert.Equal(hasTime, r.HasTime);
        Assert.Equal(DateTime.ParseExact(due, hasTime ? "yyyy-MM-dd HH:mm" : "yyyy-MM-dd", CultureInfo.InvariantCulture), r.Due);
        Assert.Equal(repeat == "" ? null : Enum.Parse<RepeatRule>(repeat), r.Repeat);
    }

    [Theory]
    [InlineData("CALL SUPPLIER TOMORROW 3PM", "CALL SUPPLIER")]
    [InlineData("  Call supplier   tomorrow  ", "Call supplier")]
    [InlineData("Call supplier, tomorrow", "Call supplier")]
    [InlineData("tomorrow - Call supplier", "Call supplier")]
    public void Capitals_and_spaces_do_not_matter_and_the_title_is_tidied(string text, string title) =>
        Assert.Equal(title, QuickAddParser.Parse(text, Now).Title);

    [Fact]
    public void When_two_days_match_the_last_one_counts_and_the_other_stays_in_the_title()
    {
        var r = QuickAddParser.Parse("Move the tomorrow meeting to friday", Now);
        Assert.Equal(new DateTime(2026, 12, 18), r.Due);
        Assert.Equal("Move the tomorrow meeting to", r.Title);
    }

    [Fact]
    public void A_time_in_the_past_today_means_tomorrow_and_a_time_later_today_means_today()
    {
        Assert.Equal(new DateTime(2026, 12, 17, 9, 0, 0), QuickAddParser.Parse("Call 9am", Now).Due);
        Assert.Equal(new DateTime(2026, 12, 16, 11, 0, 0), QuickAddParser.Parse("Call 11am", Now).Due);
    }

    [Fact]
    public void Plain_numbers_and_unmatched_text_are_never_a_date()
    {
        foreach (var text in new[] { "Buy 3 apples", "Chapter 12", "2026 budget", "Call 0123456789", "Pay 50", "12:60 dinner", "25:00 dinner", "13pm", "0am" })
            Assert.False(QuickAddParser.Parse(text, Now).Matched, text);
    }

    [Fact]
    public void A_text_over_500_characters_is_left_alone()
    {
        var text = new string('a', 495) + " today";
        Assert.False(QuickAddParser.Parse(text, Now).Matched);
    }

    [Fact]
    public void Null_and_empty_text_are_not_matched()
    {
        Assert.False(QuickAddParser.Parse(null, Now).Matched);
        Assert.False(QuickAddParser.Parse("", Now).Matched);
        Assert.False(QuickAddParser.Parse("   ", Now).Matched);
    }

    [Fact]
    public void Odd_input_never_throws_and_is_fast()
    {
        var rnd = new Random(7);
        var inputs = new List<string>
        {
            new string(' ', 400), new string('/', 400), string.Concat(Enumerable.Repeat("1/", 250)), "🙂🙂🙂 tomorrow 🙂",
            string.Concat(Enumerable.Repeat("in 1 ", 100)), string.Concat(Enumerable.Repeat("every ", 80)), string.Concat(Enumerable.Repeat("12:", 150)),
            string.Concat(Enumerable.Repeat("1 may ", 80)), string.Concat(Enumerable.Repeat("pm ", 150)),
        };
        for (int i = 0; i < 200; i++)
        {
            var chars = new char[rnd.Next(1, 500)];
            for (int j = 0; j < chars.Length; j++) chars[j] = (char)rnd.Next(32, 0x2500);
            inputs.Add(new string(chars));
        }
        foreach (var input in inputs)
        {
            var sw = System.Diagnostics.Stopwatch.StartNew();
            var ex = Record.Exception(() => QuickAddParser.Parse(input, Now));
            Assert.Null(ex);
            Assert.True(sw.ElapsedMilliseconds < 100, $"slow: {sw.ElapsedMilliseconds} ms for {input.Length} chars");
        }
    }
}
