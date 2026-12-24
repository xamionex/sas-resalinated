using System;
using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectTower;
using ProjectTower.character;
using ProjectTower.hit;
using ProjectTower.particles;

namespace SaS1Resalter
{
    /// <summary>
    /// Schedules tick, expire and hit events for cast spell scripts. Cast events run synchronously
    /// in SpellScriptPatch; active instances tick on each game update while the caster is alive,
    /// run expire once when the caster dies or disappears, and run hit once per cast and enemy
    /// when a cast-owned projectile, effect or direct damage command hits that enemy.
    /// </summary>
    [HarmonyPatch]
    public static class SpellEventPatch
    {
        private sealed class Instance
        {
            public int Id;
            public int OwnerId;
            public GraphScriptDef Graph;
            public SpellScriptDef Legacy;
            public bool Expired;
            public readonly HashSet<int> HitTargets = new HashSet<int>();
        }

        private static readonly List<Instance> Instances = new List<Instance>();
        private static int _nextId = 1;
        private const int MaxInstances = 64;
        private const int MaxHitChainDepth = 64;

        // Cast-spawned particles are tagged with the script instance that owns them. The tag is
        // applied when Particle.Init runs during a script event, and propagated to child particles
        // spawned during a tagged particle's Update. Entries are cleared or retagged on every Init
        // because the particle pool reuses objects.
        private static readonly Dictionary<Particle, int> ParticleInstances = new Dictionary<Particle, int>();
        private const int MaxTrackedParticles = 4096;
        private static int _executingInstance = -1;
        private static int _updatingInstance = -1;
        private static int _hitChainDepth;

        /// Create a script instance before running the cast event. Returns -1 when the script has
        /// no tick, expire or hit event and does not need an active instance.
        public static int BeginCast(Character c, GraphScriptDef graph, SpellScriptDef legacy)
        {
            bool scheduled = false;
            if (graph != null)
                scheduled = graph.Graph.Nodes.Values.Any(n =>
                    n.Kind == "event_tick" || n.Kind == "event_expire" || n.Kind == "event_hit");
            else if (legacy != null)
                scheduled = legacy.Tick.Count > 0 || legacy.Expire.Count > 0 || legacy.Hit.Count > 0;
            if (!scheduled) return -1;
            var inst = new Instance
            {
                Id = _nextId++,
                OwnerId = c.ID,
                Graph = graph,
                Legacy = legacy
            };
            Instances.Add(inst);
            while (Instances.Count > MaxInstances) Instances.RemoveAt(0);
            return inst.Id;
        }

        public static void Remove(int instanceId)
        {
            if (instanceId < 0) return;
            for (int i = Instances.Count - 1; i >= 0; i--)
                if (Instances[i].Id == instanceId) Instances.RemoveAt(i);
        }

        public static void RunEvent(int instanceId, Action action)
        {
            int previous = _executingInstance;
            _executingInstance = instanceId;
            try
            {
                action();
            }
            finally
            {
                _executingInstance = previous;
            }
        }

        public static void Clear()
        {
            Instances.Clear();
            ParticleInstances.Clear();
            _executingInstance = -1;
            _updatingInstance = -1;
            _hitChainDepth = 0;
            _nextId = 1;
        }

        private static Instance FindInstance(int id)
        {
            for (int i = 0; i < Instances.Count; i++)
                if (Instances[i].Id == id) return Instances[i];
            return null;
        }

        private static Character CharacterOf(int id)
        {
            if (id < 0 || CharMgr.character == null || id >= CharMgr.character.Length) return null;
            return CharMgr.character[id];
        }

        /// Called by the spell host after direct damage commands damage a target.
        public static void NotifyDirectHit(int instanceId, int targetId)
        {
            if (instanceId < 0) return;
            var inst = FindInstance(instanceId);
            if (inst == null) return;
            FireHit(inst, targetId);
        }

        /// HitDamage.Damage runs for every connected projectile hit. Only particles tagged by a
        /// script cast fire hit events.
        [HarmonyPatch(typeof(HitDamage), nameof(HitDamage.Damage))]
        [HarmonyPostfix]
        private static void HitDamage_Postfix(Character c, Particle p)
        {
            if (c == null || p == null) return;
            int instanceId;
            if (!ParticleInstances.TryGetValue(p, out instanceId)) return;
            var inst = FindInstance(instanceId);
            if (inst == null) return;
            FireHit(inst, c.ID);
        }

        private static void FireHit(Instance inst, int targetId)
        {
            if (targetId < 0) return;
            if (!inst.HitTargets.Add(targetId)) return;
            if (_hitChainDepth >= MaxHitChainDepth)
            {
                Plugin.Instance.Log.LogWarning("[SpellScript] hit event chain limit reached");
                return;
            }
            Character c = CharacterOf(inst.OwnerId);
            if (c == null || !c.exists) return;
            _hitChainDepth++;
            try
            {
                Vector2 straj = new Vector2(c.face == 0 ? -1f : 1f, 0f);
                try { straj = c.trigs.GetSteeredSTraj(c) * new Vector2(1f, -1f); } catch { }
                var host = new SaS1SpellHost(c, c.loc, straj, inst.Id, targetId);
                RunEvent(inst.Id, () =>
                {
                    if (inst.Graph != null)
                        new GraphVm(inst.Graph, host).RunEvent("hit");
                    else
                        new ScriptVm(inst.Legacy, host).RunEvent("hit");
                });
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogError("[SpellScript] hit failed: " + ex.Message);
            }
            finally
            {
                _hitChainDepth--;
            }
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Init))]
        [HarmonyPostfix]
        private static void ParticleInit_Postfix(Particle __instance, int owner)
        {
            if (__instance == null) return;
            int tag = -1;
            if (_executingInstance >= 0)
            {
                var inst = FindInstance(_executingInstance);
                if (inst != null && owner == inst.OwnerId) tag = inst.Id;
            }
            if (tag < 0 && _updatingInstance >= 0) tag = _updatingInstance;
            if (tag >= 0)
            {
                if (ParticleInstances.Count > MaxTrackedParticles) ParticleInstances.Clear();
                ParticleInstances[__instance] = tag;
            }
            else
            {
                ParticleInstances.Remove(__instance);
            }
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Update))]
        [HarmonyPrefix]
        private static void ParticleUpdate_Pre(Particle __instance, out int __state)
        {
            __state = _updatingInstance;
            _updatingInstance = -1;
            if (__instance == null) return;
            int tag;
            if (ParticleInstances.TryGetValue(__instance, out tag)) _updatingInstance = tag;
        }

        [HarmonyPatch(typeof(Particle), nameof(Particle.Update))]
        [HarmonyPostfix]
        private static void ParticleUpdate_Post(int __state)
        {
            _updatingInstance = __state;
        }

        [HarmonyPatch(typeof(Game1), "Update", typeof(GameTime))]
        [HarmonyPostfix]
        private static void UpdatePostfix()
        {
            if (Instances.Count == 0) return;
            var snapshot = Instances.ToArray();
            foreach (var inst in snapshot)
            {
                Character c = CharacterOf(inst.OwnerId);
                if (c == null || !c.exists)
                {
                    Instances.Remove(inst);
                    continue;
                }
                bool dead = c.hp <= 0f;
                if (dead)
                {
                    if (!inst.Expired)
                    {
                        inst.Expired = true;
                        RunScheduled(inst, c, "expire");
                    }
                    Instances.Remove(inst);
                    continue;
                }
                RunScheduled(inst, c, "tick");
            }
        }

        private static void RunScheduled(Instance inst, Character c, string eventName)
        {
            try
            {
                Vector2 straj = new Vector2(c.face == 0 ? -1f : 1f, 0f);
                try { straj = c.trigs.GetSteeredSTraj(c) * new Vector2(1f, -1f); } catch { }
                var host = new SaS1SpellHost(c, c.loc, straj, inst.Id, -1);
                RunEvent(inst.Id, () =>
                {
                    if (inst.Graph != null)
                        new GraphVm(inst.Graph, host).RunEvent(eventName);
                    else
                        new ScriptVm(inst.Legacy, host).RunEvent(eventName);
                });
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogError("[SpellScript] " + eventName + " failed: " + ex.Message);
                Instances.Remove(inst);
            }
        }
    }
}
