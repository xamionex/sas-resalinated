using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using Microsoft.Xna.Framework;
using MonsterEdit.monsters;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.hit;
using ProjectTower.particles;
using ProjectTower.player;
using ProjectTower.player.dialog.levels;
using ProjectTower.sanctuary;

namespace SaS1Resalter
{
    /// <summary>Shared defiled flask marker used by the item effect and damage hooks.</summary>
    internal static class DefiledFlaskState
    {
        private static readonly object Gate = new object();
        private static readonly Dictionary<int, long> Expiry = new Dictionary<int, long>();

        public static void Apply(Character c, float seconds)
        {
            if (c == null) return;
            if (seconds <= 0f) seconds = 30f;
            lock (Gate)
            {
                Expiry[c.ID] = DateTime.UtcNow.AddSeconds(seconds).Ticks;
            }
        }

        public static void Clear(Character c)
        {
            if (c == null) return;
            lock (Gate)
            {
                Expiry.Remove(c.ID);
            }
        }

        public static bool IsDefiled(Character c)
        {
            if (c == null) return false;
            lock (Gate)
            {
                long expiry;
                if (!Expiry.TryGetValue(c.ID, out expiry)) return false;
                if (DateTime.UtcNow.Ticks >= expiry)
                {
                    Expiry.Remove(c.ID);
                    return false;
                }
                return true;
            }
        }
    }

    internal static class RemainingRuleValues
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

    [HarmonyPatch]
    public static class BlockRulesPatch
    {
        [HarmonyPatch(typeof(HitBlock), nameof(HitBlock.AdjustBlockedPoiseVal))]
        [HarmonyPostfix]
        private static void AdjustBlockedPoiseValPostfix(ref float __result)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return;
            if (
                !sheet.Has("blockRules", "BlockStaggerStaminaMultiplier")
                && !sheet.Has("blockRules", "BlockBaseStaminaCost")
            )
                return;
            float multiplier = sheet.Number("blockRules", "BlockStaggerStaminaMultiplier", 2f);
            float baseCost = sheet.Number("blockRules", "BlockBaseStaminaCost", 0f);
            __result = __result * (multiplier / 2f) + baseCost;
        }
    }

    [HarmonyPatch]
    public static class StaminaRulesPatch
    {
        internal static float StaminaRegen()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Regen", 180f);
        }

        internal static float StaminaRegenEquipFactor()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Regen_EquipFactor", 60f);
        }

        internal static float StaminaRegenBlockMultiplier()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Regen_BlockMultiplier", 0.1875f);
        }

        internal static float StaminaRegenPauseFactor()
        {
            return 1.5f * RulesLibrary.CharacterSheet.Number("stamina", "Regen_PauseFactor", 1f);
        }

        internal static float DodgeRollCost()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Cost_DodgeRoll", 40f);
        }

        internal static float DodgeRollRing18Cost()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Cost_DodgeRoll", 40f) * 0.875f;
        }

        internal static float JumpCost()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Cost_Jump", 5f);
        }

        internal static float BlockJumpCost()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Cost_BlockJump", 15f);
        }

        internal static float DartBrandCost()
        {
            return RulesLibrary.CharacterSheet.Number("stamina", "Cost_DartBrand", 30f);
        }

        private static bool IsFloat(CodeInstruction instruction, float value)
        {
            return instruction.opcode == OpCodes.Ldc_R4
                && instruction.operand is float
                && Math.Abs((float)instruction.operand - value) < 0.00001f;
        }

        private static bool IsCall(CodeInstruction instruction, Type type, string name)
        {
            var method = instruction.operand as MethodInfo;
            return method != null && method.DeclaringType == type && method.Name == name;
        }

        private static MethodInfo M(string name)
        {
            return AccessTools.Method(typeof(StaminaRulesPatch), name);
        }

        [HarmonyPatch(typeof(CharUpdate), "Update")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> CharUpdateTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            IEnumerable<CodeInstruction> result = instructions;
            result = RulesIl.ReplaceFloatOccurrenceWithGetter(result, 180f, 2, M("StaminaRegen"));
            result = RulesIl.ReplaceFloatWithGetter(result, 60f, M("StaminaRegenEquipFactor"), 1);
            result = RulesIl.ReplaceFloatWithGetter(result, 0.1875f, M("StaminaRegenBlockMultiplier"), 1);

            var source = new List<CodeInstruction>(result);
            var output = new List<CodeInstruction>(source.Count);
            int pauseReplaced = 0;
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                var field = instruction.operand as FieldInfo;
                if (
                    pauseReplaced == 0
                    && instruction.opcode == OpCodes.Ldfld
                    && field != null
                    && field.Name == "staminaHold"
                )
                {
                    for (int j = i + 1; j < Math.Min(source.Count, i + 24); j++)
                    {
                        if (IsFloat(source[j], 1.5f))
                        {
                            source[j] = RulesIl.CloneWith(source[j], OpCodes.Call, M("StaminaRegenPauseFactor"));
                            pauseReplaced++;
                            break;
                        }
                    }
                }
                output.Add(source[i]);
            }
            if (pauseReplaced != 1)
                Plugin.Instance?.Log.LogWarning("[Rules] CharUpdate.Update: stamina pause factor pattern not found.");
            return output;
        }

        [HarmonyPatch(typeof(CharScript), "DoScript")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> DoScriptTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            int jumpReplaced = 0;
            int blockJumpReplaced = 0;
            int rollReplaced = 0;
            var result = new List<CodeInstruction>(source);
            for (int i = 2; i < result.Count; i++)
            {
                if (!IsCall(result[i], typeof(CharUpdate), "BurnStamina")) continue;
                if (!IsFloat(result[i - 1], 1f)) continue;
                if (IsFloat(result[i - 2], 15f))
                {
                    result[i - 2] = RulesIl.CloneWith(result[i - 2], OpCodes.Call, M("BlockJumpCost"));
                    blockJumpReplaced++;
                }
                else if (IsFloat(result[i - 2], 5f))
                {
                    result[i - 2] = RulesIl.CloneWith(result[i - 2], OpCodes.Call, M("JumpCost"));
                    jumpReplaced++;
                }
                else if (RulesIl.IsLocalLoad(result[i - 2]))
                {
                    int lowest = Math.Max(0, i - 30);
                    int index40 = -1;
                    int index35 = -1;
                    for (int j = i - 3; j >= lowest; j--)
                    {
                        if (index40 < 0 && IsFloat(result[j], 40f)) index40 = j;
                        if (index35 < 0 && IsFloat(result[j], 35f)) index35 = j;
                    }
                    if (index40 >= 0)
                    {
                        result[index40] = RulesIl.CloneWith(result[index40], OpCodes.Call, M("DodgeRollCost"));
                        if (index35 >= 0)
                            result[index35] = RulesIl.CloneWith(
                                result[index35],
                                OpCodes.Call,
                                M("DodgeRollRing18Cost")
                            );
                        rollReplaced++;
                    }
                }
            }
            if (jumpReplaced != 1 || blockJumpReplaced != 1 || rollReplaced != 1)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] CharScript.DoScript stamina cost patterns: roll="
                        + rollReplaced
                        + " jump="
                        + jumpReplaced
                        + " blockjump="
                        + blockJumpReplaced
                );
                return source;
            }
            return result;
        }

        [HarmonyPatch(typeof(CharUpdateAnims), "UpdateAnims")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> UpdateAnimsTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            int replaced = 0;
            for (int i = 2; i < source.Count; i++)
            {
                if (!IsCall(source[i], typeof(CharUpdate), "BurnStamina")) continue;
                if (!IsFloat(source[i - 1], 0f) || !IsFloat(source[i - 2], 30f)) continue;
                source[i - 2] = RulesIl.CloneWith(source[i - 2], OpCodes.Call, M("DartBrandCost"));
                replaced++;
            }
            if (replaced != 1)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] CharUpdateAnims.UpdateAnims: dart brand stamina cost pattern not found."
                );
                return instructions;
            }
            return source;
        }
    }

    [HarmonyPatch]
    public static class ChargeRulesPatch
    {
        internal static float ShieldBreakerPoiseBonus()
        {
            return RulesLibrary.CharacterSheet.Number(
                "chargeAttacks",
                "Melee_ShieldBreakerPoiseBonus",
                50f
            );
        }

        [HarmonyPatch(typeof(HitBlock), nameof(HitBlock.AdjustBlockedPoiseVal))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> AdjustBlockedPoiseValTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.ReplaceFloatWithGetter(
                instructions,
                50f,
                AccessTools.Method(typeof(ChargeRulesPatch), nameof(ShieldBreakerPoiseBonus)),
                1
            );
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetAttackPoiseDamage))]
        [HarmonyPostfix]
        private static void GetAttackPoiseDamagePostfix(
            CharStatsAttackVals __instance,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return;
            bool hasRatio = sheet.Has("chargeAttacks", "Melee_StaggerRatio");
            bool hasBonus = sheet.Has("chargeAttacks", "Melee_StaggerBonus");
            if (!hasRatio && !hasBonus) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.script == null) return;
            float charge = c.script.chargeVal;
            if (charge <= 0f) return;
            float ratio = sheet.Number("chargeAttacks", "Melee_StaggerRatio", 1.25f);
            float bonus = sheet.Number("chargeAttacks", "Melee_StaggerBonus", 10f);
            if (Math.Abs(ratio - 1.25f) < 0.0001f && Math.Abs(bonus - 10f) < 0.0001f) return;
            bool disableTwoHand = sheet.Bool("items", "DisableTwohandStaggerBoost", false);
            float twoHand = 1f;
            if (
                !disableTwoHand
                && c.equipment != null
                && c.equipment.twoHanded != null
                && c.equipment.loadoutIdx >= 0
                && c.equipment.loadoutIdx < c.equipment.twoHanded.Length
                && c.equipment.twoHanded[c.equipment.loadoutIdx]
            )
                twoHand = 1.25f;
            float vanillaFactor = 1f + 0.25f * charge;
            float baseValue = (__result / twoHand - 10f * charge) / vanillaFactor;
            float desired = (baseValue * (1f + charge * (ratio - 1f)) + bonus * charge) * twoHand;
            __result = desired;
        }

        [HarmonyPatch(
            typeof(CharStatsAttackVals),
            nameof(CharStatsAttackVals.GetDefaultAttackVal)
        )]
        [HarmonyPostfix]
        private static void BowChargeDamagePostfix(
            CharStatsAttackVals __instance,
            Particle particle,
            ref float __result
        )
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || particle == null) return;
            if (particle.type != 11 && particle.type != 117 && particle.type != 126) return;
            if (!sheet.Bool("chargeAttacks", "Bow_BowsUseChargeup", false)) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            float charge = BowChargeState.Get(c);
            if (c.script != null) charge = Math.Max(charge, c.script.chargeVal);
            if (c.update != null) charge = Math.Max(charge, c.update.chargeVal);
            if (charge <= 0.1f) return;
            float ratio = sheet.Number("chargeAttacks", "Bow_DamageRatio", 2f);
            __result *= 1f + charge * (ratio - 1f);
        }
    }

    [HarmonyPatch]
    public static class StaggerRulesPatch
    {
        [HarmonyPatch(typeof(HitAnim), nameof(HitAnim.DoStagger))]
        [HarmonyPostfix]
        private static void DoStaggerPostfix(Character c)
        {
            if (c == null) return;
            var sheet = RulesLibrary.CharacterSheet;
            var globals = RulesLibrary.Globals;
            float ratio = 1f;
            if (!sheet.IsEmpty && sheet.Has("stagger", "Stagger_KnockbackRatio"))
                ratio *= sheet.Number("stagger", "Stagger_KnockbackRatio", 1f);
            if (
                c.playerIdx < 0
                && !globals.IsEmpty
                && globals.Has("staggerMonsterRules", "Stagger_EnemyKnockbackRatio")
            )
                ratio *= globals.Number("staggerMonsterRules", "Stagger_EnemyKnockbackRatio", 1f);
            if (c.playerIdx > -1)
            {
                var totals = AffixValues.For(c);
                if (totals.Count > 0)
                {
                    double recoveryKnockback = AffixRules.Get(
                        totals,
                        "MULT_STAGGER_KNOCKBACK_GETHIT"
                    );
                    if (recoveryKnockback != 0.0)
                        ratio *= Math.Max(0f, 1f - (float)recoveryKnockback);
                }
            }
            if (Math.Abs(ratio - 1f) > 0.0001f) c.traj.X *= ratio;
        }

        [HarmonyPatch(typeof(HitAnim), nameof(HitAnim.DoHitAnim))]
        [HarmonyPostfix]
        private static void DoHitAnimPostfix(Character c, Particle p)
        {
            if (c == null) return;
            var sheet = RulesLibrary.CharacterSheet;
            var globals = RulesLibrary.Globals;
            if (c.playerIdx < 0)
            {
                if (StaggerStatePatch.WasPoiseBroken) StaggerPoiseState.OnPoiseBreak(c);
                return;
            }
            if (p == null || c.stats == null) return;
            bool hasPoiseRatio = !sheet.IsEmpty && sheet.Has("stagger", "Stagger_BigHitPoiseRatio");
            bool hasWeightRatio = !sheet.IsEmpty && sheet.Has("stagger", "Stagger_BigHitWeightRatio");
            if (!hasPoiseRatio && !hasWeightRatio) return;
            if (HitFunctions.GetBigHit(p) == 0) return;
            float poiseRatio = sheet.Number("stagger", "Stagger_BigHitPoiseRatio", 0f);
            float weightRatio = sheet.Number("stagger", "Stagger_BigHitWeightRatio", 0f);
            if (poiseRatio <= 0f && weightRatio <= 0f) return;
            float maxPoise = c.stats.GetMaxPoise();
            float poiseFactor = maxPoise <= 0f ? 0f : maxPoise / (maxPoise + RulesAccess.PoiseDivisor());
            float weightPerc = RulesAccess.GetWeightPerc(c, null);
            float reduction = AffixFormulas.BigHitReduction(
                poiseFactor,
                weightPerc,
                poiseRatio,
                weightRatio
            );
            if (reduction <= 0f) return;
            float factor = 1f - reduction;
            c.traj.X *= factor;
            c.traj.Y *= factor;
        }
    }

    [HarmonyPatch]
    public static class SanctuaryRulesPatch
    {
        internal static int RedPotions()
        {
            float value = RulesLibrary.CharacterSheet.Number("sanctuary", "RedPotions", 3f);
            int count = (int)Math.Round(value);
            return count < 0 ? 0 : count > 999 ? 999 : count;
        }

        internal static int SanctuaryExtraCount(int item)
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty) return 0;
            float value = 0f;
            switch (item)
            {
                case 0:
                    value = sheet.Number("sanctuary", "CreedItemOne", 0f);
                    break;
                case 1:
                    value =
                        sheet.Number("sanctuary", "BluePotions", 0f)
                        + sheet.Number("sanctuary", "CreedItemTwo", 0f);
                    break;
                case 2:
                    value = sheet.Number("sanctuary", "CreedItemThree", 0f);
                    break;
                case 3:
                    value = sheet.Number("sanctuary", "CreedItemFour", 0f);
                    break;
            }
            int count = (int)Math.Round(value);
            return count < 0 ? 0 : count > 999 ? 999 : count;
        }

        internal static float NpcSanctuaryMultiplier()
        {
            return RulesLibrary.CharacterSheet.Number(
                "sanctuary",
                "NPCSanctuaryMultiplier",
                0.1f
            );
        }

        [HarmonyPatch(typeof(Sanctuary), "AddCreedItem")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> AddCreedItemTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            int redIndex = -1;
            for (int i = 0; i < source.Count; i++)
            {
                int value;
                if (!RulesIl.IsIntConstant(source[i], out value) || value != 3) continue;
                for (int j = i + 1; j < Math.Min(source.Count, i + 12); j++)
                {
                    var field = source[j].operand as FieldInfo;
                    if (field != null && field.Name == "itemClass")
                    {
                        if (redIndex >= 0)
                        {
                            Plugin.Instance?.Log.LogWarning(
                                "[Rules] Sanctuary.AddCreedItem: multiple red potion constants."
                            );
                            return instructions;
                        }
                        redIndex = i;
                        break;
                    }
                }
            }
            if (redIndex < 0)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] Sanctuary.AddCreedItem: red potion constant not found."
                );
                return instructions;
            }
            int countLocal = -1;
            for (int i = redIndex + 1; i < Math.Min(source.Count, redIndex + 16); i++)
            {
                if (RulesIl.IsLocalStore(source[i]))
                {
                    countLocal = RulesIl.LocalIndex(source[i]);
                    break;
                }
            }
            int creedLevelIndex = -1;
            for (int i = source.Count - 1; i >= 0; i--)
            {
                var field = source[i].operand as FieldInfo;
                if (
                    source[i].opcode == OpCodes.Ldfld
                    && field != null
                    && field.Name == "creedLevel"
                )
                {
                    creedLevelIndex = i;
                    break;
                }
            }
            if (countLocal < 0 || creedLevelIndex < 0)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] Sanctuary.AddCreedItem: creed loadout count pattern not found."
                );
                return instructions;
            }

            var result = new List<CodeInstruction>(source.Count + 6);
            for (int i = 0; i < source.Count; i++)
            {
                if (i == redIndex)
                {
                    result.Add(
                        RulesIl.CloneWith(
                            source[i],
                            OpCodes.Call,
                            AccessTools.Method(typeof(SanctuaryRulesPatch), nameof(RedPotions))
                        )
                    );
                    continue;
                }
                if (i == creedLevelIndex)
                {
                    CodeInstruction loadNum;
                    if (!RulesIl.TryFindLocalLoad(source, countLocal, out loadNum))
                        loadNum = RulesIl.MakeLocalLoad(countLocal, null);
                    var first = new CodeInstruction(loadNum.opcode, loadNum.operand);
                    first.labels.AddRange(source[i].labels);
                    first.blocks.AddRange(source[i].blocks);
                    source[i].labels.Clear();
                    source[i].blocks.Clear();
                    result.Add(first);
                    result.Add(RulesIl.MakeArgLoad(source, 2));
                    result.Add(
                        new CodeInstruction(
                            OpCodes.Call,
                            AccessTools.Method(
                                typeof(SanctuaryRulesPatch),
                                nameof(SanctuaryExtraCount)
                            )
                        )
                    );
                    result.Add(new CodeInstruction(OpCodes.Add));
                    CodeInstruction storeTemplate = null;
                    foreach (var candidate in source)
                    {
                        if (
                            RulesIl.IsLocalStore(candidate)
                            && RulesIl.LocalIndex(candidate) == countLocal
                        )
                        {
                            storeTemplate = candidate;
                            break;
                        }
                    }
                    if (storeTemplate != null)
                        result.Add(new CodeInstruction(storeTemplate.opcode, storeTemplate.operand));
                    else
                        result.Add(new CodeInstruction(OpCodes.Stloc_S, (byte)countLocal));
                    result.Add(source[i]);
                    continue;
                }
                result.Add(source[i]);
            }
            return result;
        }

        [HarmonyPatch(typeof(Storefront), nameof(Storefront.SelectedUpdate))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> StorefrontTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.ReplaceFloatWithGetter(
                instructions,
                0.1f,
                AccessTools.Method(
                    typeof(SanctuaryRulesPatch),
                    nameof(NpcSanctuaryMultiplier)
                ),
                1
            );
        }
    }

    [HarmonyPatch]
    public static class TwoHandStrengthPatch
    {
        [HarmonyPatch(typeof(InvLoot), "GetScaledValue")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> GetScaledValueTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.WrapArgLoadsWithCall(
                instructions,
                4,
                AccessTools.Method(typeof(RulesAccess), nameof(RulesAccess.AllowTwoHandStrength))
            );
        }

        [HarmonyPatch(typeof(InvLoot), "GetLockedElementalDamageVal")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> GetLockedElementalDamageValTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.WrapArgLoadsWithCall(
                instructions,
                4,
                AccessTools.Method(typeof(RulesAccess), nameof(RulesAccess.AllowTwoHandStrength))
            );
        }
    }

    [HarmonyPatch]
    public static class DamageVarianceAndElementalPatch
    {
        internal static float FireBurstRatio()
        {
            return RulesLibrary.Globals.Number("fireDamageRules", "FireBurstDamRatio_Val", 0.75f);
        }

        internal static float FireDotRatio()
        {
            return RulesLibrary.Globals.Number("fireDamageRules", "FireDotRatio_Val", 0.25f);
        }

        internal static float LitBurstRatio()
        {
            return RulesLibrary.Globals.Number(
                "lightningDamageRules",
                "LitBurstDamRatio_Val",
                0.75f
            );
        }

        internal static float LitDotRatio()
        {
            return RulesLibrary.Globals.Number("lightningDamageRules", "LitDotRatio_Val", 0.25f);
        }

        internal static float PoisonDotRatio()
        {
            return RulesLibrary.Globals.Number("poisonDamageRules", "PoisonDotRatio_Val", 2f);
        }

        internal static float LitDrainStaminaRatio()
        {
            return RulesLibrary.Globals.Number(
                "lightningDamageRules",
                "LitDrainStaminaRatio_Val",
                0.05f
            );
        }

        private static bool IsWeaponParticle(Particle p)
        {
            return p.type == 5 || p.type == 11 || p.type == 117 || p.type == 126;
        }

        private static readonly string[] VariationIds =
        {
            "MULT_DAM_VAR_PLUS",
            "MULT_DAM_VAR_MINUS",
            "ADD_DAM_VAR_PLUS",
            "ADD_DAM_VAR_MINUS",
        };

        // Percent limits up and down, then flat ones. Null when the attacker has none.
        private static double[] Variation(Character attacker)
        {
            var totals = AffixValues.For(attacker);
            if (totals.Count == 0) return null;
            double[] limits = null;
            for (int i = 0; i < VariationIds.Length; i++)
            {
                double value = AffixRules.Get(totals, VariationIds[i]);
                if (value <= 0.0) continue;
                if (limits == null) limits = new double[VariationIds.Length];
                limits[i] = value;
            }
            return limits;
        }

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPrefix]
        private static bool DamagePrefix(Character c, Particle p, bool block, out float[] __state)
        {
            __state = null;
            if (c == null || p == null) return true;
            var globals = RulesLibrary.Globals;
            Character attacker = null;
            if (
                p.owner > -1
                && ProjectTower.character.CharMgr.character != null
                && p.owner < ProjectTower.character.CharMgr.character.Length
            )
                attacker = ProjectTower.character.CharMgr.character[p.owner];
            bool ownerIsPlayer = attacker != null && attacker.playerIdx > -1;

            if (
                !globals.IsEmpty
                && c.playerIdx < 0
                && ownerIsPlayer
                && globals.Bool("defenseRules", "UseEnemyEvade", false)
            )
            {
                float chance = globals.Number("defenseRules", "MaxEvadeChance", 0f);
                if (chance > 0f && RulesAccess.RandChance(Math.Min(1f, chance)))
                    return false;
            }

            float factor = 1f;
            var variation = ownerIsPlayer ? Variation(attacker) : null;
            if (variation == null && !globals.IsEmpty && ownerIsPlayer && c.playerIdx < 0 && IsWeaponParticle(p))
            {
                if (
                    globals.Has("damageRules", "UsePlayerWeaponVariance")
                    && globals.Bool("damageRules", "UsePlayerWeaponVariance", true)
                )
                {
                    factor *= RulesAccess.RandFloat(0.9f, 1.1f);
                }
            }
            else if (
                !globals.IsEmpty
                && !ownerIsPlayer
                && attacker != null
                && c.playerIdx > -1
                && globals.Bool("damageRules", "UseEnemyDamageVariance", false)
            )
            {
                float variance = globals.Number("damageRules", "EnemyAtkVariance_Val", 0f);
                if (variance > 0f)
                {
                    variance = Math.Min(1f, variance);
                    factor *= RulesAccess.RandFloat(1f - variance, 1f + variance);
                }
            }
            if (
                DefiledFlaskState.IsDefiled(c)
                && !globals.IsEmpty
                && globals.Has("defiledFlaskRules", "DefiledBonusDamageRatio")
            )
            {
                factor *= 1f + globals.Number("defiledFlaskRules", "DefiledBonusDamageRatio", 0.25f);
            }
            if (ownerIsPlayer && c.playerIdx < 0)
            {
                var attackerTotals = AffixValues.For(attacker);
                if (attackerTotals.Count > 0)
                {
                    bool melee = p.type == 5;
                    bool ranged = p.type == 11 || p.type == 117 || p.type == 126;
                    bool thrown = p.type == 61;
                    double critChance;
                    double critDamage;
                    if (melee)
                    {
                        critChance = AffixRules.Get(attackerTotals, "MULT_MELEE_ATK_CRIT_CHANCE");
                        critDamage = AffixRules.Get(attackerTotals, "MULT_MELEE_ATK_CRIT_DAM");
                    }
                    else if (ranged || thrown)
                    {
                        critChance = AffixRules.Get(attackerTotals, "MULT_HUNTER_ATK_CRIT_CHANCE");
                        critDamage = AffixRules.Get(attackerTotals, "MULT_HUNTER_ATK_CRIT_DAM");
                    }
                    else
                    {
                        critChance = AffixRules.Get(attackerTotals, "MULT_SPELL_CRIT_CHANCE");
                        critDamage = AffixRules.Get(attackerTotals, "MULT_SPELL_CRIT_DAM");
                    }
                    double chance = AffixFormulas.CritChance(critChance);
                    if (chance > 0.0 && RulesAccess.RandChance((float)chance))
                        factor *= (float)AffixFormulas.CritDamageMultiplier(critDamage, true);
                    double pierce = 0.0;
                    if (ranged) pierce = AffixRules.Get(attackerTotals, "CHANCE_PIERCING_ARROWS");
                    else if (thrown) pierce = AffixRules.Get(attackerTotals, "CHANCE_PIERCING_DAGGERS");
                    if (pierce > 0.0 && ProjectileRuntime.Pierce(p) == PierceMode.FollowWeapon)
                    {
                        int pass = PierceTracker.Record(p);
                        if (pass > 0) factor *= (float)Math.Pow(pierce, pass);
                    }
                }
            }
            if (variation != null && ProjectTower.hit.HitManager.hVal != null)
            {
                double total = 0.0;
                foreach (float value in ProjectTower.hit.HitManager.hVal)
                    if (value > 0f) total += value * factor;
                if (total > 0.0)
                {
                    double percentRoll = RulesAccess.RandFloat(0f, 1f);
                    double flatRoll = RulesAccess.RandFloat(0f, 1f);
                    double percent = 1.0 - variation[1] + (variation[0] + variation[1]) * percentRoll;
                    double flat = -variation[3] + (variation[2] + variation[3]) * flatRoll;
                    factor *= (float)(Math.Max(0.0, total * percent + flat) / total);
                }
            }
            if (
                Math.Abs(factor - 1f) > 0.0001f
                && ProjectTower.hit.HitManager.hVal != null
            )
            {
                var hVal = ProjectTower.hit.HitManager.hVal;
                var old = new float[hVal.Length];
                Array.Copy(hVal, old, old.Length);
                for (int i = 0; i < hVal.Length; i++)
                    if (hVal[i] > 0f) hVal[i] *= factor;
                __state = old;
            }
            return true;
        }

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPostfix]
        private static void DamagePostfix(float[] __state)
        {
            if (__state == null) return;
            var hVal = ProjectTower.hit.HitManager.hVal;
            if (hVal == null) return;
            Array.Copy(__state, hVal, Math.Min(__state.Length, hVal.Length));
        }

        private static bool TryReplaceFloat(
            List<CodeInstruction> source,
            float value,
            MethodInfo[] getters,
            out List<CodeInstruction> result
        )
        {
            result = new List<CodeInstruction>(source.Count);
            int occurrence = 0;
            foreach (var instruction in source)
            {
                float operand;
                if (
                    instruction.opcode == OpCodes.Ldc_R4
                    && instruction.operand is float
                    && Math.Abs((operand = (float)instruction.operand) - value) < 0.00001f
                )
                {
                    if (occurrence >= getters.Length) return false;
                    result.Add(RulesIl.CloneWith(instruction, OpCodes.Call, getters[occurrence]));
                    occurrence++;
                    continue;
                }
                result.Add(instruction);
            }
            return occurrence == getters.Length;
        }

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> DamageTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            List<CodeInstruction> current;
            if (
                !TryReplaceFloat(
                    source,
                    0.75f,
                    new[]
                    {
                        AccessTools.Method(typeof(DamageVarianceAndElementalPatch), "LitBurstRatio"),
                        AccessTools.Method(typeof(DamageVarianceAndElementalPatch), "FireBurstRatio"),
                    },
                    out current
                )
            )
            {
                Plugin.Instance?.Log.LogWarning("[Rules] HitDamage.Damage: elemental burst pattern not found.");
                return source;
            }
            List<CodeInstruction> next;
            if (
                !TryReplaceFloat(
                    current,
                    0.25f,
                    new[]
                    {
                        AccessTools.Method(typeof(DamageVarianceAndElementalPatch), "LitDotRatio"),
                        AccessTools.Method(typeof(DamageVarianceAndElementalPatch), "FireDotRatio"),
                    },
                    out next
                )
            )
            {
                Plugin.Instance?.Log.LogWarning("[Rules] HitDamage.Damage: elemental dot pattern not found.");
                return source;
            }
            return next;
        }

        [HarmonyPatch(typeof(CharBuffs), nameof(CharBuffs.Update))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> CharBuffsUpdateTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return RulesIl.ReplaceFloatWithGetter(
                instructions,
                0.05f,
                AccessTools.Method(
                    typeof(DamageVarianceAndElementalPatch),
                    "LitDrainStaminaRatio"
                ),
                1
            );
        }
    }
}
