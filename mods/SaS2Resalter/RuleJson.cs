using System;
using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>Shared field helpers for the rule sidecar parsers.</summary>
public static class RuleJson
{
    public static Dictionary<string, object> RequireObject(Dictionary<string, object> parent, string key)
    {
        var value = MiniJson.Field(parent, key);
        if (value == null) return new Dictionary<string, object>();
        var obj = MiniJson.AsObject(value);
        if (obj == null) throw new Exception("'" + key + "' must be an object");
        return obj;
    }

    /// <summary>Finite, non-negative number or null when absent or unusable.</summary>
    public static float? Number(Dictionary<string, object> obj, string key)
    {
        if (!(MiniJson.Field(obj, key) is double number)) return null;
        var value = (float)number;
        if (float.IsNaN(value) || float.IsInfinity(value) || value < 0f) return null;
        return value;
    }
}
