using System;
using System.IO;

namespace Gw2Rpc.BlishHud.Data;

internal static class EmbeddedResource {

    public static string ReadText(string name) {
        using var stream = typeof(EmbeddedResource).Assembly.GetManifestResourceStream(name)
                        ?? throw new InvalidOperationException($"Embedded resource '{name}' is missing.");
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd();
    }

}
