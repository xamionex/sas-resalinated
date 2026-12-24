using SaS2Resalter;

internal static partial class Program
{
    private static void WeaponClassTests()
    {
        var rules = WeaponClassRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"weapons\":{\"9\":{\"stamina_cost\":3},\"unarmed\":{\"poise_damage\":20},\"4\":{\"stamina_cost\":-1}},\"ranged\":{\"1\":{\"stamina_cost\":0}}}")));
        Check(rules.Stamina(9) == 3f && rules.Poise(9) == null, "partial weapon entry");
        Check(rules.Poise(WeaponClassRules.Unarmed) == 20f, "unarmed");
        Check(rules.Stamina(4) == null, "negative ignored");
        Check(rules.RangedStamina(1) == 0f && rules.RangedStamina(2) == null, "ranged");
    }
}
