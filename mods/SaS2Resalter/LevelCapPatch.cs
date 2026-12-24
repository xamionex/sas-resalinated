using HarmonyLib;
using ProjectMage.player.menu;
using ProjectMage.player.menu.levels;

namespace SaS2Resalter;

/// <summary>Stops the level up screens at the max level of the character sheet. The game's own limit is 999.</summary>
[HarmonyPatch]
public static class LevelCapPatch
{
    private const string Field = "levelRules.MaxLevel";

    private static readonly AccessTools.FieldRef<LevelLevelUp, int> Chosen =
        AccessTools.FieldRefAccess<LevelLevelUp, int>("newLevel");

    private static readonly AccessTools.FieldRef<LevelLevelUpOnly, int> ChosenOnly =
        AccessTools.FieldRefAccess<LevelLevelUpOnly, int>("newLevel");

    [HarmonyPatch(typeof(LevelLevelUp), "UpdateKeys")]
    [HarmonyPrefix]
    private static void LevelUp(LevelLevelUp __instance) => Block(__instance, Chosen(__instance));

    [HarmonyPatch(typeof(LevelLevelUpOnly), "UpdateKeys")]
    [HarmonyPrefix]
    private static void LevelUpOnly(LevelLevelUpOnly __instance) => Block(__instance, ChosenOnly(__instance));

    private static void Block(LevelBase screen, int level)
    {
        var cap = RuleStore.SheetValue(Field, 999f);
        if (cap >= 999f) return;
        var player = PlayerRef(screen);
        if (player?.keys != null && level >= cap) player.keys.keyRight = false;
    }

    private static readonly AccessTools.FieldRef<LevelBase, ProjectMage.player.Player> PlayerRef =
        AccessTools.FieldRefAccess<LevelBase, ProjectMage.player.Player>("player");
}
