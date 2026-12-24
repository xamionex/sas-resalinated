using System;
using System.IO;
using System.Reflection;
using DialogEdit.dialog;
using HarmonyLib;
using LootEdit.loot;
using Microsoft.Xna.Framework;
using MonsterEdit.monsters;
using ProjectTower;
using ProjectTower.gamestate;
using ProjectTower.player;
using ProjectTower.sanctuary;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    /// <summary>
    /// Watches the override folders and reloads the catalogs at the main menu. Reloading during
    /// gameplay would invalidate inventory catalog indices, so a pending reload waits for the menu.
    /// </summary>
    [HarmonyPatch]
    public static class RuntimeReloadPatch
    {
        private static FileSystemWatcher _lootWatcher;
        private static FileSystemWatcher _monsterWatcher;
        private static FileSystemWatcher _dialogWatcher;
        private static FileSystemWatcher _skillTreeWatcher;
        private static FileSystemWatcher _skillTreeExtWatcher;
        private static FileSystemWatcher _characterClassWatcher;
        private static FileSystemWatcher _creedItemsWatcher;
        private static FileSystemWatcher _letterScalingWatcher;
        private static FileSystemWatcher _lootUpgradesWatcher;
        private static FileSystemWatcher _characterSheetWatcher;
        private static FileSystemWatcher _globalsWatcher;
        private static FileSystemWatcher _hitTableWatcher;

        private static readonly Type GameModeMgrType = AccessTools.TypeByName(
            "ProjectTower.config.GameModeMgr"
        );
        private static readonly FieldInfo CurrentModeField = AccessTools.Field(
            GameModeMgrType,
            "currentMode"
        );

        private static int CurrentMode()
        {
            if (CurrentModeField == null) return 1;
            return (int)CurrentModeField.GetValue(null);
        }

        public static void Init()
        {
            try
            {
                var root = Plugin.OverrideRoot;
                var lootDir = Path.Combine(root, "loot", "data");
                var monsterDir = Path.Combine(root, "monsters", "data");
                var dialogDir = Path.Combine(root, "dialog", "data");
                Directory.CreateDirectory(lootDir);
                Directory.CreateDirectory(monsterDir);
                Directory.CreateDirectory(dialogDir);
                Directory.CreateDirectory(Path.Combine(root, "skilltree", "data", "classic"));
                Directory.CreateDirectory(Path.Combine(root, "skilltree", "data", "enhanced"));
                Directory.CreateDirectory(Path.Combine(root, "textures"));
                var rulesDir = Path.Combine(root, "rules");
                Directory.CreateDirectory(rulesDir);

                _lootWatcher = Watch(lootDir, "*.zlx",() => Plugin.PendingLootReload = true);
                _monsterWatcher = Watch(monsterDir, "*.zox", () => Plugin.PendingMonsterReload = true);
                _dialogWatcher = Watch(dialogDir, "*.zdx", () => Plugin.PendingDialogReload = true);
                _skillTreeWatcher = WatchSkillTree(root);
                _skillTreeExtWatcher = Watch(
                    root,
                    "skilltree_ext.json",
                    () => Plugin.PendingSkillTreeReload = true
                );
                _characterClassWatcher = Watch(
                    rulesDir,
                    "charclass.json",
                    () => Plugin.PendingClassReload = true
                );
                _creedItemsWatcher = Watch(
                    rulesDir,
                    "creeditems.json",
                    () => Plugin.PendingCreedReload = true
                );
                _letterScalingWatcher = Watch(
                    rulesDir,
                    "letterscaling.json",
                    () => Plugin.PendingLetterScalingReload = true
                );
                _lootUpgradesWatcher = Watch(
                    rulesDir,
                    "lootupgrades.json",
                    () => Plugin.PendingLootUpgradesReload = true
                );
                _characterSheetWatcher = Watch(
                    rulesDir,
                    "charactersheet.json",
                    () => Plugin.PendingCharacterSheetReload = true
                );
                _globalsWatcher = Watch(
                    rulesDir,
                    "globals.json",
                    () => Plugin.PendingGlobalsReload = true
                );
                _hitTableWatcher = Watch(
                    rulesDir,
                    "hitstable.json",
                    () => Plugin.PendingHitTableReload = true
                );

                Plugin.Instance.Log.LogInfo("[Reload] Watching " + root + " for catalog changes.");
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogWarning("[Reload] File watcher setup failed: " + ex.Message);
            }
        }

        private static FileSystemWatcher Watch(string directory, string filter, Action changed)
        {
            var watcher = new FileSystemWatcher(directory, filter)
            {
                NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
                IncludeSubdirectories = true,
                EnableRaisingEvents = true,
            };
            watcher.Changed += (_, __) => changed();
            watcher.Created += (_, __) => changed();
            watcher.Deleted += (_, __) => changed();
            watcher.Renamed += (_, __) => changed();
            return watcher;
        }

        private static FileSystemWatcher WatchSkillTree(string root)
        {
            // Watch the stable override root recursively and only react to skilltree .zsx files.
            // Apply replaces the loader/skilltree directory, so watching that subdirectory would
            // lose the watcher after the first Apply.
            var watcher = new FileSystemWatcher(root, "*.zsx")
            {
                NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.FileName,
                IncludeSubdirectories = true,
                EnableRaisingEvents = true,
            };
            Action<FileSystemEventArgs> handler = args =>
            {
                var path = (args.FullPath ?? "").Replace('\\', '/');
                if (path.IndexOf("/skilltree/", StringComparison.OrdinalIgnoreCase) >= 0)
                    Plugin.PendingSkillTreeReload = true;
            };
            watcher.Changed += (_, args) => handler(args);
            watcher.Created += (_, args) => handler(args);
            watcher.Deleted += (_, args) => handler(args);
            watcher.Renamed += (_, args) => handler(args);
            return watcher;
        }

        [HarmonyPatch(typeof(Game1), "Update", typeof(GameTime))]
        [HarmonyPostfix]
        private static void Game1UpdatePostfix()
        {
            if (
                !Plugin.PendingLootReload
                && !Plugin.PendingMonsterReload
                && !Plugin.PendingDialogReload
                && !Plugin.PendingSkillTreeReload
                && !Plugin.PendingClassReload
                && !Plugin.PendingCreedReload
                && !Plugin.PendingLetterScalingReload
                && !Plugin.PendingLootUpgradesReload
                && !Plugin.PendingCharacterSheetReload
                && !Plugin.PendingGlobalsReload
                && !Plugin.PendingHitTableReload
            )
                return;

            // Only reload at the main menu. Mid-game catalog edits would change catalog indices
            // under the player's inventory and save data.
            // The title menu is GAME_STATE_MENU_INTRO, GAME_STATE_MENU is reached from it through character creation.
            var state = GameStateManager.gameState;
            if (state != GameStateManager.GAME_STATE_MENU && state != GameStateManager.GAME_STATE_MENU_INTRO) return;

            if (Plugin.PendingLootReload)
            {
                Plugin.PendingLootReload = false;
                LootCategory[] oldCategory = LootCatalog.category;
                try
                {
                    LootCatalog.Init();
                    LootCatalog.ReadLoot(
                        CurrentMode() == 0 ? "/classic/loot" : "/enhanced/loot"
                    );
                    LootUpgradesLibrary.Invalidate();
                    Plugin.Instance.Log.LogInfo("[Reload] Loot catalog reloaded.");
                }
                catch (Exception ex)
                {
                    LootCatalog.category = oldCategory;
                    LootUpgradesLibrary.Invalidate();
                    Plugin.Instance.Log.LogError("[Reload] Loot reload failed: " + ex);
                }
            }

            if (Plugin.PendingCreedReload)
            {
                Plugin.PendingCreedReload = false;
                try
                {
                    Creeds.Init();
                    Plugin.Instance.Log.LogInfo("[Reload] Creed items reloaded.");
                }
                catch (Exception ex)
                {
                    Plugin.Instance.Log.LogError("[Reload] Creed items reload failed: " + ex);
                }
            }

            if (Plugin.PendingLetterScalingReload)
            {
                Plugin.PendingLetterScalingReload = false;
                try
                {
                    LetterScalingLibrary.Reload();
                    Plugin.Instance.Log.LogInfo("[Reload] Letter scaling reloaded.");
                }
                catch (Exception ex)
                {
                    Plugin.Instance.Log.LogError("[Reload] Letter scaling reload failed: " + ex);
                }
            }

            if (Plugin.PendingLootUpgradesReload)
            {
                Plugin.PendingLootUpgradesReload = false;
                try
                {
                    LootUpgradesLibrary.Reload();
                    Plugin.Instance.Log.LogInfo("[Reload] Loot upgrade groups reloaded.");
                }
                catch (Exception ex)
                {
                    Plugin.Instance.Log.LogError("[Reload] Loot upgrade groups reload failed: " + ex);
                }
            }

            if (Plugin.PendingCharacterSheetReload)
            {
                Plugin.PendingCharacterSheetReload = false;
                try
                {
                    RulesLibrary.ReloadCharacterSheet();
                    MaxLevelPatch.ApplyMaxLevelTable();
                    AffixLibrary.Invalidate();
                    Plugin.Instance.Log.LogInfo("[Reload] Character sheet rules reloaded.");
                }
                catch (Exception ex)
                {
                    Plugin.Instance.Log.LogError("[Reload] Character sheet reload failed: " + ex);
                }
            }

            if (Plugin.PendingGlobalsReload)
            {
                Plugin.PendingGlobalsReload = false;
                try
                {
                    RulesLibrary.ReloadGlobals();
                    Plugin.Instance.Log.LogInfo("[Reload] Globals rules reloaded.");
                }
                catch (Exception ex)
                {
                    Plugin.Instance.Log.LogError("[Reload] Globals reload failed: " + ex);
                }
            }

            if (Plugin.PendingHitTableReload)
            {
                Plugin.PendingHitTableReload = false;
                try
                {
                    RulesLibrary.ReloadHitTable();
                    Plugin.Instance.Log.LogInfo("[Reload] Hit table rules reloaded.");
                }
                catch (Exception ex)
                {
                    Plugin.Instance.Log.LogError("[Reload] Hit table reload failed: " + ex);
                }
            }

            if (Plugin.PendingMonsterReload)
            {
                Plugin.PendingMonsterReload = false;
                MonsterDef[] oldCatalog = MonsterCatalog.catalog;
                MonsterDef[] oldClassic = MonsterCatalog.classic;
                MonsterDef[] oldEnhanced = MonsterCatalog.enhanced;
                try
                {
                    MonsterCatalog.ReadCatalog();
                    MonsterCatalog.catalog =
                        CurrentMode() == 0
                            ? MonsterCatalog.classic
                            : MonsterCatalog.enhanced;
                    Plugin.Instance.Log.LogInfo("[Reload] Monster catalog reloaded.");
                }
                catch (Exception ex)
                {
                    MonsterCatalog.catalog = oldCatalog;
                    MonsterCatalog.classic = oldClassic;
                    MonsterCatalog.enhanced = oldEnhanced;
                    Plugin.Instance.Log.LogError("[Reload] Monster reload failed: " + ex);
                }
            }

            if (Plugin.PendingDialogReload)
            {
                Plugin.PendingDialogReload = false;
                NPCDialog[] oldDialog = DialogMgr.dialogList;
                NPCDialog[] oldClassic = DialogMgr.classicDialog;
                NPCDialog[] oldEnhanced = DialogMgr.enhancedDialog;
                try
                {
                    DialogMgr.ReadMaster();
                    DialogMgr.dialogList =
                        CurrentMode() == 0
                            ? DialogMgr.classicDialog
                            : DialogMgr.enhancedDialog;
                    Plugin.Instance.Log.LogInfo("[Reload] Dialog catalog reloaded.");
                }
                catch (Exception ex)
                {
                    DialogMgr.dialogList = oldDialog;
                    DialogMgr.classicDialog = oldClassic;
                    DialogMgr.enhancedDialog = oldEnhanced;
                    Plugin.Instance.Log.LogError("[Reload] Dialog reload failed: " + ex);
                }
            }

            if (Plugin.PendingClassReload)
            {
                Plugin.PendingClassReload = false;
                var oldClasses = ClassCatalog.startingClass;
                try
                {
                    ClassCatalog.Init();
                    Plugin.Instance.Log.LogInfo("[Reload] Character classes reloaded.");
                }
                catch (Exception ex)
                {
                    ClassCatalog.startingClass = oldClasses;
                    Plugin.Instance.Log.LogError("[Reload] Character classes reload failed: " + ex);
                }
            }

            if (Plugin.PendingSkillTreeReload)
            {
                Plugin.PendingSkillTreeReload = false;
                SkillNode[] oldNodes = SkillTree.nodes;
                SkillNode[] oldClassic = SkillTree.classicNodes;
                SkillNode[] oldEnhanced = SkillTree.enhancedNodes;
                SkillImg[] oldImgs = SkillTree.imgs;
                try
                {
                    bool wasClassic = oldNodes != null && ReferenceEquals(oldNodes, oldClassic);
                    SkillTree.Init();
                    SkillTree.nodes = wasClassic
                        ? SkillTree.classicNodes
                        : SkillTree.enhancedNodes;
                    SkillTreeExtLibrary.ApplyToTree();
                    AffixLibrary.Invalidate();
                    Plugin.Instance.Log.LogInfo("[Reload] Skill tree reloaded.");
                }
                catch (Exception ex)
                {
                    SkillTree.nodes = oldNodes;
                    SkillTree.classicNodes = oldClassic;
                    SkillTree.enhancedNodes = oldEnhanced;
                    SkillTree.imgs = oldImgs;
                    Plugin.Instance.Log.LogError("[Reload] Skill tree reload failed: " + ex);
                }
            }
        }
    }
}
