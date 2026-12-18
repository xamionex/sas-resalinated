//! Choosing the custom map of a Salt and Sanctuary preset.
//!
//! A preset's map is `assets/map/data/<variant>/fortress.zax`. Apply deploys the map of the last enabled preset that has one, and the randomizer then shuffles that map.

use crate::map_editor::{MAP_FILE, map_working_path};
use crate::preset::{Preset, PresetManager};
use crate::randomizer::RANDOMIZER_FILE;
use sas_parser::sas1::map::Sas1Map;
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use std::fs;
use std::path::{Path, PathBuf};

/// Where a preset's map comes from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum MapSource {
    #[default]
    Game,
    File(PathBuf),
    /// Folder name of an installed preset.
    Preset(String),
}

pub fn preset_map_path(manager: &PresetManager, folder: &str, variant: &str) -> PathBuf {
    crate::assets::preset_assets_root(&manager.presets_dir().join(folder))
        .join("map/data")
        .join(variant)
        .join(MAP_FILE)
}

/// Installed presets that carry a map for this data set.
pub fn presets_with_map<'a>(manager: &'a PresetManager, variant: &str) -> Vec<&'a Preset> {
    manager
        .installed_presets()
        .iter()
        .filter(|preset| preset_map_path(manager, &preset.folder_name, variant).exists())
        .collect()
}

/// The last enabled preset matching `has`, which is the one Apply takes a whole file from.
fn last_enabled<'a>(
    manager: &'a PresetManager,
    has: impl Fn(&str) -> bool,
) -> Option<&'a Preset> {
    manager
        .enabled_presets()
        .iter()
        .rev()
        .filter(|folder| folder.as_str() != "Vanilla (Base)" && has(folder))
        .find_map(|folder| {
            manager
                .installed_presets()
                .iter()
                .find(|preset| &preset.folder_name == folder)
        })
}

pub fn deployed_map_preset<'a>(manager: &'a PresetManager, variant: &str) -> Option<&'a Preset> {
    last_enabled(manager, |folder| {
        preset_map_path(manager, folder, variant).exists()
    })
}

pub fn deployed_randomizer_preset(manager: &PresetManager) -> Option<&Preset> {
    last_enabled(manager, |folder| {
        manager.presets_dir().join(folder).join(RANDOMIZER_FILE).exists()
    })
}

fn read_checked(path: &Path, sheets: &TextureSheetCatalog) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Sas1Map::from_bytes(&bytes, sheets)
        .map_err(|error| format!("{} is not a usable map: {error}", path.display()))?;
    Ok(bytes)
}

/// Contents of the chosen map, or `None` for the game map. Files that do not parse are rejected.
pub fn read_source(
    manager: &PresetManager,
    source: &MapSource,
    variant: &str,
    sheets: &TextureSheetCatalog,
) -> Result<Option<Vec<u8>>, String> {
    match source {
        MapSource::Game => Ok(None),
        MapSource::File(path) => read_checked(path, sheets).map(Some),
        MapSource::Preset(folder) => {
            read_checked(&preset_map_path(manager, folder, variant), sheets).map(Some)
        }
    }
}

/// Replace the working map of the edited preset. `None` returns to the game map.
/// The change reaches the preset when it is saved.
pub fn set_working_map(classic: bool, map: Option<&[u8]>) -> Result<(), String> {
    let path = map_working_path(classic);
    let error = |error: std::io::Error| format!("{}: {error}", path.display());
    match map {
        Some(bytes) => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(error)?;
            }
            fs::write(&path, bytes).map_err(error)
        }
        None if path.exists() => fs::remove_file(&path).map_err(error),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset::PresetMeta;
    use sas_parser::Game;

    #[test]
    fn last_enabled_map_wins_and_bad_maps_are_refused() {
        let dir = std::env::temp_dir().join(format!("sas1-custom-map-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut manager = PresetManager::new_at(Game::Sas1, dir.clone());
        let sheets = TextureSheetCatalog::default();
        let good = Sas1Map::new_blank(4, 4).to_bytes().unwrap();
        for name in ["A", "B", "C"] {
            let meta = PresetMeta {
                name: name.into(),
                version: "1".into(),
                author: "A".into(),
                description: String::new(),
                editor_version: None,
                folder_override: true,
            };
            manager.create_preset(name, meta, b"loot").unwrap();
        }
        for (name, bytes) in [("A", good.clone()), ("B", b"junk".to_vec())] {
            manager
                .save_preset_file(name, "assets/map/data/enhanced/fortress.zax", &bytes)
                .unwrap();
        }
        assert_eq!(presets_with_map(&manager, "enhanced").len(), 2);
        assert!(presets_with_map(&manager, "classic").is_empty());

        manager.enable_preset("B");
        manager.enable_preset("A");
        manager.enable_preset("C");
        // Enable inserts at the front, so B is applied last.
        assert_eq!(
            deployed_map_preset(&manager, "enhanced").map(|p| p.folder_name.as_str()),
            Some("B")
        );
        assert!(deployed_randomizer_preset(&manager).is_none());

        let read = |source| read_source(&manager, &source, "enhanced", &sheets);
        assert_eq!(read(MapSource::Game).unwrap(), None);
        assert_eq!(read(MapSource::Preset("A".into())).unwrap(), Some(good));
        assert!(read(MapSource::Preset("B".into())).is_err());
        assert!(read(MapSource::File(dir.join("missing.zax"))).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
