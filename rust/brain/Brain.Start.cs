using System.Text.Json.Nodes;
using System.Windows.Threading;
using Microsoft.Win32;
using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.App.ViewModels;
using TaskIsland.App.Views;
using TaskIsland.Core.Mascot;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;
using TaskIsland.Windows;
using AppTheme = TaskIsland.Core.Models.ThemeMode;

namespace TaskIsland.Brain;

/// <summary>The test switches of <c>ti_init</c> ("debug"), as <c>LaunchOptions</c> has them in Debug builds of the app.</summary>
internal sealed record DebugOptions(string? Theme, bool NoMascot, string? Filter, string? Companion, int? PopSeconds,
    int? FocusSeconds, bool ReducedMotion, bool FullMotion)
{
    public static DebugOptions Read(JsonNode? d)
    {
#if DEBUG
        if (d is not null)
            return new(d["theme"]?.GetValue<string>(), d["no_mascot"]?.GetValue<bool>() == true, d["filter"]?.GetValue<string>(),
                d["companion"]?.GetValue<string>(), d["pop_seconds"]?.GetValue<int>(), d["focus_seconds"]?.GetValue<int>(),
                d["reduced_motion"]?.GetValue<bool>() == true, d["full_motion"]?.GetValue<bool>() == true);
#endif
        return new(null, false, null, null, null, null, false, false);
    }

    public void Apply(AppSettings s)
    {
        if (Enum.TryParse<AppTheme>(Theme, true, out var t)) s.Theme = t;
        if (NoMascot) s.MascotEnabled = false;
        if (Enum.TryParse<TaskFilter>(Filter, true, out var f)) s.CurrentFilter = f;
        if (Enum.TryParse<CompanionLevel>(Companion, true, out var c)) s.Companion = c;
    }
}

/// <summary>Start-up, in the order of <c>App.OnStartup</c>.</summary>
public sealed partial class Brain
{
    public const int Running = 0, Failed = 1, AlreadyRunning = 2;

    private SingleInstance? _instance;
    private AppPaths _paths = null!;
    private Database _db = null!;
    private IClock _clock = null!;
    private AppSettings _settings = null!;
    private SqliteSettingsStore _store = null!;
    private SqliteTaskRepository _tasks = null!;
    private SqliteTodoListRepository _lists = null!;
    private SqliteActivityLog _activity = null!;
    private BackupService _backup = null!;
    private MotionPolicy _motion = null!;
    private ReactionDirector _director = null!;
    private FocusService _focus = null!;
    private EfficiencyMode? _efficiency;
    private UpdateService _updates = null!;
    private ReminderService _reminders = null!;
    private TrayIconService _tray = null!;
    private RecoveryCoordinator _recovery = null!;
    private SettingsApplier _applier = null!;
    private DispatcherTimer? _preDeleteCleanup;

    public int Start(JsonNode options)
    {
        var paths = new AppPaths(options["root"]!.GetValue<string>());
        _paths = paths;
        bool testRoot = options["test_root"]?.GetValue<bool>() ?? true;
        TaskIsland.App.App.TestRoot = testRoot;
        TaskIsland.App.Assembly.Version = options["version"]!.GetValue<string>(); // before UpdateService and the settings logic
        bool startup = options["startup"]?.GetValue<bool>() == true;

        // 1. Single instance before anything else. A test data folder gets its own scope.
        _instance = new SingleInstance(testRoot ? Scope(paths.Root) : "");
        if (!_instance.TryAcquire())
        {
            bool sent = _instance.SignalFirstInstance();
            _instance = null;
            FileLogger.Init(paths.LogsDir);
            FileLogger.Info($"second launch (pid {Environment.ProcessId}): " +
                (sent ? "asked the running TaskIsland to expand" : "the running TaskIsland did not answer") + "; exiting");
            return AlreadyRunning;
        }

        FileLogger.Init(paths.LogsDir);
        FileLogger.Info($"start {TaskIsland.App.Assembly.Version}.0 pid {Environment.ProcessId} args [{(startup ? "--startup" : "")}]");
        HookGlobalExceptionHandlers();

        var task = RunAsync(options, testRoot, startup);
        // Usually finished already (SQLite answers at once); if not, a later failure arrives as the event "exit".
        return task.IsCompleted && !task.Result ? Failed : Running;
    }

    private async Task<bool> RunAsync(JsonNode options, bool testRoot, bool startup)
    {
        try
        {
            var debug = DebugOptions.Read(options["debug"]);
            _db = new Database(_paths);
            _clock = new SystemClock();
            _db.BeforeUpgrade = async from =>
            {
                var copy = await new BackupService(_db, _clock).BackupBeforeUpgradeAsync(from);
                FileLogger.Info($"safety copy before the upgrade from schema {from}: {Path.GetFileName(copy)}");
            };
            var settings = await OpenDatabaseAsync();
            if (settings is null)
            {
                FileLogger.Info("exit chosen in the database dialog");
                Exit(1);
                return false;
            }
            _settings = settings;
            _store = new SqliteSettingsStore(_db);
            debug.Apply(settings);
            var app = (TaskIsland.App.App)System.Windows.Application.Current;
            app.Settings = settings;
            app.ApplyTheme(settings.Theme);
            StartupManager.ApplyOnLaunch(settings, testRoot);

            _tasks = new SqliteTaskRepository(_db, _clock);
            _lists = new SqliteTodoListRepository(_db, _clock);
            _activity = new SqliteActivityLog(_db);
            _backup = new BackupService(_db, _clock);
            _focus = new FocusService(_store, settings, _clock, _activity);
            _updates = new UpdateService(_store, settings, _clock);
            _motion = new MotionPolicy(settings.AnimationsEnabled, debug.ReducedMotion)
            {
                FollowWindowsAnimations = settings.FollowWindowsAnimations && !debug.FullMotion,
            };
            _director = new ReactionDirector(settings, _motion, startup);
            _vm = new IslandViewModel(_tasks, _lists, _store, settings, _clock, _backup, _director, _activity, _focus, _updates);
            HookPanel();
            // Lists and tasks are loaded before anything is shown.
            await _vm.InitializeAsync();

            _window = new IslandWindow((IntPtr)options["hwnd"]!.GetValue<long>());
            _window.PillWanted = () => settings.ReminderPillAlert;
            _tray = new TrayIconService();
            var positioner = _positioner = new IslandPositioner(settings);
            _reminders = new ReminderService(_tasks, settings, _clock);
            _recovery = new RecoveryCoordinator(_window, settings, _director, _reminders, _vm, _backup, _store, _tray, positioner, _focus);
            _applier = new SettingsApplier(settings, _store, _window, _recovery, _reminders, _director, _motion, _vm);
#if DEBUG
            if (debug.PopSeconds is { } pop) _director.PopIntervalOverride = TimeSpan.FromSeconds(pop);
#endif
            HookIsland();
            _director.Start();
            _tray.EnsureVisible(force: false);
            _recovery.Attach();
            StartReminders();

            if (debug.FocusSeconds is { } seconds) _focus.DebugSeconds = seconds;
            StartFocus();
            await _focus.RestoreAsync(_vm.AllTasks);

            _vm.UpdateDetailsRequested += () => Send(new JsonObject { ["ev"] = "open_settings", ["page"] = "about" });
            _updates.Reschedule();

            _instance!.StartServer(
                () => Host.Post(() =>
                {
                    FileLogger.Info("second launch: expanding");
                    _window.OpenFromOutside();
                }),
                FileLogger.Warn);

            if (!settings.FirstRunCompleted)
            {
                settings.FirstRunCompleted = true;
                await _store.SetAsync(AppSettings.Keys.FirstRunCompleted, "true");
                // A new install is asked about the update check from the second day, not on the first run.
                settings.UpdateAskAfter = DateTime.Today.AddDays(1);
                await _store.SetAsync(AppSettings.Keys.UpdateAskAfter, IsoDate.ToLocalString(settings.UpdateAskAfter.Value, hasTime: false));
                FileLogger.Info("first run completed");
            }
            _ = RunDailyBackupAsync();
            _vm.DayChanged += () => _ = RunDailyBackupAsync();
            _preDeleteCleanup = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromHours(1) };
            _preDeleteCleanup.Tick += (_, _) => PruneExpiredPreDeleteBackups();
            _preDeleteCleanup.Start();

            Send(new JsonObject { ["ev"] = "ready" });
            if (!startup && !settings.StartCollapsed) _window.OpenFromOutside();
            FileLogger.Info("started" + (startup ? " (--startup)" : ""));
            Flush();
            return true;
        }
        catch (Exception ex)
        {
            FileLogger.Crash("start-up failed", ex);
            Send(new JsonObject { ["ev"] = "start_failed", ["text"] = ex.Message });
            return false;
        }
    }

    /// <summary>Opens the database; if it cannot be opened, asks what to do. Null when the user chose Exit.</summary>
    private async Task<AppSettings?> OpenDatabaseAsync()
    {
        while (true)
        {
            try
            {
                await _db.InitializeAsync();
                return await new SqliteSettingsStore(_db).LoadAsync();
            }
            catch (Exception ex)
            {
                FileLogger.Error("the database could not be opened at start-up", ex);
                var answer = Host.Ask(new JsonObject
                {
                    ["ask"] = "start_failure",
                    ["details"] = $"{ex.GetType().Name}: {ex.Message}\n\nData folder: {_paths.Root}",
                });
                var choice = answer["choice"]?.GetValue<string>() ?? "exit";
                // The names the C# app logs (StartupFailureChoice).
                FileLogger.Info("database dialog: " + choice switch
                {
                    "open_folder" => "OpenDataFolder",
                    "restore" => "RestoreFromBackup",
                    _ => "Exit",
                });
                switch (choice)
                {
                    case "open_folder": TaskIsland.App.App.OpenFolder(_paths.Root); break;
                    case "restore": await RestoreFromBackupAsync(); break;
                    default: return null;
                }
            }
        }
    }

    private async Task RestoreFromBackupAsync()
    {
        _paths.EnsureCreated();
        var dialog = new OpenFileDialog
        {
            Title = "Choose a TaskIsland backup",
            Filter = "TaskIsland backup (*.db)|*.db",
            InitialDirectory = _paths.BackupsDir,
            CheckFileExists = true,
        };
        if (dialog.ShowDialog() != true) return;
        try
        {
            var kept = await new BackupService(_db, _clock).RestoreBrokenAsync(dialog.FileName);
            FileLogger.Info($"restored {dialog.FileName}; the unreadable file was kept as {kept ?? "(none)"}");
            StartInfo("Backup restored", kept is null
                ? "TaskIsland will now start with the backup."
                : "TaskIsland will now start with the backup. The file that could not be opened was kept as:\n" + kept, error: false);
        }
        catch (Exception ex)
        {
            FileLogger.Error("restore at start-up failed", ex);
            StartInfo("Couldn't restore that backup", ex.Message, error: true);
        }
    }

    private static void StartInfo(string heading, string text, bool error) =>
        Host.Ask(new JsonObject { ["ask"] = "start_info", ["heading"] = heading, ["text"] = text, ["error"] = error });

    private void StartReminders()
    {
        _reminders.ListName = _vm.ListName;
        _reminders.Notify += notice =>
        {
            _tray.ShowBalloon(notice, () =>
            {
                _vm.ShowList(notice.ListId);
                _window.OpenFromOutside();
            });
            // The widening pill takes the notch and pulses; otherwise the panel offers the buttons, the pulse ring and, for
            // "due now", the Surprised face. The early reminder keeps the face unchanged.
            if (!_window.ShowReminderAlert(notice, ReminderActions(notice)))
            {
                _vm.ShowReminderBar(notice);
                _window.PulseReminder();
                if (!notice.Early) _director.Request(Reaction.Surprised);
            }
        };
        _window.AlertHandedToPanel += (queued, _) => _vm.ShowReminderBar(queued);
        _vm.DataChanged += _reminders.OnDataChanged;
        _reminders.Start(_vm.AllTasks);
    }

    private void StartFocus()
    {
        _focus.Finished += end =>
        {
            var text = FocusWords.Finished(end.Title, end.EndedUtc.ToLocalTime(), end.WhileAway);
            var notice = new ReminderNotice("Focus finished", text, end.ListId, AlertText: "✓ " + text, TaskIds: [end.TaskId]);
            _tray.ShowBalloon(notice, () =>
            {
                _vm.ShowList(end.ListId);
                _window.OpenFromOutside();
            });
            if (!_window.ShowReminderAlert(notice, FocusEndActions(end)))
            {
                _vm.ShowFocusFinished(end);
                _window.PulseReminder();
                _director.Request(Reaction.Excited);
            }
        };
        _vm.DataChanged += _focus.OnDataChanged;
    }

    /// <summary>One due task gets Done and the three snoozes, several tasks the snoozes only, an early reminder Done only.</summary>
    private IReadOnlyList<IslandWindow.PillAction> ReminderActions(ReminderNotice notice)
    {
        if (notice.TaskIds is not { Count: > 0 }) return [];
        var done = new IslandWindow.PillAction("Done", "Done", () => _vm.DoneFromReminderAsync(notice), Primary: true);
        if (notice.Early) return [done];
        var snoozes = new List<IslandWindow.PillAction>
        {
            new("10 min", "Snooze 10 minutes", () => _vm.SnoozeFromReminderAsync(notice, SnoozeChoice.TenMinutes)),
            new("1 hour", "Snooze 1 hour", () => _vm.SnoozeFromReminderAsync(notice, SnoozeChoice.OneHour)),
            new("Tomorrow", "Snooze until tomorrow", () => _vm.SnoozeFromReminderAsync(notice, SnoozeChoice.Tomorrow)),
        };
        return notice.TaskIds.Count == 1 ? [done, .. snoozes] : snoozes;
    }

    private IReadOnlyList<IslandWindow.PillAction> FocusEndActions(FocusEnd end) =>
    [
        new("Done", "Done", () => _vm.DoneFromFocusAsync(end.TaskId), Primary: true),
        new($"Another {_settings.FocusMinutes} min", $"Another {_settings.FocusMinutes} minutes", () => _vm.AnotherFocusAsync(end.TaskId)),
        new("Close", "Close", () => Task.CompletedTask),
    ];

    private async Task RunDailyBackupAsync()
    {
        try
        {
            if (await _backup.RunDailyBackupIfDueAsync(_store) is { } path)
            {
                _settings.LastBackupAt = DateTime.UtcNow;
                FileLogger.Info($"daily backup written: {Path.GetFileName(path)}");
            }
        }
        catch (Exception ex)
        {
            FileLogger.Error("daily backup failed", ex);
        }
    }

    private void PruneExpiredPreDeleteBackups()
    {
        try
        {
            int removed = _backup.PruneExpiredPreDeleteBackups();
            if (removed > 0) FileLogger.Info($"removed {removed} pre-delete backup(s) older than 24 hours");
        }
        catch (Exception ex)
        {
            FileLogger.Error("could not remove old pre-delete backups", ex);
        }
    }

    private void HookGlobalExceptionHandlers()
    {
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
            FileLogger.Crash($"unhandled exception (terminating: {e.IsTerminating})", e.ExceptionObject as Exception);
        TaskScheduler.UnobservedTaskException += (_, e) =>
        {
            FileLogger.Crash("unobserved task exception", e.Exception);
            e.SetObserved();
        };
        // What DispatcherUnhandledException does in the app: tell the user and keep running.
        Exports.UnexpectedError = () => _vm?.ReportUnexpectedError();
    }

    /// <summary>ExitApp and OnExit of the app. The tray icon and the windows are gone already.</summary>
    public void Shutdown(int code)
    {
        try { CloseSettings(); }
        catch (Exception ex) { FileLogger.Error("settings close failed", ex); }
        _preDeleteCleanup?.Stop();
        try
        {
            _recovery?.Dispose();
            _reminders?.Dispose();
            _focus?.Dispose();
            _updates?.Dispose();
        }
        catch (Exception ex) { FileLogger.Error("dispose at exit failed", ex); }
        Microsoft.Data.Sqlite.SqliteConnection.ClearAllPools();
        _instance?.Dispose();
        FileLogger.Info($"exited (code {code})");
    }

    private void Exit(int code) => Send(new JsonObject { ["ev"] = "exit", ["code"] = code });

    private static void Send(JsonObject message) => Host.Send(message.ToJsonString());

    /// <summary>A stable short name for a test data folder (FNV-1a), so its instance never meets the real app.</summary>
    private static string Scope(string root)
    {
        uint h = 2166136261;
        foreach (char c in root.ToUpperInvariant()) { h ^= c; h *= 16777619; }
        return h.ToString("x8");
    }
}
