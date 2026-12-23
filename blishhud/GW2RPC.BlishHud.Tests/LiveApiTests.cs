using System.Linq;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using Gw2Rpc.BlishHud.Api;
using Gw2Rpc.BlishHud.Data;
using Gw2Sharp.WebApi;
using Xunit;

namespace Gw2Rpc.BlishHud.Tests;

/// <summary>Checks the live services. Skip with <c>--filter Category!=Live</c>.</summary>
[Trait("Category", "Live")]
public class LiveApiTests {

    [Fact]
    public async Task MapsHaveTheExpectedBounds() {
        using var maps = new MapService();

        var queensdale = await maps.GetAsync(15, Locale.German, CancellationToken.None);
        var spiritVale = await maps.GetAsync(1062, Locale.English, CancellationToken.None);

        Assert.Equal("Königintal", queensdale.Name);
        Assert.Equal(TestData.Queensdale.Bounds, queensdale.Bounds);
        Assert.Equal(TestData.SpiritVale.Bounds, spiritVale.Bounds);
        Assert.Contains(queensdale.PointsOfInterest, poi => poi.ChatLink.StartsWith("[&"));

        // Every point of interest must be the closest one to its own position.
        Assert.All(queensdale.PointsOfInterest.Take(5), poi => Assert.Equal(
            poi, queensdale.FindClosestPointOfInterest(TestData.AtContinent(queensdale, poi.Coordinates.X, poi.Coordinates.Y))));
    }

    [Fact]
    public async Task RegistryCanBeRead() {
        using var http = new HttpClient();
        var registry = Registry.Parse(await http.GetStringAsync("https://gw2rpc.info/api/v2/registry"));

        Assert.True(registry.IsRaid(1062));
        Assert.Equal("Guardian", registry.GetProfession(1));
    }

}
