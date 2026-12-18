namespace TaskIsland.Core.Models;

/// <summary>How a repeating task comes back after it is ticked (stored by name; null on a task means "never").</summary>
public enum RepeatRule { Daily, Weekdays, Weekly, Monthly, Yearly }
