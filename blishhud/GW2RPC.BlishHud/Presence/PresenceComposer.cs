using System;
using Gw2Rpc.BlishHud.Data;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;

namespace Gw2Rpc.BlishHud.Presence;

/// <summary>Turns game state into the texts and images shown on Discord.</summary>
public static class PresenceComposer {

    private const string JadeBot  = "Jade Bot";
    private const string LogoIcon = "gw2rpclogo";

    public static PresenceContent InGame(GameSnapshot game, Scene scene, AccountDetails account, DateTime startedAt,
                                         Registry registry, PresenceOptions options, Localizer text) {
        string  race           = registry.GetRace(game.RaceId) ?? "";
        string? specialization = registry.GetSpecialization(game.SpecializationId, game.ProfessionId);
        string  guildTag       = options.ShowGuildTag && account.GuildTag is { } tag ? $" [{tag}]" : "";
        bool    showCommander  = options.ShowCommanderTag && game.IsCommander;

        string details = game.CharacterName + guildTag;
        if (showCommander) details   = $"{text["Commander"]}: {details}";
        if (game.IsInCombat) details += " ⚔️";

        string smallImage = showCommander                                  ? "commander_tag"
                          : race == JadeBot || specialization == JadeBot   ? "jade_bot"
                          : specialization is null                         ? LogoIcon
                          : "prof_" + specialization.Replace(" ", "").ToLowerInvariant();

        return new PresenceContent(
            Details:    details,
            State:      scene.State,
            LargeImage: scene.Image,
            LargeText:  scene.ImageText + (account.Region is { } region ? $" [{region}]" : ""),
            SmallImage: smallImage,
            SmallText:  $"{text[race]} {text[specialization ?? ""]}{guildTag}".Trim(),
            StartedAt:  startedAt,
            Button:     options.ShowPointOfInterestButton && scene.ClosestPointOfInterest is { } poi
                            ? new PresenceButton($"{text["Closest"]} PoI: {poi.ChatLink}", CopyPasteLink.For(poi, game.CharacterName))
                            : null);
    }

    public static PresenceContent NotInGame(Localizer text) => new(
        Details:    "",
        State:      $"{text["in character selection"]} / {text["loading screen"]}",
        LargeImage: Registry.DefaultImage,
        LargeText:  text["Character Selection"],
        SmallImage: LogoIcon,
        SmallText:  "GW2RPC for Blish HUD");

}

/// <summary>Links to the page that lets others copy a chat code.</summary>
public static class CopyPasteLink {

    public static string For(PointOfInterest poi, string characterName) =>
        "https://gw2rpc.info/copy-paste"
      + "?chat_code=" + Uri.EscapeDataString(poi.ChatLink)
      + "&name="      + Uri.EscapeDataString(poi.Name)
      + "&character=" + Uri.EscapeDataString(characterName);

}
