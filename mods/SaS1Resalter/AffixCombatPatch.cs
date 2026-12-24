using System;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using System.Runtime.CompilerServices;
using HarmonyLib;
using Microsoft.Xna.Framework;
using MonsterEdit.monsters;
using ProjectTower.character;
using ProjectTower.character.trigs.activators;
using ProjectTower.character.update;
using ProjectTower.hit;
using ProjectTower.particles;
using ProjectTower.player;
using xCharEdit.Character;

namespace SaS1Resalter
{
    /// <summary>Counts how many times one projectile has already hit a target.</summary>
    internal static class PierceTracker
    {
        private sealed class Counter
        {
            public int Passes;
        }

        private static readonly ConditionalWeakTable<Particle, Counter> Counts =
            new ConditionalWeakTable<Particle, Counter>();

        /// <summary>Returns the pierce pass index for this hit, zero for the first target.</summary>
        public static int Record(Particle p)
        {
            if (p == null) return 0;
            var counter = Counts.GetOrCreateValue(p);
            int pass = counter.Passes;
            counter.Passes++;
            return pass;
        }

        /// <summary>Particle objects are pooled, so a new projectile starts from zero.</summary>
        public static void Reset(Particle p)
        {
            if (p != null) Counts.Remove(p);
        }
    }

    /// <summary>Active potion and enchant buffs tracked with their duration.</summary>
    internal static class PotionBuffState
    {
        private sealed class Entry
        {
            public string Eid;
            public double Value;
            public string Property;
            public DateTime ExpiryUtc;
        }

        private static readonly object Gate = new object();
        private static readonly Dictionary<int, List<Entry>> Entries = new Dictionary<int, List<Entry>>();
        private static readonly Dictionary<int, float> FountainTimers = new Dictionary<int, float>();

        public static void Register(Character c, string itemName)
        {
            if (c == null || string.IsNullOrEmpty(itemName)) return;
            var rows = AffixLibrary.ItemRows(itemName);
            if (rows.Count == 0) return;
            var context = AffixLibrary.ContextFor(c);
            var added = new List<Entry>();
            foreach (var row in rows)
            {
                if (row == null) continue;
                string eid = (row.Eid ?? "").Trim().ToUpperInvariant();
                if (
                    !eid.StartsWith("POTION_BUFF_", StringComparison.Ordinal)
                    && !eid.StartsWith("POTION_ENCHANT_", StringComparison.Ordinal)
                )
                    continue;
                double value = AffixRules.EvaluateValue(row.Value, context, null);
                if (value == 0.0) continue;
                double duration = 0.0;
                if (!string.IsNullOrWhiteSpace(row.Duration))
                    duration = AffixRules.EvaluateValue(row.Duration, context, null);
                if (duration <= 0.0) duration = 30.0;
                string property =
                    !string.IsNullOrWhiteSpace(row.Property) && row.Property != "0"
                        ? row.Property
                        : null;
                added.Add(
                    new Entry
                    {
                        Eid = eid,
                        Value = value,
                        Property = property,
                        ExpiryUtc = DateTime.UtcNow.AddSeconds(duration),
                    }
                );
            }
            if (added.Count == 0) return;
            lock (Gate)
            {
                List<Entry> list;
                if (!Entries.TryGetValue(c.ID, out list))
                {
                    list = new List<Entry>();
                    Entries[c.ID] = list;
                }
                foreach (var entry in added)
                {
                    list.RemoveAll(
                        e =>
                            e.Eid == entry.Eid
                            && string.Equals(e.Property ?? "", entry.Property ?? "", StringComparison.Ordinal)
                    );
                    list.Add(entry);
                }
            }
        }

        public static bool HasActive(Character c)
        {
            if (c == null) return false;
            lock (Gate)
            {
                List<Entry> list;
                if (!Entries.TryGetValue(c.ID, out list)) return false;
                Prune(c.ID, list, DateTime.UtcNow);
                return Entries.ContainsKey(c.ID);
            }
        }

        public static Dictionary<string, double> ActiveTotals(Character c)
        {
            var totals = new Dictionary<string, double>(StringComparer.Ordinal);
            if (c == null) return totals;
            lock (Gate)
            {
                List<Entry> list;
                if (!Entries.TryGetValue(c.ID, out list)) return totals;
                DateTime now = DateTime.UtcNow;
                Prune(c.ID, list, now);
                foreach (var entry in list)
                {
                    if (entry.ExpiryUtc <= now) continue;
                    double current;
                    totals.TryGetValue(entry.Eid, out current);
                    totals[entry.Eid] = current + entry.Value;
                }
            }
            return totals;
        }

        public static string ActiveProperty(Character c, string eid)
        {
            if (c == null || string.IsNullOrEmpty(eid)) return null;
            string key = eid.Trim().ToUpperInvariant();
            lock (Gate)
            {
                List<Entry> list;
                if (!Entries.TryGetValue(c.ID, out list)) return null;
                DateTime now = DateTime.UtcNow;
                Prune(c.ID, list, now);
                Entry found = null;
                foreach (var entry in list)
                {
                    if (entry.ExpiryUtc <= now) continue;
                    if (entry.Eid == key && !string.IsNullOrEmpty(entry.Property)) found = entry;
                }
                return found != null ? found.Property : null;
            }
        }

        public static bool TickInterval(
            Character c,
            string eid,
            float interval,
            float frameTime
        )
        {
            if (c == null || frameTime <= 0f) return false;
            if (string.IsNullOrEmpty(ActiveProperty(c, eid))) return false;
            lock (Gate)
            {
                float remaining;
                if (!FountainTimers.TryGetValue(c.ID, out remaining)) remaining = 0f;
                remaining -= frameTime;
                if (remaining > 0f)
                {
                    FountainTimers[c.ID] = remaining;
                    return false;
                }
                FountainTimers[c.ID] = Math.Max(0.05f, interval);
                return true;
            }
        }

        public static void Clear(Character c)
        {
            if (c == null) return;
            lock (Gate)
            {
                Entries.Remove(c.ID);
                FountainTimers.Remove(c.ID);
            }
        }

        private static void Prune(int id, List<Entry> list, DateTime now)
        {
            list.RemoveAll(e => e.ExpiryUtc <= now);
            if (list.Count == 0) Entries.Remove(id);
        }
    }

    internal static class AffixCombatHelpers
    {
        public static bool IsMeleeAnim(CharAnim anim)
        {
            return anim != null && anim.IsAttackingMeleeAnim();
        }

        public static bool IsThrowAnim(string name)
        {
            return name == "throw"
                || name == "fthrow"
                || name == "dthrow"
                || name == "dfthrow";
        }

        public static bool IsRollAnim(string name)
        {
            return name == "roll"
                || name == "lroll"
                || name == "mroll"
                || name == "froll"
                || name == "dodge";
        }

        public static bool IsStaggerAnim(string name)
        {
            return name == "hit"
                || name == "fhit"
                || name == "chesthit"
                || name == "stagger";
        }

        public static float ScaleAnimSpeed(Character c, float frameTime, float speed)
        {
            float value = frameTime * speed;
            if (c == null || c.anim == null) return value;
            string anim = c.anim.animName;
            float scale = 1f;
            var sheet = RulesLibrary.CharacterSheet;
            var globals = RulesLibrary.Globals;
            if (c.playerIdx > -1)
            {
                var totals = AffixValues.For(c);
                bool charging =
                    c.script != null
                    && c.script.chargeMode != 0
                    && (
                        (c.script.chargeMode == 1 && c.keys != null && c.keys.keyHoldX)
                        || (c.script.chargeMode == 2 && c.keys != null && c.keys.keyHoldY)
                    );
                if (totals.Count > 0)
                {
                    double v;
                    if (c.anim.IsAttackingMeleeAnim())
                    {
                        v = AffixRules.Get(totals, "MULT_MELEE_ATK_SPEED");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                    else if (c.anim.IsAttackingRangedAnim())
                    {
                        v = AffixRules.Get(totals, "MULT_RANGED_ATK_SPEED");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                    else if (IsThrowAnim(anim))
                    {
                        v = AffixRules.Get(totals, "MULT_THROW_ATK_SPEED");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                    if (c.anim.IsAttackingSpellAnim() || anim == "chant" || anim == "fchant")
                    {
                        v = AffixRules.Get(totals, "MULT_MAGIC_CAST_SPD");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                    if (IsRollAnim(anim))
                    {
                        v = AffixRules.Get(totals, "MULT_ROLL_ANIM_SPEED");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                    if (charging)
                    {
                        v = AffixRules.Get(totals, "MULT_CHARGEUP_ATK_SPD");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                    if (IsStaggerAnim(anim))
                    {
                        v = AffixRules.Get(totals, "MULT_STAGGER_RECOVERY_GETHIT");
                        if (v != 0.0) scale *= Math.Max(0.05f, 1f + (float)v);
                    }
                }
                if (
                    IsStaggerAnim(anim)
                    && !sheet.IsEmpty
                    && sheet.Has("stagger", "Stagger_DurationRatio")
                )
                {
                    float ratio = sheet.Number("stagger", "Stagger_DurationRatio", 1f);
                    if (ratio > 0.01f) scale /= ratio;
                }
            }
            else if (
                IsStaggerAnim(anim)
                && !globals.IsEmpty
                && globals.Has("staggerMonsterRules", "Stagger_EnemyDurationRatio")
            )
            {
                float ratio = globals.Number("staggerMonsterRules", "Stagger_EnemyDurationRatio", 1f);
                if (ratio > 0.01f) scale /= ratio;
            }
            if (scale < 0.05f) scale = 0.05f;
            return value * scale;
        }

        public static int BarrageLimit(int count, Character c, int baseLimit)
        {
            if (c == null || baseLimit <= 0) return baseLimit;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return baseLimit;
            double mult = AffixRules.Get(totals, "MULT_BARRAGE_HITS");
            return AffixFormulas.BarrageLimit(baseLimit, mult);
        }

        public static void StickOrPierceArrow(Particle p)
        {
            if (p == null) return;
            var mode = ProjectileRuntime.Pierce(p);
            if (mode == PierceMode.Pierce) return;
            if (mode == PierceMode.FollowWeapon && OwnerHasAffix(p, "CHANCE_PIERCING_ARROWS")) return;
            p.aux = 2;
            p.frame = 0.5f;
        }

        public static void StickOrPierceDagger(Particle p)
        {
            if (p == null) return;
            var mode = ProjectileRuntime.Pierce(p);
            if (mode == PierceMode.Pierce) return;
            if (mode == PierceMode.FollowWeapon && OwnerHasAffix(p, "CHANCE_PIERCING_DAGGERS")) return;
            p.aux = 2;
            p.frame = 0.5f;
        }

        private static bool OwnerHasAffix(Particle p, string eid)
        {
            if (p.owner < 0 || CharMgr.character == null || p.owner >= CharMgr.character.Length)
                return false;
            var attacker = CharMgr.character[p.owner];
            if (attacker == null || attacker.playerIdx < 0) return false;
            var totals = AffixValues.For(attacker);
            if (totals.Count == 0) return false;
            return AffixRules.Get(totals, eid) > 0.0;
        }
    }

    [HarmonyPatch]
    public static class AffixPhysicalAttackPatch
    {
        [HarmonyPatch(typeof(CharStatsAttackVals), nameof(CharStatsAttackVals.GetAttackVal))]
        [HarmonyPostfix]
        private static void GetAttackValPostfix(
            CharStatsAttackVals __instance,
            Particle particle,
            int type,
            ref float __result
        )
        {
            if (particle == null || __result <= 0f) return;
            var c = RulesAccess.AttackValsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return;
            bool melee = particle.type == 5;
            bool ranged = particle.type == 11 || particle.type == 117 || particle.type == 126;
            bool thrown = particle.type == 61;
            if (!melee && !ranged && !thrown) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            string typeEid;
            string enchantEid;
            switch (type)
            {
                case 0:
                    typeEid = "MULT_BLUNT_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_BLUNT";
                    break;
                case 2:
                    typeEid = "MULT_FIRE_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_FIRE";
                    break;
                case 3:
                    typeEid = "MULT_LIT_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_LIT";
                    break;
                case 5:
                    typeEid = "MULT_POISON_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_POISON";
                    break;
                case 6:
                    typeEid = "MULT_SLASH_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_SLASH";
                    break;
                case 8:
                    typeEid = "MULT_HOLY_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_HOLY";
                    break;
                case 9:
                    typeEid = "MULT_ARCANE_ATK";
                    enchantEid = "POTION_ENCHANT_MULT_ARCANE";
                    break;
                default:
                    typeEid = null;
                    enchantEid = null;
                    break;
            }
            double allType =
                AffixRules.Get(totals, "MULT_ALL_TYPE_ATK")
                + AffixRules.Get(totals, "POTION_ENCHANT_MULT_ATK_DAM");
            double typeBonus =
                (typeEid != null ? AffixRules.Get(totals, typeEid) : 0.0)
                + (enchantEid != null ? AffixRules.Get(totals, enchantEid) : 0.0);
            double amount = AffixFormulas.AttackDamageMultiplier(
                melee,
                ranged,
                thrown,
                allType,
                typeBonus,
                AffixRules.Get(totals, "MULT_MELEE_ATK_DAM"),
                AffixRules.Get(totals, "MULT_RANGED_ATK_DAM"),
                AffixRules.Get(totals, "MULT_THROW_DAM")
            );
            if (Math.Abs(amount - 1.0) > 0.0001)
                __result *= (float)amount;
        }
    }

    [HarmonyPatch]
    public static class AffixAnimSpeedPatch
    {
        [HarmonyPatch(typeof(CharAnim), "Update")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> UpdateTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            var framed = new List<CodeInstruction>(source.Count + 8);
            bool framePatched = false;
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                if (
                    !framePatched
                    && instruction.opcode == OpCodes.Ldfld
                    && instruction.operand is FieldInfo
                    && ((FieldInfo)instruction.operand).Name == "frame"
                    && i + 5 < source.Count
                    && source[i + 1].opcode == OpCodes.Ldarg_1
                    && RulesIl.IsLocalLoad(source[i + 2])
                    && source[i + 3].opcode == OpCodes.Mul
                    && source[i + 4].opcode == OpCodes.Add
                    && source[i + 5].opcode == OpCodes.Stfld
                    && ((FieldInfo)source[i + 5].operand).Name == "frame"
                )
                {
                    framed.Add(instruction);
                    framed.Add(new CodeInstruction(OpCodes.Ldarg_0));
                    framed.Add(
                        new CodeInstruction(
                            OpCodes.Ldfld,
                            AccessTools.Field(typeof(CharAnim), "c")
                        )
                    );
                    framed.Add(source[i + 1]);
                    framed.Add(source[i + 2]);
                    framed.Add(
                        RulesIl.CloneWith(
                            source[i + 3],
                            OpCodes.Call,
                            AccessTools.Method(
                                typeof(AffixCombatHelpers),
                                nameof(AffixCombatHelpers.ScaleAnimSpeed)
                            )
                        )
                    );
                    framed.Add(source[i + 4]);
                    framed.Add(source[i + 5]);
                    i += 5;
                    framePatched = true;
                    continue;
                }
                framed.Add(instruction);
            }
            if (!framePatched)
                Plugin.Instance?.Log.LogWarning(
                    "[Affix] CharAnim.Update: frame advance pattern not found."
                );

            var result = new List<CodeInstruction>(framed.Count + 16);
            for (int i = 0; i < framed.Count; i++)
            {
                var instruction = framed[i];
                if (
                    instruction.opcode == OpCodes.Ldfld
                    && instruction.operand is FieldInfo
                    && ((FieldInfo)instruction.operand).Name == "magicAutoCount"
                    && i + 2 < framed.Count
                    && RulesIl.IsIntConstant(framed[i + 1], out int baseLimit)
                    && (baseLimit == 11 || baseLimit == 15)
                )
                {
                    result.Add(instruction);
                    result.Add(new CodeInstruction(OpCodes.Dup));
                    result.Add(
                        RulesIl.CloneWith(framed[i + 1], OpCodes.Ldarg_0, null)
                    );
                    result.Add(
                        new CodeInstruction(
                            OpCodes.Ldfld,
                            AccessTools.Field(typeof(CharAnim), "c")
                        )
                    );
                    result.Add(
                        new CodeInstruction(OpCodes.Ldc_I4, baseLimit)
                    );
                    result.Add(
                        new CodeInstruction(
                            OpCodes.Call,
                            AccessTools.Method(
                                typeof(AffixCombatHelpers),
                                nameof(AffixCombatHelpers.BarrageLimit)
                            )
                        )
                    );
                    i++;
                    continue;
                }
                result.Add(instruction);
            }
            return result;
        }

        [HarmonyPatch(
            typeof(CharAnim),
            nameof(CharAnim.SetAnimation),
            new[] { typeof(string), typeof(bool), typeof(bool), typeof(bool) }
        )]
        [HarmonyPrefix]
        private static void SetAnimationPrefix(CharAnim __instance, string newAnim, bool overRide)
        {
            if (__instance == null || string.IsNullOrEmpty(newAnim)) return;
            if (newAnim != "attack" && newAnim != "strong" && newAnim != "fatk") return;
            if (__instance.animName == newAnim && !overRide) return;
            var c = RulesAccess.AnimCharacter(__instance);
            if (c == null || c.playerIdx < 0 || c.equipment == null) return;
            if (!c.equipment.active || !RulesAccess.HasSwordShieldLoadout(c.equipment)) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            double slide = AffixRules.Get(totals, "MULT_ATK_SLIDE");
            if (slide == 0.0) return;
            float direction = c.face == 1 ? 1f : -1f;
            c.traj.X += direction * 300f * (float)slide;
        }
    }

    [HarmonyPatch]
    public static class AffixReachPatch
    {
        [HarmonyTargetMethod]
        private static MethodBase TargetMethod()
        {
            var type = AccessTools.TypeByName("ProjectTower.character.trigs.activators.CharTrigHit");
            return type == null ? null : AccessTools.Method(type, "TryTrigs");
        }

        [HarmonyPrefix]
        private static void TryTrigsPrefix(ref Vector2 location, Character c)
        {
            if (c == null || c.playerIdx < 0) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            double reach = AffixRules.Get(totals, "ADD_MELEE_ATK_REACH");
            double chargeReach = AffixRules.Get(totals, "ADD_CHARGEUP_ATK_REACH");
            if (chargeReach != 0.0)
            {
                float charge = 0f;
                if (c.script != null) charge = c.script.chargeVal;
                if (charge > 1f) charge = 1f;
                if (charge > 0f) reach += chargeReach * charge;
            }
            if (reach == 0.0) return;
            float direction = c.face == 1 ? 1f : -1f;
            location.X += direction * (float)reach;
        }
    }

    internal static class ProjectilePierceTranspiler
    {
        public static IEnumerable<CodeInstruction> ReplaceStickSequence(
            IEnumerable<CodeInstruction> instructions,
            string helperName
        )
        {
            var source = new List<CodeInstruction>(instructions);
            var result = new List<CodeInstruction>(source.Count);
            int checkHitIndex = -1;
            var checkHitType = AccessTools.TypeByName("ProjectTower.hit.HitManager");
            for (int i = 0; i < source.Count; i++)
            {
                var method = source[i].operand as MethodInfo;
                if (
                    method != null
                    && method.DeclaringType == checkHitType
                    && method.Name == "CheckHit"
                )
                {
                    checkHitIndex = i;
                    break;
                }
            }
            if (checkHitIndex < 0)
            {
                Plugin.Instance?.Log.LogWarning(
                    "[Affix] " + helperName + ": CheckHit call not found."
                );
                return source;
            }
            bool replaced = false;
            for (int i = 0; i < source.Count; i++)
            {
                if (
                    !replaced
                    && i > checkHitIndex
                    && i + 5 < source.Count
                    && source[i].opcode == OpCodes.Ldarg_1
                    && RulesIl.IsIntConstant(source[i + 1], out int value)
                    && value == 2
                    && source[i + 2].opcode == OpCodes.Stfld
                    && source[i + 2].operand is FieldInfo
                    && ((FieldInfo)source[i + 2].operand).Name == "aux"
                )
                {
                    result.Add(new CodeInstruction(OpCodes.Ldarg_1));
                    result.Add(
                        new CodeInstruction(
                            OpCodes.Call,
                            AccessTools.Method(typeof(AffixCombatHelpers), helperName)
                        )
                    );
                    i += 5;
                    replaced = true;
                    continue;
                }
                result.Add(source[i]);
            }
            if (!replaced)
                Plugin.Instance?.Log.LogWarning(
                    "[Affix] " + helperName + ": projectile stick sequence not found."
                );
            return result;
        }
    }

    [HarmonyPatch]
    public static class AffixBoltPiercePatch
    {
        [HarmonyTargetMethod]
        private static MethodBase TargetMethod()
        {
            var type = AccessTools.TypeByName("ProjectTower.particles.particles.proj.Bolt");
            return type == null ? null : AccessTools.Method(type, "CheckAmmoPierce");
        }

        [HarmonyPostfix]
        private static void CheckAmmoPiercePostfix(Particle p, ref bool __result)
        {
            var mode = ProjectileRuntime.Pierce(p);
            if (mode == PierceMode.Never)
            {
                __result = false;
                return;
            }
            if (__result || p == null || p.owner < 0) return;
            if (CharMgr.character == null || p.owner >= CharMgr.character.Length) return;
            var attacker = CharMgr.character[p.owner];
            if (attacker == null || attacker.playerIdx < 0) return;
            var totals = AffixValues.For(attacker);
            if (totals.Count == 0) return;
            if (
                (p.type == 11 || p.type == 117 || p.type == 126)
                && AffixRules.Get(totals, "CHANCE_PIERCING_ARROWS") > 0.0
            )
                __result = true;
            else if (p.type == 61 && AffixRules.Get(totals, "CHANCE_PIERCING_DAGGERS") > 0.0)
                __result = true;
        }
    }

    [HarmonyPatch]
    public static class AffixArrowPiercePatch
    {
        [HarmonyTargetMethod]
        private static MethodBase TargetMethod()
        {
            var type = AccessTools.TypeByName("ProjectTower.particles.particles.proj.Arrow");
            return type == null ? null : AccessTools.Method(type, "Update");
        }

        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return ProjectilePierceTranspiler.ReplaceStickSequence(
                instructions,
                nameof(AffixCombatHelpers.StickOrPierceArrow)
            );
        }
    }

    [HarmonyPatch]
    public static class AffixDaggerPiercePatch
    {
        [HarmonyTargetMethod]
        private static MethodBase TargetMethod()
        {
            var type = AccessTools.TypeByName("ProjectTower.particles.particles.proj.Dagger");
            return type == null ? null : AccessTools.Method(type, "Update");
        }

        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            return ProjectilePierceTranspiler.ReplaceStickSequence(
                instructions,
                nameof(AffixCombatHelpers.StickOrPierceDagger)
            );
        }
    }

    [HarmonyPatch]
    public static class AffixBarragePatch
    {
        [HarmonyPatch(typeof(CharTrigSpells), nameof(CharTrigSpells.TryTrigs))]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> TryTrigsTranspiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var source = new List<CodeInstruction>(instructions);
            var result = new List<CodeInstruction>(source.Count);
            int replaced = 0;
            for (int i = 0; i < source.Count; i++)
            {
                var instruction = source[i];
                if (
                    instruction.opcode == OpCodes.Ldfld
                    && instruction.operand is FieldInfo
                    && ((FieldInfo)instruction.operand).Name == "magicAutoCount"
                    && i + 2 < source.Count
                    && RulesIl.IsIntConstant(source[i + 1], out int baseLimit)
                    && (baseLimit == 11 || baseLimit == 15)
                )
                {
                    result.Add(instruction);
                    result.Add(new CodeInstruction(OpCodes.Dup));
                    result.Add(
                        RulesIl.CloneWith(source[i + 1], OpCodes.Ldarg_S, (byte)6)
                    );
                    result.Add(new CodeInstruction(OpCodes.Ldc_I4, baseLimit));
                    result.Add(
                        new CodeInstruction(
                            OpCodes.Call,
                            AccessTools.Method(
                                typeof(AffixCombatHelpers),
                                nameof(AffixCombatHelpers.BarrageLimit)
                            )
                        )
                    );
                    i++;
                    replaced++;
                    continue;
                }
                result.Add(instruction);
            }
            if (replaced == 0)
                Plugin.Instance?.Log.LogWarning(
                    "[Affix] CharTrigSpells.TryTrigs: barrage limits not found."
                );
            return result;
        }
    }

    [HarmonyPatch]
    public static class AffixBalancePatch
    {
        [HarmonyPatch(typeof(CharBuffs), "AddMagBalance")]
        [HarmonyPrefix]
        private static bool AddMagBalancePrefix(CharBuffs __instance, ref float val)
        {
            var c = RulesAccess.CharBuffsCharacter(__instance);
            if (c == null || c.playerIdx < 0) return true;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return true;
            if (AffixRules.Get(totals, "OFF_ELEM_BAL") > 0.0)
            {
                __instance.magBalance = 0f;
                return false;
            }
            double mult = AffixRules.Get(totals, "MULT_ELEM_BAL");
            if (mult != 0.0) val *= (float)(1.0 + mult);
            return true;
        }
    }

    [HarmonyPatch]
    public static class AffixGorePatch
    {
        [HarmonyPatch(typeof(HitGore), nameof(HitGore.MakeBloodSplash))]
        [HarmonyPostfix]
        private static void MakeBloodSplashPostfix(Character c, Particle p)
        {
            if (c == null || p == null || p.owner < 0) return;
            if (CharMgr.character == null || p.owner >= CharMgr.character.Length) return;
            var attacker = CharMgr.character[p.owner];
            if (attacker == null || attacker.playerIdx < 0) return;
            var totals = AffixValues.For(attacker);
            if (totals.Count == 0) return;
            int gore = (int)Math.Round(AffixRules.Get(totals, "ADD_MORE_GORE"));
            if (gore <= 0) return;
            int count = Math.Min(24, 4 + gore * 2);
            for (int i = 0; i < count; i++)
            {
                float angle = (float)(i * 0.9);
                Vector2 traj = new Vector2(
                    (float)Math.Cos(angle) * 220f,
                    (float)Math.Sin(angle) * 180f - 80f
                );
                ParticleManager.AddNormalParticle(
                    3,
                    p.loc + new Vector2((float)Math.Cos(angle) * 14f, (float)Math.Sin(angle) * 10f),
                    traj,
                    0.6f,
                    0f,
                    0,
                    p.owner
                );
            }
        }
    }
}
