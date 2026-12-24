using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;
using Chronicler.skilltree;
using HarmonyLib;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>
/// Max rank of stat nodes. The save stores the rank as an int and the game already counts and
/// draws ranks above its own limit, so saves stay usable without the mod.
/// </summary>
[HarmonyPatch]
public static class SkillRankPatch
{
    private const int VanillaMax = 5;
    private const int LastStatType = 8;

    private static int? Override(SkillNode node)
    {
        if (node == null || node.type < 0 || node.type > LastStatType) return null;
        return RuleStore.SkillRanks?.Max(node.name, node.ID);
    }

    // The game adds the value of a node with a value above 1 only once, whatever its rank is.
    [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.UpdateStats))]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void UpdateStatsPostfix(PlayerStats __instance)
    {
        if (RuleStore.SkillRanks == null || SkillTree.nodes == null) return;
        for (var i = 0; i < SkillTree.nodes.Length && i < __instance.treeUnlocks.Length; i++)
        {
            var node = SkillTree.nodes[i];
            var rank = __instance.treeUnlocks[i];
            if (rank < 2 || node == null || node.value < 2) continue;
            if (Override(node) is { } max) __instance.stat[node.type] += node.value * (Math.Min(rank, max) - 1);
        }
    }

    private static int UnlockLimit(SkillNode node) => Override(node) ?? VanillaMax;

    private static int DisplayMax(SkillNode node) => Override(node) ?? node.max;

    private static int PipCount(SkillNode node) => Math.Min(Override(node) ?? VanillaMax, VanillaMax);

    private static MethodInfo Own(string name) => AccessTools.Method(typeof(SkillRankPatch), name);

    private static bool IsFive(CodeInstruction i) => i.opcode == OpCodes.Ldc_I4_5;

    [HarmonyPatch(typeof(SkillTree), nameof(SkillTree.GetCanUnlock))]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Limit(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var source = code.ToList();
        if (source.Count(IsFive) != 1)
        {
            RuleStore.Log?.Invoke("[Rules] Skill rank limit not found in GetCanUnlock. Keeping vanilla.");
            return source;
        }
        var index = source.FindIndex(IsFive);
        var load = new CodeInstruction(OpCodes.Ldarg_0);
        load.labels.AddRange(source[index].labels);
        source[index] = load;
        source.Insert(index + 1, new CodeInstruction(OpCodes.Call, Own(nameof(UnlockLimit))));
        return source;
    }

    // Rank pips below a node: how many the node shows and whether it shows any.
    [HarmonyPatch(typeof(SkillTreeDraw), "Draw")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Pips(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var source = code.ToList();
        var max = AccessTools.Field(typeof(SkillNode), "max");
        var maxAt = source.FindIndex(i => i.LoadsField(max));
        var bounds = Enumerable.Range(0, Math.Max(0, source.Count - 1))
            .Where(i => IsFive(source[i]) && (source[i + 1].opcode == OpCodes.Blt || source[i + 1].opcode == OpCodes.Blt_S))
            .ToList();
        if (maxAt < 1 || source.Count(i => i.LoadsField(max)) != 1 || bounds.Count != 1 || !source[maxAt - 1].IsLdloc())
        {
            RuleStore.Log?.Invoke("[Rules] Skill rank pips not found in SkillTreeDraw.Draw. Keeping vanilla.");
            return source;
        }

        var node = source[maxAt - 1];
        source[maxAt] = new CodeInstruction(OpCodes.Call, Own(nameof(DisplayMax))) { labels = source[maxAt].labels };
        var at = bounds[0];
        var load = new CodeInstruction(node.opcode, node.operand) { labels = source[at].labels };
        source[at] = load;
        source.Insert(at + 1, new CodeInstruction(OpCodes.Call, Own(nameof(PipCount))));
        return source;
    }
}
