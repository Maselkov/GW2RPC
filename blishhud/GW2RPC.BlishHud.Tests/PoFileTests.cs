using Gw2Rpc.BlishHud.Localization;
using Gw2Sharp.WebApi;
using Xunit;

namespace Gw2Rpc.BlishHud.Tests;

public class PoFileTests {

    [Fact]
    public void ParsesMultilineAndEscapedTexts() {
        var result = PoFile.Parse("msgid \"\"\nmsgstr \"\"\n\"Header: x\\n\"\n\n#: a.py:1\nmsgid \"in \"\nmsgstr \"dans \"\n\n"
                                + "msgid \"\"\n\"long \"\n\"text\"\nmsgstr \"\"\n\"a \\\"b\\\"\\n\"\n\"c\"\n\nmsgid \"empty\"\nmsgstr \"\"\n");

        Assert.Equal(2, result.Count);
        Assert.Equal("dans ", result["in "]);
        Assert.Equal("a \"b\"\nc", result["long text"]);
    }

    [Theory]
    [InlineData(Locale.German,  "Wächter")]
    [InlineData(Locale.Korean,  "Guardian")]
    [InlineData(Locale.English, "Guardian")]
    public void FollowsBlishHudLanguage(Locale locale, string expected) =>
        Assert.Equal(expected, Localizer.For(PresenceLanguage.SameAsBlishHud, locale)["Guardian"]);

}
