using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using ProjectMage.gamestate.arenastate;
using SaS2Resalter;

internal static partial class Program
{
    /// <summary>Uses the small monster catalog of MageSpawnCases: dracomancer and umbramancer are mages, cat is not.</summary>
    private static void GauntletCases(Harmony harmony)
    {
        // The vanilla list needs a loaded player, so it is given here and only the change on top is called.
        Patch(harmony, typeof(GauntletSpawnPatch));
        var gauntlet = Blank<GauntletMgr>();
        var postfix = typeof(GauntletSpawnPatch).GetMethod("CreateList_Postfix", All);
        List<string> Run(int start = 0, int done = 0)
        {
            gauntlet.startTier = start;
            gauntlet.currentTier = start + done;
            gauntlet.monsters = new List<string> { "pyromancer", "cryomancer", "venomancer", "hydromancer" };
            postfix.Invoke(null, new object[] { gauntlet });
            return gauntlet.monsters;
        }
        void Rules(string json) => Write("rules/magespawns.json", "{\"schema_version\":1,\"gauntlet\":" + json + "}");
        string Sorted(List<string> list) => string.Join(",", list.OrderBy(n => n).ToArray());

        Check(Run().SequenceEqual(new[] { "pyromancer", "cryomancer", "venomancer", "hydromancer" }), "vanilla gauntlet untouched");
        Rules("{\"pool\":{\"pyromancer\":{\"mage\":\"dracomancer\"},\"cryomancer\":{\"off\":true},\"venomancer\":{\"mage\":\"cat\"},\"umbramancer\":{\"always\":true}},\"extra\":[\"umbramancer\",\"cat\"]}");
        Check(Sorted(Run()) == "dracomancer,hydromancer,umbramancer,umbramancer,venomancer", "replaced, off, always, extra and invalid mages");
        Check(GauntletSpawnPatch.Replaced("dracomancer") == "pyromancer" && GauntletSpawnPatch.Replaced("umbramancer") == null, "replaced mage known for minions");
        Rules("{\"pool\":{\"pyromancer\":{\"off\":true},\"cryomancer\":{\"off\":true}}}");
        Check(Run().Count == 4, "too small pool falls back to vanilla");
        Rules("{\"extra\":[\"dracomancer\"],\"tiers\":{\"5\":{\"0\":\"umbramancer\",\"4\":\"dracomancer\",\"1\":\"cat\"}}}");
        var run = Run(5);
        Check(run[0] == "umbramancer" && run[4] == "dracomancer" && run.Count(n => n == "dracomancer") == 1 && run.Count == 5, "fixed rounds without repeats");
        Check(!Run(10).Contains("umbramancer"), "other tiers stay random");
        Check(Run(5, 3)[1] == "dracomancer", "a refilled list keeps the round numbers");
        Delete("rules/magespawns.json");
        Check(Run()[0] == "pyromancer", "vanilla gauntlet restored");
    }
}
