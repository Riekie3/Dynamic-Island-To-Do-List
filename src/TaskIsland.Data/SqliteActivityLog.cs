using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Data;

/// <summary>Reads the tick history written by <see cref="SqliteTaskRepository"/> and stores focus sessions.</summary>
public sealed class SqliteActivityLog(Database db) : IActivityLog
{
    public const string SinceKey = "ActivityLogSince";

    public async Task<IReadOnlyList<DateTime>> GetDoneAsync(DateTime fromUtc, DateTime toUtc)
    {
        await using var conn = await db.OpenAsync();
        await using var cmd = conn.Cmd(null, "SELECT DoneAt FROM DoneLog WHERE DoneAt >= @from AND DoneAt < @to ORDER BY DoneAt",
            ("@from", IsoDate.ToUtcString(fromUtc)), ("@to", IsoDate.ToUtcString(toUtc)));
        var list = new List<DateTime>();
        await using var r = await cmd.ExecuteReaderAsync();
        while (await r.ReadAsync())
            if (IsoDate.TryParseUtc(r.GetString(0), out var v)) list.Add(v);
        return list;
    }

    public async Task<IReadOnlyList<FocusEntry>> GetFocusAsync(DateTime fromUtc, DateTime toUtc)
    {
        await using var conn = await db.OpenAsync();
        await using var cmd = conn.Cmd(null,
            "SELECT TaskId, StartedAt, Minutes FROM FocusLog WHERE StartedAt >= @from AND StartedAt < @to ORDER BY StartedAt",
            ("@from", IsoDate.ToUtcString(fromUtc)), ("@to", IsoDate.ToUtcString(toUtc)));
        var list = new List<FocusEntry>();
        await using var r = await cmd.ExecuteReaderAsync();
        while (await r.ReadAsync())
            if (IsoDate.TryParseUtc(r.GetString(1), out var v)) list.Add(new FocusEntry(r.GetInt64(0), v, r.GetInt32(2)));
        return list;
    }

    public async Task AddFocusAsync(long taskId, DateTime startedUtc, int minutes)
    {
        if (minutes < 1) return;
        await using var conn = await db.OpenAsync();
        await conn.ExecAsync(null, "INSERT INTO FocusLog (TaskId, StartedAt, Minutes) VALUES (@t, @s, @m)",
            ("@t", taskId), ("@s", IsoDate.ToUtcString(startedUtc)), ("@m", minutes));
    }

    public async Task<DateTime?> GetOldestAsync()
    {
        await using var conn = await db.OpenAsync();
        var done = await conn.ScalarAsync<string>(null, "SELECT MIN(DoneAt) FROM DoneLog");
        var focus = await conn.ScalarAsync<string>(null, "SELECT MIN(StartedAt) FROM FocusLog");
        DateTime? best = null;
        foreach (var text in new[] { done, focus })
            if (IsoDate.TryParseUtc(text, out var v) && (best is null || v < best)) best = v;
        return best;
    }

    public async Task<DateTime?> GetStartedAsync()
    {
        await using var conn = await db.OpenAsync();
        var text = await conn.ScalarAsync<string>(null, "SELECT SettingValue FROM Settings WHERE SettingKey = @k", ("@k", SinceKey));
        return IsoDate.TryParseUtc(text, out var v) ? v : null;
    }
}
