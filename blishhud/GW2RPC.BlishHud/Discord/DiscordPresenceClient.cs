using System;
using Blish_HUD;
using DiscordRPC;
using Gw2Rpc.BlishHud.Presence;

namespace Gw2Rpc.BlishHud.Discord;

/// <summary>
/// Sends the presence to the local Discord client. The library reconnects by itself, so
/// Discord may be started or restarted at any time.
/// </summary>
public sealed class DiscordPresenceClient : IDisposable {

    private const string ApplicationId = "385475290614464513";

    private static readonly Logger Logger = Logger.GetLogger<DiscordPresenceClient>();

    private readonly object      _lock    = new();
    private readonly RateLimiter _limiter = new(5, TimeSpan.FromSeconds(20)); // Discord's limit
    private readonly int         _pipe;

    private DiscordRpcClient? _client;
    private PresenceContent?  _lastSent;
    private bool              _isConnected;
    private bool              _isDisposed;

    /// <param name="pipe">The number of Discord's pipe, or -1 to find it automatically.</param>
    public DiscordPresenceClient(int pipe = -1) => _pipe = pipe;

    /// <summary>
    /// Shows the presence, connecting first if needed. Call this regularly: updates that
    /// cannot be sent yet are dropped in favour of the next, more recent one.
    /// </summary>
    public void Show(PresenceContent content) {
        lock (_lock) {
            if (_isDisposed) return;

            _client ??= Connect();

            if (!_isConnected || content == _lastSent || !_limiter.TryAcquire(DateTime.UtcNow)) return;

            _client.SetPresence(RichPresenceMapper.ToRichPresence(content));
            _lastSent = content;
        }
    }

    /// <summary>Disconnects, which makes Discord remove the presence.</summary>
    public void Hide() {
        DiscordRpcClient? client;

        lock (_lock) {
            client       = _client;
            _client      = null;
            _isConnected = false;
            _lastSent    = null;
        }

        // Outside the lock, as this may wait for the event handlers below.
        client?.Dispose();
    }

    private DiscordRpcClient Connect() {
        var client = new DiscordRpcClient(ApplicationId, _pipe) {
            // Repeats are already filtered here. The library would also drop the presence that
            // has to be sent again after Discord was restarted.
            SkipIdenticalPresence = false
        };

        client.OnReady            += (_, _) => SetConnected(client, true);
        client.OnClose            += (_, _) => SetConnected(client, false);
        client.OnConnectionFailed += (_, _) => SetConnected(client, false);
        client.OnError            += (_, e) => Logger.Warn("Discord reported an error: {message}", e.Message);

        client.Initialize();
        return client;
    }

    private void SetConnected(DiscordRpcClient client, bool isConnected) {
        lock (_lock) {
            if (client != _client) return;

            _isConnected = isConnected;
            _lastSent    = null;
        }
    }

    public void Dispose() {
        lock (_lock) _isDisposed = true;
        Hide();
    }

}
