using System.ComponentModel;
using System.Text.Json.Nodes;
using TaskIsland.App.ViewModels;

namespace TaskIsland.Brain;

/// <summary>
/// The settings window's side. The settings logic exists only between "settings_open" and "settings_close"; while it
/// does, the whole page state is sent as "settings_page" whenever it differs from the last one.
/// </summary>
public sealed partial class Brain
{
    private bool _settingsOpen, _settingsDirty;
    private string _lastPage = "", _hotkeyProblem = "";

    private SettingsViewModel SettingsVm
    {
        get
        {
            if (_settingsVm is not null) return _settingsVm;
            _settingsVm = new SettingsViewModel(_settings, _applier, _vm, _tasks, _lists, _store, _backup,
                new Data.DataMaintenanceService(_db, _backup), new Core.Services.ImportService(_tasks, _lists, _store), _paths, _clock,
                _updates, _focus);
            _settingsVm.PropertyChanged += SettingsChanged;
            return _settingsVm;
        }
    }

    private void SettingsChanged(object? sender, PropertyChangedEventArgs e) => _settingsDirty = true;

    private void OpenSettings()
    {
        _ = SettingsVm;
        _settingsOpen = _settingsDirty = true;
        _lastPage = "";
        _hotkeyProblem = "";
    }

    /// <summary>A slider's last value is saved, then the logic is let go.</summary>
    private void CloseSettings()
    {
        _applier.FlushPending();
        if (_settingsVm is { } vm) vm.PropertyChanged -= SettingsChanged;
        _settingsVm = null;
        _settingsOpen = false;
        _lastPage = "";
        // As SettingsLauncher does after its window: the memory goes back now, while nothing else happens.
        // Aggressive also hands the emptied heap pages back to Windows (measured by tools/settings-memory-check.ps1).
        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Aggressive, blocking: true, compacting: true);
    }

    private void SendSettingsPage()
    {
        if (!_settingsOpen || !_settingsDirty || _settingsVm is not { } vm) return;
        _settingsDirty = false;
        var page = Page(vm).ToJsonString();
        if (page == _lastPage) return;
        _lastPage = page;
        Host.Send(page);
    }

    private static JsonArray Texts(IEnumerable<string> items)
    {
        var array = new JsonArray();
        foreach (var item in items) array.Add((JsonNode)item);
        return array;
    }

    private JsonObject Page(SettingsViewModel vm)
    {
        var rows = new JsonArray();
        foreach (var r in vm.ListRows)
            rows.Add((JsonNode)new JsonObject
            {
                ["id"] = r.Id, ["name"] = r.Name, ["color"] = r.ColorHex, ["count_text"] = r.CountText,
                ["can_up"] = r.CanUp, ["can_down"] = r.CanDown, ["can_delete"] = r.CanDelete,
            });
        // The value of each row, by the name of the C# property; "set" takes the same names.
        var values = new JsonObject
        {
            ["LaunchAtStartup"] = vm.LaunchAtStartup, ["StartCollapsed"] = vm.StartCollapsed, ["OpenExpanded"] = vm.OpenExpanded,
            ["CollapseOnClickOutside"] = vm.CollapseOnClickOutside, ["CollapseOnEscape"] = vm.CollapseOnEscape,
            ["AlwaysShowNotch"] = vm.AlwaysShowNotch, ["ThemeIndex"] = vm.ThemeIndex, ["AccentIndex"] = vm.AccentIndex,
            ["DensityIndex"] = vm.DensityIndex, ["ListSwitcherIndex"] = vm.ListSwitcherIndex, ["IdleIndex"] = vm.IdleIndex,
            ["CompanionIndex"] = vm.CompanionIndex, ["FocusMinutesIndex"] = vm.FocusMinutesIndex,
            ["NotchWidth"] = vm.NotchWidth, ["HorizontalOffset"] = vm.HorizontalOffset, ["TopMargin"] = vm.TopMargin,
            ["PanelOpacity"] = vm.PanelOpacity, ["MonitorIndex"] = vm.MonitorIndex, ["AutoCollapseIndex"] = vm.AutoCollapseIndex,
            ["AnimationsEnabled"] = vm.AnimationsEnabled, ["FollowWindowsAnimations"] = vm.FollowWindowsAnimations,
            ["MascotEnabled"] = vm.MascotEnabled, ["HideInFullScreen"] = vm.HideInFullScreen,
            ["RestoreAfterWake"] = vm.RestoreAfterWake, ["PeekOnHover"] = vm.PeekOnHover, ["WeeklyNote"] = vm.WeeklyNote,
            ["CompletedFadeOut"] = vm.CompletedFadeOut, ["RemindersEnabled"] = vm.RemindersEnabled,
            ["ReminderPillAlert"] = vm.ReminderPillAlert, ["ReminderBlink"] = vm.ReminderBlink,
            ["AlertWidthIndex"] = vm.AlertWidthIndex, ["LeadIndex"] = vm.LeadIndex, ["DefaultListIndex"] = vm.DefaultListIndex,
            ["PillScopeIndex"] = vm.PillScopeIndex, ["DailyBackupEnabled"] = vm.DailyBackupEnabled,
            ["UpdateCheckEnabled"] = vm.UpdateCheckEnabled,
        };
        var options = new JsonObject
        {
            ["ThemeIndex"] = Texts(vm.ThemeOptions), ["AccentIndex"] = Texts(vm.AccentOptions),
            ["DensityIndex"] = Texts(vm.DensityOptions), ["ListSwitcherIndex"] = Texts(vm.ListSwitcherOptions),
            ["IdleIndex"] = Texts(vm.IdleOptions), ["CompanionIndex"] = Texts(vm.CompanionOptions),
            ["FocusMinutesIndex"] = Texts(vm.FocusMinuteOptions), ["MonitorIndex"] = Texts(vm.MonitorOptions),
            ["AutoCollapseIndex"] = Texts(vm.AutoCollapseOptions), ["AlertWidthIndex"] = Texts(vm.AlertWidthOptions),
            ["LeadIndex"] = Texts(vm.LeadOptions), ["DefaultListIndex"] = Texts(vm.ListNames),
            ["PillScopeIndex"] = Texts(vm.PillScopeOptions),
        };
        return new JsonObject
        {
            ["ev"] = "settings_page",
            ["values"] = values,
            ["options"] = options,
            ["lead_enabled"] = vm.LeadEnabled,
            ["alert_options_enabled"] = vm.AlertOptionsEnabled,
            ["toggle_hotkey"] = vm.ToggleHotkey,
            ["hotkey_warning"] = vm.HotkeyWarning,
            ["hotkey_problem"] = _hotkeyProblem,
            ["list_rows"] = rows,
            ["can_add_list"] = vm.CanAddList,
            ["lists_message"] = vm.ListsMessage,
            ["data_status"] = vm.DataStatus,
            ["data_status_error"] = vm.DataStatusIsError,
            ["busy"] = vm.Busy,
            ["last_backup"] = vm.LastBackupText,
            ["data_folder"] = vm.DataFolder,
            ["app_version"] = vm.AppVersion,
            ["build_date"] = vm.BuildDate,
            ["runtime"] = vm.RuntimeText,
            ["update_status"] = vm.UpdateStatusText,
            ["update_notes"] = vm.UpdateNotes,
            ["has_update_notes"] = vm.HasUpdateNotes,
            ["can_open_update_page"] = vm.CanOpenUpdatePage,
            ["can_skip_update"] = vm.CanSkipUpdate,
            ["checking_update"] = vm.IsCheckingUpdate,
        };
    }

    private void SetSetting(string key, JsonNode value)
    {
        var vm = SettingsVm;
        bool B() => value.GetValue<bool>();
        int I() => value.GetValue<int>();
        double D() => value.GetValue<double>();
        switch (key)
        {
            case "LaunchAtStartup": vm.LaunchAtStartup = B(); break;
            case "StartCollapsed": vm.StartCollapsed = B(); break;
            case "OpenExpanded": vm.OpenExpanded = B(); break;
            case "CollapseOnClickOutside": vm.CollapseOnClickOutside = B(); break;
            case "CollapseOnEscape": vm.CollapseOnEscape = B(); break;
            case "AlwaysShowNotch": vm.AlwaysShowNotch = B(); break;
            case "ThemeIndex": vm.ThemeIndex = I(); break;
            case "AccentIndex": vm.AccentIndex = I(); break;
            case "DensityIndex": vm.DensityIndex = I(); break;
            case "ListSwitcherIndex": vm.ListSwitcherIndex = I(); break;
            case "IdleIndex": vm.IdleIndex = I(); break;
            case "CompanionIndex": vm.CompanionIndex = I(); break;
            case "FocusMinutesIndex": vm.FocusMinutesIndex = I(); break;
            case "NotchWidth": vm.NotchWidth = D(); break;
            case "HorizontalOffset": vm.HorizontalOffset = D(); break;
            case "TopMargin": vm.TopMargin = D(); break;
            case "PanelOpacity": vm.PanelOpacity = D(); break;
            case "MonitorIndex": vm.MonitorIndex = I(); break;
            case "AutoCollapseIndex": vm.AutoCollapseIndex = I(); break;
            case "AnimationsEnabled": vm.AnimationsEnabled = B(); break;
            case "FollowWindowsAnimations": vm.FollowWindowsAnimations = B(); break;
            case "MascotEnabled": vm.MascotEnabled = B(); break;
            case "HideInFullScreen": vm.HideInFullScreen = B(); break;
            case "RestoreAfterWake": vm.RestoreAfterWake = B(); break;
            case "PeekOnHover": vm.PeekOnHover = B(); break;
            case "WeeklyNote": vm.WeeklyNote = B(); break;
            case "CompletedFadeOut": vm.CompletedFadeOut = B(); break;
            case "RemindersEnabled": vm.RemindersEnabled = B(); break;
            case "ReminderPillAlert": vm.ReminderPillAlert = B(); break;
            case "ReminderBlink": vm.ReminderBlink = B(); break;
            case "AlertWidthIndex": vm.AlertWidthIndex = I(); break;
            case "LeadIndex": vm.LeadIndex = I(); break;
            case "DefaultListIndex": vm.DefaultListIndex = I(); break;
            case "PillScopeIndex": vm.PillScopeIndex = I(); break;
            case "DailyBackupEnabled": vm.DailyBackupEnabled = B(); break;
            case "UpdateCheckEnabled": vm.UpdateCheckEnabled = B(); break;
            default: TaskIsland.App.Logging.FileLogger.Warn($"set: unknown setting {key}"); break;
        }
    }

    /// <summary>The buttons of the settings pages.</summary>
    private void SettingsButton(string command, JsonNode c)
    {
        var vm = SettingsVm;
        void WithRow(System.Windows.Input.ICommand button)
        {
            long id = c["id"]!.GetValue<long>();
            if (vm.ListRows.FirstOrDefault(r => r.Id == id) is { } row) button.Execute(row);
            else Missing(command, id);
        }
        switch (command)
        {
            case "export": vm.ExportJsonCommand.Execute(null); break;
            case "import": vm.ImportJsonCommand.Execute(null); break;
            case "backup_now": vm.BackupNowCommand.Execute(null); break;
            case "restore": vm.RestoreBackupCommand.Execute(null); break;
            case "open_data_folder": vm.OpenDataFolderCommand.Execute(null); break;
            case "delete_all_backups": vm.DeleteAllBackupsCommand.Execute(null); break;
            case "reset": vm.ResetEverythingCommand.Execute(null); break;
            case "clear_all_completed": vm.ClearCompletedCommand.Execute(null); break;
            case "open_link": vm.OpenLinkCommand.Execute(c["url"]!.GetValue<string>()); break;
            case "check_updates": vm.CheckForUpdatesCommand.Execute(null); break;
            case "open_update_page": vm.OpenUpdatePageCommand.Execute(null); break;
            case "skip_update": vm.SkipUpdateCommand.Execute(null); break;
            case "rebind_hotkey": _hotkeyProblem = vm.TryRebindHotkey(c["text"]!.GetValue<string>()) ?? ""; break;
            case "new_list": vm.NewListCommand.Execute(null); break;
            case "edit_list": WithRow(vm.EditListCommand); break;
            case "list_up": WithRow(vm.MoveListUpCommand); break;
            case "list_down": WithRow(vm.MoveListDownCommand); break;
            case "delete_list": WithRow(vm.DeleteListCommand); break;
        }
        _settingsDirty = true;
    }
}
