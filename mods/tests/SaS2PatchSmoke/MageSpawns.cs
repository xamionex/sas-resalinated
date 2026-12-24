using System;
using System.Collections.Generic;
using System.IO;
using Bestiary.monsters;
using Chronicler.missions;
using HarmonyLib;
using ProjectMage.Monsters;
using SaS2Resalter;

internal static partial class Program
{
    private static void MageSpawnCases(Harmony harmony)
    {
        Patch(harmony, typeof(MageSpawnPatch));
        var logs = "";
        var log = RuleStore.Log;
        RuleStore.Log = m => { logs += m + "\n"; log(m); };
        var missions = Path.Combine(Environment.GetEnvironmentVariable("MONO_PATH"), "Missions/data/missions.zms");
        using (var reader = new BinaryReader(File.OpenRead(missions))) MissionCatalog.Read(reader);
        // The monster reader needs the loaded animations, so only the names and mage flags are set up here.
        MonsterCatalog.monsterDef = new List<MonsterDef>();
        MonsterCatalog.indexLookup = new Dictionary<string, int>();
        foreach (var name in new[] { "dracomancer", "umbramancer", "cat" })
        {
            var def = Blank<MonsterDef>();
            def.name = name;
            def.type = 1;
            def.gameMonster = Blank<GameMonster>();
            def.gameMonster.mage = name != "cat";
            MonsterCatalog.indexLookup[name] = MonsterCatalog.monsterDef.Count;
            MonsterCatalog.monsterDef.Add(def);
        }

        Mission Find(string name) => MissionCatalog.mission.Find(m => m.name == name);
        string Original(MissionTarget t) => (string)typeof(MageSpawnPatch).GetMethod("Original", All).Invoke(null, new object[] { t });
        var village = Find("w_village");
        var hunt = Find("m_pyro");
        var vanillaTitle = hunt.GetTitle(0);
        var vanillaFlags = village.target[0].targetFlags.Count;

        Write("rules/magespawns.json", "{\"schema_version\":1,\"missions\":{\"w_village\":{\"targets\":{"
            + "\"0\":{\"mage\":\"dracomancer\",\"tier\":7,\"ambush_rage\":true},\"1\":{\"off\":true},\"2\":{\"mage\":\"no_such_mage\"},\"3\":{\"mage\":\"cat\"}}},"
            + "\"m_pyro\":{\"title\":\"New Hunt\",\"targets\":{\"0\":{\"mage\":\"umbramancer\",\"objective\":\"Hunt it\",\"off\":false},\"1\":{\"off\":true}}},"
            + "\"m_hydro\":{\"targets\":{\"0\":{\"off\":true}}}}}");
        Check(village.target[0].target == "dracomancer" && village.target[0].targetChallengeAdjust == 7, "roaming mage and tier replaced");
        Check(village.target[0].targetFlags.Contains(22), "ambush flag added");
        Check(village.target[5].target == "pyromancer", "other slots of the same mage kept");
        Check(village.target[1].target == "", "roaming slot turned off");
        Check(village.target[2].target == "hydromancer" && village.target[3].target == "venomancer", "unknown and non mage names keep vanilla");
        Check(hunt.target[0].target == "umbramancer" && hunt.GetTitle(0) == "New Hunt" && hunt.target[0].title[0] == "Hunt it", "hunt mage and text replaced");
        Check(hunt.target[1].target == "", "extra hunt mage turned off");
        Check(Find("m_hydro").target[0].target == "hydromancer", "main hunt target cannot be turned off");
        Check(Original(village.target[0]) == "pyromancer", "vanilla name kept for hunt progress");
        Check(Original(new Mission(hunt).target[0]) == "pyromancer", "copies keep the vanilla name");
        Delete("rules/magespawns.json");
        Check(village.target[0].target == "pyromancer" && village.target[0].targetChallengeAdjust == 0
            && village.target[0].targetFlags.Count == vanillaFlags && village.target[1].target == "cryomancer", "vanilla roaming mages restored");
        Check(hunt.GetTitle(0) == vanillaTitle && hunt.target[0].target == "pyromancer", "vanilla hunt restored");
        Check(!logs.Contains("looks different"), "progress transpilers matched");
        RuleStore.Log = log;
    }
}
