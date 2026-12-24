using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectTower.audio;
using ProjectTower.character;
using ProjectTower.hit;
using ProjectTower.particles;
using SheetEdit.TextureSheet;

namespace SaS1Resalter
{
    /// <summary>State of one live particle that rules/projectiles.json or a custom projectile changes.</summary>
    internal sealed class ProjectileTag
    {
        public ProjectileEntry Entry;
        /// <summary>A child such as a burst or trail. It keeps the damage, element, size and hit effects.</summary>
        public bool Inherited;
        public int Owner;
        public int Generation;
        /// <summary>Countdown time the last update used, which some particles do several times per frame.</summary>
        public float Step;
        public bool Damaged;
        public bool PassThrough;
        /// <summary>Targets damaged, shared with the children of one projectile.</summary>
        public HashSet<int> Hits = new HashSet<int>();
    }

    /// <summary>Loads the projectile rules and runs their effects and node scripts.</summary>
    internal static class ProjectileRuntime
    {
        private const int MaxGeneration = 3;

        private static ConditionalWeakTable<Particle, ProjectileTag> _tags =
            new ConditionalWeakTable<Particle, ProjectileTag>();
        private static readonly List<Action> Pending = new List<Action>();
        private static Dictionary<string, object> _source;
        private static ProjectileSet _set = new ProjectileSet();
        private static int _checkedAt;
        private static bool _loaded;

        public static ProjectileTag Updating;
        public static ProjectileEntry Spawning;
        public static int EffectGeneration;
        public static float SizeScale = 1f;
        /// <summary>Blood and sparks made by a hit check are not children of the projectile.</summary>
        public static bool CheckingHit;

        public static ProjectileSet Set
        {
            get
            {
                int now = Environment.TickCount;
                if (!_loaded || unchecked(now - _checkedAt) > 1000)
                {
                    _loaded = true;
                    _checkedAt = now;
                    var data = SidecarConfigLoader.ReadObject(ProjectileSet.File, 1);
                    if (!ReferenceEquals(data, _source))
                    {
                        _source = data;
                        _set = ProjectileSet.Parse(data);
                        _tags = new ConditionalWeakTable<Particle, ProjectileTag>();
                    }
                }
                return _set;
            }
        }

        public static ProjectileTag Get(Particle p)
        {
            ProjectileTag tag;
            return p != null && _tags.TryGetValue(p, out tag) ? tag : null;
        }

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

        public static void Forget(Particle p)
        {
            _tags.Remove(p);
        }

        public static ProjectileTag Tag(Particle p, ProjectileEntry entry, int owner)
        {
            var tag = new ProjectileTag { Entry = entry, Owner = owner, Generation = EffectGeneration };
            _tags.Remove(p);
            _tags.Add(p, tag);
            return tag;
        }

        public static void TagChild(Particle p, ProjectileTag parent)
        {
            var tag = new ProjectileTag
            {
                Entry = parent.Entry,
                Inherited = true,
                Owner = parent.Owner,
                Generation = parent.Generation,
                Hits = parent.Hits
            };
            _tags.Remove(p);
            _tags.Add(p, tag);
        }

        /// <summary>Spawn a custom projectile from a point in a direction. speedFactor carries bow charge.</summary>
        public static bool Spawn(string name, int owner, Vector2 location, Vector2 direction, float speedFactor)
        {
            var entry = Set.FindCustom(name);
            if (entry == null || CharacterOf(owner) == null) return false;
            if (direction.LengthSquared() < 0.0001f)
                direction = new Vector2(CharacterOf(owner).face == 1 ? 1f : -1f, 0f);
            direction.Normalize();
            var traj = direction * entry.BaseSpeed * speedFactor;
            int list = entry.Layer == "additive" ? 5 : entry.Layer == "subtractive" ? 3 : 4;
            var previous = Spawning;
            Spawning = entry;
            int index;
            try
            {
                index = ParticleManager.AddParticle(list, entry.Particle, location, traj, 0f, 0f, entry.SpawnFlags, owner);
            }
            finally
            {
                Spawning = previous;
            }
            if (index < 0) return false;
            var particle = ParticleManager.particleList[list].particle[index];
            var tag = Get(particle);
            if (tag != null) RunScript(tag, particle, "cast", -1);
            return true;
        }

        private static Vector2 Direction(Vector2 direction, Character owner)
        {
            if (direction.LengthSquared() < 0.0001f) direction = new Vector2(owner.face == 1 ? 1f : -1f, 0f);
            direction.Normalize();
            return direction;
        }

        private static void RunScript(ProjectileTag tag, Particle p, string eventName, int target)
        {
            var owner = CharacterOf(tag.Owner);
            if (owner != null) RunScript(tag, p.loc, Direction(p.traj, owner), eventName, target);
        }

        private static void RunScript(ProjectileTag tag, Vector2 location, Vector2 direction, string eventName, int target)
        {
            if (tag.Inherited && eventName != "hit") return;
            if (string.IsNullOrEmpty(tag.Entry.ScriptId) || tag.Generation >= MaxGeneration) return;
            var script = SpellScriptLibrary.GetGraphById(tag.Entry.ScriptId);
            var owner = CharacterOf(tag.Owner);
            if (script == null || owner == null) return;
            Run(tag, () =>
            {
                var host = new SaS1SpellHost(owner, location, direction, -1, target, 10, true);
                new GraphVm(script, host).RunEvent(eventName);
            });
        }

        private static void Run(ProjectileTag tag, Action action)
        {
            int previous = EffectGeneration;
            var updating = Updating;
            EffectGeneration = tag.Generation + 1;
            Updating = null;
            try
            {
                SpellEventPatch.RunEvent(-1, action);
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogError("[Projectiles] " + tag.Entry.Id + " failed: " + ex.Message);
            }
            finally
            {
                EffectGeneration = previous;
                Updating = updating;
            }
        }

        private static void RunEffects(ProjectileTag tag, List<ProjectileEffect> effects, Vector2 location, Vector2 direction, int target)
        {
            var owner = CharacterOf(tag.Owner);
            if (owner == null || tag.Generation >= MaxGeneration) return;
            foreach (var effect in effects)
            {
                var current = effect;
                Run(tag, () =>
                {
                    var host = new SaS1SpellHost(owner, location, direction, -1, target, 10, true);
                    switch (current.Type)
                    {
                        case "area":
                            host.CallGame("damage_area", new[]
                            {
                                Val.Number(location.X), Val.Number(location.Y), Val.Number(current.Radius),
                                Val.Number(current.Damage), Val.Str(current.Element)
                            });
                            break;
                        case "effect":
                            var script = ActionEffectLibrary.GetBuiltinScript(current.Name);
                            if (script != null) new ScriptVm(script, host).RunEvent("cast");
                            break;
                        case "sound":
                            if (!string.IsNullOrEmpty(current.Name)) Sound.Play3DSound(current.Name, location, 0);
                            break;
                        case "heal":
                            host.CallGame("heal", new[] { Val.Number(current.Amount) });
                            break;
                    }
                });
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
                RunEffects(tag, tag.Entry.OnHit, location, direction, target);
                RunScript(tag, location, direction, "hit", target);
            });
        }

        public static void Expire(ProjectileTag tag, Particle p)
        {
            var owner = CharacterOf(tag.Owner);
            if (tag.Inherited || owner == null) return;
            var location = p.loc;
            var direction = Direction(p.traj, owner);
            RunEffects(tag, tag.Entry.OnExpire, location, direction, -1);
            RunScript(tag, location, direction, "expire", -1);
        }

        public static void Tick(ProjectileTag tag, Particle p)
        {
            RunScript(tag, p, "tick", -1);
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
    public static class ProjectileParticlePatch
    {
        private static bool IsArrowLike(int type)
        {
            return type == 11 || type == 117 || type == 61;
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Init))]
        [HarmonyPostfix]
        private static void InitPostfix(Particle __instance, int type, int flags, int owner)
        {
            PierceTracker.Reset(__instance);
            ProjectileRuntime.Forget(__instance);
            var set = ProjectileRuntime.Set;
            if (set.IsEmpty) return;
            var entry = ProjectileRuntime.Spawning;
            if (entry != null && entry.Particle != type) entry = null;
            if (entry != null) ProjectileRuntime.Spawning = null;
            var c = ProjectileRuntime.CharacterOf(owner);
            if (entry == null && c != null) entry = set.Match(c.playerIdx > -1, type, flags);
            if (entry != null)
            {
                ProjectileRuntime.Tag(__instance, entry, owner);
                if (entry.Speed.HasValue) __instance.traj *= entry.Speed.Value;
                return;
            }
            var parent = ProjectileRuntime.Updating;
            if (parent == null || ProjectileRuntime.CheckingHit) return;
            ProjectileRuntime.TagChild(__instance, parent);
            if (parent.Entry.Size.HasValue) __instance.size *= parent.Entry.Size.Value;
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Update))]
        [HarmonyPrefix]
        private static void UpdatePrefix(Particle __instance, float frameTime, out KeyValuePair<ProjectileTag, float> __state)
        {
            var tag = ProjectileRuntime.Get(__instance);
            __state = new KeyValuePair<ProjectileTag, float>(ProjectileRuntime.Updating, 0f);
            ProjectileRuntime.Updating = tag;
            ProjectileRuntime.CheckingHit = false;
            if (tag == null) return;
            bool stuck = IsArrowLike(__instance.type) && __instance.aux == 2;
            if (!tag.Inherited && !stuck)
            {
                float step = tag.Step > 0f ? tag.Step : frameTime;
                if (tag.Entry.Gravity.HasValue)
                    __instance.traj.Y += (tag.Entry.Gravity.Value - tag.Entry.BaseGravity) * step;
                if (tag.Entry.Lifetime.HasValue)
                    __instance.frame += ProjectileSet.LifetimeCorrection(step, tag.Entry.Lifetime.Value);
            }
            __state = new KeyValuePair<ProjectileTag, float>(__state.Key, __instance.frame);
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Update))]
        [HarmonyPostfix]
        private static void UpdatePostfix(Particle __instance, float frameTime, KeyValuePair<ProjectileTag, float> __state)
        {
            var tag = ProjectileRuntime.Updating;
            if (tag != null)
            {
                float used = __state.Value - __instance.frame;
                if (used > 0f && used <= frameTime * 10f) tag.Step = used;
                bool tumbling = IsArrowLike(__instance.type) && (__instance.aux == 0 || __instance.aux == 2);
                if (!tag.Inherited && tag.Entry.Pierce == PierceMode.Never && tag.Damaged && !tumbling)
                    __instance.exists = false;
                // The game never expires a bolt in mid air, so one with a lifetime is removed here.
                if (!tag.Inherited && tag.Entry.Lifetime.HasValue && __instance.type == 117 && __instance.frame <= 0f)
                    __instance.exists = false;
            }
            ProjectileRuntime.Updating = __state.Key;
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
        private static void CheckHitPrefix(Particle p)
        {
            var tag = ProjectileRuntime.Get(p);
            ProjectileRuntime.CheckingHit = true;
            if (tag != null) tag.PassThrough = false;
        }

        /// <summary>A piercing projectile damages the target and then behaves as if it had missed.</summary>
        [HarmonyPatch(typeof(HitManager), nameof(HitManager.CheckHit))]
        [HarmonyPostfix]
        private static void CheckHitPostfix(Particle p, ref bool __result)
        {
            ProjectileRuntime.CheckingHit = false;
            if (!__result) return;
            var tag = ProjectileRuntime.Get(p);
            if (tag != null && tag.PassThrough) __result = false;
        }

        [HarmonyPatch(typeof(HitPoint), nameof(HitPoint.CheckHitPoint))]
        [HarmonyPostfix]
        private static void CheckHitPointPostfix(Particle p, Character c, ref bool __result)
        {
            var tag = ProjectileRuntime.Get(p);
            if (tag == null || c == null) return;
            if (!tag.Inherited && tag.Entry.Pierce == PierceMode.Pierce && tag.Hits.Contains(c.ID))
            {
                __result = false;
                return;
            }
            if (__result || _widening || !tag.Entry.Size.HasValue || tag.Entry.Size.Value <= 1f) return;
            float reach = 24f * (tag.Entry.Size.Value - 1f);
            var origin = p.loc;
            _widening = true;
            try
            {
                for (int i = 0; i < 4 && !__result; i++)
                {
                    p.loc = origin + new Vector2(i == 0 ? reach : i == 1 ? -reach : 0f, i == 2 ? reach : i == 3 ? -reach : 0f);
                    __result = HitPoint.CheckHitPoint(p, c);
                }
            }
            finally
            {
                p.loc = origin;
                _widening = false;
            }
        }

        private static bool _widening;

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPrefix]
        private static void DamagePrefix(Character c, Particle p, out float[] __state)
        {
            __state = null;
            var tag = ProjectileRuntime.Get(p);
            if (tag == null || HitManager.hVal == null) return;
            __state = (float[])HitManager.hVal.Clone();
            ProjectileSet.ApplyDamage(HitManager.hVal, tag.Entry, tag.Inherited ? 0 : tag.Hits.Count);
        }

        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPostfix]
        private static void DamagePostfix(Character c, Particle p, bool block, float[] __state)
        {
            if (__state != null && HitManager.hVal != null)
                Array.Copy(__state, HitManager.hVal, Math.Min(__state.Length, HitManager.hVal.Length));
            var tag = ProjectileRuntime.Get(p);
            if (tag == null || c == null || block) return;
            tag.Damaged = true;
            tag.PassThrough = !tag.Inherited && tag.Entry.Pierce == PierceMode.Pierce;
            if (tag.Hits.Add(c.ID)) ProjectileRuntime.QueueHit(tag, p, c.ID);
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Draw))]
        [HarmonyPrefix]
        private static void DrawPrefix(Particle __instance)
        {
            var tag = ProjectileRuntime.Get(__instance);
            if (tag != null && !tag.Inherited && tag.Entry.Size.HasValue)
                ProjectileRuntime.SizeScale = tag.Entry.Size.Value;
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Draw))]
        [HarmonyPostfix]
        private static void DrawPostfix()
        {
            ProjectileRuntime.SizeScale = 1f;
        }
    }

    [HarmonyPatch]
    public static class ProjectileSpriteScalePatch
    {
        [HarmonyTargetMethods]
        private static IEnumerable<MethodBase> Targets()
        {
            return AccessTools.GetDeclaredMethods(typeof(XTexture))
                .Where(m => (m.Name == "Draw" || m.Name == "DrawFlipped")
                    && m.GetParameters().Any(a => a.Name == "scale" && a.ParameterType == typeof(Vector2)))
                .Cast<MethodBase>();
        }

        [HarmonyPrefix]
        private static void Prefix(ref Vector2 scale)
        {
            if (ProjectileRuntime.SizeScale != 1f) scale *= ProjectileRuntime.SizeScale;
        }
    }
}
