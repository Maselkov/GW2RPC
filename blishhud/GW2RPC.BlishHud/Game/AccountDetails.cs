namespace Gw2Rpc.BlishHud.Game;

/// <summary>Details that need an API key. Null values are unknown.</summary>
public sealed record AccountDetails(string? GuildTag = null, string? Region = null) {

    public static readonly AccountDetails None = new();

    /// <summary>World ids start with 1 in North America and with 2 in Europe.</summary>
    public static string? RegionOfWorld(int worldId) => (worldId / 1000) switch {
        1 => "NA",
        2 => "EU",
        _ => null
    };

}
