//! Importer for Salt and Sanctuary mods made without Resalinated.
//!
//! Reads Desalinated 3.0 and 2.1 mods, weapon packs meant to be pasted into Desalinated, mods that replace the game's data files, and loose textures.

mod baseline;
mod canonical;
mod layouts;
mod loot;
mod rules;
mod skilltree;
mod world;

use crate::app::ResalinatedApp;
use crate::preset::PresetMeta;
use baseline::{Baseline, same, squash};
use layouts::PACK_FILES;
use loot::LootImporter;
use sas_parser::sas1::DialogCatalog;
use sas_parser::sas1::catalog::{LootCatalog, MonsterCatalog};
use sas_parser::sas1::charclass::{
    CHARCLASS_KEYS, CharacterClassDef, CharacterClassesFile, NamedCharacterClassDef,
};
use sas_parser::sas1::map::Sas1Map;
use sas_parser::sas1::skilltree::SkillTreeCatalog;
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use sas_parser::sidecars::{
    CreedItem, CreedItemsFile, LetterScalingFile, LootUpgradeGroup, LootUpgradeMaterial,
    LootUpgradesFile, SIDECAR_SCHEMA_VERSION,
};
use sas_parser::sjson::parse_sjson;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use layouts::recognizes;

#[derive(Clone, Debug, Default)]
pub struct ImportSummary {
    pub mapped: BTreeMap<String, usize>,
    pub unmapped: BTreeMap<String, usize>,
    pub warnings: Vec<String>,
    /// Parts of the mod that could not be used, with the items they belong to.
    pub skipped: BTreeMap<String, Vec<String>>,
}

impl ImportSummary {
    fn mapped(&mut self, key: &str, count: usize) {
        if count > 0 {
            *self.mapped.entry(key.to_string()).or_default() += count;
        }
    }

    fn unmapped_field(&mut self, key: &str) {
        *self.unmapped.entry(key.to_string()).or_default() += 1;
    }

    fn warning(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    fn skipped(&mut self, reason: &str, item: &str) {
        let items = self.skipped.entry(reason.to_string()).or_default();
        if !items.iter().any(|known| known == item) {
            items.push(item.to_string());
        }
    }

    pub fn report(&self) -> String {
        let mut out = String::new();
        out.push_str("Import summary\n");
        for (key, count) in &self.mapped {
            out.push_str(&format!("- {key}: {count}\n"));
        }
        if !self.unmapped.is_empty() {
            out.push_str("\nUnmapped fields\n");
            for (key, count) in &self.unmapped {
                out.push_str(&format!("- {key} ({count})\n"));
            }
        }
        if !self.skipped.is_empty() {
            out.push_str("\nNot carried over\n");
            for (reason, items) in &self.skipped {
                let shown = items
                    .iter()
                    .take(12)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = items.len().saturating_sub(12);
                let more = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                out.push_str(&format!("- {reason}: {shown}{more}\n"));
            }
        }
        if !self.warnings.is_empty() {
            out.push_str("\nWarnings\n");
            for warning in &self.warnings {
                out.push_str(&format!("- {warning}\n"));
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default)]
pub struct ImportedPreset {
    pub files: BTreeMap<String, Vec<u8>>,
    pub loot: Option<LootCatalog>,
    pub monsters: Option<MonsterCatalog>,
    pub summary: ImportSummary,
}

fn read_sjson(root: &Path, relative: &str, summary: &mut ImportSummary) -> Option<Value> {
    let path = root.join(relative);
    if !path.exists() {
        return None;
    }
    match std::fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|text| parse_sjson(&text))
    {
        Ok(value) => Some(value),
        Err(error) => {
            summary.warning(format!("{relative}: {error}"));
            None
        }
    }
}

fn i32_of(value: Option<&Value>, fallback: i32) -> i32 {
    value
        .and_then(Value::as_f64)
        .map(|value| value as i32)
        .unwrap_or(fallback)
}

fn str_of<'a>(value: Option<&'a Value>, fallback: &'a str) -> &'a str {
    value.and_then(Value::as_str).unwrap_or(fallback)
}

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|array| {
            array
                .iter()
                .map(|entry| entry.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn pad_strings(values: Vec<String>, count: usize) -> Vec<String> {
    let mut values = values;
    values.resize(count, String::new());
    values.truncate(count);
    values
}

fn write_json_file(
    imported: &mut ImportedPreset,
    path: &str,
    value: &impl serde::Serialize,
) -> Result<(), String> {
    imported.files.insert(
        path.to_string(),
        serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?,
    );
    Ok(())
}

fn map_creeds(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Array(rows)) = read_sjson(root, "creeds/creeditems.sjson", &mut summary) {
        let mut creeds = BTreeMap::new();
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let id = i32_of(object.get("ID"), 0);
            let base = Baseline::get().row("creeds/creeditems.sjson", &id.to_string());
            if id <= 0 || base.is_some_and(|base| same(&row, &Value::Object(base.clone()))) {
                continue;
            }
            let mut all = string_array(object.get("consumable"));
            while all.len() > 4 && all.last().is_some_and(String::is_empty) {
                all.pop();
            }
            if all.len() > 4 {
                summary.warning(format!(
                    "Creed {id}: kept 4 consumables and dropped {} extra slots.",
                    all.len() - 4
                ));
            }
            let consumables = pad_strings(all, 4);
            creeds.insert(
                id.to_string(),
                CreedItem {
                    id,
                    alt_monster_str: str_of(object.get("altMonsterStr"), "").to_string(),
                    consumables,
                },
            );
        }
        summary.mapped("creed items", creeds.len());
        if !creeds.is_empty() {
            let file = CreedItemsFile {
                schema_version: SIDECAR_SCHEMA_VERSION,
                creeds,
            };
            let _ = write_json_file(imported, crate::sidecars::CREED_ITEMS_FILE, &file);
        }
    }
    imported.summary = summary;
}

fn map_helpers(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Object(entries)) =
        read_sjson(root, "loot/helpers/letterscaling.sjson", &mut summary)
    {
        let mut file = LetterScalingFile::default();
        for (key, value) in entries {
            let usual = crate::sidecars::LETTER_ROWS
                .iter()
                .find(|row| row.1 == key)
                .map(|row| row.2);
            // Desalinated's scaling numbers and their letters are 1.25 times the game's.
            if let Some(number) = value.as_f64().map(|number| number / loot::SCALING)
                && usual.is_none_or(|usual| (usual - number as f32).abs() > 0.01)
            {
                file.entries.insert(key, number as f32);
            }
        }
        summary.mapped("letter scaling entries", file.entries.len());
        if !file.entries.is_empty() {
            let _ = write_json_file(imported, crate::sidecars::LETTER_SCALING_FILE, &file);
        }
    }
    if let Some(Value::Array(groups)) =
        read_sjson(root, "loot/helpers/lootupgrades.sjson", &mut summary)
    {
        let mut file = LootUpgradesFile::default();
        for group in groups {
            let Some(object) = group.as_object() else { continue };
            let name = str_of(object.get("name"), "").trim();
            let base = Baseline::get().row("loot/helpers/lootupgrades.sjson", name);
            if name.is_empty()
                || base.is_some_and(|base| same(&group, &Value::Object(base.clone())))
            {
                continue;
            }
            let mut materials = Vec::new();
            if let Some(Value::Array(list)) = object.get("materials") {
                for material in list {
                    let Some(mat) = material.as_object() else { continue };
                    let material_name = str_of(mat.get("name"), "").trim();
                    if material_name.is_empty() {
                        continue;
                    }
                    materials.push(LootUpgradeMaterial {
                        name: material_name.to_string(),
                        req_count: i32_of(mat.get("reqCount"), 1),
                        salt_cost: i32_of(mat.get("saltCost"), 0),
                    });
                }
            }
            file.groups.insert(
                name.to_string(),
                LootUpgradeGroup { materials, items: Vec::new() },
            );
        }
        summary.mapped("loot upgrade groups", file.groups.len());
        if !file.groups.is_empty() {
            let _ = write_json_file(imported, crate::sidecars::LOOT_UPGRADES_FILE, &file);
        }
    }
    imported.summary = summary;
}

fn map_classes(root: &Path, imported: &mut ImportedPreset, skill_ids: &BTreeMap<String, i32>) {
    let mut summary = std::mem::take(&mut imported.summary);
    let mut legacy_21 = false;
    let rows = if let Some(Value::Array(rows)) =
        read_sjson(root, "characters/charclass.sjson", &mut summary)
    {
        let mine = squash(&Value::Array(rows.clone()));
        if Baseline::get()
            .file("characters/charclass.sjson")
            .is_some_and(|base| same(&mine, base))
        {
            imported.summary = summary;
            return;
        }
        Some(rows)
    } else if let Some(Value::Array(rows)) =
        read_sjson(root, "charclass/charclass.sjson", &mut summary)
    {
        legacy_21 = true;
        Some(rows)
    } else {
        None
    };
    let Some(rows) = rows else {
        imported.summary = summary;
        return;
    };
    let mut file = CharacterClassesFile::default();
    for (index, row) in rows.iter().enumerate() {
        let Some(object) = row.as_object() else { continue };
        let class = if legacy_21 {
            let title_text = str_of(object.get("eid_name"), "").trim();
            let title = pad_strings(
                vec![if title_text.is_empty() {
                    format!("Class {}", index + 1)
                } else {
                    title_text.to_string()
                }],
                13,
            );
            let loadout = object
                .get("loadout")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .map(|row| {
                            let values = string_array(Some(row));
                            vec![
                                values.first().cloned().unwrap_or_default(),
                                values.get(1).cloned().unwrap_or_default(),
                                values.get(2).cloned().unwrap_or_default(),
                            ]
                        })
                        .collect()
                })
                .unwrap_or_default();
            let raw_skills = object
                .get("startingSkill")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if raw_skills.len() > 2 {
                summary.warning(format!(
                    "Class {}: kept 2 starting skills and dropped {} extra slots.",
                    title.first().map(String::as_str).unwrap_or("class"),
                    raw_skills.len() - 2
                ));
            }
            let starting_skills = raw_skills
                .iter()
                .take(2)
                .map(|value| {
                    value
                        .as_i64()
                        .map(|id| id as i32)
                        .or_else(|| value.as_f64().map(|id| id as i32))
                        .unwrap_or(-1)
                })
                .collect();
            CharacterClassDef {
                titles: title,
                helm: str_of(object.get("helm"), "").to_string(),
                armor: str_of(object.get("armor"), "").to_string(),
                gloves: str_of(object.get("gloves"), "").to_string(),
                boots: str_of(object.get("boots"), "").to_string(),
                loadout,
                consumables: string_array(object.get("consumable")),
                incantations: string_array(object.get("incantation")),
                rings: string_array(object.get("ring")),
                starting_skills,
                starting_level: i32_of(object.get("startingLevel"), 1),
            }
            .normalized()
        } else {
            let title = pad_strings(string_array(object.get("title")), 13);
            let armor = object.get("armorSlots").and_then(Value::as_object);
            let mut loadout = Vec::new();
            if let Some(Value::Array(rows)) = object.get("weaponLoadout") {
                for row in rows {
                    let Some(obj) = row.as_object() else { continue };
                    loadout.push(vec![
                        str_of(obj.get("mainhand"), "").to_string(),
                        str_of(obj.get("offhand"), "").to_string(),
                        str_of(obj.get("charm"), "").to_string(),
                    ]);
                }
            }
            let rings = object
                .get("ringSlots")
                .and_then(Value::as_object)
                .and_then(|rings| rings.get("rings"))
                .map(|value| string_array(Some(value)))
                .unwrap_or_default();
            let consumables = object
                .get("consumables")
                .and_then(Value::as_object)
                .and_then(|value| value.get("items"))
                .map(|value| string_array(Some(value)))
                .unwrap_or_default();
            let incantations = object
                .get("incantations")
                .and_then(Value::as_object)
                .and_then(|value| value.get("items"))
                .map(|value| string_array(Some(value)))
                .unwrap_or_default();
            let skill_names = string_array(object.get("startingSkills"));
            if skill_names.len() > 2 {
                summary.warning(format!(
                    "Class {}: kept 2 starting skills and dropped {} extra slots.",
                    title.first().map(String::as_str).unwrap_or("class"),
                    skill_names.len() - 2
                ));
            }
            let mut starting_skills = Vec::new();
            for name in skill_names.iter().take(2) {
                if name.eq_ignore_ascii_case("none") || name.is_empty() {
                    starting_skills.push(-1);
                } else if let Some(id) = skill_ids.get(name) {
                    starting_skills.push(*id);
                } else {
                    summary.warning(format!(
                        "Class skill '{name}' was not found in the imported skill tree."
                    ));
                    starting_skills.push(-1);
                }
            }
            CharacterClassDef {
                titles: title,
                helm: armor
                    .map(|a| str_of(a.get("helm"), "").to_string())
                    .unwrap_or_default(),
                armor: armor
                    .map(|a| str_of(a.get("armor"), "").to_string())
                    .unwrap_or_default(),
                gloves: armor
                    .map(|a| str_of(a.get("gloves"), "").to_string())
                    .unwrap_or_default(),
                boots: armor
                    .map(|a| str_of(a.get("boots"), "").to_string())
                    .unwrap_or_default(),
                loadout,
                consumables,
                incantations,
                rings,
                starting_skills,
                starting_level: i32_of(object.get("startingLevel"), 1),
            }
            .normalized()
        };
        if index < CHARCLASS_KEYS.len() {
            file.classes.insert(CHARCLASS_KEYS[index].to_string(), class);
        } else {
            let key = format!("custom_{}", index + 1);
            file.custom_classes
                .push(NamedCharacterClassDef { key, class });
        }
    }
    summary.mapped("classes", rows.len());
    if let Ok(bytes) = file.to_json_bytes() {
        imported
            .files
            .insert(crate::charclass::CHARCLASS_FILE.into(), bytes);
    }
    imported.summary = summary;
}

/// The game's own data, which mods are applied to.
#[derive(Default)]
pub struct GameData {
    pub classic: bool,
    pub root: Option<PathBuf>,
    pub loot: Option<LootCatalog>,
    pub monsters: Option<MonsterCatalog>,
    pub dialog: Option<DialogCatalog>,
    pub sheets: Option<TextureSheetCatalog>,
    pub skill_tree: Option<SkillTreeCatalog>,
}

impl GameData {
    pub fn from_app(app: &ResalinatedApp) -> Self {
        let sas1 = &app.sas1;
        Self {
            classic: sas1.classic,
            root: sas1.root.clone(),
            loot: sas1.vanilla_loot.clone(),
            monsters: sas1.vanilla_monsters.clone(),
            dialog: sas1.vanilla_dialog.clone(),
            sheets: sas1.vanilla_sheets.clone().or_else(|| sas1.sheets.clone()),
            skill_tree: sas1.root.as_ref().and_then(|root| {
                SkillTreeCatalog::load(&crate::skilltree::skilltree_game_path(root, sas1.classic))
                    .ok()
            }),
        }
    }

    fn variant(&self) -> &'static str {
        crate::sas1_resalinated::variant_name(self.classic)
    }
}

/// Merchant stock of a weapon pack: quoted names separated by commas.
fn pack_stock(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

fn read_pack_rows(path: &Path, summary: &mut ImportSummary) -> Vec<Value> {
    let parsed = std::fs::read_to_string(path)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            parse_sjson(&format!(
                "[{}]",
                text.trim_start_matches('\u{feff}')
                    .trim()
                    .trim_end_matches(',')
            ))
        });
    match parsed {
        Ok(Value::Array(rows)) => rows,
        Ok(_) => Vec::new(),
        Err(error) => {
            summary.warning(format!("{}: {error}", path.display()));
            Vec::new()
        }
    }
}

/// Damage of 2.1's named missiles.
fn missiles(root: &Path, summary: &mut ImportSummary) -> BTreeMap<String, Value> {
    let Some(Value::Array(rows)) = read_sjson(root, "missiles/missiles.sjson", summary) else {
        return BTreeMap::new();
    };
    rows.iter()
        .filter_map(Value::as_object)
        .filter_map(|row| {
            let damage = canonical::damage(row.get("weaponDamage")?)?;
            Some((str_of(row.get("name"), "").trim().to_string(), damage))
        })
        .collect()
}

/// Store a map after checking that it reads. The edition's own map is not worth storing.
fn import_map(path: &Path, variant: &str, game: &GameData, imported: &mut ImportedPreset) {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return imported
                .summary
                .warning(format!("{}: {error}", path.display()));
        }
    };
    let own = |variant: &str| {
        let root = game.root.as_ref()?;
        std::fs::read(
            root.join("map/data")
                .join(variant)
                .join(crate::map_editor::MAP_FILE),
        )
        .ok()
    };
    if ["classic", "enhanced"]
        .iter()
        .any(|variant| own(variant).as_ref() == Some(&bytes))
    {
        return;
    }
    if let Some(sheets) = &game.sheets
        && let Err(error) = Sas1Map::from_bytes(&bytes, sheets)
    {
        return imported
            .summary
            .warning(format!("{} is not a usable map: {error}", path.display()));
    }
    let target = format!("assets/map/data/{variant}/{}", crate::map_editor::MAP_FILE);
    if imported.files.insert(target, bytes).is_none() {
        imported.summary.mapped("map", 1);
    }
}

/// Files that replace the game's own, for the edition being edited or the only edition the mod has.
fn import_game_files(
    files: &[(PathBuf, String)],
    game: &GameData,
    imported: &mut ImportedPreset,
) -> DialogCatalog {
    let mut dialog = DialogCatalog::default();
    let variant = game.variant();
    let other = crate::sas1_resalinated::variant_name(!game.classic);
    for (path, relative) in files {
        let twin = relative.replace(&format!("/{other}/"), &format!("/{variant}/"));
        if twin != *relative {
            if files.iter().any(|(_, known)| *known == twin) {
                continue;
            }
            imported.summary.warning(format!(
                "{relative} was made for the {other} edition and was used for {variant}."
            ));
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                imported
                    .summary
                    .warning(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let result = if relative.ends_with("loot.zlx") {
            LootCatalog::from_bytes(&bytes).map(|mut loot| {
                let mut catalog = imported
                    .loot
                    .take()
                    .or_else(|| game.loot.clone())
                    .unwrap_or_default();
                let before = catalog.clone();
                let known = before.name_index();
                for item in loot
                    .categories
                    .iter_mut()
                    .flat_map(|category| &mut category.items)
                {
                    if let Some((category, index)) = known.get(&item.name) {
                        let own = &before.categories[*category].items[*index];
                        world::keep_translations(&mut item.title, &own.title);
                        world::keep_translations(&mut item.desc, &own.desc);
                    }
                }
                crate::sas1_resalinated::merge_loot(&mut catalog, &loot);
                let (mut changed, mut added) = (0, 0);
                for item in loot.flat_iter() {
                    match known
                        .get(&item.name)
                        .map(|(category, index)| &before.categories[*category].items[*index])
                    {
                        Some(old) if old == item => {}
                        Some(_) => changed += 1,
                        None => added += 1,
                    }
                }
                imported.summary.mapped("items changed", changed);
                imported.summary.mapped("items added", added);
                imported.loot = Some(catalog);
            })
        } else if relative.ends_with("monsters.zox") {
            MonsterCatalog::from_bytes(&bytes).map(|mut monsters| {
                let mut catalog = imported
                    .monsters
                    .take()
                    .or_else(|| game.monsters.clone())
                    .unwrap_or_default();
                for monster in &mut monsters.monsters {
                    if let Some(own) = catalog.monsters.iter().find(|own| own.name == monster.name)
                    {
                        world::keep_translations(&mut monster.title, &own.title);
                        world::keep_translations(&mut monster.desc, &own.desc);
                    }
                }
                let changed = monsters
                    .monsters
                    .iter()
                    .filter(|monster| !catalog.monsters.contains(monster))
                    .count();
                crate::sas1_resalinated::merge_monsters(&mut catalog, &monsters);
                imported.summary.mapped("monsters changed", changed);
                imported.monsters = Some(catalog);
            })
        } else if relative.ends_with("dialog.zdx") {
            DialogCatalog::from_bytes(&bytes).map(|mut mod_dialog| {
                let base = game.dialog.clone().unwrap_or_default();
                for npc in &mut mod_dialog.npcs {
                    let Some(own) = base.find_npc(&npc.name) else {
                        continue;
                    };
                    for node in &mut npc.nodes {
                        let Some(own) = own.nodes.iter().find(|own| own.name == node.name) else {
                            continue;
                        };
                        world::keep_translations(&mut node.text, &own.text);
                        for (option, own) in node.options.iter_mut().zip(&own.options) {
                            world::keep_translations(&mut option.text, &own.text);
                        }
                    }
                }
                let delta = sas_parser::sas1::dialog::dialog_delta(&base, &mod_dialog);
                imported.summary.mapped(
                    "dialog pages changed",
                    delta.npcs.iter().map(|npc| npc.nodes.len()).sum(),
                );
                sas_parser::sas1::dialog::merge_dialog(&mut dialog, &delta);
            })
        } else {
            if relative.starts_with("map/") {
                import_map(path, variant, game, imported);
            } else {
                imported.files.insert(format!("assets/{twin}"), bytes);
                imported.summary.mapped("other game files", 1);
            }
            Ok(())
        };
        if let Err(error) = result {
            imported.summary.warning(format!("{relative}: {error}"));
        }
    }
    dialog
}

/// Read a mod folder of any supported layout.
pub fn import_mod(source: &Path, game: &GameData) -> Result<ImportedPreset, String> {
    let layout = layouts::detect(source);
    if layout.is_empty() {
        return Err(format!(
            "{} has nothing to import. Supported are Desalinated mods, weapon packs for Desalinated, mods with the game's data files, and .xnb textures.",
            source.display()
        ));
    }
    let mut imported = ImportedPreset::default();
    let mut dialog = import_game_files(&layout.game_files, game, &mut imported);
    let mut texture_lists = Vec::new();

    let mut rows: Vec<(usize, bool, Vec<Value>)> = Vec::new();
    let mut missile_damage = BTreeMap::new();
    if let Some((root, legacy)) = &layout.gamedata {
        rules::rules(root, &mut imported);
        rules::hit_table(root, &mut imported);
        map_creeds(root, &mut imported);
        map_helpers(root, &mut imported);
        let skill_ids = skilltree::skill_tree(root, game, &mut imported);
        map_classes(root, &mut imported, &skill_ids);
        missile_damage = missiles(root, &mut imported.summary);
        for (category, file) in canonical::FILES.iter().enumerate() {
            if let Some(Value::Array(list)) = read_sjson(root, file, &mut imported.summary) {
                rows.push((category, *legacy, list));
            }
        }
        if let Some(Value::Array(list)) =
            read_sjson(root, "monsters/monsters.sjson", &mut imported.summary)
        {
            match &game.monsters {
                Some(monsters) => {
                    if let Some(catalog) = world::monsters(&list, monsters, &mut imported.summary) {
                        imported.monsters = Some(catalog);
                    }
                }
                None => imported
                    .summary
                    .warning("Monsters were skipped because the game folder is not set."),
            }
        }
        if let Some(Value::Array(list)) =
            read_sjson(root, "dialog/dialog.sjson", &mut imported.summary)
        {
            match &game.dialog {
                Some(own) => {
                    let delta = world::dialog(&list, own, &mut imported.summary);
                    sas_parser::sas1::dialog::merge_dialog(&mut dialog, &delta);
                }
                None => imported
                    .summary
                    .warning("Dialog was skipped because the game folder is not set."),
            }
        }
        texture_lists.extend(read_sjson(
            root,
            "textures/texturelist.sjson",
            &mut imported.summary,
        ));
    }
    let mut stock = Vec::new();
    for pack in &layout.packs {
        for (file, category) in PACK_FILES {
            let path = pack.join(file);
            if path.exists() {
                rows.push((
                    category,
                    false,
                    read_pack_rows(&path, &mut imported.summary),
                ));
            }
        }
        if let Ok(text) = std::fs::read_to_string(pack.join("dialog.txt")) {
            stock.extend(pack_stock(&text));
        }
        let list = pack.join("texturelist.txt");
        if list.exists() {
            texture_lists.push(Value::Array(read_pack_rows(&list, &mut imported.summary)));
        }
    }
    if !rows.is_empty() {
        let start = imported.loot.take().or_else(|| game.loot.clone());
        let mut importer = LootImporter::new(
            start.as_ref(),
            game.classic,
            missile_damage,
            &mut imported.summary,
        );
        for (category, legacy, list) in &rows {
            importer.import(*category, *legacy, list);
        }
        let out = importer.out;
        if start.as_ref() != Some(&out.catalog) {
            imported.loot = Some(out.catalog);
        }
        if !out.item_ext.items.is_empty() {
            write_json_file(&mut imported, crate::sidecars::ITEM_EXT_FILE, &out.item_ext)?;
        }
        if !out.spells.spells.is_empty() {
            write_json_file(&mut imported, crate::spells::SPELL_DEFS_FILE, &out.spells)?;
        }
        if !out.projectiles.is_empty() {
            imported.files.insert(
                crate::projectile_rules::PROJECTILES_FILE.into(),
                out.projectiles.to_bytes()?,
            );
        }
    }
    if !stock.is_empty() {
        let result = match &game.dialog {
            Some(own) => world::stock(&stock, own, &mut dialog),
            None => Err(
                "The new items are not sold anywhere because the game folder is not set.".into(),
            ),
        };
        match result {
            Ok(()) => imported
                .summary
                .mapped("items added to the nomad's shop", stock.len()),
            Err(error) => imported.summary.warning(error),
        }
    }
    if !dialog.npcs.is_empty() {
        let bytes = dialog.to_bytes().map_err(|error| error.to_string())?;
        imported.files.insert("shop_edits.zdx".into(), bytes);
    }
    // A mod can ship the same map more than once. The first usable one counts.
    for map in &layout.maps {
        import_map(map, game.variant(), game, &mut imported);
    }
    let known = game
        .sheets
        .as_ref()
        .map(|sheets| sheets.by_name.keys().cloned().collect())
        .unwrap_or_default();
    world::textures(&texture_lists, source, &known, &mut imported);
    if imported.files.is_empty() && imported.loot.is_none() && imported.monsters.is_none() {
        let mut error = String::from("The mod does not change anything that can be imported.");
        if !imported.summary.skipped.is_empty() || !imported.summary.warnings.is_empty() {
            error = format!("{error}\n{}", imported.summary.report());
        }
        return Err(error);
    }
    Ok(imported)
}

fn unique_import_folder(app: &ResalinatedApp, base: &str) -> String {
    let base = Some(crate::preset::sanitize_folder_name(base))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "mod".into());
    let taken = |name: &str| {
        app.preset_manager
            .installed_presets()
            .iter()
            .any(|preset| preset.folder_name == name)
            || app.preset_manager.presets_dir().join(name).exists()
    };
    let mut candidate = format!("imported_{base}");
    let mut suffix = 2;
    while taken(&candidate) {
        candidate = format!("imported_{base}_{suffix}");
        suffix += 1;
    }
    candidate
}

/// Import a mod folder as a new preset called `name`.
pub fn import_folder_into_preset(
    app: &mut ResalinatedApp,
    source: &Path,
    name: &str,
) -> Result<String, String> {
    let game = GameData::from_app(app);
    let imported = import_mod(source, &game)?;
    let loot = imported
        .loot
        .as_ref()
        .or(game.loot.as_ref())
        .ok_or("Set the Salt and Sanctuary folder before importing this mod.")?
        .to_bytes()
        .map_err(|error| error.to_string())?;
    let folder = unique_import_folder(app, name);
    for (path, bytes) in &imported.files {
        app.preset_manager.save_preset_file(&folder, path, bytes)?;
    }
    app.preset_manager.save_preset_loot(&folder, &loot)?;
    if let Some(monsters) = imported.monsters.as_ref() {
        let bytes = monsters.to_bytes().map_err(|error| error.to_string())?;
        app.preset_manager.save_preset_file(
            &folder,
            app.preset_manager.monster_file_name(),
            &bytes,
        )?;
    }
    let meta = PresetMeta {
        name: name.to_string(),
        version: "1.0.0".into(),
        author: String::new(),
        description: "Imported mod".into(),
        editor_version: None,
        folder_override: true,
    };
    app.preset_manager.save_preset_meta(&folder, &meta)?;
    app.preset_manager.refresh();
    app.desalinated_import_report = Some(format!(
        "{}\nSaved as the preset \"{name}\". Enable it in the Manager and click Apply to use it.",
        imported.summary.report()
    ));
    Ok(folder)
}

#[cfg(test)]
mod tests;
