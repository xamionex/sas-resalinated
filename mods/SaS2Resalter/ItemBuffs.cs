using System;
using System.Collections.Generic;
using HarmonyLib;
using ProjectMage.character;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>
/// A consumable with item_ext.json bonuses gives them to its user for the duration of its rows.
/// Using it again restarts the timer.
/// </summary>
[HarmonyPatch]
public static class ItemBuffs
{
    // Seconds left per item name, for each player of this machine.
    private static readonly Dictionary<Player, Dictionary<string, float>> Active = new();

    public static void Clear() => Active.Clear();

    public static void Start(Player player, string item, float seconds)
    {
        if (!Active.TryGetValue(player, out var buffs)) Active[player] = buffs = new Dictionary<string, float>();
        buffs[item] = seconds;
    }

    /// <summary>Runs the timers with the game, and drops them on death.</summary>
    public static void Tick(Player player, bool alive, float frameTime)
    {
        if (!Active.TryGetValue(player, out var buffs)) return;
        if (!alive)
        {
            Active.Remove(player);
            return;
        }

        foreach (var item in new List<string>(buffs.Keys))
        {
            var left = buffs[item] - frameTime;
            if (left > 0f) buffs[item] = left;
            else buffs.Remove(item);
        }

        if (buffs.Count == 0) Active.Remove(player);
    }

    public static void Sum(Player player, int field, IDictionary<string, double> context, ref double total)
    {
        var rules = RuleStore.ItemBonuses;
        if (rules == null || Active.Count == 0 || !Active.TryGetValue(player, out var buffs)) return;
        foreach (var item in buffs.Keys) rules.For(item)?.Sum(field, context, ref total);
    }

    [HarmonyPatch(typeof(CharUpdateAnim), nameof(CharUpdateAnim.UseItem))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static void Using(Character ___character, out KeyValuePair<Player, string> __state)
    {
        __state = default;
        try
        {
            var rules = RuleStore.ItemBonuses;
            if (rules == null || ___character == null || ___character.playerIdx < 0) return;
            var player = PlayerMgr.player[___character.playerIdx];
            if (!player.isLocal) return;
            var use = ConsumableScriptPatch.Held(___character);
            // The game does nothing when the use cost cannot be paid.
            if (use != null && rules.Has(use.Def.name) && ConsumableScriptPatch.CostSlot(use) != -2)
                __state = new KeyValuePair<Player, string>(player, use.Def.name);
        }
        catch (Exception ex)
        {
            RuleStore.Log?.Invoke("[ItemBonus] " + ex);
        }
    }

    [HarmonyPatch(typeof(CharUpdateAnim), nameof(CharUpdateAnim.UseItem))]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void Used(KeyValuePair<Player, string> __state)
    {
        if (__state.Key == null) return;
        var table = RuleStore.ItemBonuses?.For(__state.Value);
        var context = BoostContext.For(__state.Key);
        if (table != null && context != null) Start(__state.Key, __state.Value, table.Duration(context));
    }
}
