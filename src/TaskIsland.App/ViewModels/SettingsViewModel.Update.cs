using System.Diagnostics;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>Settings > About: the update check (docs/V1.2-BUILD.md, G3).</summary>
public sealed partial class SettingsViewModel
{
    private readonly UpdateService _updates;
    private readonly FocusService _focus;
    private UpdateInfo? _shown;

    [ObservableProperty] private string _updateStatusText = "";
    [ObservableProperty] private string _updateNotes = "";
    [ObservableProperty] private bool _hasUpdateNotes;
    [ObservableProperty] private bool _canOpenUpdatePage;
    [ObservableProperty] private bool _canSkipUpdate;
    [ObservableProperty] private bool _isCheckingUpdate;

    /// <summary>"Check once a day": the switch. Turning it on or off also answers the question the panel would ask.</summary>
    public bool UpdateCheckEnabled
    {
        get => _s.UpdateCheckEnabled;
        set
        {
            if (!Set(_s.UpdateCheckEnabled, value, v => _s.UpdateCheckEnabled = v, AppSettings.Keys.UpdateCheckEnabled)) return;
            if (!_s.UpdateAsked) Set(_s.UpdateAsked, true, v => _s.UpdateAsked = v, AppSettings.Keys.UpdateAsked, property: nameof(UpdateAsked));
            _updates.Reschedule();
        }
    }

    public bool UpdateAsked => _s.UpdateAsked;

    private void ShowUpdateState(UpdateResult? r)
    {
        _shown = r?.Info ?? (r is null ? _updates.Offered : null);
        string current = _updates.Current.ToString(3);
        if (_shown is { } info)
        {
            bool skipped = _updates.SkippedVersion == info.Version;
            UpdateStatusText = skipped ? $"{info.Version.ToString(3)} is available. You chose to skip it." : $"{info.Version.ToString(3)} is available.";
            UpdateNotes = info.Notes;
            HasUpdateNotes = info.Notes.Length > 0;
            CanOpenUpdatePage = true;
            CanSkipUpdate = !skipped;
            return;
        }
        UpdateNotes = "";
        HasUpdateNotes = false;
        CanOpenUpdatePage = false;
        CanSkipUpdate = false;
        UpdateStatusText = r?.Status switch
        {
            UpdateStatus.Latest => $"You have the latest version ({current}).",
            UpdateStatus.Failed => "Could not reach GitHub. Try again later.",
            _ => "",
        };
    }

    [RelayCommand]
    private async Task CheckForUpdates()
    {
        if (IsCheckingUpdate) return;
        IsCheckingUpdate = true;
        UpdateStatusText = "Checking…";
        try { ShowUpdateState(await _updates.CheckNowAsync()); }
        finally { IsCheckingUpdate = false; }
    }

    /// <summary>The address is built from the version found, never taken from the reply (PLAN.md section 7.11 rule 3).</summary>
    [RelayCommand]
    private void OpenUpdatePage()
    {
        if (_shown is not { } info) return;
        Launch(UpdateCheck.PageFor(info.Version).AbsoluteUri);
    }

    [RelayCommand]
    private async Task SkipUpdate()
    {
        await _updates.SkipOfferedAsync();
        ShowUpdateState(_updates.LastResult);
    }

    private static void Launch(string url)
    {
        try { Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); }
        catch (Exception ex) { FileLogger.Warn($"could not open {url}: {ex.Message}"); }
    }
}
