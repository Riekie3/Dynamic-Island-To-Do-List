using System.Diagnostics;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class TaskSearchTests
{
    private static TaskItem T(long id, string title, string? notes = null, bool done = false, DateTime? completedAt = null,
        Priority p = Priority.Medium, long list = 1) =>
        new() { Id = id, Title = title, Description = notes, IsCompleted = done, CompletedAt = completedAt, Priority = p, ListId = list };

    private static string Ids(IEnumerable<TaskItem> r) => string.Join(",", r.Select(t => t.Id));

    [Fact]
    public void An_empty_or_blank_query_finds_nothing()
    {
        var tasks = new[] { T(1, "Pay rent") };
        Assert.Empty(TaskSearch.Find(tasks, ""));
        Assert.Empty(TaskSearch.Find(tasks, "   "));
        Assert.Empty(TaskSearch.Find(tasks, null));
    }

    [Fact]
    public void Every_word_must_match_in_any_order()
    {
        var tasks = new[] { T(1, "Call supplier about invoice"), T(2, "Call mum"), T(3, "Invoice from supplier") };
        Assert.Equal("1,3", Ids(TaskSearch.Find(tasks, "invoice supplier")));
        Assert.Equal("1,3", Ids(TaskSearch.Find(tasks, "supplier invoice")));
        Assert.Equal("1", Ids(TaskSearch.Find(tasks, "call invoice")));
    }

    [Fact]
    public void Words_can_come_from_the_title_and_the_notes()
    {
        var tasks = new[] { T(1, "Call supplier", notes: "ask about the March invoice"), T(2, "Call supplier") };
        Assert.Equal("1", Ids(TaskSearch.Find(tasks, "supplier invoice")));
    }

    [Fact]
    public void Case_and_accents_are_ignored()
    {
        var tasks = new[] { T(1, "Café Münster visit") };
        Assert.Single(TaskSearch.Find(tasks, "CAFE munster"));
        Assert.Single(TaskSearch.Find(tasks, "café"));
    }

    [Fact]
    public void A_word_is_found_inside_a_longer_word()
    {
        Assert.Single(TaskSearch.Find([T(1, "Reschedule dentist")], "sched"));
    }

    [Fact]
    public void Only_the_first_eight_words_count()
    {
        var tasks = new[] { T(1, "a b c d e f g h") };
        Assert.Equal(8, TaskSearch.Words("a b c d e f g h i j k").Count);
        Assert.Single(TaskSearch.Find(tasks, "a b c d e f g h zzz"));   // the ninth word is ignored
    }

    [Fact]
    public void Open_tasks_come_first_then_completed_newest_first_and_deleted_never()
    {
        var t0 = new DateTime(2026, 12, 1, 0, 0, 0, DateTimeKind.Utc);
        var deleted = T(9, "milk run"); deleted.DeletedAt = t0;
        var tasks = new[]
        {
            T(1, "milk old", done: true, completedAt: t0),
            T(2, "milk low", p: Priority.Low),
            T(3, "milk new", done: true, completedAt: t0.AddDays(2)),
            T(4, "milk high", p: Priority.High),
            deleted,
        };
        Assert.Equal("4,2,3,1", Ids(TaskSearch.Find(tasks, "milk")));
    }

    [Fact]
    public void Open_tasks_follow_the_list_order_when_the_lists_are_given()
    {
        var lists = new[] { new TodoList { Id = 1, SortOrder = 2 }, new TodoList { Id = 2, SortOrder = 1 } };
        var tasks = new[] { T(1, "tea", list: 1), T(2, "tea", list: 2) };
        Assert.Equal("2,1", Ids(TaskSearch.Find(tasks, "tea", lists)));
    }

    [Fact]
    public void Matches_gives_the_pieces_to_highlight_joined_when_they_touch()
    {
        var m = TaskSearch.Matches("Call the supplier about the invoice", "the supp");
        Assert.Equal([(5, 3), (9, 4), (24, 3)], m);   // "the", "supp" (a gap before it, so not joined), the second "the"
        Assert.Equal([(0, 4)], TaskSearch.Matches("abcd", "ab bc cd"));   // 0-2, 1-3, 2-4 join into one piece
        Assert.Empty(TaskSearch.Matches("abc", ""));
        Assert.Empty(TaskSearch.Matches("abc", "xyz"));
    }

    [Fact]
    public void Matches_works_on_accents()
    {
        Assert.Equal([(0, 4)], TaskSearch.Matches("Café au lait", "cafe"));
    }

    [Fact]
    public void Ten_thousand_tasks_are_searched_quickly()
    {
        var rng = new Random(7);
        string[] vocab = ["invoice", "supplier", "call", "pay", "rent", "report", "slides", "plants", "water", "car", "insurance", "lorry"];
        string Sentence(int len) { var sb = new System.Text.StringBuilder(); while (sb.Length < len) sb.Append(vocab[rng.Next(vocab.Length)]).Append(' '); return sb.ToString()[..len]; }
        var tasks = Enumerable.Range(1, 10_000).Select(i => T(i, Sentence(30), Sentence(100))).ToList();

        TaskSearch.Find(tasks, "warm up");                       // JIT and culture data
        var sw = Stopwatch.StartNew();
        var found = TaskSearch.Find(tasks, "invoice supplier");
        sw.Stop();
        Console.WriteLine($"search 10,000 tasks: {sw.ElapsedMilliseconds} ms, {found.Count} found");
        Assert.True(sw.ElapsedMilliseconds < 250, $"took {sw.ElapsedMilliseconds} ms");   // the 20 ms target is checked in Release
    }
}

/// <summary>Step titles are searched like notes (docs/V1.2-BUILD.md, E4).</summary>
public class TaskSearchStepsTests
{
    private static TaskItem T(long id, string title, params string[] steps) =>
        new() { Id = id, Title = title, ListId = 1, Steps = steps.Select((s, i) => new TaskStep(id * 10 + i, s, false)).ToList() };

    [Fact]
    public void A_word_in_a_step_finds_the_task()
    {
        var tasks = new[] { T(1, "Trip", "book flights", "pack boots"), T(2, "Garden", "water plants") };
        Assert.Equal([1L], TaskSearch.Find(tasks, "boots").Select(t => t.Id).ToArray());
    }

    [Fact]
    public void Words_may_come_from_the_title_the_notes_and_different_steps()
    {
        var t = T(1, "Trip", "book flights", "pack boots");
        t.Description = "Lisbon in March";
        Assert.Single(TaskSearch.Find([t], "lisbon boots trip flights"));
        Assert.Empty(TaskSearch.Find([t], "boots hotel"));
    }

    [Fact]
    public void Case_and_accents_are_ignored_in_steps()
    {
        var tasks = new[] { T(1, "Dinner", "Réserver le café") };
        Assert.Single(TaskSearch.Find(tasks, "CAFE reserver"));
    }

    [Fact]
    public void A_deleted_task_is_not_found_by_its_steps()
    {
        var t = T(1, "Trip", "boots");
        t.DeletedAt = new DateTime(2026, 11, 1, 8, 0, 0, DateTimeKind.Utc);
        Assert.Empty(TaskSearch.Find([t], "boots"));
    }

    [Fact]
    public void A_task_without_steps_still_works()
    {
        Assert.Single(TaskSearch.Find([T(1, "Trip")], "trip"));
        Assert.Empty(TaskSearch.Find([T(1, "Trip")], "boots"));
    }
}
