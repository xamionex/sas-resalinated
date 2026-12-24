using System;
using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>
/// Item bonuses from the affix lists of item_ext.json, keyed by internal item name.
/// Indices 0 to 34 are the game's artifact stats, the ones after them are stats artifacts do not cover.
/// </summary>
public sealed class ItemBonusRules
{
    public const int ArtifactFields = 35;
    public const int HealthMult = 35;
    public const int FocusMult = 36;
    public const int StaminaMult = 37;
    public const int EquipLoad = 38;
    public const int RunSpeedMult = 39;
    public const int RunSpeedAdd = 40;
    public const int FallReduction = 41;
    public const int NoFallDeath = 42;
    public const int ParryDuration = 43;
    public const int HealthRegen = 44;
    public const int FocusRegen = 45;
    public const int StaminaRegen = 46;
    public const int ThornsBlock = 47;
    public const int ThornsGetHit = 48;
    public const int AttackSlide = 49;
    private const int TriggerBase = 50;
    private const int GainCount = 10;

    public enum Trigger
    {
        Hit,
        Kill,
        Parry,
        Block,
        GetHit
    }

    /// <summary>What a trigger gives. The percent gains are a fraction of the damage dealt.</summary>
    public enum Gain
    {
        Health,
        Focus,
        Stamina,
        Salt,
        Silver,
        HealthPercent,
        FocusPercent,
        StaminaPercent,
        EnemyPoison,
        SelfPoison
    }

    public static int Field(Trigger trigger, Gain gain) => TriggerBase + (int)trigger * GainCount + (int)gain;

    public const int VariationPercentPlus = TriggerBase + 5 * GainCount;
    public const int VariationPercentMinus = VariationPercentPlus + 1;
    public const int VariationFlatPlus = VariationPercentPlus + 2;
    public const int VariationFlatMinus = VariationPercentPlus + 3;
    public const int FieldCount = VariationPercentPlus + 4;

    /// <summary>Damage of one hit, rolled evenly between the limits. The two rolls are in the range 0 to 1.</summary>
    public static double Vary(double damage, double percentPlus, double percentMinus, double flatPlus,
        double flatMinus, double percentRoll, double flatRoll)
    {
        var factor = 1.0 - percentMinus + (percentPlus + percentMinus) * percentRoll;
        var flat = -flatMinus + (flatPlus + flatMinus) * flatRoll;
        return Math.Max(0.0, damage * factor + flat);
    }

    public readonly struct Target
    {
        public readonly float Scale;
        public readonly int[] Fields;

        public Target(float scale, params int[] fields)
        {
            Scale = scale;
            Fields = fields;
        }
    }

    // MULT_ and CHANCE_ values are fractions, the game's artifact stats are percentages.
    private static Target Flat(params int[] fields) => new(1f, fields);
    private static Target Percent(params int[] fields) => new(100f, fields);

    private static Dictionary<string, Target> BuildTargets()
    {
        var targets = new Dictionary<string, Target>(PassiveTargets, StringComparer.Ordinal);
        foreach (Trigger trigger in Enum.GetValues(typeof(Trigger)))
        {
            var suffix = trigger.ToString().ToUpperInvariant();
            void Add(string id, Gain gain) => targets.Add(id, Flat(Field(trigger, gain)));
            Add("ADD_HP_" + suffix, Gain.Health);
            Add("ADD_MP_" + suffix, Gain.Focus);
            Add("ADD_SP_" + suffix, Gain.Stamina);
            Add("ADD_SALT_" + suffix, Gain.Salt);
            Add("ADD_GOLD_" + suffix, Gain.Silver);
            if (trigger == Trigger.Hit)
            {
                Add("ADD_HP_HIT_PERCENT", Gain.HealthPercent);
                Add("ADD_MP_HIT_PERCENT", Gain.FocusPercent);
                Add("ADD_SP_HIT_PERCENT", Gain.StaminaPercent);
                Add("ADD_POISON_BUILDUP_HIT", Gain.EnemyPoison);
            }
            else if (trigger != Trigger.Kill)
            {
                Add("ADD_POISON_" + suffix, Gain.EnemyPoison);
            }

            if (trigger is Trigger.Hit or Trigger.Kill or Trigger.Block) Add("ADD_PLAYER_POISON_" + suffix, Gain.SelfPoison);
        }

        return targets;
    }

    private static readonly Dictionary<string, Target> PassiveTargets = new(StringComparer.Ordinal)
    {
        { "MULT_DAM_VAR_PLUS", Flat(VariationPercentPlus) },
        { "MULT_DAM_VAR_MINUS", Flat(VariationPercentMinus) },
        { "ADD_DAM_VAR_PLUS", Flat(VariationFlatPlus) },
        { "ADD_DAM_VAR_MINUS", Flat(VariationFlatMinus) },
        { "MULT_RUNSPEED", Flat(RunSpeedMult) },
        { "ADD_RUNSPEED", Flat(RunSpeedAdd) },
        { "MULT_FALL_DAMAGE_REDUCT", Flat(FallReduction) },
        { "ON_FALL_NO_DEATH", Flat(NoFallDeath) },
        { "MULT_PARRY_DURATION", Flat(ParryDuration) },
        { "ADD_HP_REGEN", Flat(HealthRegen) },
        { "ADD_MP_REGEN", Flat(FocusRegen) },
        { "ADD_SP_REGEN", Flat(StaminaRegen) },
        { "MULT_THORNS_BLOCK", Flat(ThornsBlock) },
        { "MULT_THORNS_GETHIT", Flat(ThornsGetHit) },
        { "ADD_MAX_HP", Flat(13) },
        { "ADD_MAX_MP", Flat(14) },
        { "ADD_MAX_SP", Flat(15) },
        { "MULT_MAX_HP", Flat(HealthMult) },
        { "MULT_MAX_MP", Flat(FocusMult) },
        { "MULT_MAX_SP", Flat(StaminaMult) },
        { "ADD_EQUIP_LOAD", Flat(EquipLoad) },
        { "ADD_STAGGER_DEF", Flat(25) },
        { "ADD_PHYS_DEF", Flat(18) },
        { "ADD_FIRE_DEF", Flat(19) },
        { "ADD_COLD_DEF", Flat(20) },
        { "ADD_POISON_DEF", Flat(21) },
        { "ADD_LIGHT_DEF", Flat(22) },
        { "ADD_DARK_DEF", Flat(23) },
        { "ADD_ELEM_DEF", Flat(19, 20, 22, 23) },
        { "ADD_ALL_DEF", Flat(18, 19, 20, 21, 22, 23) },
        { "ADD_MORE_ITEMS", Flat(28) },
        { "MULT_ALL_TYPE_ATK", Percent(0, 26, 34) },
        { "MULT_MELEE_ATK_DAM", Percent(0) },
        { "MULT_RANGED_ATK_DAM", Percent(26) },
        { "MULT_RUNIC_ATK_DAM", Percent(34) },
        { "MULT_ALCHEMY_DAM", Percent(33) },
        { "MULT_ATK_SPEED", Percent(1) },
        { "MULT_ATK_SLIDE", Flat(AttackSlide) },
        { "MULT_STAGGER_ATK", Percent(2) },
        { "MULT_STAM_COST", new Target(-100f, 3) },
        { "MULT_DAM_VS_MAGES", Percent(4) },
        { "MULT_DAM_VS_MINIONS", Percent(5) },
        { "MULT_DAM_VS_UNDEAD", Percent(6) },
        { "MULT_DAM_VS_MOBS", Percent(7) },
        { "MULT_DAM_VS_GUARDIANS", Percent(8) },
        { "MULT_DAM_VS_HAZEBURNT", Percent(9) },
        { "MULT_DAM_VS_PLAYERS", Percent(12) },
        { "MULT_RAGE_GAIN", Percent(10) },
        { "MULT_MELEE_ATK_REACH", Percent(11) },
        { "MULT_DAM_REDUCTION", Percent(16) },
        { "MULT_SP_REGEN", Percent(17) },
        { "MULT_POISE_REGEN", Percent(24) },
        { "CHANCE_FREE_AMMO", Percent(27) },
        { "MULT_MORE_GOLD", Percent(29) },
        { "MULT_MORE_SALT", Percent(30) },
        { "MULT_SILVER_SAVE", Percent(31) },
        { "MULT_SALT_SAVE", Percent(32) },
    };

    // Declared after the table it copies, as static fields initialize in order.
    private static readonly Dictionary<string, Target> Targets = BuildTargets();

    private readonly Dictionary<string, BonusTable> _items = new(StringComparer.OrdinalIgnoreCase);
    private readonly HashSet<int> _used = new();

    public List<string> Errors { get; } = new();

    /// <summary>Own values of one weapon. Null keeps the game's value.</summary>
    public sealed class WeaponStats
    {
        public float? Stamina;
        public float? Poise;
        public float? AttackSpeed;
        public float? Reach;
        public float? CastSpeed;
        public bool AttackOnParry;
    }

    private readonly Dictionary<string, WeaponStats> _weapons = new(StringComparer.OrdinalIgnoreCase);

    public WeaponStats Weapon(string item) => item != null && _weapons.TryGetValue(item, out var stats) ? stats : null;

    public bool HasWeaponStats => _weapons.Count > 0;

    private static float? Number(Dictionary<string, object> fields, string key, float min, float max)
    {
        var value = MiniJson.Num(MiniJson.Field(fields, key), double.NaN);
        if (double.IsNaN(value)) return null;
        return (float)Math.Min(max, Math.Max(min, value));
    }

    public static IEnumerable<string> KnownIds => Targets.Keys;

    public static bool TryTarget(string id, out Target target) => Targets.TryGetValue(id, out target);

    private readonly Dictionary<string, string> _shots = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>The custom projectile an item fires instead of its own, or null.</summary>
    public string Shoots(string item) => item != null && _shots.TryGetValue(item, out var name) ? name : null;

    public BonusTable For(string item) => item != null && _items.TryGetValue(item, out var table) ? table : null;

    public bool Has(string item) => For(item) != null;

    public static ItemBonusRules Parse(Dictionary<string, object> data)
    {
        var rules = new ItemBonusRules();
        foreach (var pair in RuleJson.RequireObject(data, "items"))
        {
            var entry = MiniJson.AsObject(pair.Value);
            var fields = MiniJson.AsObject(MiniJson.Field(entry, "fields"));
            var stats = new WeaponStats
            {
                Stamina = Number(fields, "stamina_cost", 0f, 1000f),
                Poise = Number(fields, "poise_damage", 0f, 1000f),
                AttackSpeed = Number(fields, "attack_speed", 0.25f, 3f),
                Reach = Number(fields, "reach", 0.25f, 3f),
                CastSpeed = Number(fields, "cast_speed", 0.25f, 3f),
                AttackOnParry = MiniJson.Bool(MiniJson.Field(fields, "attack_on_parry")),
            };
            if (stats.AttackOnParry ||
                (stats.Stamina ?? stats.Poise ?? stats.AttackSpeed ?? stats.Reach ?? stats.CastSpeed).HasValue)
                rules._weapons[pair.Key] = stats;
            var shot = MiniJson.Str(MiniJson.Field(fields, "shoots"));
            if (shot.Length > 0) rules._shots[pair.Key] = shot;
            var rows = MiniJson.AsArray(MiniJson.Field(entry, "affixes"));
            var table = BonusTable.Parse(rows, pair.Key, rules.Errors);
            if (table.IsEmpty) continue;
            rules._items[pair.Key] = table;
            for (var field = 0; field < FieldCount; field++)
            {
                if (table.Uses(field)) rules._used.Add(field);
            }
        }

        return rules;
    }

    /// <summary>False when no item has a bonus for this field, so the caller can skip the work.</summary>
    public bool Uses(int field) => _used.Contains(field);

    /// <summary>What the named items add to one field, in the units of the game's stat.</summary>
    public float Total(List<string> items, int field, IDictionary<string, double> context)
    {
        var total = 0.0;
        foreach (var name in items) For(name)?.Sum(field, context, ref total);
        return BonusTable.Clamp(total);
    }

    /// <summary>Adds a bonus to a game stat without letting reductions pass 100 percent or multipliers drop below zero.</summary>
    public static float Apply(int field, float vanilla, float bonus)
    {
        if (bonus == 0f) return vanilla;
        var result = vanilla + bonus;
        switch (field)
        {
            case 3:
            case 16:
            case 31:
            case 32:
                return Math.Max(-100f, Math.Min(result, 100f));
            case 13:
            case 14:
            case 15:
            case 18:
            case 19:
            case 20:
            case 21:
            case 22:
            case 23:
            case 25:
            case 28:
                return result;
            default:
                return Math.Max(-100f, result);
        }
    }
}
