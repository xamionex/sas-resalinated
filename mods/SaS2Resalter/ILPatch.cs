using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;

namespace SaS2Resalter;

/// <summary>
/// Replaces inline constants with getter calls. The method is left unchanged, with a log line,
/// when the constant does not appear the expected number of times.
/// </summary>
public static class ILPatch
{
    /// <param name="load">Instructions that push the getter's arguments.</param>
    /// <param name="firstOnly">Replace only the first of the expected occurrences.</param>
    public static List<CodeInstruction> Constant(
        IEnumerable<CodeInstruction> instructions,
        object value,
        int expected,
        MethodInfo getter,
        MethodBase original,
        Func<IEnumerable<CodeInstruction>> load = null,
        bool firstOnly = false)
    {
        var source = instructions.ToList();
        var opcode = value is double ? OpCodes.Ldc_R8 : OpCodes.Ldc_R4;
        bool Matches(CodeInstruction i) => i.opcode == opcode && value.Equals(i.operand);

        var count = source.Count(Matches);
        if (count != expected)
        {
            RuleStore.Log?.Invoke("[Rules] Expected " + expected + " of constant " + value + " in "
                + original?.DeclaringType?.Name + "." + original?.Name + ", found " + count + ". Keeping vanilla.");
            return source;
        }

        var result = new List<CodeInstruction>();
        var replaced = false;
        foreach (var instruction in source)
        {
            if (!Matches(instruction) || (firstOnly && replaced))
            {
                result.Add(instruction);
                continue;
            }
            var added = load?.Invoke().ToList() ?? new List<CodeInstruction>();
            added.Add(new CodeInstruction(OpCodes.Call, getter));
            added[0].labels.AddRange(instruction.labels);
            added[0].blocks.AddRange(instruction.blocks);
            result.AddRange(added);
            replaced = true;
        }
        return result;
    }
}
