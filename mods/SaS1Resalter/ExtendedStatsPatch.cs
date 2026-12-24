using System;
using HarmonyLib;
using ProjectTower.player;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    /// <summary>
    /// Keeps the extended Vitality (node type 33) and Luck (node type 34) stats in the runtime
    /// PlayerStats.stat array. The save format stores only tree and class unlocks, so the array
    /// is rebuilt by UpdateStats on load and no save bytes change. Charsheet formulas for health
    /// per Vitality and drop rate per Luck belong to the later rules layer.
    /// </summary>
    [HarmonyPatch]
    public static class ExtendedStatsPatch
    {
        private const int BaseStat = 5;
        private const int TypeVit = 33;
        private const int TypeLuck = 34;
        private const int StatCount = 8;

        [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.Reset))]
        [HarmonyPostfix]
        private static void ResetPostfix(PlayerStats __instance)
        {
            GrowStats(__instance, 10);
        }

        [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.UpdateStats))]
        [HarmonyPostfix]
        private static void UpdateStatsPostfix(PlayerStats __instance)
        {
            if (__instance == null) return;
            GrowStats(__instance, BaseStat);

            int vit = 0;
            int luck = 0;
            var nodes = SkillTree.nodes;
            var unlocks = __instance.treeUnlocks;
            if (nodes != null && unlocks != null)
            {
                int count = Math.Min(nodes.Length, unlocks.Length);
                for (int i = 0; i < count; i++)
                {
                    var node = nodes[i];
                    if (node == null || node.img < 0) continue;
                    if (node.type != TypeVit && node.type != TypeLuck) continue;
                    bool unlocked = unlocks[i] > 0 || IsClassUnlock(__instance, i);
                    if (!unlocked) continue;
                    int add = node.value > 1 ? node.value : unlocks[i];
                    if (node.type == TypeVit) vit += add;
                    else luck += add;
                }
            }

            __instance.stat[6] = BaseStat + vit;
            __instance.stat[7] = BaseStat + luck;
        }

        private static bool IsClassUnlock(PlayerStats stats, int index)
        {
            var unlocks = stats.classUnlocks;
            if (unlocks == null) return false;
            for (int i = 0; i < unlocks.Length; i++)
            {
                if (unlocks[i] == index) return true;
            }
            return false;
        }

        private static void GrowStats(PlayerStats stats, int fill)
        {
            if (stats == null) return;
            var current = stats.stat;
            if (current != null && current.Length >= StatCount) return;
            var grown = new int[StatCount];
            int copy = current == null ? 0 : Math.Min(current.Length, grown.Length);
            for (int i = 0; i < copy; i++)
            {
                grown[i] = current[i];
            }
            for (int i = copy; i < grown.Length; i++)
            {
                grown[i] = fill;
            }
            stats.stat = grown;
        }
    }
}
