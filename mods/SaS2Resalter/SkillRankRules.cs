using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>Stat node max rank and per rank bonuses from skilltree_ext.json, keyed by node name or "name@index".</summary>
public sealed class SkillRankRules
{
    public const int Highest = 99;

    private readonly Dictionary<string, int> _byName = new();
    private readonly Dictionary<int, KeyValuePair<string, int>> _byIndex = new();

    private readonly Dictionary<string, List<KeyValuePair<int, BonusTable>>> _bonuses = new();
    private readonly HashSet<int> _used = new();

    public List<string> Errors { get; } = new();

    public bool Uses(int field) => _used.Contains(field);

    public static SkillRankRules Parse(Dictionary<string, object> data)
    {
        var rules = new SkillRankRules();
        foreach (var pair in RuleJson.RequireObject(data, "nodes"))
        {
            var node = MiniJson.AsObject(pair.Value);
            rules.ReadBonuses(pair.Key, MiniJson.AsArray(MiniJson.Field(node, "affixes")));
            var max = RuleJson.Number(node, "max_level");
            if (!(max >= 1f && max <= Highest)) continue;
            var at = pair.Key.LastIndexOf('@');
            if (at > 0 && int.TryParse(pair.Key.Substring(at + 1), out var index))
                rules._byIndex[index] = new KeyValuePair<string, int>(pair.Key.Substring(0, at), (int)max.Value);
            else
                rules._byName[pair.Key] = (int)max.Value;
        }
        return rules;
    }

    private void ReadBonuses(string key, List<object> rows)
    {
        if (rows == null) return;
        foreach (var row in rows)
        {
            var affix = MiniJson.AsObject(row);
            var rank = MiniJson.Field(affix, "rank") == null ? 1 : (int)(RuleJson.Number(affix, "rank") ?? 1f);
            var table = new BonusTable();
            table.Add(affix, key, Errors);
            if (table.IsEmpty) continue;
            if (!_bonuses.TryGetValue(key, out var list)) _bonuses[key] = list = new List<KeyValuePair<int, BonusTable>>();
            list.Add(new KeyValuePair<int, BonusTable>(rank, table));
            for (var field = 0; field < ItemBonusRules.FieldCount; field++)
            {
                if (table.Uses(field)) _used.Add(field);
            }
        }
    }

    /// <summary>Adds what a node at this rank gives. An "name@index" entry replaces the one for the name.</summary>
    public void Sum(string name, int index, int rank, int field, IDictionary<string, double> context, ref double total)
    {
        if (name == null || rank <= 0) return;
        if (!_bonuses.TryGetValue(name + "@" + index, out var list) && !_bonuses.TryGetValue(name, out list)) return;
        foreach (var pair in list)
        {
            if (pair.Key <= rank) pair.Value.Sum(field, context, ref total);
        }
    }

    /// <summary>The configured max rank of a node, or null to keep the game's.</summary>
    public int? Max(string name, int index)
    {
        if (name == null) return null;
        if (_byIndex.TryGetValue(index, out var entry) && entry.Key == name) return entry.Value;
        return _byName.TryGetValue(name, out var max) ? max : (int?)null;
    }
}
