using HarmonyLib;
using LootHero.loot;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Overrides the weapon subtype switches for stamina cost and poise damage.</summary>
[HarmonyPatch]
public static class WeaponClassPatch
{
    private const int RangedSlot = 6;

    /// <summary>Subtype of the item in a slot, or Unarmed when the slot is empty.</summary>
    private static int Subtype(PlayerEquipment equipment, int slot)
    {
        var index = equipment.equippedItem[slot];
        if (index < 0) return WeaponClassRules.Unarmed;
        return LootCatalog.lootDef[equipment.invItem[index].lootIdx].subType;
    }

    [HarmonyPatch(typeof(PlayerEquipment), "GetEquipmentStamina")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void StaminaPostfix(PlayerEquipment __instance, ref float __result)
    {
        var rules = RuleStore.WeaponClasses;
        if (rules == null) return;
        var value = rules.Stamina(Subtype(__instance, __instance.GetWeaponSlotIdx()));
        if (value.HasValue) __result = value.Value;
    }

    [HarmonyPatch(typeof(PlayerEquipment), "GetMeleeAtkPoise")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void PoisePostfix(PlayerEquipment __instance, ref float __result)
    {
        var rules = RuleStore.WeaponClasses;
        if (rules == null) return;
        var subtype = Subtype(__instance, __instance.GetWeaponSlotIdx());
        var value = rules.Poise(subtype);
        // Scale so the artifact and weapon flag multipliers still apply.
        if (value.HasValue) __result *= value.Value / WeaponClassRules.VanillaPoise(subtype);
    }

    [HarmonyPatch(typeof(PlayerEquipment), "GetRangedStamina")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void RangedStaminaPostfix(PlayerEquipment __instance, ref float __result)
    {
        var rules = RuleStore.WeaponClasses;
        if (rules == null) return;
        var subtype = Subtype(__instance, RangedSlot);
        if (subtype == WeaponClassRules.Unarmed) return;
        var value = rules.RangedStamina(subtype);
        if (value.HasValue) __result = value.Value;
    }
}
