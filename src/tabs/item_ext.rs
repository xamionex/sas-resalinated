//! Extended item fields and affix editor for the SaS1 Items tab.

use crate::affix_names::AFFIX_INFOS;
use crate::item_ext::{DAMAGE_KEYS, SCALING_KEYS, item_ext_is_empty, range_middle, working_fields};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sas1::catalog::LootDef;
use sas_parser::sidecars::{AffixDef, ItemExt};
use serde_json::Value;
use std::collections::BTreeMap;

const PARRY_ANIMS: [&str; 3] = ["parry", "shieldsmash", "attack"];
/// Values of requirements.requiredSkill with their labels.
const ONE_HANDED: [(&str, &str); 3] = [
    ("", "By class rank"),
    ("twohand", "As soon as it can be held in two hands"),
    ("never", "Never"),
];

fn expression_context() -> BTreeMap<String, f64> {
    let mut context = BTreeMap::new();
    for keyword in sas_parser::value_expr::KNOWN_KEYWORDS {
        context.insert((*keyword).to_string(), 1.0);
    }
    context.insert("vala".into(), 2.0);
    context.insert("valb".into(), 1.0);
    context
}

pub(super) fn expression_status(text: &str) -> Result<f64, String> {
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

/// A table of numbers stored as one object. Damage is stored as Desalinated's "min,max" texts.
fn show_table(ui: &mut Ui, ext: &mut ItemExt, key: &str, names: &[&str], damage: bool) {
    let stored = ext.fields.get(key).cloned();
    let read = |name: &str| {
        let value = stored.as_ref().and_then(|value| value.get(name));
        range_middle(value)
    };
    let mut values: Vec<f64> = names.iter().map(|name| read(name)).collect();
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        modified_label(ui, key, stored.is_some());
        for (name, value) in names.iter().zip(&mut values) {
            ui.label(name.trim_end_matches("MinMax"));
            let speed = if damage { 0.5 } else { 0.01 };
            changed |= ui
                .add(
                    egui::DragValue::new(value)
                        .speed(speed)
                        .range(0.0..=100000.0)
                        .max_decimals(3),
                )
                .changed();
        }
        if reset_button(ui, stored.is_some()) {
            store_field(ext, key, None);
        }
    });
    if changed {
        let table: serde_json::Map<String, Value> = names
            .iter()
            .zip(values)
            .map(|(name, value)| {
                let value = if damage {
                    format!("{value},{value}").into()
                } else {
                    value.into()
                };
                (name.to_string(), value)
            })
            .collect();
        store_field(ext, key, Some(Value::Object(table)));
    }
}

fn show_one_handed(ui: &mut Ui, ext: &mut ItemExt) {
    let stored = ext
        .fields
        .get("requirements")
        .and_then(|value| value.get("requiredSkill"));
    let current = stored.and_then(Value::as_str).unwrap_or("").to_string();
    let mut chosen = current.clone();
    let label = |value: &str| {
        ONE_HANDED
            .iter()
            .find(|(known, _)| *known == value)
            .map_or("By class rank", |entry| entry.1)
    };
    ui.horizontal(|ui| {
        modified_label(ui, "Use in one hand", label(&current) != ONE_HANDED[0].1);
        egui::ComboBox::from_id_salt("sas1_item_ext_one_handed")
            .selected_text(label(&current))
            .show_ui(ui, |ui| {
                for (value, label) in ONE_HANDED {
                    ui.selectable_value(&mut chosen, value.to_string(), label);
                }
            });
    });
    if chosen != current {
        let value = (!chosen.is_empty()).then(|| serde_json::json!({ "requiredSkill": chosen }));
        store_field(ext, "requirements", value);
    }
}

/// Fields of older imports that nothing reads.
fn show_leftovers(ui: &mut Ui, ext: &mut ItemExt, category: i32) {
    let working = working_fields(category);
    let unused: Vec<String> = ext
        .fields
        .keys()
        .filter(|key| !working.contains(&key.as_str()))
        .cloned()
        .collect();
    if unused.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "From an older import and without effect: {}",
                unused.join(", ")
            ),
        );
        if ui.button("Remove").clicked() {
            ext.fields.retain(|key, _| !unused.contains(key));
        }
    });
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
    ui.label(format!("{label} ({})", ext.affixes.len()));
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
                "Values: lvl, str, end, dex, will, mag, wis, vit, luck, scalem, scalew, hp, xhp, mp, xmp, sp, xsp, wds, fat, cpt, salt, gold, mainrank.\nThe x stands for the maximum.",
            );
            ui.label(
                "1 while true, else 0: twohanded, fists, nobal, the weapon's element (fire, light, poison, holy, arcane) and its type (dagger, sword, greatsword and so on).",
            );
            ui.label(
                "Operators: + - * / %, comparisons, and/or/not, ternary ? :, parentheses, min/max/abs/sqrt/floor/ceil/round/clamp/pow.",
            );
        });
}

pub fn show_section(ui: &mut Ui, def: &LootDef, ext: &mut ItemExt) {
    let modified = !item_ext_is_empty(ext);
    let title = egui::RichText::new("Extended Item Fields (item_ext.json)");
    let title = if modified { title.color(CHANGED_COLOR) } else { title };
    egui::CollapsingHeader::new(title)
        .id_salt("sas1_item_ext_section")
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                "Item settings the game's own files have no room for. SaS1Resalter applies them.",
            );
            if ui.button("Reset extended fields to vanilla").clicked() {
                ext.fields.clear();
                ext.affixes.clear();
            }
            match def.category {
                sas_parser::sas1::loot_names::CATEGORY_WEAPON => {
                    show_text(ui, ext, "weaponShieldLink", "", &[]);
                    show_number(ui, ext, "weaponSpellDamage", 0.0, 0.1);
                    ui.weak("weaponSpellDamage replaces the weapon's attack for spell damage. Staves and wands have 10 to 28.");
                    show_one_handed(ui, ext);
                }
                sas_parser::sas1::loot_names::CATEGORY_SHIELD => {
                    show_text(ui, ext, "parryAnim", "", &PARRY_ANIMS);
                    show_number(ui, ext, "parryTime", 0.0, 0.01);
                    ui.weak("parryTime only works with a parryAnim.");
                    show_table(ui, ext, "bashDamage", &DAMAGE_KEYS, true);
                    show_table(ui, ext, "bashScaling", &SCALING_KEYS, false);
                    ui.weak("Bash damage is used by shields with the shieldsmash animation.");
                }
                sas_parser::sas1::loot_names::CATEGORY_CONSUMABLE => {
                    show_text(ui, ext, "actionEffect", "", &[]);
                    show_bool(ui, ext, "affixesReplaceEffect", false);
                    show_bool(ui, ext, "consumeDepletes", true);
                    show_number(ui, ext, "staminaCost", 0.0, 0.1);
                    show_number(ui, ext, "focusCost", 0.0, 0.1);
                }
                sas_parser::sas1::loot_names::CATEGORY_MAGIC => {
                    show_bool(ui, ext, "affixesReplaceEffect", false);
                    ui.weak("Costs, balance and projectile are in the Spells tab.");
                }
                _ => {}
            }
            show_leftovers(ui, ext, def.category);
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
