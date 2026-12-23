//! SaS2 mage spawns: merge, cleanup and write of rules/magespawns.json.

use sas_parser::monster_catalog::{MonsterCatalog, MonsterDef};
use sas_parser::sidecars::{MageMission, MageSlot, MageSpawnsFile, SIDECAR_SCHEMA_VERSION};
use std::path::Path;

pub const MAGE_SPAWNS_FILE: &str = "rules/magespawns.json";

/// Monster flag the game requires for everything it spawns as a mage.
const FLAG_MAGE: i32 = 0;

pub fn is_mage(def: &MonsterDef) -> bool {
    def.type_ == 1 && def.flags.contains(&FLAG_MAGE)
}

/// Every monster the game accepts as a mage, custom ones included.
pub fn mages(catalog: &MonsterCatalog) -> impl Iterator<Item = &MonsterDef> {
    catalog.monsters.iter().filter(|def| is_mage(def))
}

/// Drop entries that change nothing.
pub fn prune(file: &mut MageSpawnsFile) {
    for mission in file.missions.values_mut() {
        mission.targets.retain(|_, slot| *slot != MageSlot::default());
    }
    file.missions.retain(|_, mission| *mission != MageMission::default());
}

/// Later presets replace whole slots, so a slot never mixes the mage of one preset with the tier of another.
pub fn merge_mage_spawns(base: &mut MageSpawnsFile, overlay: &MageSpawnsFile) {
    for (name, mission) in &overlay.missions {
        let entry = base.missions.entry(name.clone()).or_default();
        entry.title = mission.title.clone().or(entry.title.take());
        entry.description = mission.description.clone().or(entry.description.take());
        entry.targets.extend(mission.targets.iter().map(|(index, slot)| (*index, slot.clone())));
    }
    base.minions_from.extend(overlay.minions_from.clone());
    base.schema_version = SIDECAR_SCHEMA_VERSION;
    prune(base);
}

pub fn write_mage_spawns(config_dir: &Path, file: &MageSpawnsFile) -> Result<(), String> {
    let path = config_dir.join(MAGE_SPAWNS_FILE);
    if file.missions.is_empty() && file.minions_from.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(file).map_err(|error| error.to_string())?;
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}
