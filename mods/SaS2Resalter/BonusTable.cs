using System;
using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>The bonuses of one source: an item, the character or a skill rank.</summary>
public sealed class BonusTable
{
    public const float DefaultDuration = 30f;

    private readonly struct Entry
    {
        public readonly ItemBonusRules.Target Target;
        public readonly ValueExpr.Node Value;
        public readonly ValueExpr.Node Duration;

        public Entry(ItemBonusRules.Target target, ValueExpr.Node value, ValueExpr.Node duration)
        {
            Target = target;
            Value = value;
            Duration = duration;
        }
    }

    private readonly List<Entry> _entries = new();
    private readonly HashSet<int> _used = new();

    public bool IsEmpty => _entries.Count == 0;

    public bool Uses(int field) => _used.Contains(field);

    private static ValueExpr.Node Expression(string text)
    {
        var node = ValueExpr.Parse(text);
        var unsupported = BoostExpressions.Unsupported(node);
        if (unsupported != null) throw new Exception("unsupported keyword '" + unsupported + "'");
        return node;
    }

    /// <summary>Adds one affix row. A row the loader cannot use is reported and skipped.</summary>
    public void Add(Dictionary<string, object> affix, string owner, List<string> errors)
    {
        var id = MiniJson.Str(MiniJson.Field(affix, "eid")).Trim().ToUpperInvariant();
        if (id.Length == 0 || id == "NONE") return;
        if (!ItemBonusRules.TryTarget(id, out var target))
        {
            errors.Add(owner + ": " + id + " is not supported on this game");
            return;
        }

        var value = MiniJson.Str(MiniJson.Field(affix, "value"));
        var duration = MiniJson.Str(MiniJson.Field(affix, "duration")).Trim();
        try
        {
            var lasting = duration.Length == 0 || duration == "0" ? null : Expression(duration);
            _entries.Add(new Entry(target, Expression(value), lasting));
            _used.UnionWith(target.Fields);
        }
        catch (Exception ex)
        {
            errors.Add(owner + ": " + id + " value '" + value + "': " + ex.Message);
        }
    }

    public static BonusTable Parse(List<object> rows, string owner, List<string> errors)
    {
        var table = new BonusTable();
        if (rows == null) return table;
        foreach (var row in rows) table.Add(MiniJson.AsObject(row), owner, errors);
        return table;
    }

    private static bool Evaluate(ValueExpr.Node node, IDictionary<string, double> context, out double value)
    {
        try
        {
            value = ValueExpr.Evaluate(node, context);
            return !double.IsNaN(value) && !double.IsInfinity(value);
        }
        catch (Exception)
        {
            // An expression that fails for this player adds nothing.
            value = 0.0;
            return false;
        }
    }

    public void Sum(int field, IDictionary<string, double> context, ref double total)
    {
        if (!_used.Contains(field)) return;
        foreach (var entry in _entries)
        {
            if (Array.IndexOf(entry.Target.Fields, field) >= 0 && Evaluate(entry.Value, context, out var value))
                total += value * entry.Target.Scale;
        }
    }

    /// <summary>How long a use of a consumable with these bonuses lasts, the longest of its rows.</summary>
    public float Duration(IDictionary<string, double> context)
    {
        var longest = 0.0;
        foreach (var entry in _entries)
        {
            var seconds = entry.Duration != null && Evaluate(entry.Duration, context, out var value) && value > 0.0
                ? value
                : DefaultDuration;
            longest = Math.Max(longest, seconds);
        }

        return (float)Math.Min(longest, 100000.0);
    }

    public static float Clamp(double total) => (float)Math.Max(-100000.0, Math.Min(total, 100000.0));
}
