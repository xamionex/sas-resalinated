using System.Collections.Generic;
using SaS2Resalter;

internal static partial class Program
{
    private static void BoostTests()
    {
        var boosts = BoostExpressions.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"1\":{\"expression\":\"lvl * 2 + str\"},\"2\":{\"expression\":\"xhp\"},\"3\":{\"expression\":\"2 +\"}," +
            "\"4\":{\"min\":1},\"5\":{\"expression\":\"0 - 5\"},\"6\":{\"expression\":\"max(lvl, clamp(xsp, 0, 1))\"}}")));
        var context = new Dictionary<string, double> { { "lvl", 10 }, { "str", 7 } };
        Check(boosts.TryEvaluate(1, context, out var value) && value == 27f, "expression value");
        Check(boosts.Has(2) && !boosts.TryEvaluate(2, context, out value), "derived keyword rejected");
        Check(boosts.Has(3) && !boosts.TryEvaluate(3, context, out value), "parse error keeps vanilla");
        Check(!boosts.Has(4), "numeric entry has no expression");
        Check(boosts.TryEvaluate(5, context, out value) && value == 0f, "negative clamps to zero");
        Check(!boosts.TryEvaluate(6, context, out value), "nested derived keyword rejected");
        Check(boosts.Errors.Count == 3, "errors reported");
    }
}
