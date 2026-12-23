using System;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Threading.Tasks;
using Gw2Rpc.BlishHud.Discord;
using Gw2Rpc.BlishHud.Presence;
using Newtonsoft.Json.Linq;
using Xunit;

namespace Gw2Rpc.BlishHud.Tests;

/// <summary>Talks to a fake Discord on a pipe number that the real one does not use.</summary>
public class DiscordPresenceClientTests {

    private const int Pipe = 9;

    private static readonly TimeSpan Timeout = TimeSpan.FromSeconds(60); // reconnecting can take a while

    private static PresenceContent Content(string state) => new("Logan", state, "15", "Queensdale", "prof_guardian", "Human Guardian");

    // Discord may quit before or after it has confirmed the last presence.
    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public async Task SendsChangesAndReconnects(bool confirmsPresence) {
        using var client = new DiscordPresenceClient(Pipe);

        using (var discord = new FakeDiscord(confirmsPresence)) {
            await ShowUntil(client, Content("in Queensdale"), discord.AcceptAsync());

            var first = await ShowUntil(client, Content("in Queensdale"), discord.ReadActivityAsync());
            Assert.Equal("in Queensdale", (string?)first["state"]);
            Assert.Equal("prof_guardian", (string?)first["assets"]!["small_image"]);
            Assert.Equal("https://gw2rpc.info", (string?)first["buttons"]![0]!["url"]);

            // The unchanged presence must not be repeated, so the next message is the change.
            for (int i = 0; i < 3; i++) client.Show(Content("in Queensdale"));
            var second = await ShowUntil(client, Content("in Kessex Hills"), discord.ReadActivityAsync());
            Assert.Equal("in Kessex Hills", (string?)second["state"]);
        }

        // After Discord restarts, the same presence has to be sent again.
        using (var discord = new FakeDiscord(confirmsPresence)) {
            await ShowUntil(client, Content("in Kessex Hills"), discord.AcceptAsync());
            // The library may repeat an older one first.
            await ShowUntil(client, Content("in Kessex Hills"), discord.ReadUntilStateAsync("in Kessex Hills"));

            // Hiding closes the connection, on which Discord removes the presence.
            client.Hide();
            await WithTimeout(discord.WaitForCloseAsync());
        }
    }

    [Fact]
    public void WorksWithoutDiscord() {
        var client = new DiscordPresenceClient(8);
        client.Show(Content("in Queensdale"));
        client.Hide();
        client.Show(Content("in Queensdale"));
        client.Dispose();
        client.Show(Content("in Queensdale"));
    }

    private static async Task<T> ShowUntil<T>(DiscordPresenceClient client, PresenceContent content, Task<T> task) {
        var deadline = DateTime.UtcNow + Timeout;

        while (!task.IsCompleted && DateTime.UtcNow < deadline) {
            client.Show(content);
            await Task.WhenAny(task, Task.Delay(50));
        }

        Assert.True(task.IsCompleted, "The fake Discord did not receive what it was waiting for.");
        return await task;
    }

    private static async Task<T> WithTimeout<T>(Task<T> task) {
        Assert.Same(task, await Task.WhenAny(task, Task.Delay(Timeout)));
        return await task;
    }

    private sealed class FakeDiscord : IDisposable {

        private readonly NamedPipeServerStream _pipe =
            new($"discord-ipc-{Pipe}", PipeDirection.InOut, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous);

        private readonly bool _confirmsPresence;

        public FakeDiscord(bool confirmsPresence) => _confirmsPresence = confirmsPresence;

        public async Task<bool> AcceptAsync() {
            await _pipe.WaitForConnectionAsync();
            await ReadFrameAsync();
            await WriteFrameAsync(@"{""cmd"":""DISPATCH"",""evt"":""READY"",""data"":{""v"":1,""config"":{},""user"":{""id"":""1"",""username"":""test"",""discriminator"":""0""}}}");
            return true;
        }

        public async Task<JToken> ReadActivityAsync() {
            while (true) {
                var frame = JObject.Parse(await ReadFrameAsync() ?? throw new EndOfStreamException());
                if ((string?)frame["cmd"] != "SET_ACTIVITY") continue;
                if (frame["args"]?["activity"] is not JObject activity) continue; // clears the presence

                if (_confirmsPresence) {
                    await WriteFrameAsync(new JObject { ["cmd"] = "SET_ACTIVITY", ["nonce"] = frame["nonce"], ["data"] = activity }.ToString());
                }

                return activity;
            }
        }

        public async Task<bool> ReadUntilStateAsync(string state) {
            while ((string?)(await ReadActivityAsync())["state"] != state) { }
            return true;
        }

        public async Task<bool> WaitForCloseAsync() {
            while (await ReadFrameAsync() is not null) { }
            return true;
        }

        private async Task<string?> ReadFrameAsync() {
            var header = await ReadAsync(8);
            var body   = header is null ? null : await ReadAsync(BitConverter.ToInt32(header, 4));
            return body is null ? null : Encoding.UTF8.GetString(body);
        }

        private async Task<byte[]?> ReadAsync(int count) {
            var buffer = new byte[count];

            for (int read = 0; read < count;) {
                int n = await _pipe.ReadAsync(buffer, read, count - read);
                if (n == 0) return null;
                read += n;
            }

            return buffer;
        }

        private async Task WriteFrameAsync(string json) {
            var body  = Encoding.UTF8.GetBytes(json);
            var frame = new byte[8 + body.Length];
            BitConverter.GetBytes(1).CopyTo(frame, 0);
            BitConverter.GetBytes(body.Length).CopyTo(frame, 4);
            body.CopyTo(frame, 8);
            await _pipe.WriteAsync(frame, 0, frame.Length);
        }

        public void Dispose() => _pipe.Dispose();

    }

}
