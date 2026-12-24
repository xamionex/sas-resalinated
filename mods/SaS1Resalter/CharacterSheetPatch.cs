using System;
using System.Collections.Generic;
using System.Reflection.Emit;
using HarmonyLib;
using LootEdit;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.player;
using ProjectTower.player.debug;
using ProjectTower.player.dialog.levels;

namespace SaS1Resalter
{
    internal static class CharacterRules
    {
        public static float Softcap(RuleGroups sheet)
        {
            return sheet.Number("scalingRules", "Stats_Softcap", 50f);
        }

        public static float SoftcapRatio(RuleGroups sheet)
        {
            return sheet.Number("scalingRules", "Stats_SoftcapRatio", 0.1f);
        }

        public static float SoftercapRatio(RuleGroups sheet)
        {
            return sheet.Number("scalingRules", "Stats_SoftercapRatio", 0.5f);
        }

        public static bool HasCapRules(RuleGroups sheet)
        {
            return sheet.Has("scalingRules", "Stats_SoftcapRatio")
                || sheet.Has("scalingRules", "Stats_SoftercapRatio");
        }

        public static float CappedValue(float value, float cap, float ratio)
        {
            float result = value < cap ? value : cap;
            if (value > cap) result += (value - cap) * ratio;
            return result;
        }

        public static float CappedStat(
            RuleGroups sheet,
            PlayerStats stats,
            int stat,
            float cap,
            InvLoot loot,
            bool lightly
        )
        {
            int adjusted = stats.GetEquipAdjustedStat(stat, loot);
            float ratio = lightly ? SoftercapRatio(sheet) : SoftcapRatio(sheet);
            return CappedValue(adjusted, cap, ratio);
        }
    }

    /// <summary>
    /// Character sheet rules from rules/charactersheet.json. Every patch is a pass-through when
    /// its fields are absent so a missing sidecar keeps the exact vanilla formulas.
    /// </summary>
    [HarmonyPatch]
    public static class CharacterSheetPatch
    {
        [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.UpdateStats))]
        [HarmonyPostfix]
        private static void UpdateStatsPostfix(PlayerStats __instance)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || __instance == null || __instance.stat == null) return;
            ApplyBaseStat(__instance, sheet, 0, "strength");
            ApplyBaseStat(__instance, sheet, 1, "endurance");
            ApplyBaseStat(__instance, sheet, 2, "dexterity");
            ApplyBaseStat(__instance, sheet, 3, "willpower");
            ApplyBaseStat(__instance, sheet, 4, "magic");
            ApplyBaseStat(__instance, sheet, 5, "wisdom");
        }

        private static void ApplyBaseStat(PlayerStats stats, RuleGroups sheet, int index, string key)
        {
            if (index >= stats.stat.Length) return;
            if (!sheet.Has("charStats", key)) return;
            int target = (int)Math.Round(sheet.Number("charStats", key, 5f));
            stats.stat[index] += target - 5;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetHP")]
        [HarmonyPrefix]
        private static bool GetHPPrefix(PlayerStats __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (
                !sheet.Has("charStats", "health")
                && !sheet.Has("scalingRules", "heathPerLevel")
                && !sheet.Has("scalingRules", "healthPerVit")
            )
                return true;
            float baseHp = sheet.Number("charStats", "health", 100f);
            float perLevel = sheet.Number("scalingRules", "heathPerLevel", 2f);
            float cap = RulesAccess.IsEnhanced() ? 50f : 40f;
            float num =
                baseHp
                + CharacterRules.CappedValue(
                    __instance.level,
                    cap,
                    CharacterRules.SoftercapRatio(sheet)
                ) * perLevel;
            if (sheet.Has("scalingRules", "healthPerVit") && __instance.stat.Length > 6)
            {
                float vit = __instance.GetEquipAdjustedStat(6, null);
                num += vit * sheet.Number("scalingRules", "healthPerVit", 0f);
            }
            var character = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            if (character != null && character.stats != null && character.stats.GetRingFlag(20))
            {
                num *= 0.5f;
            }
            num = (float)((int)num / 5) * 5f;
            if (character != null && character.hp > num) character.hp = num;
            __result = num;
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetSP")]
        [HarmonyPrefix]
        private static bool GetSPPrefix(PlayerStats __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (
                !sheet.Has("charStats", "stamina")
                && !sheet.Has("scalingRules", "staminaPerWill")
            )
                return true;
            bool enhanced = RulesAccess.IsEnhanced();
            float baseSp = sheet.Number("charStats", "stamina", enhanced ? 60f : 30f);
            float per = sheet.Number("scalingRules", "staminaPerWill", enhanced ? 8f : 10f);
            float capped = CharacterRules.CappedStat(
                sheet,
                __instance,
                3,
                CharacterRules.Softcap(sheet),
                null,
                true
            );
            __result = baseSp + capped * per;
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetMP")]
        [HarmonyPrefix]
        private static bool GetMPPrefix(PlayerStats __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (
                !sheet.Has("charStats", "focus")
                && !sheet.Has("scalingRules", "focusPerWill")
            )
                return true;
            if (__instance.stat.Length <= 5) return true;
            float baseFocus = sheet.Number("charStats", "focus", 0f);
            if (__instance.stat[4] <= 7 && __instance.stat[5] <= 7)
            {
                __result = Math.Max(0f, baseFocus);
                return false;
            }
            float per = sheet.Number("scalingRules", "focusPerWill", 5f);
            float cap = CharacterRules.Softcap(sheet);
            int maxStat =
                __instance.GetEquipAdjustedStat(4, null) >= __instance.GetEquipAdjustedStat(5, null)
                    ? 4
                    : 5;
            int minStat =
                __instance.GetEquipAdjustedStat(4, null) < __instance.GetEquipAdjustedStat(5, null)
                    ? 4
                    : 5;
            float maxCapped = CharacterRules.CappedStat(sheet, __instance, maxStat, cap, null, true);
            float minCapped = CharacterRules.CappedStat(sheet, __instance, minStat, cap, null, true);
            __result = baseFocus + maxCapped * per + minCapped;
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetDropRate", new Type[] { })]
        [HarmonyPrefix]
        private static bool GetDropRatePrefix(PlayerStats __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (!HasDropRateRules(sheet)) return true;
            float rate = BaseDropRate(__instance, sheet, null);
            var main = RulesAccess.MainPlayer();
            if (main != null && main.sanctuaryBonus != null && main.sanctuaryBonus.Length > 6 && main.sanctuaryBonus[6])
            {
                rate *= 1.1f;
            }
            __result = rate;
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetDropRate", new Type[] { typeof(InvLoot) })]
        [HarmonyPrefix]
        private static bool GetDropRateLootPrefix(PlayerStats __instance, InvLoot loot, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !HasDropRateRules(sheet)) return true;
            __result = BaseDropRate(__instance, sheet, loot);
            return false;
        }

        private static bool HasDropRateRules(RuleGroups sheet)
        {
            return sheet.Has("charStats", "droprate")
                || sheet.Has("scalingRules", "dropratePerWill")
                || sheet.Has("scalingRules", "dropratePerLuck");
        }

        private static float BaseDropRate(PlayerStats stats, RuleGroups sheet, InvLoot loot)
        {
            float baseRate = sheet.Number("charStats", "droprate", 25f);
            float per = sheet.Number("scalingRules", "dropratePerWill", 3f);
            float perLuck = sheet.Number("scalingRules", "dropratePerLuck", 0f);
            float capped = CharacterRules.CappedStat(
                sheet,
                stats,
                3,
                CharacterRules.Softcap(sheet),
                loot,
                true
            );
            float rate = baseRate + capped * per + stats.GetEquipAdjustedStat(99, loot);
            if (perLuck != 0f && stats.stat != null && stats.stat.Length > 7)
            {
                rate += stats.GetEquipAdjustedStat(7, loot) * perLuck;
            }
            return rate;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetMaxEquipWeight")]
        [HarmonyPrefix]
        private static bool GetMaxEquipWeightPrefix(
            PlayerStats __instance,
            InvLoot replaceLoot,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (!sheet.Has("charStats", "equipload") && !sheet.Has("scalingRules", "loadPerEnd"))
                return true;
            bool enhanced = RulesAccess.IsEnhanced();
            float baseWeight = sheet.Number("charStats", "equipload", enhanced ? 35.25f : 35f);
            float per = sheet.Number("scalingRules", "loadPerEnd", enhanced ? 1.75f : 1.5f);
            if (enhanced)
            {
                float capped = CharacterRules.CappedStat(
                    sheet,
                    __instance,
                    1,
                    CharacterRules.Softcap(sheet),
                    replaceLoot,
                    true
                );
                __result = baseWeight + capped * per;
            }
            else
            {
                __result = baseWeight + __instance.GetEquipAdjustedStat(1, replaceLoot) * per;
            }
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.GetNewSoftcap))]
        [HarmonyPrefix]
        private static bool GetNewSoftcapPrefix(int numberOfStats, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Bool("scalingRules", "CustomDualStatsOn", false))
                return true;
            switch (numberOfStats)
            {
                case 2:
                    __result = sheet.Number("scalingRules", "Stats_DualWeaponSoftcap", 30f);
                    break;
                case 3:
                    __result = sheet.Number("scalingRules", "Stats_TriWeaponSoftcap", 22f);
                    break;
                case 4:
                    __result = sheet.Number("scalingRules", "Stats_QuadWeaponSoftcap", 18f);
                    break;
                default:
                    __result = CharacterRules.Softcap(sheet);
                    break;
            }
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedStat40", new[] { typeof(int) })]
        [HarmonyPrefix]
        private static bool GetCappedStat40OnePrefix(PlayerStats __instance, int s, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                s,
                CharacterRules.Softcap(sheet),
                null,
                false
            );
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedStat40", new[] { typeof(int), typeof(float) })]
        [HarmonyPrefix]
        private static bool GetCappedStat40CapPrefix(
            PlayerStats __instance,
            int s,
            float cap,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftcapRatio")) return true;
            __result = CharacterRules.CappedStat(sheet, __instance, s, cap, null, false);
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedStat40", new[] { typeof(int), typeof(InvLoot) })]
        [HarmonyPrefix]
        private static bool GetCappedStat40LootPrefix(
            PlayerStats __instance,
            int s,
            InvLoot replaceLoot,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                s,
                CharacterRules.Softcap(sheet),
                replaceLoot,
                false
            );
            return false;
        }

        [HarmonyPatch(
            typeof(PlayerStats),
            "GetCappedStat40",
            new[] { typeof(int), typeof(InvLoot), typeof(float) }
        )]
        [HarmonyPrefix]
        private static bool GetCappedStat40LootCapPrefix(
            PlayerStats __instance,
            int s,
            InvLoot replaceLoot,
            float cap,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftcapRatio")) return true;
            __result = CharacterRules.CappedStat(sheet, __instance, s, cap, replaceLoot, false);
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedMinStat40", new[] { typeof(int), typeof(int) })]
        [HarmonyPrefix]
        private static bool GetCappedMinStat40Prefix(
            PlayerStats __instance,
            int s,
            int s2,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            int stat =
                __instance.GetEquipAdjustedStat(s, null) < __instance.GetEquipAdjustedStat(s2, null)
                    ? s
                    : s2;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                stat,
                CharacterRules.Softcap(sheet),
                null,
                false
            );
            return false;
        }

        [HarmonyPatch(
            typeof(PlayerStats),
            "GetCappedMinStat40",
            new[] { typeof(int), typeof(int), typeof(InvLoot) }
        )]
        [HarmonyPrefix]
        private static bool GetCappedMinStat40LootPrefix(
            PlayerStats __instance,
            int s,
            int s2,
            InvLoot replaceLoot,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            int stat =
                __instance.GetEquipAdjustedStat(s, replaceLoot)
                    < __instance.GetEquipAdjustedStat(s2, replaceLoot)
                    ? s
                    : s2;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                stat,
                CharacterRules.Softcap(sheet),
                replaceLoot,
                false
            );
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetLightlyCappedStat40", new[] { typeof(int) })]
        [HarmonyPrefix]
        private static bool GetLightlyCappedStat40Prefix(PlayerStats __instance, int s, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                s,
                CharacterRules.Softcap(sheet),
                null,
                true
            );
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetLightlyCappedStat40", new[] { typeof(int), typeof(InvLoot) })]
        [HarmonyPrefix]
        private static bool GetLightlyCappedStat40LootPrefix(
            PlayerStats __instance,
            int s,
            InvLoot replaceLoot,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                s,
                CharacterRules.Softcap(sheet),
                replaceLoot,
                true
            );
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetLightlyCappedMinStat40", new[] { typeof(int), typeof(int) })]
        [HarmonyPrefix]
        private static bool GetLightlyCappedMinStat40Prefix(
            PlayerStats __instance,
            int s,
            int s2,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            int stat =
                __instance.GetEquipAdjustedStat(s, null) < __instance.GetEquipAdjustedStat(s2, null)
                    ? s
                    : s2;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                stat,
                CharacterRules.Softcap(sheet),
                null,
                true
            );
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetLightlyCappedMaxStat40", new[] { typeof(int), typeof(int) })]
        [HarmonyPrefix]
        private static bool GetLightlyCappedMaxStat40Prefix(
            PlayerStats __instance,
            int s,
            int s2,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !CharacterRules.HasCapRules(sheet)) return true;
            int stat =
                __instance.GetEquipAdjustedStat(s, null) > __instance.GetEquipAdjustedStat(s2, null)
                    ? s
                    : s2;
            __result = CharacterRules.CappedStat(
                sheet,
                __instance,
                stat,
                CharacterRules.Softcap(sheet),
                null,
                true
            );
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedStat", new[] { typeof(int), typeof(float) })]
        [HarmonyPrefix]
        private static bool GetCappedStatPrefix(PlayerStats __instance, int s, float cap, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftcapRatio")) return true;
            __result = CharacterRules.CappedStat(sheet, __instance, s, cap, null, false);
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedStat", new[] { typeof(int), typeof(float), typeof(InvLoot) })]
        [HarmonyPrefix]
        private static bool GetCappedStatLootPrefix(
            PlayerStats __instance,
            int s,
            float cap,
            InvLoot replaceLoot,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftcapRatio")) return true;
            __result = CharacterRules.CappedStat(sheet, __instance, s, cap, replaceLoot, false);
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetLightlyCappedStat", new[] { typeof(int), typeof(float) })]
        [HarmonyPrefix]
        private static bool GetLightlyCappedStatPrefix(
            PlayerStats __instance,
            int s,
            float cap,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftercapRatio")) return true;
            __result = CharacterRules.CappedStat(sheet, __instance, s, cap, null, true);
            return false;
        }

        [HarmonyPatch(
            typeof(PlayerStats),
            "GetLightlyCappedStat",
            new[] { typeof(int), typeof(float), typeof(InvLoot) }
        )]
        [HarmonyPrefix]
        private static bool GetLightlyCappedStatLootPrefix(
            PlayerStats __instance,
            int s,
            float cap,
            InvLoot replaceLoot,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftercapRatio")) return true;
            __result = CharacterRules.CappedStat(sheet, __instance, s, cap, replaceLoot, true);
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetCappedStatVal", new[] { typeof(int), typeof(float) })]
        [HarmonyPrefix]
        private static bool GetCappedStatValPrefix(int val, float cap, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftcapRatio")) return true;
            __result = CharacterRules.CappedValue(val, cap, CharacterRules.SoftcapRatio(sheet));
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetLightlyCappedStatVal", new[] { typeof(int), typeof(float) })]
        [HarmonyPrefix]
        private static bool GetLightlyCappedStatValPrefix(int val, float cap, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "Stats_SoftercapRatio")) return true;
            __result = CharacterRules.CappedValue(val, cap, CharacterRules.SoftercapRatio(sheet));
            return false;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetWeightClass", new[] { typeof(InvLoot) })]
        [HarmonyPrefix]
        private static bool GetWeightClassPrefix(PlayerStats __instance, InvLoot replaceLoot, ref int __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (
                !sheet.Has("mobility", "Roll_Fast")
                && !sheet.Has("mobility", "Roll_Normal")
                && !sheet.Has("mobility", "Roll_Slow")
                && !sheet.Has("mobility", "Roll_Clunky")
            )
                return true;
            var character = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            if (character == null)
            {
                __result = 4;
                return false;
            }
            float perc = RulesAccess.GetWeightPerc(character, replaceLoot);
            float fast = sheet.Number("mobility", "Roll_Fast", 0.25f);
            float normal = sheet.Number("mobility", "Roll_Normal", 0.5f);
            float slow = sheet.Number("mobility", "Roll_Slow", 0.75f);
            float clunky = sheet.Number("mobility", "Roll_Clunky", 1.0f);
            if (perc <= fast) __result = 0;
            else if (perc <= normal) __result = 1;
            else if (perc <= slow) __result = 2;
            else if (perc <= clunky) __result = 3;
            else __result = 4;
            return false;
        }
    }

    /// <summary>Character sheet patches that target CharStats and CharUpdate helpers.</summary>
    [HarmonyPatch]
    public static class CharacterStatsRulesPatch
    {
        [HarmonyPatch(typeof(CharStats), "GetPlayerLevelDefenseBonus")]
        [HarmonyPrefix]
        private static bool GetPlayerLevelDefenseBonusPrefix(
            Player p,
            int stat,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("scalingRules", "defensePerLevel")) return true;
            if (p == null) return true;
            if (stat == 7)
            {
                __result = 0f;
                return false;
            }
            float num = sheet.Number("scalingRules", "defensePerLevel", 1.125f);
            float num2 = 0.5f;
            if (RulesAccess.IsEnhanced() && (float)p.stats.level > 50f)
            {
                __result = (((float)p.stats.level - 50f) * num2 + 50f) * num;
            }
            else
            {
                __result = (float)p.stats.level * num;
            }
            return false;
        }

        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetMaxHP))]
        [HarmonyPrefix]
        private static bool GetMaxHPPrefix(CharStats __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("WoundsAndFatigue", "Wounds_MaximumHP")) return true;
            var c = RulesAccess.CharStatsCharacter(__instance);
            if (c == null) return true;
            if (c.playerIdx <= -1) return true;
            var p = c.GetPlayer();
            if (p == null) return true;
            float hp = RulesAccess.GetHP(p.stats);
            float baseRatio = sheet.Number("WoundsAndFatigue", "Wounds_MaximumHP", 0.5f);
            var totals = AffixValues.For(c);
            float barMult = totals.Count > 0
                ? 1f + (float)AffixRules.Get(totals, "MULT_WOUND_BAR")
                : 1f;
            float ratio = AffixFormulas.WoundOrFatigueLimit(baseRatio, barMult);
            float limit = hp * ratio;
            if (c.hpCapDmg > limit) c.hpCapDmg = limit;
            __result = hp - c.hpCapDmg;
            return false;
        }

        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetAdjustedDamage))]
        [HarmonyPrefix]
        private static bool GetAdjustedDamagePrefix(
            CharStats __instance,
            float damage,
            int damageType,
            ref float __result
        )
        {
            var globals = RulesLibrary.Globals;
            var targetCharacter = RulesAccess.CharStatsCharacter(__instance);
            bool hasDefenseDivisor =
                !globals.IsEmpty && globals.Has("defenseRules", "ArmorDefenseDivisor");
            bool hasDefiledResist =
                !globals.IsEmpty
                && DefiledFlaskState.IsDefiled(targetCharacter)
                && globals.Has("defiledFlaskRules", "DefiledResistFactor");
            if (!hasDefenseDivisor && !hasDefiledResist) return true;
            float divisor = globals.Number("defenseRules", "ArmorDefenseDivisor", 200f);
            float num = 0f;
            switch (damageType)
            {
                case 0:
                    num = __instance.GetDefense(0);
                    break;
                case 2:
                    num = __instance.GetDefense(1);
                    break;
                case 3:
                    num = __instance.GetDefense(2);
                    break;
                case 5:
                    num = __instance.GetDefense(4);
                    break;
                case 6:
                    num = __instance.GetDefense(3);
                    break;
                case 8:
                    num = __instance.GetDefense(5);
                    break;
                case 9:
                    num = __instance.GetDefense(6);
                    break;
            }
            var c = targetCharacter;
            if (c != null)
            {
                if (c.equipment.active && c.buffs.GetProtect()) num *= 2f;
                if (c.buffs.GetBloodied() && damageType != 8)
                {
                    if (num > 0f) num = 0f;
                    if (!RulesAccess.IsEnhanced()) damage *= 1.25f;
                }
                if (hasDefiledResist)
                {
                    float resist = globals.Number("defiledFlaskRules", "DefiledResistFactor", 0f);
                    num *= Math.Max(0f, 1f - resist);
                }
            }
            float reduction = num / (num + divisor);
            __result = damage - damage * reduction;
            return false;
        }

        [HarmonyPatch(typeof(CharUpdate), nameof(CharUpdate.ReduceHealth))]
        [HarmonyPrefix]
        private static bool ReduceHealthPrefix(CharUpdate __instance, float p)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("WoundsAndFatigue", "Wounds_DamageRatio")) return true;
            var c = RulesAccess.CharUpdateCharacter(__instance);
            if (c == null) return true;
            float hp = c.hp;
            c.hp -= p;
            if (hp > 0f && c.hp <= 0f && c.grabbedByExe > -1) c.hp = 1f;
            if (c.playerIdx > -1)
            {
                float woundRatio = sheet.Number("WoundsAndFatigue", "Wounds_DamageRatio", 0.1f);
                if (c.stats.GetRingFlag(28)) woundRatio *= 0.5f;
                var totals = AffixValues.For(c);
                if (totals.Count > 0)
                {
                    float dim = (float)AffixRules.Get(totals, "DIM_DAM_TO_WOUND_COST");
                    woundRatio = AffixFormulas.DiminishingRatio(woundRatio, dim);
                }
                c.hpCapDmg += p * woundRatio;
            }
            else
            {
                ProjectTower.hit.HitFunctions.CheckSalt75(c, hp);
            }
            return false;
        }

        private static bool IsRollAnim(string anim)
        {
            return anim == "roll"
                || anim == "lroll"
                || anim == "mroll"
                || anim == "froll"
                || anim == "dodge";
        }

        [HarmonyPatch(typeof(CharUpdate), "BurnStamina")]
        [HarmonyPrefix]
        private static bool BurnStaminaPrefix(
            CharUpdate __instance,
            ref float staminaBurn,
            float staminaHold
        )
        {
            var c = RulesAccess.CharUpdateCharacter(__instance);
            var sheet = RulesLibrary.CharacterSheet;
            var totals = c != null ? AffixValues.For(c) : AffixValues.Empty;
            float mult = 1f;
            if (c != null && c.playerIdx > -1)
            {
                bool charging = c.script != null && c.script.chargeVal > 0.1f;
                if (totals.Count > 0)
                {
                    double dim = AffixRules.Get(totals, "DIM_GLOBAL_STAM_COST");
                    if (dim != 0.0) mult *= Math.Max(0f, 1f + (float)dim);
                    double chargeCost = AffixRules.Get(totals, "MULT_CHARGEUP_ATK_STAM_COST");
                    if (chargeCost != 0.0 && charging)
                        mult *= Math.Max(0f, 1f + (float)chargeCost);
                    string anim = c.anim != null ? c.anim.animName : "";
                    if (IsRollAnim(anim))
                    {
                        double roll = AffixRules.Get(totals, "MULT_ROLL_STAM_COST");
                        if (roll != 0.0) mult *= Math.Max(0f, 1f + (float)roll);
                    }
                    else if (c.anim != null && c.anim.IsAttackingMeleeAnim())
                    {
                        double melee = AffixRules.Get(totals, "MULT_MELEE_STAM_COST");
                        if (melee != 0.0) mult *= Math.Max(0f, 1f + (float)melee);
                    }
                    else if (c.anim != null && c.anim.IsAttackingRangedAnim())
                    {
                        double ranged = AffixRules.Get(totals, "MULT_RANGED_STAM_COST");
                        if (ranged != 0.0) mult *= Math.Max(0f, 1f + (float)ranged);
                    }
                    else if (
                        c.anim != null
                        && (c.anim.IsAttackingSpellAnim() || anim == "chant" || anim == "fchant")
                    )
                    {
                        double spell = AffixRules.Get(totals, "MULT_SPELL_STAM_COST");
                        if (spell != 0.0) mult *= Math.Max(0f, 1f + (float)spell);
                    }
                }
                if (
                    charging
                    && !sheet.IsEmpty
                    && sheet.Has("chargeAttacks", "Melee_StaminaRatio")
                )
                {
                    float ratio = sheet.Number("chargeAttacks", "Melee_StaminaRatio", 1.25f);
                    float charge = c.script.chargeVal;
                    if (charge > 1f) charge = 1f;
                    mult *= 1f + charge * (ratio - 1f);
                }
            }
            if (Math.Abs(mult - 1f) > 0.0001f) staminaBurn *= mult;

            bool hasAffixFatigue =
                totals.Count > 0
                && (AffixRules.Get(totals, "DIM_STAMINA_TO_FATIGUE_COST") != 0.0
                    || AffixRules.Get(totals, "MULT_FATIGUE_BAR") != 0.0);
            bool hasSheetRules =
                !sheet.IsEmpty
                && (
                    sheet.Has("WoundsAndFatigue", "Fatigue_StaminaRatio")
                    || sheet.Has("WoundsAndFatigue", "Fatigue_MaxSP")
                    || sheet.Has("stamina", "StaminaCanGoNegative")
                );
            if (!hasSheetRules && !hasAffixFatigue) return true;
            if (c == null) return true;
            if (c.stamina > __instance.gSP) __instance.gSP = c.stamina;
            float maxSp = c.stats.GetMaxSP();
            if (c.stamina > maxSp) c.stamina = maxSp;
            bool canGoNegative = sheet.IsEmpty || sheet.Bool("stamina", "StaminaCanGoNegative", true);
            if (c.stamina >= -staminaBurn)
            {
                c.stamina -= staminaBurn;
                if (c.stamina < -staminaBurn) c.stamina = -staminaBurn;
            }
            if (!canGoNegative && c.stamina < 0f) c.stamina = 0f;
            if (c.playerIdx > -1)
            {
                float ratio = sheet.Number("WoundsAndFatigue", "Fatigue_StaminaRatio", 0.0025f);
                if (c.stats.GetRingFlag(29)) ratio *= 0.4f;
                float dimCost = totals.Count > 0
                    ? (float)AffixRules.Get(totals, "DIM_STAMINA_TO_FATIGUE_COST")
                    : 0f;
                ratio = AffixFormulas.DiminishingRatio(ratio, dimCost);
                float fatigue = staminaBurn * ratio;
                float baseMax = sheet.Number("WoundsAndFatigue", "Fatigue_MaxSP", 0.5f);
                float barMult = totals.Count > 0
                    ? 1f + (float)AffixRules.Get(totals, "MULT_FATIGUE_BAR")
                    : 1f;
                float maxFatigue = AffixFormulas.WoundOrFatigueLimit(baseMax, barMult);
                if (c.spCapDmg < maxSp * maxFatigue) c.spCapDmg += fatigue;
            }
            c.staminaHold = staminaHold;
            return false;
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetAttackPoiseDamage))]
        [HarmonyPostfix]
        private static void DisableTwohandStaggerPostfix(
            CharStatsAttackVals __instance,
            ProjectTower.particles.Particle particle,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Bool("items", "DisableTwohandStaggerBoost", false)) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0 || particle == null || particle.type != 5) return;
            var equipment = c.equipment;
            if (
                equipment == null
                || equipment.twoHanded == null
                || equipment.loadoutIdx < 0
                || equipment.loadoutIdx >= equipment.twoHanded.Length
                || !equipment.twoHanded[equipment.loadoutIdx]
            )
                return;
            __result /= 1.25f;
        }

        [HarmonyPatch(
            typeof(CharStatsAttackVals),
            nameof(CharStatsAttackVals.GetDefaultAttackVal)
        )]
        [HarmonyPostfix]
        private static void ChargeDamagePostfix(
            CharStatsAttackVals __instance,
            Player p,
            ProjectTower.particles.Particle particle,
            int type,
            float elementalRingFac,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("chargeAttacks", "Melee_DamageRatio")) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0 || c.script == null) return;
            float charge = c.script.chargeVal;
            if (charge <= 0.1f) return;
            float ratio = sheet.Number("chargeAttacks", "Melee_DamageRatio", 1.25f);
            float vanillaFactor = 1f + charge * 0.25f;
            if (vanillaFactor <= 0f) return;
            float desiredFactor = 1f + charge * (ratio - 1f);
            __result *= desiredFactor / vanillaFactor;
        }

        [HarmonyPatch(typeof(CharUpdate), nameof(CharUpdate.GetRunSpeed))]
        [HarmonyPrefix]
        private static bool GetRunSpeedPrefix(CharUpdate __instance, ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return true;
            if (
                !sheet.Has("mobility", "RunSpeed_BaseSpeed")
                && !sheet.Has("mobility", "RunSpeed_EquipFactor")
            )
                return true;
            var c = RulesAccess.CharUpdateCharacter(__instance);
            if (c == null) return true;
            var monsterDef = MonsterEdit.monsters.MonsterCatalog.catalog[c.monsterIdx];
            if (monsterDef.type != 0)
            {
                __result = monsterDef.runSpeed;
                return false;
            }
            if (c.sanctuaryIdx > -1 && c.charAI != null && c.charAI.job == 4)
            {
                __result = 300f;
                return false;
            }
            float weightPerc = RulesAccess.GetWeightPerc(c, null);
            float baseSpeed = sheet.Number("mobility", "RunSpeed_BaseSpeed", 500f);
            float equipFactor = sheet.Number("mobility", "RunSpeed_EquipFactor", 150f);
            if (weightPerc <= 1f)
            {
                float speed = baseSpeed - weightPerc * equipFactor;
                if (c.stamina < 0f) speed *= 0.6f;
                __result = speed;
            }
            else
            {
                __result = 70f;
            }
            return false;
        }
    }

    /// <summary>Death gold loss from rules/charactersheet.json.</summary>
    [HarmonyPatch]
    public static class DeathRulesPatch
    {
        private static float GoldLossRatio()
        {
            return RulesLibrary.CharacterSheet.Number("deathRespawn", "Death_GoldLossRatio", 0.1f);
        }

        [HarmonyPatch(typeof(ProjectTower.gamestate.GameStateManager), nameof(ProjectTower.gamestate.GameStateManager.SetObliteratedMessage))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> SetObliteratedMessageTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.ReplaceFloatWithGetter(
                instructions,
                0.1f,
                AccessTools.Method(typeof(DeathRulesPatch), "GoldLossRatio"),
                1
            );
        }

        [HarmonyPatch(
            typeof(CharUpdate),
            "UpdateDyingPlayerChar",
            new[] { typeof(Player), typeof(float) }
        )]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> UpdateDyingPlayerCharTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.ReplaceFloatWithGetter(
                instructions,
                0.1f,
                AccessTools.Method(typeof(DeathRulesPatch), "GoldLossRatio"),
                1
            );
        }
    }

    /// <summary>Max level from rules/charactersheet.json charStats.maxLevel.</summary>
    [HarmonyPatch]
    public static class MaxLevelPatch
    {
        private static IEnumerable<CodeInstruction> Replace(IEnumerable<CodeInstruction> instructions)
        {
            return RulesIl.ReplaceIntWithGetter(
                instructions,
                549,
                AccessTools.Method(typeof(RulesAccess), nameof(RulesAccess.MaxLevel)),
                1
            );
        }

        [HarmonyPatch(typeof(IconMain), "DoLevelUp")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> DoLevelUpTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return Replace(instructions);
        }

        [HarmonyPatch(typeof(LevelUpYouSure), nameof(LevelUpYouSure.SelectedUpdate))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> SelectedUpdateTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return Replace(instructions);
        }

        [HarmonyPatch(typeof(PlayerStuff), nameof(PlayerStuff.Fire))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> FireTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return Replace(instructions);
        }

        [HarmonyPatch(typeof(ProjectTower.player.LevelMgr), nameof(ProjectTower.player.LevelMgr.Init))]
        [HarmonyPostfix]
        private static void LevelMgrInitPostfix()
        {
            ApplyMaxLevelTable();
        }

        internal static void ApplyMaxLevelTable()
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Has("charStats", "maxLevel")) return;
            int maxLevel = RulesAccess.MaxLevel();
            int length = Math.Max(550, maxLevel + 1);
            if (ProjectTower.player.LevelMgr.saltToLevel != null && ProjectTower.player.LevelMgr.saltToLevel.Length == length)
                return;
            var table = new long[length];
            if (length > 1) table[1] = 500L;
            for (int i = 2; i < length; i++)
            {
                table[i] = table[i - 1] + (long)(i * 5 + 21);
            }
            for (int j = 1; j < length; j++)
            {
                table[j] = table[j] / 20L * 20L;
            }
            ProjectTower.player.LevelMgr.saltToLevel = table;
        }
    }
}
