using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>What the panel says about updates (docs/V1.2-BUILD.md, G3): the one question, and one notice line per new version.</summary>
public sealed partial class IslandViewModel
{
    /// <summary>The notice (or the tray item) asks to see the details: App opens Settings on the About page.</summary>
    public event Action? UpdateDetailsRequested;

    public void RequestUpdateDetails() => UpdateDetailsRequested?.Invoke();

    /// <summary>The weekly note first (it needs the database), then the update notice if no note is showing.</summary>
    private async Task PanelNotesAsync()
    {
        if (AskUpdateQuestion()) return;
        await CheckWeeklyNoteAsync();
        if (!HasNotice && !HasOverlay) ShowUpdateNotice();
    }

    /// <summary>After the upgrade, once: "Check GitHub for new versions once a day?". A new install sees it from the second day.</summary>
    private bool AskUpdateQuestion()
    {
        if (_settings.UpdateAsked || Confirm is not null || ListEditor is not null || DeleteList is not null) return false;
        if (_settings.UpdateAskAfter is { } after && _clock.Now.Date < after.Date) return false;
        Confirm = new ConfirmViewModel(
            "Check for new versions?",
            "TaskIsland can ask GitHub once a day whether a new version exists. Nothing about you or your tasks is sent, "
            + "and nothing is installed by itself. You can change this in Settings > About.",
            "Yes", isDestructive: false,
            () => AnswerUpdateQuestionAsync(true),
            cancelText: "No", cancelAction: () => AnswerUpdateQuestionAsync(false));
        return true;
    }

    private async Task AnswerUpdateQuestionAsync(bool yes)
    {
        try
        {
            _settings.UpdateAsked = true;
            _settings.UpdateCheckEnabled = yes;
            await _settingsStore.SetAsync(AppSettings.Keys.UpdateAsked, "true");
            await _settingsStore.SetAsync(AppSettings.Keys.UpdateCheckEnabled, yes ? "true" : "false");
            _updates.Reschedule();
            FileLogger.Info("update check question answered: " + (yes ? "yes" : "no"));
        }
        catch (Exception ex)
        {
            FileLogger.Error("could not save the update answer", ex);
        }
    }

    /// <summary>One line in the panel per new version, never again for the same one.</summary>
    private void ShowUpdateNotice()
    {
        if (_updates.Offered is not { } o) return;
        string v = o.Version.ToString(3);
        if (_settings.UpdateNotifiedVersion == v) return;
        _settings.UpdateNotifiedVersion = v;
        _ = _settingsStore.SetAsync(AppSettings.Keys.UpdateNotifiedVersion, v);
        ShowNotice($"TaskIsland {v} is available", error: false, actionText: "Details", action: RequestUpdateDetails);
    }
}
