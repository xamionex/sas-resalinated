//! Extended item fields and affix editor for the SaS1 Items tab.

use crate::affix_names::AFFIX_INFOS;
use crate::item_ext::{
    ITEM_EXT_FIELD_KEYS, SCALING_KEYS, damage_table_default, item_ext_is_empty,
    requirements_default, scaling_default, swoosh_default, transmute_path_default,
};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sas1::catalog::LootDef;
use sas_parser::sidecars::{AffixDef, ItemExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const COSMETIC_FLAGS: [&str; 17] = [
    "NONE", "FEM2", "ROBES", "ROBES_FEM2", "CAPE", "CAPE_FEM2", "CAPE_SURCOAT",
    "CAPE_SURCOAT_FEM2", "SCARF", "SCARF_FEM2", "COAT", "COAT_FEM2", "SURCOAT",
    "SURCOAT_FEM2", "MASK_HELM", "BEARD_COVER_HELM", "HAT",
];
const CONSUME_TYPES: [&str; 13] = [
    "QUICK_USE", "THROW", "LOB", "AMMO_ARROW", "AMMO_BOLT", "AMMO_FLINTSHOT", "ELEM_SPELL",
    "ELEM_INCANT", "PRAYER_SPELL", "PRAYER_INCANT", "BLOOD_SPELL", "BLOOD_INCANT", "HIDDEN",
];
const BALANCE_TYPES: [&str; 4] = ["NONE", "BLOOD", "FIRE", "LIT"];
const PARRY_ANIMS: [&str; 3] = ["parry", "shieldsmash", "attack"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransmuteRow {
    #[serde(default)]
    required_loot: String,
    #[serde(default)]
    secondary_loot: String,
    #[serde(default)]
    secondary_count: i64,
    #[serde(default)]
    salt_cost: i64,
}

fn expression_context() -> BTreeMap<String, f64> {
    let mut context = BTreeMap::new();
    for keyword in sas_parser::value_expr::KNOWN_KEYWORDS {
        context.insert((*keyword).to_string(), 1.0);
    }
    context.insert("vala".into(), 2.0);
    context.insert("valb".into(), 1.0);
    context
}

fn expression_status(text: &str) -> Result<f64, String> {
    if text.trim().is_empty() {
        return Err("value is empty".into());
    }
    sas_parser::value_expr::evaluate_text(text, &expression_context())
}

fn store_field(ext: &mut ItemExt, key: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            ext.fields.insert(key.to_string(), value);
        }
        None => {
            ext.fields.remove(key);
        }
    }
}

fn modified_label(ui: &mut Ui, label: &str, modified: bool) {
    if modified {
        ui.colored_label(CHANGED_COLOR, label);
    } else {
        ui.label(label);
    }
}

fn reset_button(ui: &mut Ui, modified: bool) -> bool {
    modified
        && ui
            .small_button("Reset")
            .on_hover_text("Remove this override and use the default")
            .clicked()
}

fn show_number(
    ui: &mut Ui,
    ext: &mut ItemExt,
    key: &str,
    default: f64,
    speed: f64,
) {
    let stored = ext.fields.get(key).and_then(Value::as_f64);
    let modified = stored.is_some();
    let mut value = stored.unwrap_or(default);
    let mut reset = false;
    ui.horizontal(|ui| {
        modified_label(ui, key, modified);
        if ui
            .add(
                egui::DragValue::new(&mut value)
                    .speed(speed)
                    .max_decimals(4),
            )
            .changed()
        {
            if value == default {
                store_field(ext, key, None);
            } else {
                store_field(ext, key, serde_json::Number::from_f64(value).map(Value::Number));
            }
        }
        reset = reset_button(ui, modified);
    });
    if reset {
        store_field(ext, key, None);
    }
}

fn show_bool(ui: &mut Ui, ext: &mut ItemExt, key: &str, default: bool) {
    let stored = ext.fields.get(key).and_then(Value::as_bool);
    let modified = stored.is_some();
    let mut value = stored.unwrap_or(default);
    let mut reset = false;
    ui.horizontal(|ui| {
        modified_label(ui, key, modified);
        if ui.checkbox(&mut value, "").changed() {
            if value == default {
                store_field(ext, key, None);
            } else {
                store_field(ext, key, Some(Value::Bool(value)));
            }
        }
        reset = reset_button(ui, modified);
    });
    if reset {
        store_field(ext, key, None);
    }
}

fn show_text(
    ui: &mut Ui,
    ext: &mut ItemExt,
    key: &str,
    default: &str,
    choices: &[&str],
) {
    let stored = ext.fields.get(key).and_then(Value::as_str);
    let modified = stored.is_some();
    let mut value = stored.unwrap_or(default).to_string();
    let mut reset = false;
    ui.horizontal(|ui| {
        modified_label(ui, key, modified);
        if ui
            .add(egui::TextEdit::singleline(&mut value).desired_width(180.0))
            .changed()
        {
            if value == default {
                store_field(ext, key, None);
            } else {
                store_field(ext, key, Some(Value::String(value.clone())));
            }
        }
        if !choices.is_empty() {
            egui::ComboBox::from_id_salt(("sas1_item_ext_text", key))
                .selected_text("Pick")
                .show_ui(ui, |ui| {
                    for choice in choices {
                        if ui.selectable_value(&mut value, choice.to_string(), *choice).clicked()
                        {
                            if value == default {
                                store_field(ext, key, None);
                            } else {
                                store_field(ext, key, Some(Value::String(value.clone())));
                            }
                        }
                    }
                });
        }
        reset = reset_button(ui, modified);
    });
    if reset {
        store_field(ext, key, None);
    }
}

fn show_scaling(
    ui: &mut Ui,
    ext: &mut ItemExt,
    key: &str,
    defaults: &Value,
) {
    let stored = ext.fields.get(key).cloned();
    let modified = stored.is_some();
    let mut values = [0.0_f64; 4];
    for (index, name) in SCALING_KEYS.iter().enumerate() {
        values[index] = stored
            .as_ref()
            .and_then(|value| value.get(name))
            .and_then(Value::as_f64)
            .or_else(|| defaults.get(name).and_then(Value::as_f64))
            .unwrap_or(0.0);
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        modified_label(ui, key, modified);
        for (index, name) in SCALING_KEYS.iter().enumerate() {
            ui.label(*name);
            changed |= ui
                .add(
                    egui::DragValue::new(&mut values[index])
                        .speed(0.01)
                        .max_decimals(4),
                )
                .changed();
        }
    });
    if changed {
        let mut next = serde_json::Map::new();
        for (index, name) in SCALING_KEYS.iter().enumerate() {
            next.insert((*name).to_string(), Value::from(values[index]));
        }
        let value = Value::Object(next);
        if &value == defaults {
            store_field(ext, key, None);
        } else {
            store_field(ext, key, Some(value));
        }
    }
    if reset_button(ui, modified) {
        store_field(ext, key, None);
    }
}

fn show_requirements(ui: &mut Ui, ext: &mut ItemExt, key: &str) {
    let defaults = requirements_default();
    let stored = ext.fields.get(key).cloned();
    let modified = stored.is_some();
    let mut object = stored
        .clone()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    let mut changed = false;
    ui.group(|ui| {
        modified_label(ui, key, modified);
        egui::Grid::new(("sas1_item_ext_requirements", key))
            .num_columns(2)
            .show(ui, |ui| {
                for field in [
                    "primaryClassRank",
                    "secondaryClassRank",
                    "requiredSkill",
                    "reqSkillRank",
                    "requiredSkill2",
                    "reqSkillRank2",
                    "twohandRequiredSkill",
                    "twohandRequiredSkillRank",
                ] {
                    let default_value = defaults.get(field).cloned().unwrap_or(Value::Null);
                    let is_text = default_value.is_string();
                    ui.label(field);
                    let value = object
                        .entry(field.to_string())
                        .or_insert_with(|| default_value.clone());
                    if is_text {
                        let mut text = value.as_str().unwrap_or("").to_string();
                        if ui.text_edit_singleline(&mut text).changed() {
                            *value = Value::String(text);
                            changed = true;
                        }
                    } else {
                        let mut number = value.as_f64().unwrap_or(0.0);
                        if ui
                            .add(egui::DragValue::new(&mut number).max_decimals(2))
                            .changed()
                        {
                            *value = Value::from(number);
                            changed = true;
                        }
                    }
                    ui.end_row();
                }
            });
    });
    if changed {
        let value = Value::Object(object);
        if value == defaults {
            store_field(ext, key, None);
        } else {
            store_field(ext, key, Some(value));
        }
    }
    if modified && ui.small_button("Reset requirements").clicked() {
        store_field(ext, key, None);
    }
}

fn show_damage_table(ui: &mut Ui, ext: &mut ItemExt, key: &str) {
    let defaults = damage_table_default();
    let stored = ext.fields.get(key).cloned();
    let modified = stored.is_some();
    let mut object = stored
        .clone()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    let mut changed = false;
    ui.group(|ui| {
        modified_label(ui, key, modified);
        egui::Grid::new(("sas1_item_ext_damage", key))
            .num_columns(2)
            .show(ui, |ui| {
                for field in ITEM_EXT_FIELD_KEYS {
                    ui.label(field);
                    let value = object
                        .entry(field.to_string())
                        .or_insert_with(|| Value::String("0,0".into()));
                    let mut text = value.as_str().unwrap_or("0,0").to_string();
                    if ui
                        .add(egui::TextEdit::singleline(&mut text).desired_width(110.0))
                        .changed()
                    {
                        *value = Value::String(text);
                        changed = true;
                    }
                    ui.end_row();
                }
            });
    });
    if changed {
        let value = Value::Object(object);
        if value == defaults {
            store_field(ext, key, None);
        } else {
            store_field(ext, key, Some(value));
        }
    }
    if modified && ui.small_button("Reset damage table").clicked() {
        store_field(ext, key, None);
    }
}

fn show_swoosh(ui: &mut Ui, ext: &mut ItemExt, key: &str) {
    let defaults = swoosh_default();
    let stored = ext.fields.get(key).cloned();
    let modified = stored.is_some();
    let mut object = stored
        .clone()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    let mut changed = false;
    ui.group(|ui| {
        modified_label(ui, key, modified);
        for channel in ["red", "blue", "green", "alpha", "size"] {
            ui.horizontal(|ui| {
                ui.label(channel);
                let values = object
                    .entry(channel.to_string())
                    .or_insert_with(|| serde_json::json!([0.0, 0.0, 0.0]));
                let mut components = [0.0_f64; 3];
                for (index, component) in components.iter_mut().enumerate() {
                    *component = values
                        .get(index)
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0);
                    changed |= ui
                        .add(
                            egui::DragValue::new(component)
                                .speed(0.01)
                                .range(-10.0..=1000.0)
                                .max_decimals(4),
                        )
                        .changed();
                }
                if changed {
                    *values = serde_json::json!([components[0], components[1], components[2]]);
                }
            });
        }
    });
    if changed {
        let value = Value::Object(object);
        if value == defaults {
            store_field(ext, key, None);
        } else {
            store_field(ext, key, Some(value));
        }
    }
    if modified && ui.small_button("Reset swoosh colors").clicked() {
        store_field(ext, key, None);
    }
}

fn show_transmute_path(ui: &mut Ui, ext: &mut ItemExt, key: &str) {
    let defaults = transmute_path_default();
    let stored = ext.fields.get(key).cloned();
    let modified = stored.is_some();
    let mut rows: Vec<TransmuteRow> = stored
        .clone()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let mut changed = false;
    let mut remove_row = None;
    ui.group(|ui| {
        modified_label(ui, key, modified);
        for (index, row) in rows.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("#{}", index + 1));
                ui.label("required");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut row.required_loot).desired_width(110.0))
                    .changed();
                ui.label("secondary");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut row.secondary_loot).desired_width(110.0))
                    .changed();
                ui.label("count");
                changed |= ui
                    .add(egui::DragValue::new(&mut row.secondary_count))
                    .changed();
                ui.label("salt");
                changed |= ui.add(egui::DragValue::new(&mut row.salt_cost)).changed();
                if ui.small_button("Remove").clicked() {
                    remove_row = Some(index);
                }
            });
        }
        if let Some(index) = remove_row {
            rows.remove(index);
            changed = true;
        }
        if ui.button("Add transmute row").clicked() {
            rows.push(TransmuteRow::default());
            changed = true;
        }
    });
    if changed {
        if rows.is_empty() {
            store_field(ext, key, None);
        } else {
            let value = serde_json::to_value(&rows).unwrap_or_else(|_| defaults.clone());
            if value == defaults {
                store_field(ext, key, None);
            } else {
                store_field(ext, key, Some(value));
            }
        }
    }
    if modified && ui.small_button("Reset transmute path").clicked() {
        store_field(ext, key, None);
    }
}

fn affix_description(eid: &str) -> &'static str {
    AFFIX_INFOS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(eid))
        .map(|(_, description)| *description)
        .unwrap_or("")
}

fn show_affix_editor(ui: &mut Ui, ext: &mut ItemExt, category: i32) {
    let label = match category {
        sas_parser::sas1::loot_names::CATEGORY_WEAPON
        | sas_parser::sas1::loot_names::CATEGORY_SHIELD
        | sas_parser::sas1::loot_names::CATEGORY_ARMOR
        | sas_parser::sas1::loot_names::CATEGORY_RING => "Loot affixes",
        sas_parser::sas1::loot_names::CATEGORY_CONSUMABLE => "Item affixes",
        sas_parser::sas1::loot_names::CATEGORY_MAGIC => "Magic affixes",
        _ => "Affixes",
    };
    ui.label(egui::RichText::new(format!("{label} ({})", ext.affixes.len())).strong());
    let mut remove_affix = None;
    for (index, affix) in ext.affixes.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.strong(format!("#{}", index + 1));
                ui.label("eid");
                ui.add(egui::TextEdit::singleline(&mut affix.eid).desired_width(180.0));
                egui::ComboBox::from_id_salt(("sas1_item_ext_affix_eid", index))
                    .selected_text("Pick")
                    .show_ui(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for (eid, description) in AFFIX_INFOS {
                                let label = if description.is_empty() {
                                    (*eid).to_string()
                                } else {
                                    format!("{eid} - {description}")
                                };
                                if ui
                                    .selectable_value(&mut affix.eid, (*eid).to_string(), label)
                                    .clicked()
                                {
                                    break;
                                }
                            }
                        });
                    });
                if ui.small_button("Reset").clicked() {
                    *affix = AffixDef {
                        eid: "NONE".into(),
                        value: "0".into(),
                        duration: "0".into(),
                        property: "0".into(),
                    };
                }
                if ui.small_button("Remove").clicked() {
                    remove_affix = Some(index);
                }
            });
            let description = affix_description(&affix.eid);
            if !description.is_empty() {
                ui.label(egui::RichText::new(description).small().weak());
            }
            ui.horizontal(|ui| {
                ui.label("value");
                let response = ui
                    .add(
                        egui::TextEdit::singleline(&mut affix.value)
                            .desired_width(220.0),
                    )
                    .on_hover_text(
                        "Value expression. Supports arithmetic, comparisons, ternary, min/max/clamp and dynamic keywords.",
                    );
                match expression_status(&affix.value) {
                    Ok(value) => {
                        ui.label(format!("Preview: {value:.4}")).on_hover_text(
                            "Evaluated with sample keyword values.",
                        );
                    }
                    Err(error) => {
                        ui.colored_label(egui::Color32::LIGHT_RED, "invalid")
                            .on_hover_text(error);
                    }
                }
                let _ = response;
                ui.label("duration");
                ui.add(egui::TextEdit::singleline(&mut affix.duration).desired_width(55.0));
                ui.label("property");
                ui.add(egui::TextEdit::singleline(&mut affix.property).desired_width(65.0));
            });
        });
    }
    if let Some(index) = remove_affix {
        ext.affixes.remove(index);
    }
    if ui.button("Add affix").clicked() {
        ext.affixes.push(AffixDef {
            eid: "NONE".into(),
            value: "0".into(),
            duration: "0".into(),
            property: "0".into(),
        });
    }
    egui::CollapsingHeader::new("Value expression keywords")
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                "Dynamic keywords: lvl, str, end, dex, will, mag, wis, scalem, scalew, eqp, xhp, hp, xmp, mp, xsp, sp, fat, wds, cpt, salt, gold, weapon, mainrank, element, brand, nobal, corrupt, softcap, vit, luck, vala, valb.",
            );
            ui.label(
                "Operators: + - * / %, comparisons, and/or/not, ternary ? :, parentheses, min/max/abs/sqrt/floor/ceil/round/clamp/pow.",
            );
        });
}

pub fn show_section(ui: &mut Ui, def: &LootDef, ext: &mut ItemExt) {
    let modified = !item_ext_is_empty(ext);
    let title = egui::RichText::new("Extended Item Fields (item_ext.json)").strong();
    let title = if modified { title.color(CHANGED_COLOR) } else { title };
    egui::CollapsingHeader::new(title)
        .id_salt("sas1_item_ext_section")
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                "Desalinated extended fields not stored in the binary loot catalog. Only changed values are written to item_ext.json.",
            );
            if ui.button("Reset extended fields to vanilla").clicked() {
                ext.fields.clear();
                ext.affixes.clear();
            }
            match def.category {
                sas_parser::sas1::loot_names::CATEGORY_WEAPON => {
                    show_number(ui, ext, "weaponSpellDamage", 0.0, 0.01);
                    show_text(ui, ext, "weaponShieldLink", "", &[]);
                    let physical = scaling_default(true, def);
                    let elemental = scaling_default(false, def);
                    show_scaling(ui, ext, "StatScalingPhysical", &physical);
                    show_scaling(ui, ext, "StatScalingElemental", &elemental);
                    show_requirements(ui, ext, "requirements");
                    show_transmute_path(ui, ext, "transmutePath");
                    show_swoosh(ui, ext, "swooshColors");
                }
                sas_parser::sas1::loot_names::CATEGORY_SHIELD => {
                    show_number(ui, ext, "parryTime", 0.0, 0.01);
                    show_text(ui, ext, "parryAnim", "", &PARRY_ANIMS);
                    show_requirements(ui, ext, "equipReqs");
                    show_transmute_path(ui, ext, "transmutePath");
                }
                sas_parser::sas1::loot_names::CATEGORY_ARMOR => {
                    show_text(ui, ext, "cosmeticFlag", "NONE", &COSMETIC_FLAGS);
                    show_requirements(ui, ext, "requirements");
                    show_transmute_path(ui, ext, "transmutePath");
                }
                sas_parser::sas1::loot_names::CATEGORY_RING => {
                    show_text(ui, ext, "charmTexture", "", &[]);
                }
                sas_parser::sas1::loot_names::CATEGORY_CONSUMABLE => {
                    show_text(ui, ext, "type", "", &CONSUME_TYPES);
                    show_text(ui, ext, "actionEffect", "", &[]);
                    show_number(ui, ext, "missileSpeed", 0.0, 1.0);
                    show_number(ui, ext, "focusCost", 0.0, 0.1);
                    show_number(ui, ext, "staminaCost", 0.0, 0.1);
                    show_bool(ui, ext, "consumeDepletes", false);
                    show_damage_table(ui, ext, "itemDamage");
                    show_scaling(ui, ext, "statScaling", &scaling_default(false, def));
                    show_requirements(ui, ext, "equipReqs");
                }
                sas_parser::sas1::loot_names::CATEGORY_MAGIC => {
                    show_text(ui, ext, "actionEffect", "", &[]);
                    show_number(ui, ext, "missileSpeed", 0.0, 1.0);
                    show_number(ui, ext, "focusCost", 0.0, 0.1);
                    show_number(ui, ext, "staminaCost", 0.0, 0.1);
                    show_text(ui, ext, "balanceType", "NONE", &BALANCE_TYPES);
                    show_number(ui, ext, "balanceValue", 0.0, 0.1);
                    show_damage_table(ui, ext, "spellDamage");
                    show_scaling(ui, ext, "statScaling", &scaling_default(false, def));
                    show_requirements(ui, ext, "equipReqs");
                }
                _ => {}
            }
            ui.separator();
            show_affix_editor(ui, ext, def.category);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expression_validation_uses_shared_evaluator() {
        assert!(expression_status("hp*1.0").is_ok());
        assert!(expression_status("xhp < 0.25*hp ? 0.50 : 0").is_ok());
        let error = expression_status("mystery + 1").unwrap_err();
        assert!(error.contains("unknown keyword 'mystery'"), "{error}");
        assert!(expression_status("2 +").is_err());
    }

    #[test]
    fn affix_names_include_desalinated_entries() {
        assert!(AFFIX_INFOS.iter().any(|(eid, _)| *eid == "ADD_MAX_HP"));
        assert!(AFFIX_INFOS
            .iter()
            .any(|(eid, _)| *eid == "MULT_ALL_TYPE_ATK"));
        assert_eq!(affix_description("add_max_hp"), "Adds to player's base health points");
    }
}
