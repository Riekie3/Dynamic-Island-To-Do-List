using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.App.Logging;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>The "This week" card and the once-a-week note (docs/V1.2-BUILD.md, F3).</summary>
public sealed partial class IslandViewModel
{
    [ObservableProperty] private WeekCardViewModel? _week;

    partial void OnWeekChanged(WeekCardViewModel? value) => OnPropertyChanged(nameof(HasOverlay));

    [RelayCommand]
    private async Task OpenWeek()
    {
        if (Week is not null) return;
        try
        {
            Week = await BuildWeekAsync(0);
        }
        catch (Exception ex)
        {
            FileLogger.Error("open the weekly summary failed", ex);
            ShowNotice("Couldn't open the weekly summary.", error: true);
        }
    }

    private async Task<WeekCardViewModel> BuildWeekAsync(int offset)
    {
        var done = await _activity.GetDoneAsync(DateTime.SpecifyKind(new DateTime(2000, 1, 1), DateTimeKind.Utc), DateTime.SpecifyKind(new DateTime(2100, 1, 1), DateTimeKind.Utc));
        var focus = await _activity.GetFocusAsync(DateTime.SpecifyKind(new DateTime(2000, 1, 1), DateTimeKind.Utc), DateTime.SpecifyKind(new DateTime(2100, 1, 1), DateTimeKind.Utc));
        var oldest = await _activity.GetOldestAsync();
        var started = await _activity.GetStartedAsync();
        return new WeekCardViewModel(done, focus, _clock.Now, oldest, started, () => Week = null, offset);
    }

    /// <summary>
    /// On the first opening of the panel in a new week: one notice "Last week: 18 done" with "See summary". Never when last
    /// week had no ticks, and only once per week (the week is remembered whether or not the notice was shown).
    /// </summary>
    private async Task CheckWeeklyNoteAsync()
    {
        try
        {
            if (!_settings.WeeklyNote) return;
            var thisWeek = WeekStats.WeekStart(_clock.Now).Date;
            if (_settings.LastWeeklyNote?.Date == thisWeek) return;

            _settings.LastWeeklyNote = thisWeek;
            await _settingsStore.SetAsync(AppSettings.Keys.LastWeeklyNote, IsoDate.ToLocalString(thisWeek, hasTime: false));

            var lastStart = thisWeek.AddDays(-7);
            var from = lastStart.ToUniversalTime();
            var to = thisWeek.ToUniversalTime();
            var done = await _activity.GetDoneAsync(from, to);
            int count = WeekStats.Compute(done, [], thisWeek.AddDays(-1)).Total;   // counted per local day inside last week
            if (count == 0) return;
            ShowNotice($"Last week: {count} done", error: false, actionText: "See summary", action: () => _ = OpenWeekAtAsync(1));
        }
        catch (Exception ex)
        {
            FileLogger.Error("the weekly note failed", ex);
        }
    }

    private async Task OpenWeekAtAsync(int offset)
    {
        try
        {
            HideNotice();
            Week = await BuildWeekAsync(offset);
        }
        catch (Exception ex)
        {
            FileLogger.Error("open the weekly summary failed", ex);
        }
    }

    [RelayCommand]
    private void NoticeAction()
    {
        var action = _noticeAction;
        HideNotice();
        action?.Invoke();
    }
}
