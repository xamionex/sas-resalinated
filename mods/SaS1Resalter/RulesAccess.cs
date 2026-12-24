using System;
using System.Reflection;
using HarmonyLib;
using LootEdit;
using Microsoft.Xna.Framework;
using ProjectTower.character;
using ProjectTower.character.update;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>
    /// Cached accessors for internal and private game members used by the rules and affix
    /// patches. Delegates are created once so hot paths avoid reflection.
    /// </summary>
    internal static class RulesAccess
    {
        private static readonly MethodInfo MainPlayerMethod = AccessTools.Method(
            typeof(PlayerMgr),
            "GetMainPlayer"
        );
        private static readonly MethodInfo WeightPercMethod = AccessTools.Method(
            typeof(CharStats),
            "GetWeightPerc",
            new[] { typeof(InvLoot) }
        );
        private static readonly MethodInfo GetHPMethod = AccessTools.Method(
            typeof(PlayerStats),
            "GetHP"
        );
        private static readonly MethodInfo GetSPMethod = AccessTools.Method(
            typeof(PlayerStats),
            "GetSP"
        );
        private static readonly MethodInfo GetMPMethod = AccessTools.Method(
            typeof(PlayerStats),
            "GetMP"
        );
        private static readonly MethodInfo RandFloatMethod = AccessTools.Method(
            AccessTools.TypeByName("ProjectTower.Rand"),
            "GetRandomFloat",
            new[] { typeof(float), typeof(float) }
        );
        private static readonly MethodInfo RandChanceMethod = AccessTools.Method(
            AccessTools.TypeByName("ProjectTower.Rand"),
            "CoinToss",
            new[] { typeof(float) }
        );
        private static readonly Type GameModeMgrType = AccessTools.TypeByName(
            "ProjectTower.config.GameModeMgr"
        );
        private static readonly MethodInfo IsGameEnhancedMethod =
            GameModeMgrType == null
                ? null
                : AccessTools.Method(GameModeMgrType, "IsGameEnhanced");

        private static readonly MethodInfo SetBuffMethod = AccessTools.Method(
            typeof(CharBuffs),
            "SetBuff",
            new[] { typeof(int), typeof(float), typeof(float) }
        );
        private static readonly MethodInfo CleanseDebuffMethod = AccessTools.Method(
            typeof(CharBuffs),
            "CleanseDebuff",
            new[] { typeof(int) }
        );
        private static readonly MethodInfo CleanseMethod = AccessTools.Method(
            typeof(CharBuffs),
            "Cleanse",
            new[] { typeof(bool) }
        );
        private static readonly MethodInfo AddSaltMethod = AccessTools.Method(
            typeof(Player),
            "AddSalt",
            new[] { typeof(int), typeof(float) }
        );
        private static readonly MethodInfo AddMagBalanceMethod = AccessTools.Method(
            typeof(CharBuffs),
            "AddMagBalance",
            new[] { typeof(float), typeof(bool) }
        );
        private static readonly MethodInfo InvLootGetValueMethod = AccessTools.Method(
            typeof(InvLoot),
            "GetValue",
            new[] { typeof(int), typeof(Player) }
        );
        private static readonly MethodInfo HasSwordShieldMethod = AccessTools.Method(
            typeof(CharEquipment),
            "HasSwordShieldLoadout",
            new Type[0]
        );
        private static readonly MethodInfo CharUpdateDamageMethod = AccessTools.Method(
            typeof(CharUpdate),
            "Damage",
            new[] { typeof(Vector2), typeof(float), typeof(int) }
        );
        private static readonly MethodInfo FallingDeathMethod = AccessTools.Method(
            typeof(Character),
            "FallingDeath",
            new Type[0]
        );
        private static readonly Func<InvLoot, int, Player, float> InvLootGetValueFunc =
            MakeDelegate<Func<InvLoot, int, Player, float>>(InvLootGetValueMethod);
        private static readonly Func<CharEquipment, bool> HasSwordShieldFunc =
            MakeDelegate<Func<CharEquipment, bool>>(HasSwordShieldMethod);
        private static readonly Action<CharUpdate, Vector2, float, int> CharUpdateDamageFunc =
            MakeDelegate<Action<CharUpdate, Vector2, float, int>>(CharUpdateDamageMethod);
        private static readonly Func<Character, bool> FallingDeathFunc =
            MakeDelegate<Func<Character, bool>>(FallingDeathMethod);

        private static readonly Func<Player> MainPlayerFunc = MakeDelegate<Func<Player>>(MainPlayerMethod);
        private static readonly Func<bool> IsEnhancedFunc = MakeDelegate<Func<bool>>(IsGameEnhancedMethod);
        private static readonly Func<CharStats, InvLoot, float> WeightPercFunc =
            MakeDelegate<Func<CharStats, InvLoot, float>>(WeightPercMethod);
        private static readonly Func<PlayerStats, float> GetHPFunc =
            MakeDelegate<Func<PlayerStats, float>>(GetHPMethod);
        private static readonly Func<PlayerStats, float> GetSPFunc =
            MakeDelegate<Func<PlayerStats, float>>(GetSPMethod);
        private static readonly Func<PlayerStats, float> GetMPFunc =
            MakeDelegate<Func<PlayerStats, float>>(GetMPMethod);
        private static readonly Func<float, float, float> RandFloatFunc =
            MakeDelegate<Func<float, float, float>>(RandFloatMethod);
        private static readonly Func<float, bool> RandChanceFunc =
            MakeDelegate<Func<float, bool>>(RandChanceMethod);
        private static readonly Action<CharBuffs, int, float, float> SetBuffFunc =
            MakeDelegate<Action<CharBuffs, int, float, float>>(SetBuffMethod);
        private static readonly Action<CharBuffs, int> CleanseDebuffFunc =
            MakeDelegate<Action<CharBuffs, int>>(CleanseDebuffMethod);
        private static readonly Action<CharBuffs, bool> CleanseFunc =
            MakeDelegate<Action<CharBuffs, bool>>(CleanseMethod);
        private static readonly Action<Player, int, float> AddSaltFunc =
            MakeDelegate<Action<Player, int, float>>(AddSaltMethod);
        private static readonly Action<CharBuffs, float, bool> AddMagBalanceFunc =
            MakeDelegate<Action<CharBuffs, float, bool>>(AddMagBalanceMethod);

        public static readonly AccessTools.FieldRef<PlayerStats, Player> PlayerStatsPlayer =
            AccessTools.FieldRefAccess<PlayerStats, Player>("p");
        public static readonly AccessTools.FieldRef<CharStats, Character> CharStatsCharacter =
            AccessTools.FieldRefAccess<CharStats, Character>("c");
        public static readonly AccessTools.FieldRef<CharUpdate, Character> CharUpdateCharacter =
            AccessTools.FieldRefAccess<CharUpdate, Character>("c");
        public static readonly AccessTools.FieldRef<CharStatsAttackVals, Character> AttackValsCharacter =
            AccessTools.FieldRefAccess<CharStatsAttackVals, Character>("c");
        public static readonly AccessTools.FieldRef<CharUpdateDeath, Character> DeathCharacter =
            AccessTools.FieldRefAccess<CharUpdateDeath, Character>("c");
        public static readonly AccessTools.FieldRef<CharMovement, Character> MovementCharacter =
            AccessTools.FieldRefAccess<CharMovement, Character>("c");
        public static readonly AccessTools.FieldRef<CharAnim, Character> AnimCharacter =
            AccessTools.FieldRefAccess<CharAnim, Character>("c");
        public static readonly AccessTools.FieldRef<CharBuffs, Character> CharBuffsCharacter =
            AccessTools.FieldRefAccess<CharBuffs, Character>("c");

        private static T MakeDelegate<T>(MethodInfo method) where T : class
        {
            if (method == null) return null;
            try
            {
                return Delegate.CreateDelegate(typeof(T), method) as T;
            }
            catch
            {
                return null;
            }
        }

        public static Player MainPlayer()
        {
            if (MainPlayerFunc != null)
            {
                try { return MainPlayerFunc(); }
                catch { }
            }
            if (MainPlayerMethod == null) return null;
            try { return MainPlayerMethod.Invoke(null, null) as Player; }
            catch { return null; }
        }

        public static Character PlayerCharacter(Player p)
        {
            if (p == null || p.charIdx < 0) return null;
            var characters = CharMgr.character;
            if (characters == null || p.charIdx >= characters.Length) return null;
            return characters[p.charIdx];
        }

        public static bool IsEnhanced()
        {
            if (IsEnhancedFunc != null)
            {
                try { return IsEnhancedFunc(); }
                catch { }
            }
            if (IsGameEnhancedMethod != null)
            {
                try { return (bool)IsGameEnhancedMethod.Invoke(null, null); }
                catch { }
            }
            var main = MainPlayer();
            return main != null && main.isEnhanced;
        }

        public static float GetWeightPerc(Character c, InvLoot loot)
        {
            if (c == null || c.stats == null) return 0f;
            if (WeightPercFunc != null)
            {
                try { return WeightPercFunc(c.stats, loot); }
                catch { }
            }
            if (WeightPercMethod == null) return 0f;
            try { return Convert.ToSingle(WeightPercMethod.Invoke(c.stats, new object[] { loot })); }
            catch { return 1f; }
        }

        public static Character MainCharacter()
        {
            return PlayerCharacter(MainPlayer());
        }

        public static float GetHP(PlayerStats stats)
        {
            if (stats == null) return 100f;
            if (GetHPFunc != null)
            {
                try { return GetHPFunc(stats); }
                catch { }
            }
            if (GetHPMethod == null) return 100f;
            try { return Convert.ToSingle(GetHPMethod.Invoke(stats, null)); }
            catch { return 100f; }
        }

        public static float GetSP(PlayerStats stats)
        {
            if (stats == null) return 30f;
            if (GetSPFunc != null)
            {
                try { return GetSPFunc(stats); }
                catch { }
            }
            if (GetSPMethod == null) return 30f;
            try { return Convert.ToSingle(GetSPMethod.Invoke(stats, null)); }
            catch { return 30f; }
        }

        public static float GetMP(PlayerStats stats)
        {
            if (stats == null) return 0f;
            if (GetMPFunc != null)
            {
                try { return GetMPFunc(stats); }
                catch { }
            }
            if (GetMPMethod == null) return 0f;
            try { return Convert.ToSingle(GetMPMethod.Invoke(stats, null)); }
            catch { return 0f; }
        }

        public static int MaxLevel()
        {
            float value = RulesLibrary.CharacterSheet.Number("charStats", "maxLevel", 549f);
            int level = (int)Math.Round(value);
            if (level < 1) level = 1;
            if (level > 10000) level = 10000;
            return level;
        }

        public static float PoiseDivisor()
        {
            return RulesLibrary.Globals.Number("defenseRules", "ArmorPoiseDivisor", 40f);
        }

        public static bool AllowTwoHandStrength(bool twoHanded)
        {
            return twoHanded
                && !RulesLibrary.CharacterSheet.Bool("items", "DisableTwohandStrengthBoost", false);
        }

        public static float RandFloat(float min, float max)
        {
            if (RandFloatFunc != null)
            {
                try { return RandFloatFunc(min, max); }
                catch { }
            }
            if (RandFloatMethod == null) return (min + max) * 0.5f;
            try { return Convert.ToSingle(RandFloatMethod.Invoke(null, new object[] { min, max })); }
            catch { return (min + max) * 0.5f; }
        }

        public static bool RandChance(float chance)
        {
            if (chance <= 0f) return false;
            if (chance >= 1f) return true;
            if (RandChanceFunc != null)
            {
                try { return RandChanceFunc(chance); }
                catch { }
            }
            if (RandChanceMethod == null) return false;
            try { return (bool)RandChanceMethod.Invoke(null, new object[] { chance }); }
            catch { return false; }
        }

        public static void SetBuff(Character c, int stat, float value, float buildAdd)
        {
            if (c == null || c.buffs == null) return;
            if (SetBuffFunc != null)
            {
                try { SetBuffFunc(c.buffs, stat, value, buildAdd); return; }
                catch { }
            }
            if (SetBuffMethod == null) return;
            try { SetBuffMethod.Invoke(c.buffs, new object[] { stat, value, buildAdd }); }
            catch { }
        }

        public static void CleanseDebuff(Character c, int debuff)
        {
            if (c == null || c.buffs == null) return;
            if (CleanseDebuffFunc != null)
            {
                try { CleanseDebuffFunc(c.buffs, debuff); return; }
                catch { }
            }
            if (CleanseDebuffMethod == null) return;
            try { CleanseDebuffMethod.Invoke(c.buffs, new object[] { debuff }); }
            catch { }
        }

        public static void Cleanse(Character c, bool sanctuary)
        {
            if (c == null || c.buffs == null) return;
            if (CleanseFunc != null)
            {
                try { CleanseFunc(c.buffs, sanctuary); return; }
                catch { }
            }
            if (CleanseMethod == null) return;
            try { CleanseMethod.Invoke(c.buffs, new object[] { sanctuary }); }
            catch { }
        }

        public static void AddSalt(Player p, int amount)
        {
            if (p == null || amount == 0) return;
            if (AddSaltFunc != null)
            {
                try { AddSaltFunc(p, amount, 1f); return; }
                catch { }
            }
            if (AddSaltMethod != null)
            {
                try { AddSaltMethod.Invoke(p, new object[] { amount, 1f }); return; }
                catch { }
            }
            p.salt += amount;
        }

        public static void AddMagBalance(Character c, float value)
        {
            if (c == null || c.buffs == null || value == 0f) return;
            if (AddMagBalanceFunc != null)
            {
                try { AddMagBalanceFunc(c.buffs, value, false); return; }
                catch { }
            }
            if (AddMagBalanceMethod != null)
            {
                try { AddMagBalanceMethod.Invoke(c.buffs, new object[] { value, false }); return; }
                catch { }
            }
            c.buffs.magBalance += value;
            if (c.buffs.magBalance > 10f) c.buffs.magBalance = 10f;
            if (c.buffs.magBalance < -10f) c.buffs.magBalance = -10f;
        }

        public static float GetLootValue(InvLoot loot, int value, Player player)
        {
            if (loot == null) return 0f;
            if (InvLootGetValueFunc != null)
            {
                try { return InvLootGetValueFunc(loot, value, player); }
                catch { }
            }
            if (InvLootGetValueMethod == null) return 0f;
            try { return Convert.ToSingle(InvLootGetValueMethod.Invoke(loot, new object[] { value, player })); }
            catch { return 0f; }
        }

        public static bool HasSwordShieldLoadout(CharEquipment equipment)
        {
            if (equipment == null) return false;
            if (HasSwordShieldFunc != null)
            {
                try { return HasSwordShieldFunc(equipment); }
                catch { }
            }
            if (HasSwordShieldMethod == null) return false;
            try { return (bool)HasSwordShieldMethod.Invoke(equipment, null); }
            catch { return false; }
        }

        public static void DealDamage(CharUpdate update, Vector2 location, float damage, int attackType)
        {
            if (update == null) return;
            if (CharUpdateDamageFunc != null)
            {
                try { CharUpdateDamageFunc(update, location, damage, attackType); return; }
                catch { }
            }
            if (CharUpdateDamageMethod == null) return;
            try { CharUpdateDamageMethod.Invoke(update, new object[] { location, damage, attackType }); }
            catch { }
        }

        public static bool FallingDeath(Character c)
        {
            if (c == null) return false;
            if (FallingDeathFunc != null)
            {
                try { return FallingDeathFunc(c); }
                catch { }
            }
            if (FallingDeathMethod == null) return false;
            try { return (bool)FallingDeathMethod.Invoke(c, null); }
            catch { return false; }
        }
    }
}
