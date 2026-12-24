using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using Microsoft.Xna.Framework;
using ProjectTower.audio;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.particles;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>item_ext.json fields that change how items behave, read with a short throttle.</summary>
    internal static class ItemExtFields
    {
        private static Dictionary<string, object> _items;
        private static int _lastCheck = -10000;

        public static object Field(string item, string key)
        {
            if (string.IsNullOrEmpty(item)) return null;
            int now = Environment.TickCount;
            if (unchecked(now - _lastCheck) >= 500 || unchecked(now - _lastCheck) < 0)
            {
                _lastCheck = now;
                var root = SidecarConfigLoader.ReadObject("item_ext.json", 1);
                _items = root == null ? null : MiniJson.AsObject(MiniJson.Field(root, "items"));
            }
            if (_items == null) return null;
            var entry = MiniJson.AsObject(MiniJson.Field(_items, item));
            var fields = entry == null ? null : MiniJson.AsObject(MiniJson.Field(entry, "fields"));
            return fields == null ? null : MiniJson.Field(fields, key);
        }

        /// <summary>True only when the field is stored as true.</summary>
        public static bool Flag(string item, string key)
        {
            return Field(item, key) is bool flag && flag;
        }

        public static float Number(string item, string key)
        {
            return (float)MiniJson.Num(Field(item, key), 0.0);
        }

        public static string Text(string item, string key)
        {
            return MiniJson.Str(Field(item, key));
        }
    }

    /// <summary>
    /// Shield parry animations and durations, and weapons that parry with a linked shield while no real shield is held.
    /// </summary>
    [HarmonyPatch]
    public static class ItemParryPatch
    {
        [HarmonyPatch(typeof(Character), "Parry")]
        [HarmonyPrefix]
        private static bool ParryPrefix(Character __instance)
        {
            var c = __instance;
            if (c.playerIdx < 0 || c.equipment == null || !c.equipment.active) return true;
            var equipment = c.equipment;
            string shield = null;
            bool linked = false;
            var slot = equipment.loadout[equipment.loadoutIdx, 1];
            if (
                RulesAccess.HasSwordShieldLoadout(equipment)
                && slot.category == 1
                && slot.catalogIdx > -1
                && slot.catalogIdx < LootCatalog.category[1].loot.Length
            )
            {
                shield = LootCatalog.category[1].loot[slot.catalogIdx].name;
            }
            else
            {
                LootDef main;
                if (c.GetMainhandWeapon(out main) && main != null)
                {
                    shield = ItemExtFields.Text(main.name, "weaponShieldLink");
                    linked = true;
                }
            }
            string anim = ItemExtFields.Text(shield, "parryAnim");
            if (string.IsNullOrEmpty(anim)) return true;
            c.anim.SetAnimation(anim);
            // A linked shield has no vanilla parry window to fall back on.
            c.parryFrame = (float)MiniJson.Num(
                ItemExtFields.Field(shield, "parryTime"),
                linked ? 0.0 : 0.2
            );
            return false;
        }
    }

    /// <summary>
    /// One handed requirement from item_ext.json requirements.requiredSkill: "never" keeps a weapon two handed,
    /// "twohand" lets it be held in one hand as soon as it can be held in two.
    /// </summary>
    [HarmonyPatch]
    public static class WeaponHandRequirementPatch
    {
        [HarmonyPatch(typeof(PlayerStats), "Equippable")]
        [HarmonyPostfix]
        private static void EquippablePostfix(LootDef lootDef, int checkClass, ref int __result)
        {
            if (lootDef == null || lootDef.category != 0 || __result == 0) return;
            if (checkClass != -1 && checkClass != 0) return;
            var requirements = MiniJson.AsObject(ItemExtFields.Field(lootDef.name, "requirements"));
            if (requirements == null) return;
            __result = AffixFormulas.OneHandedRequirement(
                __result,
                MiniJson.Str(MiniJson.Field(requirements, "requiredSkill"))
            );
        }
    }

    /// <summary>
    /// Consumables: consumeDepletes false keeps the item, staminaCost and focusCost are charged on use,
    /// and affixesReplaceEffect leaves only the item's affixes.
    /// </summary>
    [HarmonyPatch]
    public static class ItemUsePatch
    {
        /// <summary>The item the running FireUseItem call uses, or null outside of one.</summary>
        [ThreadStatic]
        private static LootDef _used;

        private static readonly MethodInfo Burn = AccessTools.Method(typeof(CharUpdate), "BurnStamina");
        private static readonly HashSet<int> Drinks = new HashSet<int> { 0, 40, 46, 48, 49, 50, 65, 67, 70, 71, 72, 73 };

        private static void Used(Character c, LootDef item)
        {
            _used = item;
            if (c == null || item == null) return;
            float stamina = ItemExtFields.Number(item.name, "staminaCost");
            if (stamina > 0f) Burn.Invoke(c.update, new object[] { stamina, 0f });
            float focus = ItemExtFields.Number(item.name, "focusCost");
            if (focus > 0f) SpellCast.Spend(c, focus);
        }

        [HarmonyPatch(typeof(PlayerInv), "FireUseItem", new[] { typeof(Character), typeof(LootDef) })]
        [HarmonyPrefix]
        [HarmonyPriority(Priority.Last)]
        private static bool QuickPrefix(Character c, LootDef lDef, ref bool __result, bool __runOriginal)
        {
            if (!__runOriginal || c == null || lDef == null || !ItemExtFields.Flag(lDef.name, "affixesReplaceEffect"))
                return __runOriginal;
            if (Drinks.Contains(lDef.flags)) Sound.Play3DSound("sip", c.loc, 0);
            __result = true;
            return false;
        }

        [HarmonyPatch(typeof(PlayerInv), "FireUseItem", new[] { typeof(Character), typeof(LootDef) })]
        [HarmonyPostfix]
        private static void QuickPostfix(Character c, LootDef lDef, bool __result)
        {
            if (__result) Used(c, lDef);
        }

        [HarmonyPatch(typeof(PlayerInv), "FireUseItem", new[] { typeof(Character), typeof(Vector2), typeof(Vector2), typeof(LootDef) })]
        [HarmonyPostfix]
        private static void ThrownPostfix(Character c, LootDef lDef)
        {
            Used(c, lDef);
            if (lDef != null && ActionEffectLibrary.GetItemScript(lDef.name) == null)
                AffixEffects.ApplyPotionAffixes(c, lDef.name);
        }

        [HarmonyPatch(typeof(PlayerInv), "FireUseItem", new[] { typeof(Character) })]
        [HarmonyFinalizer]
        private static void QuickFinalizer()
        {
            _used = null;
        }

        [HarmonyPatch(typeof(PlayerInv), "FireUseItem", new[] { typeof(Character), typeof(Vector2), typeof(Vector2) })]
        [HarmonyFinalizer]
        private static void ThrownFinalizer()
        {
            _used = null;
        }

        [HarmonyPatch(typeof(PlayerInv), "RemoveConsumable")]
        [HarmonyPrefix]
        private static bool RemovePrefix(ref bool __result)
        {
            if (_used == null || !(ItemExtFields.Field(_used.name, "consumeDepletes") is bool depletes) || depletes)
                return true;
            __result = false;
            return false;
        }
    }

    /// <summary>weaponSpellDamage on weapons, and bashDamage and bashScaling on shields.</summary>
    [HarmonyPatch]
    public static class WeaponPowerPatch
    {
        private const int BashFlags = 235;
        private static readonly string[] Keys = { "blunt", null, "fire", "lightning", null, "poison", "slash", null, "holy", "arcane" };
        private static readonly KeyValuePair<string, int>[] Stats =
        {
            new KeyValuePair<string, int>("strength", 0),
            new KeyValuePair<string, int>("dexterity", 2),
            new KeyValuePair<string, int>("magic", 4),
            new KeyValuePair<string, int>("wisdom", 5)
        };

        [ThreadStatic]
        private static bool _spell;

        [HarmonyPatch(typeof(CharStatsAttackVals), "GetMagicAtkVal")]
        [HarmonyPrefix]
        private static void MagicPrefix()
        {
            _spell = true;
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), "GetMagicAtkVal")]
        [HarmonyFinalizer]
        private static void MagicFinalizer()
        {
            _spell = false;
        }

        [HarmonyPatch(typeof(InvLoot), "GetScaledValue")]
        [HarmonyPostfix]
        private static void ScaledValuePostfix(InvLoot __instance, int value, ref float __result)
        {
            if (!_spell || value != 0 || __instance.category != 0) return;
            var weapon = Item(0, __instance.catalogIdx);
            float power = weapon == null ? 0f : ItemExtFields.Number(weapon.name, "weaponSpellDamage");
            if (power <= 0f) return;
            float share = weapon.values[7] > 0f ? weapon.values[7] : 0.5f;
            float attack = weapon.values[0] * (weapon.flags >= 1 && weapon.flags <= 6 ? 1f - share : 1f);
            __result = attack > 0.01f
                ? __result * power / attack
                : power * (float)Math.Pow(Math.Max(1f, weapon.upgradeFac), __instance.upgrade);
        }

        private static LootDef Item(int category, int index)
        {
            var loot = LootCatalog.category[category].loot;
            return index > -1 && index < loot.Length ? loot[index] : null;
        }

        private static Dictionary<string, object> Bash(Character c, out InvLoot shield)
        {
            shield = null;
            if (c == null || c.playerIdx < 0 || c.equipment == null) return null;
            var held = c.equipment.loadout[c.equipment.loadoutIdx, 1];
            if (held.category != 1) return null;
            var item = Item(1, held.catalogIdx);
            var table = item == null ? null : MiniJson.AsObject(ItemExtFields.Field(item.name, "bashDamage"));
            var player = c.GetPlayer();
            if (table != null && player != null && held.invIdx > -1) shield = player.playerInv.inventory[held.invIdx];
            return table;
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), "GetShieldAttackVal")]
        [HarmonyPostfix]
        private static void ShieldPostfix(CharStatsAttackVals __instance, Player p, int type, ref float __result)
        {
            var c = RulesAccess.AttackValsCharacter(__instance);
            InvLoot shield;
            var table = Bash(c, out shield);
            if (table == null || p == null) return;
            string key = type >= 0 && type < Keys.Length ? Keys[type] : null;
            float damage = key == null ? 0f : AffixFormulas.RangeMiddle(MiniJson.Field(table, key + "MinMax"));
            if (damage <= 0f)
            {
                __result = 0f;
                return;
            }
            var item = Item(1, c.equipment.loadout[c.equipment.loadoutIdx, 1].catalogIdx);
            var scaling = MiniJson.AsObject(ItemExtFields.Field(item.name, "bashScaling"));
            float factor = 1f;
            if (scaling != null)
            {
                foreach (var stat in Stats)
                    factor += (float)MiniJson.Num(MiniJson.Field(scaling, stat.Key), 0.0) * p.stats.GetCappedStat40(stat.Value) / 50f;
            }
            damage *= factor * (float)Math.Pow(1.1, shield == null ? 0 : shield.upgrade);
            __result = __instance.GetGlobalModifiedDamage(damage, p, null);
        }

        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetAttackPoiseDamage))]
        [HarmonyPostfix]
        private static void PoisePostfix(CharStatsAttackVals __instance, Particle particle, ref float __result)
        {
            if (particle == null || particle.type != 5 || particle.flags != BashFlags) return;
            InvLoot shield;
            var table = Bash(RulesAccess.AttackValsCharacter(__instance), out shield);
            // 200 is what every shield that bashes has in Desalinated.
            if (table != null) __result *= AffixFormulas.RangeMiddle(MiniJson.Field(table, "staggerMinMax")) / 200f;
        }
    }

    /// <summary>
    /// items.InactiveLoadoutCostsEquipLoad: the weapons of the other loadout weigh too.
    /// An item held in both loadouts is counted once.
    /// </summary>
    [HarmonyPatch]
    public static class InactiveLoadoutWeightPatch
    {
        [HarmonyPatch(typeof(CharStats), "GetEquipWeight", new Type[0])]
        [HarmonyPostfix]
        private static void EquipWeightPostfix(CharStats __instance, ref float __result)
        {
            __result += InactiveWeight(__instance);
        }

        [HarmonyPatch(typeof(CharStats), "GetEquipWeight", new[] { typeof(Player), typeof(InvLoot) })]
        [HarmonyPostfix]
        private static void PreviewEquipWeightPostfix(CharStats __instance, ref float __result)
        {
            __result += InactiveWeight(__instance);
        }

        private static float InactiveWeight(CharStats stats)
        {
            if (!RulesLibrary.CharacterSheet.Bool("items", "InactiveLoadoutCostsEquipLoad", false))
                return 0f;
            var c = RulesAccess.CharStatsCharacter(stats);
            if (c == null || c.playerIdx < 0 || c.equipment == null) return 0f;
            var equipment = c.equipment;
            var held = new HashSet<LootDef>();
            for (int slot = 0; slot < 2; slot++)
                held.Add(Weapon(equipment, equipment.loadoutIdx, slot));
            float weight = 0f;
            for (int slot = 0; slot < 2; slot++)
            {
                var item = Weapon(equipment, 1 - equipment.loadoutIdx, slot);
                if (item != null && held.Add(item)) weight += item.weight;
            }
            return weight;
        }

        /// <summary>The weapon or shield in a hand slot, or null. Offhand weapons are stored 128 higher.</summary>
        private static LootDef Weapon(CharEquipment equipment, int loadout, int slot)
        {
            var equipped = equipment.loadout[loadout, slot];
            int index = equipped.catalogIdx;
            int category = 0;
            if (slot == 1)
            {
                if (index >= 128) index -= 128;
                else if (equipped.category == 1) category = 1;
                else return null;
            }
            var loot = LootCatalog.category[category].loot;
            return index > -1 && index < loot.Length ? loot[index] : null;
        }
    }
}
