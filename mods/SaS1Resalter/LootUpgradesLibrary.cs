using System;
using System.Collections.Generic;
using System.Linq;
using LootEdit;
using LootEdit.loot;

namespace SaS1Resalter
{
    internal sealed class LootUpgradeGroupMaterial
    {
        public string Name;
        public int Count;
        public int Salt;
    }

    internal sealed class LootUpgradeGroupDef
    {
        public string Name;
        public readonly List<LootUpgradeGroupMaterial> Materials = new List<LootUpgradeGroupMaterial>();
        public readonly List<string> Items = new List<string>();
    }

    /// <summary>
    /// Reads rules/lootupgrades.json and resolves named upgrade groups into per-item rules.
    /// A group targets its explicit items list when present, otherwise every upgradeable item
    /// whose material family matches the group's materials. Explicit upgrade_rules.txt entries
    /// take precedence over group rules.
    /// </summary>
    internal static class LootUpgradesLibrary
    {
        private static readonly object Gate = new object();
        private static List<LootUpgradeGroupDef> _defs = new List<LootUpgradeGroupDef>();
        private static Dictionary<string, UpgradeRule> _rules =
            new Dictionary<string, UpgradeRule>(StringComparer.OrdinalIgnoreCase);
        private static bool _resolved;

        public static void Reload()
        {
            var defs = new List<LootUpgradeGroupDef>();
            try
            {
                var root = SidecarConfigLoader.ReadObject("rules/lootupgrades.json", 1);
                var groups = MiniJson.AsObject(MiniJson.Field(root, "groups"));
                if (groups != null)
                {
                    foreach (var pair in groups)
                    {
                        var obj = MiniJson.AsObject(pair.Value);
                        if (obj == null) continue;
                        var def = new LootUpgradeGroupDef { Name = pair.Key };
                        var materials = MiniJson.AsArray(MiniJson.Field(obj, "materials"));
                        if (materials != null)
                        {
                            foreach (var value in materials)
                            {
                                var mat = MiniJson.AsObject(value);
                                if (mat == null) continue;
                                var name = MiniJson.Str(MiniJson.Field(mat, "name")).Trim();
                                if (name.Length == 0) continue;
                                def.Materials.Add(new LootUpgradeGroupMaterial
                                {
                                    Name = name,
                                    Count = Math.Max(0, (int)MiniJson.Num(MiniJson.Field(mat, "req_count"), 1)),
                                    Salt = Math.Max(0, (int)MiniJson.Num(MiniJson.Field(mat, "salt_cost"), 0)),
                                });
                            }
                        }
                        var items = MiniJson.AsArray(MiniJson.Field(obj, "items"));
                        if (items != null)
                        {
                            foreach (var item in items)
                            {
                                var name = (item as string ?? string.Empty).Trim();
                                if (name.Length > 0) def.Items.Add(name);
                            }
                        }
                        if (def.Materials.Count > 0) defs.Add(def);
                    }
                }
            }
            catch (Exception ex)
            {
                LogWarning("Load failed: " + ex.Message);
            }
            defs.Sort((a, b) =>
            {
                int rank = GroupPriority(a.Name).CompareTo(GroupPriority(b.Name));
                return rank != 0 ? rank : string.CompareOrdinal(a.Name, b.Name);
            });
            lock (Gate)
            {
                _defs = defs;
                _rules = new Dictionary<string, UpgradeRule>(StringComparer.OrdinalIgnoreCase);
                _resolved = false;
            }
            LogInfo("Loaded " + defs.Count + " loot upgrade group(s).");
        }

        public static void Invalidate()
        {
            lock (Gate)
            {
                _resolved = false;
                _rules = new Dictionary<string, UpgradeRule>(StringComparer.OrdinalIgnoreCase);
            }
        }

        public static bool TryGet(string item, out UpgradeRule rule)
        {
            EnsureResolved();
            lock (Gate)
            {
                return _rules.TryGetValue(item ?? string.Empty, out rule);
            }
        }

        private static void EnsureResolved()
        {
            List<LootUpgradeGroupDef> defs;
            lock (Gate)
            {
                if (_resolved) return;
                defs = new List<LootUpgradeGroupDef>(_defs);
            }
            if (defs.Count == 0)
            {
                lock (Gate) _resolved = true;
                return;
            }
            var categories = LootCatalog.category;
            if (categories == null || categories.Length <= 7 || categories[7] == null ||
                categories[7].loot == null)
            {
                return;
            }
            var resolved = new Dictionary<string, UpgradeRule>(StringComparer.OrdinalIgnoreCase);
            foreach (var def in defs)
            {
                int family = -1;
                var levels = new List<UpgradeLevelRule>();
                bool valid = true;
                foreach (var mat in def.Materials)
                {
                    LootDef material = null;
                    foreach (var candidate in categories[7].loot)
                    {
                        if (candidate != null && string.Equals(candidate.name, mat.Name, StringComparison.OrdinalIgnoreCase))
                        {
                            material = candidate;
                            break;
                        }
                    }
                    if (material == null)
                    {
                        LogWarning("Group '" + def.Name + "' material '" + mat.Name + "' was not found.");
                        valid = false;
                        break;
                    }
                    if (family < 0) family = material.type;
                    else if (family != material.type)
                    {
                        LogWarning("Group '" + def.Name + "' mixes material types.");
                        valid = false;
                        break;
                    }
                    levels.Add(new UpgradeLevelRule
                    {
                        Flags = material.flags,
                        Count = mat.Count,
                        Salt = mat.Salt,
                    });
                }
                if (!valid || family < 0 || levels.Count == 0) continue;

                var targets = new List<string>();
                if (def.Items.Count > 0) targets.AddRange(def.Items);
                else
                {
                    for (int category = 0; category <= 2 && category < categories.Length; category++)
                    {
                        if (categories[category] == null || categories[category].loot == null) continue;
                        foreach (var loot in categories[category].loot)
                        {
                            if (loot != null && UpgradeMaterialType(loot.upgrade) == family)
                                targets.Add(loot.name);
                        }
                    }
                }
                foreach (var item in targets)
                {
                    if (string.IsNullOrEmpty(item) || resolved.ContainsKey(item)) continue;
                    var rule = new UpgradeRule
                    {
                        Item = item,
                        MaterialType = family,
                    };
                    foreach (var level in levels) rule.Levels.Add(level);
                    resolved[item] = rule;
                }
            }
            lock (Gate)
            {
                _rules = resolved;
                _resolved = true;
            }
        }

        private static int GroupPriority(string name)
        {
            switch ((name ?? string.Empty).Trim().ToLowerInvariant())
            {
                case "soldier":
                    return 0;
                case "drowned":
                    return 1;
                case "charred":
                    return 2;
                case "frozen":
                    return 3;
                case "beast":
                    return 4;
                default:
                    return 10;
            }
        }

        internal static int UpgradeMaterialType(int upgrade)
        {
            switch (upgrade)
            {
                case 0: return 2;
                case 1: return 4;
                case 2: return 0;
                case 4: return 1;
                case 5: return 6;
                default: return 2;
            }
        }

        private static void LogInfo(string message)
        {
            if (Plugin.Instance != null) Plugin.Instance.Log.LogInfo("[LootUpgrades] " + message);
        }

        private static void LogWarning(string message)
        {
            if (Plugin.Instance != null) Plugin.Instance.Log.LogWarning("[LootUpgrades] " + message);
        }
    }
}
