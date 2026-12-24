using System.Collections.Generic;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.player;
using ProjectMage.player.menu.levels;
using SaS2Resalter;

internal static partial class Program
{
    private static void UpgradeCases(Harmony harmony)
    {
        var sword = Blank<LootDef>();
        sword.name = "test_sword";
        sword.type = 1;
        sword.flags = new List<int>();
        var ore = Blank<LootDef>();
        ore.name = "test_ore";
        LootCatalog.lootDef = new List<LootDef> { sword, ore };
        var vanilla = LevelEnhance.GetLootStr(sword, 0);

        Patch(harmony, typeof(UpgradePatch));
        Patch(harmony, typeof(UpgradePatch.CallerPatch));
        var item = Blank<PlayerItem>();
        item.lootIdx = 0;
        int Count()
        {
            AccessTools.Method(typeof(UpgradePatch), "Track").Invoke(null, new object[] { item });
            return (int)AccessTools.Method(typeof(UpgradePatch), "MatCount").Invoke(null, new object[] { 0 });
        }

        Write("rules/lootupgrades.json", "{\"groups\":{\"g\":{\"materials\":[{\"name\":\"test_ore\",\"req_count\":7}],\"items\":[\"test_sword\"]}}}");
        Check(LootCatalog.GetLootIdxOrNegative("test_ore") >= 0, "test material resolves");
        Check(LevelEnhance.GetLootStr(sword, 0) == "test_ore", "custom upgrade material");
        Check(Count() == 7, "custom material count (all four callers patched)");
        var blank = "{\"name\":\"\",\"req_count\":0}";
        var ten = blank + "," + string.Join(",", System.Linq.Enumerable.Repeat(blank, 8)) + ",{\"name\":\"test_ore\",\"req_count\":7}";
        Write("rules/lootupgrades.json", "{\"groups\":{\"g\":{\"materials\":[" + ten + "," + blank + "," + blank + "],\"items\":[\"test_sword\"]}}}");
        Check(LevelEnhance.GetLootStr(sword, 11) == "test_ore", "a blank level above +10 repeats the last material");
        Check((int)AccessTools.Method(typeof(UpgradePatch), "MaxUpgrade").Invoke(null, new object[] { item }) == 12, "upgrade limit of 12");
        var listed = PatchProcessor.GetCurrentInstructions(AccessTools.Method(typeof(LevelEnhance), nameof(LevelEnhance.CreateList)));
        Check(listed.Exists(i => i.Calls(AccessTools.Method(typeof(UpgradePatch), "MaxUpgrade"))), "upgrade list uses the limit");
        var equipment = Blank<PlayerEquipment>();
        var scaled = AccessTools.Method(typeof(PlayerEquipment), "GetScaledGearUpgrade");
        int Scaled(int upgrade, int cap)
        {
            equipment.maxScaledUpgrade = cap;
            return (int)scaled.Invoke(equipment, new object[] { upgrade });
        }
        Check(Scaled(12, 10) == 12 && Scaled(40, 10) == 12, "gear above +10 counts up to the limit");
        Check(Scaled(12, 4) == 4 && Scaled(3, 10) == 3, "online scaling still applies");
        Delete("rules/lootupgrades.json");
        Check(Scaled(12, 10) == 10, "vanilla limit restored");
        Check(LevelEnhance.GetLootStr(sword, 0) == vanilla && Count() == 1, "vanilla material and count restored");
    }
}
