using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;

namespace SaS1Resalter
{
    /// <summary>Small IL helpers shared by the rules transpilers.</summary>
    internal static class RulesIl
    {
        public static bool IsLocalLoad(CodeInstruction instruction)
        {
            var op = instruction.opcode;
            return op == OpCodes.Ldloc
                || op == OpCodes.Ldloc_S
                || op == OpCodes.Ldloc_0
                || op == OpCodes.Ldloc_1
                || op == OpCodes.Ldloc_2
                || op == OpCodes.Ldloc_3;
        }

        public static bool IsLocalStore(CodeInstruction instruction)
        {
            var op = instruction.opcode;
            return op == OpCodes.Stloc
                || op == OpCodes.Stloc_S
                || op == OpCodes.Stloc_0
                || op == OpCodes.Stloc_1
                || op == OpCodes.Stloc_2
                || op == OpCodes.Stloc_3;
        }

        public static int LocalIndex(CodeInstruction instruction)
        {
            var op = instruction.opcode;
            if (op == OpCodes.Ldloc_0 || op == OpCodes.Stloc_0) return 0;
            if (op == OpCodes.Ldloc_1 || op == OpCodes.Stloc_1) return 1;
            if (op == OpCodes.Ldloc_2 || op == OpCodes.Stloc_2) return 2;
            if (op == OpCodes.Ldloc_3 || op == OpCodes.Stloc_3) return 3;
            var lvi = instruction.operand as LocalVariableInfo;
            if (lvi != null) return lvi.LocalIndex;
            var lb = instruction.operand as LocalBuilder;
            if (lb != null) return lb.LocalIndex;
            if (instruction.operand is int) return (int)instruction.operand;
            if (instruction.operand is short) return (short)instruction.operand;
            if (instruction.operand is byte) return (byte)instruction.operand;
            return -1;
        }

        public static CodeInstruction MakeLocalLoad(int index, object originalOperand)
        {
            if (originalOperand is LocalVariableInfo || originalOperand is LocalBuilder)
            {
                return new CodeInstruction(OpCodes.Ldloc, originalOperand);
            }
            if (index >= 0)
            {
                return new CodeInstruction(OpCodes.Ldloc_S, (byte)index);
            }
            return new CodeInstruction(OpCodes.Ldloc, originalOperand);
        }

        public static bool TryFindLocalLoad(List<CodeInstruction> source, int index, out CodeInstruction load)
        {
            foreach (var instruction in source)
            {
                if (IsLocalLoad(instruction) && LocalIndex(instruction) == index)
                {
                    load = instruction;
                    return true;
                }
            }
            load = null;
            return false;
        }

        public static CodeInstruction CloneWith(CodeInstruction original, OpCode opcode, object operand)
        {
            var replacement = new CodeInstruction(opcode, operand);
            replacement.labels.AddRange(original.labels);
            replacement.blocks.AddRange(original.blocks);
            return replacement;
        }

        public static int ArgIndex(CodeInstruction instruction)
        {
            var op = instruction.opcode;
            if (op == OpCodes.Ldarg_0) return 0;
            if (op == OpCodes.Ldarg_1) return 1;
            if (op == OpCodes.Ldarg_2) return 2;
            if (op == OpCodes.Ldarg_3) return 3;
            if (op == OpCodes.Ldarg || op == OpCodes.Ldarg_S)
            {
                if (instruction.operand is byte) return (byte)instruction.operand;
                if (instruction.operand is short) return (short)instruction.operand;
                if (instruction.operand is int) return (int)instruction.operand;
            }
            return -1;
        }

        public static CodeInstruction MakeArgLoad(List<CodeInstruction> source, int index)
        {
            foreach (var instruction in source)
            {
                if (ArgIndex(instruction) == index)
                    return new CodeInstruction(instruction.opcode, instruction.operand);
            }
            return new CodeInstruction(OpCodes.Ldarg_S, (byte)index);
        }

        public static IEnumerable<CodeInstruction> ReplaceFloatWithGetter(
            IEnumerable<CodeInstruction> instructions,
            float value,
            MethodInfo getter,
            int expectedCount
        )
        {
            var source = new List<CodeInstruction>(instructions);
            if (getter == null) return source;
            var result = new List<CodeInstruction>(source.Count);
            int replaced = 0;
            foreach (var instruction in source)
            {
                float operand;
                if (
                    instruction.opcode == OpCodes.Ldc_R4
                    && instruction.operand is float
                    && Math.Abs((operand = (float)instruction.operand) - value) < 0.00001f
                )
                {
                    result.Add(CloneWith(instruction, OpCodes.Call, getter));
                    replaced++;
                }
                else
                {
                    result.Add(instruction);
                }
            }
            if (expectedCount >= 0 && replaced != expectedCount)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] "
                        + getter.DeclaringType?.Name
                        + "."
                        + getter.Name
                        + ": expected "
                        + expectedCount
                        + " float "
                        + value
                        + " constant(s), found "
                        + replaced
                );
                return source;
            }
            return result;
        }

        public static IEnumerable<CodeInstruction> ReplaceIntWithGetter(
            IEnumerable<CodeInstruction> instructions,
            int value,
            MethodInfo getter,
            int expectedCount
        )
        {
            var source = new List<CodeInstruction>(instructions);
            if (getter == null) return source;
            var result = new List<CodeInstruction>(source.Count);
            int replaced = 0;
            foreach (var instruction in source)
            {
                int operand;
                if (IsIntConstant(instruction, out operand) && operand == value)
                {
                    result.Add(CloneWith(instruction, OpCodes.Call, getter));
                    replaced++;
                }
                else
                {
                    result.Add(instruction);
                }
            }
            if (expectedCount >= 0 && replaced != expectedCount)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] "
                        + getter.DeclaringType?.Name
                        + "."
                        + getter.Name
                        + ": expected "
                        + expectedCount
                        + " int "
                        + value
                        + " constant(s), found "
                        + replaced
                );
                return source;
            }
            return result;
        }

        public static bool IsIntConstant(CodeInstruction instruction, out int value)
        {
            var op = instruction.opcode;
            if (op == OpCodes.Ldc_I4_M1) { value = -1; return true; }
            if (op == OpCodes.Ldc_I4_0) { value = 0; return true; }
            if (op == OpCodes.Ldc_I4_1) { value = 1; return true; }
            if (op == OpCodes.Ldc_I4_2) { value = 2; return true; }
            if (op == OpCodes.Ldc_I4_3) { value = 3; return true; }
            if (op == OpCodes.Ldc_I4_4) { value = 4; return true; }
            if (op == OpCodes.Ldc_I4_5) { value = 5; return true; }
            if (op == OpCodes.Ldc_I4_6) { value = 6; return true; }
            if (op == OpCodes.Ldc_I4_7) { value = 7; return true; }
            if (op == OpCodes.Ldc_I4_8) { value = 8; return true; }
            if (op == OpCodes.Ldc_I4 || op == OpCodes.Ldc_I4_S)
                return TryIntOperand(instruction.operand, out value);
            value = 0;
            return false;
        }

        public static IEnumerable<CodeInstruction> ReplaceFloatOccurrencesWithGetters(
            IEnumerable<CodeInstruction> instructions,
            float value,
            MethodInfo[] getters,
            int expectedOccurrences
        )
        {
            var source = new List<CodeInstruction>(instructions);
            if (getters == null || getters.Length == 0) return source;
            var result = new List<CodeInstruction>(source.Count);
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
                    var getter = occurrence < getters.Length ? getters[occurrence] : null;
                    occurrence++;
                    if (getter != null)
                    {
                        result.Add(CloneWith(instruction, OpCodes.Call, getter));
                        continue;
                    }
                }
                result.Add(instruction);
            }
            if (expectedOccurrences >= 0 && occurrence != expectedOccurrences)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] Expected "
                        + expectedOccurrences
                        + " float "
                        + value
                        + " constant(s), found "
                        + occurrence
                );
                return source;
            }
            return result;
        }

        public static IEnumerable<CodeInstruction> ReplaceFloatOccurrenceWithGetter(
            IEnumerable<CodeInstruction> instructions,
            float value,
            int occurrence,
            MethodInfo getter
        )
        {
            var source = new List<CodeInstruction>(instructions);
            if (getter == null) return source;
            var result = new List<CodeInstruction>(source.Count);
            int seen = 0;
            foreach (var instruction in source)
            {
                float operand;
                if (
                    instruction.opcode == OpCodes.Ldc_R4
                    && instruction.operand is float
                    && Math.Abs((operand = (float)instruction.operand) - value) < 0.00001f
                )
                {
                    seen++;
                    if (seen == occurrence)
                    {
                        result.Add(CloneWith(instruction, OpCodes.Call, getter));
                        continue;
                    }
                }
                result.Add(instruction);
            }
            if (seen < occurrence)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] Expected at least "
                        + occurrence
                        + " float "
                        + value
                        + " constant(s), found "
                        + seen
                );
                return source;
            }
            return result;
        }

        public static IEnumerable<CodeInstruction> WrapArgLoadsWithCall(
            IEnumerable<CodeInstruction> instructions,
            int argIndex,
            MethodInfo wrapper
        )
        {
            var source = new List<CodeInstruction>(instructions);
            if (wrapper == null) return source;
            var result = new List<CodeInstruction>(source.Count);
            int wrapped = 0;
            foreach (var instruction in source)
            {
                if (ArgIndex(instruction) == argIndex)
                {
                    result.Add(instruction);
                    result.Add(new CodeInstruction(OpCodes.Call, wrapper));
                    wrapped++;
                }
                else
                {
                    result.Add(instruction);
                }
            }
            if (wrapped == 0)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] Could not find argument "
                        + argIndex
                        + " loads to wrap for "
                        + wrapper.Name
                );
                return source;
            }
            return result;
        }

        private static bool TryIntOperand(object operand, out int value)
        {
            if (operand is int)
            {
                value = (int)operand;
                return true;
            }
            if (operand is short)
            {
                value = (short)operand;
                return true;
            }
            if (operand is sbyte)
            {
                value = (sbyte)operand;
                return true;
            }
            if (operand is byte)
            {
                value = (byte)operand;
                return true;
            }
            value = 0;
            return false;
        }
    }
}
