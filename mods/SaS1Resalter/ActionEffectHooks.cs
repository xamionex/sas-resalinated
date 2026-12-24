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
using ProjectTower.debug;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>
    /// Action effect hooks for ammo, thrown items, block plus light/strong weapon arts and bow
    /// charge release. Built-in effects reuse the existing ScriptVm cast host. Ammo consumption
    /// follows the vanilla loadout slot logic and unknown effect names keep the vanilla path.
    /// </summary>
    internal static class RangedShotContext
    {
        [ThreadStatic]
        public static float BowCharge;

        public static float DistanceFactor()
        {
            var sheet = RulesLibrary.CharacterSheet;
            if (sheet.IsEmpty || !sheet.Bool("chargeAttacks", "Bow_BowsUseChargeup", false))
                return 1f;
            if (!sheet.Has("chargeAttacks", "Bow_ArrowDistanceRatio")) return 1f;
            float ratio = sheet.Number("chargeAttacks", "Bow_ArrowDistanceRatio", 1.5f);
            return AffixFormulas.BowArrowSpeed(1f, BowCharge, ratio);
        }
    }

    [HarmonyPatch]
    public static class ActionEffectHooks
    {
        private static readonly Dictionary<int, long> LastWeaponArt = new Dictionary<int, long>();

        private static bool IsRangedTrigger(int trig)
        {
            return trig == 13
                || trig == 109
                || trig == 144
                || trig == 145
                || trig == 148
                || trig == 149
                || trig == 150
                || trig == 163
                || trig == 167;
        }

        private static int AmmoFlags(int flags)
        {
            switch (flags)
            {
                case 11:
                case 12:
                case 13:
                case 14:
                case 15:
                    return flags;
                case 16:
                case 17:
                    return 17;
                default:
                    return 10;
            }
        }

        private static string WeaponProperty(Character c, string eid)
        {
            if (c == null) return null;
            LootDef main;
            if (c.GetMainhandWeapon(out main) && main != null)
            {
                string property = AffixLibrary.ItemProperty(main.name, eid);
                if (!string.IsNullOrEmpty(property)) return property;
            }
            LootDef off;
            if (c.GetOffhandWeapon(out off) && off != null)
            {
                string property = AffixLibrary.ItemProperty(off.name, eid);
                if (!string.IsNullOrEmpty(property)) return property;
            }
            return null;
        }

        [HarmonyPatch(typeof(CharTrigRangedAtks), nameof(CharTrigRangedAtks.TryTrigs))]
        [HarmonyPrefix]
        private static bool TryTrigsPrefix(
            int trig,
            Vector2 location,
            Vector2 straj,
            Character c,
            ref bool __result
        )
        {
            if (c == null || c.playerIdx < 0 || c.equipment == null) return true;
            if (!IsRangedTrigger(trig)) return true;
            var player = c.GetPlayer();
            float bowCharge = BowChargeState.Get(c);
            RangedShotContext.BowCharge = bowCharge;

            if (c.script != null)
            {
                float charge = Math.Max(bowCharge, c.script.chargeVal);
                if (c.update != null) charge = Math.Max(charge, c.update.chargeVal);
                if (charge > 0.1f)
                {
                    string release = WeaponProperty(c, "ON_CHARGE_RELEASE_THROW_PROJECTILE");
                    if (!string.IsNullOrEmpty(release))
                        AffixEffects.SpawnEffect(c, location, release);
                }
            }

            string overrideEffect = WeaponProperty(c, "WEAPON_MISSILE_EFFECT_OVERRIDE");
            if (string.IsNullOrEmpty(overrideEffect))
            {
                string linked = WeaponProperty(c, "GUNBLADE_RANGED_OVERRIDE");
                if (!string.IsNullOrEmpty(linked))
                {
                    overrideEffect = linked;
                    if (
                        !ActionEffectLibrary.HasBuiltin(linked)
                        && ActionEffectLibrary.GetItemScript(linked) == null
                        && ActionEffectLibrary.GetSpellScript(linked) == null
                    )
                        overrideEffect = "FlintShot";
                }
            }
            if (!string.IsNullOrEmpty(overrideEffect))
            {
                // The vanilla shot is skipped, so its ammunition has to be spent here.
                LootDef loaded;
                int ammoSlot = AmmoSlot(c, player, out loaded);
                if (loaded != null) SpendAmmo(c, player, ammoSlot);
                AffixEffects.SpawnEffect(c, location, overrideEffect);
                BowChargeState.Reset(c);
                __result = true;
                return false;
            }

            LootDef ammoDef;
            int slotIndex = AmmoSlot(c, player, out ammoDef);
            if (ammoDef == null) return true;
            var script = ActionEffectLibrary.GetItemScript(ammoDef.name);
            if (script == null) return true;

            int ammoFlags = AmmoFlags(ammoDef.flags);
            SpendAmmo(c, player, slotIndex);
            Sound.Play3DSound(trig == 163 ? "blunder" : "bowfire", location, 0);
            try
            {
                var host = new SaS1SpellHost(c, location, straj, -1, -1, ammoFlags);
                SpellEventPatch.RunEvent(-1, () => new ScriptVm(script, host).RunEvent("cast"));
                BowChargeState.Reset(c);
                __result = true;
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogError("[ActionEffect] Ammo effect failed: " + ex);
                __result = true;
            }
            return false;
        }

        /// <summary>The loadout slot the current attack draws ammunition from. ammo is null when it uses none.</summary>
        private static int AmmoSlot(Character c, Player player, out LootDef ammo)
        {
            ammo = null;
            if (player == null || player.playerInv == null) return -1;
            int slotIndex = c.update.lastAttackIdx + 1;
            LootDef mainDef;
            LootDef offDef;
            if (c.GetMainhandWeapon(out mainDef) && mainDef.type == 18 && !c.GetOffhandWeapon(out offDef))
                slotIndex = 1;
            if (
                slotIndex < 0
                || c.equipment.loadout == null
                || c.equipment.loadoutIdx < 0
                || c.equipment.loadout.GetLength(0) <= c.equipment.loadoutIdx
                || c.equipment.loadout.GetLength(1) <= slotIndex
            )
                return -1;
            var slot = c.equipment.loadout[c.equipment.loadoutIdx, slotIndex];
            if (slot.category != 4 || slot.catalogIdx < 0 || slot.invIdx < 0) return -1;
            if (slot.invIdx >= player.playerInv.inventory.Length) return -1;
            var inv = player.playerInv.inventory[slot.invIdx];
            if (inv == null || inv.catalogIdx < 0) return -1;
            var ammoLoots = LootCatalog.category[4].loot;
            if (inv.catalogIdx < ammoLoots.Length) ammo = ammoLoots[inv.catalogIdx];
            return slotIndex;
        }

        private static void SpendAmmo(Character c, Player player, int slotIndex)
        {
            if (DebugMgr.unlimitedAmmo) return;
            var slot = c.equipment.loadout[c.equipment.loadoutIdx, slotIndex];
            var inv = player.playerInv.inventory[slot.invIdx];
            inv.count--;
            if (inv.count > 0) return;
            player.playerInv.inventory[slot.invIdx] = null;
            slot.invIdx = -1;
            slot.catalogIdx = -1;
            c.equipment.loadout[c.equipment.loadoutIdx, slotIndex] = slot;
        }

        [HarmonyPatch(typeof(CharTrigRangedAtks), nameof(CharTrigRangedAtks.TryTrigs))]
        [HarmonyPostfix]
        private static void TryTrigsPostfix(Character c, bool __result)
        {
            if (c != null && __result) BowChargeState.Reset(c);
            RangedShotContext.BowCharge = 0f;
        }

        [HarmonyPatch(
            typeof(PlayerInv),
            "FireUseItem",
            new[] { typeof(Character), typeof(Vector2), typeof(Vector2), typeof(LootDef) }
        )]
        [HarmonyPrefix]
        private static bool ThrownItemPrefix(
            Character c,
            Vector2 loc,
            Vector2 straj,
            LootDef lDef
        )
        {
            if (c == null || lDef == null) return true;
            var script = ActionEffectLibrary.GetItemScript(lDef.name);
            if (script == null) return true;
            AffixEffects.ApplyPotionAffixes(c, lDef.name);
            try
            {
                var host = new SaS1SpellHost(c, loc, straj, -1);
                SpellEventPatch.RunEvent(-1, () => new ScriptVm(script, host).RunEvent("cast"));
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogError("[ActionEffect] Thrown item failed for " + lDef.name + ": " + ex);
            }
            return false;
        }

        [HarmonyPatch(typeof(CharScript), nameof(CharScript.UpdateGotos))]
        [HarmonyPrefix]
        private static void UpdateGotosPrefix(Character c, CharKeys charKeys)
        {
            if (c == null || c.playerIdx < 0 || charKeys == null) return;
            if (!charKeys.keyBlock || !(charKeys.keyAttack || charKeys.keyStrong)) return;
            string eid = charKeys.keyStrong ? "BLOCK_STRONG_ART" : "BLOCK_LIGHT_ART";
            string property = WeaponProperty(c, eid);
            if (string.IsNullOrEmpty(property)) return;
            long now = DateTime.UtcNow.Ticks;
            lock (LastWeaponArt)
            {
                long last;
                if (LastWeaponArt.TryGetValue(c.ID, out last) && now - last < TimeSpan.TicksPerMillisecond * 400)
                    return;
                LastWeaponArt[c.ID] = now;
            }
            bool strong = charKeys.keyStrong;
            charKeys.keyAttack = false;
            charKeys.keyStrong = false;
            c.anim.SetAnimation(strong ? "strong" : "attack", true);
            AffixEffects.SpawnEffect(c, c.loc + new Vector2(c.face == 1 ? 30f : -30f, -40f), property);
        }
    }

    [HarmonyPatch]
    public static class RangedArrowSpeedPatch
    {
        [HarmonyPatch(typeof(CharTrigRangedAtks), nameof(CharTrigRangedAtks.TryTrigs))]
        [HarmonyPrefix]
        private static void TryTrigsPrefix(Character c)
        {
            if (c == null) return;
            RangedShotContext.BowCharge = BowChargeState.Get(c);
        }

        private static float Arrow1200()
        {
            return 1200f * RangedShotContext.DistanceFactor();
        }

        private static float Arrow1600()
        {
            return 1600f * RangedShotContext.DistanceFactor();
        }

        private static MethodInfo M(string name)
        {
            return AccessTools.Method(typeof(RangedArrowSpeedPatch), name);
        }

        [HarmonyPatch(typeof(CharTrigRangedAtks), nameof(CharTrigRangedAtks.TryTrigs))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> TryTrigsTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var result = RulesIl.ReplaceFloatWithGetter(
                instructions,
                1200f,
                M("Arrow1200"),
                3
            );
            result = RulesIl.ReplaceFloatWithGetter(result, 1600f, M("Arrow1600"), 1);
            return result;
        }
    }
}
