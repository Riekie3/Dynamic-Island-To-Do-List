using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>
/// Which tasks a view shows: every list, one list, or Today (a view, not a real list). <c>default</c> is "all lists".
/// Ids as stored in <see cref="AppSettings.SelectedListId"/>: 0 = all, -1 = Today, above 0 = a list.
/// </summary>
public readonly record struct TaskScope
{
    public const long AllId = 0, TodayId = -1;

    private enum Kind { All, List, Today }

    private readonly Kind _kind;
    private readonly long _listId;
    private readonly DateTime _nowLocal;

    private TaskScope(Kind kind, long listId, DateTime nowLocal)
    {
        _kind = kind;
        _listId = listId;
        _nowLocal = nowLocal;
    }

    public static TaskScope All => default;
    public static TaskScope List(long listId) => new(Kind.List, listId, default);
    public static TaskScope Today(DateTime nowLocal) => new(Kind.Today, 0, nowLocal);

    public static TaskScope FromId(long id, DateTime nowLocal) => id switch
    {
        TodayId => Today(nowLocal),
        > 0 => List(id),
        _ => All,
    };

    public bool IsToday => _kind == Kind.Today;
    public bool IsAll => _kind == Kind.All;

    /// <summary>The local moment Today was worked out at (used to put late tasks first).</summary>
    public DateTime NowLocal => _nowLocal;

    /// <summary>The list id for a single list, else null.</summary>
    public long? ListId => _kind == Kind.List ? _listId : null;

    /// <summary>
    /// Deleted tasks are never in a scope. Today holds open tasks due today or earlier (any list) and tasks completed
    /// today (local date).
    /// </summary>
    public bool Contains(TaskItem t)
    {
        if (t.DeletedAt is not null) return false;
        return _kind switch
        {
            Kind.List => t.ListId == _listId,
            Kind.Today => t.IsCompleted
                ? t.CompletedAt is { } done && done.ToLocalTime().Date == _nowLocal.Date
                : t.DueDate is { } due && due.Date <= _nowLocal.Date,
            _ => true,
        };
    }
}
