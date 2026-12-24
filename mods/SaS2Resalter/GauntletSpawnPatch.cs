using System;
using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using ProjectMage.gamestate.arenastate;

namespace SaS2Resalter;

/// <summary>Applies the gauntlet part of rules/magespawns.json to the shuffled mage list of a run.</summary>
[HarmonyPatch]
public static class GauntletSpawnPatch
{
    /// <summary>The game does not open the gauntlet with fewer mages.</summary>
    private const int MinMages = 3;

    private static readonly Random Random = new();

    /// <summary>
    /// The list is made when the gauntlet menu opens, when a run starts, and again when a run used up all of its mages.
    /// </summary>
    [HarmonyPatch(typeof(GauntletMgr), nameof(GauntletMgr.CreateList))]
    [HarmonyPostfix]
    private static void CreateList_Postfix(GauntletMgr __instance)
    {
        var rules = RuleStore.MageSpawns;
        if (rules == null) return;
        var pool = BuildPool(rules, __instance.monsters);
        if (pool.Count < MinMages)
        {
            RuleStore.Log?.Invoke("[MageSpawns] The gauntlet needs at least " + MinMages + " mages, using the vanilla ones.");
            pool = __instance.monsters;
        }
        FixRounds(rules, pool, __instance.startTier, __instance.currentTier - __instance.startTier);
        __instance.monsters = pool;
    }

    private static List<string> BuildPool(MageSpawnRules rules, List<string> vanilla)
    {
        var pool = new List<string>();
        foreach (var name in vanilla)
        {
            if (!rules.GauntletPool.TryGetValue(name, out var entry)) pool.Add(name);
            else if (!entry.Off) pool.Add(Replacement(name, entry));
        }
        foreach (var pair in rules.GauntletPool)
            if (pair.Value.Always && !pair.Value.Off && !vanilla.Contains(pair.Key)) Insert(pool, Replacement(pair.Key, pair.Value));
        foreach (var name in rules.GauntletExtra) Insert(pool, name);
        return pool;
    }

    private static string Replacement(string vanilla, MageSpawnRules.GauntletMage entry)
    {
        return entry.Mage != null && Known(entry.Mage) ? entry.Mage : vanilla;
    }

    private static bool Known(string name)
    {
        if (MageSpawnPatch.IsMage(name)) return true;
        RuleStore.Log?.Invoke("[MageSpawns] Gauntlet: " + name + " is missing or has no Mage flag, ignoring it.");
        return false;
    }

    private static void Insert(List<string> pool, string name)
    {
        if (Known(name)) pool.Insert(Random.Next(pool.Count + 1), name);
    }

    /// <summary>Put the fixed mages at their place. A mage that is already in the list moves there, so it does not fight twice.</summary>
    /// <param name="done">Rounds that were spawned before this list was made.</param>
    private static void FixRounds(MageSpawnRules rules, List<string> pool, int startTier, int done)
    {
        if (!rules.GauntletRounds.TryGetValue(startTier, out var rounds)) return;
        var settled = new HashSet<int>();
        foreach (var round in rounds.OrderBy(r => r.Key))
        {
            var index = round.Key - done;
            if (index < 0 || index >= pool.Count || !Known(round.Value)) continue;
            var from = Enumerable.Range(0, pool.Count).Where(i => pool[i] == round.Value && !settled.Contains(i)).DefaultIfEmpty(-1).First();
            if (from >= 0) pool[from] = pool[index];
            pool[index] = round.Value;
            settled.Add(index);
        }
    }

    /// <summary>The vanilla mage a gauntlet mage stands in for, or null.</summary>
    public static string Replaced(string mage)
    {
        return RuleStore.MageSpawns?.GauntletPool.FirstOrDefault(p => p.Value.Mage == mage).Key;
    }
}
