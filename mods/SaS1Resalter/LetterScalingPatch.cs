using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using LootEdit;
using Microsoft.Xna.Framework;
using ProjectTower.character;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>
    /// Reads scaling letter thresholds from rules/letterscaling.json. Missing or invalid entries
    /// keep the vanilla thresholds, which match the game's hardcoded 36 - (int)(value * 2) formula.
    /// </summary>
    public static class LetterScalingLibrary
    {
        private static readonly string[] Keys = { "S_Tier", "A_Tier", "B_Tier", "C_Tier", "D_Tier", "E_Tier" };
        private static readonly float[] Defaults = { 3.0f, 2.5f, 2.0f, 1.5f, 1.0f, 0.0f };
        private static readonly object Gate = new object();
        private static float[] _thresholds = (float[])Defaults.Clone();

        public static void Reload()
        {
            var thresholds = (float[])Defaults.Clone();
            var root = SidecarConfigLoader.ReadObject("rules/letterscaling.json", 1);
            var entries = MiniJson.AsObject(MiniJson.Field(root, "entries"));
            if (entries != null)
            {
                foreach (var pair in entries)
                {
                    int index = KeyIndex(pair.Key);
                    if (index < 0) continue;
                    double value = MiniJson.Num(pair.Value, double.NaN);
                    if (double.IsNaN(value) || double.IsInfinity(value) || value < 0.0) continue;
                    thresholds[index] = (float)value;
                }
            }
            lock (Gate)
            {
                _thresholds = thresholds;
            }
        }

        private static int KeyIndex(string key)
        {
            if (string.IsNullOrEmpty(key)) return -1;
            string normalized = key.Trim().ToLowerInvariant().Replace("_", string.Empty);
            switch (normalized)
            {
                case "stier":
                case "s":
                    return 0;
                case "atier":
                case "a":
                    return 1;
                case "btier":
                case "b":
                    return 2;
                case "ctier":
                case "c":
                    return 3;
                case "dtier":
                case "d":
                    return 4;
                case "etier":
                case "e":
                    return 5;
                default:
                    return -1;
            }
        }

        public static int IndexForValue(float value)
        {
            var thresholds = _thresholds;
            for (int i = 0; i < thresholds.Length; i++)
            {
                if (value >= thresholds[i]) return 30 + i;
            }
            return 35;
        }
    }

    /// <summary>
    /// Replaces the inline vanilla scaling letter grade formula in InvPicker.DrawItemInfo with
    /// LetterScalingLibrary.IndexForValue so the sidecar thresholds control the displayed letter.
    /// </summary>
    [HarmonyPatch]
    public static class LetterScalingPatch
    {
        private static readonly MethodInfo IndexMethod = AccessTools.Method(
            typeof(LetterScalingLibrary),
            nameof(LetterScalingLibrary.IndexForValue)
        );

        [HarmonyTargetMethod]
        private static MethodBase TargetMethod()
        {
            return AccessTools.Method(
                typeof(InvPicker),
                "DrawItemInfo",
                new[]
                {
                    typeof(Rectangle),
                    typeof(int),
                    typeof(float),
                    typeof(float),
                    typeof(Player),
                    typeof(List<int>),
                    typeof(int),
                    typeof(Character),
                    typeof(LootDef[]),
                    typeof(InvLoot[]),
                    typeof(InvLoot),
                    typeof(float),
                    typeof(int),
                    typeof(int),
                    typeof(float),
                }
            );
        }

        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(IEnumerable<CodeInstruction> instructions)
        {
            var source = new List<CodeInstruction>(instructions);
            var result = new List<CodeInstruction>();
            int replaced = 0;
            for (int i = 0; i < source.Count; i++)
            {
                if (IsConstant36(source[i]) && i + 5 < source.Count &&
                    IsLoadLocal(source[i + 1]) &&
                    IsFloat2(source[i + 2]) &&
                    source[i + 3].opcode == OpCodes.Mul &&
                    source[i + 4].opcode == OpCodes.Conv_I4 &&
                    source[i + 5].opcode == OpCodes.Sub)
                {
                    var load = new CodeInstruction(source[i + 1].opcode, source[i + 1].operand);
                    for (int skip = i; skip <= i + 5; skip++)
                    {
                        load.labels.AddRange(source[skip].labels);
                        load.blocks.AddRange(source[skip].blocks);
                    }
                    result.Add(load);
                    result.Add(new CodeInstruction(OpCodes.Call, IndexMethod));
                    i += 5;
                    replaced++;
                    continue;
                }
                result.Add(source[i]);
            }
            if (replaced != 1)
            {
                if (Plugin.Instance != null)
                    Plugin.Instance.Log.LogWarning(
                        "[LetterScaling] Expected 1 scaling formula in InvPicker.DrawItemInfo, replaced " + replaced + "."
                    );
                return source;
            }
            return result;
        }

        private static bool IsConstant36(CodeInstruction instruction)
        {
            if (instruction.opcode == OpCodes.Ldc_I4_S)
                return Convert.ToInt32(instruction.operand) == 36;
            if (instruction.opcode == OpCodes.Ldc_I4)
                return Convert.ToInt32(instruction.operand) == 36;
            return false;
        }

        private static bool IsLoadLocal(CodeInstruction instruction)
        {
            return instruction.opcode == OpCodes.Ldloc ||
                   instruction.opcode == OpCodes.Ldloc_S ||
                   instruction.opcode == OpCodes.Ldloc_0 ||
                   instruction.opcode == OpCodes.Ldloc_1 ||
                   instruction.opcode == OpCodes.Ldloc_2 ||
                   instruction.opcode == OpCodes.Ldloc_3;
        }

        private static bool IsFloat2(CodeInstruction instruction)
        {
            return instruction.opcode == OpCodes.Ldc_R4 &&
                   Math.Abs(Convert.ToSingle(instruction.operand) - 2f) < 0.0001f;
        }
    }
}
