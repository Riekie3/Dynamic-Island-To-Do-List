using TaskIsland.Core.Models;
using static TaskIsland.Core.Tests.TestData;

namespace TaskIsland.Core.Tests;

public class AppSettingsTests
{
    private static AppSettings From(params (string Key, string Value)[] pairs) =>
        AppSettings.FromDictionary(pairs.ToDictionary(p => p.Key, p => p.Value));

    [Fact]
    public void Empty_dictionary_gives_the_documented_defaults()
    {
        var s = AppSettings.FromDictionary(new Dictionary<string, string>());
        Assert.True(s.LaunchAtStartup);
        Assert.True(s.StartCollapsed);
        Assert.True(s.CollapseOnClickOutside);
        Assert.True(s.CollapseOnEscape);
        Assert.True(s.AlwaysShowNotch);
        Assert.Equal(ThemeMode.Dark, s.Theme);
        Assert.Equal(200, s.NotchWidth);
        Assert.Equal(0, s.HorizontalOffset);
        Assert.Equal(0, s.TopMargin);
        Assert.Equal(0.94, s.PanelOpacity);
        Assert.True(s.AnimationsEnabled);
        Assert.True(s.MascotEnabled);
        Assert.Equal(IdleReactions.Normal, s.IdleReactions);
        Assert.Equal(CompanionLevel.Calm, s.Companion);
        Assert.False(s.FollowWindowsAnimations);
        Assert.Equal(DensityMode.Comfortable, s.Density);
        Assert.True(s.HideInFullScreen);
        Assert.Equal("", s.MonitorDeviceName);
        Assert.Equal(0, s.AutoCollapseSeconds);
        Assert.True(s.RestoreAfterWake);
        Assert.True(s.PeekOnHover);
        Assert.True(s.RemindersEnabled);
        Assert.Equal("Ctrl+Alt+T", s.ToggleHotkey);
        Assert.True(s.CompletedFadeOut);
        Assert.True(s.DailyBackupEnabled);
        Assert.Equal(PillCountScope.AllLists, s.PillCountScope);
        Assert.False(s.FirstRunCompleted);
        Assert.Null(s.LastBackupAt);
        Assert.Equal(TaskFilter.Active, s.CurrentFilter);
        Assert.Equal(0, s.SelectedListId);
    }

    [Fact]
    public void Round_trip_keeps_every_value()
    {
        var original = new AppSettings
        {
            LaunchAtStartup = false, StartCollapsed = false, CollapseOnClickOutside = false, CollapseOnEscape = false,
            AlwaysShowNotch = false, Theme = ThemeMode.System, NotchWidth = 240, HorizontalOffset = -1200, TopMargin = 640,
            PanelOpacity = 0.8, AnimationsEnabled = false, FollowWindowsAnimations = true, MascotEnabled = false,
            IdleReactions = IdleReactions.Lively, Companion = CompanionLevel.Lively, Density = DensityMode.Compact, HideInFullScreen = false,
            MonitorDeviceName = @"\\.\DISPLAY2", AutoCollapseSeconds = 30, RestoreAfterWake = false, PeekOnHover = false,
            RemindersEnabled = false, ToggleHotkey = "Ctrl+Shift+Y", CompletedFadeOut = false, DailyBackupEnabled = false,
            DefaultListId = 7, PillCountScope = PillCountScope.SelectedList, FirstRunCompleted = true,
            LastBackupAt = T0, CurrentFilter = TaskFilter.Completed, SelectedListId = 3,
            WeeklyNote = false, LastWeeklyNote = new DateTime(2026, 12, 14), FocusMinutes = 45, FocusState = "focus1|7|a|b|-|25",
            UpdateCheckEnabled = true, UpdateAsked = true, UpdateAskAfter = new DateTime(2026, 12, 20), LastUpdateCheckAt = T0,
            SkippedVersion = "1.3.0", UpdateNotifiedVersion = "1.3.1",
        };
        var copy = AppSettings.FromDictionary(original.ToDictionary());
        Assert.Equivalent(original, copy);
        Assert.Equal(T0, copy.LastBackupAt);
    }

    [Theory]
    [InlineData("NotchWidth", "50", 160)]
    [InlineData("NotchWidth", "9999", 280)]
    [InlineData("HorizontalOffset", "-9999", -4000)]
    [InlineData("HorizontalOffset", "9999", 4000)]
    [InlineData("HorizontalOffset", "1300", 1300)]
    [InlineData("TopMargin", "-5", 0)]
    [InlineData("TopMargin", "500", 500)]
    [InlineData("TopMargin", "99999", 8000)]
    [InlineData("AutoCollapseSeconds", "-1", 0)]
    public void Numbers_are_clamped_to_their_range(string key, string value, int expected)
    {
        var s = From((key, value));
        var actual = key switch
        {
            "NotchWidth" => s.NotchWidth,
            "HorizontalOffset" => s.HorizontalOffset,
            "TopMargin" => s.TopMargin,
            _ => s.AutoCollapseSeconds,
        };
        Assert.Equal(expected, actual);
    }

    [Theory]
    [InlineData("0.1", 0.70)]
    [InlineData("5", 1.00)]
    [InlineData("0.85", 0.85)]
    public void Opacity_is_clamped(string value, double expected)
    {
        Assert.Equal(expected, From(("PanelOpacity", value)).PanelOpacity);
    }

    [Fact]
    public void Garbage_values_fall_back_to_defaults()
    {
        var s = From(("LaunchAtStartup", "maybe"), ("Theme", "Neon"), ("NotchWidth", "wide"), ("PanelOpacity", "NaN"),
            ("Density", "99"), ("DefaultListId", "-4"), ("LastBackupAt", "yesterday"), ("ToggleHotkey", "   "));
        Assert.True(s.LaunchAtStartup);
        Assert.Equal(ThemeMode.Dark, s.Theme);
        Assert.Equal(200, s.NotchWidth);
        Assert.Equal(0.94, s.PanelOpacity);
        Assert.Equal(DensityMode.Comfortable, s.Density);
        Assert.Equal(0, s.DefaultListId);
        Assert.Null(s.LastBackupAt);
        Assert.Equal("Ctrl+Alt+T", s.ToggleHotkey);
    }

    [Theory]
    [InlineData("off", IdleReactions.Off)]
    [InlineData("Rare", IdleReactions.Rare)]
    [InlineData("LIVELY", IdleReactions.Lively)]
    [InlineData("often", IdleReactions.Normal)]
    [InlineData("7", IdleReactions.Normal)]
    [InlineData("", IdleReactions.Normal)]
    public void IdleReactions_parses_names_and_falls_back_to_Normal(string value, IdleReactions expected)
    {
        Assert.Equal(expected, From(("IdleReactions", value)).IdleReactions);
    }

    [Theory]
    [InlineData("off", CompanionLevel.Off)]
    [InlineData("LIVELY", CompanionLevel.Lively)]
    [InlineData("always", CompanionLevel.Calm)]
    [InlineData("", CompanionLevel.Calm)]
    public void Companion_parses_names_and_falls_back_to_Calm(string value, CompanionLevel expected)
    {
        Assert.Equal(expected, From(("Companion", value)).Companion);
    }

    [Fact]
    public void MascotEnabled_garbage_keeps_the_default_and_false_is_kept()
    {
        Assert.True(From(("MascotEnabled", "yes")).MascotEnabled);
        Assert.False(From(("MascotEnabled", "false")).MascotEnabled);
    }

    [Fact]
    public void Enum_names_are_case_insensitive()
    {
        Assert.Equal(ThemeMode.Light, From(("Theme", "light")).Theme);
    }

    [Fact]
    public void Dictionary_uses_invariant_formatting()
    {
        var d = new AppSettings { PanelOpacity = 0.5 }.ToDictionary();
        Assert.Equal("0.5", d["PanelOpacity"]);
        Assert.Equal("true", d["LaunchAtStartup"]);
    }

    [Fact]
    public void Starter_palette_has_eight_valid_swatches()
    {
        Assert.Equal(8, TodoList.Palette.Count);
        Assert.All(TodoList.Palette, c => Assert.Matches("^#[0-9A-F]{6}$", c));
    }

    // ---- list switcher style (docs/LIST-SWITCHER-PLAN.md) ----

    [Fact]
    public void List_switcher_defaults_to_chips()
        => Assert.Equal(ListSwitcherStyle.Chips, AppSettings.FromDictionary(new Dictionary<string, string>()).ListSwitcher);

    [Fact]
    public void List_switcher_round_trips()
    {
        var s = new AppSettings { ListSwitcher = ListSwitcherStyle.Dropdown };
        Assert.Equal("Dropdown", s.ToDictionary()[AppSettings.Keys.ListSwitcher]);
        Assert.Equal(ListSwitcherStyle.Dropdown, AppSettings.FromDictionary(s.ToDictionary()).ListSwitcher);
    }

    [Theory]
    [InlineData("dropdown", ListSwitcherStyle.Dropdown)]
    [InlineData("Combo", ListSwitcherStyle.Chips)]
    [InlineData("", ListSwitcherStyle.Chips)]
    public void List_switcher_reads_any_case_and_falls_back_to_chips(string stored, ListSwitcherStyle expected)
        => Assert.Equal(expected, From((AppSettings.Keys.ListSwitcher, stored)).ListSwitcher);
}

public class SelectedListSettingTests
{
    private static AppSettings Load(string? value) => AppSettings.FromDictionary(
        value is null ? new Dictionary<string, string>() : new Dictionary<string, string> { [AppSettings.Keys.SelectedListId] = value });

    [Theory]
    [InlineData("-1", -1)]   // the Today view
    [InlineData("0", 0)]
    [InlineData("4", 4)]
    [InlineData("-5", 0)]
    [InlineData("abc", 0)]
    [InlineData("", 0)]
    public void Selected_list_accepts_today_and_ignores_nonsense(string text, long expected) =>
        Assert.Equal(expected, Load(text).SelectedListId);

    [Fact]
    public void Today_survives_a_round_trip()
    {
        var s = new AppSettings { SelectedListId = -1 };
        Assert.Equal(-1, AppSettings.FromDictionary(s.ToDictionary()).SelectedListId);
    }
}

public class PillCountScopeSettingTests
{
    [Theory]
    [InlineData("AllLists", PillCountScope.AllLists)]
    [InlineData("SelectedList", PillCountScope.SelectedList)]
    [InlineData("Today", PillCountScope.Today)]
    [InlineData("Tomorrow", PillCountScope.AllLists)]
    public void Pill_count_scope_reads_today_and_ignores_nonsense(string text, PillCountScope expected) =>
        Assert.Equal(expected, AppSettings.FromDictionary(new Dictionary<string, string> { [AppSettings.Keys.PillCountScope] = text }).PillCountScope);

    [Fact]
    public void The_weekly_note_is_on_by_default_and_remembers_no_week()
    {
        var s = AppSettings.FromDictionary(new Dictionary<string, string>());
        Assert.True(s.WeeklyNote);
        Assert.Null(s.LastWeeklyNote);
        Assert.DoesNotContain("LastWeeklyNote", s.ToDictionary().Keys);
    }

    [Theory]
    [InlineData("yesterday")]
    [InlineData("")]
    public void A_broken_last_weekly_note_reads_as_never(string value) =>
        Assert.Null(AppSettings.FromDictionary(new Dictionary<string, string> { ["LastWeeklyNote"] = value }).LastWeeklyNote);

    [Fact]
    public void The_last_weekly_note_is_a_local_date()
    {
        var d = new AppSettings { LastWeeklyNote = new DateTime(2026, 12, 14) }.ToDictionary();
        Assert.Equal("2026-12-14", d["LastWeeklyNote"]);
    }

    [Theory]
    [InlineData("15", 15)]
    [InlineData("25", 25)]
    [InlineData("45", 45)]
    [InlineData("60", 60)]
    [InlineData("30", 25)]
    [InlineData("0", 25)]
    [InlineData("-5", 25)]
    [InlineData("soon", 25)]
    public void Only_the_offered_focus_minutes_count(string value, int expected) =>
        Assert.Equal(expected, AppSettings.FromDictionary(new Dictionary<string, string> { ["FocusMinutes"] = value }).FocusMinutes);

    [Fact]
    public void Focus_defaults_are_25_minutes_and_no_session()
    {
        var s = AppSettings.FromDictionary(new Dictionary<string, string>());
        Assert.Equal(25, s.FocusMinutes);
        Assert.Equal("", s.FocusState);
    }

    [Fact]
    public void Update_settings_are_off_and_unasked_by_default()
    {
        var s = AppSettings.FromDictionary(new Dictionary<string, string>());
        Assert.False(s.UpdateCheckEnabled);
        Assert.False(s.UpdateAsked);
        Assert.Null(s.UpdateAskAfter);
        Assert.Null(s.LastUpdateCheckAt);
        Assert.Equal("", s.SkippedVersion);
        Assert.Equal("", s.UpdateNotifiedVersion);
    }

    [Theory]
    [InlineData("1.3.0", "1.3.0")]
    [InlineData(" 1.3.0 ", "1.3.0")]
    [InlineData("v1.3.0", "")]
    [InlineData("1.3", "")]
    [InlineData("https://evil.example", "")]
    [InlineData("", "")]
    public void A_skipped_version_must_be_a_plain_version(string stored, string expected)
    {
        var s = AppSettings.FromDictionary(new Dictionary<string, string> { ["SkippedVersion"] = stored, ["UpdateNotifiedVersion"] = stored });
        Assert.Equal(expected, s.SkippedVersion);
        Assert.Equal(expected, s.UpdateNotifiedVersion);
    }
}
