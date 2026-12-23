using System;
using System.Collections.Generic;
using System.Linq;

namespace Gw2Rpc.BlishHud.Game;

public sealed record PointOfInterest(string Name, string ChatLink, Point Coordinates);

/// <summary>Links a map's own coordinate system to that of its continent.</summary>
/// <param name="ContinentNorthWest">North-west corner of the map in continent coordinates.</param>
/// <param name="MapNorthWest">The same corner in map coordinates (inches).</param>
public sealed record MapBounds(Point ContinentNorthWest, Point MapNorthWest);

public sealed record MapDetails(
    int                            Id,
    string                         Name,
    int?                           RegionId,
    MapBounds?                     Bounds,
    IReadOnlyList<PointOfInterest> PointsOfInterest) {

    private const int    FractalRegionId         = 26;
    private const int    WvwRegionId             = 7;
    private const double InchesPerMetre          = 39.3700787;
    private const double InchesPerContinentUnit  = 24;

    /// <summary>False if the details could not be loaded.</summary>
    public bool IsKnown   => Bounds is not null;
    public bool IsFractal => RegionId == FractalRegionId;
    public bool IsWvw     => RegionId == WvwRegionId;

    /// <summary>Stands in for a map while the Guild Wars 2 API is unavailable.</summary>
    public static MapDetails Unknown(int id) => new(id, "Tyria", null, null, Array.Empty<PointOfInterest>());

    public static Point ToMapCoordinates(Position position) =>
        new(position.East * InchesPerMetre, position.North * InchesPerMetre);

    /// <summary>Converts to continent coordinates, or returns null if the map's bounds are unknown.</summary>
    public Point? ToContinentCoordinates(Position position) {
        if (Bounds is null) return null;

        var inMap = ToMapCoordinates(position);

        // Map coordinates grow to the north, continent coordinates to the south.
        return new Point(Bounds.ContinentNorthWest.X + (inMap.X - Bounds.MapNorthWest.X) / InchesPerContinentUnit,
                         Bounds.ContinentNorthWest.Y + (Bounds.MapNorthWest.Y - inMap.Y) / InchesPerContinentUnit);
    }

    public PointOfInterest? FindClosestPointOfInterest(Position position) =>
        ToContinentCoordinates(position) is { } here
            ? PointsOfInterest.OrderBy(poi => poi.Coordinates.DistanceSquaredTo(here)).FirstOrDefault()
            : null;

}
