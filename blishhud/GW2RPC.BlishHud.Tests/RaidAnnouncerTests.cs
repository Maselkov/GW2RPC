using System;
using System.Collections.Generic;
using System.Net;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using Gw2Rpc.BlishHud.Discord;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Presence;
using Newtonsoft.Json.Linq;
using Xunit;
using static Gw2Rpc.BlishHud.Tests.TestData;

namespace Gw2Rpc.BlishHud.Tests;

public class RaidAnnouncerTests {

    private readonly RecordingHandler _handler = new();
    private readonly RaidAnnouncer    _announcer;

    private static readonly AnnouncerOptions Options = new(true, true, ModuleSettings.ParseUrls("https://example.test/a, https://example.test/b"));

    public RaidAnnouncerTests() => _announcer = new RaidAnnouncer(new HttpClient(_handler));

    private Task Update(bool commander, AnnouncerOptions? options = null, MapDetails? map = null) {
        var game = Player(commander: commander);
        map ??= Queensdale;
        return _announcer.UpdateAsync(game, map, Scene.Describe(game, map, Registry, new PresenceOptions(), English),
                                      Registry, options ?? Options, English, CancellationToken.None);
    }

    [Fact]
    public async Task AnnouncesOncePerTagUp() {
        await Update(false);
        Assert.Empty(_handler.Bodies);

        await Update(true);
        await Update(true);
        Assert.Equal(2, _handler.Bodies.Count); // one per webhook

        await Update(false);
        await Update(true);
        Assert.Equal(4, _handler.Bodies.Count);

        var embed = JObject.Parse(_handler.Bodies[0])["embeds"]![0]!;
        Assert.Equal("Logan Thackeray tagged up in Queensdale", (string?)embed["title"]);
        Assert.Equal("`/sqjoin Logan Thackeray`", (string?)embed["fields"]![0]!["value"]);
        Assert.Contains("[&BP", (string?)embed["fields"]![1]!["value"]);
    }

    [Fact]
    public async Task RespectsSettings() {
        var wvw = Queensdale with { RegionId = 7 };

        await Update(true, Options with { Enabled = false });
        await Update(true, Options with { Webhooks = Array.Empty<Uri>() });
        await Update(true, Options with { EnabledInWvw = false }, wvw);
        Assert.Empty(_handler.Bodies);

        await Update(true, Options, wvw);
        Assert.Equal(2, _handler.Bodies.Count);
    }

    [Fact]
    public async Task WaitsUntilTheMapIsKnown() {
        // It could be WvW.
        await Update(true, map: MapDetails.Unknown(38));
        Assert.Empty(_handler.Bodies);

        await Update(true);
        Assert.Equal(2, _handler.Bodies.Count);
    }

    [Fact]
    public async Task FailingWebhookDoesNotStopTheOthers() {
        _handler.Status = HttpStatusCode.NotFound;
        await Update(true);
        Assert.Equal(2, _handler.Bodies.Count);
    }

    [Theory]
    [InlineData(null, 0)]
    [InlineData("", 0)]
    [InlineData("nonsense, http://example.test/a, file:///c:/x", 0)]
    [InlineData(" https://example.test/a ,,https://example.test/b,https://example.test/a", 2)]
    public void OnlyValidHttpsUrlsAreUsed(string? value, int count) => Assert.Equal(count, ModuleSettings.ParseUrls(value).Count);

    private sealed class RecordingHandler : HttpMessageHandler {

        public List<string>   Bodies { get; } = new();
        public HttpStatusCode Status { get; set; } = HttpStatusCode.NoContent;

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken) {
            Bodies.Add(await request.Content.ReadAsStringAsync());
            return new HttpResponseMessage(Status);
        }

    }

}
