using System;
using System.Collections.Generic;
using System.IO;

namespace Resalter;

/// <summary>
/// Central loader for JSON sidecars under the loader config root. Schema versions are checked,
/// parse errors are logged per file, and the previous valid object is kept on failure. File
/// timestamps provide lazy main-menu hot reload when the next read happens.
/// </summary>
public static class SidecarConfigLoader
{
    private sealed class Cached
    {
        public long Stamp;
        public Dictionary<string, object> Data;
    }

    private static readonly Dictionary<string, Cached> Cache = new Dictionary<string, Cached>();
    private static string _root;
    private static Action<string> _log;

    public static void Configure(string root, Action<string> log)
    {
        _root = root;
        _log = log;
        Cache.Clear();
    }

    public static void Clear()
    {
        Cache.Clear();
    }

    public static Dictionary<string, object> ReadObject(string relativePath, int maxSchemaVersion)
    {
        if (string.IsNullOrEmpty(_root)) return null;
        var path = Path.Combine(_root, relativePath);
        long stamp = File.Exists(path) ? File.GetLastWriteTimeUtc(path).Ticks : 0;
        Cached cached;
        if (Cache.TryGetValue(relativePath, out cached) && cached.Stamp == stamp) return cached.Data;
        try
        {
            Dictionary<string, object> data = null;
            if (stamp != 0)
            {
                var text = File.ReadAllText(path);
                if (!string.IsNullOrWhiteSpace(text))
                {
                    var parsed = MiniJson.AsObject(MiniJson.Parse(text));
                    if (parsed == null) throw new Exception("root must be a JSON object");
                    int version = (int)MiniJson.Num(MiniJson.Field(parsed, "schema_version"), 1);
                    if (version > maxSchemaVersion)
                        throw new Exception("schema_version " + version + " is newer than supported " + maxSchemaVersion);
                    data = parsed;
                }
            }
            Cache[relativePath] = new Cached { Stamp = stamp, Data = data };
            return data;
        }
        catch (Exception ex)
        {
            _log?.Invoke("[Config] " + relativePath + ": " + ex.Message + " (keeping previous valid data)");
            var previous = cached != null ? cached.Data : null;
            Cache[relativePath] = new Cached { Stamp = stamp, Data = previous };
            return previous;
        }
    }
}
