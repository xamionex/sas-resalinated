using System;
using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>
/// Optional "expression" entries of charm_boosts.json and artifact_boosts.json. An entry with an
/// expression replaces the numeric range; an invalid expression leaves the game's value.
/// </summary>
public sealed class BoostExpressions
{
    /// <summary>
    /// Raw player values only. Derived maximums are excluded because they read the boosts and
    /// would recurse.
    /// </summary>
    public static readonly HashSet<string> Keywords = new()
    {
        "lvl", "str", "dex", "vit", "will", "end", "mag", "wis", "luck", "hp", "mp", "sp", "gold", "salt"
    };

    private readonly Dictionary<int, ValueExpr.Node> _expressions = new();

    public List<string> Errors { get; } = new();

    public static BoostExpressions Parse(Dictionary<string, object> data)
    {
        var result = new BoostExpressions();
        foreach (var pair in data)
        {
            var text = MiniJson.Str(MiniJson.Field(MiniJson.AsObject(pair.Value), "expression"));
            if (text.Trim().Length == 0 || !int.TryParse(pair.Key, out var id)) continue;
            ValueExpr.Node node = null;
            try
            {
                node = ValueExpr.Parse(text);
                var unsupported = Unsupported(node);
                if (unsupported != null) throw new Exception("unsupported keyword '" + unsupported + "'");
            }
            catch (Exception ex)
            {
                node = null;
                result.Errors.Add("boost " + id + " expression '" + text + "': " + ex.Message);
            }
            result._expressions[id] = node;
        }
        return result;
    }

    public bool Has(int id) => _expressions.ContainsKey(id);

    /// <summary>False when the game's value should stay.</summary>
    public bool TryEvaluate(int id, IDictionary<string, double> context, out float value)
    {
        value = 0f;
        if (!_expressions.TryGetValue(id, out var node) || node == null) return false;
        try
        {
            var result = ValueExpr.Evaluate(node, context);
            if (double.IsNaN(result) || double.IsInfinity(result)) return false;
            value = (float)Math.Max(0.0, Math.Min(result, 100000.0));
            return true;
        }
        catch (Exception)
        {
            return false;
        }
    }

    internal static string Unsupported(ValueExpr.Node node)
    {
        switch (node)
        {
            case ValueExpr.IdentNode ident:
                var name = ident.Name;
                return name == "true" || name == "false" || Keywords.Contains(name) ? null : name;
            case ValueExpr.UnaryNode unary:
                return Unsupported(unary.Expr);
            case ValueExpr.BinaryNode binary:
                return Unsupported(binary.Left) ?? Unsupported(binary.Right);
            case ValueExpr.TernaryNode ternary:
                return Unsupported(ternary.Cond) ?? Unsupported(ternary.Then) ?? Unsupported(ternary.Else);
            case ValueExpr.CallNode call:
                foreach (var arg in call.Args)
                {
                    var found = Unsupported(arg);
                    if (found != null) return found;
                }
                return null;
            default:
                return null;
        }
    }
}
