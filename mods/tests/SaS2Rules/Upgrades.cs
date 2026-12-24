using SaS2Resalter;

internal static partial class Program
{
    private static void UpgradeTests()
    {
        var rules = UpgradeRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"groups\":{\"all\":{\"materials\":[{\"name\":\"a\",\"req_count\":4}],\"items\":[]}," +
            "\"sword\":{\"materials\":[{\"name\":\"\",\"req_count\":0},{\"name\":\"b\"}],\"items\":[\"sword\"]}," +
            "\"empty\":{\"materials\":[]}}}")));
        Check(rules.Material("axe", 0) == "a" && rules.Count("axe", 0) == 4, "global group");
        Check(rules.Material("axe", 1) == null && rules.Count("axe", 1) == 0, "level past list is vanilla");
        Check(rules.Material("sword", 0) == null && rules.Count("sword", 0) == 0, "item group wins, blank is vanilla");
        Check(rules.Material("sword", 1) == "b" && rules.Count("sword", 1) == 1, "omitted count is one");
        Check(rules.Material("axe", -1) == null, "negative level");
        Check(rules.Max("sword") == 10 && rules.HighestMax == 10, "a short group keeps the limit of the game");
        var levels = string.Join(",", new string[12]).Replace(",", "{\"name\":\"\",\"req_count\":0},") + "{\"name\":\"c\"}";
        rules = UpgradeRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"groups\":{\"long\":{\"materials\":[" + levels + "],\"items\":[\"sword\"]}}}")));
        Check(rules.Max("sword") == 12 && rules.Max("axe") == 10 && rules.HighestMax == 12, "a long group raises its items");
        Check(rules.Material("sword", 11) == "c", "material above +10");
    }
}
