namespace TaskIsland.Core.Models;

/// <summary>One small step of a task. Id 0 means "not saved yet".</summary>
public sealed record TaskStep(long Id, string Title, bool IsDone)
{
    public const int MaxSteps = 50;
    public const int MaxStepLength = 200;
}
