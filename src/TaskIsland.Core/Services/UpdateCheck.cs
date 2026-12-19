using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace TaskIsland.Core.Services;

/// <summary>A newer version found on GitHub: its number and the release text as plain text (at most 4,000 characters).</summary>
public sealed record UpdateInfo(Version Version, string Notes);

/// <summary>
/// The pure part of the update check (docs/V1.2-BUILD.md, G1): version numbers, the reply of GitHub, the page address.
/// Nothing here touches the network. Nothing from a reply is ever used as an address: the page is built from the version.
/// </summary>
public static partial class UpdateCheck
{
    public const string ReleasesPage = "https://github.com/Riekie3/Dynamic-Island-To-Do-List/releases/tag/";
    public const int MaxNotes = 4000;

    [GeneratedRegex(@"\Av([0-9]{1,4})\.([0-9]{1,4})\.([0-9]{1,4})\z")]
    private static partial Regex TagPattern();

    /// <summary>Accepts exactly "v1.3.0" (digits only, three parts). Anything else (1.3, v1.3.0-beta, a web address) is refused.</summary>
    public static bool TryParseVersion(string? tag, out Version version)
    {
        version = new Version(0, 0, 0);
        if (tag is null || tag.Length > 20) return false;
        var m = TagPattern().Match(tag);
        if (!m.Success) return false;
        version = new Version(int.Parse(m.Groups[1].Value), int.Parse(m.Groups[2].Value), int.Parse(m.Groups[3].Value));
        return true;
    }

    /// <summary>The version of a running build ("1.2.0" or "1.2.0+abc") as a 3-part Version, or null when it cannot be read.</summary>
    public static Version? ParseCurrent(string? informational)
    {
        if (string.IsNullOrWhiteSpace(informational)) return null;
        var core = informational.Split('+', '-')[0];
        return TryParseVersion("v" + core, out var v) ? v : null;
    }

    /// <summary>The reply of /releases/latest. Null for a draft, a pre-release, a bad tag or broken JSON. Never throws.</summary>
    public static UpdateInfo? ParseReply(string? json)
    {
        if (string.IsNullOrWhiteSpace(json) || json.Length > 2_000_000) return null;
        try
        {
            using var doc = JsonDocument.Parse(json, new JsonDocumentOptions { MaxDepth = 16 });
            var root = doc.RootElement;
            if (root.ValueKind != JsonValueKind.Object) return null;
            if (Flag(root, "draft") || Flag(root, "prerelease")) return null;
            if (!root.TryGetProperty("tag_name", out var tagEl) || tagEl.ValueKind != JsonValueKind.String) return null;
            if (!TryParseVersion(tagEl.GetString(), out var v)) return null;
            string notes = root.TryGetProperty("body", out var b) && b.ValueKind == JsonValueKind.String ? b.GetString() ?? "" : "";
            return new UpdateInfo(v, Plain(notes));
        }
        catch (Exception ex) when (ex is JsonException or InvalidOperationException or ArgumentException)
        {
            return null;
        }
    }

    /// <summary>The release page of a version, built here and nowhere else.</summary>
    public static Uri PageFor(Version v) => new($"{ReleasesPage}v{v.Major}.{v.Minor}.{Math.Max(0, v.Build)}");

    /// <summary>True when <paramref name="found"/> is newer than the running version and not the one the owner skipped.</summary>
    public static bool ShouldOffer(Version current, Version found, Version? skipped) =>
        found > current && (skipped is null || found != skipped);

    private static bool Flag(JsonElement root, string name) =>
        root.TryGetProperty(name, out var e) && e.ValueKind == JsonValueKind.True;

    /// <summary>
    /// Plain text, cut to 4,000 characters without splitting a character. Control characters (except line breaks and tabs)
    /// and invisible format characters such as the text-direction marks are removed; the two zero-width joiners stay,
    /// because emoji and some languages need them.
    /// </summary>
    private static string Plain(string s)
    {
        var sb = new StringBuilder(Math.Min(s.Length, MaxNotes));
        foreach (var r in s.Replace("\r\n", "\n").EnumerateRunes())
        {
            if (r.Value is not ('\n' or '\t' or 0x200C or 0x200D)
                && Rune.GetUnicodeCategory(r) is UnicodeCategory.Control or UnicodeCategory.Format) continue;
            if (sb.Length + r.Utf16SequenceLength > MaxNotes) break;
            sb.Append(r.ToString());
        }
        return sb.ToString().Trim();
    }
}
