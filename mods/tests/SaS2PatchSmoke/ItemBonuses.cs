using HarmonyLib;
using LootHero.loot;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    private static void ItemBonusCases(Harmony harmony)
    {
        Patch(harmony, typeof(ItemBonusPatch));
        var catalog = LootCatalog.lootDef;
        LootCatalog.lootDef = new System.Collections.Generic.List<LootDef>();
        foreach (var name in new[] { "helm", "blade", "spare" })
        {
            var def = Blank<LootDef>();
            def.name = name;
            def.type = name == "helm" ? 0 : 1;
            def.flags = new System.Collections.Generic.List<int>();
            LootCatalog.lootDef.Add(def);
        }

        var player = Blank<Player>();
        var stats = Blank<PlayerStats>();
        stats.stat = new[] { 11, 12, 13, 14, 15, 16, 17, 18, 19 };
        stats.level = 30;
        AccessTools.Field(typeof(PlayerStats), "p").SetValue(stats, player);
        player.charIdx = -1;
        player.stats = stats;
        player.upgrades = Blank<PlayerUpgrades>();
        var equipment = Blank<PlayerEquipment>();
        AccessTools.Field(typeof(PlayerEquipment), "p").SetValue(equipment, player);
        player.equipment = equipment;
        equipment.invItem = new System.Collections.Generic.List<PlayerItem>();
        for (var i = 0; i < 3; i++)
        {
            var item = Blank<PlayerItem>();
            item.lootIdx = i;
            equipment.invItem.Add(item);
        }

        equipment.equippedItem = new int[31];
        for (var i = 0; i < 31; i++) equipment.equippedItem[i] = -1;
        equipment.equippedItem[0] = 0;
        equipment.equippedItem[4] = 1;
        equipment.equippedItem[5] = 2;

        float Stat(int field) => (float)Call(equipment, typeof(PlayerEquipment), "GetArtifactVal", field);
        float Load() => (float)Call(stats, typeof(PlayerStats), "GetCarryCapacity");
        var vanillaLoad = Load();
        Check(Stat(13) == 0f, "no file is vanilla");
        Write("item_ext.json",
            "{\"schema_version\":1,\"items\":{\"helm\":{\"affixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"lvl\"},{\"eid\":\"ADD_EQUIP_LOAD\",\"value\":\"2\"}]}," +
            "\"blade\":{\"affixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"7\"}]},\"spare\":{\"affixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"1000\"}]}}}");
        Check(Stat(13) == 37f, "armor and weapon in hand count, the other weapon does not " + Stat(13));
        Check(Load() == vanillaLoad + 2f, "equip load bonus " + Load());
        Delete("item_ext.json");
        Check(Stat(13) == 0f && Load() == vanillaLoad, "vanilla restored");
        LootCatalog.lootDef = catalog;
    }
}
