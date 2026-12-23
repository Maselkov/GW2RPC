namespace Gw2Rpc.BlishHud.Game;

/// <summary>What the game reported at one moment. Ids are the raw Mumble Link values.</summary>
public sealed record GameSnapshot(
    string   CharacterName,
    int      MapId,
    int      RaceId,
    int      ProfessionId,
    int      SpecializationId,
    int      MountId,
    bool     IsCommander,
    bool     IsInCombat,
    Position Position);
