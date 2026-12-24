using SaS2Resalter;

internal static partial class Program
{
    private static void SkillRankTests()
    {
        var rules = SkillRankRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"nodes\":{\"str\":{\"max_level\":8},\"str@3\":{\"max_level\":2},\"zero\":{\"max_level\":0},\"none\":{}}}")));
        Check(rules.Max("str", 1) == 8, "name key");
        Check(rules.Max("str", 3) == 2, "name@index wins");
        Check(rules.Max("other", 3) == null, "index entry needs the same name");
        Check(rules.Max("zero", 0) == null && rules.Max("none", 0) == null, "no override");
    }
}
