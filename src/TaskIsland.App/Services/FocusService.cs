using System.Windows.Threading;
using TaskIsland.App.Logging;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.Services;

/// <summary>A focus session that ran to its end. <paramref name="WhileAway"/>: the PC slept or the app was closed past the end.</summary>
public sealed record FocusEnd(long TaskId, string Title, long ListId, int Minutes, DateTime EndedUtc, bool WhileAway);

/// <summary>
/// Owns the one running focus session (docs/V1.2-BUILD.md, F5 and F6). State is one setting, <c>FocusState</c>, so it is saved
/// in a single write and survives a restart. One one-shot <see cref="DispatcherTimer"/> is set to the moment the number of
/// minutes changes (or the end); nothing runs while paused or while there is no session. All members run on the UI thread.
/// </summary>
public sealed class FocusService : IDisposable
{
    private static readonly TimeSpan Slack = TimeSpan.FromMilliseconds(80);
    /// <summary>An end found later than this after the fact counts as "while away" ("Focus finished at 3:25 PM").</summary>
    private static readonly TimeSpan AwayAfter = TimeSpan.FromSeconds(20);

    private readonly ISettingsStore _store;
    private readonly AppSettings _settings;
    private readonly IClock _clock;
    private readonly IActivityLog _log;
    private readonly DispatcherTimer _timer;

    public FocusService(ISettingsStore store, AppSettings settings, IClock clock, IActivityLog log)
    {
        _store = store;
        _settings = settings;
        _clock = clock;
        _log = log;
        _timer = new DispatcherTimer(DispatcherPriority.Normal);
        _timer.Tick += (_, _) => { _timer.Stop(); Tick(); };
    }

    public FocusSession? Session { get; private set; }
    public string TaskTitle { get; private set; } = "";
    public long ListId { get; private set; }
    public bool IsActive => Session is not null;

    /// <summary>Debug builds only: a session lasts this many seconds instead of its minutes (tests); the planned minutes become the seconds rounded up.</summary>
    public int? DebugSeconds { get; set; }

    /// <summary>The session started, paused, resumed, got more time or stopped, or the displayed minute changed.</summary>
    public event Action? Changed;

    /// <summary>The session ran to its end (also when that was found after the PC slept or the app was closed).</summary>
    public event Action<FocusEnd>? Finished;

    // ---- commands ----

    public async Task StartAsync(long taskId, string title, long listId, int minutes)
    {
        if (Session is not null) await StopAsync();   // the caller asked first (Confirm card); the old time is saved
        var now = _clock.UtcNow;
        var s = FocusSession.Start(taskId, minutes, now);
        if (DebugSeconds is { } secs) s = s with { EndsUtc = now.AddSeconds(secs), PlannedMinutes = Math.Max(1, (int)Math.Ceiling(secs / 60.0)) };
        Session = s;
        TaskTitle = title;
        ListId = listId;
        FileLogger.Info($"focus started: {minutes} min");
        await SaveAsync();
        Arm();
        Changed?.Invoke();
    }

    public async Task PauseAsync()
    {
        if (Session is not { IsPaused: false } s) return;
        Session = s.Pause(_clock.UtcNow);
        if (!Session.IsPaused) return;
        FileLogger.Info("focus paused");
        await SaveAsync();
        Arm();
        Changed?.Invoke();
    }

    public async Task ResumeAsync()
    {
        if (Session is not { IsPaused: true } s) return;
        Session = s.Resume(_clock.UtcNow);
        FileLogger.Info("focus resumed");
        await SaveAsync();
        Arm();
        Changed?.Invoke();
    }

    public async Task AddMinutesAsync(int minutes)
    {
        if (Session is not { } s) return;
        Session = s.AddMinutes(minutes, _clock.UtcNow);
        FileLogger.Info($"focus: {minutes} more minutes");
        await SaveAsync();
        Arm();
        Changed?.Invoke();
    }

    /// <summary>Stops before the end. The whole minutes done so far are logged when there is at least one.</summary>
    public async Task StopAsync()
    {
        if (Session is not { } s) return;
        var now = _clock.UtcNow;
        Session = null;
        _timer.Stop();
        int minutes = s.MinutesDone(now);
        FileLogger.Info($"focus stopped after {minutes} min");
        // A failed write must not leave the pill on screen (Changed still runs), and a failed save must not lose the minutes.
        try { await SaveAsync(); }
        catch (Exception ex) { FileLogger.Error("focus: saving the stopped session failed", ex); }
        try { if (minutes >= 1) await LogAsync(s, minutes); }
        catch (Exception ex) { FileLogger.Error("focus: logging the stopped session failed", ex); }
        Changed?.Invoke();
    }

    /// <summary>
    /// Drops the running session without writing it to the history: Reset and Replace-import empty the history, so the
    /// minutes so far must not land in the fresh one. No-op when nothing runs.
    /// </summary>
    public async Task DiscardAsync()
    {
        if (Session is null) return;
        Session = null;
        _timer.Stop();
        FileLogger.Info("focus discarded (reset or replace-import)");
        await SaveAsync();
        Changed?.Invoke();
    }

    // ---- times ----

    /// <summary>The timer's moment passed.</summary>
    private void Tick()
    {
        if (Session is not { } s) return;
        if (s.IsFinished(_clock.UtcNow)) _ = FinishAsync(whileAway: false);
        else { Arm(); Changed?.Invoke(); }
    }

    /// <summary>
    /// Wake, unlock, clock change: the timer may have been overslept or the clock moved. A session past its end finishes now
    /// ("while away" when that was a while ago); otherwise the timer is set again.
    /// </summary>
    public void Recheck()
    {
        if (Session is not { } s) return;
        if (s.IsFinished(_clock.UtcNow)) _ = FinishAsync(whileAway: _clock.UtcNow - s.EndsUtc > AwayAfter);
        else { Arm(); Changed?.Invoke(); }
    }

    private void Arm()
    {
        _timer.Stop();
        if (Session is not { IsPaused: false } s) return;
        var wait = s.NextChange(_clock.UtcNow);
        if (wait < TimeSpan.Zero) wait = TimeSpan.Zero;
        _timer.Interval = wait + Slack;
        _timer.Start();
    }

    private async Task FinishAsync(bool whileAway)
    {
        if (Session is not { } s) return;
        Session = null;
        _timer.Stop();
        var end = new FocusEnd(s.TaskId, TaskTitle, ListId, s.PlannedMinutes, s.EndsUtc, whileAway);
        FileLogger.Info($"focus finished: {s.PlannedMinutes} min{(whileAway ? " (while away)" : "")}");
        try
        {
            await SaveAsync();
            await LogAsync(s, s.PlannedMinutes);
        }
        catch (Exception ex) { FileLogger.Error("focus: saving the finished session failed", ex); }
        Changed?.Invoke();
        Finished?.Invoke(end);
    }

    // ---- start-up and data changes ----

    /// <summary>Start-up (after the tasks are loaded): a saved session continues, or finishes if its end has passed.</summary>
    public async Task RestoreAsync(IReadOnlyList<TaskItem> tasks)
    {
        var text = _settings.FocusState;
        if (string.IsNullOrEmpty(text)) return;
        var s = FocusSession.TryParse(text);
        var task = s is null ? null : tasks.FirstOrDefault(t => t.Id == s.TaskId && !t.IsCompleted && t.DeletedAt is null);
        if (s is null || task is null)
        {
            FileLogger.Info("focus: the saved session could not be used and was dropped");
            _settings.FocusState = "";
            await _store.SetAsync(AppSettings.Keys.FocusState, "");
            return;
        }
        Session = s;
        TaskTitle = task.Title;
        ListId = task.ListId;
        if (s.IsFinished(_clock.UtcNow)) { await FinishAsync(whileAway: true); return; }
        FileLogger.Info(s.IsPaused ? "focus: a paused session was restored" : "focus: a running session was restored");
        Arm();
        Changed?.Invoke();
    }

    /// <summary>The view model reloaded: a deleted or ticked task ends its session; a renamed one is picked up.</summary>
    public void OnDataChanged(IReadOnlyList<TaskItem> tasks)
    {
        if (Session is not { } s) return;
        var task = tasks.FirstOrDefault(t => t.Id == s.TaskId);
        if (task is null || task.IsCompleted || task.DeletedAt is not null)
        {
            FileLogger.Info("focus: its task was ticked or deleted");
            _ = StopAsync();
            return;
        }
        if (task.Title != TaskTitle || task.ListId != ListId)
        {
            TaskTitle = task.Title;
            ListId = task.ListId;
            Changed?.Invoke();
        }
    }

    private async Task SaveAsync()
    {
        var text = Session?.Serialize() ?? "";
        _settings.FocusState = text;   // Settings saves the whole object; it must not bring back an old state
        await _store.SetAsync(AppSettings.Keys.FocusState, text);
    }

    private Task LogAsync(FocusSession s, int minutes) => _log.AddFocusAsync(s.TaskId, s.StartedUtc, minutes);

    public void Dispose() => _timer.Stop();
}
