//! Custom maps of Salt and Sacrifice presets.
//!
//! A preset keeps them as `assets/Map/data/<name>.zax`, where the name is the game map it replaces. Apply deploys each map from the last enabled preset that has it, and the randomizer then shuffles those maps.

use crate::preset::{Preset, PresetManager};
use sas_parser::map::MapData;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Where the game, the loader and a preset's assets keep maps, below their root.
pub const MAP_DIR: &str = "Map/data";

/// Names of the maps in a folder, sorted so the order is the same on every machine.
pub fn map_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".zax"))
        .collect();
    names.sort();
    names
}

fn preset_map_dir(manager: &PresetManager, folder: &str) -> PathBuf {
    crate::assets::preset_assets_root(&manager.presets_dir().join(folder)).join(MAP_DIR)
}

pub fn presets_with_maps(manager: &PresetManager) -> Vec<&Preset> {
    manager
        .installed_presets()
        .iter()
        .filter(|preset| !map_names(&preset_map_dir(manager, &preset.folder_name)).is_empty())
        .collect()
}

/// The maps Apply takes from the enabled presets. The last preset wins.
pub fn deployed_maps(manager: &PresetManager) -> BTreeMap<String, PathBuf> {
    let mut maps = BTreeMap::new();
    for folder in manager.enabled_presets() {
        if folder == "Vanilla (Base)" {
            continue;
        }
        let dir = preset_map_dir(manager, folder);
        for name in map_names(&dir) {
            let path = dir.join(&name);
            maps.insert(name, path);
        }
    }
    maps
}

/// Maps of the preset being edited.
pub fn working_dir() -> PathBuf {
    crate::assets::working_root().join(MAP_DIR)
}

/// Use `source` in place of the game map `name`. A file the game could not read is refused.
pub fn add_to_working(game_root: &Path, name: &str, source: &Path) -> Result<(), String> {
    let bytes = fs::read(source).map_err(|error| format!("{}: {error}", source.display()))?;
    let (master, flag_defs) = crate::catalog::load_texture_catalog(game_root)?;
    MapData::load_from_bytes(&bytes, &master, &flag_defs)
        .map_err(|error| format!("{} is not a usable map: {error}", source.display()))?;
    let dir = working_dir();
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    fs::write(dir.join(name), bytes).map_err(|error| format!("{name}: {error}"))
}

/// Copy all maps of a preset into the one being edited.
pub fn copy_from_preset(manager: &PresetManager, game_root: &Path, folder: &str) -> Result<(), String> {
    let dir = preset_map_dir(manager, folder);
    map_names(&dir)
        .iter()
        .try_for_each(|name| add_to_working(game_root, name, &dir.join(name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset::PresetMeta;

    #[test]
    fn each_map_comes_from_the_last_enabled_preset() {
        let dir = std::env::temp_dir().join(format!("sas2-custom-map-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut manager = PresetManager::new_at(sas_parser::Game::Sas2, dir.clone());
        for (name, maps) in [("A", vec!["one.zax", "two.zax"]), ("B", vec!["two.zax", "note.txt"]), ("C", vec![])] {
            let meta = PresetMeta {
                name: name.into(),
                version: "1".into(),
                author: "A".into(),
                description: String::new(),
                editor_version: None,
                folder_override: true,
            };
            manager.create_preset(name, meta, &[]).unwrap();
            let maps_dir = preset_map_dir(&manager, name);
            fs::create_dir_all(&maps_dir).unwrap();
            for map in maps {
                fs::write(maps_dir.join(map), name).unwrap();
            }
        }
        assert_eq!(presets_with_maps(&manager).len(), 2);
        assert!(deployed_maps(&manager).is_empty());
        for name in ["A", "B", "C"] {
            manager.enable_preset(name);
        }
        let maps = deployed_maps(&manager);
        let texts: Vec<_> = maps.iter().map(|(name, path)| (name.as_str(), fs::read_to_string(path).unwrap())).collect();
        let last = manager.enabled_presets().iter().rev().find(|name| *name != "C").unwrap().clone();
        assert_eq!(texts, [("one.zax", "A".to_string()), ("two.zax", last)]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
