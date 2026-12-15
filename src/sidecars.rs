//! Typed sidecar merge and deploy helpers for Creed Items, Letter Scaling and Loot Upgrades.
use sas_parser::sidecars::{
    CreedItem, CreedItemsFile, LetterScalingFile, LootUpgradeGroup, LootUpgradesFile,
    SIDECAR_SCHEMA_VERSION, merge_map,
};
use std::collections::BTreeMap;
use std::path::Path;

pub const CREED_ITEMS_FILE: &str = "rules/creeditems.json";
pub const LETTER_SCALING_FILE: &str = "rules/letterscaling.json";
pub const LOOT_UPGRADES_FILE: &str = "rules/lootupgrades.json";

/// Scaling letter rows in display order: label, sidecar key and vanilla game threshold.
pub const LETTER_ROWS: [(&str, &str, f32); 6] = [
    ("S", "S_Tier", 3.0),
    ("A", "A_Tier", 2.5),
    ("B", "B_Tier", 2.0),
    ("C", "C_Tier", 1.5),
    ("D", "D_Tier", 1.0),
    ("E", "E_Tier", 0.0),
];

/// Vanilla creed definitions from Creeds.Init, limited to the four save-safe consumable slots.
pub fn vanilla_creed(id: i32) -> Option<CreedItem> {
    let (alt, consumables): (&str, [&str; 4]) = match id {
        1 => (
            "_iron",
            ["roll", "mana_crystal", "buff_sanclit", "horn_sanc_will"],
        ),
        2 => (
            "_cleric",
            ["water", "mana_cloth", "potion_holy", "buff_sancholy"],
        ),
        3 => (
            "_three",
            ["potion", "mana_mead", "buff_sancfire", "buff_threelit"],
        ),
        4 => (
            "_woods",
            [
                "heal_herb",
                "mana_herb",
                "buff_sancpoison",
                "throw_w_dagger/25",
            ],
        ),
        5 => (
            "_dark",
            ["blood_vial", "black_salt", "buff_sancdark", "blood_pot/3"],
        ),
        6 => (
            "_splendor",
            ["red_wine", "blue_wine", "gold_wine", "cleansing_cloth"],
        ),
        7 => (
            "_fool",
            ["potion", "mana_mead", "buff_sancfire", "buff_threelit"],
        ),
        8 => (
            "_fire",
            ["fire_flask", "blue_sky", "buff_crystal", "buff_sancfocus"],
        ),
        9 => (
            "_bones",
            ["potion", "mana_mead", "buff_sancfire", "buff_threelit"],
        ),
        _ => return None,
    };
    Some(CreedItem {
        id,
        alt_monster_str: alt.to_string(),
        consumables: consumables.iter().map(|value| value.to_string()).collect(),
    })
}

pub fn vanilla_creeds() -> BTreeMap<String, CreedItem> {
    (1..=9)
        .filter_map(|id| vanilla_creed(id).map(|item| (id.to_string(), item)))
        .collect()
}

fn creed_item_is_empty(item: &CreedItem) -> bool {
    item.id == 0 && item.alt_monster_str.is_empty() && item.consumables.is_empty()
}

pub fn merge_creed_items(base: &mut CreedItemsFile, overlay: &CreedItemsFile) {
    merge_map(&mut base.creeds, &overlay.creeds, creed_item_is_empty);
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

pub fn merge_letter_scaling(base: &mut LetterScalingFile, overlay: &LetterScalingFile) {
    merge_map(&mut base.entries, &overlay.entries, |value| *value <= 0.0);
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

fn loot_upgrade_group_is_empty(group: &LootUpgradeGroup) -> bool {
    group.materials.is_empty()
}

pub fn merge_loot_upgrades(base: &mut LootUpgradesFile, overlay: &LootUpgradesFile) {
    merge_map(
        &mut base.groups,
        &overlay.groups,
        loot_upgrade_group_is_empty,
    );
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

pub fn write_creed_items(config_dir: &Path, file: &CreedItemsFile) -> Result<(), String> {
    let path = config_dir.join(CREED_ITEMS_FILE);
    if file.creeds.is_empty() {
        let _ = std::fs::remove_file(&path);
        Ok(())
    } else {
        write_json(&path, file)
    }
}

pub fn write_letter_scaling(config_dir: &Path, file: &LetterScalingFile) -> Result<(), String> {
    let path = config_dir.join(LETTER_SCALING_FILE);
    if file.entries.is_empty() {
        let _ = std::fs::remove_file(&path);
        Ok(())
    } else {
        write_json(&path, file)
    }
}

pub fn write_loot_upgrades(config_dir: &Path, file: &LootUpgradesFile) -> Result<(), String> {
    let path = config_dir.join(LOOT_UPGRADES_FILE);
    if file.groups.is_empty() {
        let _ = std::fs::remove_file(&path);
        Ok(())
    } else {
        write_json(&path, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_creeds_match_the_game_table() {
        let creeds = vanilla_creeds();
        assert_eq!(creeds.len(), 9);
        assert_eq!(creeds["1"].alt_monster_str, "_iron");
        assert_eq!(creeds["1"].consumables.len(), 4);
        assert_eq!(creeds["6"].consumables[3], "cleansing_cloth");
        assert!(vanilla_creed(0).is_none());
        assert!(vanilla_creed(10).is_none());
    }

    #[test]
    fn creed_merge_replaces_and_removes_entries() {
        let mut base = CreedItemsFile::default();
        let mut first = CreedItemsFile::default();
        first.creeds.insert(
            "1".into(),
            CreedItem {
                id: 1,
                alt_monster_str: "_custom".into(),
                consumables: vec!["roll".into()],
            },
        );
        merge_creed_items(&mut base, &first);
        assert_eq!(base.creeds["1"].alt_monster_str, "_custom");
        let mut second = CreedItemsFile::default();
        second.creeds.insert("1".into(), CreedItem::default());
        merge_creed_items(&mut base, &second);
        assert!(!base.creeds.contains_key("1"));
    }

    #[test]
    fn letter_scaling_merge_removes_zero_entries() {
        let mut base = LetterScalingFile::default();
        let mut overlay = LetterScalingFile::default();
        overlay.entries.insert("S_Tier".into(), 3.75);
        overlay.entries.insert("A_Tier".into(), 3.125);
        merge_letter_scaling(&mut base, &overlay);
        assert_eq!(base.entries["S_Tier"], 3.75);
        let mut remove = LetterScalingFile::default();
        remove.entries.insert("S_Tier".into(), 0.0);
        merge_letter_scaling(&mut base, &remove);
        assert!(!base.entries.contains_key("S_Tier"));
        assert_eq!(base.entries["A_Tier"], 3.125);
    }

    #[test]
    fn loot_upgrade_merge_removes_empty_groups() {
        let mut base = LootUpgradesFile::default();
        let mut overlay = LootUpgradesFile::default();
        overlay.groups.insert(
            "soldier".into(),
            LootUpgradeGroup {
                materials: vec![sas_parser::sidecars::LootUpgradeMaterial {
                    name: "white_spark".into(),
                    req_count: 1,
                    salt_cost: 250,
                }],
                items: vec!["sword".into()],
            },
        );
        merge_loot_upgrades(&mut base, &overlay);
        assert_eq!(base.groups["soldier"].materials.len(), 1);
        let mut remove = LootUpgradesFile::default();
        remove
            .groups
            .insert("soldier".into(), LootUpgradeGroup::default());
        merge_loot_upgrades(&mut base, &remove);
        assert!(!base.groups.contains_key("soldier"));
    }
}
