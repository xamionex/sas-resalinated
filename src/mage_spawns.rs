//! SaS2 mage spawns: merge, cleanup and write of rules/magespawns.json.

use sas_parser::monster_catalog::{MonsterCatalog, MonsterDef};
use sas_parser::sidecars::{GauntletMage, MageMission, MageSlot, MageSpawnsFile, SIDECAR_SCHEMA_VERSION};
use std::path::Path;

pub const MAGE_SPAWNS_FILE: &str = "rules/magespawns.json";

/// Monster flag the game requires for everything it spawns as a mage.
const FLAG_MAGE: i32 = 0;

/// Rounds of one gauntlet run.
pub const GAUNTLET_ROUNDS: usize = 5;
/// The gauntlet stays closed with fewer mages.
pub const GAUNTLET_MIN_MAGES: usize = 3;
/// Mages of GauntletMgr.CreateList. The first ones need no hunt.
pub const GAUNTLET_ALWAYS: usize = 4;
pub const GAUNTLET_MAGES: [&str; 21] = [
    "pyromancer", "cryomancer", "venomancer", "hydromancer", "electromancer", "aeromancer", "terramancer",
    "necromancer", "thaumamancer", "sanguimancer", "fungalmancer", "corpumancer", "mechanomancer", "luminimancer",
    "neuromancer", "chronomancer", "dracomancer", "diablomancer", "umbramancer", "kinetomancer", "bibliomancer",
];

/// Mages a new character meets in the gauntlet, before any hunt adds more.
pub fn gauntlet_start_count(file: &MageSpawnsFile) -> usize {
    let entry = |name: &str| file.gauntlet.pool.get(name).cloned().unwrap_or_default();
    let pool = GAUNTLET_MAGES.iter().enumerate().filter(|(index, name)| {
        let mage = entry(name);
        !mage.off && (*index < GAUNTLET_ALWAYS || mage.always)
    });
    pool.count() + file.gauntlet.extra.len()
}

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
    file.gauntlet.pool.retain(|_, mage| *mage != GauntletMage::default());
    file.gauntlet.tiers.retain(|_, rounds| !rounds.is_empty());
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
    base.gauntlet.pool.extend(overlay.gauntlet.pool.clone());
    for name in &overlay.gauntlet.extra {
        if !base.gauntlet.extra.contains(name) {
            base.gauntlet.extra.push(name.clone());
        }
    }
    for (tier, rounds) in &overlay.gauntlet.tiers {
        base.gauntlet.tiers.entry(*tier).or_default().extend(rounds.clone());
    }
    base.schema_version = SIDECAR_SCHEMA_VERSION;
    prune(base);
}

pub fn write_mage_spawns(config_dir: &Path, file: &MageSpawnsFile) -> Result<(), String> {
    let path = config_dir.join(MAGE_SPAWNS_FILE);
    if file.missions.is_empty() && file.minions_from.is_empty() && file.gauntlet.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(file).map_err(|error| error.to_string())?;
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}
