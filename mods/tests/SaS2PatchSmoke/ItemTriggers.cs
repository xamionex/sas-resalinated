using Chronicler.skilltree;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.character;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    private static void ItemTriggerCases(Harmony harmony)
    {
        Patch(harmony, typeof(ItemTriggerPatch));
        Patch(harmony, typeof(DamageVariationPatch));
        Patch(harmony, typeof(WeaponStatsPatch));
        Patch(harmony, typeof(LevelCapPatch));
        Patch(harmony, typeof(AttackSlidePatch));
        Patch(harmony, typeof(ItemBuffs));
        Patch(harmony, typeof(ProjectilePatch));
        Patch(harmony, typeof(ProjectilePatch.SpriteScale));
        var catalog = LootCatalog.lootDef;
        var players = PlayerMgr.player;
        var helm = Blank<LootDef>();
        helm.name = "helm";
        helm.flags = new System.Collections.Generic.List<int>();
        LootCatalog.lootDef = new System.Collections.Generic.List<LootDef> { helm };

        var player = Blank<Player>();
        player.isLocal = true;
        player.charIdx = -1;
        var stats = Blank<PlayerStats>();
        stats.stat = new int[9];
        player.stats = stats;
        var equipment = Blank<PlayerEquipment>();
        AccessTools.Field(typeof(PlayerEquipment), "p").SetValue(equipment, player);
        player.equipment = equipment;
        var item = Blank<PlayerItem>();
        item.lootIdx = 0;
        equipment.invItem = new System.Collections.Generic.List<PlayerItem> { item };
        equipment.equippedItem = new int[31];
        for (var i = 0; i < 31; i++) equipment.equippedItem[i] = i == 0 ? 0 : -1;
        PlayerMgr.player = new[] { player };

        var killer = Blank<Character>();
        killer.playerIdx = 0;
        killer.hp = 10f;
        var monster = Blank<Character>();
        monster.playerIdx = -1;
        monster.iteration = 1;

        void Kill() => Call(null, typeof(ItemTriggerPatch), "Killed", monster, killer);

        Write("item_ext.json",
            "{\"schema_version\":1,\"items\":{\"helm\":{\"affixes\":[{\"eid\":\"ADD_SALT_KILL\",\"value\":\"5\"},{\"eid\":\"ADD_GOLD_KILL\",\"value\":\"3\"}]}}}");
        Kill();
        Kill();
        Check(stats.xp == 5 && stats.silver == 3, "a death is rewarded once " + stats.xp + " " + stats.silver);
        monster.iteration = 2;
        Kill();
        Check(stats.xp == 10, "the next spawn is rewarded again " + stats.xp);
        player.isLocal = false;
        monster.iteration = 3;
        Kill();
        Check(stats.xp == 10, "another machine's player is left alone");
        player.isLocal = true;
        Delete("item_ext.json");

        // A used consumable counts while its timer runs, then stops.
        Write("item_ext.json",
            "{\"schema_version\":1,\"items\":{\"tonic\":{\"affixes\":[{\"eid\":\"ADD_SALT_KILL\",\"value\":\"100\"}]}}}");
        ItemBuffs.Start(player, "tonic", 2f);
        monster.iteration = 4;
        Kill();
        Check(stats.xp == 110, "a running buff counts " + stats.xp);
        ItemBuffs.Tick(player, true, 3f);
        monster.iteration = 5;
        Kill();
        Check(stats.xp == 110, "an ended buff does not " + stats.xp);
        Delete("item_ext.json");

        // Character and skill tree bonuses count without any item file.
        Write("rules/charactersheet.json",
            "{\"schema_version\":1,\"groups\":{\"charAffixes\":[{\"eid\":\"ADD_SALT_KILL\",\"value\":\"1\"}]}}");
        var nodes = SkillTree.nodes;
        var node = Blank<SkillNode>();
        node.name = "str";
        SkillTree.nodes = new[] { node };
        stats.treeUnlocks = new[] { 2 };
        Write("skilltree_ext.json",
            "{\"schema_version\":1,\"nodes\":{\"str\":{\"affixes\":[{\"rank\":2,\"eid\":\"ADD_SALT_KILL\",\"value\":\"20\"}]}}}");
        monster.iteration = 6;
        Kill();
        Check(stats.xp == 131, "character and skill bonuses " + stats.xp);
        Delete("skilltree_ext.json");
        Delete("rules/charactersheet.json");
        SkillTree.nodes = nodes;
        PlayerMgr.player = players;
        LootCatalog.lootDef = catalog;
    }
}
