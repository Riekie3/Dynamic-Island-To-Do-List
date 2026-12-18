using Microsoft.Data.Sqlite;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.Data.Tests;

/// <summary>
/// An existing database gets a full copy ("pre-upgrade-v&lt;version&gt;-*.db") before the schema changes. Built from
/// the real version 1 script, so these tests stay valid when later schema versions are added.
/// </summary>
public sealed class UpgradeSafetyTests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "TaskIsland-upg-" + Guid.NewGuid().ToString("N"));
    private readonly AppPaths _paths;
    private readonly FakeClock _clock = new();

    public UpgradeSafetyTests() => _paths = new AppPaths(_root);

    public void Dispose()
    {
        SqliteConnection.ClearAllPools();
        try { Directory.Delete(_root, true); } catch (IOException) { }
    }

    /// <summary>A database at schema version 1 with one task, written without the app's own code.</summary>
    private async Task MakeVersion1Async()
    {
        _paths.EnsureCreated();
        var v1 = Migrations.All.Single(m => m.Version == 1).Sql;
        await using var conn = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = _paths.DatabasePath, Pooling = false }.ToString());
        await conn.OpenAsync();
        await Database.ExecAsync(conn, v1);
        await Database.ExecAsync(conn, "INSERT INTO Tasks (ListId, Title, CreatedAt, UpdatedAt) " +
            "VALUES (1, 'old task', '2026-11-01T08:00:00.000Z', '2026-11-01T08:00:00.000Z'); PRAGMA user_version = 1;");
    }

    private Database NewDb()
    {
        var db = new Database(_paths);
        db.BeforeUpgrade = from => new BackupService(db, _clock).BackupBeforeUpgradeAsync(from);
        return db;
    }

    private string[] Copies() =>
        Directory.Exists(_paths.BackupsDir)
            ? Directory.GetFiles(_paths.BackupsDir, BackupService.PreUpgradePrefix + "*.db")
            : [];

    private static async Task<(int Version, long Tasks)> ReadAsync(string path)
    {
        await using var conn = new SqliteConnection(new SqliteConnectionStringBuilder { DataSource = path, Mode = SqliteOpenMode.ReadOnly, Pooling = false }.ToString());
        await conn.OpenAsync();
        return (await Database.GetUserVersionAsync(conn), await conn.ScalarAsync<long>(null, "SELECT COUNT(*) FROM Tasks"));
    }

    [Fact]
    public async Task Upgrading_an_old_database_first_writes_one_full_copy_at_the_old_version()
    {
        await MakeVersion1Async();
        await NewDb().InitializeAsync();

        var copy = Assert.Single(Copies());
        Assert.StartsWith("pre-upgrade-v1-", Path.GetFileName(copy));
        Assert.Equal((1, 1L), await ReadAsync(copy));          // still the old version, with the task
        Assert.Equal(Migrations.Latest, (await ReadAsync(_paths.DatabasePath)).Version);
    }

    [Fact]
    public async Task A_new_database_makes_no_copy()
    {
        await NewDb().InitializeAsync();
        Assert.Empty(Copies());
    }

    [Fact]
    public async Task A_second_start_makes_no_second_copy()
    {
        await MakeVersion1Async();
        await NewDb().InitializeAsync();
        await NewDb().InitializeAsync();
        Assert.Single(Copies());
    }

    [Fact]
    public async Task When_the_copy_fails_the_upgrade_stops_and_nothing_is_changed()
    {
        await MakeVersion1Async();
        var db = new Database(_paths) { BeforeUpgrade = _ => throw new IOException("disk full") };

        var ex = await Assert.ThrowsAsync<InvalidOperationException>(() => db.InitializeAsync());
        Assert.Contains("Nothing was changed", ex.Message);
        Assert.IsType<IOException>(ex.InnerException);
        SqliteConnection.ClearAllPools();
        Assert.Equal((1, 1L), await ReadAsync(_paths.DatabasePath));
    }

    [Fact]
    public async Task The_daily_clean_up_never_removes_the_upgrade_copy()
    {
        await MakeVersion1Async();
        var db = NewDb();
        await db.InitializeAsync();
        var backup = new BackupService(db, _clock);
        var settings = new SqliteSettingsStore(db);

        for (int day = 0; day < 15; day++)
        {
            _clock.Advance(TimeSpan.FromDays(1));
            await backup.RunDailyBackupIfDueAsync(settings);
            backup.PruneAutoBackups();
            backup.PruneExpiredPreDeleteBackups();
        }

        Assert.Single(Copies());
        Assert.True(Directory.GetFiles(_paths.BackupsDir, BackupService.AutoPrefix + "*.db").Length <= BackupService.KeepAutoBackups);
    }
}
