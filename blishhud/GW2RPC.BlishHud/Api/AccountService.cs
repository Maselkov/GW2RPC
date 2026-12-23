using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using Blish_HUD;
using Blish_HUD.Modules.Managers;
using Gw2Rpc.BlishHud.Game;
using Gw2Sharp.WebApi.V2.Models;

namespace Gw2Rpc.BlishHud.Api;

/// <summary>Provides the guild tag and region, using the API key managed by Blish HUD.</summary>
public sealed class AccountService : IDisposable {

    private static readonly Logger   Logger          = Logger.GetLogger<AccountService>();
    private static readonly TimeSpan RefreshInterval = TimeSpan.FromMinutes(20);
    private static readonly TimeSpan RetryDelay      = TimeSpan.FromMinutes(1);

    private readonly Gw2ApiManager _api;

    private string?        _character;
    private AccountDetails _details = AccountDetails.None;
    private DateTime       _refreshAt;
    private volatile bool  _isTokenNew;

    public AccountService(Gw2ApiManager api) {
        _api                 =  api;
        _api.SubtokenUpdated += OnSubtokenUpdated;
    }

    public async Task<AccountDetails> GetAsync(string character, CancellationToken cancellation) {
        if (_character == character && !_isTokenNew && DateTime.UtcNow < _refreshAt) return _details;

        // Never show one character's guild on another.
        if (_character != character) _details = AccountDetails.None;

        _character  = character;
        _isTokenNew = false;

        try {
            _details   = await FetchAsync(character, cancellation).ConfigureAwait(false);
            _refreshAt = DateTime.UtcNow + RefreshInterval;
        } catch (Exception e) when (!cancellation.IsCancellationRequested) {
            Logger.Warn(e, "Could not load account details.");
            _refreshAt = DateTime.UtcNow + RetryDelay;
        }

        return _details;
    }

    private async Task<AccountDetails> FetchAsync(string character, CancellationToken cancellation) {
        if (!_api.HasPermission(TokenPermission.Account)) return AccountDetails.None;

        var api     = _api.Gw2ApiClient.V2;
        var account = await api.Account.GetAsync(cancellation).ConfigureAwait(false);
        var details = new AccountDetails(Region: AccountDetails.RegionOfWorld(account.World));

        if (!_api.HasPermission(TokenPermission.Characters)) return details;

        var core = await api.Characters[character].Core.GetAsync(cancellation).ConfigureAwait(false);
        if (core.Guild == Guid.Empty) return details;

        var guild = await api.Guild[core.Guild].GetAsync(cancellation).ConfigureAwait(false);
        return details with { GuildTag = guild.Tag };
    }

    private void OnSubtokenUpdated(object sender, ValueEventArgs<IEnumerable<TokenPermission>> e) => _isTokenNew = true;

    public void Dispose() => _api.SubtokenUpdated -= OnSubtokenUpdated;

}
