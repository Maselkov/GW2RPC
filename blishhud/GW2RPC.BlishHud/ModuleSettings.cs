using System;
using System.Collections.Generic;
using System.Linq;
using Blish_HUD.Input;
using Blish_HUD.Settings;
using Gw2Rpc.BlishHud.Localization;
using Gw2Rpc.BlishHud.Presence;

namespace Gw2Rpc.BlishHud;

/// <summary>The module's settings, as shown and stored by Blish HUD.</summary>
public sealed class ModuleSettings {

    private readonly SettingEntry<PresenceLanguage> _language;
    private readonly SettingEntry<bool>             _showGuildTag;
    private readonly SettingEntry<bool>             _showCommanderTag;
    private readonly SettingEntry<bool>             _showMount;

    private readonly SettingEntry<bool> _showPointOfInterest;
    private readonly SettingEntry<bool> _showPointOfInterestInWvw;
    private readonly SettingEntry<bool> _showPointOfInterestButton;

    private readonly SettingEntry<bool>       _sharesPosition;
    private readonly SettingEntry<bool>       _sharesName;
    private readonly SettingEntry<KeyBinding> _stopSharing;

    private readonly SettingEntry<bool>   _announceRaids;
    private readonly SettingEntry<bool>   _announceInWvw;
    private readonly SettingEntry<string> _webhookUrls;

    public ModuleSettings(SettingCollection settings) {
        var general = settings.AddSubCollection("general", true, () => "Presence");
        _language         = Define(general, "language",         PresenceLanguage.SameAsBlishHud, "Language",           "The language your status is shown in.");
        _showGuildTag     = Define(general, "showGuildTag",     true, "Show guild tag",     "Needs an API key in Blish HUD with the account and characters permissions.");
        _showCommanderTag = Define(general, "showCommanderTag", true, "Show commander tag", "Shows on Discord when you are commanding a squad.");
        _showMount        = Define(general, "showMount",        true, "Show mount",         "Shows which mount you are riding.");

        var poi = settings.AddSubCollection("pointsOfInterest", true, () => "Points of interest");
        _showPointOfInterest       = Define(poi, "show",       true, "Show closest point of interest", "Shows the point of interest closest to you.");
        _showPointOfInterestInWvw  = Define(poi, "showInWvw",  true, "Also show it in WvW",            "Turn this off to keep your position in World vs. World private.");
        _showPointOfInterestButton = Define(poi, "showButton", true, "Show chat code button",          "Adds a button that lets others copy the chat code.");

        var liveMap = settings.AddSubCollection("liveMap", true, () => "Live map");
        _sharesPosition = Define(liveMap, "sharePosition", false, "Share my in-game position on the live map",
                                 "Off by default. If you turn this on, everyone can see your character on gw2rpc.info/map: its position in the game about 30 seconds late, your specialization, your mount and whether you are a commander. "
                               + "You stay anonymous unless you also turn on the next setting. Nothing is sent from WvW, PvP or instances. If you turn it off, you disappear at once.");
        _sharesName = Define(liveMap, "shareName", false, "Include my character name",
                             "Off by default. Shows the name of your character next to its position, so that everyone can search for you. Only works together with the setting above.");
        _stopSharing = Define(liveMap, "stopSharing", new KeyBinding(), "Hotkey to stop sharing", "Turns off sharing your in-game position. It never turns it on.");

        var raids = settings.AddSubCollection("raidAnnouncer", true, () => "Raid announcer");
        _announceRaids = Define(raids, "announce",      true, "Announce when I tag up", "Posts to the webhooks below when you become commander. Does nothing without a webhook.");
        _announceInWvw = Define(raids, "announceInWvw", true, "Also announce in WvW",   "Turn this off to not post while you are in World vs. World.");
        _webhookUrls   = Define(raids, "webhooks",      "",   "Discord webhook URLs",   "Separate several URLs with commas. Anyone who knows a webhook URL can post to its channel.");
    }

    public PresenceLanguage Language => _language.Value;

    public PresenceOptions Presence => new(ShowGuildTag:              _showGuildTag.Value,
                                           ShowCommanderTag:          _showCommanderTag.Value,
                                           ShowMount:                 _showMount.Value,
                                           ShowPointOfInterest:       _showPointOfInterest.Value,
                                           ShowPointOfInterestInWvw:  _showPointOfInterestInWvw.Value,
                                           ShowPointOfInterestButton: _showPointOfInterestButton.Value);

    /// <summary>Whether the player opted in to the live map.</summary>
    public bool SharesPosition => _sharesPosition.Value;

    /// <summary>Whether they also opted in to showing their character name there.</summary>
    public bool SharesName => _sharesName.Value;

    public AnnouncerOptions Announcer => new(_announceRaids.Value, _announceInWvw.Value, ParseUrls(_webhookUrls.Value));

    /// <summary>Raised when the hotkey has turned off sharing.</summary>
    public event EventHandler? StoppedSharing;

    public void EnableHotkey() {
        _stopSharing.Value.Activated += OnStopSharing;
        _stopSharing.Value.Enabled   =  true;
    }

    public void DisableHotkey() {
        _stopSharing.Value.Enabled   =  false;
        _stopSharing.Value.Activated -= OnStopSharing;
    }

    private void OnStopSharing(object sender, EventArgs e) {
        if (!_sharesPosition.Value) return;

        _sharesPosition.Value = false;
        StoppedSharing?.Invoke(this, EventArgs.Empty);
    }

    internal static IReadOnlyList<Uri> ParseUrls(string? value) =>
        (value ?? "").Split(',')
                     .Select(url => Uri.TryCreate(url.Trim(), UriKind.Absolute, out var uri) ? uri : null)
                     .Where(uri => uri?.Scheme == Uri.UriSchemeHttps)
                     .Select(uri => uri!)
                     .Distinct()
                     .ToList();

    private static SettingEntry<T> Define<T>(SettingCollection settings, string key, T defaultValue, string name, string description) =>
        settings.DefineSetting(key, defaultValue, () => name, () => description);

}
