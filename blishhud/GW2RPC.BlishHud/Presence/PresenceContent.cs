using System;

namespace Gw2Rpc.BlishHud.Presence;

public sealed record PresenceButton(string Label, string Url);

/// <summary>Everything shown on Discord. Compared by value to detect changes.</summary>
public sealed record PresenceContent(
    string          Details,
    string          State,
    string          LargeImage,
    string          LargeText,
    string          SmallImage,
    string          SmallText,
    DateTime?       StartedAt = null,
    PresenceButton? Button    = null);
