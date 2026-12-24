using System;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.character;
using ProjectMage.hit;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Own stamina cost, poise damage, speed and reach of single weapons.</summary>
[HarmonyPatch]
public static class WeaponStatsPatch
{
    private const int RangedSlot = 6;
    private const int ReachField = 11;

    private static readonly string[] RangedBases =
        { "tdagger", "crossbow", "flint", "bow", "arb", "rifle", "taxe", "channel", "rthrow" };

    private static readonly System.Collections.Generic.HashSet<string> RangedAnims = BuildRangedAnims();

    private static System.Collections.Generic.HashSet<string> BuildRangedAnims()
    {
        var names = new System.Collections.Generic.HashSet<string>(StringComparer.Ordinal);
        foreach (var name in RangedBases)
        foreach (var prefix in new[] { "", "f" })
        foreach (var suffix in new[] { "", "in", "atk" })
            names.Add(prefix + name + suffix);
        return names;
    }

    private static LootDef Loot(PlayerEquipment equipment, int slot)
    {
        var index = equipment.equippedItem[slot];
        if (index < 0 || index >= equipment.invItem.Count) return null;
        var loot = equipment.invItem[index].lootIdx;
        return loot >= 0 && loot < LootCatalog.lootDef.Count ? LootCatalog.lootDef[loot] : null;
    }

    private static ItemBonusRules.WeaponStats Stats(PlayerEquipment equipment, int slot, out LootDef loot)
    {
        loot = null;
        var rules = RuleStore.ItemBonuses;
        if (rules == null || !rules.HasWeaponStats || equipment?.equippedItem == null) return null;
        loot = Loot(equipment, slot);
        return loot == null ? null : rules.Weapon(loot.name);
    }

    private static ItemBonusRules.WeaponStats Held(PlayerEquipment equipment, out LootDef loot)
    {
        loot = null;
        return equipment?.equippedItem == null ? null : Stats(equipment, equipment.GetWeaponSlotIdx(), out loot);
    }

    // Runs after the weapon class override, so the value of the single weapon wins.
    [HarmonyPatch(typeof(PlayerEquipment), "GetEquipmentStamina")]
    [HarmonyPostfix]
    [HarmonyPriority(Priority.Last)]
    private static void Stamina(PlayerEquipment __instance, ref float __result)
    {
        var value = Held(__instance, out _)?.Stamina;
        if (value.HasValue) __result = value.Value;
    }

    [HarmonyPatch(typeof(PlayerEquipment), "GetRangedStamina")]
    [HarmonyPostfix]
    [HarmonyPriority(Priority.Last)]
    private static void RangedStamina(PlayerEquipment __instance, ref float __result)
    {
        var value = Stats(__instance, RangedSlot, out _)?.Stamina;
        if (value.HasValue) __result = value.Value;
    }

    [HarmonyPatch(typeof(PlayerEquipment), "GetMeleeAtkPoise")]
    [HarmonyPostfix]
    [HarmonyPriority(Priority.Last)]
    private static void Poise(PlayerEquipment __instance, ref float __result)
    {
        var value = Held(__instance, out var loot)?.Poise;
        if (!value.HasValue) return;
        // Scale from the class value, so the artifact and weapon flag multipliers still apply.
        var basis = RuleStore.WeaponClasses?.Poise(loot.subType) ?? WeaponClassRules.VanillaPoise(loot.subType);
        if (basis > 0f) __result *= value.Value / basis;
    }

    [HarmonyPatch(typeof(PlayerEquipment), "GetArtifactVal")]
    [HarmonyPostfix]
    [HarmonyPriority(Priority.Last)]
    private static void Reach(PlayerEquipment __instance, int field, ref float __result)
    {
        if (field != ReachField) return;
        var value = Held(__instance, out _)?.Reach;
        // The game reads this field as a percentage added to 1.
        if (value.HasValue) __result = (1f + __result * 0.01f) * value.Value * 100f - 100f;
    }

    [HarmonyPatch(typeof(CharUpdate), "GetAcceleratedAnimation")]
    [HarmonyPostfix]
    private static void Speed(CharUpdate __instance, ref float __result)
    {
        var rules = RuleStore.ItemBonuses;
        if (rules == null || !rules.HasWeaponStats) return;
        var character = CharacterRef(__instance);
        if (character == null || character.playerIdx < 0) return;
        var equipment = PlayerMgr.player[character.playerIdx]?.equipment;
        if (equipment?.equippedItem == null) return;
        var name = character.anim.animName;
        float? speed = null;
        if (RangedAnims.Contains(name)) speed = Stats(equipment, RangedSlot, out _)?.AttackSpeed;
        else if (name.EndsWith("magic", StringComparison.Ordinal)) speed = Held(equipment, out _)?.CastSpeed;
        else if (name.EndsWith("rollatk", StringComparison.Ordinal) ||
                 name.EndsWith("rollattack", StringComparison.Ordinal) ||
                 PlayerMgr.player[character.playerIdx].equipment.anim.IsAttacking(character))
            speed = Held(equipment, out _)?.AttackSpeed;
        if (speed.HasValue) __result *= speed.Value;
    }

    // The game sets the block animation of a parry here, so the attack has to start after it.
    // Only the machine of the parrying player gets this far with that player.
    [HarmonyPatch(typeof(HitManager), nameof(HitManager.Block))]
    [HarmonyPostfix]
    private static void AttackOnParry(Character targ, int block)
    {
        if (block is not (3 or 4) || targ == null || targ.playerIdx < 0) return;
        var player = PlayerMgr.player[targ.playerIdx];
        if (player == null || !player.isLocal || Held(player.equipment, out _)?.AttackOnParry != true) return;
        player.equipment.anim.SetAttack(targ);
    }

    private static readonly AccessTools.FieldRef<CharUpdate, Character> CharacterRef =
        AccessTools.FieldRefAccess<CharUpdate, Character>("character");
}
