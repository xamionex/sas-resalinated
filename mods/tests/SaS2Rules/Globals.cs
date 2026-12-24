using SaS2Resalter;

internal static partial class Program
{
    private static void GlobalTests()
    {
        var rules = GlobalRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"groups\":{\"defenseRules\":{\"ArmorDefenseDivisor\":0},\"poisonRules\":{\"DamageRatio\":2,\"DurationRatio\":0}}}")));
        Check(rules.ArmorDivisor == 100f, "divisor below one ignored");
        Check(rules.For(1).Damage == 2f && rules.For(1).Duration == 1f, "poison ratios");
        Check(rules.For(2) == null && rules.For(9) == null && rules.For(40) == null, "unconfigured buffs");
    }
}
