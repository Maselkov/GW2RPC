using System.ComponentModel.Composition.Hosting;
using System.IO;
using System.Linq;
using Blish_HUD.Settings;
using Gw2Rpc.BlishHud.Localization;
using Gw2Rpc.BlishHud.Presence;
using Newtonsoft.Json.Linq;
using Xunit;

namespace Gw2Rpc.BlishHud.Tests;

public class ModuleTests {

    [Fact]
    public void BlishHudCanDiscoverTheModule() {
        using var catalog = new AssemblyCatalog(typeof(Gw2RpcModule).Assembly);

        Assert.Equal("Blish_HUD.Modules.Module", Assert.Single(catalog.Parts.SelectMany(p => p.ExportDefinitions)).ContractName);
    }

    [Fact]
    public void ManifestMatchesTheAssembly() {
        var manifest = JObject.Parse(File.ReadAllText("manifest.json"));
        var assembly = typeof(Gw2RpcModule).Assembly.GetName();

        Assert.Equal(assembly.Name + ".dll", (string?)manifest["package"]);
        Assert.Equal(assembly.Version.ToString(3), (string?)manifest["version"]);
    }

    [Fact]
    public void SettingsHaveTheExpectedDefaults() {
        var collection = new SettingCollection();
        var settings   = new ModuleSettings(collection);

        Assert.Equal(new PresenceOptions(), settings.Presence);
        Assert.Equal(PresenceLanguage.SameAsBlishHud, settings.Language);
        Assert.True(settings.Announcer.Enabled);
        Assert.Empty(settings.Announcer.Webhooks);
        Assert.False(settings.SharesPosition, "Sharing the position must be opt-in.");
        Assert.False(settings.SharesName, "Showing the name must be opt-in.");

        var groups = collection.Entries.Cast<SettingEntry<SettingCollection>>().Select(e => e.Value).ToList();
        Assert.Equal(new[] { 4, 3, 3, 3 }, groups.Select(g => g.Entries.Count));
        Assert.All(groups, g => Assert.True(g.RenderInUi));
        Assert.All(groups.SelectMany(g => g.Entries), e => Assert.False(string.IsNullOrEmpty(e.DisplayName)));
    }

}
