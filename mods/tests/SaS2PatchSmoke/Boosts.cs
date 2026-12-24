using HarmonyLib;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    // The boost patches need BepInEx paths, so only the player keyword context runs here.
    private static void BoostCases(Harmony harmony)
    {
        var player = Blank<Player>();
        var stats = Blank<PlayerStats>();
        stats.stat = new[] { 11, 12, 13, 14, 15, 16, 17, 18, 19 };
        stats.level = 30;
        player.charIdx = -1;
        player.stats = stats;
        var context = AccessTools.Method(AccessTools.TypeByName("SaS2Resalter.BoostContext"), "For");
        Write("artifact_boosts.json", "{\"13\":{\"expression\":\"lvl + mag + luck\"}}");
        var values = context.Invoke(null, new object[] { player });
        var expressions = RuleStore.ArtifactExpressions;
        var args = new[] { 13, values, 0f };
        var ok = (bool)AccessTools.Method(typeof(BoostExpressions), "TryEvaluate").Invoke(expressions, args);
        Check(ok && (float)args[2] == 30f + 16f + 19f, "keyword context of a player " + args[2]);
        Delete("artifact_boosts.json");
        Check(RuleStore.ArtifactExpressions == null, "boost expressions removed");
    }
}
