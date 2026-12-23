using System;
using System.Collections.Generic;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Blish_HUD;
using Gw2Rpc.BlishHud.Game;
using Newtonsoft.Json;

namespace Gw2Rpc.BlishHud.Live;

/// <summary>
/// Shares the player's position on the live map of gw2rpc.info, if they turned that on.
/// <list type="bullet">
/// <item>Without that, this class makes no request at all.</item>
/// <item>Positions are only sent from open world maps and cities. If the list of these maps is
/// not available, nothing is sent.</item>
/// <item>The character name is only sent if the player turned that on as well.</item>
/// <item>Each call makes at most one request. So the settings are never outdated when a position is
/// sent, even if the request before it took long.</item>
/// <item>The position is rounded to about 30 metres. The id is random and new each time.</item>
/// </list>
/// Not safe for concurrent use.
/// </summary>
public sealed class LiveMapSharer {

    private const string PositionUrl = "https://gw2rpc.info/api/live/position";
    private const string LeaveUrl    = "https://gw2rpc.info/api/live/leave";
    private const string MapsUrl     = "https://gw2rpc.info/data/live-maps.json";

    public static readonly TimeSpan Interval = TimeSpan.FromSeconds(10);

    /// <summary>In continent coordinates. The same as on the server, which never gets to know more.</summary>
    private const double Grid = 48;

    /// <summary>After this time, the server has forgotten the player by itself.</summary>
    private static readonly TimeSpan ServerTimeout = TimeSpan.FromSeconds(90);
    private static readonly TimeSpan StopRetryDelay = TimeSpan.FromSeconds(3);

    private static readonly Logger Logger = Logger.GetLogger<LiveMapSharer>();

    private readonly HttpClient _http;

    private HashSet<int>? _allowedMaps;
    private string?       _id;
    private string?       _name;
    private DateTime      _lastShared;
    private DateTime      _nextShare;
    private DateTime      _nextStop;
    private DateTime      _nextMapsRequest;
    private bool          _hasFailed;

    public LiveMapSharer(HttpClient http) => _http = http;

    /// <summary>Whether the server may currently know a position.</summary>
    public bool IsSharing => _id is not null;

    /// <summary>Shares the position if it is time to. Only call this if the player opted in.</summary>
    /// <param name="map">Null until its details are known.</param>
    /// <param name="showsName">Whether they also chose to show their character name.</param>
    public async Task ShareAsync(GameSnapshot game, MapDetails? map, bool showsName, DateTime now, CancellationToken cancellation) {
        if (_allowedMaps is null && now >= _nextMapsRequest) {
            _nextMapsRequest = now + Interval;
            _allowedMaps     = await LoadAllowedMapsAsync(cancellation).ConfigureAwait(false);
            return;
        }

        if (_allowedMaps?.Contains(game.MapId) != true || map?.IsWvw == true) {
            // Checked every time and not only when it is time to share, so that nobody stays visible
            // after entering WvW, for example.
            await StopAsync(now, cancellation).ConfigureAwait(false);
            return;
        }

        if (map?.ToContinentCoordinates(game.Position) is not { } position) return;

        string? name = showsName ? game.CharacterName : null;

        if (IsSharing && name != _name) {
            // Start over with a new id. Otherwise a name would also reveal who the anonymous player
            // was before, or stay visible for a while after it was turned off.
            await StopAsync(now, cancellation).ConfigureAwait(false);
            _nextShare = now;
            return;
        }

        if (now < _nextShare) return;

        _nextShare  =   now + Interval;
        _id       ??= CreateId();
        _lastShared =   now;
        _name       =   name;

        var content = new Dictionary<string, object> {
            ["id"]             = _id,
            ["map"]            = game.MapId,
            ["x"]              = Math.Round(position.X / Grid) * Grid,
            ["y"]              = Math.Round(position.Y / Grid) * Grid,
            ["profession"]     = game.ProfessionId,
            ["specialization"] = game.SpecializationId,
            ["mount"]          = game.MountId,
            ["commander"]      = game.IsCommander
        };
        if (name is not null) content["name"] = name;

        await SendAsync(PositionUrl, content, cancellation).ConfigureAwait(false);
    }

    /// <summary>Removes the player from the map. Does nothing if they are not on it.</summary>
    public async Task StopAsync(DateTime now, CancellationToken cancellation) {
        if (_id is null || now < _nextStop) return;

        bool isGone = await SendAsync(LeaveUrl, new { id = _id }, cancellation).ConfigureAwait(false);

        // If the server could not be reached, try again until it has forgotten the player anyway.
        if (isGone || now - _lastShared >= ServerTimeout) _id = null;
        else _nextStop = now + StopRetryDelay;
    }

    private async Task<bool> SendAsync(string url, object content, CancellationToken cancellation) {
        try {
            using var request = new StringContent(JsonConvert.SerializeObject(content), Encoding.UTF8, "application/json");
            using var response = await _http.PostAsync(url, request, cancellation).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();

            _hasFailed = false;
            return true;
        } catch (Exception e) when (!cancellation.IsCancellationRequested) {
            if (!_hasFailed) Logger.Warn(e, "Could not reach the live map.");
            _hasFailed = true;
            return false;
        }
    }

    private async Task<HashSet<int>?> LoadAllowedMapsAsync(CancellationToken cancellation) {
        try {
            using var response = await _http.GetAsync(MapsUrl, cancellation).ConfigureAwait(false);
            response.EnsureSuccessStatusCode();

            string json = await response.Content.ReadAsStringAsync().ConfigureAwait(false);
            return new HashSet<int>(JsonConvert.DeserializeObject<Dictionary<int, object>>(json)!.Keys);
        } catch (Exception e) when (!cancellation.IsCancellationRequested) {
            if (!_hasFailed) Logger.Warn(e, "Could not load the maps of the live map.");
            _hasFailed = true;
            return null;
        }
    }

    private static string CreateId() {
        var       bytes  = new byte[16];
        using var random = RandomNumberGenerator.Create();
        random.GetBytes(bytes);
        return BitConverter.ToString(bytes).Replace("-", "").ToLowerInvariant();
    }

}
