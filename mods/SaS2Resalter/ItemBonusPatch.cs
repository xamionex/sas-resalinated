using System;
using System.Collections.Generic;
using Chronicler.skilltree;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Adds the bonuses of worn items, the weapon in hand, used consumables, skill ranks and the character to the player's stats.</summary>
[HarmonyPatch]
public static class ItemBonusPatch
{
    // Armor, ranged weapon, talismans and artifacts. The weapon in hand is added separately.
    private static readonly int[] WornSlots = { 0, 1, 2, 3, 6, 7, 8, 9, 20, 22, 23, 24 };

    private static readonly AccessTools.FieldRef<PlayerEquipment, Player> PlayerRef =
        AccessTools.FieldRefAccess<PlayerEquipment, Player>("p");

    private static readonly AccessTools.FieldRef<PlayerStats, Player> StatsPlayerRef =
        AccessTools.FieldRefAccess<PlayerStats, Player>("p");

    private static readonly Func<PlayerEquipment, int> WeaponSlot =
        AccessTools.MethodDelegate<Func<PlayerEquipment, int>>(
            AccessTools.Method(typeof(PlayerEquipment), "GetWeaponSlotIdx"));

    [ThreadStatic] private static List<string> _names;

    private static bool _failed;

    /// <summary>False without any rules, so hooks can return at once.</summary>
    internal static bool Enabled =>
        RuleStore.ItemBonuses != null || RuleStore.Sheet?.Bonuses?.IsEmpty == false || RuleStore.SkillRanks != null;

    internal static bool Uses(int field) =>
        RuleStore.ItemBonuses?.Uses(field) == true || RuleStore.Sheet?.Bonuses?.Uses(field) == true ||
        RuleStore.SkillRanks?.Uses(field) == true;

    internal static float Bonus(Player player, int field)
    {
        if (player?.stats == null || !Uses(field)) return 0f;
        try
        {
            var context = BoostContext.For(player);
            if (context == null) return 0f;
            var total = 0.0;
            Worn(player, field, context, ref total);
            ItemBuffs.Sum(player, field, context, ref total);
            RuleStore.Sheet?.Bonuses?.Sum(field, context, ref total);
            Skills(player.stats, field, context, ref total);
            return BonusTable.Clamp(total);
        }
        catch (Exception ex)
        {
            if (!_failed) RuleStore.Log?.Invoke("[ItemBonus] " + ex);
            _failed = true;
            return 0f;
        }
    }

    private static void Worn(Player player, int field, IDictionary<string, double> context, ref double total)
    {
        var rules = RuleStore.ItemBonuses;
        var equipment = player.equipment;
        if (rules == null || !rules.Uses(field) || equipment?.equippedItem == null) return;
        var names = _names ??= new List<string>();
        names.Clear();
        foreach (var slot in WornSlots) Add(rules, names, Worn(equipment, slot));
        Add(rules, names, Worn(equipment, WeaponSlot(equipment)));
        total += rules.Total(names, field, context);
    }

    private static void Skills(PlayerStats stats, int field, IDictionary<string, double> context, ref double total)
    {
        var rules = RuleStore.SkillRanks;
        var unlocks = stats.treeUnlocks;
        var nodes = SkillTree.nodes;
        if (rules == null || !rules.Uses(field) || unlocks == null || nodes == null) return;
        var count = Math.Min(nodes.Length, unlocks.Length);
        for (var i = 0; i < count; i++)
        {
            var rank = unlocks[i];
            // A class start node counts as rank one without being bought.
            if (rank <= 0 && stats.classUnlocks != null && Array.IndexOf(stats.classUnlocks, i) >= 0) rank = 1;
            if (rank > 0 && nodes[i] != null) rules.Sum(nodes[i].name, nodes[i].ID, rank, field, context, ref total);
        }
    }

    // The game's own GetLoot hides a helmet that is set to not show, which must not remove its bonus.
    private static LootDef Worn(PlayerEquipment equipment, int slot)
    {
        var index = equipment.equippedItem[slot];
        if (index < 0 || index >= equipment.invItem.Count) return null;
        var loot = equipment.invItem[index].lootIdx;
        return loot >= 0 && loot < LootCatalog.lootDef.Count ? LootCatalog.lootDef[loot] : null;
    }

    // The same item worn twice counts once.
    private static void Add(ItemBonusRules rules, List<string> names, LootDef loot)
    {
        if (loot != null && rules.Has(loot.name) && !names.Contains(loot.name)) names.Add(loot.name);
    }

    // Runs after the artifact override, which replaces the value it receives.
    [HarmonyPatch(typeof(PlayerEquipment), "GetArtifactVal")]
    [HarmonyPostfix]
    [HarmonyPriority(Priority.Last)]
    // ReSharper disable once InconsistentNaming
    private static void ArtifactVal(PlayerEquipment __instance, int field, ref float __result)
    {
        if (!Enabled) return;
        __result = ItemBonusRules.Apply(field, __result, Bonus(PlayerRef(__instance), field));
    }

    [HarmonyPatch(typeof(PlayerStats), "GetMaxHP")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void MaxHealth(PlayerStats __instance, ref float __result) =>
        Multiply(__instance, ItemBonusRules.HealthMult, ref __result);

    [HarmonyPatch(typeof(PlayerStats), "GetMaxMP")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void MaxFocus(PlayerStats __instance, ref float __result) =>
        Multiply(__instance, ItemBonusRules.FocusMult, ref __result);

    [HarmonyPatch(typeof(PlayerStats), "GetMaxStamina")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void MaxStamina(PlayerStats __instance, ref float __result) =>
        Multiply(__instance, ItemBonusRules.StaminaMult, ref __result);

    [HarmonyPatch(typeof(PlayerStats), "GetCarryCapacity")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void CarryCapacity(PlayerStats __instance, ref float __result)
    {
        if (!Enabled) return;
        var bonus = Bonus(StatsPlayerRef(__instance), ItemBonusRules.EquipLoad);
        if (bonus != 0f) __result = Math.Max(1f, __result + bonus);
    }

    private static void Multiply(PlayerStats stats, int field, ref float result)
    {
        if (!Enabled) return;
        var bonus = Bonus(StatsPlayerRef(stats), field);
        if (bonus != 0f) result = Math.Max(1f, result * (1f + bonus));
    }
}
