using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.character;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Death losses and the sell price ratio.</summary>
[HarmonyPatch]
public static class PlayerLossPatch
{
    private static double SilverLoss() => RuleStore.SheetValue("deathRespawn.Death_SilverLossRatio", 0.5f);

    [HarmonyPatch(typeof(CharDeath), "Update")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Silver(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 0.5, 1, AccessTools.Method(typeof(PlayerLossPatch), nameof(SilverLoss)), original);
    }

    // Vanilla moves all experience (less the artifact reduction) into the pile.
    [HarmonyPatch(typeof(PlayerStats), "CreateXPPile")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void XpPostfix(PlayerStats __instance)
    {
        var rules = RuleStore.Sheet?.Get("deathRespawn.Death_XPLossRatio");
        if (rules == null) return;
        var vanillaLoss = __instance.droppedXP;
        var loss = (long)(vanillaLoss * (double)rules.Value);
        __instance.xp += vanillaLoss - loss;
        __instance.droppedXP = loss;
    }

    [HarmonyPatch(typeof(LootDef), "GetSellValue")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void SellPostfix(LootDef __instance, ref float __result)
    {
        var ratio = RuleStore.Sheet?.Get("shop.SellRatio");
        if (ratio == null) return;
        // Trade-in items have fixed values.
        var flags = __instance.flags;
        if (__instance.type == 3 && flags.Contains(47)
            && (flags.Contains(48) || flags.Contains(49) || flags.Contains(50))) return;
        __result = __instance.cost * ratio.Value;
    }
}
