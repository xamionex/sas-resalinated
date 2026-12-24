using HarmonyLib;
using ProjectMage.character.buffs;
using SaS2Resalter;

internal static partial class Program
{
    private static void GlobalCases(Harmony harmony)
    {
        Patch(harmony, typeof(GlobalRulesPatch));
        var fire = new CharBuff(2);
        float[] Set()
        {
            fire.duration = 0f;
            fire.SetBuff(10f, 4f, null, 0f);
            return new[] { fire.power, fire.duration };
        }

        var vanilla = Set();
        Check(vanilla[0] == 10f && vanilla[1] == 4f, "vanilla burn");
        Write("rules/globals.json", "{\"groups\":{\"burningRules\":{\"DamageRatio\":3,\"DurationRatio\":0.5}}}");
        var custom = Set();
        Check(custom[0] == 30f && custom[1] == 2f, "custom burn damage and duration");
        Delete("rules/globals.json");
        Check(Set()[0] == 10f, "vanilla burn restored");
    }
}
