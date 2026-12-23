namespace Gw2Rpc.BlishHud.Presence;

/// <summary>What the user wants to share.</summary>
public sealed record PresenceOptions(
    bool ShowGuildTag               = true,
    bool ShowCommanderTag           = true,
    bool ShowMount                  = true,
    bool ShowPointOfInterest        = true,
    bool ShowPointOfInterestInWvw   = true,
    bool ShowPointOfInterestButton  = true);
