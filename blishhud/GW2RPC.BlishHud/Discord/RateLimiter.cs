using System;
using System.Collections.Generic;

namespace Gw2Rpc.BlishHud.Discord;

/// <summary>Allows a number of actions within any window of time.</summary>
public sealed class RateLimiter {

    private readonly int             _limit;
    private readonly TimeSpan        _window;
    private readonly Queue<DateTime> _recent = new();

    public RateLimiter(int limit, TimeSpan window) {
        _limit  = limit;
        _window = window;
    }

    public bool TryAcquire(DateTime now) {
        while (_recent.Count > 0 && now - _recent.Peek() >= _window) _recent.Dequeue();
        if (_recent.Count >= _limit) return false;

        _recent.Enqueue(now);
        return true;
    }

}
