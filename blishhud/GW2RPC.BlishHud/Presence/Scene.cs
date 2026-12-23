using System;
using System.Collections.Generic;
using System.Linq;
using Gw2Rpc.BlishHud.Data;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;

namespace Gw2Rpc.BlishHud.Presence;

/// <summary>Where the player is and what they are doing there.</summary>
/// <param name="EncounterId">Identifies the current boss or event, if there is one.</param>
public sealed record Scene(
    string           State,
    string           Image,
    string           ImageText,
    string?          EncounterId            = null,
    PointOfInterest? ClosestPointOfInterest = null) {

    private const string FractalsName  = "Fractals of the Mists";
    private const string FractalsImage = "fotm";

    private static readonly HashSet<string> LowercaseWords = new() { "of", "the", "in" };

    public static Scene Describe(GameSnapshot game, MapDetails map, Registry registry, PresenceOptions options, Localizer text) {
        if (registry.GetFractal(map.Id) is { } fractal) return DescribeFractal(game, fractal, text);
        if (map.IsFractal) return new Scene(text["in "] + text[FractalsName], FractalsImage, text[FractalsName]);
        if (registry.IsRaid(map.Id)) return DescribeRaid(game, map, registry, options, text);

        var scene = DescribeMap(game, map, registry, options, text);

        bool mayShowPoi = options.ShowPointOfInterest && (options.ShowPointOfInterestInWvw || !map.IsWvw);

        return mayShowPoi && map.FindClosestPointOfInterest(game.Position) is { } poi
                   ? scene with { ImageText = scene.ImageText + text[" near "] + poi.Name, ClosestPointOfInterest = poi }
                   : scene;
    }

    private static Scene DescribeFractal(GameSnapshot game, Fractal fractal, Localizer text) {
        string fractalName = text[fractal.Name];

        return fractal.FindBoss(game.Position) is { } boss
                   ? new Scene($"{text["fighting "]}{text[boss.Name]} {text["in "]}{fractalName}", boss.Image, text[FractalsName], boss.Name)
                   : new Scene($"{text["in "]}{text["fractal"]}: {fractalName}", FractalsImage, text[FractalsName]);
    }

    private static Scene DescribeRaid(GameSnapshot game, MapDetails map, Registry registry, PresenceOptions options, Localizer text) {
        // Where areas overlap, the registry lists the more specific one last.
        var encounter = map.ToContinentCoordinates(game.Position) is { } here
                            ? registry.GetRaidEncounters(map.Id).LastOrDefault(e => e.Contains(here, game.Position.Height))
                            : null;

        if (encounter is null) return DescribeMap(game, map, registry, options, text);

        string name = text[ToReadableName(encounter.Id)];

        return new Scene(text[encounter.IsBoss ? "fighting " : "completing "] + name,
                         encounter.Id,
                         $"{name} - {map.Name}",
                         encounter.Id);
    }

    private static Scene DescribeMap(GameSnapshot game, MapDetails map, Registry registry, PresenceOptions options, Localizer text) {
        string state = text["in "] + map.Name;

        if (options.ShowMount && registry.GetMount(game.MountId) is { } mount) {
            state = $"{text["on"]} {text[mount]} {state}";
        }

        return new Scene(state, registry.GetMapImage(map.Id, map.RegionId), map.Name);
    }

    private static string ToReadableName(string id) =>
        string.Join(" ", id.Split(new[] { '_' }, StringSplitOptions.RemoveEmptyEntries)
                           .Select(word => LowercaseWords.Contains(word) ? word : char.ToUpperInvariant(word[0]) + word.Substring(1)));

}
