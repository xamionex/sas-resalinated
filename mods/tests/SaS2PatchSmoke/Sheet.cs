using System;
using System.Collections.Generic;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.character;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    private static void SheetCases(Harmony harmony)
    {
        var equipment = Blank<PlayerEquipment>();
        equipment.equippedItem = new int[32];
        for (var i = 0; i < equipment.equippedItem.Length; i++) equipment.equippedItem[i] = -1;
        equipment.invItem = new List<PlayerItem>();
        var player = Blank<Player>();
        player.upgrades = Blank<PlayerUpgrades>();
        player.equipment = equipment;
        AccessTools.Field(typeof(PlayerEquipment), "p").SetValue(equipment, player);
        var stats = Blank<PlayerStats>();
        AccessTools.Field(typeof(PlayerStats), "p").SetValue(stats, player);
        stats.stat = new[] { 50, 50, 50, 5, 5, 50, 50, 50, 50 };
        stats.scaledStat = new int[9];
        stats.level = 10;

        var item = Blank<LootDef>();
        item.type = 1;
        item.cost = 100f;
        item.flags = new List<int>();

        float Stat(string method, params object[] args) => (float)Call(stats, typeof(PlayerStats), method, args);
        float[] Values() => new[]
        {
            Stat("GetMaxHP", false),
            Stat("GetMaxStamina", false),
            Stat("GetMaxMP", false),
            Stat("GetCarryCapacity"),
            Stat("GetSoftCappedStat", 0, false),
            Stat("GetSoftCappedStat", 0, 40, false),
            item.GetSellValue()
        };

        var vanilla = Values();
        Patch(harmony, typeof(PlayerStatsPatch));
        Patch(harmony, typeof(PlayerMovementPatch));
        Patch(harmony, typeof(PlayerMovementPatch.RunSpeedPatch));
        Patch(harmony, typeof(PlayerLossPatch));
        Check(Same(vanilla, Values()), "patched methods match vanilla without a sheet");

        Write("rules/charactersheet.json", "{\"groups\":{\"charStats\":{\"health\":183,\"stamina\":162,\"focus\":110,\"equipload\":114}," +
            "\"scalingRules\":{\"healthPerVit\":4,\"Stats_Softcap\":20,\"Stats_SoftcapRatio\":0.5},\"shop\":{\"SellRatio\":0.25}," +
            "\"deathRespawn\":{\"Death_XPLossRatio\":0.5}}}");
        var custom = Values();
        // Vitality 50 is softcapped to 35 and will 5 stays 5.
        Check(custom[0] == 183f + 35f * 4f + 10f, "health " + custom[0]);
        Check(custom[1] == 162f + 5f, "stamina " + custom[1]);
        Check(custom[2] == 110f + 35f, "focus " + custom[2]);
        Check(custom[3] == 114f + 5f, "load " + custom[3]);
        Check(custom[4] == 35f, "softcap " + custom[4]);
        Check(custom[5] == 45f, "weapon softcap ratio " + custom[5]);
        Check(custom[6] == 25f, "sell value " + custom[6]);
        Delete("rules/charactersheet.json");
        Check(Same(vanilla, Values()), "vanilla values restored");

        var type = typeof(PlayerMovementPatch);
        var monster = Blank<Character>();
        monster.playerIdx = -1;
        var hero = Blank<Character>();
        hero.playerIdx = 0;
        Write("rules/charactersheet.json", "{\"groups\":{\"stamina\":{\"Regen\":70},\"mobility\":{\"RunSpeed_BaseSpeed\":900},\"parry\":{\"Parry_Window\":0.5}}}");
        float Regen(Character c) => (float)AccessTools.Method(type, "Regen").Invoke(null, new object[] { c });
        float Speed(Character c) => (float)AccessTools.Method(type, "RunSpeed").Invoke(null, new object[] { 450f, c });
        Check(Regen(hero) == 70f && Regen(monster) == 35f, "stamina regen is player only");
        Check(Speed(hero) == 900f && Speed(monster) == 450f, "run speed is player only");
        Delete("rules/charactersheet.json");
    }

    private static bool Same(float[] a, float[] b)
    {
        for (var i = 0; i < a.Length; i++)
        {
            if (Math.Abs(a[i] - b[i]) > 0.001f) return false;
        }
        return true;
    }
}
