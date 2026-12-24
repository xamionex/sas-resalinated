using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Base health, stamina, focus, carry load and softcaps from the character sheet.</summary>
[HarmonyPatch]
public static class PlayerStatsPatch
{
    private static float Health() => RuleStore.SheetValue("charStats.health", 83f);
    private static float HealthPerVit() => RuleStore.SheetValue("scalingRules.healthPerVit", 2f);
    private static float Stamina() => RuleStore.SheetValue("charStats.stamina", 62f);
    private static float Focus() => RuleStore.SheetValue("charStats.focus", 10f);
    private static float Load() => RuleStore.SheetValue("charStats.equipload", 14f);
    private static float SoftcapRatio() => RuleStore.SheetValue("scalingRules.Stats_SoftcapRatio", 0.25f);

    private static MethodInfo Getter(string name) => AccessTools.Method(typeof(PlayerStatsPatch), name);

    [HarmonyPatch(typeof(PlayerStats), "GetMaxHP")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> MaxHp(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var result = ILPatch.Constant(code, 83f, 1, Getter(nameof(Health)), original);
        return ILPatch.Constant(result, 2f, 1, Getter(nameof(HealthPerVit)), original);
    }

    [HarmonyPatch(typeof(PlayerStats), "GetMaxStamina")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> MaxStamina(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 62f, 1, Getter(nameof(Stamina)), original);
    }

    // The second 10 is the talisman multiplier, only the first one is the base focus.
    [HarmonyPatch(typeof(PlayerStats), "GetMaxMP")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> MaxMp(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 10f, 2, Getter(nameof(Focus)), original, firstOnly: true);
    }

    [HarmonyPatch(typeof(PlayerStats), "GetCarryCapacity")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Carry(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 14f, 1, Getter(nameof(Load)), original);
    }

    [HarmonyPatch(typeof(PlayerStats), "GetSoftCappedStat", typeof(int), typeof(int), typeof(bool))]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> WeaponSoftcap(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 0.25f, 1, Getter(nameof(SoftcapRatio)), original);
    }

    [HarmonyPatch(typeof(PlayerStats), "GetSoftCappedStat", typeof(int), typeof(bool))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static bool SoftcapPrefix(PlayerStats __instance, int i, bool scaled, ref float __result)
    {
        if (RuleStore.Sheet == null) return true;
        var cap = RuleStore.SheetValue("scalingRules.Stats_Softcap", 40f);
        float stat = __instance.GetStat(i, scaled);
        __result = stat < cap ? stat : cap + (stat - cap) * SoftcapRatio();
        return false;
    }
}
