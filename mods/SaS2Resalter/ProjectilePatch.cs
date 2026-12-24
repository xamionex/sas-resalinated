using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using HarmonyLib;
using ProjectMage;
using ProjectMage.character;
using ProjectMage.hit;
using ProjectMage.particles;
using ProjectMage.player;
using Cartographer.TextureSheet;
using Vector2 = Common.Vector2;

namespace SaS2Resalter;

/// <summary>State of one live particle that rules/projectiles.json changes.</summary>
internal sealed class ProjectileTag
{
    public ProjectileEntry Entry;
    /// <summary>A child such as a burst or trail. It keeps the damage, element, size and hit effects.</summary>
    public bool Inherited;
    public int Owner;
    public int Generation;
    /// <summary>Targets damaged, shared with the children of one projectile.</summary>
    public HashSet<int> Hits = new();
}

/// <summary>Finds the rule of each projectile and runs its effects and node scripts.</summary>
internal static class ProjectileRuntime
{
    private const int MaxGeneration = 3;
    private const int Ranged = 17;

    private static ConditionalWeakTable<Particle, ProjectileTag> _tags = new();
    private static ProjectileSet _tagged;
    private static readonly List<Action> Pending = new();

    public static ProjectileTag Spawner;
    public static ProjectileEntry Spawning;
    public static int EffectGeneration;
    /// <summary>Blood and sparks made by a hit check are not children of the projectile.</summary>
    public static bool CheckingHit;

    /// <summary>The item or monster of the particle that is spawning or updating. Its children belong to it too.</summary>
    public static string Source;
    private static ConditionalWeakTable<Particle, string> _sources = new();

    public static string SourceOf(Particle p) => p != null && _sources.TryGetValue(p, out var source) ? source : null;

    public static void SetSource(Particle p, string source)
    {
        _sources.Remove(p);
        if (source != null) _sources.Add(p, source);
    }

    public static ProjectileSet Set
    {
        get
        {
            var set = RuleStore.Projectiles;
            if (!ReferenceEquals(set, _tagged))
            {
                _tagged = set;
                _tags = new ConditionalWeakTable<Particle, ProjectileTag>();
                _sources = new ConditionalWeakTable<Particle, string>();
            }

            return set;
        }
    }

    public static ProjectileTag Get(Particle p) => Set != null && p != null && _tags.TryGetValue(p, out var tag) ? tag : null;

    public static PierceMode Pierce(Particle p)
    {
        var tag = Get(p);
        return tag == null || tag.Inherited ? PierceMode.FollowWeapon : tag.Entry.Pierce;
    }

    public static Character CharacterOf(int id)
    {
        if (id < 0 || CharMgr.character == null || id >= CharMgr.character.Length) return null;
        var c = CharMgr.character[id];
        return c != null && c.exists ? c : null;
    }

    /// <summary>Whether this machine resolves what the character does: its own players, and monsters on the host.</summary>
    public static bool Owns(Character c) =>
        c != null && (c.playerIdx > -1 ? PlayerMgr.player[c.playerIdx].isLocal : NetworkMgr.Instance.IsHost());

    public static void Forget(Particle p) => _tags.Remove(p);

    public static ProjectileTag Tag(Particle p, ProjectileEntry entry, int owner, ProjectileTag parent)
    {
        var tag = parent == null
            ? new ProjectileTag { Entry = entry, Owner = owner, Generation = EffectGeneration }
            : new ProjectileTag { Entry = parent.Entry, Inherited = true, Owner = parent.Owner, Generation = parent.Generation, Hits = parent.Hits };
        _tags.Remove(p);
        _tags.Add(p, tag);
        return tag;
    }

    /// <summary>The custom projectile a player's shot turns into, from the item it comes from.</summary>
    public static ProjectileEntry Shot(Character c, int type)
    {
        if (c == null || c.playerIdx < 0 || !PlayerMgr.player[c.playerIdx].isLocal) return null;
        // Ranged shots, firebombs and thrown potions.
        if (type != Ranged && type != 52 && type != 82) return null;
        var name = RuleStore.ItemBonuses?.Shoots(MagicPiercePatch.ShotSource(c, type));
        return name == null ? null : Set?.FindCustom(name);
    }

    /// <summary>Spawn a custom projectile from a point in a direction.</summary>
    public static bool Spawn(string name, int owner, Vector2 location, Vector2 direction)
    {
        var entry = Set?.FindCustom(name);
        var c = CharacterOf(owner);
        if (entry == null || c == null) return false;
        var traj = Direction(direction, c) * entry.BaseSpeed;
        var list = entry.Layer == "additive" ? 5 : entry.Layer == "subtractive" ? 3 : 4;
        var previous = Spawning;
        Spawning = entry;
        try
        {
            var kind = entry.SpawnFlags;
            ParticleManager.AddParticle(list, entry.Particle, location, traj, 1f, 0f, 0, kind, owner);
            // Other players see the shot, while its damage is resolved here.
            NetworkEvents.OnAddParticle(list, entry.Particle, location, traj, 1f, 0f, 0, kind, owner);
        }
        finally
        {
            Spawning = previous;
        }

        return true;
    }

    private static Vector2 Direction(Vector2 direction, Character owner)
    {
        var length = (float)Math.Sqrt(direction.X * direction.X + direction.Y * direction.Y);
        return length < 0.01f ? new Vector2(owner.face == 1 ? 1f : -1f, 0f) : new Vector2(direction.X / length, direction.Y / length);
    }

    private static void Run(ProjectileTag tag, Action action)
    {
        var previous = EffectGeneration;
        var spawner = Spawner;
        EffectGeneration = tag.Generation + 1;
        Spawner = null;
        try
        {
            SpellEventPatch.RunEvent(-1, action);
        }
        catch (Exception ex)
        {
            RuleStore.Log?.Invoke("[Projectiles] " + tag.Entry.Id + " failed: " + ex.Message);
        }
        finally
        {
            EffectGeneration = previous;
            Spawner = spawner;
        }
    }

    public static void RunScript(ProjectileTag tag, Vector2 location, Vector2 direction, string eventName, int target)
    {
        if (tag.Inherited && eventName != "hit") return;
        if (string.IsNullOrEmpty(tag.Entry.ScriptId) || tag.Generation >= MaxGeneration) return;
        var script = SpellScriptLibrary.GetGraphById(tag.Entry.ScriptId);
        var owner = CharacterOf(tag.Owner);
        if (script == null || !Owns(owner)) return;
        Run(tag, () =>
        {
            var host = new SaS2SpellHost(owner, null, location, direction, -1, target);
            new GraphVm(script, host).RunEvent(eventName);
        });
    }

    private static void RunEffects(ProjectileTag tag, List<ProjectileEffect> effects, Vector2 location, Vector2 direction)
    {
        var owner = CharacterOf(tag.Owner);
        if (!Owns(owner) || tag.Generation >= MaxGeneration) return;
        foreach (var effect in effects)
        {
            var current = effect;
            Run(tag, () =>
            {
                switch (current.Type)
                {
                    case "area":
                        Blast(owner, location, current.Radius, current.Damage);
                        break;
                    case "effect":
                        Spawn(current.Name, owner.ID, location, direction);
                        break;
                    case "sound":
                        SpellScriptPatch.TryPlaySound(current.Name, location);
                        break;
                    case "heal":
                        var max = owner.stats.GetMaxHP();
                        if (owner.hp > 0f && owner.hp < max) owner.hp = Math.Min(max, owner.hp + current.Amount);
                        break;
                }
            });
        }
    }

    // Damages the other side inside a circle: monsters for a player's shot, players for a monster's.
    private static void Blast(Character owner, Vector2 center, float radius, float damage)
    {
        foreach (var target in CharMgr.character)
        {
            if (target == null || !target.exists || (target.playerIdx > -1) == (owner.playerIdx > -1)) continue;
            var x = target.loc.X - center.X;
            var y = target.loc.Y - center.Y;
            if (x * x + y * y <= radius * radius) ItemTriggerPatch.Strike(owner, target, damage);
        }
    }

    public static void QueueHit(ProjectileTag tag, Particle p, int target)
    {
        if (tag.Entry.OnHit.Count == 0 && string.IsNullOrEmpty(tag.Entry.ScriptId)) return;
        var owner = CharacterOf(tag.Owner);
        if (owner == null) return;
        // Positions are copied because the pool can reuse the particle before these run.
        var location = p.loc;
        var direction = Direction(p.traj, owner);
        Pending.Add(() =>
        {
            RunEffects(tag, tag.Entry.OnHit, location, direction);
            RunScript(tag, location, direction, "hit", target);
        });
    }

    public static void Expire(ProjectileTag tag, Particle p)
    {
        var owner = CharacterOf(tag.Owner);
        if (tag.Inherited || owner == null) return;
        var location = p.loc;
        var direction = Direction(p.traj, owner);
        RunEffects(tag, tag.Entry.OnExpire, location, direction);
        RunScript(tag, location, direction, "expire", -1);
    }

    public static void Tick(ProjectileTag tag, Particle p)
    {
        var owner = CharacterOf(tag.Owner);
        if (owner != null) RunScript(tag, p.loc, Direction(p.traj, owner), "tick", -1);
    }

    public static void Flush()
    {
        if (Pending.Count == 0) return;
        var actions = Pending.ToArray();
        Pending.Clear();
        foreach (var action in actions) action();
    }
}

[HarmonyPatch]
public static class ProjectilePatch
{
    private static float _scale = 1f;
    private static bool _widening;

    /// <summary>What a particle's Init and Update put back when they end.</summary>
    public struct Scope
    {
        internal ProjectileTag Spawner;
        internal string Source;
    }

    // A ranged shot above this aux value has landed and only tumbles.
    private static bool Flying(Particle p) => p.type != 17 || p.aux < 32;

    [HarmonyPatch(typeof(Particle), nameof(Particle.Init))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static void InitPrefix(Particle __instance, ref int type, ref Vector2 traj, ref float size, ref int aux, int owner,
        out Scope __state)
    {
        __state = new Scope { Spawner = ProjectileRuntime.Spawner, Source = ProjectileRuntime.Source };
        var parent = __state.Spawner;
        var set = ProjectileRuntime.Set;
        if (set == null && RuleStore.ItemBonuses == null) return;
        ProjectileRuntime.Forget(__instance);
        var c = ProjectileRuntime.CharacterOf(owner);
        if (set != null && set.Members.Count > 0)
        {
            // Read before a custom projectile changes the type.
            ProjectileRuntime.Source = (c == null ? null : MagicPiercePatch.DirectSource(c, type)) ?? __state.Source;
            ProjectileRuntime.SetSource(__instance, ProjectileRuntime.Source);
        }
        var entry = ProjectileRuntime.Spawning;
        if (entry != null && entry.Particle != type) entry = null;
        if (entry != null) ProjectileRuntime.Spawning = null;
        // A shot that another particle turns into is not replaced again.
        if (entry == null && parent == null)
        {
            var shot = ProjectileRuntime.Shot(c, type);
            if (shot != null)
            {
                var speed = (float)Math.Sqrt(traj.X * traj.X + traj.Y * traj.Y);
                var factor = speed > 0f ? shot.BaseSpeed / 1600f : 0f;
                traj = new Vector2(traj.X * factor, traj.Y * factor);
                type = shot.Particle;
                aux = shot.SpawnFlags;
                entry = shot;
            }
        }

        if (set == null) return;
        if (entry == null && parent == null && c != null) entry = set.Match(c.playerIdx > -1, type, aux, ProjectileRuntime.Source);
        ProjectileTag tag = null;
        if (entry != null)
        {
            tag = ProjectileRuntime.Tag(__instance, entry, owner, null);
            if (entry.Speed.HasValue) traj = new Vector2(traj.X * entry.Speed.Value, traj.Y * entry.Speed.Value);
            if (entry.Size.HasValue) size *= entry.Size.Value;
        }
        else if (parent != null && !ProjectileRuntime.CheckingHit)
        {
            tag = ProjectileRuntime.Tag(__instance, null, owner, parent);
        }

        ProjectileRuntime.Spawner = tag;
    }

    [HarmonyPatch(typeof(Particle), nameof(Particle.Init))]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void InitPostfix(Particle __instance, Scope __state)
    {
        ProjectileRuntime.Spawner = __state.Spawner;
        ProjectileRuntime.Source = __state.Source;
        var tag = ProjectileRuntime.Get(__instance);
        if (tag == null || tag.Inherited) return;
        if (tag.Entry.Lifetime.HasValue) __instance.frame *= tag.Entry.Lifetime.Value;
        var owner = ProjectileRuntime.CharacterOf(tag.Owner);
        if (owner != null) ProjectileRuntime.RunScript(tag, __instance.loc, __instance.traj, "cast", -1);
    }

    [HarmonyPatch(typeof(Particle), nameof(Particle.Update))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static void UpdatePrefix(Particle __instance, float frameTime, out Scope __state)
    {
        __state = new Scope { Spawner = ProjectileRuntime.Spawner, Source = ProjectileRuntime.Source };
        ProjectileRuntime.Source = ProjectileRuntime.SourceOf(__instance);
        var tag = ProjectileRuntime.Get(__instance);
        ProjectileRuntime.Spawner = tag;
        ProjectileRuntime.CheckingHit = false;
        if (tag != null && !tag.Inherited && tag.Entry.Gravity.HasValue && Flying(__instance))
            __instance.traj.Y += (tag.Entry.Gravity.Value - tag.Entry.BaseGravity) * frameTime;
    }

    [HarmonyPatch(typeof(Particle), nameof(Particle.Update))]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void UpdatePostfix(Particle __instance, Scope __state)
    {
        var tag = ProjectileRuntime.Spawner;
        ProjectileRuntime.Spawner = __state.Spawner;
        ProjectileRuntime.Source = __state.Source;
        if (tag != null)
        {
            if (!__instance.exists)
            {
                ProjectileRuntime.Forget(__instance);
                ProjectileRuntime.Expire(tag, __instance);
            }
            else if (!tag.Inherited)
            {
                ProjectileRuntime.Tick(tag, __instance);
            }
        }

        ProjectileRuntime.Flush();
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CheckHit))]
    [HarmonyPrefix]
    private static void CheckHitPrefix() => ProjectileRuntime.CheckingHit = true;

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CheckHit))]
    [HarmonyPostfix]
    private static void CheckHitPostfix() => ProjectileRuntime.CheckingHit = false;

    private static float[] Scaled(float[] values, ProjectileTag tag)
    {
        ProjectileSet.ApplyDamage(values, tag.Entry, tag.Inherited ? 0 : tag.Hits.Count);
        return values;
    }

    // Player shots carry their own damage values, which replace the shared ones after they are filled.
    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CalculateAndDealDamage))]
    [HarmonyPrefix]
    private static void DamagePrefix(Particle p, out float[] __state)
    {
        __state = null;
        var tag = ProjectileRuntime.Get(p);
        if (tag == null || !p.hasHVals) return;
        __state = (float[])p.hVals.Clone();
        Scaled(p.hVals, tag);
    }

    // Monster shots read the shared values.
    [HarmonyPatch(typeof(HitManager), "PopulateHVals")]
    [HarmonyPostfix]
    private static void SharedDamage(Particle p)
    {
        var tag = ProjectileRuntime.Get(p);
        if (tag == null) return;
        var owner = ProjectileRuntime.CharacterOf(p.owner);
        if (owner != null && owner.playerIdx > -1 && p.hasHVals) return;
        Scaled(HitManager.hVals, tag);
    }

    [HarmonyPatch(typeof(HitManager), nameof(HitManager.CalculateAndDealDamage))]
    [HarmonyPostfix]
    private static void DamagePostfix(Particle p, Character targ, int block, bool isDot, float[] __state)
    {
        if (__state != null) Array.Copy(__state, p.hVals, __state.Length);
        var tag = ProjectileRuntime.Get(p);
        if (tag == null || targ == null || isDot || block is not (0 or 5)) return;
        if (tag.Hits.Add(targ.ID)) ProjectileRuntime.QueueHit(tag, p, targ.ID);
    }

    // A larger projectile also hits a little further from its center.
    [HarmonyPatch(typeof(HitPoint), nameof(HitPoint.CheckPoint))]
    [HarmonyPostfix]
    // ReSharper disable once InconsistentNaming
    private static void Widen(HitPoint __instance, Character target, Particle p, ref bool __result)
    {
        if (__result || _widening) return;
        var size = ProjectileRuntime.Get(p)?.Entry.Size;
        if (size == null || size.Value <= 1f) return;
        var reach = 24f * (size.Value - 1f);
        var origin = p.loc;
        _widening = true;
        try
        {
            for (var i = 0; i < 4 && !__result; i++)
            {
                p.loc = new Vector2(origin.X + (i == 0 ? reach : i == 1 ? -reach : 0f), origin.Y + (i == 2 ? reach : i == 3 ? -reach : 0f));
                __result = __instance.CheckPoint(target, p);
            }
        }
        finally
        {
            p.loc = origin;
            _widening = false;
        }
    }

    [HarmonyPatch(typeof(Particle), nameof(Particle.Draw))]
    [HarmonyPrefix]
    // ReSharper disable once InconsistentNaming
    private static void DrawPrefix(Particle __instance)
    {
        var tag = ProjectileRuntime.Get(__instance);
        if (tag != null && !tag.Inherited && tag.Entry.Size.HasValue) _scale = tag.Entry.Size.Value;
    }

    [HarmonyPatch(typeof(Particle), nameof(Particle.Draw))]
    [HarmonyPostfix]
    private static void DrawPostfix() => _scale = 1f;

    [HarmonyPatch]
    public static class SpriteScale
    {
        private static IEnumerable<MethodBase> TargetMethods()
        {
            return AccessTools.GetDeclaredMethods(typeof(XTexture))
                .Where(m => (m.Name == "Draw" || m.Name == "DrawFlipped") &&
                    m.GetParameters().Any(a => a.Name == "scale" && a.ParameterType == typeof(Vector2)))
                .Cast<MethodBase>();
        }

        private static void Prefix(ref Vector2 scale)
        {
            if (_scale != 1f) scale = new Vector2(scale.X * _scale, scale.Y * _scale);
        }
    }
}
