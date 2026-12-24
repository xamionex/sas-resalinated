using HarmonyLib;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Replaces the inline thresholds of PlayerItem.ScalingToString when rules are loaded.</summary>
[HarmonyPatch]
public static class LetterScalingPatch
{
    [HarmonyPatch(typeof(PlayerItem), "ScalingToString")]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static bool ScalingToStringPrefix(float scaling, int scaleCount, ref string __result)
    {
        var rules = RuleStore.Letters;
        if (rules == null) return true;
        __result = rules.Letter(scaling, scaleCount);
        return false;
    }
}
