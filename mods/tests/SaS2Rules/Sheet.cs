using SaS2Resalter;

internal static partial class Program
{
    private static void SheetTests()
    {
        var rules = CharacterSheetRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"groups\":{\"charStats\":{\"health\":120,\"focus\":-1},\"deathRespawn\":{\"Death_XPLossRatio\":2}," +
            "\"fallDamage\":{\"fall_Divisor\":0},\"other\":{\"x\":1}}}")));
        Check(rules.Get("charStats.health") == 120f, "sheet value");
        Check(rules.Get("charStats.focus") == null, "negative ignored");
        Check(rules.Get("deathRespawn.Death_XPLossRatio") == null, "ratio above one ignored");
        Check(rules.Get("fallDamage.fall_Divisor") == null, "zero divisor ignored");
    }
}
