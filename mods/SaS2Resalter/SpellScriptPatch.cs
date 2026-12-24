using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using Common;
using LootHero.loot;
using ProjectMage.character;
using ProjectMage.hit;
using ProjectMage.particles;
using ProjectMage.particles.particles.runic;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>
/// Runs scripts bound in spell_defs.json when a Salt and Sacrifice runic art is cast.
/// The prefix replaces RunicAttack.Init for bound magics only, pays the rune cost and cooldown
/// through the normal equipment methods, runs the cast event and leaves unbound magics untouched.
/// </summary>
[HarmonyPatch]
public static class SpellScriptPatch
{
    private static MethodInfo _playSnd;

    private static void EnsureReflection()
    {
        if (_playSnd != null) return;
        var soundType = AccessTools.TypeByName("ProjectMage.sfx.Sound");
        if (soundType != null)
            _playSnd = soundType.GetMethod("PlaySnd", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic, null, new[] { typeof(int), typeof(string), typeof(Vector2), typeof(bool), typeof(int) }, null);
    }

    [HarmonyPatch(typeof(RunicAttack), "Init")]
    [HarmonyPrefix]
    private static bool InitPrefix(Particle p, Vector2 loc, Vector2 traj, int owner)
    {
        try
        {
            if (p == null || owner < 0 || CharMgr.character == null || owner >= CharMgr.character.Length) return true;
            Character c = CharMgr.character[owner];
            if (c == null || !c.exists) return true;
            int idx = c.chargeLootIdx;
            if (idx < 0 || LootCatalog.lootDef == null || idx >= LootCatalog.lootDef.Count) return true;
            LootDef lootDef = LootCatalog.lootDef[idx];
            if (lootDef == null) return true;
            GraphScriptDef graphScript = SpellScriptLibrary.GetGraphScript(lootDef.name);
            SpellScriptDef legacyScript = graphScript == null ? SpellScriptLibrary.GetScript(lootDef.name) : null;
            if (graphScript == null && legacyScript == null) return true;

            Player player = null;
            LootDef weaponDef = null;
            if (c.playerIdx > -1)
            {
                player = c.GetPlayer();
                if (player != null) weaponDef = GetEquippedWeaponDef(player);
            }

            bool rage = false;
            bool mpCost = false;
            float cooldown = 0f;
            float cost = lootDef.lootField != null && lootDef.lootField.Count > 0 ? lootDef.lootField[0].fData : 0f;
            if (player != null && weaponDef != null)
            {
                cost = player.equipment.GetRunicAttackCost(weaponDef, c.chargeLootIdx, c.chargeIdx, ref rage, ref mpCost, ref cooldown);
            }
            if (!rage && !mpCost) mpCost = true;

            int castInstance = SpellEventPatch.BeginCast(c, graphScript, legacyScript);
            var host = new SaS2SpellHost(c, p, loc, traj, castInstance);
            try
            {
                SpellEventPatch.RunEvent(castInstance, () =>
                {
                    if (graphScript != null)
                        new GraphVm(graphScript, host).RunEvent("cast");
                    else
                        new ScriptVm(legacyScript, host).RunEvent("cast");
                });
            }
            catch
            {
                SpellEventPatch.Remove(castInstance);
                throw;
            }

            if (rage) c.rage -= cost;
            if (mpCost) c.mp -= cost;
            if (cooldown > 0f && player != null && weaponDef != null)
                player.equipment.SetRunicCooldown(weaponDef, c.chargeLootIdx, cooldown);

            p.exists = false;
            return false;
        }
        catch (Exception ex)
        {
            Plugin.Instance.Log.LogError("[SpellScript] Cast failed: " + ex);
            return true;
        }
    }

    private static LootDef GetEquippedWeaponDef(Player player)
    {
        try
        {
            var eq = player.equipment;
            if (eq == null) return null;
            int wSlot = eq.GetWeaponSlotIdx();
            if (wSlot < 0 || wSlot >= eq.equippedItem.Length) return null;
            int invIdx = eq.equippedItem[wSlot];
            if (invIdx < 0 || invIdx >= eq.invItem.Count) return null;
            int lootIdx = eq.invItem[invIdx].lootIdx;
            if (lootIdx < 0 || lootIdx >= LootCatalog.lootDef.Count) return null;
            return LootCatalog.lootDef[lootIdx];
        }
        catch
        {
            return null;
        }
    }

    internal static bool TryPlaySound(string sound, Vector2 loc)
    {
        try
        {
            EnsureReflection();
            if (_playSnd == null) return false;
            var soundType = AccessTools.TypeByName("ProjectMage.sfx.Sound");
            int bank = 0;
            var sfxIdx = soundType.GetField("sfxIdx", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic);
            if (sfxIdx != null) bank = (int)sfxIdx.GetValue(null);
            _playSnd.Invoke(null, new object[] { bank, sound, loc, false, -1 });
            return true;
        }
        catch
        {
            return false;
        }
    }
}

internal sealed class SaS2SpellHost : IScriptHost
{
    private readonly Character _c;
    private readonly Vector2 _origin;
    private readonly Vector2 _aim;
    private readonly int _castInstanceId;
    private readonly int _hitTarget;
    private readonly Random _rng = new Random(1337);
    private double _time;

    public SaS2SpellHost(Character c, Particle p, Vector2 loc, Vector2 traj, int castInstanceId = -1, int hitTarget = -1)
    {
        _c = c;
        _castInstanceId = castInstanceId;
        _hitTarget = hitTarget;
        if (loc.X == 0f && loc.Y == 0f)
            _origin = c.loc + new Vector2(0f, -50f);
        else
            _origin = loc;
        if (traj.X * traj.X + traj.Y * traj.Y > 0.01f)
            _aim = traj;
        else
            _aim = new Vector2(c.face > 0 ? 1f : -1f, 0f);
    }

    public Val CallGame(string name, Val[] args)
    {
        switch (name)
        {
            case "self_x": return Val.Number(_c.loc.X);
            case "self_y": return Val.Number(_c.loc.Y);
            case "cast_x": return Val.Number(_origin.X);
            case "cast_y": return Val.Number(_origin.Y);
            case "self_hp": return Val.Number(_c.hp);
            case "self_mp": return Val.Number(_c.mp);
            case "self_sp": return Val.Number(_c.stamina);
            case "self_facing": return Val.Number(_c.face > 0 ? 1.0 : -1.0);
            case "aim_angle":
                return Val.Number(Math.Atan2(_aim.Y, _aim.X) * 180.0 / Math.PI);
            case "time": return Val.Number(_time);
            case "hit_target": return Val.Number(_hitTarget);
            case "enemy_list":
                {
                    var ids = new List<Val>();
                    foreach (int id in EnemyIds()) ids.Add(Val.Number(id));
                    return Val.List(ids);
                }
            case "enemy_alive":
                return Val.Bool(CharacterAt((int)ArgNum(args, 0)) != null);
            case "enemy_x":
                {
                    var e = RequireEnemy(args, 0, name);
                    return Val.Number(e.loc.X);
                }
            case "enemy_y":
                {
                    var e = RequireEnemy(args, 0, name);
                    return Val.Number(e.loc.Y);
                }
            case "enemy_hp":
                {
                    var e = RequireEnemy(args, 0, name);
                    return Val.Number(e.hp);
                }
            case "enemy_distance":
                {
                    var e = RequireEnemy(args, 0, name);
                    var d = e.loc - _c.loc;
                    return Val.Number(d.Length());
                }
            case "spawn_projectile":
                {
                    var kind = ArgStr(args, 0);
                    var x = ArgNum(args, 1);
                    var y = ArgNum(args, 2);
                    var angle = ArgNum(args, 3);
                    var speed = ArgNum(args, 4);
                    var rad = angle * Math.PI / 180.0;
                    var dir = new Vector2((float)Math.Cos(rad), (float)Math.Sin(rad));
                    int type = KindToParticle(kind);
                    Vector2 position = new Vector2((float)x, (float)y);
                    if (Math.Abs(position.X - _c.loc.X) < 1f && Math.Abs(position.Y - _c.loc.Y) < 1f)
                        position = _origin;
                    // A custom projectile name brings its own kind and speed.
                    if (ProjectileRuntime.Spawn(kind, _c.ID, position, dir))
                        return Val.Bool(true);
                    int aux = ElementAux(ArgStr(args, 6));
                    int list = type == 67 ? (aux == 6 || aux == 18 ? 4 : 5) : 5;
                    ParticleManager.AddParticle(
                        list,
                        type,
                        position,
                        dir * (float)speed,
                        type == 67 ? 0.1f : 1f,
                        0f,
                        0,
                        aux,
                        _c.ID
                    );
                    return Val.Bool(true);
                }
            case "spawn_effect":
                {
                    var kind = ArgStr(args, 0);
                    var x = ArgNum(args, 1);
                    var y = ArgNum(args, 2);
                    var angle = ArgNum(args, 3);
                    var scale = ArgNum(args, 4);
                    if (SpellAssetLibrary.TrySpawnEffect(kind, (float)x, (float)y, (float)angle, (float)scale, _c.ID))
                        return Val.Bool(true);
                    ParticleManager.AddAdditiveParticle(
                        1,
                        new Vector2((float)x, (float)y),
                        Vector2.Zero,
                        (float)scale,
                        (float)angle,
                        0,
                        0,
                        _c.ID
                    );
                    return Val.Bool(true);
                }
            case "damage_area":
                {
                    var x = (float)ArgNum(args, 0);
                    var y = (float)ArgNum(args, 1);
                    var radius = (float)ArgNum(args, 2);
                    var damage = (float)ArgNum(args, 3);
                    var center = new Vector2(x, y);
                    foreach (int id in EnemyIds())
                    {
                        var e = CharacterAt(id);
                        if (e == null) continue;
                        var delta = e.loc - center;
                        if (delta.LengthSquared() <= radius * radius)
                        {
                            HitManager.DealDamage(e, damage);
                            if (damage > 0f) SpellEventPatch.NotifyDirectHit(_castInstanceId, e.ID);
                        }
                    }
                    return Val.Bool(true);
                }
            case "damage_enemy":
                {
                    var id = (int)ArgNum(args, 0);
                    var damage = (float)ArgNum(args, 1);
                    var e = CharacterAt(id);
                    if (e != null)
                    {
                        HitManager.DealDamage(e, damage);
                        if (damage > 0f) SpellEventPatch.NotifyDirectHit(_castInstanceId, e.ID);
                    }
                    return Val.Bool(true);
                }
            case "heal":
                {
                    var amount = (float)ArgNum(args, 0);
                    _c.hp = Math.Min(9999f, _c.hp + amount);
                    return Val.Bool(true);
                }
            case "apply_buff":
                {
                    var id = (int)ArgNum(args, 0);
                    var duration = (float)ArgNum(args, 1);
                    try
                    {
                        var method = _c.buffs.GetType().GetMethod(
                            "SetBuff",
                            BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic,
                            null,
                            new[] { typeof(int), typeof(float), typeof(float), typeof(float) },
                            null
                        );
                        if (method != null) method.Invoke(_c.buffs, new object[] { id, 1f, duration, 0f });
                    }
                    catch { }
                    return Val.Bool(true);
                }
            case "teleport":
                {
                    _c.loc = new Vector2((float)ArgNum(args, 0), (float)ArgNum(args, 1));
                    return Val.Bool(true);
                }
            case "dash":
                {
                    var rad = ArgNum(args, 0) * Math.PI / 180.0;
                    var speed = (float)ArgNum(args, 1);
                    _c.loc += new Vector2((float)Math.Cos(rad), (float)Math.Sin(rad)) * speed;
                    return Val.Bool(true);
                }
            case "set_cooldown":
                return Val.Bool(true);
            case "cancel_spell":
                return Val.Bool(true);
            case "play_sound":
                {
                    var sound = ArgStr(args, 0);
                    if (!string.IsNullOrEmpty(sound) && !SpellScriptPatch.TryPlaySound(sound, _c.loc))
                        SpellAssetLibrary.WarnOnce("sound:" + sound, "[SpellScript] Unknown sound '" + sound + "'");
                    return Val.Bool(true);
                }
            default:
                throw new ScriptException("unknown game function '" + name + "'");
        }
    }

    public void Wait(double seconds)
    {
        _time += Math.Max(0.0, seconds);
    }

    public void Log(string message)
    {
        Plugin.Instance.Log.LogInfo("[SpellScript] " + message);
    }

    public double NextRandom()
    {
        return _rng.NextDouble();
    }

    private IEnumerable<int> EnemyIds()
    {
        var list = new List<int>();
        if (CharMgr.character == null) return list;
        bool casterIsPlayer = _c.playerIdx > -1;
        foreach (var e in CharMgr.character)
        {
            if (e == null || !e.exists || e.ID == _c.ID || e.hp <= 0f) continue;
            bool candidate = casterIsPlayer ? e.playerIdx <= -1 : e.playerIdx > -1;
            if (candidate) list.Add(e.ID);
        }
        return list;
    }

    private Character CharacterAt(int id)
    {
        if (CharMgr.character == null || id < 0 || id >= CharMgr.character.Length) return null;
        var e = CharMgr.character[id];
        if (e == null || !e.exists || e.hp <= 0f) return null;
        return e;
    }

    private Character RequireEnemy(Val[] args, int index, string fn)
    {
        var e = CharacterAt((int)ArgNum(args, index));
        if (e == null) throw new ScriptException(fn + ": unknown enemy id " + ArgNum(args, index));
        return e;
    }

    private static double ArgNum(Val[] args, int index)
    {
        if (index >= args.Length) throw new ScriptException("missing argument");
        return args[index].AsNumber();
    }

    private static string ArgStr(Val[] args, int index)
    {
        if (index >= args.Length) return "";
        return args[index].AsString();
    }

    private static int ElementAux(string element)
    {
        switch ((element ?? "").ToLowerInvariant())
        {
            case "fire": return 2;
            case "lightning":
            case "lit": return 4;
            case "poison": return 3;
            case "holy": return 6;
            case "arcane": return 8;
            case "blunt":
            case "slash":
            default: return 0;
        }
    }

    private static int KindToParticle(string kind)
    {
        switch ((kind ?? "").ToLowerInvariant())
        {
            case "seeker": return 34;
            case "lobbed":
            case "firepot":
            case "grenade": return 71;
            case "magic_ranged": return 55;
            case "runic":
            case "bolt":
            case "fire_orb":
            case "fireball":
            default: return 67;
        }
    }
}
