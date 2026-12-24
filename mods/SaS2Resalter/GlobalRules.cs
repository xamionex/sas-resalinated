using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>Armor divisor and status effect ratios from rules/globals.json.</summary>
public sealed class GlobalRules
{
    public const float VanillaArmorDivisor = 100f;

    /// <summary>Group names indexed by buff id. Null means the buff has no rules.</summary>
    private static readonly string[] Groups =
    {
        null, "poisonRules", "burningRules", "frozenRules", "electrifiedRules", null, null, null,
        "confusedRules", null, "fungusRules", "chilledRules", "shockedRules", "cursedRules"
    };

    public sealed class Status
    {
        public float Damage = 1f;
        public float Duration = 1f;
        public float Buildup = 1f;
        public float Threshold = 1f;
    }

    private readonly Status[] _status = new Status[Groups.Length];

    public float ArmorDivisor { get; private set; } = VanillaArmorDivisor;
    public float EnemyKnockback { get; private set; } = 1f;
    public float EnemyPoiseReset { get; private set; } = 1f;
    public float EnemyPoiseRegen { get; private set; } = 1f;

    public static GlobalRules Parse(Dictionary<string, object> data)
    {
        var groups = RuleJson.RequireObject(data, "groups");
        var rules = new GlobalRules();
        var divisor = RuleJson.Number(MiniJson.AsObject(MiniJson.Field(groups, "defenseRules")), "ArmorDefenseDivisor");
        if (divisor >= 1f) rules.ArmorDivisor = divisor.Value;
        var stagger = MiniJson.AsObject(MiniJson.Field(groups, "staggerMonsterRules"));
        rules.EnemyKnockback = RuleJson.Number(stagger, "Stagger_EnemyKnockbackRatio") ?? 1f;
        // Poise of zero would break again on every hit, so the reset keeps a little.
        var reset = RuleJson.Number(stagger, "Stagger_EnemyPoiseBreakResetRatio");
        if (reset >= 0.05f) rules.EnemyPoiseReset = reset.Value;
        rules.EnemyPoiseRegen = RuleJson.Number(stagger, "Stagger_EnemyPoiseRegenRatio") ?? 1f;
        for (var i = 0; i < Groups.Length; i++)
        {
            if (Groups[i] == null) continue;
            var group = MiniJson.AsObject(MiniJson.Field(groups, Groups[i]));
            if (group == null) continue;
            var status = new Status();
            status.Damage = RuleJson.Number(group, "DamageRatio") ?? 1f;
            status.Buildup = RuleJson.Number(group, "BuildupRatio") ?? 1f;
            status.Threshold = RuleJson.Number(group, "ThresholdRatio") ?? 1f;
            // A zero duration would divide by zero in the buff update.
            var duration = RuleJson.Number(group, "DurationRatio");
            if (duration >= 0.05f) status.Duration = duration.Value;
            rules._status[i] = status;
        }
        return rules;
    }

    public Status For(int buff) => buff >= 0 && buff < _status.Length ? _status[buff] : null;
}
