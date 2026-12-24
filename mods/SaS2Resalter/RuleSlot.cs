using System;
using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>
/// One parsed rule sidecar. A missing file gives null (vanilla), an invalid file keeps the previous value.
/// </summary>
public sealed class RuleSlot<T> where T : class
{
    private readonly string _path;
    private readonly Func<Dictionary<string, object>, T> _parse;
    private Dictionary<string, object> _data;

    public T Value { get; private set; }

    public RuleSlot(string path, Func<Dictionary<string, object>, T> parse)
    {
        _path = path;
        _parse = parse;
    }

    public void Refresh(Action<string> log)
    {
        var data = SidecarConfigLoader.ReadObject(_path, 1);
        if (ReferenceEquals(data, _data)) return;
        _data = data;
        if (data == null)
        {
            Value = null;
            log?.Invoke("[Rules] " + _path + " removed, using vanilla values.");
            return;
        }
        try
        {
            Value = _parse(data);
            log?.Invoke("[Rules] " + _path + " loaded.");
        }
        catch (Exception ex)
        {
            log?.Invoke("[Rules] " + _path + ": " + ex.Message + " (keeping previous valid data)");
        }
    }
}
