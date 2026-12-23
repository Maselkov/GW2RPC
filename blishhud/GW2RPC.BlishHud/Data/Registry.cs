using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Gw2Rpc.BlishHud.Game;
using Newtonsoft.Json;

namespace Gw2Rpc.BlishHud.Data;

/// <summary>
/// The gw2rpc.info registry: which Discord images exist, and where raid and fractal
/// encounters are. It is shared with the standalone client.
/// </summary>
public sealed class Registry {

    public const string DefaultImage = "default";

    private readonly IReadOnlyDictionary<int, string>          _professions;
    private readonly IReadOnlyDictionary<int, string>          _races;
    private readonly IReadOnlyDictionary<int, string>          _eliteSpecializations;
    private readonly IReadOnlyDictionary<int, string>          _mounts;
    private readonly IReadOnlyDictionary<int, string>          _regionImages;
    private readonly IReadOnlyDictionary<int, string>          _mapImages;
    private readonly IReadOnlyDictionary<int, RaidEncounter[]> _raids;
    private readonly IReadOnlyDictionary<int, Fractal>         _fractals;
    private readonly HashSet<int>                              _mapsWithOwnImage;

    private Registry(RegistryDocument document) {
        _professions          = ById(document.Professions);
        _races                = ById(document.Races);
        _eliteSpecializations = ById(document.EliteSpecs);
        _mounts               = ById(document.Mounts);
        _regionImages         = ById(document.Regions);
        _mapImages            = ById(document.Special);
        _raids                = ById(document.Raids);
        _fractals             = document.Fractals.GroupBy(f => f.Id).ToDictionary(g => g.Key, g => g.First());
        _mapsWithOwnImage     = new HashSet<int>(document.Valid);
    }

    public static Registry Parse(string json) =>
        new(JsonConvert.DeserializeObject<RegistryDocument>(json)
         ?? throw new JsonSerializationException("The registry is empty."));

    public string? GetRace(int id)       => Find(_races, id);
    public string? GetProfession(int id) => Find(_professions, id);
    public string? GetMount(int id)      => Find(_mounts, id);

    /// <summary>The elite specialization's name, or the profession's for core builds.</summary>
    public string? GetSpecialization(int specializationId, int professionId) =>
        Find(_eliteSpecializations, specializationId) ?? GetProfession(professionId);

    public Fractal? GetFractal(int mapId) => Find(_fractals, mapId);

    public bool IsRaid(int mapId) => _raids.ContainsKey(mapId);

    public IReadOnlyList<RaidEncounter> GetRaidEncounters(int mapId) =>
        Find(_raids, mapId) ?? System.Array.Empty<RaidEncounter>();

    public string GetMapImage(int mapId, int? regionId) {
        if (Find(_mapImages, mapId) is { } image) return image;
        if (_mapsWithOwnImage.Contains(mapId)) return mapId.ToString(CultureInfo.InvariantCulture);

        return regionId is { } region ? Find(_regionImages, region) ?? DefaultImage : DefaultImage;
    }

    private static T? Find<T>(IReadOnlyDictionary<int, T> source, int id) where T : class =>
        source.TryGetValue(id, out var value) ? value : null;

    /// <summary>Tolerates stray whitespace in keys, which the published registry does contain.</summary>
    private static Dictionary<int, T> ById<T>(Dictionary<string, T> source) {
        var result = new Dictionary<int, T>();

        foreach (var entry in source) {
            if (int.TryParse(entry.Key.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out int id)) {
                result[id] = entry.Value;
            }
        }

        return result;
    }

    private sealed class RegistryDocument {
        public Dictionary<string, string>          Professions { get; set; } = new();
        public Dictionary<string, string>          Races       { get; set; } = new();
        public Dictionary<string, string>          EliteSpecs  { get; set; } = new();
        public Dictionary<string, string>          Mounts      { get; set; } = new();
        public Dictionary<string, string>          Regions     { get; set; } = new();
        public Dictionary<string, string>          Special     { get; set; } = new();
        public Dictionary<string, RaidEncounter[]> Raids       { get; set; } = new();
        public List<Fractal>                       Fractals    { get; set; } = new();
        public List<int>                           Valid       { get; set; } = new();
    }

}

/// <summary>A raid boss or event. Its area is given in continent coordinates.</summary>
public sealed class RaidEncounter {

    public string   Id     { get; set; } = "";
    public string   Type   { get; set; } = "";
    public double[] Coord  { get; set; } = { 0, 0 };
    public double   Radius { get; set; }

    /// <summary>If set, the encounter is only active below this height in metres.</summary>
    public double? Height { get; set; }

    public bool IsBoss => Type == "boss";

    public bool Contains(Point continentPosition, double height) =>
        continentPosition.IsWithin(Radius, new Point(Coord[0], Coord[1])) && (Height is null || height < Height);

}

public sealed class Fractal {

    public int           Id     { get; set; }
    public string        Name   { get; set; } = "";
    public FractalBoss[] Bosses { get; set; } = System.Array.Empty<FractalBoss>();

    public FractalBoss? FindBoss(Position position) => Bosses.FirstOrDefault(boss => boss.Contains(position));

}

/// <summary>A fractal boss. Its area is given in map coordinates, with an optional floor in metres.</summary>
public sealed class FractalBoss {

    public string   Name   { get; set; } = "";
    public double[] Coord  { get; set; } = { 0, 0 };
    public double   Radius { get; set; }
    public double?  Height { get; set; }

    public string Image => Name.Replace('.', '_').Replace(' ', '_').ToLowerInvariant();

    public bool Contains(Position position) {
        if (!MapDetails.ToMapCoordinates(position).IsWithin(Radius, new Point(Coord[0], Coord[1]))) return false;
        if (Coord.Length < 3) return true;

        return Height is { } height && position.Height >= Coord[2] && position.Height <= Coord[2] + height;
    }

}
