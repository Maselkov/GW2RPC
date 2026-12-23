using System;
using Gw2Rpc.BlishHud.Data;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;
using Gw2Sharp.WebApi;

namespace Gw2Rpc.BlishHud.Tests;

internal static class TestData {

    private const double InchesPerMetre = 39.3700787;

    public static readonly Registry  Registry = Registry.Parse(EmbeddedResource.ReadText("registry.json"));
    public static readonly Localizer English  = Localizer.For(PresenceLanguage.English, Locale.English);

    // The real bounds of these maps, from /v2/maps.
    public static readonly MapDetails Queensdale = new(15, "Queensdale", 4,
        new MapBounds(new Point(42624, 28032), new Point(-43008, 30720)),
        new[] {
            new PointOfInterest("Shire of Beetletun", "[&BPoAAAA=]", new Point(44000, 29000)),
            new PointOfInterest("Claypool", "[&BPgAAAA=]", new Point(43000, 28100))
        });

    public static readonly MapDetails SpiritVale = new(1062, "Spirit Vale", 10,
        new MapBounds(new Point(36224, 27396), new Point(-15360, 39936)), Array.Empty<PointOfInterest>());

    public static GameSnapshot Player(int map = 15, Position position = default, int race = 2, int profession = 1, int specialization = 27,
                                      int mount = 0, bool commander = false, bool combat = false) =>
        new("Logan Thackeray", map, race, profession, specialization, mount, commander, combat, position);

    /// <summary>The Mumble position at a point given in continent coordinates.</summary>
    public static Position AtContinent(MapDetails map, double x, double y, double height = 0) => new(
        ((x - map.Bounds!.ContinentNorthWest.X) * 24 + map.Bounds.MapNorthWest.X) / InchesPerMetre,
        (map.Bounds.MapNorthWest.Y - (y - map.Bounds.ContinentNorthWest.Y) * 24) / InchesPerMetre,
        height);

    /// <summary>The Mumble position at a point given in inches.</summary>
    public static Position AtInches(double x, double y, double height = 0) => new(x / InchesPerMetre, y / InchesPerMetre, height);

}
