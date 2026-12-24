using System;
using System.IO;
using System.Linq;
using System.Reflection;
using BepInEx;
using BepInEx.NET.Common;
using HarmonyLib;
using ProjectTower;

namespace SaS1Resalter
{
    [BepInPlugin(PluginInfo.PluginGuid, PluginInfo.PluginName, PluginInfo.PluginVersion)]
    public class Plugin : BasePlugin
    {
        internal static Plugin Instance;
        internal static string OverrideRoot;

        internal static bool PendingLootReload;
        internal static bool PendingMonsterReload;
        internal static bool PendingDialogReload;
        internal static bool PendingSkillTreeReload;
        internal static bool PendingClassReload;
        internal static bool PendingCreedReload;
        internal static bool PendingLetterScalingReload;
        internal static bool PendingLootUpgradesReload;
        internal static bool PendingCharacterSheetReload;
        internal static bool PendingGlobalsReload;
        internal static bool PendingHitTableReload;

        public override void Load()
        {
            Instance = this;
            OverrideRoot = Path.Combine(Paths.ConfigPath, "amione.SaS1Resalter");
            Directory.CreateDirectory(OverrideRoot);

            SidecarConfigLoader.Configure(OverrideRoot, msg => Instance.Log.LogWarning(msg));
            RulesLibrary.Configure(OverrideRoot, msg => Instance.Log.LogWarning(msg));
            LetterScalingLibrary.Reload();
            LootUpgradesLibrary.Reload();
            UpgradeRules.Init();
            RuntimeReloadPatch.Init();
            SpellScriptLibrary.Configure(OverrideRoot, msg => Instance.Log.LogInfo(msg));
            SpellAssetLibrary.Configure(OverrideRoot, msg => Instance.Log.LogInfo(msg));
            SkillTreeExtLibrary.Configure(OverrideRoot, msg => Instance.Log.LogInfo(msg));
            CharacterClassLibrary.Configure(OverrideRoot, msg => Instance.Log.LogInfo(msg));
            ActionEffectLibrary.Configure(OverrideRoot, msg => Instance.Log.LogWarning(msg));
            AffixLibrary.Configure(OverrideRoot, msg => Instance.Log.LogWarning(msg));

            HarmonyInstance.PatchAll();
            VerifyPatch(typeof(Game1), "Update", "postfix");

            Log.LogInfo(PluginInfo.PluginName + " v" + PluginInfo.PluginVersion + " loaded.");
            Log.LogInfo("Override root: " + OverrideRoot);
        }

        private void VerifyPatch(Type type, string methodName, string kind)
        {
            MethodBase method = AccessTools.Method(type, methodName);
            Patches info = method == null ? null : Harmony.GetPatchInfo(method);
            int count = 0;
            if (info != null)
            {
                switch (kind)
                {
                    case "prefix":
                        count = info.Prefixes.Count(p => p.owner == HarmonyInstance.Id);
                        break;
                    case "postfix":
                        count = info.Postfixes.Count(p => p.owner == HarmonyInstance.Id);
                        break;
                    case "finalizer":
                        count = info.Finalizers.Count(p => p.owner == HarmonyInstance.Id);
                        break;
                    case "transpiler":
                        count = info.Transpilers.Count(p => p.owner == HarmonyInstance.Id);
                        break;
                }
            }

            if (count > 0)
                Log.LogInfo("[Resalter] " + type.Name + "." + methodName + " " + kind + " active.");
            else
                Log.LogWarning("[Resalter] " + type.Name + "." + methodName + " " + kind + " NOT active.");
        }

        public override bool Unload()
        {
            HarmonyInstance.UnpatchSelf();
            return true;
        }
    }
}
