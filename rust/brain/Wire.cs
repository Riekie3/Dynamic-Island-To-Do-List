using System.Text.Json.Serialization;

namespace TaskIsland.Brain;

// What Rust draws: everything the panel, its rows and the pill show. Plain data, written by generated code (no
// reflection, which a native build does not allow). BINDINGS.md maps every XAML binding to a field here.

public sealed record PanelDto(string Ev, PillDto Pill, HeaderDto Header, List<ChipDto> Chips, string Filter, ScopeDto Scope,
    QuickAddDto QuickAdd, string? TypedDate, FooterDto Footer, EmptyDto? Empty, SearchDto Search, List<RowDto> Rows,
    BarsDto Bars, CardDto? Card);

public sealed record PillDto(string Text, double Fraction, bool AllDone, bool HasOverdue, string? TopTask, string TopTaskColor,
    string? Update);

public sealed record HeaderDto(int Outstanding, bool AllDone);

public sealed record ChipDto(long Id, string Name, string Color, int Count, bool Selected, bool IsAll, bool IsToday, bool BuiltIn,
    bool CanMoveLeft, bool CanMoveRight);

public sealed record ScopeDto(long ListId, bool CanReorder);

public sealed record QuickAddDto(string Text, string Priority, bool ShowList, long ListId, string ListName, string ListColor);

public sealed record FooterDto(string Text, double Fraction);

public sealed record EmptyDto(string Title, string Hint);

public sealed record SearchDto(bool On, string Text);

public sealed record RangeDto(int Start, int Length);

public sealed record StepDto(long Id, string Title, bool Done, List<RangeDto> Marks);

public sealed record RowDto(long Id, string Title, List<RangeDto> Marks, bool Done, string Priority, string ListName, string ListColor,
    bool ShowList, bool ShowMeta, string? Due, bool Overdue, string? Snooze, string? Repeat, string Heading, bool PlayEnter,
    bool HasSteps, string StepsLabel, string StepsName, bool Expanded, List<StepDto> Steps, EditDto? Edit);

public sealed record ChoiceDto(long Id, string Name, string Color, bool Selected);

public sealed record RepeatDto(string Label, bool Selected);

public sealed record DraftDto(long Id, string Title, bool Done);

public sealed record EditDto(string Title, string Notes, string? Date, string DateText, string Time, string Priority,
    List<ChoiceDto> Lists, List<RepeatDto> Repeats, List<DraftDto> Steps, string Error);

public sealed record UndoBarDto(string Text);

public sealed record NoticeBarDto(string Text, bool Error, string? Action);

public sealed record ReminderBarDto(string Text, bool CanDone, bool CanSnooze);

public sealed record FocusBarDto(long TaskId, string Title, long ListId, bool Paused, long EndsMs, double LeftSeconds, int PlannedMinutes,
    int Minutes, double Fraction, string Words);

public sealed record BarsDto(UndoBarDto? Undo, NoticeBarDto? Notice, ReminderBarDto? Reminder, FocusBarDto? Focus);

public sealed record SwatchDto(string Color, bool Selected);

public sealed record ListEditorDto(string Title, string Confirm, string Name, string Color, List<SwatchDto> Swatches, string Error);

public sealed record DeleteListDto(string Question, bool HasTasks, bool MoveTasks, bool DeleteTasks, string MoveText,
    string DeleteText, List<ChoiceDto> Targets);

public sealed record ConfirmDto(string Title, string Message, string Cancel, string Confirm, bool Danger);

public sealed record WeekBarDto(string Letter, int Count, double Height, bool Today, string Label);

public sealed record WeekDto(string Title, string Range, string Headline, bool Excited, string? Streak, string? Focus, string? Note,
    bool CanGoEarlier, bool CanGoLater, List<WeekBarDto> Bars);

/// <summary>At most one of the four is set.</summary>
public sealed record CardDto(ListEditorDto? ListEditor, DeleteListDto? DeleteList, ConfirmDto? Confirm, WeekDto? Week);

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower)]
[JsonSerializable(typeof(PanelDto))]
public sealed partial class Wire : JsonSerializerContext;
