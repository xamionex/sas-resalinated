using SaS2Resalter;

internal static partial class Program
{
    private static void ConsumableTests()
    {
        var rules = ConsumableScriptRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"spells\":{\"potion\":{\"script_id\":\"s\",\"replace_effect\":true},\"bread\":{\"script_id\":\"s\"},\"none\":{}}}")));
        Check(rules.For("potion").Replace && !rules.For("potion").Keep, "replace binding");
        Check(!rules.For("bread").Replace, "additive binding");
        Check(rules.For("none") == null && rules.For("other") == null, "unbound items");
    }
}
