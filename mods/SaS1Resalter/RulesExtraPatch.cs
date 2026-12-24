using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using Microsoft.Xna.Framework;
using MonsterEdit.monsters;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.hit;
using ProjectTower.particles;
using ProjectTower.player;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    internal static class RuleValues
    {
        public static RuleGroups Sheet
        {
            get { return RulesLibrary.CharacterSheet; }
        }

        public static RuleGroups Globals
        {
            get { return RulesLibrary.Globals; }
        }
    }

    /// <summary>Tracks whether the current HitDamage call is resolving blocked damage.</summary>
    internal static class HitDamageContext
    {
        [ThreadStatic]
        public static bool Blocked;

        public static bool StatusAllowed()
        {
            if (!Blocked) return true;
            var globals = RulesLibrary.Globals;
            if (globals.IsEmpty) return true;
            return globals.Bool("damageRules", "BuffsIgnoreBlock", true);
        }
    }

    /// <summary>Char sheet class skill stat toggle from skillTree.ClassSkillsGiveStats.</summary>
    [HarmonyPatch]
    public static class ClassSkillsRulePatch
    {
        [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.UpdateStats))]
        [HarmonyPostfix]
        private static void UpdateStatsPostfix(PlayerStats __instance)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || __instance == null || __instance.stat == null) return;
            if (sheet.Bool("skillTree", "ClassSkillsGiveStats", true)) return;
            var nodes = SkillTree.nodes;
            var classUnlocks = __instance.classUnlocks;
            if (nodes == null || classUnlocks == null) return;
            var unlocks = __instance.treeUnlocks;
            for (int i = 0; i < classUnlocks.Length; i++)
            {
                int idx = classUnlocks[i];
                if (idx < 0 || idx >= nodes.Length) continue;
                if (unlocks != null && idx < unlocks.Length && unlocks[idx] > 0) continue;
                var node = nodes[idx];
                if (node == null || node.img < 0) continue;
                int stat = StatIndexForNode(node, unlocks, idx);
                if (stat < 0 || stat >= __instance.stat.Length) continue;
                int amount = 0;
                if (node.type >= 17 && node.type <= 22)
                    amount = node.value > 1 ? node.value : (unlocks != null && idx < unlocks.Length ? unlocks[idx] : 0);
                else
                    amount = node.value;
                __instance.stat[stat] -= amount;
            }
        }

        private static int StatIndexForNode(SkillNode node, int[] unlocks, int idx)
        {
            switch (node.type)
            {
                case 0:
                case 1:
                case 2:
                case 6:
                case 7:
                case 8:
                case 17:
                    return 0;
                case 3:
                case 4:
                case 5:
                case 9:
                case 22:
                    return 3;
                case 10:
                case 19:
                case 26:
                case 27:
                    return 4;
                case 11:
                case 12:
                case 13:
                case 14:
                case 15:
                case 18:
                    return 2;
                case 16:
                case 21:
                case 28:
                    return 1;
                case 20:
                case 25:
                    return 5;
                default:
                    return -1;
            }
        }
    }

    internal static class BlockRuleHelpers
    {
        public static float ArmorDefenseDivisor()
        {
            var globals = RulesLibrary.Globals;
            if (globals.IsEmpty) return 200f;
            return globals.Number("defenseRules", "ArmorDefenseDivisor", 200f);
        }

        public static float BlockStaminaRegenPause()
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return 1f;
            return sheet.Number("blockRules", "BlockStaminaRegenPause", 1f);
        }

        public static bool ShouldCheckBlockFacing(Character c)
        {
            if (c == null) return false;
            if (c.playerIdx == -1) return true;
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return false;
            return sheet.Bool("blockRules", "BlockIsDirectional", false);
        }

        /// <summary>
        /// Post-adjustment step for blocked damage: strips armor benefit when disabled and
        /// applies the stamina absorption block system with overflow damage.
        /// </summary>
        public static float AdjustBlockedDamage(Character c, int index, float current, bool block)
        {
            if (c == null || c.stats == null || !block || c.playerIdx < 0) return current;
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return current;
            float damage = current;
            if (
                sheet.Has("blockRules", "ArmorBenefitsBlock")
                && !sheet.Bool("blockRules", "ArmorBenefitsBlock", true)
            )
            {
                var hVal = HitManager.hVal;
                if (hVal != null && index >= 0 && index < hVal.Length && hVal[index] > 0f)
                    damage = c.stats.GetBlockAdjustedDamage(hVal[index], index);
            }
            if (sheet.Bool("blockRules", "BlockDamageAbsorbedByStamina", false))
            {
                float overflowRatio = sheet.Number(
                    "blockRules",
                    "BlockStaminaDamageOverflowRatio",
                    0f
                );
                float newStamina;
                float overflowDamage = AffixFormulas.BlockStaminaOverflowDamage(
                    damage,
                    c.stamina,
                    overflowRatio,
                    out newStamina
                );
                c.stamina = newStamina;
                return overflowDamage;
            }
            return damage;
        }
    }

    [HarmonyPatch]
    public static class BlockRulesExtraPatch
    {
        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetBlockAdjustedDamage))]
        [HarmonyPrefix]
        private static bool GetBlockAdjustedDamagePrefix(
            CharStats __instance,
            float dmg,
            int stat,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            bool hasShieldDefense = sheet.Has("blockRules", "ShieldAddsDefense");
            bool hasArmorBlock = sheet.Has("blockRules", "ArmorBenefitsBlock");
            if (!hasShieldDefense && !hasArmorBlock) return true;
            bool shieldAddsDefense = sheet.Bool("blockRules", "ShieldAddsDefense", false);
            bool armorBenefits = sheet.Bool("blockRules", "ArmorBenefitsBlock", true);
            if (!shieldAddsDefense && armorBenefits) return true;
            var c = RulesAccess.CharStatsCharacter(__instance);
            if (c == null) return true;
            if (c.playerIdx < 0)
            {
                var monsterDef = MonsterCatalog.catalog[c.monsterIdx];
                float monsterBlock = stat == 0
                    ? monsterDef.blockDmgReduce / 100f
                    : monsterDef.blockMagReduce / 100f;
                __result = dmg * (1f - monsterBlock);
                return false;
            }
            float num = 1f;
            if (c.equipment != null && c.equipment.active)
            {
                if (RulesAccess.HasSwordShieldLoadout(c.equipment))
                {
                    if (
                        c.equipment.twoHanded[c.equipment.loadoutIdx]
                        || c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx < 0
                    )
                    {
                        num = 0.5f;
                    }
                    else if (
                        c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx > -1
                        && c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx < 128
                    )
                    {
                        var player = c.GetPlayer();
                        if (player != null && player.playerInv != null)
                        {
                            var slot = c.equipment.loadout[c.equipment.loadoutIdx, 1];
                            if (
                                slot.invIdx > -1
                                && slot.invIdx < player.playerInv.inventory.Length
                            )
                            {
                                var invLoot = player.playerInv.inventory[slot.invIdx];
                                if (invLoot != null && invLoot.catalogIdx > -1)
                                {
                                    if (LootCatalog.category[1].loot[invLoot.catalogIdx].type == 4)
                                    {
                                        num = 0.5f;
                                    }
                                    else
                                    {
                                        // Armor still counts against damage when shields add to defense, only its stability does not.
                                        float armorDefense = armorBenefits
                                            ? __instance.GetDefense(0)
                                            : shieldAddsDefense ? __instance.GetDefense(stat) : 0f;
                                        float shieldValue = ShieldValue(invLoot, stat, player);
                                        if (shieldAddsDefense)
                                        {
                                            float divisor = BlockRuleHelpers.ArmorDefenseDivisor();
                                            float defense = armorDefense + shieldValue;
                                            if (divisor <= 0f) divisor = 200f;
                                            num = defense / (defense + divisor);
                                        }
                                        else
                                        {
                                            float percent = (1f + shieldValue) / 100f;
                                            if (RulesAccess.IsEnhanced())
                                            {
                                                float sign = percent > 0f ? 1f : -1f;
                                                percent *= sign;
                                                float converted = percent * 200f / (1f - percent);
                                                converted *= sign;
                                                num =
                                                    (converted + armorDefense)
                                                    / (converted + armorDefense + 200f);
                                            }
                                            else
                                            {
                                                num = percent;
                                            }
                                            if (num > 1f) num = 1f;
                                            if (num < 0f) num = 0f;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                else
                {
                    num = 0.5f;
                }
            }
            __result = dmg * (1f - num);
            return false;
        }

        private static float ShieldValue(InvLoot invLoot, int stat, Player player)
        {
            switch (stat)
            {
                case 0:
                    return RulesAccess.GetLootValue(invLoot, 2, player);
                case 2:
                    return RulesAccess.GetLootValue(invLoot, 3, player);
                case 3:
                    return RulesAccess.GetLootValue(invLoot, 4, player);
                case 5:
                    return RulesAccess.GetLootValue(invLoot, 6, player);
                case 6:
                    return RulesAccess.GetLootValue(invLoot, 5, player);
                case 8:
                    return RulesAccess.GetLootValue(invLoot, 7, player);
                case 9:
                    return RulesAccess.GetLootValue(invLoot, 8, player);
                default:
                    return RulesAccess.GetLootValue(invLoot, 2, player);
            }
        }

        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetShieldAdjustedPoise))]
        [HarmonyPrefix]
        private static bool GetShieldAdjustedPoisePrefix(CharStats __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (!sheet.Has("blockRules", "ArmorBenefitsBlock")) return true;
            if (sheet.Bool("blockRules", "ArmorBenefitsBlock", true)) return true;
            var c = RulesAccess.CharStatsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return true;
            float num = 1f;
            if (c.equipment != null && c.equipment.active)
            {
                if (RulesAccess.HasSwordShieldLoadout(c.equipment))
                {
                    if (
                        c.equipment.twoHanded[c.equipment.loadoutIdx]
                        || c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx < 0
                    )
                    {
                        num = 0.5f;
                    }
                    else if (
                        c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx > -1
                        && c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx < 128
                    )
                    {
                        var player = c.GetPlayer();
                        if (player != null && player.playerInv != null)
                        {
                            var slot = c.equipment.loadout[c.equipment.loadoutIdx, 1];
                            if (
                                slot.invIdx > -1
                                && slot.invIdx < player.playerInv.inventory.Length
                            )
                            {
                                var invLoot = player.playerInv.inventory[slot.invIdx];
                                if (invLoot != null && invLoot.catalogIdx > -1)
                                {
                                    float stability = RulesAccess.IsEnhanced()
                                        ? LootCatalog.category[1].loot[invLoot.catalogIdx].values[0]
                                        : RulesAccess.GetLootValue(invLoot, 0, player);
                                    num = AffixFormulas.ShieldStability(
                                        stability,
                                        sheet.Bool("blockRules", "ShieldAddsDefense", false),
                                        RulesAccess.PoiseDivisor()
                                    );
                                }
                            }
                        }
                    }
                }
                else
                {
                    num = 0.5f;
                }
            }
            __result = 1f - num;
            return false;
        }

        [HarmonyPatch(typeof(HitManager), nameof(HitManager.CheckHit))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> CheckHitTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            int replaced = 0;
            for (int i = 0; i < source.Count - 2; i++)
            {
                var field = source[i].operand as FieldInfo;
                if (
                    source[i].opcode == OpCodes.Ldfld
                    && field != null
                    && field.Name == "playerIdx"
                    && RulesIl.IsIntConstant(source[i + 1], out int minusOne)
                    && minusOne == -1
                    && (
                        source[i + 2].opcode == OpCodes.Bne_Un_S
                        || source[i + 2].opcode == OpCodes.Bne_Un
                    )
                )
                {
                    source[i] = new CodeInstruction(OpCodes.Nop);
                    source[i + 1] = RulesIl.CloneWith(
                        source[i + 1],
                        OpCodes.Call,
                        AccessTools.Method(
                            typeof(BlockRuleHelpers),
                            nameof(BlockRuleHelpers.ShouldCheckBlockFacing)
                        )
                    );
                    var branch = source[i + 2];
                    source[i + 2] = new CodeInstruction(
                        branch.opcode == OpCodes.Bne_Un_S ? OpCodes.Brfalse_S : OpCodes.Brfalse,
                        branch.operand
                    );
                    source[i + 2].labels.AddRange(branch.labels);
                    source[i + 2].blocks.AddRange(branch.blocks);
                    replaced++;
                    break;
                }
            }
            if (replaced == 0)
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] HitManager.CheckHit: block facing branch not found."
                );
            var result = new List<CodeInstruction>(source.Count);
            int burnSeen = 0;
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                if (
                    instruction.opcode == OpCodes.Callvirt
                    && instruction.operand is MethodInfo
                    && ((MethodInfo)instruction.operand).Name == "BurnStamina"
                )
                {
                    burnSeen++;
                    if (burnSeen == 1)
                    {
                        for (int j = i - 1; j >= Math.Max(0, i - 8); j--)
                        {
                            if (
                                source[j].opcode == OpCodes.Ldc_R4
                                && source[j].operand is float
                                && Math.Abs((float)source[j].operand - 1f) < 0.00001f
                            )
                            {
                                source[j] = RulesIl.CloneWith(
                                    source[j],
                                    OpCodes.Call,
                                    AccessTools.Method(
                                        typeof(BlockRuleHelpers),
                                        nameof(BlockRuleHelpers.BlockStaminaRegenPause)
                                    )
                                );
                                break;
                            }
                        }
                    }
                }
                result.Add(source[i]);
            }
            return result;
        }
    }

    /// <summary>Stamina absorption and armor benefit adjustments inside HitDamage.Damage.</summary>
    [HarmonyPatch]
    public static class HitDamageRulesExtraPatch
    {
        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPrefix]
        private static void ContextPrefix(bool block)
        {
            HitDamageContext.Blocked = block;
        }

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPostfix]
        private static void ContextPostfix()
        {
            HitDamageContext.Blocked = false;
        }

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> BlockAndPoisonTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            var result = new List<CodeInstruction>(source.Count + 8);
            bool blockInserted = false;
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                if (!blockInserted && instruction.opcode == OpCodes.Stloc_1)
                {
                    result.Add(instruction);
                    result.Add(new CodeInstruction(OpCodes.Ldarg_0));
                    result.Add(new CodeInstruction(OpCodes.Ldloc_0));
                    result.Add(new CodeInstruction(OpCodes.Ldloc_1));
                    result.Add(new CodeInstruction(OpCodes.Ldarg_2));
                    result.Add(
                        new CodeInstruction(
                            OpCodes.Call,
                            AccessTools.Method(
                                typeof(BlockRuleHelpers),
                                nameof(BlockRuleHelpers.AdjustBlockedDamage)
                            )
                        )
                    );
                    result.Add(new CodeInstruction(OpCodes.Stloc_1));
                    blockInserted = true;
                    continue;
                }
                result.Add(instruction);
            }
            if (!blockInserted)
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] HitDamage.Damage: damage store pattern not found."
                );

            // Replace the poison SetBuff(4, damage * 2, buildAdd) call with a helper that
            // applies the poison globals and burst/DoT timings.
            var transformed = new List<CodeInstruction>(result.Count);
            bool poisonReplaced = false;
            for (int i = 0; i < result.Count; i++)
            {
                var instruction = result[i];
                if (
                    !poisonReplaced
                    && instruction.opcode == OpCodes.Callvirt
                    && instruction.operand is MethodInfo
                    && ((MethodInfo)instruction.operand).Name == "SetBuff"
                    && ((MethodInfo)instruction.operand).GetParameters().Length == 3
                )
                {
                    int buffConst = -1;
                    for (int j = i - 1; j >= Math.Max(0, i - 8); j--)
                    {
                        if (result[j].opcode == OpCodes.Ldc_I4_4)
                        {
                            buffConst = j;
                            break;
                        }
                    }
                    if (buffConst >= 0)
                    {
                        int fieldIndex = -1;
                        for (int j = buffConst - 1; j >= Math.Max(0, buffConst - 3); j--)
                        {
                            if (
                                result[j].opcode == OpCodes.Ldfld
                                && result[j].operand is FieldInfo
                                && ((FieldInfo)result[j].operand).Name == "buffs"
                            )
                            {
                                fieldIndex = j;
                                break;
                            }
                        }
                        int mulIndex = -1;
                        int twoIndex = -1;
                        for (int j = buffConst + 1; j < i; j++)
                        {
                            if (
                                result[j].opcode == OpCodes.Ldc_R4
                                && result[j].operand is float
                                && Math.Abs((float)result[j].operand - 2f) < 0.00001f
                            )
                            {
                                twoIndex = j;
                                if (j + 1 < i && result[j + 1].opcode == OpCodes.Mul)
                                    mulIndex = j + 1;
                                break;
                            }
                        }
                        if (fieldIndex >= 0 && twoIndex >= 0 && mulIndex >= 0)
                        {
                            // Keep the original ldarg.0 so branch targets on it keep their labels.
                            while (transformed.Count > fieldIndex) transformed.RemoveAt(transformed.Count - 1);
                            for (int j = fieldIndex + 1; j < i; j++)
                            {
                                if (j == buffConst || j == twoIndex || j == mulIndex) continue;
                                transformed.Add(result[j]);
                            }
                            transformed.Add(
                                RulesIl.CloneWith(
                                    instruction,
                                    OpCodes.Call,
                                    AccessTools.Method(
                                        typeof(StatusRulesHelpers),
                                        nameof(StatusRulesHelpers.ApplyPoisonHit)
                                    )
                                )
                            );
                            poisonReplaced = true;
                            continue;
                        }
                    }
                }
                transformed.Add(instruction);
            }
            if (!poisonReplaced)
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] HitDamage.Damage: poison buff call pattern not found."
                );
            return transformed;
        }
    }

    internal static class StatusRulesHelpers
    {
        private static readonly FieldInfo BuffsArrayField = typeof(CharBuffs).GetField(
            "charbuffs",
            BindingFlags.Instance | BindingFlags.NonPublic
        );
        private static readonly Type CharBuffType = AccessTools.Inner(typeof(CharBuffs), "CharBuff");
        private static readonly FieldInfo BuffPeriodField =
            CharBuffType == null ? null : AccessTools.Field(CharBuffType, "buffPeriod");

        public static void ApplyPoisonHit(Character c, float damage, float buildAdd)
        {
            if (c == null || c.buffs == null) return;
            if (!HitDamageContext.StatusAllowed()) return;
            var globals = RulesLibrary.Globals;
            float buildup = buildAdd;
            float burstRatio = 0f;
            float dotRatio = 2f;
            if (!globals.IsEmpty)
            {
                buildup *= globals.Number("poisonDamageRules", "PoisonBaseBuildup_Val", 1f);
                burstRatio = globals.Number("poisonDamageRules", "PoisonBurstDamRatio_Val", 0f);
                dotRatio = globals.Number("poisonDamageRules", "PoisonDotRatio_Val", 2f);
            }
            RulesAccess.SetBuff(c, 4, damage * dotRatio, buildup);
            if (burstRatio > 0f)
            {
                RulesAccess.DealDamage(c.update, c.loc, damage * burstRatio, 5);
            }
        }

        public static float FireWoundRatio()
        {
            var globals = RulesLibrary.Globals;
            if (globals.IsEmpty) return 0.1f;
            if (!globals.Has("fireDamageRules", "FireBonusWoundsRatio_Val")) return 0.1f;
            float extra = globals.Number("fireDamageRules", "FireBonusWoundsRatio_Val", 0.025f);
            if (extra < -0.1f) extra = -0.1f;
            return 0.1f + extra;
        }

        public static void SetBuffDuration(CharBuffs buffs, int stat)
        {
            if (buffs == null || BuffPeriodField == null) return;
            float duration;
            var globals = RulesLibrary.Globals;
            if (globals.IsEmpty) return;
            switch (stat)
            {
                case 1:
                    if (!globals.Has("fireDamageRules", "FireDotDuration_Val")) return;
                    duration = globals.Number("fireDamageRules", "FireDotDuration_Val", 1f);
                    break;
                case 2:
                    if (!globals.Has("lightningDamageRules", "LitDotDuration_Val")) return;
                    duration = globals.Number("lightningDamageRules", "LitDotDuration_Val", 0.25f);
                    break;
                case 3:
                    if (!globals.Has("arcaneDamageRules", "ArcaneDotDuration")) return;
                    duration = globals.Number("arcaneDamageRules", "ArcaneDotDuration", 0.25f);
                    break;
                case 4:
                    if (!globals.Has("poisonDamageRules", "PoisonDuration_Val")) return;
                    duration = globals.Number("poisonDamageRules", "PoisonDuration_Val", 20f);
                    break;
                default:
                    return;
            }
            if (duration < 0.01f) duration = 0.01f;
            try
            {
                var array = BuffsArrayField != null ? BuffsArrayField.GetValue(buffs) as Array : null;
                if (array == null || stat < 0 || stat >= array.Length) return;
                object boxed = array.GetValue(stat);
                if (boxed == null) return;
                float current = (float)BuffPeriodField.GetValue(boxed);
                if (Math.Abs(current - duration) < 0.0001f) return;
                BuffPeriodField.SetValue(boxed, duration);
                array.SetValue(boxed, stat);
            }
            catch
            {
            }
        }

        public static bool ApplyArcane(Character c, ref float damage, int attackType)
        {
            if (attackType != 9 || damage <= 0f || c == null) return false;
            var globals = RulesLibrary.Globals;
            if (globals.IsEmpty) return false;
            if (
                !globals.Has("arcaneDamageRules", "ArcaneBurstDamRatio")
                && !globals.Has("arcaneDamageRules", "ArcaneDotRatio")
                && !globals.Has("arcaneDamageRules", "ArcaneAddFatigueRatio")
            )
                return false;
            float burst = globals.Number("arcaneDamageRules", "ArcaneBurstDamRatio", 1f);
            float dot = globals.Number("arcaneDamageRules", "ArcaneDotRatio", 0f);
            float fatigue = globals.Number("arcaneDamageRules", "ArcaneAddFatigueRatio", 0f);
            float original = damage;
            damage = original * Math.Max(0f, burst);
            if (dot > 0f && HitDamageContext.StatusAllowed())
                RulesAccess.SetBuff(c, 3, original * dot, 1f);
            if (fatigue > 0f)
            {
                c.spCapDmg += original * fatigue;
                if (c.playerIdx > -1 && c.GetPlayer() != null)
                {
                    float sp = RulesAccess.GetSP(c.GetPlayer().stats);
                    if (c.spCapDmg > sp) c.spCapDmg = sp;
                }
            }
            return true;
        }
    }

    /// <summary>CharBuffs duration, wound and arcane hooks.</summary>
    [HarmonyPatch]
    public static class StatusRulesPatch
    {
        [HarmonyPatch(
            typeof(CharBuffs),
            "SetBuff",
            new[] { typeof(int), typeof(float), typeof(float) }
        )]
        [HarmonyPrefix]
        private static bool SetBuffPrefix(CharBuffs __instance, int stat)
        {
            if (
                (stat == 1 || stat == 2 || stat == 3 || stat == 4)
                && !HitDamageContext.StatusAllowed()
            )
                return false;
            StatusRulesHelpers.SetBuffDuration(__instance, stat);
            return true;
        }

        [HarmonyPatch(typeof(CharBuffs), nameof(CharBuffs.Update))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> UpdateWoundTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            int replaced = 0;
            for (int i = 2; i < source.Count - 2; i++)
            {
                if (
                    source[i].opcode != OpCodes.Ldc_R4
                    || !(source[i].operand is float)
                    || Math.Abs((float)source[i].operand - 0.1f) > 0.00001f
                )
                    continue;
                bool nearHpCap = false;
                for (int j = Math.Max(0, i - 12); j <= Math.Min(source.Count - 1, i + 2); j++)
                {
                    var field = source[j].operand as FieldInfo;
                    if (field != null && field.Name == "hpCapDmg")
                    {
                        nearHpCap = true;
                        break;
                    }
                }
                if (!nearHpCap) continue;
                source[i] = RulesIl.CloneWith(
                    source[i],
                    OpCodes.Call,
                    AccessTools.Method(typeof(StatusRulesHelpers), nameof(StatusRulesHelpers.FireWoundRatio))
                );
                replaced++;
                break;
            }
            if (replaced == 0)
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] CharBuffs.Update: fire wound ratio pattern not found."
                );
            return source;
        }

        [HarmonyPatch(typeof(CharUpdate), "Damage", new[] { typeof(Vector2), typeof(float), typeof(int) })]
        [HarmonyPrefix]
        private static void DamagePrefix(CharUpdate __instance, ref float p, int attackType)
        {
            if (attackType != 9 || p <= 0f) return;
            var c = RulesAccess.CharUpdateCharacter(__instance);
            StatusRulesHelpers.ApplyArcane(c, ref p, attackType);
        }
    }
}
