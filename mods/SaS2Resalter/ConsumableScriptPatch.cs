using System;
using HarmonyLib;
using LootHero.loot;
using Common;
using ProjectMage.character;
using ProjectMage.player;
using ProjectMage.player.menu;
using ProjectMage.player.menu.levels;

namespace SaS2Resalter;

/// <summary>
/// Runs a bound script when a consumable takes effect. CharUpdateAnim.UseItem is the effect frame
/// of eating, drinking and similar animations; thrown items and ammunition do not reach it.
/// </summary>
[HarmonyPatch]
public static class ConsumableScriptPatch
{
    private const int TypeConsumable = 3;
    private const int FieldHasUseCost = 40;
    private const int FieldUseCost = 41;
    private const int UseCostSlot = 21;
    private const int ChoiceScreen = 11;

    /// <summary>The bound item of one use, captured before the game removes anything.</summary>
    public sealed class Use
    {
        public PlayerEquipment Equipment;
        public LootDef Def;
        public int Slot;
        public ConsumableScriptRules.Binding Binding;
    }

    private static readonly Action<PlayerEquipment, int, int> RemoveItem =
        AccessTools.MethodDelegate<Action<PlayerEquipment, int, int>>(
            AccessTools.Method(typeof(PlayerEquipment), "RemoveItem", new[] { typeof(int), typeof(int) }));

    [HarmonyPatch(typeof(CharUpdateAnim), nameof(CharUpdateAnim.UseItem))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static bool Prefix(Character ___character, out Use __state)
    {
        __state = null;
        try
        {
            var use = Find(___character);
            if (use == null || !HasScript(use.Def.name)) return true;
            if (!use.Binding.Replace)
            {
                // The game does nothing when the use cost cannot be paid.
                if (CostSlot(use) != -2) __state = use;
                return true;
            }

            var cost = CostSlot(use);
            if (cost == -2) return false;
            if (cost >= 0) RemoveItem(use.Equipment, cost, use.Def.lootField[FieldUseCost].iData);
            // Paying can shift the inventory, so look the item up again.
            if (!use.Binding.Keep)
            {
                var again = Find(___character);
                if (again != null && again.Def == use.Def) RemoveItem(again.Equipment, again.Slot, 1);
            }
            Run(___character, use.Def.name);
            return false;
        }
        catch (Exception ex)
        {
            Plugin.Instance?.Log.LogError("[ConsumableScript] " + ex);
            return true;
        }
    }

    [HarmonyPatch(typeof(CharUpdateAnim), nameof(CharUpdateAnim.UseItem))]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void Postfix(Character ___character, Use __state)
    {
        if (__state == null) return;
        try
        {
            Run(___character, __state.Def.name);
        }
        catch (Exception ex)
        {
            Plugin.Instance?.Log.LogError("[ConsumableScript] " + ex);
        }
    }

    private static Use Find(Character c)
    {
        var rules = RuleStore.Consumables;
        if (rules == null) return null;
        var use = Held(c);
        if (use == null) return null;
        use.Binding = rules.For(use.Def.name);
        return use.Binding == null ? null : use;
    }

    /// <summary>The consumable being used, or null when there is none.</summary>
    internal static Use Held(Character c)
    {
        if (c == null || c.playerIdx < 0) return null;
        var player = PlayerMgr.player[c.playerIdx];
        var equipment = player.equipment;
        var slot = equipment.useItemIdx;
        var choice = player.menu == null ? null : (LevelChoice)player.menu.GetLevelByScreen(ChoiceScreen);
        if (choice != null && choice.reviveIdx > -1) slot = choice.reviveIdx;
        if (slot < 0 || slot >= equipment.invItem.Count) return null;
        var def = LootCatalog.lootDef[equipment.invItem[slot].lootIdx];
        if (def.type != TypeConsumable || equipment.invItem[slot].count < 1) return null;
        return new Use { Equipment = equipment, Def = def, Slot = slot };
    }

    /// <summary>Slot that pays the use cost, -1 when free, -2 when it cannot be paid.</summary>
    internal static int CostSlot(Use use)
    {
        if (!use.Def.lootField[FieldHasUseCost].bData) return -1;
        var slot = use.Equipment.equippedItem[UseCostSlot];
        var enough = slot > -1 && use.Equipment.invItem[slot].count >= use.Def.lootField[FieldUseCost].iData;
        return enough ? slot : -2;
    }

    private static bool HasScript(string item)
    {
        return SpellScriptLibrary.GetGraphScript(item) != null || SpellScriptLibrary.GetScript(item) != null;
    }

    private static void Run(Character c, string item)
    {
        var graph = SpellScriptLibrary.GetGraphScript(item);
        var legacy = graph == null ? SpellScriptLibrary.GetScript(item) : null;
        var cast = SpellEventPatch.BeginCast(c, graph, legacy);
        var host = new SaS2SpellHost(c, null, Vector2.Zero, Vector2.Zero, cast);
        try
        {
            SpellEventPatch.RunEvent(cast, () =>
            {
                if (graph != null)
                    new GraphVm(graph, host).RunEvent("cast");
                else
                    new ScriptVm(legacy, host).RunEvent("cast");
            });
        }
        catch
        {
            SpellEventPatch.Remove(cast);
            throw;
        }
    }
}
