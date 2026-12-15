//! Spell asset sidecars: named textures (`rules/texturelist.json`) and custom script VFX
//! sprite sheets (`spell_assets.json`). Models and merge rules are UI-independent so the spell
//! editor, preset flow and tests share them.

use crate::spells::{load_json_file, write_pretty};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const SPELL_ASSETS_SCHEMA_VERSION: u32 = 1;
pub const TEXTURE_LIST_SCHEMA_VERSION: u32 = 1;
pub const SPELL_ASSETS_FILE: &str = "spell_assets.json";
pub const TEXTURE_LIST_FILE: &str = "rules/texturelist.json";
/// Config root relative paths written on Apply.
pub const SPELL_ASSETS_CONFIG_REL: &str = "spell_assets.json";
pub const TEXTURE_LIST_CONFIG_REL: &str = "rules/texturelist.json";

fn default_schema() -> u32 {
    SPELL_ASSETS_SCHEMA_VERSION
}

fn default_fps() -> f32 {
    12.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureListFile {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub textures: BTreeMap<String, TextureEntry>,
}

impl Default for TextureListFile {
    fn default() -> Self {
        Self {
            schema_version: TEXTURE_LIST_SCHEMA_VERSION,
            textures: BTreeMap::new(),
        }
    }
}

impl TextureListFile {
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextureEntry {
    /// PNG file stem under `textures/`. Empty means the texture name itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Vanilla texture sheet whose cell layout this custom texture reuses.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sprite_reference: String,
}

impl TextureEntry {
    pub fn is_empty(&self) -> bool {
        self.file.is_empty() && self.description.is_empty() && self.sprite_reference.is_empty()
    }

    pub fn png_stem<'a>(&'a self, name: &'a str) -> &'a str {
        if self.file.is_empty() { name } else { &self.file }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpellAssetsFile {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub sheets: BTreeMap<String, SpellSheet>,
}

impl Default for SpellAssetsFile {
    fn default() -> Self {
        Self {
            schema_version: SPELL_ASSETS_SCHEMA_VERSION,
            sheets: BTreeMap::new(),
        }
    }
}

impl SpellAssetsFile {
    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpellSheet {
    /// Texture name from `rules/texturelist.json`, or a vanilla texture name overridden by
    /// `textures/<name>.png`. Empty keeps the sheet invalid until a texture is chosen.
    #[serde(default)]
    pub texture: String,
    #[serde(default = "default_fps")]
    pub fps: f32,
    #[serde(default)]
    pub looping: bool,
    #[serde(default)]
    pub cells: Vec<SpellSheetCell>,
}

impl Default for SpellSheet {
    fn default() -> Self {
        Self {
            texture: String::new(),
            fps: default_fps(),
            looping: false,
            cells: Vec::new(),
        }
    }
}

impl SpellSheet {
    pub fn is_empty(&self) -> bool {
        self.texture.is_empty() && self.cells.is_empty() && self.fps == default_fps() && !self.looping
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpellSheetCell {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub width: i32,
    #[serde(default)]
    pub height: i32,
    #[serde(default)]
    pub origin_x: f32,
    #[serde(default)]
    pub origin_y: f32,
}

impl SpellSheetCell {
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0 && self.x >= 0 && self.y >= 0
    }
}

pub fn merge_texture_list(base: &mut TextureListFile, overlay: &TextureListFile) {
    for (name, entry) in &overlay.textures {
        if entry.is_empty() {
            base.textures.remove(name);
        } else {
            base.textures.insert(name.clone(), entry.clone());
        }
    }
}

pub fn merge_spell_assets(base: &mut SpellAssetsFile, overlay: &SpellAssetsFile) {
    for (name, sheet) in &overlay.sheets {
        if sheet.is_empty() {
            base.sheets.remove(name);
        } else {
            base.sheets.insert(name.clone(), sheet.clone());
        }
    }
}

pub fn load_texture_list(path: &Path) -> Result<TextureListFile, String> {
    let file: TextureListFile = load_json_file(path)?;
    if file.schema_version > TEXTURE_LIST_SCHEMA_VERSION {
        return Err(format!(
            "{}: schema version {} is newer than supported version {}",
            path.display(),
            file.schema_version,
            TEXTURE_LIST_SCHEMA_VERSION
        ));
    }
    Ok(file)
}

pub fn load_spell_assets(path: &Path) -> Result<SpellAssetsFile, String> {
    let file: SpellAssetsFile = load_json_file(path)?;
    if file.schema_version > SPELL_ASSETS_SCHEMA_VERSION {
        return Err(format!(
            "{}: schema version {} is newer than supported version {}",
            path.display(),
            file.schema_version,
            SPELL_ASSETS_SCHEMA_VERSION
        ));
    }
    Ok(file)
}

pub fn write_texture_list(path: &Path, file: &TextureListFile) -> Result<(), String> {
    let mut copy = file.clone();
    copy.schema_version = TEXTURE_LIST_SCHEMA_VERSION;
    write_pretty(path, &copy)
}

pub fn write_spell_assets(path: &Path, file: &SpellAssetsFile) -> Result<(), String> {
    let mut copy = file.clone();
    copy.schema_version = SPELL_ASSETS_SCHEMA_VERSION;
    write_pretty(path, &copy)
}

/// Validation warnings/errors for the spell asset editor. Missing PNGs are not checked here.
pub fn validate_spell_assets(
    assets: &SpellAssetsFile,
    textures: &TextureListFile,
) -> Vec<String> {
    let mut errors = Vec::new();
    for (sheet_name, sheet) in &assets.sheets {
        if sheet.texture.trim().is_empty() {
            errors.push(format!("{}: texture is empty", sheet_name));
        } else if !textures.textures.contains_key(&sheet.texture) {
            // Vanilla texture names with a matching textures/<name>.png override are allowed too.
            errors.push(format!(
                "{}: texture '{}' is not in rules/texturelist.json",
                sheet_name, sheet.texture
            ));
        }
        if sheet.fps <= 0.0 || !sheet.fps.is_finite() {
            errors.push(format!("{}: fps must be positive", sheet_name));
        }
        if sheet.cells.is_empty() {
            errors.push(format!("{}: add at least one cell", sheet_name));
        }
        let mut names = std::collections::HashSet::new();
        for (index, cell) in sheet.cells.iter().enumerate() {
            if !cell.is_valid() {
                errors.push(format!(
                    "{}: cell {} needs x >= 0, y >= 0 and positive width and height",
                    sheet_name,
                    index + 1
                ));
            }
            if !cell.name.is_empty() && !names.insert(cell.name.as_str()) {
                errors.push(format!(
                    "{}: duplicate cell name '{}'",
                    sheet_name, cell.name
                ));
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_list_and_assets_merge_and_validate() {
        let mut textures = TextureListFile::default();
        textures.textures.insert(
            "spell_fire".into(),
            TextureEntry {
                file: "spell_fire".into(),
                description: "Fire sheet".into(),
                sprite_reference: "sword_katana".into(),
            },
        );
        assert!(!textures.textures["spell_fire"].is_empty());
        let mut assets = SpellAssetsFile::default();
        assets.sheets.insert(
            "fire_burst".into(),
            SpellSheet {
                texture: "spell_fire".into(),
                fps: 12.0,
                looping: false,
                cells: vec![SpellSheetCell {
                    name: "0".into(),
                    x: 0,
                    y: 0,
                    width: 64,
                    height: 64,
                    origin_x: 32.0,
                    origin_y: 32.0,
                }],
            },
        );
        assert!(validate_spell_assets(&assets, &textures).is_empty());

        let mut overlay = SpellAssetsFile::default();
        overlay.sheets.insert("fire_burst".into(), SpellSheet::default());
        merge_spell_assets(&mut assets, &overlay);
        assert!(assets.sheets.is_empty());

        let mut overlay = TextureListFile::default();
        overlay.textures.insert("spell_fire".into(), TextureEntry::default());
        merge_texture_list(&mut textures, &overlay);
        assert!(textures.textures.is_empty());
    }

    #[test]
    fn validation_reports_missing_texture_and_bad_cells() {
        let mut assets = SpellAssetsFile::default();
        assets.sheets.insert(
            "bad".into(),
            SpellSheet {
                texture: "unknown".into(),
                fps: 0.0,
                looping: false,
                cells: vec![
                    SpellSheetCell::default(),
                    SpellSheetCell {
                        name: "dup".into(),
                        x: 0,
                        y: 0,
                        width: 4,
                        height: 4,
                        origin_x: 0.0,
                        origin_y: 0.0,
                    },
                    SpellSheetCell {
                        name: "dup".into(),
                        x: 0,
                        y: 0,
                        width: 4,
                        height: 4,
                        origin_x: 0.0,
                        origin_y: 0.0,
                    },
                ],
            },
        );
        let errors = validate_spell_assets(&assets, &TextureListFile::default());
        assert!(errors.iter().any(|e| e.contains("not in rules/texturelist.json")));
        assert!(errors.iter().any(|e| e.contains("fps")));
        assert!(errors.iter().any(|e| e.contains("duplicate cell name")));
        assert!(errors.iter().any(|e| e.contains("cell 1")));
    }
}
