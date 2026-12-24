using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.particles;

namespace SaS1Resalter
{
    /// <summary>
    /// Consumes rules/hitstable.json without replacing the vanilla hit pipeline. Damage and stagger
    /// postfixes scale the vanilla result by the ratio between the configured trigger value and
    /// the vanilla trigger default, so an unchanged row is a no-op and a changed row lands on the
    /// configured percentage. Stamina cost and regen freeze replace the trigger switch values in
    /// CharTrigs.UpdateTrigs before the vanilla modifiers apply.
    /// </summary>
    [HarmonyPatch]
    public static class HitTablePatch
    {
        private static void WarnMissing(string message)
        {
            Plugin.Instance?.Log.LogWarning("[HitTable] " + message);
        }

        [HarmonyPatch(
            typeof(CharTrigs),
            nameof(CharTrigs.UpdateTrigs),
            new[]
            {
                typeof(Vector2),
                typeof(float),
                typeof(int),
                typeof(int),
                typeof(Character),
                typeof(int),
                typeof(bool),
                typeof(int),
                typeof(float),
                typeof(float),
            }
        )]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> UpdateTrigsTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);

            int burnCall = -1;
            for (int i = 0; i < source.Count; i++)
            {
                var method = source[i].operand as MethodInfo;
                if (method == null || method.DeclaringType != typeof(CharUpdate)) continue;
                if (method.Name != "BurnStamina") continue;
                if (source[i].opcode != OpCodes.Callvirt && source[i].opcode != OpCodes.Call) continue;
                burnCall = i;
                break;
            }
            if (burnCall < 3 || !RulesIl.IsLocalLoad(source[burnCall - 1]) || !RulesIl.IsLocalLoad(source[burnCall - 2]))
            {
                WarnMissing("CharTrigs.UpdateTrigs: BurnStamina call pattern not found, stamina rows stay vanilla.");
                return source;
            }
            int holdLocal = RulesIl.LocalIndex(source[burnCall - 1]);
            int burnLocal = RulesIl.LocalIndex(source[burnCall - 2]);

            int triggerLocal = -1;
            for (int i = 0; i + 2 < source.Count; i++)
            {
                if (source[i].opcode == OpCodes.Ldc_I4
                    && source[i].operand is int
                    && (int)source[i].operand == 1000
                    && source[i + 1].opcode == OpCodes.Sub
                    && RulesIl.IsLocalStore(source[i + 2]))
                {
                    triggerLocal = RulesIl.LocalIndex(source[i + 2]);
                    break;
                }
            }
            if (triggerLocal < 0)
            {
                WarnMissing("CharTrigs.UpdateTrigs: trigger id local not found, stamina rows stay vanilla.");
                return source;
            }

            int gateIndex = -1;
            for (int i = 0; i + 2 < source.Count; i++)
            {
                float constant;
                if (!RulesIl.IsLocalLoad(source[i]) || RulesIl.LocalIndex(source[i]) != burnLocal) continue;
                if (source[i + 1].opcode != OpCodes.Ldc_R4 || !(source[i + 1].operand is float)) continue;
                constant = (float)source[i + 1].operand;
                if (Math.Abs(constant + 1f) > 0.00001f) continue;
                if (!IsBranch(source[i + 2].opcode)) continue;
                gateIndex = i;
                break;
            }

            CodeInstruction triggerTemplate;
            RulesIl.TryFindLocalLoad(source, triggerLocal, out triggerTemplate);
            var burnMethod = AccessTools.Method(typeof(HitTablePatch), nameof(StaminaBurn));
            var freezeMethod = AccessTools.Method(typeof(HitTablePatch), nameof(Freeze));
            var argTemplate = RulesIl.MakeArgLoad(source, 5);

            var result = new List<CodeInstruction>(source.Count + 12);
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                if (i == gateIndex)
                {
                    AddHelper(result, instruction, triggerTemplate, triggerLocal, burnLocal, argTemplate, burnMethod, true);
                }
                else if (i == burnCall - 2)
                {
                    AddHelper(result, instruction, triggerTemplate, triggerLocal, burnLocal, argTemplate, burnMethod, true);
                }
                else if (i == burnCall - 1)
                {
                    AddFreezeHelper(result, instruction, triggerTemplate, triggerLocal, holdLocal, freezeMethod);
                }
                else
                {
                    result.Add(instruction);
                }
            }
            return result;
        }

        private static bool IsBranch(OpCode opcode)
        {
            return opcode == OpCodes.Ble
                || opcode == OpCodes.Ble_S
                || opcode == OpCodes.Ble_Un
                || opcode == OpCodes.Ble_Un_S
                || opcode == OpCodes.Bgt
                || opcode == OpCodes.Bgt_S
                || opcode == OpCodes.Bgt_Un
                || opcode == OpCodes.Bgt_Un_S
                || opcode == OpCodes.Bge
                || opcode == OpCodes.Bge_S
                || opcode == OpCodes.Bge_Un
                || opcode == OpCodes.Bge_Un_S
                || opcode == OpCodes.Blt
                || opcode == OpCodes.Blt_S
                || opcode == OpCodes.Blt_Un
                || opcode == OpCodes.Blt_Un_S
                || opcode == OpCodes.Beq
                || opcode == OpCodes.Beq_S
                || opcode == OpCodes.Bne_Un
                || opcode == OpCodes.Bne_Un_S
                || opcode == OpCodes.Brfalse
                || opcode == OpCodes.Brfalse_S
                || opcode == OpCodes.Brtrue
                || opcode == OpCodes.Brtrue_S;
        }

        private static CodeInstruction TriggerLoad(CodeInstruction template, int index)
        {
            if (template != null)
                return new CodeInstruction(template.opcode, template.operand);
            return RulesIl.MakeLocalLoad(index, null);
        }

        private static void AddHelper(
            List<CodeInstruction> result,
            CodeInstruction original,
            CodeInstruction triggerTemplate,
            int triggerLocal,
            int valueLocal,
            CodeInstruction argTemplate,
            MethodInfo method,
            bool carry)
        {
            var first = TriggerLoad(triggerTemplate, triggerLocal);
            if (carry)
            {
                first.labels.AddRange(original.labels);
                first.blocks.AddRange(original.blocks);
            }
            result.Add(first);
            result.Add(RulesIl.MakeLocalLoad(valueLocal, original.operand));
            result.Add(new CodeInstruction(argTemplate.opcode, argTemplate.operand));
            result.Add(new CodeInstruction(OpCodes.Call, method));
        }

        private static void AddFreezeHelper(
            List<CodeInstruction> result,
            CodeInstruction original,
            CodeInstruction triggerTemplate,
            int triggerLocal,
            int valueLocal,
            MethodInfo method
        )
        {
            var first = TriggerLoad(triggerTemplate, triggerLocal);
            first.labels.AddRange(original.labels);
            first.blocks.AddRange(original.blocks);
            result.Add(first);
            result.Add(RulesIl.MakeLocalLoad(valueLocal, original.operand));
            result.Add(new CodeInstruction(OpCodes.Call, method));
        }

        internal static float StaminaBurn(int trigger, float vanilla, Character c)
        {
            var table = RulesLibrary.HitTable;
            if (!table.HasOverrides) return vanilla;
            bool oneHanded =
                c != null
                && c.equipment != null
                && c.equipment.active
                && c.equipment.loadoutIdx >= 0
                && c.equipment.twoHanded != null
                && c.equipment.loadoutIdx < c.equipment.twoHanded.Length
                && !c.equipment.twoHanded[c.equipment.loadoutIdx];
            return table.StaminaBurn(trigger, oneHanded, vanilla);
        }

        internal static float Freeze(int trigger, float vanilla)
        {
            var table = RulesLibrary.HitTable;
            if (!table.HasOverrides) return vanilla;
            return table.Freeze(trigger, vanilla);
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetDefaultAttackVal))]
        [HarmonyPostfix]
        private static void GetDefaultAttackValPostfix(
            CharStatsAttackVals __instance,
            Particle particle,
            int type,
            float elementalRingFac,
            ref float __result
        )
        {
            var table = RulesLibrary.HitTable;
            if (!table.HasOverrides || particle == null || particle.type != 5) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            float scale = table.DamageScale(particle.flags);
            if (scale != 1f) __result *= scale;
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetAttackPoiseDamage))]
        [HarmonyPostfix]
        private static void GetAttackPoiseDamagePostfix(
            CharStatsAttackVals __instance,
            Particle particle,
            ref float __result
        )
        {
            var table = RulesLibrary.HitTable;
            if (!table.HasOverrides || particle == null || particle.type != 5) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            float scale = table.StaggerScale(particle.flags);
            if (scale != 1f) __result *= scale;
        }
    }
}
