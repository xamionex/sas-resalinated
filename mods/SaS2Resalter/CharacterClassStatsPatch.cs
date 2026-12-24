using System;
using Bestiary.cosmetics;
using HarmonyLib;
using ProjectMage;
using ProjectMage.player;
using ProjectMage.player.save;

namespace SaS2Resalter;

/// <summary>
/// Applies edited class starting stats as base stats. The base game recomputes stats from the
/// skill tree in UpdateStats and ignores CosmeticClass.stat, so the configured class stats are
/// added as a delta over the default base of 5. Loaded saves are refreshed after their cosmetic
/// class index is copied to the player.
/// </summary>
[HarmonyPatch]
public static class CharacterClassStatsPatch
{
    private static readonly AccessTools.FieldRef<PlayerStats, Player> PlayerRef =
        AccessTools.FieldRefAccess<PlayerStats, Player>("p");

    [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.UpdateStats))]
    [HarmonyPostfix]
    private static void UpdateStatsPostfix(PlayerStats __instance)
    {
        try
        {
            CharacterClassStatsPatch.ApplyClassStats(__instance);
        }
        catch (Exception ex)
        {
            Plugin.Instance?.Log?.LogWarning("[CharClass] Stats patch failed: " + ex.Message);
        }
    }

    [HarmonyPatch(typeof(PlayerSave), "CopyToPlayer")]
    [HarmonyPostfix]
    private static void CopyToPlayerPostfix(Player p)
    {
        if (p?.stats == null) return;
        try
        {
            p.stats.UpdateStats();
        }
        catch (Exception ex)
        {
            Plugin.Instance?.Log?.LogWarning("[CharClass] Stats refresh failed: " + ex.Message);
        }
    }

    internal static void ApplyClassStats(PlayerStats stats)
    {
        var player = PlayerRef(stats);
        if (player == null || player.cosmetic == null || player.cosmetic.Length <= 8) return;
        int classIndex = player.cosmetic[8];
        int[] configured;
        if (!CharacterClassLibrary.TryGetConfiguredStats(classIndex, out configured)) return;
        int count = Math.Min(stats.stat.Length, configured.Length);
        for (int i = 0; i < count; i++)
        {
            stats.stat[i] += configured[i] - 5;
        }
    }
}
