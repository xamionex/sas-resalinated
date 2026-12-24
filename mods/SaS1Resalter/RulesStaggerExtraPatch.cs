using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.hit;
using ProjectTower.particles;

namespace SaS1Resalter
{
    internal static class StaggerPoiseState
    {
        private sealed class Entry
        {
            public float Initial;
            public float Remaining;
            public float Duration;
        }

        private static readonly object Gate = new object();
        private static readonly Dictionary<int, Entry> Entries = new Dictionary<int, Entry>();

        public static float Extra(Character c)
        {
            if (c == null || c.playerIdx > -1) return 0f;
            lock (Gate)
            {
                Entry entry;
                return Entries.TryGetValue(c.ID, out entry) ? entry.Remaining : 0f;
            }
        }

        public static void OnPoiseBreak(Character c)
        {
            if (c == null || c.playerIdx > -1 || c.stats == null) return;
            var globals = RulesLibrary.Globals;
            if (
                globals.IsEmpty
                || !globals.Has("staggerMonsterRules", "Stagger_EnemyPoiseBreakResetRatio")
            )
                return;
            float ratio = globals.Number(
                "staggerMonsterRules",
                "Stagger_EnemyPoiseBreakResetRatio",
                1f
            );
            lock (Gate) Entries.Remove(c.ID);
            float baseMax = c.stats.GetMaxPoise();
            float extra = baseMax * (ratio - 1f);
            if (Math.Abs(extra) < 0.001f)
            {
                c.poise = baseMax;
                return;
            }
            float duration = globals.Has(
                "staggerMonsterRules",
                "Stagger_EnemyPoiseResetDecayTime"
            )
                ? globals.Number("staggerMonsterRules", "Stagger_EnemyPoiseResetDecayTime", 4f)
                : 4f;
            if (duration < 0.05f) duration = 0.05f;
            lock (Gate)
            {
                Entries[c.ID] = new Entry
                {
                    Initial = extra,
                    Remaining = extra,
                    Duration = duration,
                };
            }
            c.poise = baseMax + extra;
        }

        public static void Decay(Character c, float frameTime)
        {
            if (c == null || c.playerIdx > -1 || frameTime <= 0f) return;
            lock (Gate)
            {
                Entry entry;
                if (!Entries.TryGetValue(c.ID, out entry)) return;
                float step = entry.Initial / entry.Duration * frameTime;
                entry.Remaining -= step;
                if (
                    (entry.Initial > 0f && entry.Remaining <= 0f)
                    || (entry.Initial < 0f && entry.Remaining >= 0f)
                )
                    Entries.Remove(c.ID);
                else
                    Entries[c.ID] = entry;
            }
        }
    }

    [HarmonyPatch]
    public static class StaggerStatePatch
    {
        [ThreadStatic]
        public static bool WasPoiseBroken;

        [HarmonyPatch(typeof(HitAnim), nameof(HitAnim.DoHitAnim))]
        [HarmonyPrefix]
        private static void DoHitAnimPrefix(Character c)
        {
            WasPoiseBroken = c != null && c.poise <= 0f;
        }

        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetMaxPoise))]
        [HarmonyPostfix]
        private static void GetMaxPoisePostfix(CharStats __instance, ref float __result)
        {
            var c = RulesAccess.CharStatsCharacter(__instance);
            if (c == null) return;
            if (c.playerIdx < 0)
            {
                float extra = StaggerPoiseState.Extra(c);
                if (extra != 0f) __result = Math.Max(0f, __result + extra);
                return;
            }
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            double add = AffixRules.Get(totals, "ADD_STAGGER_DEF");
            double mult = AffixRules.Get(totals, "MULT_STAGGER_DEF");
            if (add != 0.0 || mult != 0.0)
                __result = (float)((__result + add) * (1.0 + mult));
        }

        [HarmonyPatch(typeof(CharUpdate), nameof(CharUpdate.Update))]
        [HarmonyPostfix]
        private static void UpdatePostfix(CharUpdate __instance, float frameTime)
        {
            var c = RulesAccess.CharUpdateCharacter(__instance);
            if (c != null) StaggerPoiseState.Decay(c, frameTime);
        }
    }

    internal static class FallAltPain
    {
        public static bool OnFallNoDeath(Character c)
        {
            if (c == null || c.playerIdx < 0) return false;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return false;
            return AffixRules.Get(totals, "ON_FALL_NO_DEATH") > 0.0;
        }

        public static bool CanFallKill(Character c)
        {
            if (c == null) return false;
            if (!RulesAccess.FallingDeath(c)) return false;
            return !OnFallNoDeath(c);
        }
    }

    [HarmonyPatch]
    public static class FallAltPainPatch
    {
        [HarmonyPatch(typeof(CharMovement), nameof(CharMovement.Land))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> LandTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            var replacement = AccessTools.Method(typeof(FallAltPain), nameof(FallAltPain.CanFallKill));
            int replaced = 0;
            for (int i = 0; i < source.Count; i++)
            {
                var method = source[i].operand as MethodInfo;
                if (
                    (source[i].opcode == OpCodes.Call || source[i].opcode == OpCodes.Callvirt)
                    && method != null
                    && method.DeclaringType == typeof(Character)
                    && method.Name == "FallingDeath"
                )
                {
                    source[i] = RulesIl.CloneWith(source[i], OpCodes.Call, replacement);
                    replaced++;
                    break;
                }
            }
            if (replaced == 0)
                Plugin.Instance?.Log.LogWarning(
                    "[Rules] CharMovement.Land: FallingDeath call not found."
                );
            return source;
        }
    }

    /// <summary>Tracks bow charge-up from Bow_BowsUseChargeup and aim duration.</summary>
    internal static class BowChargeState
    {
        private sealed class Entry
        {
            public float Charge;
        }

        private static readonly object Gate = new object();
        private static readonly Dictionary<int, Entry> Entries = new Dictionary<int, Entry>();

        public static void Reset(Character c)
        {
            if (c == null) return;
            lock (Gate) Entries.Remove(c.ID);
        }

        public static float Get(Character c)
        {
            if (c == null) return 0f;
            lock (Gate)
            {
                Entry entry;
                return Entries.TryGetValue(c.ID, out entry) ? entry.Charge : 0f;
            }
        }

        public static void Advance(Character c, float delta)
        {
            if (c == null || delta <= 0f) return;
            lock (Gate)
            {
                Entry entry;
                if (!Entries.TryGetValue(c.ID, out entry))
                {
                    entry = new Entry();
                    Entries[c.ID] = entry;
                }
                entry.Charge += delta;
                if (entry.Charge > 1f) entry.Charge = 1f;
            }
        }

        public static bool IsBowAim(Character c)
        {
            if (c == null || c.anim == null) return false;
            string name = c.anim.animName;
            return name == "battack" || name == "fbatk";
        }

        public static float ArrowDistanceFactor(Character c)
        {
            if (c == null) return 1f;
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Bool("chargeAttacks", "Bow_BowsUseChargeup", false))
                return 1f;
            if (!sheet.Has("chargeAttacks", "Bow_ArrowDistanceRatio")) return 1f;
            float ratio = sheet.Number("chargeAttacks", "Bow_ArrowDistanceRatio", 1.5f);
            return AffixFormulas.BowArrowSpeed(1f, Get(c), ratio);
        }
    }

    [HarmonyPatch]
    public static class BowChargePatch
    {
        public static float SpeedFactor(Character c)
        {
            return BowChargeState.ArrowDistanceFactor(c);
        }

        [HarmonyPatch(typeof(CharScript), nameof(CharScript.UpdateGotos))]
        [HarmonyPostfix]
        private static void UpdateGotosPostfix(Character c, CharKeys charKeys)
        {
            if (c == null || c.playerIdx < 0 || c.script == null || charKeys == null) return;
            var sheet = RulesLibrary.CharacterSheet;
            if (
                sheet.IsEmpty
                || !sheet.Bool("chargeAttacks", "Bow_BowsUseChargeup", false)
            )
            {
                BowChargeState.Reset(c);
                return;
            }
            bool holding = charKeys.keyHoldX || charKeys.keyHoldB || charKeys.keyBlock;
            bool aiming =
                c.aiming
                && c.script.gotos != null
                && c.script.gotos.Length > 12
                && c.script.gotos[12] > -1
                && holding
                && BowChargeState.IsBowAim(c);
            if (!aiming)
            {
                if (!c.aiming || c.script.gotos == null || c.script.gotos[12] < 0)
                    BowChargeState.Reset(c);
                return;
            }
            float duration = sheet.Number("chargeAttacks", "Bow_BowAimDurationRatio", 1f);
            if (duration < 0.05f) duration = 0.05f;
            BowChargeState.Advance(c, ProjectTower.Game1.frameTime / duration);
        }
    }
}
