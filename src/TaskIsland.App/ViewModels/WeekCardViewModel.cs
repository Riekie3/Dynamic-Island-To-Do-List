using System.Collections.ObjectModel;
using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>One bar of the weekly card: the number above it, the letter below it, and its height in pixels.</summary>
public sealed record WeekBar(string Letter, int Count, double Height, bool IsToday, string Label);

/// <summary>
/// The "This week" card (docs/V1.2-BUILD.md, F3). The history is read once when the card opens; the arrows only recompute.
/// </summary>
public sealed partial class WeekCardViewModel : ObservableObject
{
    public const double MaxBarHeight = 72;
    private static readonly string[] Letters = ["M", "T", "W", "T", "F", "S", "S"];
    private static readonly string[] DayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

    private readonly IReadOnlyList<DateTime> _done;
    private readonly IReadOnlyList<FocusEntry> _focus;
    private readonly DateTime _nowLocal;
    private readonly DateTime? _oldestLocal;
    private readonly DateTime? _startedLocal;
    private readonly Action _close;
    private int _offset;

    public WeekCardViewModel(IReadOnlyList<DateTime> done, IReadOnlyList<FocusEntry> focus, DateTime nowLocal,
        DateTime? oldestUtc, DateTime? startedUtc, Action close, int weekOffset = 0)
    {
        _done = done;
        _focus = focus;
        _nowLocal = nowLocal;
        _oldestLocal = oldestUtc is { } o ? ToLocal(o) : null;
        _startedLocal = startedUtc is { } s ? ToLocal(s) : null;
        _close = close;
        Show(weekOffset);
    }

    private static DateTime ToLocal(DateTime utc) => DateTime.SpecifyKind(utc, DateTimeKind.Utc).ToLocalTime();

    public ObservableCollection<WeekBar> Bars { get; } = [];

    [ObservableProperty] private string _title = "";
    [ObservableProperty] private string _range = "";
    [ObservableProperty] private string _headline = "";
    [ObservableProperty] private bool _excited;
    [ObservableProperty] private bool _hasStreak;
    [ObservableProperty] private string _streakText = "";
    [ObservableProperty] private bool _hasFocus;
    [ObservableProperty] private string _focusText = "";
    [ObservableProperty] private bool _hasNote;
    [ObservableProperty] private string _note = "";
    [ObservableProperty] private bool _canGoEarlier;
    [ObservableProperty] private bool _canGoLater;

    public int WeekOffset => _offset;

    [RelayCommand]
    private void Earlier() { if (CanGoEarlier) Show(_offset + 1); }

    [RelayCommand]
    private void Later() { if (CanGoLater) Show(_offset - 1); }

    [RelayCommand]
    private void Close() => _close();

    private void Show(int offset)
    {
        _offset = Math.Max(0, offset);
        var w = WeekStats.Compute(_done, _focus, _nowLocal, _offset);
        var end = w.WeekStart.AddDays(6);

        Title = _offset switch { 0 => "This week", 1 => "Last week", _ => "Earlier week" };
        Range = $"{w.WeekStart.ToString("d MMM", CultureInfo.InvariantCulture)} to {end.ToString("d MMM", CultureInfo.InvariantCulture)}";

        int max = w.Days.Max();
        var today = _nowLocal.Date;
        Bars.Clear();
        for (int i = 0; i < 7; i++)
        {
            int c = w.Days[i];
            double h = max == 0 ? 3 : c == 0 ? 3 : Math.Max(6, Math.Round(MaxBarHeight * c / max));
            Bars.Add(new WeekBar(Letters[i], c, h, w.WeekStart.AddDays(i) == today, $"{DayNames[i]}: {c} done"));
        }

        Headline = WeekText.Headline(w, _offset);
        Excited = w.Total > w.PreviousTotal && w.Total > 0;

        HasStreak = _offset == 0 && w.Streak > 0;
        StreakText = w.Streak == 1 ? "Streak: 1 day" : $"Streak: {w.Streak} days";

        HasFocus = w.FocusMinutes > 0;
        FocusText = "Focus: " + WeekText.Minutes(w.FocusMinutes);

        // Tasks that were cleared before the history existed (the upgrade to 1.2.0) are missing from the older weeks.
        HasNote = _startedLocal is { } started && w.WeekStart < started.Date;
        Note = HasNote ? "Tasks cleared before 1.2.0 are not counted." : "";

        CanGoLater = _offset > 0;
        CanGoEarlier = _oldestLocal is { } oldest && oldest.Date < w.WeekStart;
    }
}
