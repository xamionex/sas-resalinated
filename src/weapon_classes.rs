//! SaS2 weapon class table: vanilla values, merge and write of rules/weaponclasses.json.

use sas_parser::sidecars::{SIDECAR_SCHEMA_VERSION, WeaponClass, WeaponClassesFile};
use std::collections::BTreeMap;
use std::path::Path;

pub const WEAPON_CLASSES_FILE: &str = "rules/weaponclasses.json";
pub const UNARMED_KEY: &str = "unarmed";
pub const WEAPON_SUBTYPES: i32 = 23;
pub const RANGED_SUBTYPES: i32 = 9;

/// Stamina cost and poise damage from PlayerEquipment.GetEquipmentStamina and GetMeleeAtkPoise.
pub fn vanilla_weapon(subtype: i32) -> (f32, f32) {
    let stamina = match subtype {
        0 | 17 | 19 | 11 => 10.0,
        1 => 6.0,
        2 | 20 => 8.0,
        3 => 12.0,
        4 => 18.0,
        5 => 14.0,
        6 | 14 | 22 => 16.0,
        7 | 9 | 10 => 9.0,
        8 | 15 | 18 => 15.0,
        13 | 16 => 13.0,
        _ => 6.0,
    };
    let poise = match subtype {
        1 | 7 => 6.0,
        2 | 20 => 11.0,
        3 => 12.0,
        4 => 16.0,
        5 => 14.0,
        6 | 14 | 22 | 8 | 15 | 18 => 15.0,
        9 => 8.0,
        10 => 9.0,
        13 | 16 => 13.0,
        _ => 10.0,
    };
    (stamina, poise)
}

pub const VANILLA_UNARMED: (f32, f32) = (6.0, 8.0);

/// Stamina cost from PlayerEquipment.GetRangedStamina.
pub fn vanilla_ranged(subtype: i32) -> f32 {
    match subtype {
        0 | 6 => 10.0,
        1 | 2 => 6.0,
        3 | 8 => 8.0,
        4 => 12.0,
        5 => 16.0,
        _ => 5.0,
    }
}

fn merge_table(base: &mut BTreeMap<String, WeaponClass>, overlay: &BTreeMap<String, WeaponClass>) {
    for (key, value) in overlay {
        if *value == WeaponClass::default() {
            base.remove(key);
            continue;
        }
        let entry = base.entry(key.clone()).or_default();
        entry.stamina_cost = value.stamina_cost.or(entry.stamina_cost);
        entry.poise_damage = value.poise_damage.or(entry.poise_damage);
    }
}

pub fn merge_weapon_classes(base: &mut WeaponClassesFile, overlay: &WeaponClassesFile) {
    merge_table(&mut base.weapons, &overlay.weapons);
    merge_table(&mut base.ranged, &overlay.ranged);
    base.schema_version = SIDECAR_SCHEMA_VERSION;
}

pub fn write_weapon_classes(config_dir: &Path, file: &WeaponClassesFile) -> Result<(), String> {
    let path = config_dir.join(WEAPON_CLASSES_FILE);
    if file.weapons.is_empty() && file.ranged.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(file).map_err(|error| error.to_string())?;
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}
