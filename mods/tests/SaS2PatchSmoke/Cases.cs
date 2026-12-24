using System;
using HarmonyLib;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    private static void Run(Harmony harmony)
    {
        Patch(harmony, typeof(RuleStore));
        LetterCases(harmony);
        UpgradeCases(harmony);
        WeaponClassCases(harmony);
        SheetCases(harmony);
        GlobalCases(harmony);
        BoostCases(harmony);
        TextureCases(harmony);
        SkillRankCases(harmony);
        ConsumableCases(harmony);
        ItemBonusCases(harmony);
        ItemTriggerCases(harmony);
        ProjectileMemberCases();
        MageSpawnCases(harmony);
        GauntletCases(harmony);
    }

    private static void LetterCases(Harmony harmony)
    {
        Patch(harmony, typeof(LetterScalingPatch));
        var item = Blank<PlayerItem>();
        string Letter(float scaling) => (string)Call(item, typeof(PlayerItem), "ScalingToString", scaling, 1);
        Check(Letter(4.3f) == "S", "vanilla S at 4.3");
        Write("rules/letterscaling.json", "{\"schema_version\":1,\"entries\":{\"S_Tier\":9}}");
        Check(Letter(4.3f) == "A", "custom S=9 gives A at 4.3");
        Delete("rules/letterscaling.json");
        Check(Letter(4.3f) == "S", "vanilla restored");
    }
}
