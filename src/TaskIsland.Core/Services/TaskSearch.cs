using System.Globalization;
using TaskIsland.Core.Models;

namespace TaskIsland.Core.Services;

/// <summary>
/// Searching tasks by words. Pure logic, nothing is stored or logged.
/// A task matches when every word of the query is found in its title or its notes, in any order. Case and accents are
/// ignored ("cafe" finds "Café"). At most <see cref="MaxWords"/> words are used. Step titles count like notes.
/// </summary>
public static class TaskSearch
{
    public const int MaxWords = 8;

    private static readonly CompareInfo Compare = CultureInfo.InvariantCulture.CompareInfo;
    private const CompareOptions Options = CompareOptions.IgnoreCase | CompareOptions.IgnoreNonSpace;

    /// <summary>The words of a query: split at white space, empty pieces dropped, at most <see cref="MaxWords"/>.</summary>
    public static IReadOnlyList<string> Words(string? query)
    {
        if (string.IsNullOrWhiteSpace(query)) return [];
        return query.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Take(MaxWords).ToList();
    }

    /// <summary>
    /// The matching tasks: open ones first in the order of the All view (priority, list order, task order), then
    /// completed ones, newest first. Deleted tasks never match. An empty query finds nothing.
    /// </summary>
    public static IReadOnlyList<TaskItem> Find(IEnumerable<TaskItem> tasks, string? query, IEnumerable<TodoList>? lists = null)
    {
        var words = Words(query);
        if (words.Count == 0) return [];

        var hits = new List<TaskItem>();
        foreach (var t in tasks)
            if (t.DeletedAt is null && MatchesAll(t, words)) hits.Add(t);

        var listOrder = (lists ?? []).ToDictionary(l => l.Id, l => l.SortOrder);
        var open = hits.Where(t => !t.IsCompleted)
            .OrderBy(t => t.Priority)
            .ThenBy(t => listOrder.GetValueOrDefault(t.ListId, int.MaxValue))
            .ThenBy(t => t.SortOrder)
            .ThenBy(t => t.CreatedAt)
            .ThenBy(t => t.Id);
        var done = hits.Where(t => t.IsCompleted)
            .OrderByDescending(t => t.CompletedAt ?? DateTime.MinValue)
            .ThenByDescending(t => t.Id);
        return open.Concat(done).ToList();
    }

    /// <summary>
    /// The pieces of <paramref name="text"/> to highlight: where each word of the query occurs, sorted, overlapping pieces
    /// joined. Nothing for an empty query.
    /// </summary>
    public static IReadOnlyList<(int Start, int Length)> Matches(string? text, string? query)
    {
        var words = Words(query);
        if (words.Count == 0 || string.IsNullOrEmpty(text)) return [];

        var found = new List<(int Start, int Length)>();
        foreach (var word in words)
        {
            int pos = 0;
            while (pos < text.Length)
            {
                int at = Compare.IndexOf(text.AsSpan(pos), word, Options, out int length);
                if (at < 0) break;
                found.Add((pos + at, length));
                pos += at + Math.Max(length, 1);
            }
        }
        found.Sort((a, b) => a.Start.CompareTo(b.Start));

        var merged = new List<(int Start, int Length)>();
        foreach (var piece in found)
        {
            if (merged.Count > 0 && piece.Start <= merged[^1].Start + merged[^1].Length)
            {
                var last = merged[^1];
                merged[^1] = (last.Start, Math.Max(last.Length, piece.Start + piece.Length - last.Start));
            }
            else merged.Add(piece);
        }
        return merged;
    }

    private static bool MatchesAll(TaskItem t, IReadOnlyList<string> words)
    {
        foreach (var word in words)
        {
            if (Contains(t.Title, word)) continue;
            if (t.Description is { Length: > 0 } notes && Contains(notes, word)) continue;
            if (AnyStepContains(t.Steps, word)) continue;
            return false;
        }
        return true;
    }

    private static bool AnyStepContains(IReadOnlyList<TaskStep> steps, string word)
    {
        foreach (var step in steps)
            if (Contains(step.Title, word)) return true;
        return false;
    }

    private static bool Contains(string text, string word) => Compare.IndexOf(text, word, Options) >= 0;
}
