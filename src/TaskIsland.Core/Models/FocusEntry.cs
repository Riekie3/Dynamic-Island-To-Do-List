namespace TaskIsland.Core.Models;

/// <summary>One finished (or stopped) focus session: when it started (UTC) and the whole minutes done.</summary>
public sealed record FocusEntry(long TaskId, DateTime StartedUtc, int Minutes);
