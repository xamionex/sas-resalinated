//! Merges the texture sheets of the enabled presets, sheet by sheet.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

/// What one enabled preset brings.
pub struct PresetSheets<T> {
    pub preset: String,
    /// Sheets of its master.zcm by name. Empty when it has none.
    pub sheets: Vec<(String, T)>,
    /// Names of the sheets it has an image for.
    pub images: HashSet<String>,
}

pub struct MergedSheets<T> {
    /// The game's sheets in their own order, then the added ones.
    pub sheets: Vec<(String, T)>,
    pub changed: bool,
    /// Sheets that more than one preset edits, with the presets in order.
    pub shared: Vec<(String, Vec<String>)>,
    /// Sheets that end up with the game's image. The preset that wins has none, and an earlier preset's image doesn't fit its cells.
    pub drop_images: Vec<String>,
}

/// Names of the PNG files in a preset's texture folder.
pub fn image_names(dir: &Path) -> HashSet<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some(entry.file_name().to_str()?.strip_suffix(".png")?.to_string()))
        .collect()
}

/// The last preset that edits a sheet wins. Its cells always go with its image, even when only the image changed.
pub fn merge<T: Clone + PartialEq>(
    vanilla: Vec<(String, T)>,
    presets: Vec<PresetSheets<T>>,
) -> MergedSheets<T> {
    let mut merged = vanilla.clone();
    let mut editors: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut without_image: BTreeSet<String> = BTreeSet::new();
    for preset in presets {
        let own: HashSet<&String> = preset.sheets.iter().map(|(name, _)| name).collect();
        let image_only = vanilla
            .iter()
            .filter(|(name, _)| preset.images.contains(name) && !own.contains(name));
        for (name, sheet) in preset.sheets.iter().chain(image_only) {
            let original = vanilla.iter().find(|(other, _)| other == name);
            if original.is_some_and(|(_, original)| original == sheet) && !preset.images.contains(name) {
                continue;
            }
            match merged.iter_mut().find(|(other, _)| other == name) {
                Some((_, slot)) => *slot = sheet.clone(),
                None => merged.push((name.clone(), sheet.clone())),
            }
            if preset.images.contains(name) {
                without_image.remove(name);
            } else {
                without_image.insert(name.clone());
            }
            editors.entry(name.clone()).or_default().push(preset.preset.clone());
        }
    }
    MergedSheets {
        changed: merged != vanilla,
        sheets: merged,
        drop_images: without_image.into_iter().collect(),
        shared: editors.into_iter().filter(|(_, presets)| presets.len() > 1).collect(),
    }
}

/// Remove the copied images that don't belong to the preset whose cells are used.
pub fn remove_dropped_images(dir: &Path, names: &[String]) -> Result<(), String> {
    for name in names {
        let path = dir.join(format!("{name}.png"));
        if path.exists() {
            std::fs::remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        }
    }
    Ok(())
}

/// One line per shared sheet for the Manager.
pub fn shared_lines(shared: &[(String, Vec<String>)]) -> Vec<String> {
    shared
        .iter()
        .filter_map(|(sheet, presets)| {
            let last = presets.last()?;
            Some(format!("{} change the same sheet '{sheet}'. '{last}' is used.", presets.join(", ")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(name: &str, sheets: &[(&str, i32)], images: &[&str]) -> PresetSheets<i32> {
        PresetSheets {
            preset: name.into(),
            sheets: sheets.iter().map(|(name, value)| (name.to_string(), *value)).collect(),
            images: images.iter().map(|name| name.to_string()).collect(),
        }
    }

    fn vanilla() -> Vec<(String, i32)> {
        vec![("castle".into(), 1), ("forest".into(), 2)]
    }

    #[test]
    fn presets_that_edit_different_sheets_are_both_kept() {
        let merged = merge(
            vanilla(),
            vec![
                preset("A", &[("castle", 10), ("forest", 2), ("sprites_a", 5)], &["sprites_a"]),
                preset("B", &[("castle", 1), ("forest", 20)], &[]),
            ],
        );
        assert_eq!(
            merged.sheets,
            [("castle".to_string(), 10), ("forest".to_string(), 20), ("sprites_a".to_string(), 5)]
        );
        assert!(merged.changed);
        assert!(merged.shared.is_empty());
    }

    #[test]
    fn the_last_preset_wins_and_its_cells_go_with_its_image() {
        let merged = merge(
            vanilla(),
            vec![preset("A", &[("castle", 10)], &["castle"]), preset("B", &[], &["castle", "icon"])],
        );
        assert_eq!(merged.sheets, vanilla());
        assert!(!merged.changed);
        assert_eq!(merged.shared, [("castle".to_string(), vec!["A".to_string(), "B".to_string()])]);
    }

    #[test]
    fn an_earlier_image_does_not_stay_with_the_cells_of_a_later_preset() {
        let image = || preset("A", &[("castle", 10)], &["castle"]);
        let cells = || preset("B", &[("castle", 11)], &[]);
        assert_eq!(merge(vanilla(), vec![image(), cells()]).drop_images, ["castle"]);
        assert!(merge(vanilla(), vec![cells(), image()]).drop_images.is_empty());
        let untouched = preset("C", &[("castle", 1)], &[]);
        assert!(merge(vanilla(), vec![image(), untouched]).drop_images.is_empty());
    }
}
