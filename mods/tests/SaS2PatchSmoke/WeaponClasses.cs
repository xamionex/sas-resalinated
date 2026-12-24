using System.Collections.Generic;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    private static void WeaponClassCases(Harmony harmony)
    {
        var equipment = Blank<PlayerEquipment>();
        equipment.equippedItem = new int[32];
        for (var i = 0; i < equipment.equippedItem.Length; i++) equipment.equippedItem[i] = -1;
        equipment.invItem = new List<PlayerItem>();
        var player = Blank<Player>();
        player.upgrades = Blank<PlayerUpgrades>();
        AccessTools.Field(typeof(PlayerEquipment), "p").SetValue(equipment, player);
        float Poise() => (float)Call(equipment, typeof(PlayerEquipment), "GetMeleeAtkPoise");
        float Stamina() => (float)Call(equipment, typeof(PlayerEquipment), "GetEquipmentStamina");
        float Ranged() => (float)Call(equipment, typeof(PlayerEquipment), "GetRangedStamina");

        Check(Stamina() == 6f && Ranged() == 5f, "vanilla unarmed stamina");
        Patch(harmony, typeof(WeaponClassPatch));

        var katana = Blank<LootDef>();
        katana.name = "test_katana";
        katana.type = 1;
        katana.subType = 9;
        katana.flags = new List<int>();
        var bow = Blank<LootDef>();
        bow.name = "test_bow";
        bow.type = 2;
        bow.subType = 3;
        LootCatalog.lootDef = new List<LootDef> { katana, bow };
        var sword = Blank<PlayerItem>();
        sword.lootIdx = 0;
        var ranged = Blank<PlayerItem>();
        ranged.lootIdx = 1;
        equipment.invItem.Add(sword);
        equipment.invItem.Add(ranged);
        equipment.equippedItem[equipment.GetWeaponSlotIdx()] = 0;
        equipment.equippedItem[6] = 1;
        Check(Stamina() == 9f && Ranged() == 8f, "vanilla katana and longbow stamina");

        Check(Poise() == 8f, "vanilla katana poise");

        Write("rules/weaponclasses.json", "{\"weapons\":{\"9\":{\"stamina_cost\":33,\"poise_damage\":20}},\"ranged\":{\"3\":{\"stamina_cost\":44}}}");
        Check(Stamina() == 33f && Ranged() == 44f, "custom stamina");
        Check(Poise() == 20f, "custom katana poise");
        katana.flags.Add(46);
        Check(System.Math.Abs(Poise() - 24f) < 0.001f, "weapon poise flag still multiplies");
        katana.flags.Clear();
        Delete("rules/weaponclasses.json");
        Check(Stamina() == 9f && Ranged() == 8f && Poise() == 8f, "vanilla values restored");
    }
}
