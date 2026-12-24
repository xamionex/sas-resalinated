using System;
using Bestiary.cosmetics;
using HarmonyLib;

namespace SaS2Resalter;

/// <summary>
/// Applies rules/charclass.json after the game builds its eight starting classes. The
/// postfix keeps the vanilla list intact when the override is missing or invalid.
/// </summary>
[HarmonyPatch]
public static class CharacterClassPatch
{
    [HarmonyPatch(typeof(ClassCatalog), nameof(ClassCatalog.Init))]
    [HarmonyPostfix]
    private static void InitPostfix()
    {
        try
        {
            CharacterClassLibrary.Apply();
        }
        catch (Exception ex)
        {
            Plugin.Instance.Log.LogWarning(
                "[CharClass] Apply failed, keeping vanilla classes: " + ex.Message
            );
        }
    }
}
