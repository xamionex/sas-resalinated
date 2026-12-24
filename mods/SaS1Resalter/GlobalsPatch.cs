using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using ProjectTower.character;

namespace SaS1Resalter
{
    /// <summary>
    /// Global combat rules from rules/globals.json that map onto vanilla formulas. Defense and
    /// poise divisors replace the vanilla 200 and 40 constants. The remaining groups are loaded
    /// and exposed through RulesLibrary for the damage and buff hooks.
    /// </summary>
    [HarmonyPatch]
    public static class GlobalsPatch
    {
        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetShieldAdjustedPoise))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> GetShieldAdjustedPoiseTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.ReplaceFloatWithGetter(
                instructions,
                40f,
                AccessTools.Method(typeof(RulesAccess), nameof(RulesAccess.PoiseDivisor)),
                3
            );
        }
    }
}
