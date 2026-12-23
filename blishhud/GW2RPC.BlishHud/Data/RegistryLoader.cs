using System;
using System.Net.Http;
using System.Threading.Tasks;
using Blish_HUD;

namespace Gw2Rpc.BlishHud.Data;

/// <summary>Loads the live registry, falling back to the copy shipped with the module.</summary>
public static class RegistryLoader {

    private const string RegistryUrl      = "https://gw2rpc.info/api/v2/registry";
    private const string BundledRegistry  = "registry.json";

    private static readonly Logger Logger = Logger.GetLogger(typeof(RegistryLoader));

    public static async Task<Registry> LoadAsync(HttpClient http) {
        try {
            return Registry.Parse(await http.GetStringAsync(RegistryUrl).ConfigureAwait(false));
        } catch (Exception e) {
            Logger.Warn(e, "Could not load the GW2RPC registry, using the bundled copy.");
            return LoadBundled();
        }
    }

    public static Registry LoadBundled() => Registry.Parse(EmbeddedResource.ReadText(BundledRegistry));

}
