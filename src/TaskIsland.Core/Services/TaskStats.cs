using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>Counters shown on the pill, in the header, in the footer and on list chips.</summary>
public sealed record TaskStats(int Total, int Completed, int Outstanding, int Percent)
{
    /// <summary>Counts non-deleted tasks. <paramref name="listId"/> null means all lists.</summary>
    public static TaskStats Compute(IEnumerable<TaskItem> tasks, long? listId = null) =>
        Compute(tasks, listId is { } id ? TaskScope.List(id) : TaskScope.All);

    /// <summary>Counts the non-deleted tasks that are in <paramref name="scope"/>.</summary>
    public static TaskStats Compute(IEnumerable<TaskItem> tasks, TaskScope scope)
    {
        int total = 0, completed = 0;
        foreach (var t in tasks)
        {
            if (!scope.Contains(t)) continue;
            total++;
            if (t.IsCompleted) completed++;
        }
        int percent = total == 0 ? 0 : (int)Math.Round(completed * 100.0 / total, MidpointRounding.AwayFromZero);
        return new TaskStats(total, completed, total - completed, percent);
    }
}
