using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using ProjectMage.character;
using ProjectMage.hit;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>
/// Stamina regen, run speed, parry window and fall damage. The game shares this code with
/// monsters, so only player characters read the character sheet and item bonuses.
/// </summary>
[HarmonyPatch]
public static class PlayerMovementPatch
{
    private static float Player(Character c, string key, float vanilla)
    {
        return c != null && c.playerIdx > -1 ? RuleStore.SheetValue(key, vanilla) : vanilla;
    }

    private static float Regen(Character c) => Player(c, "stamina.Regen", 35f);
    private static float FallThreshold(Character c) => Player(c, "fallDamage.fall_Threshold", 800f);

    // Vanilla reads these only for players, so they need no character check.
    private static float RegenEquipFactor() => RuleStore.SheetValue("stamina.Regen_EquipFactor", 5f);
    private static float DodgeCost() => RuleStore.SheetValue("stamina.Cost_DodgeRoll", 15f);
    private static float SprintCost() => RuleStore.SheetValue("stamina.Cost_Sprint", 7.5f);
    private static float BlockStamina() => RuleStore.SheetValue("blockRules.BlockStaggerStaminaMultiplier", 1.25f);
    private static float RollFast() => RuleStore.SheetValue("mobility.Roll_Fast", 0.25f);
    private static float RollNormal() => RuleStore.SheetValue("mobility.Roll_Normal", 0.5f);
    private static float RollSlow() => RuleStore.SheetValue("mobility.Roll_Slow", 0.75f);
    private static float RollClunky() => RuleStore.SheetValue("mobility.Roll_Clunky", 1f);

    private static float Item(Character c, int field)
    {
        return c != null && c.playerIdx > -1 && ItemBonusPatch.Enabled
            ? ItemBonusPatch.Bonus(PlayerMgr.player[c.playerIdx], field)
            : 0f;
    }

    // The game deals (height - threshold) / divisor of max health, so a larger divisor means less damage.
    private static float FallDivisor(Character c)
    {
        var divisor = Player(c, "fallDamage.fall_Divisor", 3000f);
        var reduction = Item(c, ItemBonusRules.FallReduction);
        if (reduction != 0f) divisor /= Math.Max(0.000001f, 1f - reduction);
        if (Item(c, ItemBonusRules.NoFallDeath) <= 0f) return divisor;

        // Raise the divisor far enough that the fall leaves at least one health.
        var height = c.loc.Y - c.update.lastGroundedY - FallThreshold(c);
        var spare = Math.Max(c.hp - 1f, 0.001f);
        return height > 0f ? Math.Max(divisor, height * c.stats.GetMaxHP() / spare) : divisor;
    }

    private static float RunSpeed(float speed, Character c)
    {
        speed = Player(c, "mobility.RunSpeed_BaseSpeed", speed);
        var add = Item(c, ItemBonusRules.RunSpeedAdd);
        var mult = Item(c, ItemBonusRules.RunSpeedMult);
        return add == 0f && mult == 0f ? speed : Math.Max(0f, (speed + add) * (1f + mult));
    }

    private static MethodInfo Getter(string name) => AccessTools.Method(typeof(PlayerMovementPatch), name);

    private static CodeInstruction[] LoadField(MethodBase original, string field)
    {
        return new[]
        {
            new CodeInstruction(OpCodes.Ldarg_0),
            new CodeInstruction(OpCodes.Ldfld, AccessTools.Field(original.DeclaringType, field))
        };
    }

    [HarmonyPatch(typeof(CharUpdate), "UpdateStaminaAndPoise")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> StaminaRegen(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var result = ILPatch.Constant(code, 35f, 1, Getter(nameof(Regen)), original,
            () => LoadField(original, "character"));
        return ILPatch.Constant(result, 5f, 1, Getter(nameof(RegenEquipFactor)), original);
    }

    [HarmonyPatch(typeof(CharUpdateAnim), "Update")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Sprint(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 7.5f, 1, Getter(nameof(SprintCost)), original);
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.ProcessBlock))]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Block(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, 1.25f, 2, Getter(nameof(BlockStamina)), original);
    }

    [HarmonyPatch(typeof(CharUpdateAnim), "ProcessGroundedInput")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Dodge(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var result = ILPatch.Constant(code, 15f, 1, Getter(nameof(DodgeCost)), original);
        // Each weight class threshold is the last number before the roll animation it picks.
        foreach (var pair in new Dictionary<string, string>
            { { "lroll", nameof(RollFast) }, { "roll", nameof(RollNormal) }, { "mroll", nameof(RollSlow) }, { "froll", nameof(RollClunky) } })
        {
            var name = result.FindIndex(i => i.opcode == OpCodes.Ldstr && pair.Key.Equals(i.operand));
            var number = name < 0 ? -1 : result.FindLastIndex(name, i => i.opcode == OpCodes.Ldc_R4);
            if (number < 0 || name - number > 8)
            {
                RuleStore.Log?.Invoke("[Rules] Roll threshold for " + pair.Key + " not found. Keeping vanilla.");
                continue;
            }

            result[number].opcode = OpCodes.Call;
            result[number].operand = Getter(pair.Value);
        }

        return result;
    }

    [HarmonyPatch(typeof(CharMovement), "Land")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Land(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var result = ILPatch.Constant(code, 800f, 3, Getter(nameof(FallThreshold)), original,
            () => LoadField(original, "c"));
        return ILPatch.Constant(result, 3000f, 1, Getter(nameof(FallDivisor)), original,
            () => LoadField(original, "c"));
    }

    [HarmonyPatch(typeof(CharUpdate), "SetParry")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void ParryPostfix(CharUpdate __instance, Character ___character)
    {
        var window = Player(___character, "parry.Parry_Window", __instance.parryFrame);
        var bonus = Item(___character, ItemBonusRules.ParryDuration);
        __instance.parryFrame = bonus == 0f ? window : Math.Max(0f, window * (1f + bonus));
    }

    [HarmonyPatch]
    public static class RunSpeedPatch
    {
        private static IEnumerable<MethodBase> TargetMethods()
        {
            yield return AccessTools.Method(typeof(CharUpdate), "Jump");
            yield return AccessTools.Method(typeof(CharUpdateAnim), "Update");
        }

        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(IEnumerable<CodeInstruction> code, MethodBase original)
        {
            var source = code.ToList();
            var result = new List<CodeInstruction>();
            var found = false;
            foreach (var instruction in source)
            {
                result.Add(instruction);
                if (!(instruction.operand is MethodInfo method) || method.Name != "GetRunSpeed") continue;
                result.AddRange(LoadField(original, "character"));
                result.Add(new CodeInstruction(OpCodes.Call, Getter(nameof(RunSpeed))));
                found = true;
            }
            if (!found)
                RuleStore.Log?.Invoke("[Rules] GetRunSpeed call not found in " + original.Name + ". Keeping vanilla.");
            return result;
        }
    }
}
