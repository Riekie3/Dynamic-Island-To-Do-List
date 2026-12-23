using System.Text.Json.Serialization;

namespace TaskIsland.Brain;

// What Rust draws. Plain data, written by generated code (no reflection, which a native build does not allow).
public sealed record RowDto(long Id, string Title, string Due, bool Done, bool Overdue, string Priority);
public sealed record PanelDto(string Ev, string Pill, string Footer, string Notice, List<RowDto> Rows);

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower)]
[JsonSerializable(typeof(PanelDto))]
public sealed partial class Wire : JsonSerializerContext;
