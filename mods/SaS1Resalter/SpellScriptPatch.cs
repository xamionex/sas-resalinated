using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using Microsoft.Xna.Framework;
using ProjectTower.audio;
using ProjectTower.character;
using ProjectTower.character.trigs.activators;
using ProjectTower.hit;
using ProjectTower.particles;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>
    /// Runs scripts bound in spell_defs.json when a Salt and Sanctuary spell is cast.
    /// The hook replaces the vanilla spell flag switch for bound spells only and pays the vanilla
    /// focus/stamina cost before running the cast event. Unbound spells keep the vanilla path.
    /// </summary>
    [HarmonyPatch]
    public static class SpellScriptPatch
    {
        /// <summary>The script bound to a spell, ready to run, or null when it keeps the game's effect.</summary>
        internal static Action BindScript(Character c, LootDef spell, Vector2 location, Vector2 straj)
        {
            GraphScriptDef graphScript = SpellScriptLibrary.GetGraphScript(spell.name);
            SpellScriptDef legacyScript = graphScript == null
                ? SpellScriptLibrary.GetScript(spell.name) ?? ActionEffectLibrary.GetSpellScript(spell.name)
                : null;
            if (graphScript == null && legacyScript == null) return null;
            return () =>
            {
                int castInstance = SpellEventPatch.BeginCast(c, graphScript, legacyScript);
                var host = new SaS1SpellHost(c, location, straj, castInstance);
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
            };
        }

        [HarmonyPatch(typeof(CharTrigSpells), nameof(CharTrigSpells.TryTrigs))]
        [HarmonyPrefix]
        private static bool TryTrigsPrefix(
            int trig,
            Vector2 location,
            Vector2 straj,
            Character c,
            ref bool __result
        )
        {
            if (trig != 16 || c == null || c.equipment == null) return true;
            try
            {
                var spell = SpellCast.Attack(c);
                if (spell == null) return true;
                var cast = SpellCast.Of(c, spell);
                var script = BindScript(c, spell, location, straj);
                if (script == null && !cast.ReplacesEffect) return true;
                // The outer patch must not add the balance and affixes a second time.
                SpellCast.Current = null;
                if (c.stats.GetCanCast())
                {
                    c.trigs.torsoAngle = c.trigs.torsoGoalAngle;
                    cast.CastReplaced(cast.Cost(), script);
                }
                __result = true;
                return false;
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogError("[SpellScript] Cast failed for " + (c != null ? "character " + c.ID : "null") + ": " + ex);
                __result = true;
                return false;
            }
        }
    }

    internal sealed class SaS1SpellHost : IScriptHost
    {
        private readonly Character _c;
        private readonly Vector2 _location;
        private readonly Vector2 _straj;
        private readonly int _castInstanceId;
        private readonly int _hitTarget;
        private readonly int _ammoFlags;
        private readonly Random _rng = new Random(1337);
        private double _time;

        public SaS1SpellHost(Character c, Vector2 location, Vector2 straj, int castInstanceId = -1, int hitTarget = -1, int ammoFlags = 10, bool keepAim = false)
        {
            _c = c;
            _location = location;
            _castInstanceId = castInstanceId;
            _hitTarget = hitTarget;
            _ammoFlags = ammoFlags;
            if (keepAim)
            {
                _straj = straj;
                return;
            }
            try
            {
                _straj = c.trigs.GetSteeredSTraj(c) * new Vector2(1f, -1f);
            }
            catch
            {
                _straj = straj;
            }
        }

        public Val CallGame(string name, Val[] args)
        {
            switch (name)
            {
                case "self_x": return Val.Number(_c.loc.X);
                case "self_y": return Val.Number(_c.loc.Y);
                case "cast_x": return Val.Number(_location.X);
                case "cast_y": return Val.Number(_location.Y);
                case "self_hp": return Val.Number(_c.hp);
                case "self_mp": return Val.Number(_c.mp);
                case "self_sp": return Val.Number(_c.stamina);
                case "self_facing": return Val.Number(_c.face < 0 ? -1.0 : 1.0);
                case "aim_angle":
                    return Val.Number(Math.Atan2(_straj.Y, _straj.X) * 180.0 / Math.PI);
                case "time": return Val.Number(_time);
                case "hit_target": return Val.Number(_hitTarget);
                case "enemy_list":
                    {
                        var ids = new List<Val>();
                        foreach (int id in EnemyIds())
                            ids.Add(Val.Number(id));
                        return Val.List(ids);
                    }
                case "enemy_alive":
                    return Val.Bool(CharacterById(args, 0) != null);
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
                        if (!IsKnownProjectileKind(kind))
                            SpellAssetLibrary.WarnOnce("kind:" + kind, "[SpellScript] Unknown projectile kind '" + kind + "', using fallback");
                        var x = ArgNum(args, 1);
                        var y = ArgNum(args, 2);
                        var angle = ArgNum(args, 3);
                        var speed = ArgNum(args, 4);
                        var rad = angle * Math.PI / 180.0;
                        var dir = new Vector2((float)Math.Cos(rad), (float)Math.Sin(rad));
                        int flags = SpellKindToFlags(kind);
                        ParticleManager.AddAdditiveParticle(
                            24,
                            new Vector2((float)x, (float)y),
                            dir * (float)speed,
                            0f,
                            0f,
                            flags,
                            _c.ID
                        );
                        return Val.Bool(true);
                    }
                case "spawn_custom":
                    {
                        var custom = ProjectileRuntime.Set.FindCustom(ArgStr(args, 0));
                        if (custom == null) return Val.Bool(false);
                        bool arrowLike = custom.Particle == 11 || custom.Particle == 117 || custom.Particle == 126;
                        float factor = arrowLike ? BowChargePatch.SpeedFactor(_c) : 1f;
                        return Val.Bool(ProjectileRuntime.Spawn(custom.Id, _c.ID, _location, _straj, factor));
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
                        var element = ArgStr(args, 4);
                        var center = new Vector2(x, y);
                        foreach (int id in EnemyIds())
                        {
                            var e = CharacterAt(id);
                            if (e == null) continue;
                            var delta = e.loc - center;
                            if (delta.LengthSquared() <= radius * radius)
                                DealDamage(e, damage, element);
                        }
                        return Val.Bool(true);
                    }
                case "damage_enemy":
                    {
                        var id = (int)ArgNum(args, 0);
                        var damage = (float)ArgNum(args, 1);
                        var element = ArgStr(args, 2);
                        var e = CharacterAt(id);
                        if (e != null) DealDamage(e, damage, element);
                        return Val.Bool(true);
                    }
                case "heal":
                    {
                        var amount = (float)ArgNum(args, 0);
                        float max = 100f;
                        try { max = _c.stats.GetMaxHP(); } catch { }
                        _c.hp = Math.Min(max, _c.hp + amount);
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
                                new Type[] { typeof(int), typeof(float), typeof(float) },
                                null
                            );
                            if (method != null) method.Invoke(_c.buffs, new object[] { id, duration, 0f });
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
                        _c.traj += new Vector2((float)Math.Cos(rad), (float)Math.Sin(rad)) * speed;
                        return Val.Bool(true);
                    }
                case "set_cooldown":
                    return Val.Bool(true);
                case "cancel_spell":
                    return Val.Bool(true);
                case "play_sound":
                    {
                        var sound = ArgStr(args, 0);
                        if (!string.IsNullOrEmpty(sound)) Sound.Play3DSound(sound, _c.loc, 0);
                        return Val.Bool(true);
                    }
                case "ammo_flags":
                    return Val.Number(_ammoFlags);
                case "ammo_flags_with":
                    {
                        int extra = args.Length > 0 ? (int)ArgNum(args, 0) : _ammoFlags;
                        if (_ammoFlags == 10 || _ammoFlags <= 0) return Val.Number(extra);
                        return Val.Number(_ammoFlags);
                    }
                case "spawn_arrow":
                    {
                        var x = (float)ArgNum(args, 0);
                        var y = (float)ArgNum(args, 1);
                        var angle = (double)ArgNum(args, 2);
                        var speed = (float)ArgNum(args, 3);
                        var flags = args.Length > 4 ? (int)ArgNum(args, 4) : _ammoFlags;
                        speed *= BowChargePatch.SpeedFactor(_c);
                        var rad = angle * Math.PI / 180.0;
                        var dir = new Vector2((float)Math.Cos(rad), (float)Math.Sin(rad));
                        ParticleManager.AddNormalParticle(11, new Vector2(x, y), dir * speed, 0f, 0f, flags, _c.ID);
                        return Val.Bool(true);
                    }
                case "throw_projectile":
                    {
                        var kind = (ArgStr(args, 0) ?? "").Trim().ToLowerInvariant();
                        int particleType;
                        int flags;
                        float speed;
                        switch (kind)
                        {
                            case "firepot":
                                particleType = 53; flags = 0; speed = 1000f;
                                break;
                            case "waterpot":
                                particleType = 62; flags = 0; speed = 1000f;
                                break;
                            case "grenado":
                                particleType = 55; flags = 0; speed = 800f;
                                break;
                            case "dagger":
                                particleType = 61; flags = 61; speed = 1600f;
                                break;
                            case "poisondagger":
                                particleType = 61; flags = 62; speed = 1600f;
                                break;
                            case "firedagger":
                                particleType = 61; flags = 63; speed = 1600f;
                                break;
                            case "creedpoisondagger":
                                particleType = 61; flags = 69; speed = 1600f;
                                break;
                            case "potato":
                                particleType = 61; flags = 94; speed = 1600f;
                                break;
                            case "flyingaxe":
                                particleType = 61; flags = 95; speed = 1600f;
                                break;
                            default:
                                return Val.Bool(false);
                        }
                        var dir = _straj;
                        if (dir.LengthSquared() < 0.0001f)
                            dir = new Vector2(_c.face == 1 ? 1f : -1f, 0f);
                        dir.Normalize();
                        ParticleManager.AddNormalParticle(
                            particleType,
                            _location,
                            dir * speed,
                            0f,
                            0f,
                            flags,
                            _c.ID
                        );
                        return Val.Bool(true);
                    }
                case "claim_sanctuary":
                    ClaimSanctuary((int)ArgNum(args, 0));
                    return Val.Bool(true);
                case "respawn_x":
                case "respawn_y":
                    {
                        var player = _c.GetPlayer();
                        var loc = player != null ? player.respawnLoc : _c.loc;
                        return Val.Number(name == "respawn_x" ? loc.X : loc.Y);
                    }
                case "expunge_enchant":
                    {
                        try
                        {
                            var reset = _c.buffs.GetType().GetMethod(
                                "ResetSingleBuff",
                                BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic
                            );
                            if (reset != null)
                            {
                                for (int i = 8; i <= 13; i++) reset.Invoke(_c.buffs, new object[] { i });
                            }
                        }
                        catch { }
                        return Val.Bool(true);
                    }
                case "apply_defiled":
                    {
                        var x = (float)ArgNum(args, 0);
                        var y = (float)ArgNum(args, 1);
                        var radius = (float)ArgNum(args, 2);
                        var seconds = (float)ArgNum(args, 3);
                        var center = new Vector2(x, y);
                        foreach (int id in EnemyIds())
                        {
                            var e = CharacterAt(id);
                            if (e == null) continue;
                            if ((e.loc - center).LengthSquared() <= radius * radius)
                                DefiledFlaskState.Apply(e, seconds);
                        }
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

        private void ClaimSanctuary(int icon)
        {
            try
            {
                var player = _c != null ? _c.GetPlayer() : null;
                if (player == null) return;
                var mapMgrType = AccessTools.TypeByName("ProjectTower.map.MapMgr");
                if (mapMgrType == null) return;
                var mgrField = AccessTools.Field(mapMgrType, "sanctuaryMgr");
                var mgr = mgrField != null ? mgrField.GetValue(null) : null;
                if (mgr == null) return;
                var getIn = AccessTools.Method(mgr.GetType(), "GetSanctuaryIn", new[] { typeof(Character) });
                if (getIn == null) return;
                int index = (int)getIn.Invoke(mgr, new object[] { _c });
                if (index < 0) return;
                var sanctuariesField = AccessTools.Field(mgr.GetType(), "sanctuaries");
                var array = sanctuariesField != null ? sanctuariesField.GetValue(mgr) as Array : null;
                if (array == null || index >= array.Length) return;
                var sanctuary = array.GetValue(index);
                if (sanctuary == null) return;
                var sType = sanctuary.GetType();
                var claim = AccessTools.Method(sType, "Claim", new[] { typeof(int), typeof(Player) });
                if (claim != null) claim.Invoke(sanctuary, new object[] { icon, player });
                var creedField = AccessTools.Field(sType, "creed");
                var sanctuaryCreedField = AccessTools.Field(typeof(Player), "sanctuaryCreed");
                if (creedField != null && sanctuaryCreedField != null)
                {
                    var creeds = sanctuaryCreedField.GetValue(player) as int[];
                    if (creeds != null && index < creeds.Length)
                    {
                        creeds[index] = (int)creedField.GetValue(sanctuary);
                        sanctuaryCreedField.SetValue(player, creeds);
                    }
                }
                var refresh = AccessTools.Method(sType, "RefreshChar", new[] { typeof(Player) });
                if (refresh != null) refresh.Invoke(sanctuary, new object[] { player });
                var setBonuses = AccessTools.Method(
                    typeof(Player),
                    "SetSanctuaryBonuses",
                    new[] { typeof(int) }
                );
                if (setBonuses != null)
                {
                    var zoneField = AccessTools.Field(typeof(Player), "zoneEnter");
                    int zoneEnter = zoneField != null ? Convert.ToInt32(zoneField.GetValue(player)) : 0;
                    setBonuses.Invoke(player, new object[] { zoneEnter });
                }
                var writeSave = AccessTools.Method(
                    typeof(Player),
                    "WriteCharSave",
                    new[] { typeof(Character) }
                );
                if (writeSave != null) writeSave.Invoke(player, new object[] { _c });
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogWarning("[ActionEffect] claim_sanctuary failed: " + ex.Message);
            }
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

        private Character CharacterById(Val[] args, int index)
        {
            int id = (int)ArgNum(args, index);
            return CharacterAt(id);
        }

        private Character RequireEnemy(Val[] args, int index, string fn)
        {
            var e = CharacterById(args, index);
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

        private void DealDamage(Character target, float damage, string element)
        {
            if (target == null || !target.exists || damage <= 0f) return;
            var p = new Particle(-1, 5);
            p.loc = target.loc;
            p.owner = _c.ID;
            p.type = 5;
            for (int i = 0; i < HitManager.hVal.Length; i++) HitManager.hVal[i] = 0f;
            int index = ElementIndex(element);
            if (index < 0 || index >= HitManager.hVal.Length) index = 0;
            HitManager.hVal[index] = damage;
            try
            {
                HitDamage.Damage(target, p, false);
            }
            finally
            {
                for (int i = 0; i < HitManager.hVal.Length; i++) HitManager.hVal[i] = 0f;
            }
            SpellEventPatch.NotifyDirectHit(_castInstanceId, target.ID);
        }

        private static int ElementIndex(string element)
        {
            int index = ProjectileSet.ElementIndex(element);
            return index < 0 ? 2 : index;
        }

        private static bool IsKnownProjectileKind(string kind)
        {
            switch ((kind ?? "").ToLowerInvariant())
            {
                case "fire_orb":
                case "fireball":
                case "bolt":
                case "great_bolt":
                case "great_fireball":
                case "storm":
                case "lit_storm":
                case "great_storm":
                case "poison_gas":
                case "poison_gas_instant":
                case "revive":
                case "starfall":
                case "seeker":
                case "lobbed":
                case "firepot":
                case "grenade":
                case "magic_ranged":
                case "runic":
                    return true;
                default:
                    return false;
            }
        }

        private static int SpellKindToFlags(string kind)
        {
            switch ((kind ?? "").ToLowerInvariant())
            {
                case "great_bolt": return 1;
                case "fireball":
                case "fire_orb": return 7;
                case "great_fireball": return 8;
                case "storm":
                case "lit_storm": return 9;
                case "great_storm": return 10;
                case "poison_gas": return 39;
                case "poison_gas_instant": return 39;
                case "revive": return 42;
                case "starfall": return 44;
                case "bolt":
                default: return 0;
            }
        }
    }
}
