using System.Collections.Generic;
using System.IO;
using System.Text;

namespace Gw2Rpc.BlishHud.Localization;

/// <summary>Reads the simple msgid/msgstr pairs of a gettext .po file.</summary>
public static class PoFile {

    public static IReadOnlyDictionary<string, string> Parse(string content) {
        var translations = new Dictionary<string, string>();
        var id           = new StringBuilder();
        var text         = new StringBuilder();
        var current      = id;

        void Commit() {
            // Untranslated entries are skipped, so that lookups fall back to the original.
            if (id.Length > 0 && text.Length > 0) translations[id.ToString()] = text.ToString();
            id.Clear();
            text.Clear();
        }

        using var reader = new StringReader(content);

        while (reader.ReadLine() is { } rawLine) {
            string line = rawLine.Trim();

            if (line.StartsWith("msgid ")) {
                Commit();
                current = id;
            } else if (line.StartsWith("msgstr ")) {
                current = text;
            } else if (!line.StartsWith("\"")) {
                continue;
            }

            AppendQuoted(current, line);
        }

        Commit();
        return translations;
    }

    private static void AppendQuoted(StringBuilder target, string line) {
        int start = line.IndexOf('"') + 1, end = line.LastIndexOf('"');

        for (int i = start; i < end; i++) {
            if (line[i] != '\\' || i + 1 >= end) {
                target.Append(line[i]);
                continue;
            }

            i++;
            target.Append(line[i] switch {
                'n'       => '\n',
                't'       => '\t',
                'r'       => '\r',
                var other => other
            });
        }
    }

}
