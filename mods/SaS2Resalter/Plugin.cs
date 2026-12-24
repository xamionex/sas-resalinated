using BepInEx;
using BepInEx.NET.Common;
using HarmonyLib;

namespace SaS2Resalter;

[BepInPlugin(PluginInfo.PluginGuid, PluginInfo.PluginName, PluginInfo.PluginVersion)]
public class Plugin : BasePlugin
{
    internal static Plugin Instance;
    internal static string CustomLootPath;
    internal static string CustomMonstersPath;
    internal static string CustomDialogPath;
    internal static bool PendingLootReload;
    internal static bool PendingMonsterReload;
    internal static bool PendingDialogReload;
    internal static bool PendingHazeburntReload;
    internal static bool PendingSkillTreeReload;
    internal static bool PendingClassReload;

    public override void Load()
    {
        Instance = this;

        // Set up the runtime-reload watcher
        RuntimeReloadPatch.Init();
        SpellScriptLibrary.Configure(
            System.IO.Path.Combine(Paths.ConfigPath, "amione.SaS2Resalter"),
            msg => Instance.Log.LogInfo(msg)
        );
        SpellAssetLibrary.Configure(
            System.IO.Path.Combine(Paths.ConfigPath, "amione.SaS2Resalter"),
            msg => Instance.Log.LogInfo(msg)
        );
        SidecarConfigLoader.Configure(
            System.IO.Path.Combine(Paths.ConfigPath, "amione.SaS2Resalter"),
            msg => Instance.Log.LogWarning(msg)
        );
        CharacterClassLibrary.Configure(
            System.IO.Path.Combine(Paths.ConfigPath, "amione.SaS2Resalter"),
            msg => Instance.Log.LogInfo(msg)
        );

        RuleStore.Log = msg => Instance.Log.LogInfo(msg);
        CustomTextureRegistry.TexturesDir =
            System.IO.Path.Combine(Paths.ConfigPath, "amione.SaS2Resalter", "textures");
        RuleStore.Refresh();

        var harmony = new Harmony(PluginInfo.PluginGuid);
        harmony.PatchAll();
        Instance.Log.LogInfo($"{PluginInfo.PluginName} v{PluginInfo.PluginVersion} loaded.");
    }
}