using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>Script bindings of spell_defs.json with the options used for consumables.</summary>
public sealed class ConsumableScriptRules
{
    public sealed class Binding
    {
        /// <summary>Run the script instead of the item's own effect.</summary>
        public bool Replace;

        /// <summary>With Replace, do not use one item up.</summary>
        public bool Keep;
    }

    private readonly Dictionary<string, Binding> _items = new();

    public static ConsumableScriptRules Parse(Dictionary<string, object> data)
    {
        var rules = new ConsumableScriptRules();
        foreach (var pair in RuleJson.RequireObject(data, "spells"))
        {
            var def = MiniJson.AsObject(pair.Value);
            if (MiniJson.Str(MiniJson.Field(def, "script_id")).Length == 0) continue;
            rules._items[pair.Key] = new Binding
            {
                Replace = MiniJson.Bool(MiniJson.Field(def, "replace_effect")),
                Keep = MiniJson.Bool(MiniJson.Field(def, "keep_item"))
            };
        }
        return rules;
    }

    public Binding For(string item)
    {
        return item != null && _items.TryGetValue(item, out var binding) ? binding : null;
    }
}
