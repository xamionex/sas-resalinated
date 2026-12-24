using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using Microsoft.Xna.Framework;
using ProjectTower.character;
using ProjectTower.character.trigs.activators;
using ProjectTower.character.update;
using ProjectTower.particles;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>The cost and balance fields of one spell_defs.json entry.</summary>
    internal sealed class SpellRules
    {
        public float? Focus;
        public float? Stamina;
        /// <summary>none, fire, lit, blood, or empty to keep the game's.</summary>
        public string BalanceType = "";
        public float? Balance;

        public bool ChangesBalance
        {
            get { return Balance.HasValue || BalanceType.Length > 0; }
        }

        public static SpellRules Find(string spell)
        {
            var root = SidecarConfigLoader.ReadObject("spell_defs.json", 1);
            var spells = root == null ? null : MiniJson.AsObject(MiniJson.Field(root, "spells"));
            var entry = spells == null ? null : MiniJson.AsObject(MiniJson.Field(spells, spell));
            if (entry == null) return null;
            return new SpellRules
            {
                Focus = Number(entry, "focus_cost"),
                Stamina = Number(entry, "stamina_cost"),
                Balance = Number(entry, "balance_value"),
                BalanceType = (MiniJson.Str(MiniJson.Field(entry, "balance_type")) ?? "").Trim().ToLowerInvariant()
            };
        }

        private static float? Number(Dictionary<string, object> entry, string key)
        {
            double value = MiniJson.Num(MiniJson.Field(entry, key), double.NaN);
            return double.IsNaN(value) ? (float?)null : (float)value;
        }

        /// <summary>The balance a cast adds, negative for lightning, given what the game would add.</summary>
        public float Adjusted(float vanilla)
        {
            float amount = Math.Abs(Balance ?? vanilla);
            switch (BalanceType)
            {
                case "": return vanilla < 0f || (vanilla == 0f && Balance < 0f) ? -amount : amount;
                case "fire": return amount;
                case "lit": return -amount;
                default: return 0f;
            }
        }
    }

    /// <summary>The spell being cast right now, so the shared cost and balance methods know whose numbers to use.</summary>
    internal sealed class SpellCast
    {
        public const int BloodBuff = 26;

        [ThreadStatic]
        public static SpellCast Current;

        public Character Caster;
        public LootDef Spell;
        public SpellRules Rules;
        public bool Paid;
        public bool Balanced;
        public bool Bled;

        private static readonly MethodInfo Burn = AccessTools.Method(typeof(CharUpdate), "BurnStamina");

        public static SpellCast Of(Character c, LootDef spell)
        {
            return new SpellCast { Caster = c, Spell = spell, Rules = SpellRules.Find(spell.name) };
        }

        private static LootDef[] Catalog
        {
            get { return LootCatalog.category == null || LootCatalog.category.Length < 6 ? null : LootCatalog.category[5].loot; }
        }

        private static LootDef Equipped(Character c, int slot)
        {
            var spells = Catalog;
            var equipment = c.equipment;
            if (spells == null || slot < 0 || slot >= equipment.loadout.GetLength(1)) return null;
            var held = equipment.loadout[equipment.loadoutIdx, slot];
            return held.category == 5 && held.catalogIdx > -1 && held.catalogIdx < spells.Length ? spells[held.catalogIdx] : null;
        }

        public static LootDef Attack(Character c)
        {
            return c == null || c.equipment == null || c.update == null ? null : Equipped(c, c.update.lastAttackIdx + 1);
        }

        /// <summary>The spell behind a casting aura, which only knows its flags. Modded spells can share them.</summary>
        public static LootDef Aura(Character c, int type, int flags)
        {
            if (c == null || c.equipment == null || c.update == null) return null;
            Func<LootDef, bool> fits = spell => spell != null && spell.type == type && spell.flags == flags;
            var attack = Attack(c);
            if (fits(attack)) return attack;
            for (int slot = 0; slot < c.equipment.loadout.GetLength(1); slot++)
            {
                var spell = Equipped(c, slot);
                if (fits(spell)) return spell;
            }
            return Catalog == null ? null : Array.Find(Catalog, spell => fits(spell));
        }

        public float Cost()
        {
            float cost = Rules != null && Rules.Focus.HasValue ? Rules.Focus.Value : Magic.GetBaseCost(Spell);
            return cost * AffixCostAndDropPatch.SpellCostFactor(Caster, Spell.type);
        }

        /// <summary>Charge stamina and focus the way the game does for this type of spell.</summary>
        public void Pay(float cost)
        {
            Burn.Invoke(Caster.update, new object[] { cost, 0f });
            bool incantation = Spell.type == 1 || Spell.type == 3 || Spell.type == 5;
            if (incantation) cost *= Magic.GetCharmAdjustedCost(Caster, Spell.type);
            cost *= Spell.type == 2
                ? RulesAccess.GetWeightPerc(Caster, null) * 0.55f + 0.45f
                : Magic.GetWeightAdjustedRatio(Caster, Spell.type);
            Spend(Caster, cost / 2f);
        }

        /// <summary>Focus is the part of the stamina bar that stays used until it is restored.</summary>
        public static void Spend(Character c, float focus)
        {
            c.spCapDmg += focus;
            var player = c.GetPlayer();
            if (player == null) return;
            float most = RulesAccess.GetSP(player.stats) - c.stats.GetCastMin();
            if (focus > 0f && c.spCapDmg > most) c.spCapDmg = Math.Max(0f, most);
        }

        /// <summary>What the game adds for the effect a spell has, for spells whose effect is replaced.</summary>
        private float VanillaBalance()
        {
            bool incantation = Spell.type == 1;
            if (Spell.type != 0 && !incantation) return 0f;
            float strong = incantation && RulesAccess.IsEnhanced() ? 4f : 2f;
            switch (Spell.flags)
            {
                case 0: case 1: case 19: case 20: return incantation ? 0f : -2f;
                case 7: case 8: case 38: return incantation ? 0f : 2f;
                case 28: return -0.2f;
                case 29: case 30: return 0.2f;
                case 31: return 1f;
                case 9: case 22: case 25: return incantation ? strong : 0f;
                case 10: case 23: case 24: return incantation ? -strong : 0f;
                default: return 0f;
            }
        }

        /// <summary>Balance and affixes the game did not handle itself.</summary>
        public void Finish(bool replaced)
        {
            if (!Paid) return;
            if (replaced && !Balanced) RulesAccess.AddMagBalance(Caster, VanillaBalance());
            if (Rules != null && Rules.ChangesBalance)
            {
                if (!Balanced && Rules.Adjusted(0f) != 0f) RulesAccess.AddMagBalance(Caster, 0f);
                if (!Bled && Rules.BalanceType == "blood")
                    RulesAccess.SetBuff(Caster, BloodBuff, Rules.Balance ?? 10f, 1f);
            }
            AffixEffects.ApplyPotionAffixes(Caster, Spell.name);
        }

        /// <summary>True when only the item's affixes and script should run, not the game's effect.</summary>
        public bool ReplacesEffect
        {
            get { return ItemExtFields.Flag(Spell.name, "affixesReplaceEffect"); }
        }

        /// <summary>Cast without the game's effect. script may be null.</summary>
        public void CastReplaced(float cost, Action script)
        {
            var previous = Current;
            Current = this;
            try
            {
                if (script != null) script();
                Pay(cost);
                Finish(true);
            }
            finally
            {
                Current = previous;
            }
        }
    }

    [HarmonyPatch]
    public static class SpellCastPatch
    {
        [HarmonyPatch(typeof(CharTrigSpells), nameof(CharTrigSpells.TryTrigs))]
        [HarmonyPrefix]
        [HarmonyPriority(Priority.First)]
        private static void TryTrigsPrefix(int trig, Character c, out SpellCast __state)
        {
            __state = SpellCast.Current;
            if (trig != 16 || c == null || c.playerIdx < 0) return;
            var spell = SpellCast.Attack(c);
            if (spell != null) SpellCast.Current = SpellCast.Of(c, spell);
        }

        [HarmonyPatch(typeof(CharTrigSpells), nameof(CharTrigSpells.TryTrigs))]
        [HarmonyFinalizer]
        private static void TryTrigsFinalizer(int trig, SpellCast __state)
        {
            var cast = SpellCast.Current;
            SpellCast.Current = __state;
            if (trig != 16 || cast == null || cast == __state) return;
            Finish(cast);
        }

        internal static void Finish(SpellCast cast)
        {
            var previous = SpellCast.Current;
            SpellCast.Current = cast;
            try
            {
                cast.Finish(false);
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogError("[Spells] " + cast.Spell.name + ": " + ex);
            }
            finally
            {
                SpellCast.Current = previous;
            }
        }

        [HarmonyPatch(typeof(CharUpdate), "BurnStamina")]
        [HarmonyPrefix]
        [HarmonyPriority(Priority.First)]
        private static void BurnStaminaPrefix(CharUpdate __instance, ref float staminaBurn)
        {
            var cast = SpellCast.Current;
            if (cast == null || cast.Paid || cast.Caster.update != __instance) return;
            cast.Paid = true;
            if (cast.Rules != null && cast.Rules.Stamina.HasValue) staminaBurn = cast.Rules.Stamina.Value;
        }

        [HarmonyPatch(typeof(CharBuffs), "AddMagBalance")]
        [HarmonyPrefix]
        [HarmonyPriority(Priority.First)]
        private static void AddMagBalancePrefix(CharBuffs __instance, ref float val)
        {
            var cast = SpellCast.Current;
            if (cast == null || cast.Caster.buffs != __instance) return;
            cast.Balanced = true;
            if (cast.Rules == null || !cast.Rules.ChangesBalance) return;
            // Barrages add a tenth per bolt when the button is held, and a wand releases all of them at once.
            bool burst = (cast.Spell.flags == 28 || cast.Spell.flags == 29) && Math.Abs(val) > 1f;
            val = burst ? cast.Rules.Adjusted(val / 10f) * 10f : cast.Rules.Adjusted(val);
        }

        [HarmonyPatch(typeof(CharBuffs), "SetBuff", new[] { typeof(int), typeof(float) })]
        [HarmonyPrefix]
        private static bool SetBuffPrefix(CharBuffs __instance, int __0, ref float __1)
        {
            var cast = SpellCast.Current;
            if (__0 != SpellCast.BloodBuff || cast == null || cast.Caster.buffs != __instance) return true;
            cast.Bled = true;
            if (cast.Rules == null || !cast.Rules.ChangesBalance) return true;
            if (cast.Rules.BalanceType.Length > 0 && cast.Rules.BalanceType != "blood") return false;
            if (cast.Rules.Balance.HasValue) __1 = Math.Abs(cast.Rules.Balance.Value);
            return __1 > 0f;
        }

        [HarmonyPatch(typeof(Magic), nameof(Magic.GetCost))]
        [HarmonyPostfix]
        private static void GetCostPostfix(ref float __result)
        {
            var cast = SpellCast.Current;
            if (cast != null) __result = cast.Cost();
        }
    }

    /// <summary>Incantations and prayers take effect from the aura around the caster.</summary>
    [HarmonyPatch]
    public static class SpellAuraPatch
    {
        private static readonly Type Incantation = AccessTools.TypeByName("ProjectTower.particles.particles.magic.MagicAura");
        private static readonly Type Prayer = AccessTools.TypeByName("ProjectTower.particles.particles.magic.HealAura");

        [HarmonyTargetMethods]
        private static IEnumerable<MethodBase> Targets()
        {
            yield return AccessTools.Method(Incantation, "Update", new[] { typeof(Particle), typeof(float) });
            yield return AccessTools.Method(Prayer, "Update", new[] { typeof(Particle), typeof(float) });
        }

        /// <summary>The time left at which the game casts the spell.</summary>
        private static float CastTime(bool prayer, int flags)
        {
            if (flags == 9 || flags == 10) return 1.65f;
            if (prayer) return 1f;
            return flags == 39 ? 1.45f : flags == 43 ? 1.5f : 1f;
        }

        [HarmonyPrefix]
        private static bool Prefix(object __instance, Particle p, float frameTime, out SpellCast __state)
        {
            __state = null;
            if (p == null || p.owner < 0) return true;
            bool prayer = Prayer.IsInstanceOfType(__instance);
            float time = CastTime(prayer, p.flags);
            if (p.frame < time || p.frame - frameTime > time) return true;
            var c = ProjectileRuntime.CharacterOf(p.owner);
            if (c == null || c.playerIdx < 0) return true;
            // aux marks a prayer that is shown again without a cost.
            if (prayer && p.aux == 1) return true;
            if (c.anim.animName != "chant" && c.anim.animName != "fchant") return true;
            var spell = SpellCast.Aura(c, prayer ? 5 : 1, p.flags);
            if (spell == null) return true;
            var cast = SpellCast.Of(c, spell);
            try
            {
                var script = SpellScriptPatch.BindScript(c, spell, c.loc + new Vector2(0f, -60f), Vector2.Zero);
                if (script != null || cast.ReplacesEffect)
                {
                    if (c.stats.GetCanCast()) cast.CastReplaced(cast.Cost(), script);
                    p.frame -= frameTime;
                    return false;
                }
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogError("[Spells] " + spell.name + ": " + ex);
                p.frame -= frameTime;
                return false;
            }
            __state = cast;
            SpellCast.Current = cast;
            return true;
        }

        [HarmonyFinalizer]
        private static void Finalizer(SpellCast __state)
        {
            if (__state == null) return;
            SpellCast.Current = null;
            SpellCastPatch.Finish(__state);
        }
    }
}
