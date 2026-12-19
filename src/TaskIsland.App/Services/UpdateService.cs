using System.Net;
using System.Net.Http;
using System.Reflection;
using System.Windows.Threading;
using TaskIsland.App.Logging;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.Services;

public enum UpdateStatus { Latest, Available, Failed }

/// <summary>The outcome of one check. <paramref name="Info"/> is set when <paramref name="Status"/> is Available.</summary>
public sealed record UpdateResult(UpdateStatus Status, UpdateInfo? Info);

/// <summary>
/// The only network code in TaskIsland (docs/V1.2-BUILD.md, G2): one HTTPS GET to GitHub's "latest release" address, only after
/// the owner said Yes (once a day, one-shot timer) or clicked "Check now". A new HttpClient is made for each check and disposed
/// after it; no redirects, no cookies, 10 s limit, 1 MB limit. Nothing is sent but that request (and the user agent
/// "TaskIsland"). Everything here runs on the UI thread.
/// </summary>
public sealed class UpdateService : IDisposable
{
    public const string LatestUrl = "https://api.github.com/repos/Riekie3/Dynamic-Island-To-Do-List/releases/latest";
    private static readonly TimeSpan Every = TimeSpan.FromHours(24);
    private static readonly TimeSpan NotBeforeStart = StartDelay();
    private static readonly TimeSpan Limit = TimeSpan.FromSeconds(10);
    private const int MaxBody = 1024 * 1024;

    private readonly ISettingsStore _store;
    private readonly AppSettings _settings;
    private readonly IClock _clock;
    private readonly DispatcherTimer _timer;
    private readonly DateTime _startedUtc;
    private bool _busy, _disposed;

    public UpdateService(ISettingsStore store, AppSettings settings, IClock clock)
    {
        _store = store;
        _settings = settings;
        _clock = clock;
        _startedUtc = clock.UtcNow;
        _timer = new DispatcherTimer(DispatcherPriority.Background);
        _timer.Tick += (_, _) => { _timer.Stop(); _ = AutomaticAsync(); };
        Current = UpdateCheck.ParseCurrent(
            Assembly.GetEntryAssembly()?.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion)
            ?? new Version(0, 0, 0);
    }

    /// <summary>The version of this build.</summary>
    public Version Current { get; }

    /// <summary>The newest release found by the last successful check (even one that is skipped or not newer), or null.</summary>
    public UpdateInfo? Found { get; private set; }

    /// <summary>The found version when it is newer than this build and not skipped.</summary>
    public UpdateInfo? Offered =>
        Found is { } f && UpdateCheck.ShouldOffer(Current, f.Version, SkippedVersion) ? f : null;

    /// <summary>The last check, kept for the Settings page while the app runs.</summary>
    public UpdateResult? LastResult { get; private set; }

    public Version? SkippedVersion =>
        UpdateCheck.TryParseVersion("v" + _settings.SkippedVersion, out var v) ? v : null;

    /// <summary>A background check found a version to offer, or the offer changed (skip).</summary>
    public event Action? Changed;

    /// <summary>Never in the first 2 minutes after start. Debug builds only: <c>TASKISLAND_UPDATE_DELAY_SECONDS</c> shortens it for tests.</summary>
    private static TimeSpan StartDelay()
    {
#if DEBUG
        if (int.TryParse(Environment.GetEnvironmentVariable("TASKISLAND_UPDATE_DELAY_SECONDS"), out var secs) && secs is >= 0 and <= 120)
            return TimeSpan.FromSeconds(secs);
#endif
        return TimeSpan.FromMinutes(2);
    }

    // ---- the timer ----

    /// <summary>Arms (or disarms) the daily timer from the setting. Safe to call again; a switch turned off stops everything.</summary>
    public void Reschedule()
    {
        _timer.Stop();
        if (_disposed || !_settings.UpdateCheckEnabled) return;
        var now = _clock.UtcNow;
        var last = _settings.LastUpdateCheckAt;
        if (last is { } l && l > now) last = now;   // the clock was set back: count 24 hours from now
        var due = last is { } l2 ? l2 + Every : now;
        var first = _startedUtc + NotBeforeStart;
        if (due < first) due = first;
        var delay = due - now;
        if (delay < TimeSpan.FromSeconds(1)) delay = TimeSpan.FromSeconds(1);
        if (delay > Every) delay = Every;
        _timer.Interval = delay;
        _timer.Start();
    }

    private async Task AutomaticAsync()
    {
        try
        {
            if (!_settings.UpdateCheckEnabled) return;
            var before = Offered?.Version;
            var r = await RunCheckAsync();
            if (r.Status == UpdateStatus.Failed) FileLogger.Info("update check: could not check");
            else FileLogger.Info($"update check: {r.Status}");
            if (Offered?.Version != before) Changed?.Invoke();
        }
        catch (Exception ex)
        {
            FileLogger.Warn("update check failed: " + ex.Message);
        }
        finally
        {
            Reschedule();
        }
    }

    // ---- the check ----

    /// <summary>"Check now": always tries (also when the daily check is off). Never throws.</summary>
    public async Task<UpdateResult> CheckNowAsync()
    {
        var before = Offered?.Version;
        var r = await RunCheckAsync();
        if (Offered?.Version != before) Changed?.Invoke();
        if (_settings.UpdateCheckEnabled) Reschedule();   // a try counts for the 24 hours
        return r;
    }

    private async Task<UpdateResult> RunCheckAsync()
    {
        if (_busy) return LastResult ?? new UpdateResult(UpdateStatus.Failed, null);
        _busy = true;
        UpdateResult result;
        try
        {
            var json = await FetchAsync();
            var info = json is null ? null : UpdateCheck.ParseReply(json);
            if (json is null) result = new UpdateResult(UpdateStatus.Failed, null);
            else if (info is null) result = new UpdateResult(UpdateStatus.Failed, null);   // a draft, a pre-release or a strange reply
            else
            {
                Found = info;
                result = info.Version > Current ? new UpdateResult(UpdateStatus.Available, info) : new UpdateResult(UpdateStatus.Latest, null);
            }
        }
        catch (Exception ex)
        {
            FileLogger.Warn("update check failed: " + ex.GetType().Name);
            result = new UpdateResult(UpdateStatus.Failed, null);
        }
        finally
        {
            _busy = false;
        }
        LastResult = result;
        try
        {
            _settings.LastUpdateCheckAt = _clock.UtcNow;   // a try counts, also a failed one
            await _store.SetAsync(AppSettings.Keys.LastUpdateCheckAt, IsoDate.ToUtcString(_settings.LastUpdateCheckAt.Value));
        }
        catch (Exception ex)
        {
            FileLogger.Warn("could not save the time of the update check: " + ex.Message);
        }
        return result;
    }

    /// <summary>The body of a 200 answer, or null for anything else. One HttpClient for this one request.</summary>
    private static async Task<string?> FetchAsync()
    {
        var url = LatestUrl;
#if DEBUG
        // Tests only: a fake server on this PC. Anything but http://127.0.0.1:... is ignored.
        if (Environment.GetEnvironmentVariable("TASKISLAND_UPDATE_URL") is { } custom && custom.StartsWith("http://127.0.0.1:", StringComparison.Ordinal))
            url = custom;
#endif
        using var handler = new SocketsHttpHandler { AllowAutoRedirect = false, UseCookies = false, ConnectTimeout = Limit };
        using var http = new HttpClient(handler) { Timeout = Limit, MaxResponseContentBufferSize = MaxBody };
        http.DefaultRequestHeaders.UserAgent.ParseAdd("TaskIsland");
        http.DefaultRequestHeaders.Accept.ParseAdd("application/vnd.github+json");
        using var cts = new CancellationTokenSource(Limit);
        using var response = await http.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, cts.Token);
        if (response.StatusCode != HttpStatusCode.OK) return null;
        if (response.Content.Headers.ContentLength is > MaxBody) return null;
        // MaxResponseContentBufferSize is not applied with ResponseHeadersRead, and a reply without Content-Length (chunked)
        // would be read to the end. So the body is read here by hand and given up past 1 MB. The token covers the whole body.
        await using var stream = await response.Content.ReadAsStreamAsync(cts.Token);
        using var buffer = new System.IO.MemoryStream();
        var chunk = new byte[16 * 1024];
        int n;
        while ((n = await stream.ReadAsync(chunk, cts.Token)) > 0)
        {
            if (buffer.Length + n > MaxBody) return null;
            buffer.Write(chunk, 0, n);
        }
        return System.Text.Encoding.UTF8.GetString(buffer.GetBuffer(), 0, (int)buffer.Length);
    }

    // ---- the owner's choices ----

    /// <summary>"Skip this version": it is no longer offered; a newer one still is.</summary>
    public async Task SkipOfferedAsync()
    {
        if (Found is not { } f) return;
        _settings.SkippedVersion = f.Version.ToString(3);
        await _store.SetAsync(AppSettings.Keys.SkippedVersion, _settings.SkippedVersion);
        Changed?.Invoke();
    }

    public void Dispose()
    {
        _disposed = true;
        _timer.Stop();
    }
}
