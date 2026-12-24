using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>Scaling letter thresholds from rules/letterscaling.json.</summary>
public sealed class LetterRules
{
    private static readonly string[] Keys = { "S_Tier", "A_Tier", "B_Tier", "C_Tier", "D_Tier", "E_Tier" };
    private static readonly string[] Letters = { "S", "A", "B", "C", "D", "E" };
    private static readonly float[] Vanilla = { 6f * 0.7f, 5f * 0.7f, 4f * 0.7f, 3f * 0.7f, 2f * 0.7f };

    private readonly float?[] _thresholds = new float?[6];

    public static LetterRules Parse(Dictionary<string, object> data)
    {
        var entries = RuleJson.RequireObject(data, "entries");
        var rules = new LetterRules();
        for (var i = 0; i < Keys.Length; i++)
        {
            var value = RuleJson.Number(entries, Keys[i]);
            if (value > 0f) rules._thresholds[i] = value;
        }
        return rules;
    }

    public string Letter(float scaling, int scaleCount)
    {
        if (scaleCount > 1) scaling *= scaleCount;
        for (var i = 0; i < Vanilla.Length; i++)
        {
            if (scaling >= (_thresholds[i] ?? Vanilla[i])) return Letters[i];
        }
        var lowest = _thresholds[5];
        if (lowest.HasValue ? scaling >= lowest.Value : scaling > 0f) return Letters[5];
        return "-";
    }
}
