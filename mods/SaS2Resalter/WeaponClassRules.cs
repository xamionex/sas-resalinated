using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>Stamina cost and poise damage per weapon class from rules/weaponclasses.json.</summary>
public sealed class WeaponClassRules
{
    public const int Unarmed = -1;

    private readonly Dictionary<string, float> _weaponStamina = new();
    private readonly Dictionary<string, float> _weaponPoise = new();
    private readonly Dictionary<string, float> _rangedStamina = new();

    public static WeaponClassRules Parse(Dictionary<string, object> data)
    {
        var rules = new WeaponClassRules();
        foreach (var pair in RuleJson.RequireObject(data, "weapons"))
        {
            var entry = MiniJson.AsObject(pair.Value);
            var stamina = RuleJson.Number(entry, "stamina_cost");
            if (stamina.HasValue) rules._weaponStamina[pair.Key] = stamina.Value;
            var poise = RuleJson.Number(entry, "poise_damage");
            if (poise.HasValue) rules._weaponPoise[pair.Key] = poise.Value;
        }
        foreach (var pair in RuleJson.RequireObject(data, "ranged"))
        {
            var stamina = RuleJson.Number(MiniJson.AsObject(pair.Value), "stamina_cost");
            if (stamina.HasValue) rules._rangedStamina[pair.Key] = stamina.Value;
        }
        return rules;
    }

    private static string Key(int subtype) => subtype == Unarmed ? "unarmed" : subtype.ToString();

    private static float? Get(Dictionary<string, float> table, int subtype)
    {
        return table.TryGetValue(Key(subtype), out var value) ? value : (float?)null;
    }

    public float? Stamina(int subtype) => Get(_weaponStamina, subtype);

    public float? Poise(int subtype) => Get(_weaponPoise, subtype);

    public float? RangedStamina(int subtype) => Get(_rangedStamina, subtype);

    /// <summary>Poise base of PlayerEquipment.GetMeleeAtkPoise before artifact and flag multipliers.</summary>
    public static float VanillaPoise(int subtype)
    {
        switch (subtype)
        {
            case Unarmed: return 8f;
            case 1: case 7: return 6f;
            case 2: case 20: return 11f;
            case 3: return 12f;
            case 4: return 16f;
            case 5: return 14f;
            case 6: case 14: case 22: case 8: case 15: case 18: return 15f;
            case 9: return 8f;
            case 10: return 9f;
            case 13: case 16: return 13f;
            default: return 10f;
        }
    }
}
