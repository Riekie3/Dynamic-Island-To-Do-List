using System.Text;
using System.Text.Json;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using static TaskIsland.Core.Tests.TestData;

namespace TaskIsland.Core.Tests;

public class JsonTransferTests
{
    private static TransferData Parse(string json) => JsonTransfer.Parse(json, T0);

    private static string Doc(string tasks = "[]", string lists = "[{\"name\":\"Personal\",\"color\":\"#1E90FF\"}]",
        string app = "\"TaskIsland\"", string version = "1") =>
        $$"""{"app":{{app}},"formatVersion":{{version}},"lists":{{lists}},"tasks":{{tasks}}}""";

    private static string OneTask(string fields) => $"[{{{fields}}}]";

    private static ImportValidationException Fails(string json) =>
        Assert.Throws<ImportValidationException>(() => Parse(json));

    // ---- round trip ----

    [Fact]
    public void Export_then_parse_keeps_lists_and_task_to_list_mapping()
    {
        var lists = new[] { Personal, Office };
        var tasks = new[]
        {
            Task(1, "Buy milk", Priority.Low, listId: 1, sortOrder: 0, due: new DateTime(2026, 11, 5), hasTime: false),
            Task(2, "Quarterly report", Priority.High, listId: 2, sortOrder: 3, done: true, completedAt: T0.AddHours(2),
                due: new DateTime(2026, 11, 6, 14, 30, 0), hasTime: true),
        };
        tasks[0].Description = "2 litres";

        var json = JsonTransfer.Export(lists, tasks, T0);
        var data = Parse(json);

        Assert.Equal(["Personal", "Office Work"], data.Lists.Select(l => l.Name).ToArray());
        Assert.Equal("#A970FF", data.Lists[1].Color);
        Assert.Equal(2, data.Tasks.Count);

        var milk = data.Tasks.Single(t => t.Title == "Buy milk");
        Assert.Equal("Personal", milk.List);
        Assert.Equal(Priority.Low, milk.Priority);
        Assert.Equal("2 litres", milk.Description);
        Assert.Equal(new DateTime(2026, 11, 5), milk.DueDate);
        Assert.False(milk.DueHasTime);

        var report = data.Tasks.Single(t => t.Title == "Quarterly report");
        Assert.Equal("Office Work", report.List);
        Assert.True(report.IsCompleted);
        Assert.Equal(T0.AddHours(2), report.CompletedAt);
        Assert.Equal(new DateTime(2026, 11, 6, 14, 30, 0), report.DueDate);
        Assert.True(report.DueHasTime);
        Assert.Equal(T0.AddMinutes(2), report.CreatedAt);
        Assert.Equal(3, report.SortOrder);
    }

    [Fact]
    public void Export_writes_the_documented_header()
    {
        using var doc = JsonDocument.Parse(JsonTransfer.Export([Personal], [], T0));
        Assert.Equal("TaskIsland", doc.RootElement.GetProperty("app").GetString());
        Assert.Equal(2, doc.RootElement.GetProperty("formatVersion").GetInt32());
        Assert.Equal(JsonValueKind.Array, doc.RootElement.GetProperty("tasks").ValueKind);
    }

    [Fact]
    public void Export_single_list_only_includes_that_list()
    {
        var tasks = new[] { Task(1, "A", listId: 1), Task(2, "B", listId: 2) };
        var data = Parse(JsonTransfer.Export([Personal, Office], tasks, T0, onlyListId: 2));
        Assert.Equal(["Office Work"], data.Lists.Select(l => l.Name).ToArray());
        Assert.Equal(["B"], data.Tasks.Select(t => t.Title).ToArray());
    }

    [Fact]
    public void Export_leaves_out_deleted_tasks()
    {
        var tasks = new[] { Task(1, "Keep"), Task(2, "Gone", deletedAt: T0) };
        var data = Parse(JsonTransfer.Export([Personal], tasks, T0));
        Assert.Equal(["Keep"], data.Tasks.Select(t => t.Title).ToArray());
    }

    // ---- accepted shapes ----

    [Fact]
    public void Minimal_task_gets_sensible_defaults()
    {
        var data = Parse(Doc(OneTask("\"title\":\"  Pay rent  \"")));
        var t = Assert.Single(data.Tasks);
        Assert.Equal("Pay rent", t.Title);
        Assert.Equal(Priority.Medium, t.Priority);
        Assert.False(t.IsCompleted);
        Assert.Null(t.List);
        Assert.Equal(T0, t.CreatedAt);
    }

    [Theory]
    [InlineData("high", Priority.High)]
    [InlineData("MEDIUM", Priority.Medium)]
    [InlineData("Low", Priority.Low)]
    public void Priority_is_case_insensitive(string text, Priority expected)
    {
        var data = Parse(Doc(OneTask($"\"title\":\"x\",\"priority\":\"{text}\"")));
        Assert.Equal(expected, data.Tasks[0].Priority);
    }

    [Fact]
    public void Task_list_is_matched_ignoring_case()
    {
        var data = Parse(Doc(OneTask("\"title\":\"x\",\"list\":\"personal\"")));
        Assert.Equal("personal", data.Tasks[0].List);
    }

    [Fact]
    public void A_file_without_lists_is_accepted_when_tasks_have_no_list()
    {
        var json = """{"app":"TaskIsland","formatVersion":1,"tasks":[{"title":"x"}]}""";
        var data = Parse(json);
        Assert.Empty(data.Lists);
        Assert.Single(data.Tasks);
    }

    [Fact]
    public void Colour_is_normalised_to_upper_case()
    {
        var data = Parse(Doc(lists: "[{\"name\":\"X\",\"color\":\"#abcdef\"}]"));
        Assert.Equal("#ABCDEF", data.Lists[0].Color);
    }

    // ---- rejected files ----

    [Theory]
    [InlineData("")]
    [InlineData("   ")]
    public void Empty_file_is_rejected(string json) => Assert.Contains("empty", Fails(json).Message);

    [Fact]
    public void Broken_json_is_rejected() => Assert.Contains("not valid JSON", Fails("{ nope").Message);

    [Fact]
    public void Root_must_be_an_object() => Assert.Contains("not a TaskIsland export", Fails("[1,2]").Message);

    [Theory]
    [InlineData("\"OtherApp\"")]
    [InlineData("42")]
    public void Wrong_app_name_is_rejected(string app) => Fails(Doc(app: app));

    [Theory]
    [InlineData("3")]
    [InlineData("0")]
    [InlineData("\"1\"")]
    public void Unsupported_format_version_is_rejected(string version) => Fails(Doc(version: version));

    [Fact]
    public void Missing_format_version_is_rejected() =>
        Fails("""{"app":"TaskIsland","tasks":[]}""");

    [Fact]
    public void Tasks_must_be_an_array()
    {
        Fails("""{"app":"TaskIsland","formatVersion":1,"tasks":{}}""");
        Fails("""{"app":"TaskIsland","formatVersion":1}""");
    }

    [Fact]
    public void More_than_ten_thousand_tasks_is_rejected()
    {
        var tasks = "[" + string.Join(",", Enumerable.Repeat("{\"title\":\"x\"}", JsonTransfer.MaxTasks + 1)) + "]";
        Assert.Contains("10,000", Fails(Doc(tasks)).Message.Replace("10 000", "10,000"));
    }

    [Fact]
    public void Exactly_ten_thousand_tasks_is_fine()
    {
        var tasks = "[" + string.Join(",", Enumerable.Repeat("{\"title\":\"x\"}", JsonTransfer.MaxTasks)) + "]";
        Assert.Equal(JsonTransfer.MaxTasks, Parse(Doc(tasks)).Tasks.Count);
    }

    [Fact]
    public void File_over_ten_megabytes_is_rejected()
    {
        var big = new string('x', JsonTransfer.MaxFileBytes + 1);
        Assert.Contains("10 MB", Fails(Doc(OneTask($"\"title\":\"a\",\"description\":\"{big}\""))).Message);
    }

    [Theory]
    [InlineData("\"title\":\"\"")]
    [InlineData("\"title\":\"   \"")]
    [InlineData("\"description\":\"no title\"")]
    [InlineData("\"title\":5")]
    public void Missing_or_blank_title_is_rejected(string fields) => Fails(Doc(OneTask(fields)));

    [Fact]
    public void Title_over_500_characters_is_rejected() =>
        Fails(Doc(OneTask($"\"title\":\"{new string('a', 501)}\"")));

    [Fact]
    public void Title_of_exactly_500_characters_is_fine() =>
        Assert.Single(Parse(Doc(OneTask($"\"title\":\"{new string('a', 500)}\""))).Tasks);

    [Theory]
    [InlineData("Urgent")]
    [InlineData("1")]
    [InlineData("")]
    public void Unknown_priority_is_rejected(string priority) =>
        Fails(Doc(OneTask($"\"title\":\"x\",\"priority\":\"{priority}\"")));

    [Theory]
    [InlineData("\"createdAt\":\"not a date\"")]
    [InlineData("\"createdAt\":12345")]
    [InlineData("\"completedAt\":\"tomorrow-ish\"")]
    [InlineData("\"dueDate\":\"31/12/2026\"")]
    [InlineData("\"dueDate\":\"soon\"")]
    public void Bad_dates_are_rejected(string field) => Fails(Doc(OneTask($"\"title\":\"x\",{field}")));

    [Fact]
    public void Task_pointing_at_an_unknown_list_is_rejected()
    {
        var ex = Fails(Doc(OneTask("\"title\":\"x\",\"list\":\"Nowhere\"")));
        Assert.Contains("Nowhere", ex.Message);
    }

    [Theory]
    [InlineData("red")]
    [InlineData("#FFF")]
    [InlineData("#GGGGGG")]
    [InlineData("1E90FF")]
    public void Bad_colour_is_rejected(string color) =>
        Fails(Doc(lists: $"[{{\"name\":\"X\",\"color\":\"{color}\"}}]"));

    [Fact]
    public void Duplicate_list_names_are_rejected_ignoring_case() =>
        Fails(Doc(lists: "[{\"name\":\"Work\",\"color\":\"#1E90FF\"},{\"name\":\"work\",\"color\":\"#1E90FF\"}]"));

    [Theory]
    [InlineData("")]
    [InlineData("   ")]
    public void Blank_list_name_is_rejected(string name) =>
        Fails(Doc(lists: $"[{{\"name\":\"{name}\",\"color\":\"#1E90FF\"}}]"));

    [Fact]
    public void List_name_over_40_characters_is_rejected() =>
        Fails(Doc(lists: $"[{{\"name\":\"{new string('n', 41)}\",\"color\":\"#1E90FF\"}}]"));

    [Fact]
    public void More_than_twenty_lists_is_rejected()
    {
        var lists = "[" + string.Join(",", Enumerable.Range(1, 21).Select(i => $"{{\"name\":\"L{i}\",\"color\":\"#1E90FF\"}}")) + "]";
        Fails(Doc(lists: lists));
    }

    [Fact]
    public void Notes_over_2000_characters_are_rejected() =>
        Fails(Doc(OneTask($"\"title\":\"x\",\"description\":\"{new string('d', 2001)}\"")));

    [Fact]
    public void One_bad_task_rejects_the_whole_file()
    {
        // The first task is fine, the second is not: nothing may be returned.
        Fails(Doc("[{\"title\":\"good\"},{\"title\":\"\"}]"));
    }

    [Fact]
    public void Validation_messages_are_readable_text()
    {
        var ex = Fails(Doc(OneTask("\"title\":\"Call mum\",\"priority\":\"Urgent\"")));
        Assert.Contains("Call mum", ex.Message);
        Assert.Contains("High, Medium or Low", ex.Message);
    }

    [Fact]
    public void Utf8_is_preserved()
    {
        var json = JsonTransfer.Export([Personal], [Task(1, "Beli kuih 🍰 untuk 妈妈")], T0);
        Assert.Equal("Beli kuih 🍰 untuk 妈妈", Parse(json).Tasks[0].Title);
        Assert.NotEmpty(Encoding.UTF8.GetBytes(json));
    }
}

/// <summary>Export format 2: snooze and repeat fields (docs/V1.2-BUILD.md, A5).</summary>
public class JsonTransferFormat2Tests
{
    private static TransferData Parse(string json) => JsonTransfer.Parse(json, T0);

    private static string Doc(string task, int version = 2) =>
        $$"""{"app":"TaskIsland","formatVersion":{{version}},"lists":[{"name":"Personal","color":"#1E90FF"}],"tasks":[{{task}}]}""";

    private static void Fails(string json, string contains) =>
        Assert.Contains(contains, Assert.Throws<ImportValidationException>(() => Parse(json)).Message);

    [Fact]
    public void Repeat_snooze_and_anchor_survive_export_and_parse()
    {
        var t = Task(1, "Pay rent", listId: 1, due: new DateTime(2027, 2, 28, 9, 0, 0), hasTime: true);
        t.RepeatRule = RepeatRule.Monthly;
        t.RepeatAnchorDay = 31;
        t.SnoozedUntil = new DateTime(2027, 2, 28, 9, 10, 0);

        var back = Parse(JsonTransfer.Export([Personal], [t], T0)).Tasks.Single();
        Assert.Equal(RepeatRule.Monthly, back.Repeat);
        Assert.Equal(31, back.RepeatAnchorDay);
        Assert.Equal(new DateTime(2027, 2, 28, 9, 10, 0), back.SnoozedUntil);
    }

    [Fact]
    public void A_plain_task_writes_none_of_the_new_fields()
    {
        var json = JsonTransfer.Export([Personal], [Task(1, "plain", listId: 1, due: new DateTime(2026, 12, 20))], T0);
        Assert.DoesNotContain("repeat", json);
        Assert.DoesNotContain("snoozedUntil", json);
    }

    [Fact]
    public void A_format_1_file_from_1_1_0_still_imports()
    {
        var data = Parse(Doc("""{"title":"old","dueDate":"2026-12-20","priority":"High"}""", version: 1));
        var t = data.Tasks.Single();
        Assert.Equal("old", t.Title);
        Assert.Null(t.Repeat);
        Assert.Null(t.SnoozedUntil);
        Assert.Null(t.RepeatAnchorDay);
    }

    [Fact]
    public void Format_3_is_refused_with_the_new_message()
    {
        Fails(Doc("""{"title":"x"}""", version: 3), "formatVersion must be 1 or 2");
    }

    [Theory]
    [InlineData("Daily", RepeatRule.Daily)]
    [InlineData("weekdays", RepeatRule.Weekdays)]
    [InlineData("Yearly", RepeatRule.Yearly)]
    public void Repeat_names_are_read(string name, RepeatRule expected)
    {
        var t = Parse(Doc($$"""{"title":"x","dueDate":"2026-12-20","repeat":"{{name}}"}""")).Tasks.Single();
        Assert.Equal(expected, t.Repeat);
        Assert.Null(t.RepeatAnchorDay);   // the database layer takes the due day
    }

    [Theory]
    [InlineData("\"Fortnightly\"")]
    [InlineData("\"1\"")]
    [InlineData("3")]
    [InlineData("\"\"")]
    [InlineData("\"Weekdays, Weekly\"")]   // Enum.TryParse would OR these into Monthly
    public void An_unknown_repeat_is_refused(string value) =>
        Fails(Doc($$"""{"title":"x","dueDate":"2026-12-20","repeat":{{value}}}"""), "the repeat must be");

    [Fact]
    public void A_repeat_without_a_due_date_is_refused() =>
        Fails(Doc("""{"title":"Weekly review","repeat":"Weekly"}"""), "needs a due date");

    [Theory]
    [InlineData("0")]
    [InlineData("32")]
    [InlineData("-1")]
    public void An_anchor_outside_1_to_31_is_refused(string anchor) =>
        Fails(Doc($$"""{"title":"x","dueDate":"2026-12-20","repeat":"Monthly","repeatAnchorDay":{{anchor}}}"""), "1 to 31");

    [Fact]
    public void An_anchor_that_is_not_a_number_is_refused() =>
        Fails(Doc("""{"title":"x","dueDate":"2026-12-20","repeat":"Monthly","repeatAnchorDay":"31"}"""), "whole number");

    [Fact]
    public void A_snooze_without_a_due_date_is_ignored()
    {
        var t = Parse(Doc("""{"title":"x","snoozedUntil":"2026-12-20T09:10:00"}""")).Tasks.Single();
        Assert.Null(t.SnoozedUntil);
    }

    [Fact]
    public void A_broken_snooze_is_refused() =>
        Fails(Doc("""{"title":"x","dueDate":"2026-12-20","snoozedUntil":"tomorrow"}"""), "snoozedUntil");
}

/// <summary>Steps in the export (format stays 2, the "steps" array is optional; docs/V1.2-BUILD.md, E4).</summary>
public class JsonTransferStepsTests
{
    private static TransferData Parse(string json) => JsonTransfer.Parse(json, T0);

    private static string Doc(string task) =>
        $$"""{"app":"TaskIsland","formatVersion":2,"lists":[{"name":"Personal","color":"#1E90FF"}],"tasks":[{{task}}]}""";

    private static void Fails(string json, string contains) =>
        Assert.Contains(contains, Assert.Throws<ImportValidationException>(() => Parse(json)).Message);

    [Fact]
    public void Steps_survive_export_and_parse_in_order()
    {
        var t = Task(1, "Pack", listId: 1);
        t.Steps = [new TaskStep(5, "boots", true), new TaskStep(6, "map", false)];
        var json = JsonTransfer.Export([Personal], [t], T0);
        Assert.Contains("\"formatVersion\": 2", json);
        var back = Parse(json).Tasks.Single();
        Assert.Equal(["boots", "map"], back.Steps!.Select(s => s.Title).ToArray());
        Assert.Equal(new[] { true, false }, back.Steps!.Select(s => s.Done).ToArray());
    }

    [Fact]
    public void A_task_without_steps_writes_no_steps_key_and_reads_as_null()
    {
        var json = JsonTransfer.Export([Personal], [Task(1, "plain", listId: 1)], T0);
        Assert.DoesNotContain("steps", json);
        Assert.Null(Parse(json).Tasks.Single().Steps);
    }

    [Fact]
    public void A_file_without_steps_still_imports() =>
        Assert.Null(Parse(Doc("""{"title":"x"}""")).Tasks.Single().Steps);

    [Fact]
    public void An_empty_steps_array_is_the_same_as_none() =>
        Assert.Null(Parse(Doc("""{"title":"x","steps":[]}""")).Tasks.Single().Steps);

    [Fact]
    public void Steps_are_trimmed_and_done_defaults_to_false()
    {
        var s = Parse(Doc("""{"title":"x","steps":[{"title":"  a  "}]}""")).Tasks.Single().Steps!;
        Assert.Equal("a", s[0].Title);
        Assert.False(s[0].Done);
    }

    [Fact]
    public void Fifty_steps_are_read_and_fifty_one_are_refused()
    {
        string Steps(int n) => "[" + string.Join(",", Enumerable.Range(1, n).Select(i => $"{{\"title\":\"s{i}\"}}")) + "]";
        Assert.Equal(50, Parse(Doc($$"""{"title":"x","steps":{{Steps(50)}}}""")).Tasks.Single().Steps!.Count);
        Fails(Doc($$"""{"title":"x","steps":{{Steps(51)}}}"""), "at most 50 steps");
    }

    [Fact]
    public void A_step_of_200_characters_is_read_and_201_is_refused()
    {
        Assert.Single(Parse(Doc($$"""{"title":"x","steps":[{"title":"{{new string('a', 200)}}"}]}""")).Tasks.Single().Steps!);
        Fails(Doc($$"""{"title":"x","steps":[{"title":"{{new string('a', 201)}}"}]}"""), "step 1 must be 1 to 200");
    }

    [Theory]
    [InlineData("""[{"title":""}]""")]
    [InlineData("""[{"title":"   "}]""")]
    [InlineData("""[{"done":true}]""")]
    [InlineData("""[{"title":5}]""")]
    public void A_step_without_a_proper_title_is_refused(string steps) =>
        Fails(Doc($$"""{"title":"x","steps":{{steps}}}"""), "step 1 must be");

    [Theory]
    [InlineData("\"nope\"", "must be an array")]
    [InlineData("{}", "must be an array")]
    [InlineData("[3]", "is not an object")]
    [InlineData("""[{"title":"a","done":"yes"}]""", "must be true or false")]
    public void Wrong_shapes_are_refused(string steps, string message) =>
        Fails(Doc($$"""{"title":"x","steps":{{steps}}}"""), message);
}
