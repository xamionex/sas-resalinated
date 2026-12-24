using System;
using HarmonyLib;
using ProjectMage.character;
using ProjectMage.hit;
using ProjectMage.particles;
using ProjectMage.player;
using static SaS2Resalter.ItemBonusRules;

namespace SaS2Resalter;

/// <summary>Rolls the damage variation bonuses once per hit, before the target's defense.</summary>
[HarmonyPatch]
public static class DamageVariationPatch
{
    private static readonly Random Rolls = new();
    private static readonly float[] Limits = new float[4];
    private static bool _active;
    private static float _ratio;

    // The machine that owns the attacker resolves the hit and sends the result, so only it rolls.
    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CalculateAndDealDamage))]
    [HarmonyPrefix]
    private static void Start(Character owner, bool isDot)
    {
        _active = false;
        _ratio = -1f;
        if (isDot || !ItemBonusPatch.Enabled || owner == null || owner.playerIdx < 0) return;
        var player = PlayerMgr.player[owner.playerIdx];
        if (player == null || !player.isLocal) return;
        for (var i = 0; i < Limits.Length; i++)
        {
            Limits[i] = Math.Max(0f, ItemBonusPatch.Bonus(player, VariationPercentPlus + i));
            _active |= Limits[i] > 0f;
        }
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.GetAdjustedDamage))]
    [HarmonyPrefix]
    private static void Roll(ref float damage)
    {
        if (!_active) return;
        // The first call of a hit rolls for its total, so every damage type is scaled alike.
        if (_ratio < 0f)
        {
            var total = 0f;
            for (var i = 0; i < HitManager.hVals.Length; i++) total += HitManager.hVals[i] * HitManager.hBonus[i];
            if (total <= 0f) return;
            _ratio = (float)(Vary(total, Limits[0], Limits[1], Limits[2], Limits[3], Rolls.NextDouble(),
                Rolls.NextDouble()) / total);
        }

        damage *= _ratio;
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CalculateAndDealDamage))]
    [HarmonyFinalizer]
    private static void End() => _active = false;
}
