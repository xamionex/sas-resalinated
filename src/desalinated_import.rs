//! Desalinated sjson importer. Reads a 3.0 or 2.1 mod folder into a new preset.

use crate::app::ResalinatedApp;
use crate::preset::PresetMeta;
use sas_parser::sas1::catalog::{
    LootCatalog, LootCategory, LootDef, UpgradePath, upgrade_path_count, value_count,
};
use sas_parser::sas1::charclass::{
    CHARCLASS_KEYS, CharacterClassDef, CharacterClassesFile, NamedCharacterClassDef,
};
use sas_parser::sas1::loot_names;
use sas_parser::sas1::skilltree::{
    NODE_TYPE_COUNT, NODE_TYPE_NAMES, SkillImg, SkillNode, SkillTreeCatalog,
};
use sas_parser::sas1::skilltree_ext::{SkillAffixExt, SkillNodeExt, SkillTreeExtFile};
use sas_parser::sidecars::{
    AffixDef, CharacterSheetFile, CreedItem, CreedItemsFile, GlobalsFile, HitRow, HitTableFile,
    ItemExt, ItemExtFile, LetterScalingFile, LootUpgradeGroup, LootUpgradeMaterial,
    LootUpgradesFile, SIDECAR_SCHEMA_VERSION, TextureEntry, TextureListFile,
};
use sas_parser::sjson::parse_sjson;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct ImportSummary {
    pub mapped: BTreeMap<String, usize>,
    pub unmapped: BTreeMap<String, usize>,
    pub warnings: Vec<String>,
}

impl ImportSummary {
    fn mapped(&mut self, key: &str, count: usize) {
        *self.mapped.entry(key.to_string()).or_default() += count;
    }

    fn unmapped_field(&mut self, key: &str) {
        *self.unmapped.entry(key.to_string()).or_default() += 1;
    }

    fn warning(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    pub fn report(&self) -> String {
        let mut out = String::new();
        out.push_str("Desalinated import summary\n");
        for (key, count) in &self.mapped {
            out.push_str(&format!("Mapped {key}: {count}\n"));
        }
        if !self.unmapped.is_empty() {
            out.push_str("\nUnmapped fields\n");
            for (key, count) in &self.unmapped {
                out.push_str(&format!("- {key} ({count})\n"));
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
    pub summary: ImportSummary,
}

pub(crate) fn locate_data_root(source: &Path) -> Option<PathBuf> {
    let candidates = [
        source.to_path_buf(),
        source.join("gamedata/3.0"),
        source.join("gamedata/2.1"),
        source.join("mods/Vanilla/gamedata/3.0"),
    ];
    candidates.into_iter().find(|dir| {
        dir.join("loot").exists() || dir.join("characters").exists() || dir.join("hits").exists()
    })
}

fn read_sjson(
    root: &Path,
    relative: &str,
    summary: &mut ImportSummary,
) -> Option<Value> {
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

fn f64_of(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(fallback)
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

fn map_charsheet(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    let mut sheet = if let Some(Value::Object(groups)) =
        read_sjson(root, "characters/charactersheet.sjson", &mut summary)
    {
        summary.mapped("charactersheet groups", groups.len());
        CharacterSheetFile {
            schema_version: SIDECAR_SCHEMA_VERSION,
            groups: groups.into_iter().collect(),
        }
    } else {
        CharacterSheetFile::default()
    };
    if let Some(Value::Object(formulas)) = read_sjson(root, "rules/formulas.sjson", &mut summary) {
        summary.mapped("formulas", formulas.len());
        sheet.groups.insert("formulas".into(), Value::Object(formulas));
    }
    if !sheet.groups.is_empty() {
        let _ = write_json_file(imported, crate::sidecars::CHARACTER_SHEET_FILE, &sheet);
    }
    imported.summary = summary;
}

fn map_globals(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Object(groups)) = read_sjson(root, "characters/globals.sjson", &mut summary) {
        summary.mapped("globals groups", groups.len());
        let file = GlobalsFile {
            schema_version: SIDECAR_SCHEMA_VERSION,
            groups: groups.into_iter().collect(),
        };
        let _ = write_json_file(imported, crate::sidecars::GLOBALS_FILE, &file);
    }
    imported.summary = summary;
}

fn map_hitstable(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Array(rows)) = read_sjson(root, "hits/hitstable.sjson", &mut summary) {
        let mut triggers = BTreeMap::new();
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let name = str_of(object.get("name"), "").trim();
            if name.is_empty() {
                continue;
            }
            triggers.insert(
                name.to_string(),
                HitRow {
                    damage_percent: (f64_of(object.get("damagePercent"), 1.0) * 100.0) as f32,
                    stagger_add: f64_of(object.get("staggerAdd"), 0.0) as f32,
                    stamina_cost: f64_of(object.get("staminaCost"), 0.0) as f32,
                    stamina_cost_one_hand: f64_of(object.get("staminaCostOneHand"), 0.0) as f32,
                    stamina_regen_freeze: f64_of(object.get("staminaRegenFreeze"), 0.0) as f32,
                },
            );
        }
        summary.mapped("hitstable rows", triggers.len());
        let file = HitTableFile { schema_version: SIDECAR_SCHEMA_VERSION, triggers };
        let _ = write_json_file(imported, crate::sidecars::HIT_TABLE_FILE, &file);
    }
    imported.summary = summary;
}

fn map_creeds(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Array(rows)) = read_sjson(root, "creeds/creeditems.sjson", &mut summary) {
        let mut creeds = BTreeMap::new();
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let id = i32_of(object.get("ID"), 0);
            if id <= 0 {
                continue;
            }
            let all = string_array(object.get("consumable"));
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
        let file = CreedItemsFile { schema_version: SIDECAR_SCHEMA_VERSION, creeds };
        let _ = write_json_file(imported, crate::sidecars::CREED_ITEMS_FILE, &file);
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
            if let Some(number) = value.as_f64() {
                file.entries.insert(key, number as f32);
            }
        }
        summary.mapped("letter scaling entries", file.entries.len());
        let _ = write_json_file(imported, crate::sidecars::LETTER_SCALING_FILE, &file);
    }
    if let Some(Value::Array(groups)) =
        read_sjson(root, "loot/helpers/lootupgrades.sjson", &mut summary)
    {
        let mut file = LootUpgradesFile::default();
        for group in groups {
            let Some(object) = group.as_object() else { continue };
            let name = str_of(object.get("name"), "").trim();
            if name.is_empty() {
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
        let _ = write_json_file(imported, crate::sidecars::LOOT_UPGRADES_FILE, &file);
    }
    imported.summary = summary;
}

fn map_textures(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Array(rows)) = read_sjson(root, "textures/texturelist.sjson", &mut summary) {
        let mut file = TextureListFile::default();
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let filename = str_of(object.get("filename"), "")
                .trim()
                .to_string();
            let filename = if filename.is_empty() {
                str_of(object.get("fileName"), "").trim().to_string()
            } else {
                filename
            };
            if filename.is_empty() {
                continue;
            }
            let reference = str_of(object.get("spriteReference"), "");
            let reference = if reference.is_empty() {
                str_of(object.get("cellReference"), "")
            } else {
                reference
            };
            file.textures.insert(
                filename.clone(),
                TextureEntry {
                    file: filename,
                    description: String::new(),
                    sprite_reference: reference.to_string(),
                },
            );
        }
        summary.mapped("texture list entries", file.textures.len());
        let _ = write_json_file(imported, crate::spell_assets::TEXTURE_LIST_FILE, &file);
    }
    imported.summary = summary;
}

fn node_type_from_sjson(name: &str) -> Option<i32> {
    let normalized: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    for index in 0..NODE_TYPE_COUNT {
        let candidate: String = NODE_TYPE_NAMES[index]
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        if candidate == normalized
            || (normalized.ends_with("class") && candidate == normalized)
            || (normalized == "creed1" && candidate == "creed1")
            || (normalized == "creed2" && candidate == "creed2")
            || (normalized == "creed3" && candidate == "creed3")
            || (normalized == "creed4" && candidate == "creed4")
        {
            return Some(index as i32);
        }
    }
    None
}

fn parse_xy(text: &str) -> (f32, f32) {
    let mut parts = text.split(',').map(|part| part.trim().parse::<f32>().unwrap_or(0.0));
    (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0))
}

fn map_skilltree(
    root: &Path,
    imported: &mut ImportedPreset,
) -> BTreeMap<String, i32> {
    let mut name_to_id = BTreeMap::new();
    let mut summary = std::mem::take(&mut imported.summary);
    let Some(Value::Array(rows)) = read_sjson(root, "skilltree/skilltree.sjson", &mut summary)
    else {
        imported.summary = summary;
        return name_to_id;
    };
    for (index, row) in rows.iter().enumerate() {
        if let Some(object) = row.as_object() {
            let name = str_of(object.get("name"), "");
            if !name.is_empty() {
                name_to_id.insert(name.to_string(), index as i32);
            }
        }
    }
    let mut nodes = Vec::with_capacity(rows.len());
    let mut ext = SkillTreeExtFile::default();
    for (index, row) in rows.iter().enumerate() {
        let Some(object) = row.as_object() else { continue };
        let name = str_of(object.get("name"), "").to_string();
        let type_name = str_of(object.get("type"), "");
        let node_type = node_type_from_sjson(type_name).unwrap_or_else(|| {
            summary.unmapped_field(&format!("skilltree.sjson:type={type_name}"));
            0
        });
        let parent = |key: &str| -> i32 {
            let value = str_of(object.get(key), "none");
            if value.eq_ignore_ascii_case("none") || value.is_empty() {
                -1
            } else {
                *name_to_id.get(value).unwrap_or(&-1)
            }
        };
        let location = object.get("location").and_then(Value::as_object);
        let loc_x = f64_of(location.and_then(|l| l.get("X")), 0.0) as f32;
        let loc_y = f64_of(location.and_then(|l| l.get("Y")), 0.0) as f32;
        let titles = pad_strings(string_array(object.get("title")), 13);
        let descriptions = pad_strings(string_array(object.get("skillDesc")), 13);
        let base_descriptions = pad_strings(string_array(object.get("flavorDesc")), 13);
        nodes.push(SkillNode {
            id: index,
            name: name.clone(),
            titles,
            descriptions,
            base_descriptions,
            node_type,
            value: i32_of(object.get("statsPerLevel"), 1),
            cost: i32_of(object.get("costPerLevel"), 1),
            parents: [parent("parents#0"), parent("parents#1")],
            loc_x,
            loc_y,
            img: i32_of(object.get("imageID"), -1),
        });
        let mut node_ext = SkillNodeExt::default();
        if let Some(max_level) = object.get("maxLevel").and_then(Value::as_f64) {
            let max_level = max_level as i32;
            let computed = nodes.last().map(SkillNode::max_unlock).unwrap_or(1);
            if max_level > 0 && max_level != computed {
                node_ext.max_level = Some(max_level);
            }
        }
        if let Some(Value::Array(affixes)) = object.get("skillAffix") {
            for (affix_index, affix) in affixes.iter().enumerate() {
                let Some(obj) = affix.as_object() else { continue };
                let eid = str_of(obj.get("eid"), "NONE");
                if eid == "NONE" && f64_of(obj.get("value"), 0.0) == 0.0 {
                    continue;
                }
                node_ext.affixes.push(SkillAffixExt {
                    rank: (affix_index as i32) + 1,
                    eid: eid.to_string(),
                    value: str_of(obj.get("value"), "0").to_string(),
                    duration: str_of(obj.get("duration"), "0").to_string(),
                    property: str_of(obj.get("property"), "0").to_string(),
                });
            }
        }
        if !node_ext.is_empty() && !name.is_empty() {
            ext.nodes.insert(name, node_ext);
        }
    }
    // Parent lookup indexed by field name instead of array position needs a direct pass.
    for (index, row) in rows.iter().enumerate() {
        let Some(object) = row.as_object() else { continue };
        if let Some(Value::Array(parents)) = object.get("parents") {
            if let Some(node) = nodes.get_mut(index) {
                for slot in 0..2 {
                    let parent_name = parents
                        .get(slot)
                        .and_then(Value::as_str)
                        .unwrap_or("none");
                    node.parents[slot] = if parent_name.eq_ignore_ascii_case("none")
                        || parent_name.is_empty()
                    {
                        -1
                    } else {
                        *name_to_id.get(parent_name).unwrap_or(&-1)
                    };
                }
            }
        }
    }
    let mut imgs = Vec::new();
    if let Some(Value::Array(rows)) = read_sjson(root, "skilltree/imgs.sjson", &mut summary) {
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let (loc_x, loc_y) = parse_xy(str_of(object.get("loc"), "0,0"));
            let (scale_x, scale_y) = parse_xy(str_of(object.get("scale"), "1,1"));
            imgs.push(SkillImg {
                img: i32_of(object.get("img"), 0),
                loc_x,
                loc_y,
                rotation: f64_of(object.get("rotation"), 0.0) as f32,
                scale_x,
                scale_y,
            });
        }
    }
    let catalog = SkillTreeCatalog { nodes, imgs };
    summary.mapped("skilltree nodes", catalog.nodes.len());
    summary.mapped("skilltree images", catalog.imgs.len());
    if let Ok(bytes) = catalog.to_bytes() {
        imported.files.insert(
            "assets/skilltree/data/enhanced/skilltree.zsx".into(),
            bytes,
        );
    }
    if !ext.is_empty() {
        if let Ok(bytes) = ext.to_json_bytes() {
            imported
                .files
                .insert(crate::skilltree::SKILLTREE_EXT_FILE.into(), bytes);
        }
    }
    imported.summary = summary;
    name_to_id
}

fn map_classes(
    root: &Path,
    imported: &mut ImportedPreset,
    skill_ids: &BTreeMap<String, i32>,
) {
    let mut summary = std::mem::take(&mut imported.summary);
    let mut legacy_21 = false;
    let rows = if let Some(Value::Array(rows)) =
        read_sjson(root, "characters/charclass.sjson", &mut summary)
    {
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

fn subtype_index(category: i32, name: &str) -> Option<i32> {
    let wanted = name.trim().to_ascii_lowercase();
    for index in 0..40 {
        let candidate = loot_names::subtype_name(category, index);
        if candidate.is_empty() {
            break;
        }
        if candidate
            .replace([' ', '-'], "_")
            .to_ascii_lowercase()
            == wanted.replace([' ', '-'], "_")
        {
            return Some(index);
        }
    }
    None
}

fn map_loot(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    let mut catalog = LootCatalog {
        categories: vec![LootCategory::default(); 8],
    };
    let mut item_ext = ItemExtFile::default();
    let files = [
        ("loot/weapons.sjson", 0),
        ("loot/shields.sjson", 1),
        ("loot/armors.sjson", 2),
        ("loot/rings.sjson", 3),
        ("loot/consumables.sjson", 4),
        ("loot/magics.sjson", 5),
        ("loot/keys.sjson", 6),
        ("loot/materials.sjson", 7),
    ];
    let mut mapped_any = false;
    for (relative, category) in files {
        let Some(Value::Array(rows)) = read_sjson(root, relative, &mut summary) else {
            continue;
        };
        let mut count = 0usize;
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let name = str_of(object.get("name"), "").trim().to_string();
            if name.is_empty() {
                continue;
            }
            count += 1;
            let type_name = str_of(object.get("type"), "");
            let weapon_type = str_of(object.get("weaponType"), "");
            let loot_type = if category == 0 {
                subtype_index(0, weapon_type).unwrap_or_else(|| {
                    if !weapon_type.is_empty() {
                        summary.unmapped_field(&format!("{relative}:weaponType={weapon_type}"));
                    }
                    0
                })
            } else if category == 1 || category == 2 {
                subtype_index(category, type_name).unwrap_or(0)
            } else {
                0
            };
            let upgrade = match str_of(object.get("upgradeType"), "") {
                "soldier" => 0,
                "drowned" => 1,
                "charred" => 2,
                "frozen" => 4,
                "beast" => 5,
                other => {
                    if !other.is_empty() {
                        summary.unmapped_field(&format!("{relative}:upgradeType={other}"));
                    }
                    0
                }
            };
            let mut values = vec![0.0_f32; value_count(category)];
            if category == 0
                && let Some(Value::Object(scaling)) = object.get("StatScalingPhysical")
            {
                if values.len() > 4 {
                    values[1] = f64_of(scaling.get("strength"), 0.0) as f32;
                    values[2] = f64_of(scaling.get("dexterity"), 0.0) as f32;
                    values[3] = f64_of(scaling.get("magic"), 0.0) as f32;
                    values[4] = f64_of(scaling.get("wisdom"), 0.0) as f32;
                }
            }
            let mut path = vec![UpgradePath::default(); upgrade_path_count(category)];
            if let Some(Value::Array(rows)) = object.get("transmutePath") {
                for (index, entry) in rows.iter().take(path.len()).enumerate() {
                    if let Some(obj) = entry.as_object() {
                        path[index] = UpgradePath {
                            req_loot: str_of(obj.get("requiredLoot"), "").to_string(),
                            out_loot: str_of(obj.get("secondaryLoot"), "").to_string(),
                            cost: i32_of(obj.get("saltCost"), 0),
                            req_count: i32_of(obj.get("secondaryCount"), 0),
                        };
                    }
                }
            }
            let title = pad_strings(string_array(object.get("title")), 13);
            let desc = pad_strings(string_array(object.get("descript")), 13);
            let image = object
                .get("inventoryImage")
                .or_else(|| object.get("iconImage"))
                .or_else(|| object.get("image"));
            catalog.categories[category as usize].items.push(LootDef {
                name: name.clone(),
                title,
                desc,
                texture: str_of(object.get("texture"), "").to_string(),
                category: category as i32,
                loot_type,
                upgrade,
                upgrade_fac: f64_of(object.get("upgradeFactor"), 1.0) as f32,
                flags: i32_of(object.get("flags"), 0),
                weight: f64_of(object.get("weight"), 0.0) as f32,
                special: 0,
                img: i32_of(image, 0),
                value: f64_of(
                    object.get("goldCost").or_else(|| object.get("goldValue")),
                    0.0,
                ) as f32,
                durability: f64_of(object.get("durability"), 0.0) as f32,
                values,
                upgrade_path: path,
            });
            let extended = match category {
                0 => &[
                    "weaponSpellDamage",
                    "weaponShieldLink",
                    "StatScalingPhysical",
                    "StatScalingElemental",
                    "requirements",
                    "transmutePath",
                    "swooshColors",
                ][..],
                1 => &["parryTime", "parryAnim", "equipReqs", "transmutePath", "bashDamage", "bashScaling", "shieldDefense"][..],
                2 => &["cosmeticFlag", "requirements", "transmutePath", "armorDefense", "armorClass"][..],
                3 => &["charmTexture"][..],
                4 => &[
                    "type",
                    "actionEffect",
                    "missileSpeed",
                    "focusCost",
                    "staminaCost",
                    "consumeDepletes",
                    "itemDamage",
                    "statScaling",
                    "equipReqs",
                ][..],
                5 => &[
                    "actionEffect",
                    "missileSpeed",
                    "focusCost",
                    "staminaCost",
                    "balanceType",
                    "balanceValue",
                    "spellDamage",
                    "statScaling",
                    "equipReqs",
                    "type",
                ][..],
                _ => &[][..],
            };
            let core = [
                "name",
                "title",
                "descript",
                "texture",
                "type",
                "weaponType",
                "upgradeType",
                "upgradeFactor",
                "inventoryImage",
                "iconImage",
                "image",
                "goldCost",
                "goldValue",
                "weight",
                "durability",
                "transmutePath",
                "statScaling",
                "lootAffixes",
                "itemAffixes",
                "magicAffixes",
                "flags",
            ];
            let mut ext_fields = Map::new();
            for (key, value) in object {
                if extended.contains(&key.as_str()) {
                    ext_fields.insert(key.clone(), value.clone());
                } else if !core.contains(&key.as_str()) && !key.starts_with("_") {
                    summary.unmapped_field(&format!("{relative}:{key}"));
                }
            }
            let mut affixes = Vec::new();
            for key in ["lootAffixes", "itemAffixes", "magicAffixes"] {
                if let Some(Value::Array(rows)) = object.get(key) {
                    for row in rows {
                        let Some(obj) = row.as_object() else { continue };
                        let eid = str_of(obj.get("eid"), "NONE");
                        let value = str_of(obj.get("value"), "0");
                        if eid == "NONE" && value == "0" {
                            continue;
                        }
                        affixes.push(AffixDef {
                            eid: eid.to_string(),
                            value: value.to_string(),
                            duration: str_of(obj.get("duration"), "0").to_string(),
                            property: str_of(obj.get("property"), "0").to_string(),
                        });
                    }
                }
            }
            if !ext_fields.is_empty() || !affixes.is_empty() {
                item_ext.items.insert(
                    name,
                    ItemExt { fields: ext_fields.into_iter().collect(), affixes },
                );
            }
        }
        summary.mapped(&format!("loot {relative}"), count);
        mapped_any = true;
    }
    if mapped_any {
        imported.loot = Some(catalog);
        if !item_ext.items.is_empty() {
            let _ = write_json_file(imported, crate::sidecars::ITEM_EXT_FILE, &item_ext);
        }
    }
    imported.summary = summary;
}

fn map_missiles(root: &Path, imported: &mut ImportedPreset) {
    let mut summary = std::mem::take(&mut imported.summary);
    if let Some(Value::Array(rows)) = read_sjson(root, "missiles/missiles.sjson", &mut summary) {
        let mut spells = BTreeMap::new();
        for row in rows {
            let Some(object) = row.as_object() else { continue };
            let name = str_of(object.get("name"), "").trim();
            if name.is_empty() {
                continue;
            }
            let mut fields = Map::new();
            fields.insert(
                "action_effect".into(),
                Value::String(str_of(object.get("effect"), "").to_string()),
            );
            if let Some(action) = object.get("action") {
                fields.insert("action".into(), action.clone());
            }
            if let Some(damage) = object.get("weaponDamage") {
                fields.insert("damage_table".into(), damage.clone());
            }
            spells.insert(name.to_string(), Value::Object(fields));
            for key in object.keys() {
                if !matches!(key.as_str(), "name" | "action" | "effect" | "count" | "weaponDamage") {
                    summary.unmapped_field(&format!("missiles.sjson:{key}"));
                }
            }
        }
        summary.mapped("missiles", spells.len());
        let file = serde_json::json!({
            "schema_version": 1,
            "spells": spells,
        });
        let _ = write_json_file(imported, crate::spells::SPELL_DEFS_FILE, &file);
    }
    imported.summary = summary;
}

pub fn import_desalinated(source: &Path) -> Result<ImportedPreset, String> {
    let Some(root) = locate_data_root(source) else {
        return Err("No Desalinated gamedata folder found (expected loot, characters or hits).".into());
    };
    let mut imported = ImportedPreset::default();
    map_charsheet(&root, &mut imported);
    map_globals(&root, &mut imported);
    map_hitstable(&root, &mut imported);
    map_creeds(&root, &mut imported);
    map_helpers(&root, &mut imported);
    map_textures(&root, &mut imported);
    let skill_ids = map_skilltree(&root, &mut imported);
    map_classes(&root, &mut imported, &skill_ids);
    map_loot(&root, &mut imported);
    map_missiles(&root, &mut imported);
    if imported.files.is_empty() && imported.loot.is_none() {
        return Err("The selected folder did not contain any importable Desalinated data.".into());
    }
    Ok(imported)
}

fn unique_import_folder(app: &ResalinatedApp, source: &Path) -> String {
    let base = source
        .file_name()
        .and_then(|name| name.to_str())
        .map(crate::preset::sanitize_folder_name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "desalinated".into());
    let mut candidate = format!("desalinated_{base}");
    let mut suffix = 2;
    while app
        .preset_manager
        .installed_presets()
        .iter()
        .any(|preset| preset.folder_name == candidate)
        || app.preset_manager.presets_dir().join(&candidate).exists()
    {
        candidate = format!("desalinated_{base}_{suffix}");
        suffix += 1;
    }
    candidate
}

pub fn import_folder_into_preset(
    app: &mut ResalinatedApp,
    source: &Path,
) -> Result<String, String> {
    let imported = import_desalinated(source)?;
    let folder = unique_import_folder(app, source);
    for (path, bytes) in &imported.files {
        app.preset_manager.save_preset_file(&folder, path, bytes)?;
    }
    let loot = imported
        .loot
        .clone()
        .or_else(|| app.sas1.vanilla_loot.clone())
        .ok_or("No loot catalog was imported and no vanilla catalog is loaded.")?;
    app.preset_manager.save_preset_loot(
        &folder,
        &loot.to_bytes().map_err(|error| error.to_string())?,
    )?;
    let meta = PresetMeta {
        name: format!("Desalinated Import {}", folder),
        version: "1.0.0".into(),
        author: String::new(),
        description: format!("Imported from {}", source.display()),
        editor_version: None,
        folder_override: true,
    };
    app.preset_manager.save_preset_meta(&folder, &meta)?;
    app.preset_manager.refresh();
    app.desalinated_import_report = Some(format!(
        "{}\nSaved preset folder: {folder} (available in Manager; enable and Apply to use).",
        imported.summary.report()
    ));
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn imports_vanilla_fixture_when_present() {
        let root = Path::new(
            "/home/petar/Projects/SaltAndSanctuary/desalinated/mods/Vanilla/gamedata/3.0",
        );
        if !root.exists() {
            return;
        }
        let imported = import_desalinated(root).unwrap();
        let loot = imported.loot.as_ref().unwrap();
        assert!(loot.categories[0].items.len() > 20);
        assert!(loot.categories[4].items.len() > 20);
        assert!(loot.categories[5].items.len() > 20);
        assert!(imported
            .files
            .contains_key("assets/skilltree/data/enhanced/skilltree.zsx"));
        assert!(imported
            .files
            .contains_key(crate::sidecars::CHARACTER_SHEET_FILE));
        assert!(imported.files.contains_key(crate::sidecars::GLOBALS_FILE));
        assert!(imported.files.contains_key(crate::sidecars::HIT_TABLE_FILE));
    }

    #[test]
    fn imports_small_desalinated_folder() {
        let dir = std::env::temp_dir().join(format!("desalinated-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("gamedata/3.0");
        fs::create_dir_all(root.join("loot/helpers")).unwrap();
        fs::create_dir_all(root.join("characters")).unwrap();
        fs::create_dir_all(root.join("hits")).unwrap();
        fs::create_dir_all(root.join("creeds")).unwrap();
        fs::write(
            root.join("loot/weapons.sjson"),
            r#"[{ name = "sword", title = ["Sword"], descript = ["Desc"], texture = "sword_iron", weaponType = "SWORD", upgradeType = "soldier", inventoryImage = 34, weight = 5.0, goldCost = 1500.0, weaponSpellDamage = 2.0, StatScalingPhysical = { strength = 0.5, dexterity = 2.0, wisdom = 0.0, magic = 0.0 }, lootAffixes = [{ eid = "MULT_ALL_TYPE_ATK", value = "0.1", duration = "0", property = "0" }], unknownKey = 1 }]"#,
        )
        .unwrap();
        fs::write(
            root.join("characters/charactersheet.sjson"),
            "charStats = { health = 100.0, maxLevel = 5 }, formulaTest = true",
        )
        .unwrap();
        fs::write(
            root.join("characters/globals.sjson"),
            "damageRules = { UsePlayerWeaponVariance = false }",
        )
        .unwrap();
        fs::write(
            root.join("hits/hitstable.sjson"),
            r#"[{ name = "TRIGGER_SLASH_LIGHT", id = 0, damagePercent = 1.5, staggerAdd = 20.0, staminaCost = 10.0, staminaCostOneHand = 8.0, staminaRegenFreeze = 1.0 }]"#,
        )
        .unwrap();
        fs::write(
            root.join("creeds/creeditems.sjson"),
            r#"[{ ID = 1, altMonsterStr = "_iron", consumable = ["roll", "mana_crystal", "buff_sanclit", "horn_sanc_will", "", ""] }]"#,
        )
        .unwrap();
        fs::write(
            root.join("loot/helpers/letterscaling.sjson"),
            "S_Tier = 3.75, A_Tier = 3.125",
        )
        .unwrap();
        fs::write(
            root.join("loot/helpers/lootupgrades.sjson"),
            r#"[{ name = "soldier", materials = [{ name = "white_spark", reqCount = 1, saltCost = 250 }] }]"#,
        )
        .unwrap();

        let imported = import_desalinated(&dir).unwrap();
        assert_eq!(imported.loot.as_ref().unwrap().categories[0].items.len(), 1);
        assert!(
            imported
                .files
                .contains_key(crate::sidecars::CHARACTER_SHEET_FILE)
        );
        assert!(imported.files.contains_key(crate::sidecars::GLOBALS_FILE));
        assert!(imported.files.contains_key(crate::sidecars::HIT_TABLE_FILE));
        assert!(imported.files.contains_key(crate::sidecars::CREED_ITEMS_FILE));
        assert!(imported.files.contains_key(crate::sidecars::LETTER_SCALING_FILE));
        assert!(imported.files.contains_key(crate::sidecars::LOOT_UPGRADES_FILE));
        assert!(imported.files.contains_key(crate::sidecars::ITEM_EXT_FILE));
        let hit: HitTableFile = serde_json::from_slice(
            &imported.files[crate::sidecars::HIT_TABLE_FILE],
        )
        .unwrap();
        assert_eq!(hit.triggers["TRIGGER_SLASH_LIGHT"].damage_percent, 150.0);
        let ext: ItemExtFile =
            serde_json::from_slice(&imported.files[crate::sidecars::ITEM_EXT_FILE]).unwrap();
        assert_eq!(ext.items["sword"].fields["weaponSpellDamage"], 2.0);
        assert_eq!(ext.items["sword"].affixes[0].eid, "MULT_ALL_TYPE_ATK");
        assert!(imported
            .summary
            .unmapped
            .keys()
            .any(|key| key.contains("unknownKey")));
        assert!(imported
            .summary
            .warnings
            .iter()
            .any(|warning| warning.contains("Creed 1")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_legacy_21_charclass_folder() {
        let dir = std::env::temp_dir().join(format!(
            "desalinated-import-21-charclass-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("gamedata/2.1");
        fs::create_dir_all(root.join("loot")).unwrap();
        fs::create_dir_all(root.join("charclass")).unwrap();
        fs::write(
            root.join("charclass/charclass.sjson"),
            r#"[{ eid_name = "Knight", helm = "knight_helm", armor = "knight_armor", gloves = "knight_gloves", boots = "knight_boots", loadout = [["sword", "shield_banner", "charm_a"], ["sword", "", ""]], consumable = ["waterpot/5", "", "", "", "", ""], incantation = ["", "", "", "", "", ""], ring = ["ring_spirit", "", "", ""], startingSkill = [0, 50, 99], startingLevel = 4 }]"#,
        )
        .unwrap();

        let imported = import_desalinated(&dir).unwrap();
        let file_bytes = imported
            .files
            .get(crate::charclass::CHARCLASS_FILE)
            .expect("legacy 2.1 charclass.sjson should import");
        let file = CharacterClassesFile::parse(file_bytes).unwrap();
        let knight = &file.classes["knight"];
        assert_eq!(knight.titles[0], "Knight");
        assert_eq!(knight.helm, "knight_helm");
        assert_eq!(knight.armor, "knight_armor");
        assert_eq!(knight.gloves, "knight_gloves");
        assert_eq!(knight.boots, "knight_boots");
        assert_eq!(knight.loadout[0], ["sword", "shield_banner", "charm_a"]);
        assert_eq!(knight.consumables[0], "waterpot/5");
        assert_eq!(knight.rings[0], "ring_spirit");
        assert_eq!(knight.starting_skills, [0, 50]);
        assert_eq!(knight.starting_level, 4);
        assert!(imported
            .summary
            .warnings
            .iter()
            .any(|warning| warning.contains("dropped 1 extra slots")));
        let _ = fs::remove_dir_all(&dir);
    }
}
