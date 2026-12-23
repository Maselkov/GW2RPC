using System.Collections.Generic;
using System.Text;
using DiscordRPC;
using Gw2Rpc.BlishHud.Presence;

namespace Gw2Rpc.BlishHud.Discord;

/// <summary>Converts the presence to Discord's format, within Discord's length limits.</summary>
public static class RichPresenceMapper {

    private const int    MaxTextBytes  = 128;
    private const int    MaxLabelBytes = 31;
    private const string Ellipsis      = "...";

    private static readonly Button WebsiteButton = new() { Label = "GW2RPC.info ↗️", Url = "https://gw2rpc.info" };

    public static RichPresence ToRichPresence(PresenceContent content) {
        var buttons = new List<Button>();

        // A shortened label would cut off the chat code, so such a button is left out.
        if (content.Button is { } button && Encoding.UTF8.GetByteCount(button.Label) <= MaxLabelBytes) {
            buttons.Add(new Button { Label = button.Label, Url = button.Url });
        }

        buttons.Add(WebsiteButton);

        return new RichPresence {
            Details    = Fit(content.Details),
            State      = Fit(content.State),
            Timestamps = content.StartedAt is { } start ? new Timestamps(start) : null,
            Assets = new Assets {
                LargeImageKey  = content.LargeImage,
                LargeImageText = Fit(content.LargeText),
                SmallImageKey  = content.SmallImage,
                SmallImageText = Fit(content.SmallText)
            },
            Buttons = buttons.ToArray()
        };
    }

    /// <summary>Shortens a text to Discord's limit without splitting a character.</summary>
    internal static string? Fit(string text) {
        if (text.Length < 2) return null; // Discord rejects texts this short.
        if (Encoding.UTF8.GetByteCount(text) <= MaxTextBytes) return text;

        int length = 0, bytes = Ellipsis.Length;

        while (length < text.Length) {
            int charCount = char.IsSurrogatePair(text, length) ? 2 : 1;
            int byteCount = Encoding.UTF8.GetByteCount(text.Substring(length, charCount));
            if (bytes + byteCount > MaxTextBytes) break;

            length += charCount;
            bytes  += byteCount;
        }

        return text.Substring(0, length) + Ellipsis;
    }

}
