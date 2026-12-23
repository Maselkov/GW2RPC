using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using Blish_HUD;
using Gw2Rpc.BlishHud.Game;
using Gw2Sharp;
using Gw2Sharp.WebApi;
using Gw2Sharp.WebApi.Exceptions;
using Gw2Sharp.WebApi.V2.Models;

namespace Gw2Rpc.BlishHud.Api;

/// <summary>
/// Provides maps and their points of interest from the public API. It uses its own client
/// because the presence language can differ from Blish HUD's. Only <see cref="GetKnown"/> can
/// be used at the same time as the other methods.
/// </summary>
public sealed class MapService : IDisposable {

    private static readonly Logger   Logger     = Logger.GetLogger<MapService>();
    private static readonly TimeSpan RetryDelay = TimeSpan.FromSeconds(30);

    private readonly Dictionary<Locale, Gw2Client>                                                 _clients = new();
    private readonly ConcurrentDictionary<(Locale, int), (MapDetails Details, DateTime ExpiresAt)> _cache   = new();

    /// <summary>The map, if it was loaded before. Makes no request.</summary>
    public MapDetails? GetKnown(int mapId, Locale locale) => _cache.TryGetValue((locale, mapId), out var cached) ? cached.Details : null;

    public async Task<MapDetails> GetAsync(int mapId, Locale locale, CancellationToken cancellation) {
        if (_cache.TryGetValue((locale, mapId), out var cached) && DateTime.UtcNow < cached.ExpiresAt) return cached.Details;

        (MapDetails, DateTime) entry;

        try {
            var (details, isComplete) = await FetchAsync(mapId, locale, cancellation).ConfigureAwait(false);
            entry = (details, isComplete ? DateTime.MaxValue : DateTime.UtcNow + RetryDelay);
        } catch (Exception e) when (!cancellation.IsCancellationRequested) {
            Logger.Warn(e, "Could not load map {mapId}.", mapId);
            entry = (MapDetails.Unknown(mapId), DateTime.UtcNow + RetryDelay);
        }

        _cache[(locale, mapId)] = entry;
        return entry.Item1;
    }

    internal async Task<(MapDetails Details, bool IsComplete)> FetchAsync(int mapId, Locale locale, CancellationToken cancellation) {
        if (!_clients.TryGetValue(locale, out var client)) {
            _clients[locale] = client = new Gw2Client(new Connection(locale));
        }

        var api = client.WebApi.V2;
        var map = await api.Maps.GetAsync(mapId, cancellation).ConfigureAwait(false);

        var bounds = new MapBounds(new Point(map.ContinentRect.TopLeft.X, map.ContinentRect.TopLeft.Y),
                                   new Point(map.MapRect.TopLeft.X,       map.MapRect.TopLeft.Y));

        var details = new MapDetails(map.Id, map.Name, map.RegionId, bounds, Array.Empty<PointOfInterest>());

        try {
            var onContinent = await api.Continents[map.ContinentId].Floors[map.DefaultFloor].Regions[map.RegionId].Maps
                                       .GetAsync(map.Id, cancellation).ConfigureAwait(false);

            return (details with { PointsOfInterest = ToPointsOfInterest(onContinent) }, true);
        } catch (Exception e) when (e is NotFoundException or BadRequestException) {
            // Many instances are not part of a continent. The API answers 404 for most of them, but 400
            // for some, such as Mistlock Sanctuary, whose region is not on the floor that it lists.
            return (details, true);
        } catch (Exception e) when (!cancellation.IsCancellationRequested) {
            Logger.Warn(e, "Could not load the points of interest of map {mapId}.", mapId);
            return (details, false);
        }
    }

    private static List<PointOfInterest> ToPointsOfInterest(ContinentFloorRegionMap map) =>
        map.PointsOfInterest.Values
           .Where(poi => !string.IsNullOrEmpty(poi.Name))
           .Select(poi => new PointOfInterest(poi.Name!, poi.ChatLink, new Point(poi.Coord.X, poi.Coord.Y)))
           .ToList();

    public void Dispose() {
        foreach (var client in _clients.Values) client.Dispose();
        _clients.Clear();
    }

}
