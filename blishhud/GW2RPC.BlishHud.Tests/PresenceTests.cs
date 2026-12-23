using System;
using System.Linq;
using System.Text;
using Gw2Rpc.BlishHud.Discord;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;
using Gw2Rpc.BlishHud.Presence;
using Gw2Sharp.WebApi;
using Xunit;
using static Gw2Rpc.BlishHud.Tests.TestData;

namespace Gw2Rpc.BlishHud.Tests;

public class PresenceTests {

    private static readonly DateTime        Now     = new(2026, 1, 1, 12, 0, 0, DateTimeKind.Utc);
    private static readonly AccountDetails  Account = new("SER", "EU");

    private static PresenceContent Compose(GameSnapshot game, PresenceOptions? options = null, Localizer? text = null) {
        options ??= new PresenceOptions();
        text    ??= English;
        return PresenceComposer.InGame(game, Scene.Describe(game, Queensdale, Registry, options, text), Account, Now, Registry, options, text);
    }

    [Fact]
    public void ShowsCharacter() {
        var content = Compose(Player());

        Assert.Equal("Logan Thackeray [SER]", content.Details);
        Assert.Equal("prof_dragonhunter", content.SmallImage);
        Assert.Equal("Human Dragonhunter [SER]", content.SmallText);
        Assert.EndsWith(" [EU]", content.LargeText);
    }

    [Fact]
    public void CoreBuildShowsProfession() => Assert.Equal("prof_guardian", Compose(Player(specialization: 0)).SmallImage);

    [Fact]
    public void CommanderInCombat() {
        var content = Compose(Player(commander: true, combat: true));

        Assert.Equal("Commander: Logan Thackeray [SER] ⚔️", content.Details);
        Assert.Equal("commander_tag", content.SmallImage);
    }

    [Fact]
    public void GuildAndCommanderTagCanBeHidden() {
        var content = Compose(Player(commander: true), new PresenceOptions(ShowGuildTag: false, ShowCommanderTag: false));

        Assert.Equal("Logan Thackeray", content.Details);
        Assert.Equal("prof_dragonhunter", content.SmallImage);
        Assert.Equal("Human Dragonhunter", content.SmallText);
    }

    [Fact]
    public void JadeBotHasItsOwnIcon() => Assert.Equal("jade_bot", Compose(Player(race: 5, profession: 10, specialization: 0)).SmallImage);

    [Fact]
    public void UnknownSpecializationUsesTheLogo() =>
        Assert.Equal("gw2rpclogo", Compose(Player(profession: 99, specialization: 999)).SmallImage);

    [Theory]
    [InlineData(PresenceLanguage.English)]
    [InlineData(PresenceLanguage.German)]
    [InlineData(PresenceLanguage.Spanish)]
    [InlineData(PresenceLanguage.French)]
    [InlineData(PresenceLanguage.Portuguese)]
    public void ButtonsFitInEveryLanguage(PresenceLanguage language) {
        var content = Compose(Player(), text: Localizer.For(language, Locale.English));
        var buttons = RichPresenceMapper.ToRichPresence(content).Buttons;

        Assert.Equal(2, buttons.Length);
        Assert.Contains("[&B", buttons[0].Label);
        Assert.Contains("chat_code=%5B%26BP", buttons[0].Url);
    }

    [Fact]
    public void ButtonCanBeHidden() {
        var content = Compose(Player(), new PresenceOptions(ShowPointOfInterestButton: false));

        Assert.Null(content.Button);
        Assert.Contains(" near ", content.LargeText);
    }

    [Fact]
    public void NotInGameHasNoTimer() {
        var presence = RichPresenceMapper.ToRichPresence(PresenceComposer.NotInGame(English));

        Assert.Null(presence.Timestamps);
        Assert.Null(presence.Details);
        Assert.Equal("in character selection / loading screen", presence.State);
    }

    [Theory]
    [InlineData("ä")]
    [InlineData("⚔️")]
    [InlineData("😀")]
    [InlineData("x")]
    public void LongTextsAreShortenedByBytes(string character) {
        string fitted = RichPresenceMapper.Fit(string.Concat(Enumerable.Repeat(character, 200)))!;

        Assert.InRange(Encoding.UTF8.GetByteCount(fitted), 120, 128);
        Assert.EndsWith("...", fitted);
        Assert.Equal(fitted, Encoding.UTF8.GetString(Encoding.UTF8.GetBytes(fitted))); // no character was split
    }

    [Fact]
    public void EqualContentIsNotSentTwice() => Assert.Equal(Compose(Player()), Compose(Player()));

    [Fact]
    public void TimerFollowsMapAndEncounter() {
        var timer = new ActivityTimer();
        DateTime At(int minute) => Now.AddMinutes(minute);

        Assert.Equal(At(0), timer.GetStart("A", 1, null, At(0)));
        Assert.Equal(At(0), timer.GetStart("A", 1, null, At(1)));
        Assert.Equal(At(2), timer.GetStart("A", 1, "boss", At(2)));
        Assert.Equal(At(2), timer.GetStart("A", 1, "boss", At(3)));
        Assert.Equal(At(0), timer.GetStart("A", 1, null, At(4)));
        Assert.Equal(At(5), timer.GetStart("A", 1, "boss", At(5))); // a new attempt
        Assert.Equal(At(6), timer.GetStart("A", 2, null, At(6)));
        Assert.Equal(At(7), timer.GetStart("B", 2, null, At(7)));
    }

    [Fact]
    public void RateLimiterAllowsFivePerWindow() {
        var limiter = new RateLimiter(5, TimeSpan.FromSeconds(20));

        for (int i = 0; i < 5; i++) Assert.True(limiter.TryAcquire(Now.AddSeconds(i)));
        Assert.False(limiter.TryAcquire(Now.AddSeconds(19)));
        Assert.True(limiter.TryAcquire(Now.AddSeconds(20)));
        Assert.False(limiter.TryAcquire(Now.AddSeconds(20)));
    }

    [Theory]
    [InlineData(1001, "NA")]
    [InlineData(2206, "EU")]
    [InlineData(0, null)]
    public void RegionComesFromTheWorldId(int world, string? region) => Assert.Equal(region, AccountDetails.RegionOfWorld(world));

}
