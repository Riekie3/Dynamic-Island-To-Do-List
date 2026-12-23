using System.Globalization;
using System.Text;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Data;

namespace TaskIsland.Parity;

/// <summary>
/// The questions both builds answer: normal .NET (this folder's program) and the native DLL. One line each, everything
/// with one fixed clock, so the two lists must be the same letter for letter.
/// </summary>
public static class Questions
{
    private static readonly DateTime Now = new(2026, 3, 12, 14, 30, 0); // a Thursday afternoon

    public static async Task<List<string>> RunAsync(string root)
    {
        var lines = new List<string>();
        void Say(string what, Func<object?> answer)
        {
            string text;
            try { text = answer() switch { null => "(nothing)", IFormattable f => f.ToString(null, CultureInfo.CurrentCulture), var o => o.ToString()! }; }
            catch (Exception ex) { text = $"{ex.GetType().Name}: {ex.Message}"; }
            lines.Add($"{what} => {text.Replace("\r", "").Replace("\n", "\\n")}");
        }

        string[] typed =
        [
            "milk tomorrow", "milk today 9am", "call mum friday", "call mum next friday 17:45", "rent every month", "gym every day 7am",
            "report every weekday", "swim every tuesday", "tax in 3 days", "tax in 2 weeks", "tax in 5 hours", "tax in 45 minutes",
            "meet 25 dec", "meet dec 25", "meet 25/12", "meet 12/25", "meet 2027-01-05", "meet 31 feb", "lunch at noon", "lunch 12:30pm",
            "lunch 00:00", "lunch 24:00", "lunch 9", "lunch at 9", "tonight film", "next week plan", "next month plan", "weekend run",
            "Buy café beans 买 tomorrow", "买牛奶 明天", "nothing here", "", "   ", "friday", "every year 1 jan", "1 jan every year",
            "sunday 8pm", "monday", "tue", "wednesday night", "THU 3PM", "sat 3:05 am", "in 0 days", "in 999 days", "yesterday",
        ];
        foreach (var t in typed)
            Say($"typed '{t}'", () =>
            {
                var r = QuickAddParser.Parse(t, Now);
                return $"{r.Matched}|{r.Title}|{r.Due:O}|{r.HasTime}|{r.Repeat}";
            });

        int[] days = [-400, -40, -8, -2, -1, 0, 1, 2, 6, 7, 30, 200, 400];
        foreach (var d in days)
            foreach (var timed in new[] { false, true })
                foreach (var done in new[] { false, true })
                {
                    var due = timed ? Now.Date.AddDays(d).AddHours(9).AddMinutes(5) : Now.Date.AddDays(d);
                    Say($"due {d} {timed} {done}", () => $"{DueLabel.Format(due, timed, done, Now)}|{DueLabel.IsOverdue(due, timed, done, Now)}");
                }

        foreach (var rule in Enum.GetValues<RepeatRule>())
        {
            Say($"repeat name {rule}", () => RepeatRules.Label(rule));
            foreach (var from in new[] { new DateTime(2026, 1, 31), new DateTime(2028, 2, 29), new DateTime(2026, 3, 13), new DateTime(2026, 12, 31) })
                Say($"repeat {rule} after {from:yyyy-MM-dd}", () => $"{RepeatRules.Next(rule, from.Day, from, false, Now):yyyy-MM-dd}");
        }

        string[] texts = ["Pay the café bill", "CAFÉ CRÈME brûlée", "买牛奶和面包", "Straße İstanbul", "naïve résumé ﬁle", "Ａｂｃ ｗｉｄｅ", "aaaa", "e\u0301clair"];
        string[] queries = ["cafe", "café", "牛奶", "strasse", "istanbul", "resume file", "abc", "aa", "eclair", "é", "a b c d e f g h i"];
        foreach (var text in texts)
            foreach (var q in queries)
                Say($"search '{q}' in '{text}'", () => string.Join(",", TaskSearch.Matches(text, q).Select(m => $"{m.Start}+{m.Length}")));

        string[] names = ["zebra", "Apple", "apple", "Éclair", "eclair", "Zoë", "zoe2", "zoe10", "_x", "-y", "1st", "中文", "阿姨", "ß", "ss", "Ångström"];
        Say("sorted names", () => string.Join(" ", names.OrderBy(n => n, StringComparer.CurrentCultureIgnoreCase)));
        Say("sorted names, default", () => string.Join(" ", names.OrderBy(n => n)));
        Say("sorted names, ordinal", () => string.Join(" ", names.OrderBy(n => n, StringComparer.OrdinalIgnoreCase)));
        Say("same name", () => string.Equals("ÉCLAIR", "éclair", StringComparison.OrdinalIgnoreCase));

        for (int month = 1; month <= 12; month++)
        {
            var date = new DateTime(2026, month, month);
            Say($"month {month}", () => date.ToString("ddd d MMM yyyy | dddd MMMM", CultureInfo.InvariantCulture));
            Say($"month {month} here", () => date.ToString("ddd d MMM yyyy | dddd MMMM | d | D | t", CultureInfo.CurrentCulture));
        }
        Say("culture", () => $"{CultureInfo.CurrentCulture.Name}|{CultureInfo.CurrentUICulture.Name}");
        Say("number", () => 1234567.891);
        Say("opacity", () => $"{0.85:P0}|{0.85}|{12.5:N1}|{-3}");
        Say("backup time", () => $"{Now:yyyy-MM-dd HH:mm}");
        foreach (var minutes in new[] { 1, 59, 60, 90, 600 }) Say($"week minutes {minutes}", () => WeekText.Minutes(minutes));
        foreach (var choice in Enum.GetValues<SnoozeChoice>()) Say($"snooze {choice}", () => SnoozeRules.Label(SnoozeRules.Until(choice, Now), Now));
        foreach (var lead in AppSettings.ReminderLeadChoices) Say($"lead {lead}", () => ReminderText.LeadWords(lead));
        foreach (var time in new[] { "9:05", "09:05", "24:00", "9", "abc", "23:59", "-1:00" })
            Say($"time '{time}'", () => DueInput.TryParseTime(time, out var t) ? t.ToString() : "no");

        // The export of one database (the 1.1.0 test database, upgraded by each build for itself).
        var paths = new AppPaths(root);
        var db = new Database(paths);
        await db.InitializeAsync();
        var lists = await new SqliteTodoListRepository(db, new SystemClock()).GetAllAsync();
        var tasks = await new SqliteTaskRepository(db, new SystemClock()).GetAllAsync();
        var export = JsonTransfer.Export(lists, tasks, new DateTime(2026, 3, 12, 6, 30, 0, DateTimeKind.Utc));
        int n = 0;
        foreach (var line in export.Split('\n')) lines.Add($"export {++n} => {line.TrimEnd('\r')}");

        // The sentences a person can read when something is wrong.
        Say("error: no such file", () => File.ReadAllText(Path.Combine("Z:\\no", "where.txt")));
        Say("error: bad export", () => JsonTransfer.Parse("{", Now));
        Say("error: not an export", () => JsonTransfer.Parse("[1,2]", Now));
        Say("error: bad number", () => int.Parse("x"));
        Say("error: bad enum", () => Enum.Parse<Priority>("Huge"));
        Say("error: bad colour", () => Guid.Parse("nope"));
        var broken = Path.Combine(root, "broken.db");
        await File.WriteAllTextAsync(broken, new string('x', 4000), Encoding.ASCII);
        try { await BackupService.ValidateBackupAsync(broken); lines.Add("error: broken backup => accepted"); }
        catch (Exception ex) { lines.Add($"error: broken backup => {ex.GetType().Name}: {ex.Message.Replace("\n", "\\n")}"); }
        return lines;
    }
}
