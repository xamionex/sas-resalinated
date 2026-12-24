using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Reflection.Emit;
using Bestiary.monsters;
using ProjectMage.Monsters
;
using HarmonyLib;
using ProjectMage.character;
using ProjectMage.character.buffs;
using ProjectMage.hit;
using ProjectMage.particles;
using Vector2 = Common.Vector2;

namespace SaS2Resalter;

/// <summary>Armor defense divisor and status effect ratios. They apply to players and monsters.</summary>
[HarmonyPatch]
public static class GlobalRulesPatch
{
    private static float ArmorDivisor() => RuleStore.Globals?.ArmorDivisor ?? GlobalRules.VanillaArmorDivisor;

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.GetAdjustedDamage))]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> Armor(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        return ILPatch.Constant(code, GlobalRules.VanillaArmorDivisor, 1,
            AccessTools.Method(typeof(GlobalRulesPatch), nameof(ArmorDivisor)), original);
    }

    private static readonly MethodInfo GetMaxPoise = AccessTools.Method(typeof(GameMonster), "GetMaxPoise");

    private static readonly Func<GameMonster, Character, float> MaxPoise =
        (Func<GameMonster, Character, float>)Delegate.CreateDelegate(typeof(Func<GameMonster, Character, float>), GetMaxPoise);

    // Called where a poise break refills the target's poise, after its knockback was set.
    private static float BrokenPoise(GameMonster monster, Character target)
    {
        var max = MaxPoise(monster, target);
        var rules = RuleStore.Globals;
        if (rules == null || target.playerIdx > -1) return max;
        target.traj.X *= rules.EnemyKnockback;
        return max * rules.EnemyPoiseReset;
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.ProcessHit), typeof(Character), typeof(Character), typeof(Particle), typeof(Vector2), typeof(int), typeof(float), typeof(int))]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> PoiseBreak(IEnumerable<CodeInstruction> code, MethodBase original)
    {
        var result = code.ToList();
        var calls = result.Where(i => i.Calls(GetMaxPoise)).ToList();
        if (calls.Count != 1)
        {
            RuleStore.Log?.Invoke("[Rules] Expected one poise refill in " + original.Name + ", found " + calls.Count + ". Keeping vanilla.");
            return result;
        }

        calls[0].opcode = OpCodes.Call;
        calls[0].operand = AccessTools.Method(typeof(GlobalRulesPatch), nameof(BrokenPoise));
        return result;
    }

    // The game regains one poise per second, so the ratio adds the difference.
    [HarmonyPatch(typeof(CharUpdate), "UpdateStaminaAndPoise")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void PoiseRegen(float frameTime, Character ___character)
    {
        var ratio = RuleStore.Globals?.EnemyPoiseRegen ?? 1f;
        if (ratio == 1f || ___character == null || ___character.playerIdx > -1) return;
        var max = MaxPoise(MonsterCatalog.monsterDef[___character.monsterIdx].gameMonster, ___character);
        if (___character.poise < max)
            ___character.poise = Math.Max(0.001f, Math.Min(max, ___character.poise + (ratio - 1f) * frameTime));
    }

    [HarmonyPatch(typeof(CharBuff), nameof(CharBuff.SetBuff))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static void SetBuffPrefix(CharBuff __instance, ref float power, ref float duration, ref float addBuild)
    {
        var status = RuleStore.Globals?.For(__instance.ID);
        if (status == null) return;
        power *= status.Damage;
        duration *= status.Duration;
        addBuild *= status.Buildup;
    }

    [HarmonyPatch(typeof(CharBuff), "GetBuildThresh")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void ThresholdPostfix(CharBuff __instance, ref float __result)
    {
        var status = RuleStore.Globals?.For(__instance.ID);
        if (status != null) __result *= status.Threshold;
    }
}
