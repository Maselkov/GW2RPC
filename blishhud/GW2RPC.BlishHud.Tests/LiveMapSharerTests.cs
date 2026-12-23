using System;
using System.Collections.Generic;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Live;
using Newtonsoft.Json.Linq;
using Xunit;
using static Gw2Rpc.BlishHud.Tests.TestData;

namespace Gw2Rpc.BlishHud.Tests;

/// <summary>Privacy rules of the live map. Nothing here talks to the real server.</summary>
public class LiveMapSharerTests {

    private static readonly DateTime   Start = new(2026, 1, 1, 12, 0, 0, DateTimeKind.Utc);
    private static readonly MapDetails Wvw   = new(38, "Eternal Battlegrounds", 7, Queensdale.Bounds, Array.Empty<PointOfInterest>());

    private readonly FakeServer    _server = new();
    private readonly LiveMapSharer _sharer;

    public LiveMapSharerTests() => _sharer = new LiveMapSharer(new HttpClient(_server));

    private Task Share(int second, MapDetails? map = null, bool showsName = false) {
        map ??= Queensdale;
        return _sharer.ShareAsync(Player(map.Id, AtContinent(map.Bounds is null ? Queensdale : map, 44000, 29000, 12), mount: 5, commander: true), map, showsName, Start.AddSeconds(second), CancellationToken.None);
    }

    private Task Stop(int second) => _sharer.StopAsync(Start.AddSeconds(second), CancellationToken.None);

    [Fact]
    public async Task SendsNothingWithoutOptIn() {
        // Without opting in, only StopAsync is ever called.
        for (int second = 0; second < 300; second++) await Stop(second);

        Assert.Empty(_server.Requests);
        Assert.False(_sharer.IsSharing);
    }

    [Fact]
    public async Task SendsOnlyWhatThePlayerWasTold() {
        await Share(-1); // loads the list of maps
        await Share(0);

        var sent = JObject.Parse(_server.Positions.Single());
        Assert.Equal(new[] { "commander", "id", "map", "mount", "profession", "specialization", "x", "y" }, sent.Properties().Select(p => p.Name).OrderBy(name => name));
        Assert.DoesNotContain("Logan", _server.Requests.Select(r => r.Url + r.Body).Aggregate(string.Concat));
        Assert.Matches("^[0-9a-f]{32}$", (string?)sent["id"]);
        Assert.Equal(0, (double)sent["x"]! % 48);
        Assert.InRange((double)sent["x"]!, 43976, 44024);
        Assert.InRange((double)sent["y"]!, 28976, 29024);
    }

    [Fact]
    public async Task SendsTheNameOnlyIfThatWasTurnedOnToo() {
        await Share(-1); // loads the list of maps
        await Share(0, showsName: true);
        Assert.Equal("Logan Thackeray", (string?)JObject.Parse(_server.Positions.Single())["name"]);
    }

    [Fact]
    public async Task TurningTheNameOnOrOffStartsOverAtOnce() {
        await Share(-1); // loads the list of maps
        await Share(0);
        for (int second = 1; second < 3; second++) await Share(second, showsName: true);
        for (int second = 3; second < 5; second++) await Share(second);

        Assert.Equal(new[] { "GET", "POST", "LEAVE", "POST", "LEAVE", "POST" }, _server.Requests.Select(r => r.Method));
        Assert.Equal(new[] { null, "Logan Thackeray", null }, _server.Positions.Select(body => (string?)JObject.Parse(body)["name"]));
        Assert.Equal(3, _server.Positions.Select(body => (string?)JObject.Parse(body)["id"]).Distinct().Count());
    }

    [Fact]
    public async Task SendsEveryTenSeconds() {
        for (int second = 0; second < 60; second++) await Share(second);
        Assert.Equal(6, _server.Positions.Count());
    }

    [Fact]
    public async Task OptingOutRemovesThePlayerAtOnceAndForGood() {
        await Share(-1); // loads the list of maps
        await Share(0);
        await Stop(1);
        for (int second = 2; second < 200; second++) await Stop(second);

        Assert.Equal(new[] { "GET", "POST", "LEAVE" }, _server.Requests.Select(r => r.Method));
        Assert.False(_sharer.IsSharing);
    }

    [Fact]
    public async Task EnteringWvwRemovesThePlayerAtOnce() {
        await Share(-1); // loads the list of maps
        await Share(0);
        for (int second = 1; second < 60; second++) await Share(second, Wvw);

        Assert.Equal(new[] { "GET", "POST", "LEAVE" }, _server.Requests.Select(r => r.Method));
    }

    [Fact]
    public async Task EnteringAnUnknownMapRemovesThePlayerAtOnce() {
        await Share(-1);
        await Share(0);
        // The details are still being loaded, but the id is not on the list.
        await _sharer.ShareAsync(Player(38), null, false, Start.AddSeconds(1), CancellationToken.None);

        Assert.Equal(new[] { "GET", "POST", "LEAVE" }, _server.Requests.Select(r => r.Method));
        Assert.False(_sharer.IsSharing);
    }

    [Fact]
    public async Task MakesOneRequestAtATime() {
        for (int second = 0; second < 60; second++) {
            int before = _server.Requests.Count;
            await Share(second, showsName: second % 7 < 3);
            Assert.InRange(_server.Requests.Count, before, before + 1);
        }
    }

    [Theory]
    [InlineData(38, 7)]     // WvW
    [InlineData(15, 7)]     // WvW, even if the list were wrong
    [InlineData(1062, 10)]  // raid
    [InlineData(350, 2)]    // PvP lobby
    [InlineData(1215, 12)]  // guild hall
    public async Task NeverSharesFromOtherMaps(int id, int region) {
        for (int second = 0; second < 60; second++) await Share(second, Queensdale with { Id = id, RegionId = region });
        Assert.Empty(_server.Positions);
    }

    [Fact]
    public async Task SharesNothingIfTheListOfMapsIsMissing() {
        _server.MapsStatus = HttpStatusCode.InternalServerError;
        for (int second = 0; second < 60; second++) await Share(second);

        Assert.Empty(_server.Positions);
        Assert.Equal(6, _server.Requests.Count); // does not flood the server either
    }

    [Fact]
    public async Task SharesNothingOnUnknownMaps() {
        await Share(-1); // loads the list of maps
        await Share(0, Queensdale with { Bounds = null });
        Assert.Empty(_server.Positions);
    }

    [Fact]
    public async Task CannotBeRecognizedAfterReturning() {
        await Share(-1); // loads the list of maps
        await Share(0);
        await Stop(5);
        await Share(20);

        Assert.Equal(2, _server.Positions.Select(body => (string?)JObject.Parse(body)["id"]).Distinct().Count());
    }

    [Fact]
    public async Task KeepsTryingToLeave() {
        await Share(-1); // loads the list of maps
        await Share(0);

        _server.LeaveStatus = HttpStatusCode.BadGateway;
        for (int second = 1; second < 10; second++) await Stop(second);
        Assert.True(_sharer.IsSharing);
        Assert.Equal(3, _server.Requests.Count(r => r.Method == "LEAVE"));

        _server.LeaveStatus = HttpStatusCode.NoContent;
        for (int second = 10; second < 20; second++) await Stop(second);
        Assert.False(_sharer.IsSharing);
        Assert.Equal(4, _server.Requests.Count(r => r.Method == "LEAVE"));
    }

    private sealed class FakeServer : HttpMessageHandler {

        public List<(string Method, string Url, string Body)> Requests { get; } = new();
        public HttpStatusCode MapsStatus  { get; set; } = HttpStatusCode.OK;
        public HttpStatusCode LeaveStatus { get; set; } = HttpStatusCode.NoContent;

        public IEnumerable<string> Positions => Requests.Where(r => r.Method == "POST").Select(r => r.Body);

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken) {
            string body = request.Content is null ? "" : await request.Content.ReadAsStringAsync();
            string action = request.RequestUri.AbsolutePath.EndsWith("/leave") ? "LEAVE" : request.Method.Method;
            Requests.Add((action, request.RequestUri.ToString(), body));

            return action switch {
                "GET"    => new HttpResponseMessage(MapsStatus) { Content = new StringContent(@"{ ""15"": { ""name"": ""Queensdale"", ""rect"": [0, 0, 1, 1] } }") },
                "LEAVE" => new HttpResponseMessage(LeaveStatus),
                _        => new HttpResponseMessage(HttpStatusCode.NoContent)
            };
        }

    }

}
