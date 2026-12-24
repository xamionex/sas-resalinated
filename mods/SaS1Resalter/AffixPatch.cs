using System;
using System.Collections.Generic;
using HarmonyLib;
using LootEdit;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.hit;
using ProjectTower.particles;
using ProjectTower.player;

namespace SaS1Resalter
{
    internal static class AffixValues
    {
        [ThreadStatic]
        private static bool _evaluating;

        private static int _lastErrorLog = -10000;
        public static readonly Dictionary<string, double> Empty = new Dictionary<string, double>();

        public static bool IsEvaluating
        {
            get { return _evaluating; }
        }

        public static Dictionary<string, double> For(Character c)
        {
            if (c == null || c.playerIdx < 0 || c.stats == null || _evaluating) return Empty;
            if (!AffixLibrary.MayHaveAffixes() && !PotionBuffState.HasActive(c)) return Empty;
            _evaluating = true;
            try
            {
                var totals = AffixLibrary.MayHaveAffixes()
                    ? AffixLibrary.Totals(c)
                    : Empty;
                var active = PotionBuffState.ActiveTotals(c);
                if (active.Count == 0) return totals;
                var merged = new Dictionary<string, double>(totals);
                foreach (var pair in active)
                {
                    double current;
                    merged.TryGetValue(pair.Key, out current);
                    merged[pair.Key] = current + pair.Value;
                }
                return merged;
            }
            catch (Exception ex)
            {
                int now = Environment.TickCount;
                if (unchecked(now - _lastErrorLog) > 5000)
                {
                    _lastErrorLog = now;
                    Plugin.Instance?.Log.LogWarning("[Affix] evaluation failed: " + ex.Message);
                }
                return Empty;
            }
            finally
            {
                _evaluating = false;
            }
        }

        public static double Total(Dictionary<string, double> totals, params string[] eids)
        {
            return AffixRules.Additive(totals, eids);
        }
    }

    /// <summary>Harmony hooks for the core stat, pool, movement, attack and defense affix families.</summary>
    [HarmonyPatch]
    public static class AffixPatch
    {
        [HarmonyPatch(typeof(PlayerStats), nameof(PlayerStats.GetEquipAdjustedStat))]
        [HarmonyPostfix]
        private static void GetEquipAdjustedStatPostfix(
            PlayerStats __instance,
            int s,
            InvLoot replaceLoot,
            ref int __result
        )
        {
            if (s < 0 || s > 5 || AffixValues.IsEvaluating) return;
            var c = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            string eid;
            switch (s)
            {
                case 0: eid = "ADD_STRENGTH"; break;
                case 1: eid = "ADD_ENDURANCE"; break;
                case 2: eid = "ADD_DEXTERITY"; break;
                case 3: eid = "ADD_WILLPOWER"; break;
                case 4: eid = "ADD_MAGIC"; break;
                default: eid = "ADD_WISDOM"; break;
            }
            double bonus = AffixRules.Get(totals, eid);
            if (bonus != 0.0) __result += (int)Math.Round(bonus);
        }

        [HarmonyPatch(typeof(PlayerStats), "GetHP")]
        [HarmonyPostfix]
        private static void GetHPPostfix(PlayerStats __instance, ref float __result)
        {
            var c = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            __result = (__result + (float)AffixRules.Get(totals, "ADD_MAX_HP"))
                * (1f + (float)AffixRules.Get(totals, "MULT_MAX_HP"));
            if (__result < 1f) __result = 1f;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetSP")]
        [HarmonyPostfix]
        private static void GetSPPostfix(PlayerStats __instance, ref float __result)
        {
            var c = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            __result = (__result + (float)AffixRules.Get(totals, "ADD_MAX_SP"))
                * (1f + (float)AffixRules.Get(totals, "MULT_MAX_SP"));
            if (__result < 1f) __result = 1f;
        }

        [HarmonyPatch(typeof(PlayerStats), "GetMP")]
        [HarmonyPostfix]
        private static void GetMPPostfix(PlayerStats __instance, ref float __result)
        {
            var c = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            __result = (__result + (float)AffixRules.Get(totals, "ADD_MAX_MP"))
                * (1f + (float)AffixRules.Get(totals, "MULT_MAX_MP"));
            if (__result < 0f) __result = 0f;
        }

        [HarmonyPatch(typeof(CharUpdate), nameof(CharUpdate.GetRunSpeed))]
        [HarmonyPostfix]
        private static void GetRunSpeedPostfix(CharUpdate __instance, ref float __result)
        {
            var c = RulesAccess.CharUpdateCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            __result = (__result + (float)AffixRules.Get(totals, "ADD_RUNSPEED"))
                * (1f + (float)AffixRules.Get(totals, "MULT_RUNSPEED"));
        }

        [HarmonyPatch(typeof(CharStats), nameof(CharStats.GetDefense), new[] { typeof(int) })]
        [HarmonyPostfix]
        private static void GetDefensePostfix(CharStats __instance, int stat, ref float __result)
        {
            if (stat < 0 || stat > 6) return;
            var c = RulesAccess.CharStatsCharacter(__instance);
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            string typeEid;
            switch (stat)
            {
                case 0: typeEid = "BLUNT"; break;
                case 1: typeEid = "FIRE"; break;
                case 2: typeEid = "LIT"; break;
                case 3: typeEid = "SLASH"; break;
                case 4: typeEid = "POISON"; break;
                case 5: typeEid = "HOLY"; break;
                default: typeEid = "ARCANE"; break;
            }
            bool physical = stat == 0 || stat == 1 || stat == 4;
            bool elemental = stat == 1 || stat == 2 || stat == 5 || stat == 6;
            double add = AffixRules.Get(totals, "ADD_" + typeEid + "_DEF")
                + AffixRules.Get(totals, "ADD_ALL_DEF")
                + (physical ? AffixRules.Get(totals, "ADD_PHYS_DEF") : 0.0)
                + (elemental ? AffixRules.Get(totals, "ADD_ELEM_DEF") : 0.0);
            double mult = AffixRules.Get(totals, "MULT_" + typeEid + "_DEF")
                + AffixRules.Get(totals, "MULT_ALL_DEF")
                + (physical ? AffixRules.Get(totals, "MULT_PHYS_DEF") : 0.0)
                + (elemental ? AffixRules.Get(totals, "MULT_ELEM_DEF") : 0.0);
            __result = (__result + (float)add) * (1f + (float)mult);
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetAttackPoiseDamage))]
        [HarmonyPostfix]
        private static void GetAttackPoiseDamagePostfix(
            CharStatsAttackVals __instance,
            Particle particle,
            ref float __result
        )
        {
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            __result = (__result + (float)AffixRules.Get(totals, "ADD_STAGGER_ATK"))
                * (1f + (float)AffixRules.Get(totals, "MULT_STAGGER_ATK")
                    + (float)AffixRules.Get(totals, "POTION_BUFF_GOLDEN_STAGGER")
                    + (float)AffixRules.Get(totals, "POTION_ENCHANT_MULT_STAGGER"));
        }

        [HarmonyPatch(typeof(PlayerStats), "GetDropRate", new Type[] { })]
        [HarmonyPostfix]
        private static void GetDropRatePostfix(PlayerStats __instance, ref float __result)
        {
            var c = RulesAccess.PlayerCharacter(RulesAccess.PlayerStatsPlayer(__instance));
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            double add = AffixRules.Get(totals, "ADD_MORE_ITEMS");
            if (add != 0.0) __result += (float)add;
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetDefaultAttackVal))]
        [HarmonyPostfix]
        private static void ChargeAffixPostfix(
            CharStatsAttackVals __instance,
            Player p,
            Particle particle,
            int type,
            float elementalRingFac,
            ref float __result
        )
        {
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0 || c.script == null) return;
            float charge = c.script.chargeVal;
            if (charge <= 0.1f) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            double bonus = AffixRules.Get(totals, "MULT_CHARGEUP_ATK_DAM");
            if (bonus != 0.0) __result *= 1f + (float)bonus * charge;
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), "GetMagicAtkVal")]
        [HarmonyPostfix]
        private static void GetMagicAtkValPostfix(CharStatsAttackVals __instance, ref float __result)
        {
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            double mult =
                AffixRules.Get(totals, "MULT_MAGIC_DAM")
                + AffixRules.Get(totals, "POTION_BUFF_MULT_MAGIC_DAM");
            if (mult != 0.0) __result *= 1f + (float)mult;
        }

        [HarmonyPatch(typeof(ProjectTower.hit.HitDamage), nameof(ProjectTower.hit.HitDamage.Damage))]
        [HarmonyPostfix]
        private static void HitDamagePostfix(Character c, Particle p, bool block)
        {
            if (c == null || p == null || p.owner < 0) return;
            var characters = ProjectTower.character.CharMgr.character;
            if (characters == null || p.owner >= characters.Length) return;
            var attacker = characters[p.owner];
            if (attacker == null) return;
            float hitTotal = 0f;
            var hVal = ProjectTower.hit.HitManager.hVal;
            if (hVal != null)
            {
                for (int i = 0; i < hVal.Length; i++)
                    if (hVal[i] > 0f) hitTotal += hVal[i];
            }
            if (c.playerIdx > -1 && attacker.playerIdx < 0 && hitTotal > 0f)
            {
                var defenderTotals = AffixValues.For(c);
                if (defenderTotals.Count > 0)
                {
                    double thorns = AffixRules.Get(defenderTotals, "MULT_THORNS_GETHIT");
                    if (thorns > 0.0)
                    {
                        float oldHp = attacker.hp;
                        attacker.hp -= hitTotal * (float)thorns;
                        HitFunctions.CheckSalt75(attacker, oldHp);
                    }
                }
                return;
            }
            if (c.playerIdx > -1 || attacker.playerIdx < 0) return;
            bool weapon =
                p.type == 5
                || p.type == 11
                || p.type == 117
                || p.type == 126
                || p.type == 61;
            var totals = AffixValues.For(attacker);
            if (totals.Count == 0) return;
            var owner = attacker.GetPlayer();
            if (owner == null || owner.stats == null) return;
            string suffix = weapon ? "_ATK" : "_SPELL";
            if (hitTotal > 0f)
            {
                double manahit = AffixRules.Get(
                    totals,
                    weapon ? "POTION_BUFF_MANAHIT_ATK" : "POTION_BUFF_MANAHIT_SPELL"
                );
                if (manahit > 0.0)
                {
                    float maxMp = RulesAccess.GetMP(owner.stats);
                    float gain = (float)(manahit * hitTotal);
                    attacker.mp = Math.Min(maxMp, attacker.mp + gain);
                }
            }
            float hpGain =
                (float)AffixRules.Get(totals, "ADD_HP_HIT" + suffix)
                + (float)AffixRules.Get(totals, "ADD_HP_HIT_PERCENT" + suffix) * hitTotal;
            float mpGain =
                (float)AffixRules.Get(totals, "ADD_MP_HIT" + suffix)
                + (float)AffixRules.Get(totals, "ADD_MP_HIT_PERCENT" + suffix) * hitTotal;
            float spGain =
                (float)AffixRules.Get(totals, "ADD_SP_HIT" + suffix)
                + (float)AffixRules.Get(totals, "ADD_SP_HIT_PERCENT" + suffix) * hitTotal;
            float saltGain = (float)AffixRules.Get(totals, "ADD_SALT_HIT" + suffix);
            if (hpGain > 0f)
            {
                float maxHp = RulesAccess.GetHP(owner.stats);
                attacker.hp = Math.Min(maxHp, attacker.hp + hpGain);
            }
            if (mpGain > 0f)
            {
                float maxMp = RulesAccess.GetMP(owner.stats);
                attacker.mp = Math.Min(maxMp, attacker.mp + mpGain);
            }
            if (spGain > 0f)
            {
                float maxSp = RulesAccess.GetSP(owner.stats);
                attacker.stamina = Math.Min(maxSp, attacker.stamina + spGain);
            }
            if (saltGain >= 1f) RulesAccess.AddSalt(owner, (int)Math.Round(saltGain));
            float shift = (float)AffixRules.Get(totals, "ADD_ELEM_BAL_HIT" + suffix);
            if (shift != 0f) RulesAccess.AddMagBalance(attacker, shift);
            double selfPoison = AffixRules.Get(totals, "ADD_PLAYER_POISON_HIT" + suffix);
            if (selfPoison > 0.0)
                RulesAccess.SetBuff(attacker, 4, (float)selfPoison, (float)selfPoison);
            double poisonBuildup = AffixRules.Get(totals, "ADD_POISON_BUILDUP_HIT");
            if (poisonBuildup > 0.0)
                RulesAccess.SetBuff(c, 4, (float)poisonBuildup * 2f, (float)poisonBuildup);
            double balance = AffixRules.Get(totals, "ADD_ELEM_BAL_HIT" + suffix);
            if (balance != 0.0) RulesAccess.AddMagBalance(c, (float)balance);
            double reset = AffixRules.Get(totals, "ON_ELEM_BAL_RESET_HIT" + suffix);
            if (reset > 0.0 && c.buffs != null) c.buffs.magBalance = 0f;
            double projectileChance = AffixRules.Get(totals, "CHANCE_CREATE_PROJECTILE_HIT" + suffix);
            if (projectileChance > 0.0)
            {
                float chance = projectileChance > 1.0 ? (float)(projectileChance / 100.0) : (float)projectileChance;
                string property = AffixLibrary.Property(attacker, "CHANCE_CREATE_PROJECTILE_HIT" + suffix);
                if (!string.IsNullOrEmpty(property) && RulesAccess.RandChance(chance))
                    AffixEffects.SpawnEffect(attacker, c.loc, property);
            }
        }
    }
}
