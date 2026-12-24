using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Reflection.Emit;
using System.Text;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using ProjectTower;
using ProjectTower.player;
using ProjectTower.player.dialog.levels;

namespace SaS1Resalter
{
    /// <summary>
    /// One upgrade step: the material's flags value plus the material count and salt cost.
    /// </summary>
    internal sealed class UpgradeLevelRule
    {
        public int Flags;
        public int Count;
        public int Salt;
    }

    /// <summary>
    /// Per-item upgrade overrides read from upgrade_rules.txt. MaterialType is the category 7
    /// type shared by every level, and Levels holds the upgrade steps in order. The list can be
    /// any length so custom upgrade groups can go past seven ranks.
    /// </summary>
    internal sealed class UpgradeRule
    {
        public string Item;
        public int MaterialType;
        public readonly List<UpgradeLevelRule> Levels = new List<UpgradeLevelRule>();
    }

    /// <summary>
    /// Loads and watches BepInEx/config/amione.SaS1Resalter/upgrade_rules.txt.
    /// The file format is line based so the plugin stays dependency free on .NET 4.0:
    ///   I &lt;item&gt; &lt;materialType&gt;
    ///   L &lt;level&gt; &lt;materialFlags&gt; &lt;count&gt; &lt;salt&gt;
    /// Lines starting with # are comments. Levels can be any length; a missing or empty file
    /// disables all overrides. Named groups from rules/lootupgrades.json are used as fallback
    /// rules when an item has no explicit entry here.
    /// </summary>
    internal static class UpgradeRules
    {
        private static readonly Dictionary<string, UpgradeRule> Rules =
            new Dictionary<string, UpgradeRule>(StringComparer.OrdinalIgnoreCase);

        private static readonly object Gate = new object();
        private static FileSystemWatcher _watcher;

        public static void Init()
        {
            Load();
            try
            {
                var path = FilePath();
                var directory = Path.GetDirectoryName(path);
                if (!string.IsNullOrEmpty(directory)) Directory.CreateDirectory(directory);

                _watcher = new FileSystemWatcher(directory, Path.GetFileName(path))
                {
                    NotifyFilter =
                        NotifyFilters.LastWrite
                        | NotifyFilters.Size
                        | NotifyFilters.FileName
                        | NotifyFilters.CreationTime,
                    IncludeSubdirectories = false,
                    EnableRaisingEvents = true,
                };
                _watcher.Changed += (_, __) => Load();
                _watcher.Created += (_, __) => Load();
                _watcher.Deleted += (_, __) => Load();
                _watcher.Renamed += (_, __) => Load();
            }
            catch (Exception ex)
            {
                LogWarning("Watcher setup failed: " + ex.Message);
            }
        }

        private static string FilePath()
        {
            return Path.Combine(Plugin.OverrideRoot, "upgrade_rules.txt");
        }

        public static bool TryGet(string item, out UpgradeRule rule)
        {
            if (string.IsNullOrEmpty(item))
            {
                rule = null;
                return false;
            }
            lock (Gate)
            {
                if (Rules.TryGetValue(item, out rule)) return true;
            }
            return LootUpgradesLibrary.TryGet(item, out rule);
        }

        public static int GetMaxRank(string item)
        {
            UpgradeRule rule;
            if (TryGet(item, out rule) && rule.Levels.Count > 0) return rule.Levels.Count;
            return DefaultMaxRank();
        }

        public static int DefaultMaxRank()
        {
            float value = RulesLibrary.CharacterSheet.Number("upgrades", "MaxItemRank", 7f);
            int rank = (int)Math.Round(value);
            if (rank < 0) rank = 0;
            if (rank > 99) rank = 99;
            return rank;
        }

        public static int GetMaxRankFor(InvLoot loot)
        {
            return loot == null ? DefaultMaxRank() : GetMaxRank(loot.name);
        }

        public static void Load()
        {
            var parsed = new Dictionary<string, UpgradeRule>(StringComparer.OrdinalIgnoreCase);
            try
            {
                var path = FilePath();
                if (File.Exists(path))
                {
                    UpgradeRule current = null;
                    foreach (var raw in File.ReadAllLines(path))
                    {
                        var line = raw.Trim();
                        if (line.Length == 0 || line[0] == '#') continue;
                        var parts = line.Split(
                            new[] { ' ', '\t' },
                            StringSplitOptions.RemoveEmptyEntries
                        );
                        if (parts.Length == 0) continue;

                        if (parts[0] == "I" && parts.Length >= 3)
                        {
                            if (!TryInt(parts[2], out var materialType)) continue;
                            current = new UpgradeRule
                            {
                                Item = parts[1],
                                MaterialType = materialType,
                            };
                            parsed[parts[1]] = current;
                        }
                        else if (parts[0] == "L" && current != null && parts.Length >= 5)
                        {
                            if (!TryInt(parts[1], out var level)) continue;
                            if (!TryInt(parts[2], out var flags)) continue;
                            if (!TryInt(parts[3], out var count)) continue;
                            if (!TryInt(parts[4], out var salt)) continue;
                            if (level < 0) continue;
                            while (current.Levels.Count <= level) current.Levels.Add(null);
                            current.Levels[level] = new UpgradeLevelRule
                            {
                                Flags = flags,
                                Count = Math.Max(0, count),
                                Salt = Math.Max(0, salt),
                            };
                        }
                    }
                }

                lock (Gate)
                {
                    Rules.Clear();
                    foreach (var pair in parsed)
                    {
                        Rules[pair.Key] = pair.Value;
                    }
                }
                LogInfo("Loaded " + parsed.Count + " item upgrade rule(s).");
            }
            catch (Exception ex)
            {
                LogWarning("Load failed: " + ex.Message);
            }
        }

        private static bool TryInt(string text, out int value)
        {
            return int.TryParse(
                text,
                NumberStyles.Integer,
                CultureInfo.InvariantCulture,
                out value
            );
        }

        private static void LogInfo(string message)
        {
            if (Plugin.Instance != null) Plugin.Instance.Log.LogInfo("[UpgradeRules] " + message);
        }

        private static void LogWarning(string message)
        {
            if (Plugin.Instance != null)
                Plugin.Instance.Log.LogWarning("[UpgradeRules] " + message);
        }
    }

    [HarmonyPatch]
    public static class UpgradeRulePatch
    {
        [HarmonyPatch(typeof(LootDef), nameof(LootDef.GetUpgradeMaterial))]
        [HarmonyPostfix]
        private static void GetUpgradeMaterialPostfix(LootDef __instance, ref int __result)
        {
            if (UpgradeRules.TryGet(__instance.name, out var rule))
                __result = rule.MaterialType;
        }

        [HarmonyPatch(typeof(LootDef), "GetUpgradeMaterialLevel")]
        [HarmonyPostfix]
        private static void GetUpgradeMaterialLevelPostfix(
            LootDef __instance,
            int __0,
            ref int __result
        )
        {
            if (!UpgradeRules.TryGet(__instance.name, out var rule)) return;
            if (__0 < 0 || __0 >= rule.Levels.Count) return;
            var level = rule.Levels[__0];
            if (level != null) __result = level.Flags;
        }

        [HarmonyPatch(typeof(LootDef), "GetUpgradeMaterialCount")]
        [HarmonyPostfix]
        private static void GetUpgradeMaterialCountPostfix(
            LootDef __instance,
            int __0,
            ref int __result
        )
        {
            if (!UpgradeRules.TryGet(__instance.name, out var rule)) return;
            if (__0 < 0 || __0 >= rule.Levels.Count) return;
            var level = rule.Levels[__0];
            if (level != null) __result = level.Count;
        }

        [HarmonyPatch(typeof(LootDef), "GetUpgradeSaltCost")]
        [HarmonyPostfix]
        private static void GetUpgradeSaltCostPostfix(
            LootDef __instance,
            int __0,
            ref int __result
        )
        {
            if (!UpgradeRules.TryGet(__instance.name, out var rule)) return;
            if (__0 < 0 || __0 >= rule.Levels.Count) return;
            var level = rule.Levels[__0];
            if (level != null) __result = level.Salt;
        }

        [HarmonyPatch(typeof(InvLoot), "GetUpgradeMax")]
        [HarmonyPostfix]
        private static void GetUpgradeMaxPostfix(InvLoot __instance, ref int __result)
        {
            if (__instance == null) return;
            var sheet = RulesLibrary.CharacterSheet;
            if (!sheet.IsEmpty)
            {
                if (__instance.category == 0 && !sheet.Bool("upgrades", "WeaponUpgradesEnabled", true))
                {
                    __result = 0;
                    return;
                }
                if (__instance.category == 1 && !sheet.Bool("upgrades", "ShieldUpgradesEnabled", true))
                {
                    __result = 0;
                    return;
                }
                if (__instance.category == 2 && !sheet.Bool("upgrades", "ArmorUpgradesEnabled", true))
                {
                    __result = 0;
                    return;
                }
            }
            __result = UpgradeRules.GetMaxRank(__instance.name);
        }

        [HarmonyPatch(typeof(InvLoot), nameof(InvLoot.GetName))]
        [HarmonyPostfix]
        private static void GetNamePostfix(InvLoot __instance, ref StringBuilder __result)
        {
            if (__instance == null || __instance.upgrade <= 7) return;
            var categories = LootCatalog.category;
            if (categories == null || __instance.category < 0 || __instance.category >= categories.Length) return;
            var category = categories[__instance.category];
            if (category == null || category.loot == null || __instance.catalogIdx < 0 ||
                __instance.catalogIdx >= category.loot.Length) return;
            var def = category.loot[__instance.catalogIdx];
            if (def == null || def.title == null || def.title.Length == 0) return;
            int language = Game1.language;
            if (language < 0 || language >= def.title.Length) language = 0;
            __result = new StringBuilder(def.title[language] + " " + Roman(__instance.upgrade));
        }

        private static string Roman(int value)
        {
            if (value <= 0) return string.Empty;
            int[] numbers = { 1000, 900, 500, 400, 100, 90, 50, 40, 10, 9, 5, 4, 1 };
            string[] symbols = { "M", "CM", "D", "CD", "C", "XC", "L", "XL", "X", "IX", "V", "IV", "I" };
            var builder = new StringBuilder();
            for (int i = 0; i < numbers.Length; i++)
            {
                while (value >= numbers[i])
                {
                    builder.Append(symbols[i]);
                    value -= numbers[i];
                }
            }
            return builder.ToString();
        }
    }

    /// <summary>
    /// Replaces the hardcoded upgrade &lt; 7 compare preview check in Upgrades.SelectedUpdate with
    /// the item's configured maximum rank so the preview shows the next level past +VII.
    /// </summary>
    [HarmonyPatch]
    public static class UpgradeMaxRankPatch
    {
        private static readonly MethodInfo MaxRankMethod = AccessTools.Method(
            typeof(UpgradeRules),
            nameof(UpgradeRules.GetMaxRankFor)
        );

        [HarmonyPatch(typeof(Upgrades), "SelectedUpdate")]
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(IEnumerable<CodeInstruction> instructions)
        {
            var source = new List<CodeInstruction>(instructions);
            var result = new List<CodeInstruction>();
            int replaced = 0;
            for (int i = 0; i < source.Count; i++)
            {
                if (i > 0 && i + 1 < source.Count && IsUpgradeFieldLoad(source[i]) && IsConstant7(source[i + 1]))
                {
                    var previous = source[i - 1];
                    if (IsLoadLocalOrArg(previous))
                    {
                        var load = new CodeInstruction(previous.opcode, previous.operand);
                        var constant = source[i + 1];
                        load.labels.AddRange(constant.labels);
                        load.blocks.AddRange(constant.blocks);
                        result.Add(source[i]);
                        result.Add(load);
                        result.Add(new CodeInstruction(OpCodes.Call, MaxRankMethod));
                        i++;
                        replaced++;
                        continue;
                    }
                }
                result.Add(source[i]);
            }
            if (replaced != 1)
            {
                if (Plugin.Instance != null)
                    Plugin.Instance.Log.LogWarning(
                        "[UpgradeRules] Expected 1 max rank preview check in Upgrades.SelectedUpdate, replaced " + replaced + "."
                    );
                return source;
            }
            return result;
        }

        private static bool IsUpgradeFieldLoad(CodeInstruction instruction)
        {
            if (instruction.opcode != OpCodes.Ldfld) return false;
            var field = instruction.operand as FieldInfo;
            return field != null && field.Name == "upgrade" &&
                   field.DeclaringType == typeof(InvLoot);
        }

        private static bool IsConstant7(CodeInstruction instruction)
        {
            if (instruction.opcode == OpCodes.Ldc_I4_7) return true;
            if (instruction.opcode == OpCodes.Ldc_I4_S)
                return Convert.ToInt32(instruction.operand) == 7;
            if (instruction.opcode == OpCodes.Ldc_I4)
                return Convert.ToInt32(instruction.operand) == 7;
            return false;
        }

        private static bool IsLoadLocalOrArg(CodeInstruction instruction)
        {
            return instruction.opcode == OpCodes.Ldloc ||
                   instruction.opcode == OpCodes.Ldloc_S ||
                   instruction.opcode == OpCodes.Ldloc_0 ||
                   instruction.opcode == OpCodes.Ldloc_1 ||
                   instruction.opcode == OpCodes.Ldloc_2 ||
                   instruction.opcode == OpCodes.Ldloc_3 ||
                   instruction.opcode == OpCodes.Ldarg ||
                   instruction.opcode == OpCodes.Ldarg_S ||
                   instruction.opcode == OpCodes.Ldarg_0 ||
                   instruction.opcode == OpCodes.Ldarg_1 ||
                   instruction.opcode == OpCodes.Ldarg_2 ||
                   instruction.opcode == OpCodes.Ldarg_3;
        }
    }
}
