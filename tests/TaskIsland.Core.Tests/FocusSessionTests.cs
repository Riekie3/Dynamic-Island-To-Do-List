using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class FocusSessionTests
{
    private static readonly DateTime T0 = new(2026, 12, 20, 10, 0, 0, DateTimeKind.Utc);
    private static DateTime At(double minutes) => T0.AddMinutes(minutes);
    private static FocusSession Start25() => FocusSession.Start(7, 25, T0);

    [Fact]
    public void A_new_session_has_the_whole_time_left_and_the_ring_empty()
    {
        var s = Start25();
        Assert.Equal(TimeSpan.FromMinutes(25), s.Left(T0));
        Assert.Equal(25, s.MinutesLeft(T0));
        Assert.Equal(0.0, s.Fraction(T0), 6);
        Assert.Equal(7, s.TaskId);
        Assert.Equal(At(25), s.EndsUtc);
        Assert.False(s.IsPaused);
    }

    [Theory]
    [InlineData(0, 25)]
    [InlineData(0.5, 25)]      // 24:30 left rounds up
    [InlineData(1, 24)]
    [InlineData(24, 1)]
    [InlineData(24.5, 1)]      // 0:30 left
    [InlineData(25, 0)]
    [InlineData(40, 0)]
    public void Minutes_left_counts_down_rounded_up(double elapsed, int expected) =>
        Assert.Equal(expected, Start25().MinutesLeft(At(elapsed)));

    [Fact]
    public void Left_is_never_negative_after_the_end()
    {
        var s = Start25();
        Assert.Equal(TimeSpan.Zero, s.Left(At(26)));
        Assert.Equal(1.0, s.Fraction(At(26)), 6);
        Assert.True(s.IsFinished(At(25)));
        Assert.False(s.IsFinished(At(24.99)));
    }

    [Fact]
    public void A_clock_set_back_cannot_stretch_the_session_past_its_planned_time()
    {
        var s = Start25();
        Assert.Equal(TimeSpan.FromMinutes(25), s.Left(At(-60)));
        Assert.Equal(0.0, s.Fraction(At(-60)), 6);
    }

    [Fact]
    public void The_ring_fills_as_time_passes()
    {
        var s = Start25();
        Assert.Equal(0.5, s.Fraction(At(12.5)), 6);
        Assert.Equal(0.2, s.Fraction(At(5)), 6);
    }

    [Fact]
    public void Pause_freezes_the_time_left_and_resume_continues_from_it()
    {
        var s = Start25().Pause(At(10));
        Assert.True(s.IsPaused);
        Assert.Equal(TimeSpan.FromMinutes(15), s.Left(At(10)));
        Assert.Equal(TimeSpan.FromMinutes(15), s.Left(At(500)));   // an hour or a day later: still 15
        Assert.Equal(15, s.MinutesLeft(At(500)));
        Assert.False(s.IsFinished(At(500)));
        var r = s.Resume(At(30));
        Assert.False(r.IsPaused);
        Assert.Equal(At(45), r.EndsUtc);
        Assert.Equal(TimeSpan.FromMinutes(10), r.Left(At(35)));
    }

    [Fact]
    public void Pause_and_resume_in_the_wrong_state_change_nothing()
    {
        var s = Start25();
        Assert.Same(s, s.Resume(At(1)));
        var p = s.Pause(At(5));
        Assert.Same(p, p.Pause(At(6)));
        var finished = s.Pause(At(30));   // already over
        Assert.False(finished.IsPaused);
    }

    [Fact]
    public void Adding_minutes_pushes_the_end_and_the_planned_total()
    {
        var s = Start25().AddMinutes(5, At(20));
        Assert.Equal(30, s.PlannedMinutes);
        Assert.Equal(At(30), s.EndsUtc);
        Assert.Equal(TimeSpan.FromMinutes(10), s.Left(At(20)));
        Assert.Equal(0.0 + 20.0 / 30.0, s.Fraction(At(20)), 6);
    }

    [Fact]
    public void Adding_minutes_while_paused_adds_to_what_is_left()
    {
        var s = Start25().Pause(At(10)).AddMinutes(5, At(12));
        Assert.Equal(TimeSpan.FromMinutes(20), s.Left(At(100)));
        Assert.Equal(30, s.PlannedMinutes);
    }

    [Fact]
    public void Adding_zero_or_negative_minutes_does_nothing()
    {
        var s = Start25();
        Assert.Same(s, s.AddMinutes(0, At(1)));
        Assert.Same(s, s.AddMinutes(-5, At(1)));
    }

    [Fact]
    public void The_planned_time_has_an_upper_limit()
    {
        var s = FocusSession.Start(1, 60, T0).AddMinutes(100_000, T0);
        Assert.Equal(FocusSession.MaxPlannedMinutes, s.PlannedMinutes);
        Assert.Equal(TimeSpan.FromMinutes(FocusSession.MaxPlannedMinutes), s.Left(T0));
    }

    [Fact]
    public void Start_keeps_the_minutes_within_sane_limits()
    {
        Assert.Equal(1, FocusSession.Start(1, 0, T0).PlannedMinutes);
        Assert.Equal(FocusSession.MaxPlannedMinutes, FocusSession.Start(1, 99999, T0).PlannedMinutes);
    }

    [Theory]
    [InlineData(0, 1.0)]        // at the start the next change is when 24:00 is reached: one minute
    [InlineData(0.25, 0.75)]
    [InlineData(1, 1.0)]
    [InlineData(24, 1.0)]
    [InlineData(24.5, 0.5)]
    public void Next_change_is_the_time_until_the_displayed_minutes_change(double elapsed, double expectedMinutes)
    {
        var s = Start25();
        var wait = s.NextChange(At(elapsed));
        Assert.Equal(expectedMinutes, wait.TotalMinutes, 6);
        // After waiting that long, the number really has changed (and one tick earlier it had not).
        Assert.Equal(s.MinutesLeft(At(elapsed)) - 1, s.MinutesLeft(At(elapsed) + wait + TimeSpan.FromMilliseconds(1)));
        Assert.Equal(s.MinutesLeft(At(elapsed)), s.MinutesLeft(At(elapsed) + wait - TimeSpan.FromMilliseconds(1)));
    }

    [Fact]
    public void Next_change_is_zero_when_finished_and_infinite_while_paused()
    {
        var s = Start25();
        Assert.Equal(TimeSpan.Zero, s.NextChange(At(30)));
        Assert.Equal(Timeout.InfiniteTimeSpan, s.Pause(At(5)).NextChange(At(6)));
    }

    [Theory]
    [InlineData(0, 0)]
    [InlineData(0.9, 0)]
    [InlineData(1, 1)]
    [InlineData(12.7, 12)]
    [InlineData(25, 25)]
    [InlineData(40, 25)]
    public void Minutes_done_are_whole_minutes_of_what_was_planned(double elapsed, int expected) =>
        Assert.Equal(expected, Start25().MinutesDone(At(elapsed)));

    [Fact]
    public void Minutes_done_after_a_pause_and_added_time()
    {
        var s = Start25().Pause(At(10)).AddMinutes(5, At(11));    // 15 left + 5 = 20 left of 30
        Assert.Equal(10, s.MinutesDone(At(300)));
    }

    // ---- text ----

    [Fact]
    public void A_running_session_survives_serialize_and_parse()
    {
        var s = Start25().AddMinutes(5, At(1));
        Assert.Equal(s, FocusSession.TryParse(s.Serialize()));
    }

    [Fact]
    public void A_paused_session_survives_serialize_and_parse()
    {
        var s = Start25().Pause(At(10.5));
        var back = FocusSession.TryParse(s.Serialize())!;
        Assert.Equal(s, back);
        Assert.True(back.IsPaused);
        Assert.Equal(TimeSpan.FromMinutes(14.5), back.PausedLeft);
    }

    [Fact]
    public void Serialize_is_one_line_without_line_breaks() => Assert.DoesNotContain('\n', Start25().Serialize());

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("   ")]
    [InlineData("hello")]
    [InlineData("focus2|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-|25")]       // another version
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-")]           // a field missing
    [InlineData("focus1|x|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-|25")]
    [InlineData("focus1|-3|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-|25")]
    [InlineData("focus1|7|never|2026-12-20T10:25:00.0000000Z|-|25")]
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|soon|-|25")]
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-|0")]
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-|999999")]
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|-1|25")]
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|999999999|25")]  // more left than planned
    [InlineData("focus1|7|2026-12-20T10:00:00.0000000Z|2026-12-20T10:25:00.0000000Z|abc|25")]
    public void Damaged_text_is_no_session(string? text) => Assert.Null(FocusSession.TryParse(text));
}

public class FocusWordsTests
{
    [Fact]
    public void A_session_that_ended_normally_names_the_task() =>
        Assert.Equal("Focus finished: Write report", FocusWords.Finished("Write report", new DateTime(2026, 12, 20, 15, 25, 0), whileAway: false));

    [Theory]
    [InlineData(15, 25, "Focus finished at 3:25 PM")]
    [InlineData(9, 5, "Focus finished at 9:05 AM")]
    [InlineData(0, 0, "Focus finished at 12:00 AM")]
    public void A_session_that_ended_while_away_says_when(int hour, int minute, string expected) =>
        Assert.Equal(expected, FocusWords.Finished("x", new DateTime(2026, 12, 20, hour, minute, 0), whileAway: true));

    [Fact]
    public void The_minutes_on_the_pill()
    {
        Assert.Equal("24 min", FocusWords.Left(24, paused: false));
        Assert.Equal("24 min (paused)", FocusWords.Left(24, paused: true));
    }
}
