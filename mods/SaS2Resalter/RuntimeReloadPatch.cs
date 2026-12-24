using System.IO;
using Bestiary.cosmetics;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectMage;
using ProjectMage.gamestate;

namespace SaS2Resalter;

public static class RuntimeReloadPatch
{
    private static FileSystemWatcher _lootWatcher;
    private static FileSystemWatcher _monsterWatcher;
    private static FileSystemWatcher _dialogWatcher;
    private static FileSystemWatcher _hazeburntSpawnWatcher;
    private static FileSystemWatcher _skillTreeWatcher;
    private static FileSystemWatcher _characterClassWatcher;

    public static void Init()
    {
        var configDir = Path.GetDirectoryName(Plugin.Instance.Config.ConfigFilePath);
        if (string.IsNullOrEmpty(configDir))
            return;

        Plugin.Instance.Log.LogInfo($"Loading and Watching {Path.Combine(configDir, "amione.SaS2Resalter")}");

        var dataDir = Path.Combine(configDir, "amione.SaS2Resalter");
        Plugin.CustomLootPath = Path.Combine(dataDir, "loot.zls");
        Plugin.CustomMonstersPath = Path.Combine(dataDir, "monsters.zms");
        Plugin.CustomDialogPath = Path.Combine(dataDir, "Dialog", "data", "dialog.zdx");

        // Ensure the directory exists so the watcher can be created
        Directory.CreateDirectory(dataDir);

        // Watch the directory for loot.zls changes
        _lootWatcher = new FileSystemWatcher(dataDir, "loot.zls")
        {
            NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
            EnableRaisingEvents = true
        };
        _lootWatcher.Changed += (_, _) => Plugin.PendingLootReload = true;
        _lootWatcher.Created += (_, _) => Plugin.PendingLootReload = true;

        // Watch the directory for monsters.zms changes
        _monsterWatcher = new FileSystemWatcher(dataDir, "monsters.zms")
        {
            NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
            EnableRaisingEvents = true
        };
        _monsterWatcher.Changed += (_, _) => Plugin.PendingMonsterReload = true;
        _monsterWatcher.Created += (_, _) => Plugin.PendingMonsterReload = true;

        // Watch the dialog override directory for dialog.zdx changes
        var dialogDir = Path.Combine(dataDir, "Dialog", "data");
        Directory.CreateDirectory(dialogDir);
        _dialogWatcher = new FileSystemWatcher(dialogDir, "dialog.zdx")
        {
            NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
            EnableRaisingEvents = true
        };
        _dialogWatcher.Changed += (_, _) => Plugin.PendingDialogReload = true;
        _dialogWatcher.Created += (_, _) => Plugin.PendingDialogReload = true;

        Plugin.Instance.Log.LogInfo($"Watching {dataDir} for catalog changes.");

        // Watch the hazeburnt spawn pools so they can be re-applied without restarting.
        _hazeburntSpawnWatcher = new FileSystemWatcher(dataDir, "hazeburnt_spawns.json")
        {
            NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
            EnableRaisingEvents = true
        };
        _hazeburntSpawnWatcher.Changed += (_, _) => Plugin.PendingHazeburntReload = true;
        _hazeburntSpawnWatcher.Created += (_, _) => Plugin.PendingHazeburntReload = true;

        // Watch the custom skill tree override so preset Apply reloads without a restart.
        var skillTreeDir = Path.Combine(dataDir, "SkillTree", "data");
        Directory.CreateDirectory(skillTreeDir);
        _skillTreeWatcher = new FileSystemWatcher(skillTreeDir, "skilltree.zsx")
        {
            NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
            EnableRaisingEvents = true
        };
        _skillTreeWatcher.Changed += (_, _) => Plugin.PendingSkillTreeReload = true;
        _skillTreeWatcher.Created += (_, _) => Plugin.PendingSkillTreeReload = true;
        _skillTreeWatcher.Deleted += (_, _) => Plugin.PendingSkillTreeReload = true;
        _skillTreeWatcher.Renamed += (_, _) => Plugin.PendingSkillTreeReload = true;

        // Watch the custom character class override.
        var rulesDir = Path.Combine(dataDir, "rules");
        Directory.CreateDirectory(rulesDir);
        _characterClassWatcher = new FileSystemWatcher(rulesDir, "charclass.json")
        {
            NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
            EnableRaisingEvents = true
        };
        _characterClassWatcher.Changed += (_, _) => Plugin.PendingClassReload = true;
        _characterClassWatcher.Created += (_, _) => Plugin.PendingClassReload = true;
        _characterClassWatcher.Deleted += (_, _) => Plugin.PendingClassReload = true;
        _characterClassWatcher.Renamed += (_, _) => Plugin.PendingClassReload = true;
    }

    [HarmonyPatch(typeof(Game1), "Update", typeof(GameTime))]
    [HarmonyPostfix]
    private static void Game1UpdatePostfix()
    {
        if (!Plugin.PendingLootReload && !Plugin.PendingMonsterReload && !Plugin.PendingDialogReload &&
            !Plugin.PendingHazeburntReload && !Plugin.PendingSkillTreeReload &&
            !Plugin.PendingClassReload) return;

        // Only reload when no mission is active
        var session = GameSessionMgr.gameSession;
        if (session is { activeMission: >= 0 }) return;

        // Loot reload
        if (Plugin.PendingLootReload)
        {
            Plugin.PendingLootReload = false;
            if (File.Exists(Plugin.CustomLootPath))
            {
                try
                {
                    LoadPatch.ApplyCustomLoot();
                    Plugin.Instance.Log.LogInfo("Loot catalog hot-reloaded.");
                }
                catch (System.Exception ex)
                {
                    Plugin.Instance.Log.LogError($"Hot-reload loot failed: {ex}");
                }
            }
        }

        // Monster reload
        if (Plugin.PendingMonsterReload)
        {
            Plugin.PendingMonsterReload = false;
            if (!File.Exists(Plugin.CustomMonstersPath)) return;
            try
            {
                MonsterLoadPatch.ApplyCustomMonsters(Plugin.CustomMonstersPath);
                Plugin.Instance.Log.LogInfo("Monster catalog hot-reloaded.");
            }
            catch (System.Exception ex)
            {
                Plugin.Instance.Log.LogError($"Hot-reload monsters failed: {ex}");
            }
        }

        // Dialog reload: re-read the dialog catalog (merchant shop scripts).
        if (Plugin.PendingDialogReload)
        {
            Plugin.PendingDialogReload = false;
            if (!File.Exists(Plugin.CustomDialogPath)) return;
            try
            {
                DialogOverridePatch.ReloadDialog();
                Plugin.Instance.Log.LogInfo("Dialog catalog hot-reloaded.");
            }
            catch (System.Exception ex)
            {
                Plugin.Instance.Log.LogError($"Hot-reload dialog failed: {ex}");
            }
        }

        // Character classes: rebuild the class list from the override or fall back to vanilla.
        if (Plugin.PendingClassReload)
        {
            Plugin.PendingClassReload = false;
            var oldClasses = ClassCatalog.cosmeticClass;
            try
            {
                ClassCatalog.Init();
                Plugin.Instance.Log.LogInfo("Character classes hot-reloaded.");
            }
            catch (System.Exception ex)
            {
                ClassCatalog.cosmeticClass = oldClasses;
                Plugin.Instance.Log.LogError($"Hot-reload character classes failed: {ex}");
            }
        }

        // Skill tree: reload the loader override or fall back to the game file.
        if (Plugin.PendingSkillTreeReload)
        {
            Plugin.PendingSkillTreeReload = false;
            SkillTreeOverridePatch.Reload();
        }

        // Hazeburnt spawn pools: rebuild the per-area lists from the config.
        if (Plugin.PendingHazeburntReload)
        {
            Plugin.PendingHazeburntReload = false;
            try
            {
                GameSessionMgr.gameSession?.hazeburntMgr?.PopulateHazeburntMonsters();
                Plugin.Instance.Log.LogInfo("Hazeburnt spawn pools hot-reloaded.");
            }
            catch (System.Exception ex)
            {
                Plugin.Instance.Log.LogError($"Hot-reload hazeburnt spawns failed: {ex}");
            }
        }
    }

    /// <summary>Allow other code to schedule a reload on the next safe frame.</summary>
    public static void TriggerLootReload() => Plugin.PendingLootReload = true;

    public static void TriggerMonsterReload() => Plugin.PendingMonsterReload = true;

    public static void TriggerDialogReload() => Plugin.PendingDialogReload = true;

    public static void TriggerHazeburntSpawnReload() => Plugin.PendingHazeburntReload = true;

    public static void TriggerSkillTreeReload() => Plugin.PendingSkillTreeReload = true;
}