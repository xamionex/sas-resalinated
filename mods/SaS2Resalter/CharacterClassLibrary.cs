using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Bestiary.cosmetics;
using Chronicler.skilltree;
using LootHero.loot;
using ProjectMage;

namespace SaS2Resalter;

internal sealed class CharacterClassOverride
{
    public string Key;
    public string[] Titles;
    public string Helm;
    public string Armor;
    public string Gloves;
    public string Boots;
    public string Weapon;
    public string Ranged;
    public string Ammunition;
    public string Ring1;
    public string Ring2;
    public string Amulet;
    public string Dagger;
    public string[] Consumables;
    public int[] Stats;
    public int[] StartingSkills;

    public bool HasAnyContent()
    {
        return Titles != null
            || Helm != null
            || Armor != null
            || Gloves != null
            || Boots != null
            || Weapon != null
            || Ranged != null
            || Ammunition != null
            || Ring1 != null
            || Ring2 != null
            || Amulet != null
            || Dagger != null
            || Consumables != null
            || Stats != null
            || StartingSkills != null;
    }
}

/// <summary>
/// Loads BepInEx/config/amione.SaS2Resalter/rules/charclass.json and applies the class
/// overrides and appended custom classes after ClassCatalog.Init. Invalid files keep the
/// previous valid data and log the error.
/// </summary>
internal static class CharacterClassLibrary
{
    public const int SchemaVersion = 1;
    private const int VanillaClassCount = 8;
    private const int TitleCount = 13;
    private const int LootSlots = 16;
    private const int ConsumableSlots = 5;
    private const int StatCount = 9;
    private const int StartingSkillSlots = 3;

    private static readonly Dictionary<string, int> ClassIndices =
        new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase)
        {
            { "assassin", 0 },
            { "cleric", 1 },
            { "fighter", 2 },
            { "duelist", 3 },
            { "highblade", 4 },
            { "paladin", 5 },
            { "ranger", 6 },
            { "sage", 7 },
        };

    private static readonly object Gate = new object();
    private static string _root;
    private static Action<string> _log;
    private static long _stamp = -1;
    private static Dictionary<int, CharacterClassOverride> _classes =
        new Dictionary<int, CharacterClassOverride>();
    private static List<CharacterClassOverride> _customs =
        new List<CharacterClassOverride>();

    public static void Configure(string root, Action<string> log)
    {
        _root = root;
        _log = log;
        _stamp = -1;
        lock (Gate)
        {
            _classes = new Dictionary<int, CharacterClassOverride>();
            _customs = new List<CharacterClassOverride>();
        }
    }

    /// <summary>
    /// Returns the configured starting stats for an overridden vanilla class or a custom class.
    /// The edit is applied as a base stat delta on top of the game's skill-tree calculation.
    /// </summary>
    public static bool TryGetConfiguredStats(int classIndex, out int[] stats)
    {
        RefreshIfChanged();
        CharacterClassOverride def = null;
        lock (Gate)
        {
            if (classIndex >= VanillaClassCount)
            {
                int customIndex = classIndex - VanillaClassCount;
                if (customIndex >= 0 && customIndex < _customs.Count)
                    def = _customs[customIndex];
            }
            else if (classIndex >= 0 && classIndex < VanillaClassCount)
            {
                CharacterClassOverride value;
                if (_classes.TryGetValue(classIndex, out value)) def = value;
            }
        }
        if (def != null && def.Stats != null && def.Stats.Length > 0)
        {
            stats = def.Stats;
            return true;
        }
        stats = null;
        return false;
    }

    public static void Apply()
    {
        RefreshIfChanged();
        Dictionary<int, CharacterClassOverride> snapshot;
        List<CharacterClassOverride> customSnapshot;
        lock (Gate)
        {
            snapshot = new Dictionary<int, CharacterClassOverride>(_classes);
            customSnapshot = new List<CharacterClassOverride>(_customs);
        }

        var classes = ClassCatalog.cosmeticClass;
        if (classes == null) return;
        while (classes.Count > VanillaClassCount)
        {
            classes.RemoveAt(classes.Count - 1);
        }

        int language = Game1.language;
        if (language < 0 || language >= TitleCount) language = 0;
        foreach (var pair in snapshot)
        {
            if (pair.Key < 0 || pair.Key >= classes.Count) continue;
            ApplyOne(classes[pair.Key], pair.Value, language);
        }

        for (int i = 0; i < customSnapshot.Count; i++)
        {
            classes.Add(BuildCustom(customSnapshot[i], language));
        }
    }

    private static void ApplyOne(
        CosmeticClass item,
        CharacterClassOverride def,
        int language
    )
    {
        if (item == null) return;
        if (def.Titles != null)
        {
            string title =
                language >= 0 && language < def.Titles.Length
                    ? def.Titles[language]
                    : null;
            if (!string.IsNullOrEmpty(title)) item.name = new StringBuilder(title);
        }
        ApplyLoot(item, 0, def.Helm);
        ApplyLoot(item, 1, def.Armor);
        ApplyLoot(item, 2, def.Gloves);
        ApplyLoot(item, 3, def.Boots);
        ApplyLoot(item, 4, def.Weapon);
        ApplyLoot(item, 5, def.Ranged);
        ApplyLoot(item, 6, def.Ammunition);
        ApplyLoot(item, 7, def.Ring1);
        ApplyLoot(item, 8, def.Ring2);
        ApplyLoot(item, 9, def.Amulet);
        ApplyLoot(item, 10, def.Dagger);
        if (def.Consumables != null)
        {
            for (int i = 0; i < ConsumableSlots; i++)
            {
                ApplyLoot(
                    item,
                    11 + i,
                    i < def.Consumables.Length ? def.Consumables[i] : ""
                );
            }
        }
        if (def.Stats != null)
        {
            for (int i = 0; i < StatCount && i < def.Stats.Length; i++)
            {
                item.stat[i] = def.Stats[i];
            }
        }
        if (def.StartingSkills != null)
        {
            item.statUnlock1 = SkillAt(def.StartingSkills, 0);
            item.statUnlock2 = SkillAt(def.StartingSkills, 1);
            item.statUnlock3 = SkillAt(def.StartingSkills, 2);
        }
    }

    private static void ApplyLoot(CosmeticClass item, int slot, string itemName)
    {
        if (itemName == null || slot < 0 || slot >= LootSlots) return;
        item.lootIdx[slot] = LootCatalog.GetLootIdxOrNegative(itemName);
    }

    private static CosmeticClass BuildCustom(CharacterClassOverride def, int language)
    {
        string title = PickTitle(def, language);
        string[] consumables = def.Consumables ?? new string[ConsumableSlots];
        int[] stats = def.Stats ?? new[] { 5, 5, 5, 5, 5, 5, 5, 5, 5 };
        var item = new CosmeticClass(
            title,
            def.Helm ?? "",
            def.Armor ?? "",
            def.Gloves ?? "",
            def.Boots ?? "",
            def.Weapon ?? "",
            def.Ranged ?? "",
            def.Ammunition ?? "",
            def.Ring1 ?? "",
            def.Ring2 ?? "",
            def.Amulet ?? "",
            def.Dagger ?? "",
            consumables.Length > 0 ? consumables[0] : "",
            consumables.Length > 1 ? consumables[1] : "",
            consumables.Length > 2 ? consumables[2] : "",
            consumables.Length > 3 ? consumables[3] : "",
            consumables.Length > 4 ? consumables[4] : "",
            stats.Length > 0 ? stats[0] : 5,
            stats.Length > 1 ? stats[1] : 5,
            stats.Length > 2 ? stats[2] : 5,
            stats.Length > 3 ? stats[3] : 5,
            stats.Length > 4 ? stats[4] : 5,
            stats.Length > 5 ? stats[5] : 5,
            stats.Length > 6 ? stats[6] : 5,
            stats.Length > 7 ? stats[7] : 5,
            stats.Length > 8 ? stats[8] : 5,
            SkillAt(def.StartingSkills, 0),
            SkillAt(def.StartingSkills, 1),
            SkillAt(def.StartingSkills, 2)
        );
        item.name = new StringBuilder(title);
        return item;
    }

    private static int SkillAt(int[] values, int slot)
    {
        int id = values != null && slot < values.Length ? values[slot] : -1;
        if (id < 0) return -1;
        var nodes = SkillTree.nodes;
        if (nodes == null) return id < 500 ? id : -1;
        return id < nodes.Length ? id : -1;
    }

    private static string PickTitle(CharacterClassOverride def, int language)
    {
        if (def.Titles != null)
        {
            if (language >= 0 && language < def.Titles.Length)
            {
                string title = def.Titles[language];
                if (!string.IsNullOrEmpty(title)) return title;
            }
            if (def.Titles.Length > 0 && !string.IsNullOrEmpty(def.Titles[0]))
                return def.Titles[0];
        }
        return string.IsNullOrEmpty(def.Key) ? "Custom" : def.Key;
    }

    private static void RefreshIfChanged()
    {
        if (string.IsNullOrEmpty(_root)) return;
        string path = Path.Combine(_root, "rules", "charclass.json");
        long stamp = 0;
        try
        {
            if (File.Exists(path)) stamp = File.GetLastWriteTimeUtc(path).Ticks;
        }
        catch
        {
            return;
        }
        if (stamp == _stamp) return;
        long previousStamp = _stamp;
        _stamp = stamp;
        try
        {
            var parsed = new Dictionary<int, CharacterClassOverride>();
            var parsedCustoms = new List<CharacterClassOverride>();
            bool hadFile = File.Exists(path);
            if (hadFile)
            {
                string text = File.ReadAllText(path);
                if (!string.IsNullOrWhiteSpace(text))
                {
                    var root = MiniJson.AsObject(MiniJson.Parse(text));
                    int version = (int)MiniJson.Num(MiniJson.Field(root, "schema_version"), SchemaVersion);
                    if (version > SchemaVersion)
                        throw new Exception("unsupported schema_version " + version);
                    var classes = MiniJson.AsObject(MiniJson.Field(root, "classes"));
                    if (classes != null)
                    {
                        foreach (var pair in classes)
                        {
                            int index;
                            if (!ClassIndices.TryGetValue(pair.Key, out index)) continue;
                            var obj = MiniJson.AsObject(pair.Value);
                            if (obj == null) continue;
                            parsed[index] = ParseClass(obj, pair.Key);
                        }
                    }
                    var customs = MiniJson.AsArray(MiniJson.Field(root, "custom_classes"));
                    if (customs != null)
                    {
                        foreach (var raw in customs)
                        {
                            var obj = MiniJson.AsObject(raw);
                            if (obj == null) continue;
                            string key = MiniJson.Str(MiniJson.Field(obj, "key")).Trim();
                            if (string.IsNullOrEmpty(key)) continue;
                            var def = ParseClass(obj, key);
                            if (!def.HasAnyContent()) continue;
                            parsedCustoms.Add(def);
                        }
                    }
                }
            }
            lock (Gate)
            {
                _classes = parsed;
                _customs = parsedCustoms;
            }
            if (_log != null && (hadFile || parsed.Count > 0 || parsedCustoms.Count > 0))
                _log(
                    "[CharClass] Loaded character class overrides ("
                        + parsed.Count
                        + " vanilla, "
                        + parsedCustoms.Count
                        + " custom)."
                );
        }
        catch (Exception ex)
        {
            _stamp = previousStamp;
            if (_log != null)
                _log(
                    "[CharClass] Invalid rules/charclass.json, keeping previous data: "
                        + ex.Message
                );
        }
    }

    private static CharacterClassOverride ParseClass(
        Dictionary<string, object> obj,
        string key
    )
    {
        var def = new CharacterClassOverride { Key = key };
        if (obj.ContainsKey("titles"))
        {
            var titles = MiniJson.AsArray(obj["titles"]);
            if (titles != null)
            {
                def.Titles = new string[TitleCount];
                for (int i = 0; i < TitleCount && i < titles.Count; i++)
                {
                    def.Titles[i] = MiniJson.Str(titles[i]);
                }
            }
        }
        def.Helm = ReadOptionalString(obj, "helm");
        def.Armor = ReadOptionalString(obj, "armor");
        def.Gloves = ReadOptionalString(obj, "gloves");
        def.Boots = ReadOptionalString(obj, "boots");
        def.Weapon = ReadOptionalString(obj, "weapon");
        def.Ranged = ReadOptionalString(obj, "ranged");
        def.Ammunition = ReadOptionalString(obj, "ammunition");
        def.Ring1 = ReadOptionalString(obj, "ring1");
        def.Ring2 = ReadOptionalString(obj, "ring2");
        def.Amulet = ReadOptionalString(obj, "amulet");
        def.Dagger = ReadOptionalString(obj, "dagger");
        def.Consumables = ReadOptionalStrings(obj, "consumables", ConsumableSlots);
        if (obj.ContainsKey("stats"))
        {
            var stats = MiniJson.AsArray(obj["stats"]);
            if (stats != null)
            {
                var values = new int[StatCount];
                for (int i = 0; i < StatCount; i++)
                {
                    values[i] = i < stats.Count ? (int)MiniJson.Num(stats[i], 5) : 5;
                }
                def.Stats = values;
            }
        }
        if (obj.ContainsKey("starting_skills"))
        {
            var skills = MiniJson.AsArray(obj["starting_skills"]);
            if (skills != null)
            {
                var values = new int[StartingSkillSlots];
                for (int i = 0; i < StartingSkillSlots; i++)
                {
                    values[i] = i < skills.Count ? (int)MiniJson.Num(skills[i], -1) : -1;
                }
                def.StartingSkills = values;
            }
        }
        return def;
    }

    private static string ReadOptionalString(Dictionary<string, object> obj, string key)
    {
        if (!obj.ContainsKey(key)) return null;
        return MiniJson.Str(obj[key]);
    }

    private static string[] ReadOptionalStrings(
        Dictionary<string, object> obj,
        string key,
        int count
    )
    {
        if (!obj.ContainsKey(key)) return null;
        var arr = MiniJson.AsArray(obj[key]);
        if (arr == null) return null;
        var values = new string[count];
        for (int i = 0; i < count; i++)
        {
            values[i] = i < arr.Count ? MiniJson.Str(arr[i]) : "";
        }
        return values;
    }
}
