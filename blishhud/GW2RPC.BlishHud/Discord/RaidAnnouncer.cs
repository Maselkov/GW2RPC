using System;
using System.Net.Http;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using Blish_HUD;
using Gw2Rpc.BlishHud.Data;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;
using Gw2Rpc.BlishHud.Presence;
using Newtonsoft.Json;

namespace Gw2Rpc.BlishHud.Discord;

/// <summary>Posts to Discord webhooks once each time the player tags up.</summary>
public sealed class RaidAnnouncer {

    private const string Website      = "https://gw2rpc.info";
    private const string ImageBase    = Website + "/static/img/";
    private const int    EmbedColor   = 12660011;

    private static readonly Logger Logger = Logger.GetLogger<RaidAnnouncer>();

    private readonly HttpClient _http;
    private          bool       _hasAnnounced;

    public RaidAnnouncer(HttpClient http) => _http = http;

    public async Task UpdateAsync(GameSnapshot game, MapDetails map, Scene scene, Registry registry,
                                  AnnouncerOptions options, Localizer text, CancellationToken cancellation) {
        if (!game.IsCommander) {
            _hasAnnounced = false;
            return;
        }

        // Without the map's details, this could be WvW. They are loaded again later.
        if (!map.IsKnown) return;

        if (_hasAnnounced || !options.Enabled || options.Webhooks.Count == 0 || (map.IsWvw && !options.EnabledInWvw)) return;

        _hasAnnounced = true;

        string payload = CreatePayload(game, scene, registry, text, DateTime.UtcNow);

        for (int i = 0; i < options.Webhooks.Count; i++) {
            try {
                using var content  = new StringContent(payload, Encoding.UTF8, "application/json");
                using var response = await _http.PostAsync(options.Webhooks[i], content, cancellation).ConfigureAwait(false);
                response.EnsureSuccessStatusCode();
            } catch (Exception e) when (!cancellation.IsCancellationRequested) {
                // The URL is a secret, so only its position is logged.
                Logger.Warn(e, "Could not announce the raid to webhook {number}.", i + 1);
            }
        }
    }

    private static string CreatePayload(GameSnapshot game, Scene scene, Registry registry, Localizer text, DateTime now) {
        string? specialization = registry.GetSpecialization(game.SpecializationId, game.ProfessionId);
        string  icon           = specialization is null
                                     ? "logo.png"
                                     : $"professions/prof_{specialization.Replace(" ", "").ToLowerInvariant()}.png";

        var join   = new { name = text["Copy and paste the following to join"], value = $"`/sqjoin {game.CharacterName}`" };
        var poi    = scene.ClosestPointOfInterest;
        var fields = poi is null
                         ? new[] { join }
                         : new[] { join, new { name = text["Closest PoI"], value = $"*{poi.Name}: `{poi.ChatLink}`*" } };

        return JsonConvert.SerializeObject(new {
            username   = "GW2RPC",
            avatar_url = ImageBase + "logo.png",
            embeds = new[] {
                new {
                    author    = new { name = text["GW2RPC Raid Announcer"], icon_url = ImageBase + icon, url = Website },
                    thumbnail = new { url = ImageBase + "professions/commander_tag.png" },
                    footer    = new { text = "by GW2RPC " + Website, icon_url = ImageBase + "logo.png" },
                    title     = $"{game.CharacterName} {text["tagged up"]} {scene.State}",
                    url       = poi is null ? Website : CopyPasteLink.For(poi, game.CharacterName),
                    color     = EmbedColor,
                    timestamp = now.ToString("yyyy-MM-ddTHH:mm:ss.fffZ", System.Globalization.CultureInfo.InvariantCulture),
                    fields
                }
            }
        });
    }

}
