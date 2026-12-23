using System;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;
using Gw2Rpc.BlishHud.Presence;
using Gw2Sharp.WebApi;
using Xunit;
using static Gw2Rpc.BlishHud.Tests.TestData;

namespace Gw2Rpc.BlishHud.Tests;

public class SceneTests {

    private static readonly PresenceOptions Defaults = new();

    private static Scene Describe(GameSnapshot game, MapDetails map, PresenceOptions? options = null, Localizer? text = null) =>
        Scene.Describe(game, map, Registry, options ?? Defaults, text ?? English);

    private static MapDetails FractalMap(int id) => MapDetails.Unknown(id) with { RegionId = 26 };

    [Fact]
    public void OpenWorldShowsClosestPointOfInterest() {
        var scene = Describe(Player(position: AtContinent(Queensdale, 43100, 28200)), Queensdale);

        Assert.Equal("in Queensdale", scene.State);
        Assert.Equal("15", scene.Image);
        Assert.Equal("Queensdale near Claypool", scene.ImageText);
        Assert.Equal("[&BPgAAAA=]", scene.ClosestPointOfInterest?.ChatLink);
    }

    [Fact]
    public void PointOfInterestCanBeHidden() {
        var scene = Describe(Player(), Queensdale, Defaults with { ShowPointOfInterest = false });

        Assert.Null(scene.ClosestPointOfInterest);
        Assert.Equal("Queensdale", scene.ImageText);
    }

    [Fact]
    public void PointOfInterestCanBeHiddenInWvwOnly() {
        var options = Defaults with { ShowPointOfInterestInWvw = false };

        Assert.Null(Describe(Player(), Queensdale with { RegionId = 7 }, options).ClosestPointOfInterest);
        Assert.NotNull(Describe(Player(), Queensdale, options).ClosestPointOfInterest);
    }

    [Fact]
    public void MountIsShownUnlessHidden() {
        Assert.Equal("on raptor in Queensdale", Describe(Player(mount: 5), Queensdale).State);
        Assert.Equal("in Queensdale", Describe(Player(mount: 5), Queensdale, Defaults with { ShowMount = false }).State);
    }

    [Theory]
    [InlineData(36664, 29917, 0, "fighting Vale Guardian", "vale_guardian")]
    [InlineData(36932, 29245, 0, "fighting Gorseval", "gorseval")]
    [InlineData(36545, 29257, 90, "completing Spirit Woods", "spirit_woods")]
    public void RaidEncounterIsFound(double x, double y, double height, string state, string image) {
        var scene = Describe(Player(1062, AtContinent(SpiritVale, x, y, height)), SpiritVale);

        Assert.Equal(state, scene.State);
        Assert.Equal(image, scene.Image);
        Assert.Equal(image, scene.EncounterId);
    }

    [Theory]
    [InlineData(36400, 29150, 100)] // above the height limit of the event
    [InlineData(36230, 27400, 0)]   // far from everything
    public void RaidWithoutEncounterShowsTheMap(double x, double y, double height) {
        var scene = Describe(Player(1062, AtContinent(SpiritVale, x, y, height)), SpiritVale);

        Assert.Equal("in Spirit Vale", scene.State);
        Assert.Null(scene.EncounterId);
    }

    [Theory]
    [InlineData(948, -3447, -4795, 0, "fighting Elemental Source in Snowblind", "elemental_source")]
    [InlineData(947, -30047, -27511, 830, "fighting Old Tom in Uncategorized", "old_tom")]
    [InlineData(947, -30047, -27511, 855, "fighting Raving Asura in Uncategorized", "raving_asura")]
    [InlineData(947, -30047, -27511, 700, "in fractal: Uncategorized", "fotm")]
    [InlineData(872, 0, 0, 0, "in fractal: Mistlock Observatory", "fotm")]
    public void FractalBossIsFound(int map, double x, double y, double height, string state, string image) {
        var scene = Describe(Player(map, AtInches(x, y, height)), FractalMap(map));

        Assert.Equal(state, scene.State);
        Assert.Equal(image, scene.Image);
        Assert.Equal("Fractals of the Mists", scene.ImageText);
    }

    [Fact]
    public void UnlistedFractalIsStillAFractal() =>
        Assert.Equal("in Fractals of the Mists", Describe(Player(99999), FractalMap(99999)).State);

    [Fact]
    public void UnknownMapDoesNotFail() {
        Assert.Equal("in Tyria", Describe(Player(1062), MapDetails.Unknown(1062)).State);
        Assert.Equal("in Tyria", Describe(Player(15), MapDetails.Unknown(15)).State);
    }

    [Fact]
    public void TextsAreTranslated() {
        var german = Localizer.For(PresenceLanguage.German, Locale.English);

        Assert.Equal("bekämpft Talwächter",
                     Describe(Player(1062, AtContinent(SpiritVale, 36664, 29917)), SpiritVale, text: german).State);
    }

    [Fact]
    public void EveryRegistryEncounterIsFoundAtItsCenter() {
        foreach (int id in new[] { 947, 948, 949, 950 }) {
            foreach (var boss in Registry.GetFractal(id)!.Bosses) {
                double height = boss.Coord.Length > 2 ? boss.Coord[2] : 0;
                Assert.True(boss.Contains(AtInches(boss.Coord[0], boss.Coord[1], height)), boss.Name);
            }
        }

        Assert.NotEmpty(Registry.GetRaidEncounters(1062));
    }

}
