//! Salt and Sanctuary character class sidecar (`rules/charclass.json`).
//!
//! The game builds its eight starting classes in `ClassCatalog.Init`. This sidecar stores only
//! classes that differ from vanilla, keyed by the stable class key. The loader applies the
//! override after the vanilla init and keeps vanilla behavior when the file is absent.

use sas_parser::sas1::STARTING_CLASSES;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CHARCLASS_SCHEMA_VERSION: u32 = 1;
pub const CHARCLASS_FILE: &str = "rules/charclass.json";
pub const CHARCLASS_TITLE_COUNT: usize = 13;
pub const CHARCLASS_LOADOUT_ROWS: usize = 2;
pub const CHARCLASS_LOADOUT_COLS: usize = 3;
pub const CHARCLASS_BAR_SLOTS: usize = 6;
pub const CHARCLASS_RING_SLOTS: usize = 4;
/// The save format stores only two class skill unlocks.
pub const CHARCLASS_STARTING_SKILL_SLOTS: usize = 2;

/// Stable JSON keys for the eight game classes, in `ClassCatalog` index order.
pub const CHARCLASS_KEYS: [&str; 8] = [
    "knight", "mage", "paladin", "thief", "chef", "cleric", "pauper", "hunter",
];

fn default_schema_version() -> u32 {
    CHARCLASS_SCHEMA_VERSION
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CharacterClassDef {
    /// 13 localized titles. Empty slots keep the game's vanilla localized name.
    #[serde(default)]
    pub titles: Vec<String>,
    #[serde(default)]
    pub helm: String,
    #[serde(default)]
    pub armor: String,
    #[serde(default)]
    pub gloves: String,
    #[serde(default)]
    pub boots: String,
    /// Two loadout rows, each holding mainhand, offhand and charm.
    #[serde(default)]
    pub loadout: Vec<Vec<String>>,
    /// Up to six quick-use consumable slots, including `item/count` entries.
    #[serde(default)]
    pub consumables: Vec<String>,
    /// Up to six incantation slots.
    #[serde(default)]
    pub incantations: Vec<String>,
    /// Up to four starting ring slots.
    #[serde(default)]
    pub rings: Vec<String>,
    /// Two starting skill node ids. `-1` means the slot is empty.
    #[serde(default)]
    pub starting_skills: Vec<i32>,
    #[serde(default)]
    pub starting_level: i32,
}

impl CharacterClassDef {
    pub fn is_empty(&self) -> bool {
        self.titles.iter().all(String::is_empty)
            && self.helm.is_empty()
            && self.armor.is_empty()
            && self.gloves.is_empty()
            && self.boots.is_empty()
            && self
                .loadout
                .iter()
                .all(|row| row.iter().all(String::is_empty))
            && self.consumables.iter().all(String::is_empty)
            && self.incantations.iter().all(String::is_empty)
            && self.rings.iter().all(String::is_empty)
            && self.starting_skills.is_empty()
            && self.starting_level == 0
    }

    /// Pad or trim vectors so the editor can index every slot safely.
    pub fn normalized(mut self) -> Self {
        self.titles
            .resize(CHARCLASS_TITLE_COUNT, String::new());
        self.titles.truncate(CHARCLASS_TITLE_COUNT);

        while self.loadout.len() < CHARCLASS_LOADOUT_ROWS {
            self.loadout
                .push(vec![String::new(); CHARCLASS_LOADOUT_COLS]);
        }
        self.loadout.truncate(CHARCLASS_LOADOUT_ROWS);
        for row in &mut self.loadout {
            row.resize(CHARCLASS_LOADOUT_COLS, String::new());
            row.truncate(CHARCLASS_LOADOUT_COLS);
        }

        self.consumables.resize(CHARCLASS_BAR_SLOTS, String::new());
        self.consumables.truncate(CHARCLASS_BAR_SLOTS);
        self.incantations.resize(CHARCLASS_BAR_SLOTS, String::new());
        self.incantations.truncate(CHARCLASS_BAR_SLOTS);
        self.rings.resize(CHARCLASS_RING_SLOTS, String::new());
        self.rings.truncate(CHARCLASS_RING_SLOTS);
        self.starting_skills
            .resize(CHARCLASS_STARTING_SKILL_SLOTS, -1);
        self.starting_skills
            .truncate(CHARCLASS_STARTING_SKILL_SLOTS);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharacterClassesFile {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Only classes different from vanilla are stored, keyed by `CHARCLASS_KEYS`.
    #[serde(default)]
    pub classes: BTreeMap<String, CharacterClassDef>,
}

impl Default for CharacterClassesFile {
    fn default() -> Self {
        Self {
            schema_version: CHARCLASS_SCHEMA_VERSION,
            classes: BTreeMap::new(),
        }
    }
}

impl CharacterClassesFile {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        if data.iter().all(|b| b.is_ascii_whitespace()) {
            return Ok(Self::default());
        }
        let mut file: Self = serde_json::from_slice(data)
            .map_err(|error| format!("{}: {error}", CHARCLASS_FILE))?;
        if file.schema_version == 0 {
            file.schema_version = CHARCLASS_SCHEMA_VERSION;
        }
        if file.schema_version > CHARCLASS_SCHEMA_VERSION {
            return Err(format!(
                "{} schema_version {} is newer than supported version {}",
                CHARCLASS_FILE, file.schema_version, CHARCLASS_SCHEMA_VERSION
            ));
        }
        Ok(file)
    }

    pub fn prune_empty(&mut self) {
        self.classes.retain(|_, class| !class.is_empty());
    }

    pub fn to_json_bytes(&self) -> Result<Vec<u8>, String> {
        let mut clean = self.clone();
        clean.prune_empty();
        serde_json::to_vec_pretty(&clean)
            .map_err(|error| format!("Failed to serialize {}: {error}", CHARCLASS_FILE))
    }
}

/// Later enabled presets replace earlier entries for the same class. An empty class object
/// removes an earlier override during merge.
pub fn merge_charclasses(base: &mut CharacterClassesFile, overlay: &CharacterClassesFile) {
    for (key, class) in &overlay.classes {
        if class.is_empty() {
            base.classes.remove(key);
        } else {
            base.classes.insert(key.clone(), class.clone().normalized());
        }
    }
}

pub fn class_key(index: usize) -> Option<&'static str> {
    CHARCLASS_KEYS.get(index).copied()
}

pub fn class_index(key: &str) -> Option<usize> {
    CHARCLASS_KEYS
        .iter()
        .position(|candidate| candidate.eq_ignore_ascii_case(key))
}

/// Vanilla definition for one class, built from the parser's starting class table.
pub fn default_class(index: usize) -> CharacterClassDef {
    let class = STARTING_CLASSES
        .get(index)
        .copied()
        .unwrap_or(STARTING_CLASSES[0]);
    let mut titles = vec![String::new(); CHARCLASS_TITLE_COUNT];
    if let Some(first) = titles.first_mut() {
        *first = class.name.to_string();
    }
    let loadout = class
        .loadout
        .iter()
        .map(|row| row.iter().map(|entry| entry.to_string()).collect())
        .collect();
    let mut consumables: Vec<String> = class
        .consumables
        .iter()
        .map(|entry| entry.to_string())
        .collect();
    consumables.resize(CHARCLASS_BAR_SLOTS, String::new());
    let mut incantations: Vec<String> = class
        .incantations
        .iter()
        .map(|entry| entry.to_string())
        .collect();
    incantations.resize(CHARCLASS_BAR_SLOTS, String::new());
    let mut rings: Vec<String> = class.rings.iter().map(|entry| entry.to_string()).collect();
    rings.resize(CHARCLASS_RING_SLOTS, String::new());
    CharacterClassDef {
        titles,
        helm: class.helm.to_string(),
        armor: class.armor.to_string(),
        gloves: class.gloves.to_string(),
        boots: class.boots.to_string(),
        loadout,
        consumables,
        incantations,
        rings,
        starting_skills: class.starting_skills.to_vec(),
        starting_level: class.starting_level,
    }
    .normalized()
}

/// Effective class definition from vanilla plus any sidecar override.
pub fn effective_class(file: &CharacterClassesFile, index: usize) -> CharacterClassDef {
    let Some(key) = class_key(index) else {
        return default_class(0);
    };
    file.classes
        .get(key)
        .cloned()
        .map(CharacterClassDef::normalized)
        .unwrap_or_else(|| default_class(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_game_class_table() {
        let knight = default_class(0);
        assert_eq!(knight.titles[0], "Knight");
        assert_eq!(knight.titles[1], "");
        assert_eq!(knight.armor, "stag_armor");
        assert_eq!(knight.loadout[0][0], "sword");
        assert_eq!(knight.loadout[0][1], "shield_banner");
        assert_eq!(knight.consumables.len(), CHARCLASS_BAR_SLOTS);
        assert_eq!(knight.incantations.len(), CHARCLASS_BAR_SLOTS);
        assert_eq!(knight.rings.len(), CHARCLASS_RING_SLOTS);
        assert_eq!(knight.starting_skills, vec![0, 50]);
        assert_eq!(knight.starting_level, 3);
        assert_eq!(class_index("Mage"), Some(1));
        assert_eq!(class_key(7), Some("hunter"));
    }

    #[test]
    fn file_round_trips_and_merge_prunes_removals() {
        let mut file = CharacterClassesFile::default();
        let mut knight = default_class(0);
        knight.helm = "hero_helm".to_string();
        knight.titles[0] = "Knight Test".to_string();
        knight.starting_level = 5;
        file.classes.insert("knight".to_string(), knight.clone());
        let bytes = file.to_json_bytes().unwrap();
        assert_eq!(CharacterClassesFile::parse(&bytes).unwrap(), file);

        let mut base = CharacterClassesFile::default();
        let mut mage = default_class(1);
        mage.armor = "hero_robe".to_string();
        base.classes.insert("mage".to_string(), mage);
        let mut overlay = CharacterClassesFile::default();
        overlay.classes.insert("knight".to_string(), knight.clone());
        overlay
            .classes
            .insert("mage".to_string(), CharacterClassDef::default());
        merge_charclasses(&mut base, &overlay);
        assert_eq!(base.classes["knight"], knight);
        assert!(!base.classes.contains_key("mage"));
    }

    #[test]
    fn parse_rejects_newer_schema() {
        let json = br#"{"schema_version": 2, "classes": {}}"#;
        assert!(CharacterClassesFile::parse(json).is_err());
    }
}
