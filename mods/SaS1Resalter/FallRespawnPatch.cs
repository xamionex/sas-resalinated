using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using ProjectTower.character.update;
using ProjectTower.gamestate;
using ProjectTower.map;

namespace SaS1Resalter
{
    /// <summary>
    /// Fall damage ratios from rules/charactersheet.json fallDamage. The DeathAltPain value is
    /// loaded but has no vanilla constant to replace, so it stays pending.
    /// </summary>
    [HarmonyPatch]
    public static class FallDamagePatch
    {
        [ThreadStatic]
        private static ProjectTower.character.Character _landing;

        private static float Scale(float value)
        {
            if (_landing == null) return value;
            var totals = AffixValues.For(_landing);
            if (totals.Count == 0) return value;
            double reduction = AffixRules.Get(totals, "MULT_FALL_DAMAGE_REDUCT");
            if (reduction == 0.0) return value;
            return value * Math.Max(0f, 1f - (float)reduction);
        }

        private static float Pain()
        {
            return Scale(RulesLibrary.CharacterSheet.Number("fallDamage", "fall_Pain", 0.25f));
        }

        private static float LedgePain()
        {
            return Scale(RulesLibrary.CharacterSheet.Number("fallDamage", "fall_LedgePain", 0.49f));
        }

        private static float GreaterPain()
        {
            if (
                _landing != null
                && _landing.playerIdx > -1
                && RulesAccess.FallingDeath(_landing)
                && FallAltPain.OnFallNoDeath(_landing)
            )
            {
                float altPain = RulesLibrary.CharacterSheet.Number(
                    "fallDamage",
                    "fall_DeathAltPain",
                    0.99f
                );
                return Scale(altPain);
            }
            return Scale(RulesLibrary.CharacterSheet.Number("fallDamage", "fall_GreaterPain", 0.49f));
        }

        [HarmonyPatch(typeof(CharMovement), nameof(CharMovement.Land))]
        [HarmonyPrefix]
        private static void LandPrefix(CharMovement __instance)
        {
            _landing = RulesAccess.MovementCharacter(__instance);
        }

        [HarmonyPatch(typeof(CharMovement), nameof(CharMovement.Land))]
        [HarmonyPostfix]
        private static void LandPostfix()
        {
            _landing = null;
        }

        private static MethodInfo M(string name)
        {
            return AccessTools.Method(typeof(FallDamagePatch), name);
        }

        [HarmonyPatch(typeof(CharMovement), nameof(CharMovement.Land))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> LandTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            if (RulesLibrary.CharacterSheet.IsEmpty) return source;
            var pain = M("Pain");
            var ledge = M("LedgePain");
            var greater = M("GreaterPain");
            int minorCount = 0;
            int major49 = 0;
            int replaced = 0;
            var result = new List<CodeInstruction>(source.Count);
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                if (
                    instruction.opcode == OpCodes.Ldc_R4
                    && instruction.operand is float
                    && i > 0
                    && IsGetMaxHPCall(source[i - 1])
                )
                {
                    float value = (float)instruction.operand;
                    MethodInfo getter = null;
                    if (Math.Abs(value - 0.49f) < 0.0001f)
                    {
                        getter = major49 == 0 ? ledge : greater;
                        major49++;
                    }
                    else if (Math.Abs(value - 0.25f) < 0.0001f)
                    {
                        getter = pain;
                        minorCount++;
                    }
                    if (getter != null)
                    {
                        result.Add(RulesIl.CloneWith(instruction, OpCodes.Call, getter));
                        replaced++;
                        continue;
                    }
                }
                result.Add(instruction);
            }
            if (replaced != 3)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] CharMovement.Land: expected 3 fall damage constants, replaced "
                        + replaced
                        + "."
                );
                return source;
            }
            return result;
        }

        private static bool IsGetMaxHPCall(CodeInstruction instruction)
        {
            if (instruction.opcode != OpCodes.Call && instruction.opcode != OpCodes.Callvirt)
                return false;
            var method = instruction.operand as MethodInfo;
            return method != null && method.Name == "GetMaxHP";
        }
    }

    /// <summary>Respawn starting and default coordinates from rules/charactersheet.json.</summary>
    [HarmonyPatch]
    public static class RespawnPatch
    {
        private static float StartX()
        {
            var sheet = RulesLibrary.CharacterSheet;
            float value;
            sheet.Point("deathRespawn", "Respawn_StartingLocation", 3377f, 4951f, out value, out var y);
            return value;
        }

        private static float StartY()
        {
            var sheet = RulesLibrary.CharacterSheet;
            sheet.Point("deathRespawn", "Respawn_StartingLocation", 3377f, 4951f, out var x, out float value);
            return value;
        }

        private static float DefaultX()
        {
            var sheet = RulesLibrary.CharacterSheet;
            sheet.Point("deathRespawn", "Respawn_DefaultLocation", 900f, 14800f, out float value, out var y);
            return value;
        }

        private static float DefaultY()
        {
            var sheet = RulesLibrary.CharacterSheet;
            sheet.Point("deathRespawn", "Respawn_DefaultLocation", 900f, 14800f, out var x, out float value);
            return value;
        }

        private static MethodInfo M(string name)
        {
            return AccessTools.Method(typeof(RespawnPatch), name);
        }

        private static IEnumerable<CodeInstruction> Apply(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var result = RulesIl.ReplaceFloatWithGetter(instructions, 3377f, M("StartX"), 1);
            result = RulesIl.ReplaceFloatWithGetter(result, 4951f, M("StartY"), 1);
            result = RulesIl.ReplaceFloatWithGetter(result, 900f, M("DefaultX"), 1);
            result = RulesIl.ReplaceFloatWithGetter(result, 14800f, M("DefaultY"), 1);
            return result;
        }

        [HarmonyPatch(typeof(NewGameManager), nameof(NewGameManager.NewGame))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> NewGameTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return Apply(instructions);
        }

        [HarmonyPatch(typeof(MapMgr), "CheckSafeSanctuary")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> CheckSafeSanctuaryTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var result = RulesIl.ReplaceFloatWithGetter(instructions, 900f, M("DefaultX"), 1);
            result = RulesIl.ReplaceFloatWithGetter(result, 14800f, M("DefaultY"), 1);
            return result;
        }
    }
}
