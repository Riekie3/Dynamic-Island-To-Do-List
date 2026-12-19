using TaskIsland.Core.Services;

namespace TaskIsland.Core.Tests;

public class UpdateCheckTests
{
    [Theory]
    [InlineData("v1.3.0", 1, 3, 0)]
    [InlineData("v1.10.0", 1, 10, 0)]
    [InlineData("v0.0.1", 0, 0, 1)]
    [InlineData("v9999.9999.9999", 9999, 9999, 9999)]
    public void A_plain_tag_is_accepted(string tag, int a, int b, int c)
    {
        Assert.True(UpdateCheck.TryParseVersion(tag, out var v));
        Assert.Equal(new Version(a, b, c), v);
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("1.3.0")]
    [InlineData("v1.3")]
    [InlineData("v1.3.0-beta")]
    [InlineData("v1.3.0.1")]
    [InlineData("v1.3.0 ")]
    [InlineData(" v1.3.0")]
    [InlineData("v10000.0.0")]
    [InlineData("v-1.0.0")]
    [InlineData("v1.3.0\n")]
    [InlineData("https://evil.example/v1.3.0")]
    [InlineData("v1.3.0/../../x")]
    [InlineData("v١.٣.٠")]
    public void Anything_else_is_refused(string? tag) => Assert.False(UpdateCheck.TryParseVersion(tag, out _));

    [Fact]
    public void A_huge_tag_is_refused_quickly() => Assert.False(UpdateCheck.TryParseVersion("v1.3.0" + new string('0', 5_000_000), out _));

    [Theory]
    [InlineData("1.2.0", 1, 2, 0)]
    [InlineData("1.2.0+abc123", 1, 2, 0)]
    [InlineData("1.3.0-rc.1", 1, 3, 0)]
    public void The_running_version_is_read(string text, int a, int b, int c) => Assert.Equal(new Version(a, b, c), UpdateCheck.ParseCurrent(text));

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("banana")]
    public void An_unreadable_running_version_is_null(string? text) => Assert.Null(UpdateCheck.ParseCurrent(text));

    [Theory]
    [InlineData("1.3.0", "1.2.0", true)]
    [InlineData("1.2.0", "1.2.0", false)]
    [InlineData("1.1.0", "1.2.0", false)]
    [InlineData("1.10.0", "1.9.0", true)]
    [InlineData("1.9.0", "1.10.0", false)]
    [InlineData("2.0.0", "1.99.99", true)]
    public void Only_a_newer_version_is_offered(string found, string current, bool offered) =>
        Assert.Equal(offered, UpdateCheck.ShouldOffer(Version.Parse(current), Version.Parse(found), null));

    [Fact]
    public void The_skipped_version_is_not_offered_but_the_next_one_is()
    {
        var cur = new Version(1, 2, 0);
        Assert.False(UpdateCheck.ShouldOffer(cur, new Version(1, 3, 0), new Version(1, 3, 0)));
        Assert.True(UpdateCheck.ShouldOffer(cur, new Version(1, 3, 1), new Version(1, 3, 0)));
    }

    [Fact]
    public void The_page_is_built_from_the_version()
    {
        Assert.Equal("https://github.com/Riekie3/Dynamic-Island-To-Do-List/releases/tag/v1.3.0", UpdateCheck.PageFor(new Version(1, 3, 0)).AbsoluteUri);
        Assert.Equal("https://github.com/Riekie3/Dynamic-Island-To-Do-List/releases/tag/v1.10.2", UpdateCheck.PageFor(new Version(1, 10, 2)).AbsoluteUri);
    }

    [Fact]
    public void A_normal_reply_gives_version_and_notes()
    {
        var info = UpdateCheck.ParseReply("""{"tag_name":"v1.3.0","draft":false,"prerelease":false,"body":"New things\r\n- one\r\n- two","html_url":"https://evil.example"}""");
        Assert.NotNull(info);
        Assert.Equal(new Version(1, 3, 0), info!.Version);
        Assert.Equal("New things\n- one\n- two", info.Notes);
    }

    [Fact]
    public void A_missing_body_is_empty_notes()
    {
        var info = UpdateCheck.ParseReply("""{"tag_name":"v1.3.0"}""");
        Assert.Equal("", info!.Notes);
    }

    [Theory]
    [InlineData("""{"tag_name":"v1.3.0","draft":true}""")]
    [InlineData("""{"tag_name":"v1.3.0","prerelease":true}""")]
    [InlineData("""{"tag_name":"v1.3.0-beta"}""")]
    [InlineData("""{"tag_name":"1.3"}""")]
    [InlineData("""{"tag_name":"https://evil.example/x"}""")]
    [InlineData("""{"tag_name":5}""")]
    [InlineData("""{"name":"v1.3.0"}""")]
    [InlineData("""[1,2,3]""")]
    [InlineData("""{"tag_name":""")]
    [InlineData("not json")]
    [InlineData("")]
    [InlineData(null)]
    public void A_bad_reply_is_null_and_never_throws(string? json) => Assert.Null(UpdateCheck.ParseReply(json));

    [Fact]
    public void Five_megabytes_of_text_is_refused()
    {
        string big = """{"tag_name":"v1.3.0","body":"%""" + new string('x', 5_000_000) + "\"}";
        Assert.Null(UpdateCheck.ParseReply(big));
    }

    [Fact]
    public void Long_notes_are_cut_to_4000_characters()
    {
        string json = """{"tag_name":"v1.3.0","body":"%""" + new string('a', 100_000) + "\"}";
        var info = UpdateCheck.ParseReply(json);
        Assert.Equal(UpdateCheck.MaxNotes, info!.Notes.Length);
    }

    [Fact]
    public void Control_characters_in_the_notes_are_dropped()
    {
        var info = UpdateCheck.ParseReply("""{"tag_name":"v1.3.0","body":"a\u0000b\u001b[31mc"}""");
        Assert.Equal("ab[31mc", info!.Notes);
    }

    [Fact]
    public void Deeply_nested_json_does_not_throw() =>
        Assert.Null(UpdateCheck.ParseReply(new string('[', 100_000)));

    [Fact]
    public void Notes_DropInvisibleFormatCharacters_ButKeepTheJoiners()
    {
        // U+202E right-to-left override, U+2066 isolate, U+200B zero-width space; U+200D joins two emoji.
        var info = UpdateCheck.ParseReply(
            "{\"tag_name\":\"v9.0.0\",\"body\":\"a\\u202Eb\\u2066c\\u200Bd \\uD83D\\uDC69\\u200D\\uD83D\\uDCBB\"}");
        Assert.Equal("abcd \U0001F469\u200D\U0001F4BB", info!.Notes);
    }

    [Fact]
    public void Notes_AreNotCutInTheMiddleOfACharacter()
    {
        var body = new string('x', UpdateCheck.MaxNotes - 1) + "\\uD83D\\uDE00 tail";
        var info = UpdateCheck.ParseReply("{\"tag_name\":\"v9.0.0\",\"body\":\"" + body + "\"}");
        Assert.Equal(new string('x', UpdateCheck.MaxNotes - 1), info!.Notes);
    }
}
