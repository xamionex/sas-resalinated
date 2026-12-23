//! SaS2 rule sidecars: preset save and load, Apply merge and stale file removal.

use crate::app::ResalinatedApp;
use crate::mage_spawns::{MAGE_SPAWNS_FILE, merge_mage_spawns, write_mage_spawns};
use crate::projectile_rules::{self, PROJECTILES_FILE, ProjectilesFile};
use crate::sidecars::{
    CHARACTER_SHEET_FILE, GLOBALS_FILE, ITEM_EXT_FILE, LETTER_SCALING_FILE, LOOT_UPGRADES_FILE,
    write_character_sheet, write_globals, write_item_ext, write_letter_scaling, write_loot_upgrades,
};
use crate::weapon_classes::{WEAPON_CLASSES_FILE, merge_weapon_classes, write_weapon_classes};
use sas_parser::sas1::skilltree_ext::{SKILLTREE_EXT_FILE, SkillTreeExtFile, merge_skilltree_ext};
use sas_parser::sidecars::{MageSpawnsFile, WeaponClassesFile};
use serde::Serialize;
use serde::de::DeserializeOwned;

impl ResalinatedApp {
    pub(crate) fn save_sas2_rules(&self, folder_name: &str) -> Result<(), String> {
        self.save_rule_file(folder_name, LETTER_SCALING_FILE, &self.letter_scaling)?;
        self.save_rule_file(folder_name, LOOT_UPGRADES_FILE, &self.loot_upgrades)?;
        self.save_rule_file(folder_name, WEAPON_CLASSES_FILE, &self.weapon_classes)?;
        self.save_rule_file(folder_name, MAGE_SPAWNS_FILE, &self.mage_spawns)?;
        self.save_rule_file(folder_name, CHARACTER_SHEET_FILE, &self.character_sheet)?;
        self.save_rule_file(folder_name, GLOBALS_FILE, &self.globals)?;
        self.save_rule_file(folder_name, ITEM_EXT_FILE, &self.item_ext)?;
        self.preset_manager.save_preset_file(
            folder_name,
            PROJECTILES_FILE,
            &self.projectile_rules.file.to_bytes()?,
        )?;
        self.save_rule_file(folder_name, SKILLTREE_EXT_FILE, &self.skilltree_sas2.ext)
    }

    pub(crate) fn load_sas2_rules(&mut self, folder_name: &str) {
        self.letter_scaling = self.load_rule_file(folder_name, LETTER_SCALING_FILE);
        self.loot_upgrades = self.load_rule_file(folder_name, LOOT_UPGRADES_FILE);
        self.weapon_classes = self.load_rule_file(folder_name, WEAPON_CLASSES_FILE);
        self.mage_spawns = self.load_rule_file(folder_name, MAGE_SPAWNS_FILE);
        self.character_sheet = self.load_rule_file(folder_name, CHARACTER_SHEET_FILE);
        self.globals = self.load_rule_file(folder_name, GLOBALS_FILE);
        self.item_ext = self.load_rule_file(folder_name, ITEM_EXT_FILE);
        self.skilltree_sas2.ext = self.load_rule_file(folder_name, SKILLTREE_EXT_FILE);
        self.skilltree_sas2.reset_history();
        self.projectile_rules = Default::default();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, PROJECTILES_FILE)
        {
            match ProjectilesFile::from_bytes(&data) {
                Ok(file) => self.projectile_rules.file = file,
                Err(error) => {
                    self.error_message = Some(format!("Failed to load projectiles: {error}"));
                }
            }
        }
    }

    /// Merge the enabled presets and write the loader config. Files with no entries are removed.
    pub(crate) fn apply_sas2_rules(&mut self) {
        let Some(root) = self.game_path.clone() else {
            return;
        };
        let config_dir = root.join("BepInEx/config/amione.SaS2Resalter");
        match self.merged_letter_scaling() {
            Ok(file) => {
                if let Err(error) = write_letter_scaling(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write letter scaling: {error}"));
                }
                self.letter_scaling = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge letter scaling: {error}"));
            }
        }
        match self.merged_loot_upgrades() {
            Ok(file) => {
                if let Err(error) = write_loot_upgrades(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write loot upgrades: {error}"));
                }
                self.loot_upgrades = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge loot upgrades: {error}"));
            }
        }
        match self.merged_weapon_classes() {
            Ok(file) => {
                if let Err(error) = write_weapon_classes(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write weapon classes: {error}"));
                }
                self.weapon_classes = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge weapon classes: {error}"));
            }
        }
        match self.merged_mage_spawns() {
            Ok(file) => {
                if let Err(error) = write_mage_spawns(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write mage spawns: {error}"));
                }
                self.mage_spawns = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge mage spawns: {error}"));
            }
        }
        match self.merged_character_sheet() {
            Ok(file) => {
                if let Err(error) = write_character_sheet(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write character sheet: {error}"));
                }
                self.character_sheet = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge character sheet: {error}"));
            }
        }
        match self.merged_globals() {
            Ok(file) => {
                if let Err(error) = write_globals(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write globals: {error}"));
                }
                self.globals = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge globals: {error}"));
            }
        }
        match self.merged_item_ext() {
            Ok(file) => {
                if let Err(error) = write_item_ext(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write item bonuses: {error}"));
                }
                self.item_ext = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge item bonuses: {error}"));
            }
        }
        match self.merged_projectiles() {
            Ok(file) => {
                if let Err(error) = projectile_rules::write(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write projectiles: {error}"));
                }
                self.projectile_rules.file = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge projectiles: {error}"));
            }
        }
        match self.merged_skill_ranks() {
            Ok(file) => {
                if let Err(error) = write_skill_ranks(&config_dir, &file) {
                    self.error_message = Some(format!("Failed to write skill ranks: {error}"));
                }
                self.skilltree_sas2.ext = file;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge skill ranks: {error}"));
            }
        }
    }

    fn merged_weapon_classes(&self) -> Result<WeaponClassesFile, String> {
        let mut merged = WeaponClassesFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, WEAPON_CLASSES_FILE)
            else {
                continue;
            };
            if data.iter().all(|byte| byte.is_ascii_whitespace()) {
                continue;
            }
            let overlay: WeaponClassesFile = serde_json::from_slice(&data).map_err(|error| {
                format!("Invalid {WEAPON_CLASSES_FILE} in '{folder}': {error}")
            })?;
            merge_weapon_classes(&mut merged, &overlay);
        }
        Ok(merged)
    }

    fn merged_mage_spawns(&self) -> Result<MageSpawnsFile, String> {
        let mut merged = MageSpawnsFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self.preset_manager.get_preset_file(folder, MAGE_SPAWNS_FILE) else {
                continue;
            };
            if data.iter().all(|byte| byte.is_ascii_whitespace()) {
                continue;
            }
            let overlay: MageSpawnsFile = serde_json::from_slice(&data)
                .map_err(|error| format!("Invalid {MAGE_SPAWNS_FILE} in '{folder}': {error}"))?;
            merge_mage_spawns(&mut merged, &overlay);
        }
        Ok(merged)
    }

    fn merged_skill_ranks(&self) -> Result<SkillTreeExtFile, String> {
        let mut merged = SkillTreeExtFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, SKILLTREE_EXT_FILE)
            else {
                continue;
            };
            if data.iter().all(|byte| byte.is_ascii_whitespace()) {
                continue;
            }
            let overlay = SkillTreeExtFile::parse(&data)
                .map_err(|error| format!("{error} in '{folder}'"))?;
            merge_skilltree_ext(&mut merged, &overlay);
        }
        merged.prune_empty();
        Ok(merged)
    }

    fn save_rule_file<T: Serialize>(
        &self,
        folder_name: &str,
        path: &str,
        value: &T,
    ) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(value)
            .map_err(|error| format!("Failed to serialize {path}: {error}"))?;
        self.preset_manager
            .save_preset_file(folder_name, path, &bytes)
    }

    fn load_rule_file<T: DeserializeOwned + Default>(
        &mut self,
        folder_name: &str,
        path: &str,
    ) -> T {
        let Some(data) = self.preset_manager.get_preset_file(folder_name, path) else {
            return T::default();
        };
        if data.iter().all(|byte| byte.is_ascii_whitespace()) {
            return T::default();
        }
        serde_json::from_slice(&data).unwrap_or_else(|error| {
            self.error_message = Some(format!("Failed to load {path}: {error}"));
            T::default()
        })
    }
}

fn write_skill_ranks(config_dir: &std::path::Path, file: &SkillTreeExtFile) -> Result<(), String> {
    let path = config_dir.join(SKILLTREE_EXT_FILE);
    if file.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    std::fs::create_dir_all(config_dir).map_err(|error| error.to_string())?;
    std::fs::write(path, file.to_json_bytes()?).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "sas2_rules_tests.rs"]
mod tests;
