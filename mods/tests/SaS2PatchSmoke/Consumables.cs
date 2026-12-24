using HarmonyLib;
using SaS2Resalter;

internal static partial class Program
{
    // Using an item needs a running game, so only the patch application is checked.
    private static void ConsumableCases(Harmony harmony)
    {
        Patch(harmony, typeof(ConsumableScriptPatch));
    }
}
