//! Typed sidecar merge and deploy helpers for Creed Items, Letter Scaling and Loot Upgrades.
use sas_parser::sidecars::{
    CharacterSheetFile, CreedItem, CreedItemsFile, GlobalsFile, HitRow, HitTableFile, ItemExt,
    ItemExtFile, LetterScalingFile, LootUpgradeGroup, LootUpgradesFile, SIDECAR_SCHEMA_VERSION,
    merge_map,
};
use std::collections::BTreeMap;
use std::path::Path;

pub const CREED_ITEMS_FILE: &str = "rules/creeditems.json";
pub const LETTER_SCALING_FILE: &str = "rules/letterscaling.json";
pub const LOOT_UPGRADES_FILE: &str = "rules/lootupgrades.json";
pub const GLOBALS_FILE: &str = "rules/globals.json";
pub const HIT_TABLE_FILE: &str = "rules/hitstable.json";
pub const CHARACTER_SHEET_FILE: &str = "rules/charactersheet.json";
pub const ITEM_EXT_FILE: &str = "item_ext.json";

/// Scaling letter rows in display order: label, sidecar key and vanilla game threshold.
pub const LETTER_ROWS: [(&str, &str, f32); 6] = [
    ("S", "S_Tier", 3.0),
    ("A", "A_Tier", 2.5),
    ("B", "B_Tier", 2.0),
    ("C", "C_Tier", 1.5),
    ("D", "D_Tier", 1.0),
    ("E", "E_Tier", 0.0),
];

/// SaS2 thresholds from PlayerItem.ScalingToString (6, 5, 4, 3, 2 times 0.7).
pub const SAS2_LETTER_ROWS: [(&str, &str, f32); 6] = [
    ("S", "S_Tier", 4.2),
    ("A", "A_Tier", 3.5),
    ("B", "B_Tier", 2.8),
    ("C", "C_Tier", 2.1),
    ("D", "D_Tier", 1.4),
    ("E", "E_Tier", 0.0),
];

pub fn letter_rows(game: sas_parser::Game) -> [(&'static str, &'static str, f32); 6] {
    match game {
        sas_parser::Game::Sas1 => LETTER_ROWS,
        sas_parser::Game::Sas2 => SAS2_LETTER_ROWS,
    }
}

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

pub fn merge_globals(base: &mut GlobalsFile, overlay: &GlobalsFile) {
    for (group_key, overlay_value) in &overlay.groups {
        if overlay_value.is_null() {
            base.groups.remove(group_key);
            continue;
        }
        let Some(overlay_obj) = overlay_value.as_object() else {
            base.groups.insert(group_key.clone(), overlay_value.clone());
            continue;
        };
        if overlay_obj.is_empty() {
            base.groups.remove(group_key);
            continue;
        }
        let entry = base
            .groups
            .entry(group_key.clone())
            .or_insert_with(|| serde_json::Value::Object(Default::default()));
        if !entry.is_object() {
            *entry = serde_json::Value::Object(Default::default());
        }
        let base_obj = entry.as_object_mut().expect("globals group object");
        for (field_key, field_value) in overlay_obj {
            if field_value.is_null()
                || field_value.as_object().is_some_and(|object| object.is_empty())
            {
                base_obj.remove(field_key);
            } else {
                base_obj.insert(field_key.clone(), field_value.clone());
            }
        }
        let empty = base_obj.is_empty();
        if empty {
            base.groups.remove(group_key);
        }
    }
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

fn hit_row_is_empty(row: &HitRow) -> bool {
    *row == HitRow::default()
}

pub fn merge_hit_table(base: &mut HitTableFile, overlay: &HitTableFile) {
    merge_map(&mut base.triggers, &overlay.triggers, hit_row_is_empty);
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

fn merge_json_object(
    base: &mut serde_json::Map<String, serde_json::Value>,
    overlay: &serde_json::Map<String, serde_json::Value>,
) {
    for (key, value) in overlay {
        if value.is_null()
            || value.as_object().is_some_and(|object| object.is_empty())
            || value.as_array().is_some_and(|array| array.is_empty())
        {
            base.remove(key);
            continue;
        }
        if let Some(overlay_object) = value.as_object() {
            let entry = base
                .entry(key.clone())
                .or_insert_with(|| serde_json::Value::Object(Default::default()));
            if !entry.is_object() {
                *entry = serde_json::Value::Object(Default::default());
            }
            let mut empty = false;
            if let Some(base_object) = entry.as_object_mut() {
                merge_json_object(base_object, overlay_object);
                empty = base_object.is_empty();
            }
            if empty {
                base.remove(key);
            }
        } else {
            base.insert(key.clone(), value.clone());
        }
    }
}

fn item_ext_is_empty(ext: &ItemExt) -> bool {
    ext.fields.is_empty() && ext.affixes.is_empty()
}

pub fn merge_item_ext(base: &mut ItemExtFile, overlay: &ItemExtFile) {
    for (item_name, overlay_ext) in &overlay.items {
        if item_ext_is_empty(overlay_ext) {
            base.items.remove(item_name);
            continue;
        }
        let entry = base.items.entry(item_name.clone()).or_default();
        for (key, value) in &overlay_ext.fields {
            if value.is_null()
                || value.as_object().is_some_and(|object| object.is_empty())
                || value.as_array().is_some_and(|array| array.is_empty())
            {
                entry.fields.remove(key);
                continue;
            }
            if let Some(overlay_object) = value.as_object() {
                let existing = entry
                    .fields
                    .entry(key.clone())
                    .or_insert_with(|| serde_json::Value::Object(Default::default()));
                if !existing.is_object() {
                    *existing = serde_json::Value::Object(Default::default());
                }
                let mut empty = false;
                if let Some(base_object) = existing.as_object_mut() {
                    merge_json_object(base_object, overlay_object);
                    empty = base_object.is_empty();
                }
                if empty {
                    entry.fields.remove(key);
                }
            } else {
                entry.fields.insert(key.clone(), value.clone());
            }
        }
        if !overlay_ext.affixes.is_empty() {
            entry.affixes = overlay_ext.affixes.clone();
        }
        if item_ext_is_empty(entry) {
            base.items.remove(item_name);
        }
    }
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

pub fn merge_character_sheet(base: &mut CharacterSheetFile, overlay: &CharacterSheetFile) {
    for (group_key, overlay_value) in &overlay.groups {
        if overlay_value.is_null()
            || overlay_value.as_object().is_some_and(|object| object.is_empty())
            || overlay_value.as_array().is_some_and(|array| array.is_empty())
        {
            base.groups.remove(group_key);
            continue;
        }
        if let Some(overlay_object) = overlay_value.as_object() {
            let entry = base
                .groups
                .entry(group_key.clone())
                .or_insert_with(|| serde_json::Value::Object(Default::default()));
            if !entry.is_object() {
                *entry = serde_json::Value::Object(Default::default());
            }
            let mut empty = false;
            if let Some(base_object) = entry.as_object_mut() {
                merge_json_object(base_object, overlay_object);
                empty = base_object.is_empty();
            }
            if empty {
                base.groups.remove(group_key);
            }
        } else {
            base.groups.insert(group_key.clone(), overlay_value.clone());
        }
    }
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

pub fn write_globals(config_dir: &Path, file: &GlobalsFile) -> Result<(), String> {
    let path = config_dir.join(GLOBALS_FILE);
    if file.groups.is_empty() {
        let _ = std::fs::remove_file(&path);
        Ok(())
    } else {
        write_json(&path, file)
    }
}

pub fn write_hit_table(config_dir: &Path, file: &HitTableFile) -> Result<(), String> {
    let path = config_dir.join(HIT_TABLE_FILE);
    if file.triggers.is_empty() {
        let _ = std::fs::remove_file(&path);
        Ok(())
    } else {
        write_json(&path, file)
    }
}

pub fn write_character_sheet(config_dir: &Path, file: &CharacterSheetFile) -> Result<(), String> {
    let path = config_dir.join(CHARACTER_SHEET_FILE);
    if file.groups.is_empty() {
        let _ = std::fs::remove_file(&path);
        Ok(())
    } else {
        write_json(&path, file)
    }
}

pub fn write_item_ext(config_dir: &Path, file: &ItemExtFile) -> Result<(), String> {
    let path = config_dir.join(ITEM_EXT_FILE);
    if file.items.is_empty() {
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
    fn item_ext_merge_handles_fields_and_affix_replacement() {
        let mut base = ItemExtFile::default();
        let mut first = ItemExtFile::default();
        let mut sword = ItemExt::default();
        sword.fields.insert(
            "StatScalingPhysical".into(),
            serde_json::json!({ "strength": 0.5, "dexterity": 2.0 }),
        );
        sword.fields.insert("weaponSpellDamage".into(), serde_json::json!(2.0));
        sword.affixes.push(sas_parser::sidecars::AffixDef {
            eid: "ADD_MAX_HP".into(),
            value: "10".into(),
            duration: "0".into(),
            property: "0".into(),
        });
        first.items.insert("sword".into(), sword);
        merge_item_ext(&mut base, &first);
        assert_eq!(
            base.items["sword"].fields["StatScalingPhysical"]["strength"],
            0.5
        );
        assert_eq!(base.items["sword"].affixes[0].eid, "ADD_MAX_HP");
        let mut second = ItemExtFile::default();
        let mut sword2 = ItemExt::default();
        sword2.fields.insert(
            "StatScalingPhysical".into(),
            serde_json::json!({ "dexterity": null, "wisdom": 1.0 }),
        );
        sword2.fields.insert("weaponSpellDamage".into(), serde_json::Value::Null);
        sword2.affixes.push(sas_parser::sidecars::AffixDef {
            eid: "MULT_ALL_TYPE_ATK".into(),
            value: "0.1".into(),
            duration: "0".into(),
            property: "0".into(),
        });
        second.items.insert("sword".into(), sword2);
        merge_item_ext(&mut base, &second);
        assert_eq!(
            base.items["sword"].fields["StatScalingPhysical"]["strength"],
            0.5
        );
        assert!(base.items["sword"].fields["StatScalingPhysical"]
            .get("dexterity")
            .is_none());
        assert_eq!(
            base.items["sword"].fields["StatScalingPhysical"]["wisdom"],
            1.0
        );
        assert!(!base.items["sword"].fields.contains_key("weaponSpellDamage"));
        assert_eq!(base.items["sword"].affixes[0].eid, "MULT_ALL_TYPE_ATK");
        let mut remove = ItemExtFile::default();
        remove.items.insert("sword".into(), ItemExt::default());
        merge_item_ext(&mut base, &remove);
        assert!(!base.items.contains_key("sword"));
    }

    #[test]
    fn character_sheet_merge_handles_nested_points_and_arrays() {
        let mut base = CharacterSheetFile::default();
        let mut first = CharacterSheetFile::default();
        first.groups.insert(
            "charStats".into(),
            serde_json::json!({ "health": 120.0, "focus": 20.0 }),
        );
        first.groups.insert(
            "deathRespawn".into(),
            serde_json::json!({
                "Death_GoldLossRatio": 0.2,
                "Respawn_StartingLocation": { "X": 1.0, "Y": 2.0 }
            }),
        );
        first.groups.insert(
            "charAffixes".into(),
            serde_json::json!([{ "eid": "ADD_MAX_HP", "value": "10" }]),
        );
        merge_character_sheet(&mut base, &first);
        let mut second = CharacterSheetFile::default();
        second.groups.insert(
            "charStats".into(),
            serde_json::json!({ "focus": null, "strength": 7.0 }),
        );
        second.groups.insert(
            "deathRespawn".into(),
            serde_json::json!({
                "Respawn_StartingLocation": { "Y": 9.0 },
                "Respawn_DefaultLocation": { "X": 3.0, "Y": 4.0 }
            }),
        );
        second.groups.insert(
            "charAffixes".into(),
            serde_json::json!([{ "eid": "ADD_MAX_MP", "value": "5" }]),
        );
        merge_character_sheet(&mut base, &second);
        assert_eq!(base.groups["charStats"]["health"], 120.0);
        assert_eq!(base.groups["charStats"]["strength"], 7.0);
        assert!(base.groups["charStats"].get("focus").is_none());
        assert_eq!(
            base.groups["deathRespawn"]["Respawn_StartingLocation"]["X"],
            1.0
        );
        assert_eq!(
            base.groups["deathRespawn"]["Respawn_StartingLocation"]["Y"],
            9.0
        );
        assert_eq!(
            base.groups["deathRespawn"]["Respawn_DefaultLocation"]["X"],
            3.0
        );
        assert_eq!(base.groups["charAffixes"][0]["eid"], "ADD_MAX_MP");
    }

    #[test]
    fn globals_merge_is_field_level_and_removes_empty_groups() {
        let mut base = GlobalsFile::default();
        let mut first = GlobalsFile::default();
        first.groups.insert(
            "damageRules".into(),
            serde_json::json!({ "UsePlayerWeaponVariance": false, "BuffsIgnoreBlock": true }),
        );
        merge_globals(&mut base, &first);
        assert_eq!(base.groups["damageRules"]["UsePlayerWeaponVariance"], false);
        let mut second = GlobalsFile::default();
        second.groups.insert(
            "damageRules".into(),
            serde_json::json!({ "BuffsIgnoreBlock": null, "UseEnemyDamageVariance": true }),
        );
        merge_globals(&mut base, &second);
        assert_eq!(base.groups["damageRules"]["UsePlayerWeaponVariance"], false);
        assert_eq!(base.groups["damageRules"]["UseEnemyDamageVariance"], true);
        assert!(base.groups["damageRules"].get("BuffsIgnoreBlock").is_none());
        let mut clear = GlobalsFile::default();
        clear
            .groups
            .insert("damageRules".into(), serde_json::json!({}));
        merge_globals(&mut base, &clear);
        assert!(!base.groups.contains_key("damageRules"));
    }

    #[test]
    fn hit_table_merge_replaces_rows_and_default_row_removes() {
        let mut base = HitTableFile::default();
        let mut overlay = HitTableFile::default();
        overlay.triggers.insert(
            "TRIGGER_SLASH_LIGHT".into(),
            HitRow {
                damage_percent: 150.0,
                stagger_add: 20.0,
                stamina_cost: 12.0,
                stamina_cost_one_hand: 10.0,
                stamina_regen_freeze: 1.5,
            },
        );
        merge_hit_table(&mut base, &overlay);
        assert_eq!(base.triggers["TRIGGER_SLASH_LIGHT"].damage_percent, 150.0);
        let mut remove = HitTableFile::default();
        remove
            .triggers
            .insert("TRIGGER_SLASH_LIGHT".into(), HitRow::default());
        merge_hit_table(&mut base, &remove);
        assert!(!base.triggers.contains_key("TRIGGER_SLASH_LIGHT"));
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
