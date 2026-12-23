using System;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using Blish_HUD.Modules.Managers;
using Gw2Rpc.BlishHud.Api;
using Gw2Rpc.BlishHud.Data;
using Gw2Rpc.BlishHud.Discord;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Live;
using Gw2Rpc.BlishHud.Localization;
using Gw2Rpc.BlishHud.Presence;

namespace Gw2Rpc.BlishHud;

/// <summary>Everything one update needs, captured on Blish HUD's main thread.</summary>
/// <param name="Game">Null in character selection and loading screens.</param>
/// <param name="SharesPosition">Whether the player opted in to the live map.</param>
/// <param name="SharesName">Whether they also opted in to showing their character name there.</param>
public sealed record UpdateRequest(GameSnapshot? Game, PresenceOptions Options, AnnouncerOptions Announcer, Localizer Text,
                                   bool SharesPosition, bool SharesName);

/// <summary>Brings Discord up to date with the game. Updates must not overlap.</summary>
public sealed class PresenceUpdater : IDisposable {

    private static readonly TimeSpan GoodbyeTimeout = TimeSpan.FromSeconds(2);

    private readonly CancellationTokenSource _cancellation = new();
    private readonly ActivityTimer           _timer        = new();
    private readonly DiscordPresenceClient   _discord      = new();
    private readonly MapService              _maps         = new();
    private readonly Registry                _registry;
    private readonly AccountService          _account;
    private readonly RaidAnnouncer           _announcer;
    private readonly LiveMapSharer           _liveMap;

    public PresenceUpdater(Registry registry, Gw2ApiManager api, HttpClient http) {
        _registry  = registry;
        _account   = new AccountService(api);
        _announcer = new RaidAnnouncer(http);
        _liveMap   = new LiveMapSharer(http);
    }

    public async Task UpdateAsync(UpdateRequest request) {
        try {
            var cancellation = _cancellation.Token;

            // First of all, so that nothing below can delay it.
            if (!request.SharesPosition) await _liveMap.StopAsync(DateTime.UtcNow, cancellation).ConfigureAwait(false);

            if (request.Game is not { } game) {
                _discord.Show(PresenceComposer.NotInGame(request.Text));
                return;
            }

            var map = await _maps.GetAsync(game.MapId, request.Text.ApiLocale, cancellation).ConfigureAwait(false);

            if (request.SharesPosition) await _liveMap.ShareAsync(game, map, request.SharesName, DateTime.UtcNow, cancellation).ConfigureAwait(false);

            var account   = await _account.GetAsync(game.CharacterName, cancellation).ConfigureAwait(false);
            var scene     = Scene.Describe(game, map, _registry, request.Options, request.Text);
            var startedAt = _timer.GetStart(game.CharacterName, game.MapId, scene.EncounterId, DateTime.UtcNow);

            _discord.Show(PresenceComposer.InGame(game, scene, account, startedAt, _registry, request.Options, request.Text));

            await _announcer.UpdateAsync(game, map, scene, _registry, request.Announcer, request.Text, cancellation).ConfigureAwait(false);
        } catch (OperationCanceledException) when (_cancellation.IsCancellationRequested) {
            // The module is being unloaded.
        }
    }

    /// <summary>Removes everything that others can see, because the game was closed.</summary>
    public async Task HideAsync() {
        _discord.Hide();
        await _liveMap.StopAsync(DateTime.UtcNow, _cancellation.Token).ConfigureAwait(false);
    }

    public void Dispose() {
        _cancellation.Cancel();
        LeaveLiveMap();
        _discord.Dispose();
        _account.Dispose();
        _maps.Dispose();
    }

    private void LeaveLiveMap() {
        if (!_liveMap.IsSharing) return;

        // Waits only briefly. If it fails, the server forgets the player after 90 seconds.
        using var timeout = new CancellationTokenSource(GoodbyeTimeout);
        try {
            Task.Run(() => _liveMap.StopAsync(DateTime.UtcNow, timeout.Token)).Wait(GoodbyeTimeout);
        } catch (AggregateException) {
            // Nothing more can be done while the module is being unloaded.
        }
    }

}
