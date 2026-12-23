using System;
using System.Collections.Generic;
using System.Collections.Concurrent;
using Gw2Rpc.BlishHud.Data;
using Gw2Sharp.WebApi;

namespace Gw2Rpc.BlishHud.Localization;

/// <summary>Languages the presence can be shown in.</summary>
public enum PresenceLanguage {
    SameAsBlishHud,
    English,
    German,
    Spanish,
    French,
    Portuguese
}

/// <summary>Translates the presence texts. Unknown texts are returned unchanged.</summary>
public sealed class Localizer {

    private static readonly ConcurrentDictionary<PresenceLanguage, Localizer> Cache = new();

    private readonly IReadOnlyDictionary<string, string> _translations;

    /// <summary>The language to request map names in. The API does not offer Portuguese.</summary>
    public Locale ApiLocale { get; }

    private Localizer(Locale apiLocale, string? resourceName) {
        ApiLocale     = apiLocale;
        _translations = resourceName is null
                            ? new Dictionary<string, string>()
                            : PoFile.Parse(EmbeddedResource.ReadText(resourceName));
    }

    public string this[string text] => _translations.TryGetValue(text, out string? translated) ? translated : text;

    public static Localizer For(PresenceLanguage language, Locale blishHudLocale) =>
        Cache.GetOrAdd(language == PresenceLanguage.SameAsBlishHud ? FromLocale(blishHudLocale) : language, Create);

    private static PresenceLanguage FromLocale(Locale locale) => locale switch {
        Locale.German  => PresenceLanguage.German,
        Locale.Spanish => PresenceLanguage.Spanish,
        Locale.French  => PresenceLanguage.French,
        _              => PresenceLanguage.English
    };

    private static Localizer Create(PresenceLanguage language) => language switch {
        PresenceLanguage.English    => new Localizer(Locale.English, null),
        PresenceLanguage.German     => new Localizer(Locale.German,  "de.po"),
        PresenceLanguage.Spanish    => new Localizer(Locale.Spanish, "es.po"),
        PresenceLanguage.French     => new Localizer(Locale.French,  "fr.po"),
        PresenceLanguage.Portuguese => new Localizer(Locale.English, "pt-br.po"),
        _                           => throw new ArgumentOutOfRangeException(nameof(language), language, null)
    };

}
