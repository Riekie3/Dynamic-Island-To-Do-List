using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>Display order and filtering rules (PLAN.md section 4.3).</summary>
public static class TaskSorter
{
    /// <summary>
    /// Returns the tasks to display. <paramref name="listId"/> null means "All lists". Deleted tasks are never shown.
    /// Active: Priority, list order, task SortOrder, CreatedAt, Id. Completed: newest CompletedAt first.
    /// All: the active block followed by the completed block.
    /// </summary>
    public static IReadOnlyList<TaskItem> Apply(IEnumerable<TaskItem> tasks, TaskFilter filter, long? listId,
        IEnumerable<TodoList> lists) =>
        Apply(tasks, filter, listId is { } id ? TaskScope.List(id) : TaskScope.All, lists);

    /// <summary>
    /// Same rules for a <see cref="TaskScope"/>. In Today the open tasks are ordered late first, then by due moment, then
    /// priority and id (time decides the order there); every other scope keeps the order above.
    /// </summary>
    public static IReadOnlyList<TaskItem> Apply(IEnumerable<TaskItem> tasks, TaskFilter filter, TaskScope scope,
        IEnumerable<TodoList> lists)
    {
        var listOrder = lists.ToDictionary(l => l.Id, l => l.SortOrder);
        var scoped = tasks.Where(scope.Contains).ToList();

        IEnumerable<TaskItem> Active() => scope.IsToday ? TodayOrder(scoped.Where(t => !t.IsCompleted), scope.NowLocal)
            : scoped.Where(t => !t.IsCompleted)
            .OrderBy(t => t.Priority)
            .ThenBy(t => listOrder.GetValueOrDefault(t.ListId, int.MaxValue))
            .ThenBy(t => t.SortOrder)
            .ThenBy(t => t.CreatedAt)
            .ThenBy(t => t.Id);

        IEnumerable<TaskItem> Completed() => scoped.Where(t => t.IsCompleted)
            .OrderByDescending(t => t.CompletedAt ?? DateTime.MinValue)
            .ThenByDescending(t => t.Id);

        return filter switch
        {
            TaskFilter.Active => Active().ToList(),
            TaskFilter.Completed => Completed().ToList(),
            _ => Active().Concat(Completed()).ToList(),
        };
    }

    private static IEnumerable<TaskItem> TodayOrder(IEnumerable<TaskItem> open, DateTime nowLocal) =>
        open.OrderBy(t => t.DueDate is { } d && DueLabel.IsOverdue(d, t.DueHasTime, false, nowLocal) ? 0 : 1)
            .ThenBy(t => t.DueDate is { } d ? DueLabel.DueMoment(d, t.DueHasTime) : DateTime.MaxValue)
            .ThenBy(t => t.Priority)
            .ThenBy(t => t.Id);
}
