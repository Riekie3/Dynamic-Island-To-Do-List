using Microsoft.Data.Sqlite;

namespace TaskIsland.Data;

/// <summary>
/// Connection factory and schema migration. One short-lived connection per operation (pooled); WAL mode lets the
/// app read while it writes. Foreign keys and the busy timeout are applied to every connection.
/// </summary>
public sealed class Database
{
    private readonly string _connectionString;

    public Database(AppPaths paths)
    {
        Paths = paths;
        _connectionString = new SqliteConnectionStringBuilder
        {
            DataSource = paths.DatabasePath,
            Mode = SqliteOpenMode.ReadWriteCreate,
            Pooling = true,
            // Seconds a command keeps retrying while another program holds a lock (the default is 30). Only TaskIsland
            // uses this file, so a long wait means it is locked from outside: fail sooner and show the start-up dialog
            // (PLAN.md section 7.10) instead of a minute of nothing.
            DefaultTimeout = 5,
        }.ToString();
    }

    public AppPaths Paths { get; }

    /// <summary>
    /// Called with the current schema version before an existing database is upgraded (the app makes a full copy in
    /// Backups). If it throws, the upgrade stops and the database is left as it was.
    /// </summary>
    public Func<int, Task>? BeforeUpgrade { get; set; }

    public async Task<SqliteConnection> OpenAsync()
    {
        var conn = new SqliteConnection(_connectionString);
        try
        {
            await conn.OpenAsync();
            // cache_size -1024 = 1 MB page cache per connection (PLAN.md section 6.7 rule 9).
            await ExecAsync(conn, "PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 3000; PRAGMA cache_size = -1024;");
            return conn;
        }
        catch
        {
            await conn.DisposeAsync();
            throw;
        }
    }

    /// <summary>Creates the folders and database file, switches to WAL and applies any missing migrations.</summary>
    public async Task InitializeAsync()
    {
        Paths.EnsureCreated();
        await using var conn = await OpenAsync();
        await ExecAsync(conn, "PRAGMA journal_mode = WAL;");

        int current = await GetUserVersionAsync(conn);
        if (current > Migrations.Latest)
            throw new InvalidOperationException(
                $"The database was created by a newer version of TaskIsland (schema {current}, this version supports {Migrations.Latest}).");

        // An existing database that is about to change gets a full copy first. A new file (version 0) has nothing to save.
        // If the copy fails, nothing is changed at all.
        if (current > 0 && current < Migrations.Latest && BeforeUpgrade is { } safetyCopy)
        {
            try { await safetyCopy(current); }
            catch (Exception ex)
            {
                throw new InvalidOperationException(
                    "The safety copy before the upgrade could not be made. Nothing was changed.", ex);
            }
        }

        foreach (var (version, sql) in Migrations.All.Where(m => m.Version > current).OrderBy(m => m.Version))
        {
            await using var tx = (SqliteTransaction)await conn.BeginTransactionAsync();
            await ExecAsync(conn, sql, tx);
            await ExecAsync(conn, $"PRAGMA user_version = {version};", tx);
            await tx.CommitAsync();
        }
    }

    public static async Task<int> GetUserVersionAsync(SqliteConnection conn)
    {
        await using var cmd = conn.CreateCommand();
        cmd.CommandText = "PRAGMA user_version;";
        return Convert.ToInt32(await cmd.ExecuteScalarAsync());
    }

    internal static async Task ExecAsync(SqliteConnection conn, string sql, SqliteTransaction? tx = null)
    {
        await using var cmd = conn.CreateCommand();
        cmd.Transaction = tx;
        cmd.CommandText = sql;
        await cmd.ExecuteNonQueryAsync();
    }
}
