namespace TaskIsland.Core.Models;

public sealed class TaskItem
{
    public const int MaxTitleLength = 500;
    public const int MaxDescriptionLength = 2000;

    public long Id { get; set; }
    public long ListId { get; set; }
    public string Title { get; set; } = "";
    public string? Description { get; set; }
    public Priority Priority { get; set; } = Priority.Medium;
    public bool IsCompleted { get; set; }

    /// <summary>UTC.</summary>
    public DateTime CreatedAt { get; set; }
    /// <summary>UTC.</summary>
    public DateTime UpdatedAt { get; set; }
    /// <summary>UTC.</summary>
    public DateTime? CompletedAt { get; set; }

    /// <summary>Local wall-clock due date/time (no time zone). Date-only values have <see cref="DueHasTime"/> false.</summary>
    public DateTime? DueDate { get; set; }
    public bool DueHasTime { get; set; }

    /// <summary>UTC. Set once the reminder for the current due date has been shown.</summary>
    public DateTime? ReminderShownAt { get; set; }

    /// <summary>UTC. Set once the early reminder (ReminderLeadMinutes before the due time) was shown or skipped for this due time.</summary>
    public DateTime? EarlyReminderShownAt { get; set; }

    /// <summary>Local. When set, the reminder fires at this moment instead of at the due moment (Snooze). Cleared when the due date changes or the task is ticked.</summary>
    public DateTime? SnoozedUntil { get; set; }

    /// <summary>Null = the task does not repeat. A repeating task needs a due date.</summary>
    public RepeatRule? RepeatRule { get; set; }

    /// <summary>Day of the month the series started on (1 to 31), so "monthly on the 31st" returns to the 31st after a short month.</summary>
    public int? RepeatAnchorDay { get; set; }

    /// <summary>The task created when this one was ticked (so unticking can remove it again).</summary>
    public long? NextTaskId { get; set; }

    /// <summary>The task's steps in order. Never changed in place (a new list is assigned), so <see cref="Clone"/> may share it.</summary>
    public IReadOnlyList<TaskStep> Steps { get; set; } = [];

    /// <summary>Order within (ListId, Priority).</summary>
    public int SortOrder { get; set; }

    /// <summary>UTC. Non-null means the task is soft-deleted (waiting for Undo to expire).</summary>
    public DateTime? DeletedAt { get; set; }

    public TaskItem Clone() => (TaskItem)MemberwiseClone();
}
