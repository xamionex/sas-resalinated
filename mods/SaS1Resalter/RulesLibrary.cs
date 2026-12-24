using System;
using System.Collections.Generic;
using System.Globalization;

namespace SaS1Resalter
{
    /// <summary>One affix row from an item extension, skill extension or character sheet.</summary>
    internal sealed class AffixRow
    {
        public string Eid = "NONE";
        public string Value = "0";
        public string Duration = "0";
        public string Property = "0";
    }

    /// <summary>
    /// Read-only view over a Desalinated group sidecar (charactersheet or globals). Every getter
    /// returns the caller supplied vanilla default when the field is absent or null, so a missing
    /// sidecar leaves the game on its vanilla behavior.
    /// </summary>
    internal sealed class RuleGroups
    {
        private readonly Dictionary<string, object> _groups;

        public RuleGroups(Dictionary<string, object> groups)
        {
            _groups = groups ?? new Dictionary<string, object>();
        }

        public bool IsEmpty
        {
            get { return _groups.Count == 0; }
        }

        public Dictionary<string, object> Group(string group)
        {
            return MiniJson.AsObject(MiniJson.Field(_groups, group));
        }

        public bool Has(string group, string field)
        {
            var obj = Group(group);
            if (obj == null) return false;
            object value;
            return obj.TryGetValue(field, out value) && value != null;
        }

        public float Number(string group, string field, float fallback)
        {
            var obj = Group(group);
            if (obj == null) return fallback;
            object value;
            if (!obj.TryGetValue(field, out value) || value == null) return fallback;
            if (!(value is double)) return fallback;
            double number = (double)value;
            if (double.IsNaN(number) || double.IsInfinity(number)) return fallback;
            return (float)number;
        }

        public int Integer(string group, string field, int fallback)
        {
            return (int)Math.Round(Number(group, field, fallback));
        }

        public bool Bool(string group, string field, bool fallback)
        {
            var obj = Group(group);
            if (obj == null) return fallback;
            object value;
            if (!obj.TryGetValue(field, out value) || value == null) return fallback;
            if (value is bool) return (bool)value;
            if (value is double) return (double)value != 0.0;
            return fallback;
        }

        public string Text(string group, string field, string fallback)
        {
            var obj = Group(group);
            if (obj == null) return fallback;
            object value;
            if (!obj.TryGetValue(field, out value) || value == null) return fallback;
            return value as string ?? fallback;
        }

        public bool Point(string group, string field, float fallbackX, float fallbackY, out float x, out float y)
        {
            x = fallbackX;
            y = fallbackY;
            var obj = Group(group);
            if (obj == null) return false;
            var point = MiniJson.AsObject(MiniJson.Field(obj, field));
            if (point == null) return false;
            x = (float)MiniJson.Num(MiniJson.Field(point, "X"), fallbackX);
            y = (float)MiniJson.Num(MiniJson.Field(point, "Y"), fallbackY);
            return true;
        }

        public string Formula(string name)
        {
            return Text("formulas", name, null);
        }

        public double EvaluateFormula(string name, IDictionary<string, double> context, double fallback)
        {
            var formula = Formula(name);
            if (string.IsNullOrWhiteSpace(formula)) return fallback;
            try
            {
                return ValueExpr.EvaluateText(formula, context);
            }
            catch
            {
                return fallback;
            }
        }

        public List<AffixRow> Affixes(string group)
        {
            var list = new List<AffixRow>();
            var array = MiniJson.AsArray(MiniJson.Field(_groups, group));
            if (array == null) return list;
            foreach (var entry in array)
            {
                var obj = MiniJson.AsObject(entry);
                if (obj == null) continue;
                list.Add(new AffixRow
                {
                    Eid = MiniJson.Str(MiniJson.Field(obj, "eid"), "NONE"),
                    Value = MiniJson.Str(MiniJson.Field(obj, "value"), "0"),
                    Duration = MiniJson.Str(MiniJson.Field(obj, "duration"), "0"),
                    Property = MiniJson.Str(MiniJson.Field(obj, "property"), "0"),
                });
            }
            return list;
        }

        public bool HasNonNoneAffix(string group)
        {
            var array = MiniJson.AsArray(MiniJson.Field(_groups, group));
            if (array == null) return false;
            foreach (var entry in array)
            {
                var obj = MiniJson.AsObject(entry);
                if (obj == null) continue;
                var eid = MiniJson.Str(MiniJson.Field(obj, "eid"), "NONE").Trim();
                if (eid.Length > 0 && !string.Equals(eid, "NONE", StringComparison.OrdinalIgnoreCase))
                    return true;
            }
            return false;
        }
    }

    internal sealed class HitRuleRow
    {
        public float DamagePercent;
        public float StaggerAdd;
        public float StaminaCost;
        public float StaminaCostOneHand;
        public float StaminaRegenFreeze;

        public HitRuleRow Clone()
        {
            return new HitRuleRow
            {
                DamagePercent = DamagePercent,
                StaggerAdd = StaggerAdd,
                StaminaCost = StaminaCost,
                StaminaCostOneHand = StaminaCostOneHand,
                StaminaRegenFreeze = StaminaRegenFreeze,
            };
        }
    }

    /// <summary>
    /// Per-trigger hit values keyed by trigger id. The vanilla tables are the Desalinated 3.0
    /// defaults so a missing or invalid sidecar keeps the exact vanilla multipliers.
    /// </summary>
    internal sealed class HitTableRules
    {
        public const int TriggerCount = 256;

        private readonly HitRuleRow[] _vanilla = new HitRuleRow[TriggerCount];
        private readonly HitRuleRow[] _effective = new HitRuleRow[TriggerCount];
        private readonly bool[] _overridden = new bool[TriggerCount];
        private readonly Dictionary<string, int> _nameToId = new Dictionary<string, int>(StringComparer.Ordinal);
        private readonly Dictionary<int, string> _idToName = new Dictionary<int, string>();
        private bool _hasOverrides;

        public static HitTableRules Default
        {
            get { return VanillaInstance; }
        }

        public bool HasOverrides
        {
            get { return _hasOverrides; }
        }

        private static readonly object[][] VanillaRows = new object[][]
        {
            new object[] { "TRIGGER_SLASH_LIGHT", 0, 100.0f, 10.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_SLASH_MED", 1, 100.0f, 10.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_SLASH_HEAVY", 2, 100.0f, 10.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_SLASH_UPPER", 3, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASH_SLAM", 4, 100.0f, 50.0f, 20.0f, 20.0f, 1.0f },
            new object[] { "TRIGGER_SLASH_BLAST", 5, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_GRABBED_ORIG", 7, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_GRABB_JHIT", 8, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_GRABB_JMID", 9, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_GRABB_JFALL", 10, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STEP", 14, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_MEGASMASH", 15, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SWORD_STAB", 17, 100.0f, 25.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_MEGASTAB", 18, 100.0f, 50.0f, 20.0f, 20.0f, 1.0f },
            new object[] { "TRIGGER_SLASH_SWORD", 19, 100.0f, 20.0f, 16.25f, 16.25f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_SWORD", 20, 100.0f, 20.0f, 16.25f, 16.25f, 1.0f },
            new object[] { "TRIGGER_SLASH_DAGGER", 21, 100.0f, 8.0f, 13.0f, 13.0f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_DAGGER", 22, 100.0f, 8.0f, 13.0f, 13.0f, 1.0f },
            new object[] { "TRIGGER_SLASH_HALBERD", 23, 100.0f, 18.0f, 20.8000011f, 20.8000011f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_HALBERD", 24, 100.0f, 18.0f, 20.8000011f, 20.8000011f, 1.0f },
            new object[] { "TRIGGER_SLASH_AXE", 25, 100.0f, 14.0f, 24.375f, 24.375f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_AXE", 26, 100.0f, 14.0f, 24.375f, 24.375f, 1.0f },
            new object[] { "TRIGGER_SLASH_GREATSWORD", 27, 100.0f, 28.0f, 36.4f, 36.4f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_GREATSWORD", 28, 100.0f, 28.0f, 36.4f, 36.4f, 1.0f },
            new object[] { "TRIGGER_SLASH_GREATAXE", 29, 100.0f, 32.0f, 41.6000023f, 41.6000023f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_GREATAXE", 30, 100.0f, 32.0f, 41.6000023f, 41.6000023f, 1.0f },
            new object[] { "TRIGGER_SLASH_GREATHAMMER", 31, 100.0f, 34.0f, 46.8f, 46.8f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_GREATHAMMER", 32, 100.0f, 34.0f, 46.8f, 46.8f, 1.0f },
            new object[] { "TRIGGER_SLASH_MACE", 33, 100.0f, 24.0f, 28.4375f, 28.4375f, 1.0f },
            new object[] { "TRIGGER_SLASHBACK_MACE", 34, 100.0f, 24.0f, 28.4375f, 28.4375f, 1.0f },
            new object[] { "TRIGGER_SPEAR_STAB", 36, 100.0f, 5.0f, 19.5f, 19.5f, 1.0f },
            new object[] { "TRIGGER_KICK", 37, 100.0f, 100.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_WHIP", 39, 100.0f, 5.0f, 16.25f, 16.25f, 1.0f },
            new object[] { "TRIGGER_STRONG_SWORD", 40, 150.0f, 30.0f, 32.5f, 32.5f, 1.5f },
            new object[] { "TRIGGER_STRONGBACK_SWORD", 41, 150.0f, 30.0f, 32.5f, 32.5f, 1.5f },
            new object[] { "TRIGGER_STRONG_DAGGER", 42, 400.0f, 5.0f, 29.2499981f, 29.2499981f, 1.5f },
            new object[] { "TRIGGER_STRONGBACK_DAGGER", 43, 400.0f, 5.0f, 29.2499981f, 29.2499981f, 1.5f },
            new object[] { "TRIGGER_STRONG_HALBERD", 44, 150.0f, 24.0f, 41.6000023f, 41.6000023f, 1.5f },
            new object[] { "TRIGGER_STRONGBACK_HALBERD", 45, 150.0f, 24.0f, 41.6000023f, 41.6000023f, 1.5f },
            new object[] { "TRIGGER_STRONG_AXE", 46, 150.0f, 40.0f, 48.75f, 48.75f, 1.5f },
            new object[] { "TRIGGER_STRONGBACK_AXE", 47, 150.0f, 40.0f, 48.75f, 48.75f, 1.5f },
            new object[] { "TRIGGER_STRONG_GREATSWORD", 48, 150.0f, 30.0f, 62.4f, 62.4f, 2.0f },
            new object[] { "TRIGGER_STRONGBACK_GREATSWORD", 49, 150.0f, 30.0f, 62.4f, 62.4f, 2.0f },
            new object[] { "TRIGGER_STRONG_GREATAXE", 50, 150.0f, 35.0f, 72.8f, 72.8f, 2.0f },
            new object[] { "TRIGGER_STRONGBACK_GREATAXE", 51, 150.0f, 35.0f, 72.8f, 72.8f, 2.0f },
            new object[] { "TRIGGER_STRONG_GREATHAMMER", 52, 150.0f, 40.0f, 83.2000046f, 83.2000046f, 2.0f },
            new object[] { "TRIGGER_STRONGBACK_GREATHAMMER", 53, 150.0f, 40.0f, 83.2000046f, 83.2000046f, 2.0f },
            new object[] { "TRIGGER_STRONG_MACE", 54, 150.0f, 30.0f, 52.8125f, 52.8125f, 1.5f },
            new object[] { "TRIGGER_STRONGBACK_MACE", 55, 150.0f, 30.0f, 52.8125f, 52.8125f, 1.5f },
            new object[] { "TRIGGER_STRONG_SPEAR", 56, 150.0f, 8.0f, 32.5f, 32.5f, 1.5f },
            new object[] { "TRIGGER_STRONG_WHIP", 57, 150.0f, 8.0f, 29.2499981f, 29.2499981f, 1.5f },
            new object[] { "TRIGGER_BACKSLIDE_CRASH", 61, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_BACK_BACKSLIDE_CRASH", 62, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_SWORD", 67, 100.0f, 20.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_DAGGER", 68, 100.0f, 8.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_HALBERD", 69, 100.0f, 18.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_AXE", 70, 100.0f, 14.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_GREATSWORD", 71, 100.0f, 28.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_GREATAXE", 72, 100.0f, 32.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_GREATHAMMER", 73, 100.0f, 34.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_MACE", 74, 100.0f, 24.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_SPEAR", 75, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_SLASHBIT_WHIP", 76, 100.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_SWORD", 123, 150.0f, 30.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_DAGGER", 124, 400.0f, 5.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_HALBERD", 125, 150.0f, 24.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_AXE", 126, 150.0f, 40.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_GREATSWORD", 127, 150.0f, 30.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_GREATAXE", 128, 150.0f, 35.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_GREATHAMMER", 129, 150.0f, 40.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_MACE", 130, 150.0f, 30.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_SPEAR", 131, 150.0f, 8.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_STRONGBIT_WHIP", 132, 150.0f, 8.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_UPPER_SWORD", 133, 25.0f, 30.0f, 6.5f, 6.5f, 1.0f },
            new object[] { "TRIGGER_UPPER_DAGGER", 134, 400.0f, 30.0f, 29.2499981f, 29.2499981f, 1.5f },
            new object[] { "TRIGGER_UPPER_HALBERD", 135, 150.0f, 50.0f, 41.6000023f, 41.6000023f, 1.5f },
            new object[] { "TRIGGER_UPPER_AXE", 136, 25.0f, 40.0f, 7.79999971f, 7.79999971f, 1.0f },
            new object[] { "TRIGGER_UPPER_GREATSWORD", 137, 150.0f, 80.0f, 62.4f, 62.4f, 2.0f },
            new object[] { "TRIGGER_UPPER_GREATAXE", 138, 150.0f, 60.0f, 72.8f, 72.8f, 2.0f },
            new object[] { "TRIGGER_UPPER_GREATHAMMER", 139, 150.0f, 110.0f, 83.2000046f, 83.2000046f, 2.0f },
            new object[] { "TRIGGER_UPPER_MACE", 140, 25.0f, 60.0f, 9.099999f, 9.099999f, 1.0f },
            new object[] { "TRIGGER_UPPER_SPEAR", 141, 100.0f, 20.0f, 19.5f, 19.5f, 1.0f },
            new object[] { "TRIGGER_UPPER_WHIP", 142, 150.0f, 20.0f, 16.25f, 16.25f, 1.0f },
            new object[] { "TRIGGER_SPEAR_SPIN", 187, 25.0f, 5.0f, 0.5f, 0.5f, 1.0f },
            new object[] { "TRIGGER_PUNCH", 189, 100.0f, 5.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_UPPERCUT", 190, 150.0f, 10.0f, 10.0f, 10.0f, 1.0f },
            new object[] { "TRIGGER_SLAM_SWORD", 205, 100.0f, 30.0f, 6.5f, 6.5f, 1.0f },
            new object[] { "TRIGGER_SLAM_DAGGER", 206, 100.0f, 30.0f, 29.2499981f, 29.2499981f, 1.5f },
            new object[] { "TRIGGER_SLAM_HALBERD", 207, 100.0f, 50.0f, 41.6000023f, 41.6000023f, 1.5f },
            new object[] { "TRIGGER_SLAM_AXE", 208, 100.0f, 40.0f, 7.79999971f, 7.79999971f, 1.0f },
            new object[] { "TRIGGER_SLAM_GREATSWORD", 209, 100.0f, 80.0f, 62.4f, 62.4f, 2.0f },
            new object[] { "TRIGGER_SLAM_GREATAXE", 210, 100.0f, 60.0f, 72.8f, 72.8f, 2.0f },
            new object[] { "TRIGGER_SLAM_GREATHAMMER", 211, 100.0f, 110.0f, 83.2000046f, 83.2000046f, 2.0f },
            new object[] { "TRIGGER_SLAM_MACE", 212, 100.0f, 60.0f, 52.8125f, 52.8125f, 1.5f },
            new object[] { "TRIGGER_SLAM_SPEAR", 213, 100.0f, 20.0f, 48.75f, 48.75f, 1.5f },
            new object[] { "TRIGGER_SLAM_WHIP", 214, 100.0f, 20.0f, 16.25f, 16.25f, 1.0f },
            new object[] { "TRIGGER_STRONG_PUNCH", 218, 125.0f, 10.0f, 15.0f, 15.0f, 1.0f },
            new object[] { "TRIGGER_BLAST_SWORD", 219, 100.0f, 30.0f, 6.5f, 6.5f, 1.0f },
            new object[] { "TRIGGER_BLAST_DAGGER", 220, 100.0f, 30.0f, -1.0f, -1.0f, 0.0f },
            new object[] { "TRIGGER_BLAST_HALBERD", 221, 100.0f, 50.0f, 41.6000023f, 41.6000023f, 1.5f },
            new object[] { "TRIGGER_BLAST_AXE", 222, 100.0f, 40.0f, 48.75f, 48.75f, 1.5f },
            new object[] { "TRIGGER_BLAST_GREATSWORD", 223, 100.0f, 80.0f, 62.4f, 62.4f, 2.0f },
            new object[] { "TRIGGER_BLAST_GREATAXE", 224, 100.0f, 60.0f, 72.8f, 72.8f, 2.0f },
            new object[] { "TRIGGER_BLAST_GREATHAMMER", 225, 100.0f, 110.0f, 83.2000046f, 83.2000046f, 2.0f },
            new object[] { "TRIGGER_BLAST_MACE", 226, 100.0f, 60.0f, 9.099999f, 9.099999f, 1.0f },
            new object[] { "TRIGGER_BLAST_SPEAR", 227, 100.0f, 20.0f, 48.75f, 48.75f, 1.5f },
            new object[] { "TRIGGER_BLAST_WHIP", 228, 100.0f, 20.0f, 16.25f, 16.25f, 1.0f },
            new object[] { "TRIGGER_DAGGER_SPIN", 230, 25.0f, 5.0f, 0.1f, 0.1f, 1.0f },
        };

        private static readonly HitTableRules VanillaInstance = new HitTableRules();

        internal HitTableRules()
        {
            foreach (var entry in VanillaRows)
            {
                string name = (string)entry[0];
                int id = (int)entry[1];
                if (id < 0 || id >= TriggerCount) continue;
                var row = new HitRuleRow
                {
                    DamagePercent = (float)entry[2],
                    StaggerAdd = (float)entry[3],
                    StaminaCost = (float)entry[4],
                    StaminaCostOneHand = (float)entry[5],
                    StaminaRegenFreeze = (float)entry[6],
                };
                _vanilla[id] = row;
                _effective[id] = row.Clone();
                _nameToId[name] = id;
                _idToName[id] = name;
            }
        }

        public bool TryGetId(string name, out int id)
        {
            id = -1;
            if (string.IsNullOrEmpty(name)) return false;
            if (_nameToId.TryGetValue(name.Trim(), out id)) return true;
            foreach (var pair in _nameToId)
            {
                if (string.Equals(pair.Key, name.Trim(), StringComparison.OrdinalIgnoreCase))
                {
                    id = pair.Value;
                    return true;
                }
            }
            id = -1;
            return false;
        }

        public string NameOf(int trigger)
        {
            string name;
            return _idToName.TryGetValue(trigger, out name) ? name : null;
        }

        public HitRuleRow Row(int trigger)
        {
            if (trigger < 0 || trigger >= TriggerCount) return null;
            return _effective[trigger];
        }

        public HitRuleRow VanillaRow(int trigger)
        {
            if (trigger < 0 || trigger >= TriggerCount) return null;
            return _vanilla[trigger];
        }

        public bool IsOverridden(int trigger)
        {
            return trigger >= 0 && trigger < TriggerCount && _overridden[trigger];
        }

        public float DamagePercent(int trigger)
        {
            var row = Row(trigger);
            return row != null ? row.DamagePercent : 100f;
        }

        public float StaggerAdd(int trigger)
        {
            var row = Row(trigger);
            return row != null ? row.StaggerAdd : 0f;
        }

        public float StaminaCost(int trigger, bool oneHanded)
        {
            var row = Row(trigger);
            if (row == null) return 0f;
            return oneHanded ? row.StaminaCostOneHand : row.StaminaCost;
        }

        public float StaminaRegenFreeze(int trigger)
        {
            var row = Row(trigger);
            return row != null ? row.StaminaRegenFreeze : 0f;
        }

        /// <summary>Ratio correction for a vanilla damage or stagger value when the row is overridden.</summary>
        public float Ratio(float overrideValue, float vanillaValue)
        {
            if (Math.Abs(overrideValue - vanillaValue) < 0.00001f) return 1f;
            if (vanillaValue > 0f) return overrideValue / vanillaValue;
            return 1f;
        }

        public float DamageScale(int trigger)
        {
            if (!IsOverridden(trigger)) return 1f;
            return Ratio(_effective[trigger].DamagePercent, _vanilla[trigger].DamagePercent);
        }

        public float StaggerScale(int trigger)
        {
            if (!IsOverridden(trigger)) return 1f;
            return Ratio(_effective[trigger].StaggerAdd, _vanilla[trigger].StaggerAdd);
        }

        public float StaminaBurn(int trigger, bool oneHanded, float vanillaBurn)
        {
            if (!IsOverridden(trigger)) return vanillaBurn;
            var row = _effective[trigger];
            var baseline = _vanilla[trigger];
            float target = oneHanded ? row.StaminaCostOneHand : row.StaminaCost;
            float vanillaCost = oneHanded ? baseline.StaminaCostOneHand : baseline.StaminaCost;
            if (target < 0f) return 0f;
            if (vanillaCost > 0f) return vanillaBurn * (target / vanillaCost);
            return target;
        }

        public float Freeze(int trigger, float vanillaFreeze)
        {
            if (!IsOverridden(trigger)) return vanillaFreeze;
            float target = _effective[trigger].StaminaRegenFreeze;
            float baseline = _vanilla[trigger].StaminaRegenFreeze;
            if (baseline > 0f) return vanillaFreeze * (target / baseline);
            return target;
        }

        internal void ApplyOverrides(Dictionary<string, object> triggers, Action<string> warn)
        {
            if (triggers == null) return;
            foreach (var pair in triggers)
            {
                int id;
                if (!TryGetId(pair.Key, out id))
                {
                    if (warn != null) warn("[Rules] Unknown hit trigger '" + pair.Key + "' ignored.");
                    continue;
                }
                var entry = MiniJson.AsObject(pair.Value);
                if (entry == null) continue;
                var row = new HitRuleRow
                {
                    DamagePercent = ReadFloat(entry, "damage_percent", 100f),
                    StaggerAdd = ReadFloat(entry, "stagger_add", 0f),
                    StaminaCost = ReadFloat(entry, "stamina_cost", 0f),
                    StaminaCostOneHand = ReadFloat(entry, "stamina_cost_one_hand", 0f),
                    StaminaRegenFreeze = ReadFloat(entry, "stamina_regen_freeze", 0f),
                };
                _effective[id] = row;
                _overridden[id] = true;
                _hasOverrides = true;
            }
        }

        private static float ReadFloat(Dictionary<string, object> obj, string key, float fallback)
        {
            object value;
            if (!obj.TryGetValue(key, out value) || value == null) return fallback;
            if (!(value is double)) return fallback;
            double number = (double)value;
            if (double.IsNaN(number) || double.IsInfinity(number)) return fallback;
            return (float)number;
        }
    }

    /// <summary>
    /// Central Desalinated rules layer. Reads rules/charactersheet.json, rules/globals.json and
    /// rules/hitstable.json through SidecarConfigLoader (schema check, previous-valid fallback)
    /// and publishes immutable snapshots for the Harmony patches. Reload is triggered at the main
    /// menu by RuntimeReloadPatch.
    /// </summary>
    internal static class RulesLibrary
    {
        public const string CharacterSheetFile = "rules/charactersheet.json";
        public const string GlobalsFile = "rules/globals.json";
        public const string HitTableFile = "rules/hitstable.json";
        public const int SchemaVersion = 1;

        private static readonly object Gate = new object();
        private static RuleGroups _characterSheet = new RuleGroups(null);
        private static RuleGroups _globals = new RuleGroups(null);
        private static HitTableRules _hitTable = HitTableRules.Default;
        private static Action<string> _log;

        public static RuleGroups CharacterSheet
        {
            get { return _characterSheet; }
        }

        public static RuleGroups Globals
        {
            get { return _globals; }
        }

        public static HitTableRules HitTable
        {
            get { return _hitTable; }
        }

        public static void Configure(string root, Action<string> log)
        {
            _log = log;
            ReloadAll();
        }

        public static void ReloadAll()
        {
            ReloadCharacterSheet();
            ReloadGlobals();
            ReloadHitTable();
        }

        public static void ReloadCharacterSheet()
        {
            var root = SidecarConfigLoader.ReadObject(CharacterSheetFile, SchemaVersion);
            var groups = MiniJson.AsObject(MiniJson.Field(root, "groups"));
            lock (Gate)
            {
                _characterSheet = new RuleGroups(groups);
            }
            if (groups != null && _log != null)
                _log("[Rules] Loaded character sheet groups: " + groups.Count);
        }

        public static void ReloadGlobals()
        {
            var root = SidecarConfigLoader.ReadObject(GlobalsFile, SchemaVersion);
            var groups = MiniJson.AsObject(MiniJson.Field(root, "groups"));
            lock (Gate)
            {
                _globals = new RuleGroups(groups);
            }
            if (groups != null && _log != null)
                _log("[Rules] Loaded globals groups: " + groups.Count);
        }

        public static void ReloadHitTable()
        {
            var root = SidecarConfigLoader.ReadObject(HitTableFile, SchemaVersion);
            var triggers = MiniJson.AsObject(MiniJson.Field(root, "triggers"));
            var table = new HitTableRules();
            if (triggers != null && triggers.Count > 0)
            {
                table.ApplyOverrides(triggers, _log);
                if (_log != null)
                    _log("[Rules] Loaded hit table overrides: " + triggers.Count);
            }
            lock (Gate)
            {
                _hitTable = triggers != null && triggers.Count > 0 ? table : HitTableRules.Default;
            }
        }

        public static string Format(float value)
        {
            return value.ToString("0.####", CultureInfo.InvariantCulture);
        }
    }
}
