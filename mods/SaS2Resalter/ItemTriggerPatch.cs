using System;
using System.Runtime.CompilerServices;
using HarmonyLib;
using ProjectMage;
using ProjectMage.character;
using ProjectMage.hit;
using ProjectMage.particles;
using ProjectMage.player;
using GameVector = Common.Vector2;
using static SaS2Resalter.ItemBonusRules;

namespace SaS2Resalter;

/// <summary>
/// Item bonuses that act on an event or over time.
/// Every machine grants only its own players, which the game keeps in step through its normal updates.
/// </summary>
[HarmonyPatch]
public static class ItemTriggerPatch
{
    [ThreadStatic] private static bool _measuring;
    [ThreadStatic] private static float _damage;

    // The spawn each monster was last rewarded for, as the game reuses character objects.
    private static readonly ConditionalWeakTable<Character, StrongBox<int>> Rewarded = new();

    private static readonly Gain[] Gains = (Gain[])Enum.GetValues(typeof(Gain));

    private static bool Alive(Character c) => c != null && c.dyingFrame <= 0f && c.hp > 0f;

    private static bool LocalPlayer(Character c) => c != null && c.playerIdx > -1 && PlayerMgr.player[c.playerIdx].isLocal;

    private static float Value(Character c, int field) => ItemBonusPatch.Bonus(PlayerMgr.player[c.playerIdx], field);

    private static float Restore(float current, float max, float gain)
    {
        return current < max ? Math.Min(max, current + gain) : current;
    }

    private static void Poison(Character c, float amount)
    {
        if (amount <= 0f || !Alive(c)) return;
        c.buffs.SetBuff(4, amount, 1f, amount);
        NetworkEvents.OnSetBuff(c.ID, 4, amount, 1f, amount, -1, 0f);
    }

    private static bool UsesAny(Trigger trigger)
    {
        foreach (Gain gain in Gains)
        {
            if (ItemBonusPatch.Uses(Field(trigger, gain))) return true;
        }

        return false;
    }

    private static void Grant(Character c, Trigger trigger, float damage, Character other)
    {
        if (!UsesAny(trigger) || !LocalPlayer(c) || !Alive(c)) return;
        float Get(Gain gain) => Value(c, Field(trigger, gain));

        var health = Get(Gain.Health) + Get(Gain.HealthPercent) * damage;
        if (health > 0f) c.hp = Restore(c.hp, c.stats.GetMaxHP(), health);
        var focus = Get(Gain.Focus) + Get(Gain.FocusPercent) * damage;
        if (focus > 0f) c.mp = Restore(c.mp, c.stats.GetMaxMP(), focus);
        var stamina = Get(Gain.Stamina) + Get(Gain.StaminaPercent) * damage;
        if (stamina > 0f) c.stamina = Restore(c.stamina, c.stats.GetMaxStamina(), stamina);

        var stats = PlayerMgr.player[c.playerIdx].stats;
        var salt = (long)Math.Round(Get(Gain.Salt));
        if (salt > 0) stats.xp += salt;
        var silver = (long)Math.Round(Get(Gain.Silver));
        if (silver > 0) stats.silver += silver;

        Poison(c, Get(Gain.SelfPoison));
        if (other != null && other != c) Poison(other, Get(Gain.EnemyPoison));
    }

    // The damage number shown for a hit is the one value that is right on the host, a joining player and offline.
    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CalculateAndDealDamage))]
    [HarmonyPrefix]
    private static void DamageStart()
    {
        _measuring = ItemBonusPatch.Enabled;
        _damage = 0f;
    }

    [HarmonyPatch(typeof(HitManager), "ShowDamage")]
    [HarmonyPostfix]
    private static void DamageShown(float total)
    {
        if (_measuring) _damage += total;
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CalculateAndDealDamage))]
    [HarmonyPostfix]
    private static void DamageEnd(Character owner, Character targ, int block, bool isDot)
    {
        var damage = _damage;
        var measured = _measuring;
        _measuring = false;
        // Lingering damage ticks many times, so it does not count as a hit.
        if (!measured || isDot || damage <= 0f || owner == null || targ == null || owner == targ) return;
        if (LocalPlayer(owner)) Grant(owner, Trigger.Hit, damage, targ);
        else if (owner.playerIdx < 0 && LocalPlayer(targ)) Thorns(targ, owner, damage, block);
    }

    private static void Thorns(Character player, Character monster, float damage, int block)
    {
        if (!Alive(monster)) return;
        var share = Value(player, block is 1 or 2 ? ThornsBlock : ThornsGetHit);
        Strike(player, monster, share * damage);
    }

    /// <summary>Damage outside a weapon hit, applied by the machine that owns the target.</summary>
    internal static void Strike(Character attacker, Character target, float damage)
    {
        if (damage <= 0f || !Alive(target)) return;
        var host = NetworkMgr.Instance.IsHost();
        if (target.playerIdx < 0 ? host : LocalPlayer(target))
        {
            target.lastHitBy = attacker.ID;
            HitManager.DealDamage(target, damage);
            HitManager.ProcessHit(attacker, target, GameVector.Zero, 0, 0f, 0);
        }
        else if (LocalPlayer(attacker))
        {
            // The same message the game sends for a weapon hit, so the target's machine applies the damage.
            NetworkEvents.OnCharacterDamageByPlayer(target, PlayerMgr.player[attacker.playerIdx].ID, target.loc,
                GameVector.Zero, damage, 0f, 0, 0, 0);
        }
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.ProcessHit), typeof(Character), typeof(Character),
        typeof(Particle), typeof(GameVector), typeof(int), typeof(float), typeof(int))]
    [HarmonyPostfix]
    private static void HitTaken(Character owner, Character targ, int block)
    {
        // Block types 0 and 5 are an unblocked hit and a broken guard.
        if (owner != null && owner != targ && block is 0 or 5) Grant(targ, Trigger.GetHit, 0f, owner);
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.ProcessBlock))]
    [HarmonyPostfix]
    private static void Blocked(Character owner, Character targ, int blockType)
    {
        if (owner == null || owner == targ) return;
        if (blockType is 1 or 2) Grant(targ, Trigger.Block, 0f, owner);
        else if (blockType is 3 or 4) Grant(targ, Trigger.Parry, 0f, owner);
    }

    private static void Killed(Character targ, Character killer)
    {
        if (killer == targ || !LocalPlayer(killer)) return;
        if (targ.playerIdx < 0)
        {
            var spawn = Rewarded.GetValue(targ, _ => new StrongBox<int>(-1));
            if (spawn.Value == targ.iteration) return;
            spawn.Value = targ.iteration;
        }

        Grant(killer, Trigger.Kill, 0f, null);
    }

    // The host and offline games announce every monster death here, including executed mages.
    // Poison, burning and falls name no killer, so the player who hit last gets the credit.
    [HarmonyPatch(typeof(NetworkEvents), nameof(NetworkEvents.OnCharacterDeath))]
    [HarmonyPrefix]
    private static void DeathAnnounced(Character character, ref Character killer)
    {
        if (!UsesAny(Trigger.Kill)) return;
        var last = character.lastHitBy;
        if (killer == null && last > -1 && last < CharMgr.character.Length && CharMgr.character[last].playerIdx > -1)
            killer = CharMgr.character[last];
        Killed(character, killer);
    }

    // A joining player learns of a monster death from the host, and runs the death with the named killer.
    // Player deaths are never announced above.
    [HarmonyPatch(typeof(HitManager), nameof(HitManager.DoDeath))]
    [HarmonyPostfix]
    private static void Died(Character targ, Character killer)
    {
        if (targ.playerIdx > -1 || !NetworkMgr.Instance.IsHost()) Killed(targ, killer);
    }

    [HarmonyPatch(typeof(CharUpdate), "UpdateStaminaAndPoise")]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void Regenerate(Character ___character, float frameTime)
    {
        var c = ___character;
        if (!LocalPlayer(c)) return;
        ItemBuffs.Tick(PlayerMgr.player[c.playerIdx], Alive(c), frameTime);
        if (!ItemBonusPatch.Enabled || !Alive(c)) return;
        var health = Value(c, HealthRegen);
        if (health > 0f) c.hp = Restore(c.hp, c.stats.GetMaxHP(), health * frameTime);
        var focus = Value(c, FocusRegen);
        if (focus > 0f) c.mp = Restore(c.mp, c.stats.GetMaxMP(), focus * frameTime);
        var stamina = Value(c, StaminaRegen);
        if (stamina > 0f) c.stamina = Restore(c.stamina, c.stats.GetMaxStamina(), stamina * frameTime);
    }
}
