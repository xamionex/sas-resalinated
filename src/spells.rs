//! Spell sidecar models (`spell_defs.json`, `spell_scripts.json`) and custom spell helpers.
//!
//! The binary loot catalogs keep the game's original layout. Extra spell properties and scripts
//! live in sidecar JSON keyed by the loot item's internal name, written per preset and deployed
//! under the loader override root on Apply.

use crate::script::graph::{GRAPH_SCHEMA_VERSION, GraphScript, migrate_legacy_script};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const SPELL_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    SPELL_SCHEMA_VERSION
}
pub const SPELL_DEFS_FILE: &str = "spell_defs.json";
pub const SPELL_SCRIPTS_FILE: &str = "spell_scripts.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpellDefsFile {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub spells: BTreeMap<String, SpellDef>,
}

impl Default for SpellDefsFile {
    fn default() -> Self {
        Self {
            schema_version: SPELL_SCHEMA_VERSION,
            spells: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpellScriptsFile {
    #[serde(default = "default_graph_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub scripts: BTreeMap<String, GraphScript>,
}

impl Default for SpellScriptsFile {
    fn default() -> Self {
        Self {
            schema_version: GRAPH_SCHEMA_VERSION,
            scripts: BTreeMap::new(),
        }
    }
}

fn default_graph_schema() -> u32 {
    GRAPH_SCHEMA_VERSION
}

#[derive(Deserialize)]
struct LegacyScriptsFile {
    #[serde(default)]
    #[allow(dead_code)]
    schema_version: u32,
    #[serde(default)]
    scripts: BTreeMap<String, crate::script::ast::ScriptDef>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ElementDamage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blunt: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slash: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poison: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lightning: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holy: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arcane: Option<[f32; 2]>,
}

impl ElementDamage {
    pub fn is_empty(&self) -> bool {
        self.blunt.is_none()
            && self.slash.is_none()
            && self.poison.is_none()
            && self.fire.is_none()
            && self.lightning.is_none()
            && self.holy.is_none()
            && self.arcane.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpellAffix {
    pub eid: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub duration: String,
    #[serde(default)]
    pub property: String,
}

/// Extended spell definition. Every field is optional so a preset only stores what it changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpellDef {
    /// Script id in `spell_scripts.json`. Empty means no script binding.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub script_id: String,
    /// Desalinated style action effect name for built-in behavior swapping.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub action_effect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_cost: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamina_cost: Option<f32>,
    /// none, fire, lit, blood
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub balance_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance_value: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_damage: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missile_speed: Option<f32>,
    /// Base stat used for scaling: wisdom, magic, balanced, spirit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scale_stat: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage: Option<ElementDamage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stagger: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affixes: Vec<SpellAffix>,
    /// SaS2 consumables: run the script instead of the item's own effect.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replace_effect: bool,
    /// With replace_effect, do not use one item up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_item: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

impl SpellDef {
    pub fn is_default(&self) -> bool {
        self == &SpellDef::default()
    }

    pub fn prune_defaults(&mut self) {
        if self.damage.as_ref().is_some_and(|d| d.is_empty()) {
            self.damage = None;
        }
    }
}

pub fn merge_spell_defs(base: &mut SpellDefsFile, overlay: &SpellDefsFile) {
    for (name, def) in &overlay.spells {
        let mut def = def.clone();
        def.prune_defaults();
        if def.is_default() {
            base.spells.remove(name);
        } else {
            base.spells.insert(name.clone(), def);
        }
    }
}

pub fn merge_spell_scripts(base: &mut SpellScriptsFile, overlay: &SpellScriptsFile) {
    for (id, script) in &overlay.scripts {
        if script.is_empty() {
            base.scripts.remove(id);
        } else {
            let mut script = script.clone();
            script.id = id.clone();
            base.scripts.insert(id.clone(), script);
        }
    }
}

/// Parse a spell_scripts.json byte buffer. Schema version 1 linear scripts are migrated to
/// schema version 2 graphs automatically.
pub fn spell_scripts_from_bytes(data: &[u8]) -> Result<SpellScriptsFile, String> {
    if data.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(SpellScriptsFile::default());
    }
    let value: serde_json::Value = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    let version = value
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u32;
    if version > GRAPH_SCHEMA_VERSION {
        return Err(format!(
            "script schema version {} is newer than supported version {}",
            version, GRAPH_SCHEMA_VERSION
        ));
    }
    if version <= 1 {
        let legacy: LegacyScriptsFile =
            serde_json::from_value(value).map_err(|e| e.to_string())?;
        let mut file = SpellScriptsFile::default();
        for (id, script) in legacy.scripts {
            let name = if script.name.is_empty() {
                id.clone()
            } else {
                script.name.clone()
            };
            let mut migrated = migrate_legacy_script(&id, &name, &script);
            migrated.id = id.clone();
            file.scripts.insert(id, migrated);
        }
        Ok(file)
    } else {
        let file: SpellScriptsFile = serde_json::from_value(value).map_err(|e| e.to_string())?;
        Ok(file)
    }
}

pub fn load_json_file<T: DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    if !path.exists() {
        return Ok(T::default());
    }
    let data = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    if data.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(T::default());
    }
    serde_json::from_slice(&data).map_err(|e| format!("{}: {}", path.display(), e))
}

pub fn load_spell_defs(path: &Path) -> Result<SpellDefsFile, String> {
    let defs: SpellDefsFile = load_json_file(path)?;
    if defs.schema_version > SPELL_SCHEMA_VERSION {
        return Err(format!(
            "{}: schema version {} is newer than supported version {}",
            path.display(),
            defs.schema_version,
            SPELL_SCHEMA_VERSION
        ));
    }
    Ok(defs)
}

pub fn load_spell_scripts(path: &Path) -> Result<SpellScriptsFile, String> {
    if !path.exists() {
        return Ok(SpellScriptsFile::default());
    }
    let data = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    spell_scripts_from_bytes(&data).map_err(|e| format!("{}: {}", path.display(), e))
}

pub fn write_spell_defs(path: &Path, defs: &SpellDefsFile) -> Result<(), String> {
    write_pretty(path, defs)
}

pub fn write_spell_scripts(path: &Path, scripts: &SpellScriptsFile) -> Result<(), String> {
    let mut copy = scripts.clone();
    copy.schema_version = GRAPH_SCHEMA_VERSION;
    write_pretty(path, &copy)
}

pub fn write_pretty<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, data).map_err(|e| e.to_string())
}

/// Warn about spell defs that reference a script id that does not exist.
pub fn missing_script_references(defs: &SpellDefsFile, scripts: &SpellScriptsFile) -> Vec<String> {
    defs.spells
        .iter()
        .filter(|(_, def)| {
            !def.script_id.is_empty() && !scripts.scripts.contains_key(&def.script_id)
        })
        .map(|(name, def)| format!("{} references missing script '{}'", name, def.script_id))
        .collect()
}

pub fn unique_name<'a>(existing: impl Iterator<Item = &'a str>, base: &str) -> String {
    let names: std::collections::HashSet<&str> = existing.collect();
    if !names.contains(base) {
        return base.to_string();
    }
    let mut i = 2usize;
    loop {
        let candidate = format!("{}_{}", base, i);
        if !names.contains(candidate.as_str()) {
            return candidate;
        }
        i += 1;
    }
}

/// Append a new custom spell item to Salt and Sanctuary's magic category (5).
/// Returns the unique internal loot name. Existing entries keep their indices.
pub fn add_sas1_spell(
    loot: &mut sas_parser::sas1::LootCatalog,
    display_name: Option<&str>,
) -> Result<String, String> {
    use sas_parser::sas1::catalog::{LOOT_CATEGORIES, LOOT_LANGUAGES, LootDef, upgrade_path_count, value_count};
    while loot.categories.len() < LOOT_CATEGORIES {
        loot.categories.push(Default::default());
    }
    let name = {
        let existing = loot
            .categories
            .iter()
            .flat_map(|c| c.items.iter().map(|i| i.name.as_str()));
        unique_name(existing, "custom_spell")
    };
    let category = 5i32;
    let mut def = LootDef {
        name: name.clone(),
        category,
        loot_type: 0,
        upgrade_fac: 1.0,
        ..Default::default()
    };
    def.title = vec![String::new(); LOOT_LANGUAGES];
    def.desc = vec![String::new(); LOOT_LANGUAGES];
    let title = display_name.unwrap_or("Custom Spell").to_string();
    def.title[0] = title.clone();
    def.title[12] = format!("{} - [u2]", title);
    def.values = vec![0.0; value_count(category)];
    // Magic.GetBaseCost reads values[2].
    if def.values.len() >= 3 {
        def.values[2] = 10.0;
    }
    def.upgrade_path = vec![Default::default(); upgrade_path_count(category)];
    loot.categories[category as usize].items.push(def);
    Ok(name)
}

/// Append a new custom runic art item to Salt and Sacrifice's loot catalog (type 7 = magic).
/// Returns the unique internal loot name.
pub fn add_sas2_spell(
    catalog: &mut sas_parser::loot_catalog::LootCatalog,
    display_name: Option<&str>,
) -> Result<String, String> {
    use sas_parser::loot_catalog::{LootDef, LootField, LootFieldValue};
    let name = {
        let existing = catalog.loot_defs.iter().map(|d| d.name.as_str());
        unique_name(existing, "custom_spell")
    };
    // Copy flags from a vanilla magic item so the spell behaves like a normal rune by default.
    let flags = catalog
        .loot_defs
        .iter()
        .find(|d| d.type_ == 7)
        .map(|d| d.flags.clone())
        .unwrap_or_default();
    let mut title = vec![String::new(); 20];
    let label = display_name.unwrap_or("Custom Spell").to_string();
    title[0] = label;
    let def = LootDef {
        id: 0,
        name: name.clone(),
        title,
        description: vec![String::new(); 20],
        type_: 7,
        sub_type: 0,
        cost: 100.0,
        img: -1,
        alt_img: -1,
        texture: String::new(),
        fields: vec![
            LootField {
                id: 0,
                data_type: 0,
                value: LootFieldValue::Float(10.0),
            },
            LootField {
                id: 1,
                data_type: 6,
                value: LootFieldValue::Int(3),
            },
            LootField {
                id: 3,
                data_type: 2,
                value: LootFieldValue::Int(5),
            },
            LootField {
                id: 2,
                data_type: 2,
                value: LootFieldValue::Int(0),
            },
        ],
        flags,
        token_loot: String::new(),
        token_cost: 0,
    };
    let idx = catalog.loot_defs.len();
    catalog.by_name.insert(name.clone(), idx);
    catalog.loot_defs.push(def);
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::graph::starter_graph_script;

    #[test]
    fn spell_defs_merge_last_wins_and_empty_removes() {
        let mut base = SpellDefsFile::default();
        let mut overlay = SpellDefsFile::default();
        overlay.spells.insert(
            "lit_bolt".into(),
            SpellDef {
                script_id: "lit_bolt_script".into(),
                focus_cost: Some(7.0),
                ..Default::default()
            },
        );
        overlay.spells.insert(
            "fireball".into(),
            SpellDef {
                focus_cost: Some(20.0),
                ..Default::default()
            },
        );
        merge_spell_defs(&mut base, &overlay);
        assert_eq!(base.spells.len(), 2);
        assert_eq!(base.spells["lit_bolt"].focus_cost, Some(7.0));

        let mut removal = SpellDefsFile::default();
        removal.spells.insert("fireball".into(), SpellDef::default());
        merge_spell_defs(&mut base, &removal);
        assert!(!base.spells.contains_key("fireball"));
        assert!(base.spells.contains_key("lit_bolt"));
    }

    #[test]
    fn scripts_round_trip_and_merge() {
        let mut file = SpellScriptsFile::default();
        let script = starter_graph_script("test_script", "Test Script");
        file.scripts.insert("test_script".into(), script.clone());
        let dir = std::env::temp_dir().join(format!("resalinated-spells-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_spell_scripts(&dir.join(SPELL_SCRIPTS_FILE), &file).unwrap();
        let loaded = load_spell_scripts(&dir.join(SPELL_SCRIPTS_FILE)).unwrap();
        assert_eq!(loaded.scripts["test_script"].graph, script.graph);

        let mut merged = SpellScriptsFile::default();
        merge_spell_scripts(&mut merged, &loaded);
        assert!(merged.scripts.contains_key("test_script"));
        let mut clear = SpellScriptsFile::default();
        clear.scripts.insert("test_script".into(), GraphScript::default());
        merge_spell_scripts(&mut merged, &clear);
        assert!(!merged.scripts.contains_key("test_script"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_script_references_and_unique_names() {
        let mut defs = SpellDefsFile::default();
        defs.spells.insert(
            "lit_bolt".into(),
            SpellDef {
                script_id: "missing_script".into(),
                ..Default::default()
            },
        );
        let scripts = SpellScriptsFile::default();
        let missing = missing_script_references(&defs, &scripts);
        assert_eq!(missing.len(), 1);
        assert!(missing[0].contains("missing_script"));

        let existing = ["custom_spell", "custom_spell_2"];
        assert_eq!(
            unique_name(existing.into_iter(), "custom_spell"),
            "custom_spell_3"
        );
    }

    #[test]
    fn custom_sas1_spell_appends_only() {
        use sas_parser::sas1::catalog::{LOOT_CATEGORIES, LootCatalog};
        let mut loot = LootCatalog {
            categories: vec![Default::default(); LOOT_CATEGORIES],
        };
        let first = add_sas1_spell(&mut loot, Some("Meteor")).unwrap();
        let second = add_sas1_spell(&mut loot, None).unwrap();
        assert_eq!(first, "custom_spell");
        assert_eq!(second, "custom_spell_2");
        assert_eq!(loot.categories[5].items.len(), 2);
        assert_eq!(loot.categories[5].items[0].title[0], "Meteor");
        assert_eq!(loot.categories[5].items[0].values.len(), 3);
        assert_eq!(loot.categories[5].items[0].values[2], 10.0);
        assert_eq!(loot.categories[5].items[0].upgrade_path.len(), 1);
    }

    #[test]
    fn custom_sas2_spell_appends_with_magic_fields() {
        use sas_parser::loot_catalog::LootCatalog;
        let mut catalog = LootCatalog {
            loot_defs: Vec::new(),
            by_name: Default::default(),
            black_starstone_index: None,
            gray_starstone_index: None,
        };
        let name = add_sas2_spell(&mut catalog, Some("Meteor")).unwrap();
        assert_eq!(name, "custom_spell");
        assert_eq!(catalog.loot_defs.len(), 1);
        let def = &catalog.loot_defs[0];
        assert_eq!(def.type_, 7);
        assert_eq!(def.title[0], "Meteor");
        assert_eq!(def.title.len(), 20);
        assert_eq!(def.fields.len(), 4);
        assert!(catalog.by_name.contains_key("custom_spell"));
    }
}
