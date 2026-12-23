//! Character Sheet tab backed by rules/charactersheet.json.

use crate::app::ResalinatedApp;
use crate::character_sheet::{
    CHAR_AFFIXES_KEY, FORMULA_DEFS, FORMULAS_GROUP, SAS2_SHEET_GROUPS, SHEET_GROUPS, SheetField,
    SheetFieldKind, SheetValue, char_affixes_value, default_char_affixes,
};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sidecars::AffixDef;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct CharacterSheetUi {
    pub search: String,
    pub show_modified: bool,
}

fn stored_value(app: &ResalinatedApp, group: &str, field: &str) -> Option<Value> {
    app.character_sheet
        .groups
        .get(group)
        .and_then(|value| value.as_object())
        .and_then(|object| object.get(field))
        .cloned()
}

fn set_field(app: &mut ResalinatedApp, group: &str, field: &str, value: Option<Value>) {
    if let Some(value) = value {
        let entry = app
            .character_sheet
            .groups
            .entry(group.to_string())
            .or_insert_with(|| Value::Object(Default::default()));
        if !entry.is_object() {
            *entry = Value::Object(Default::default());
        }
        if let Some(object) = entry.as_object_mut() {
            object.insert(field.to_string(), value);
        }
        return;
    }
    let mut remove_group = false;
    if let Some(object) = app
        .character_sheet
        .groups
        .get_mut(group)
        .and_then(|value| value.as_object_mut())
    {
        object.remove(field);
        remove_group = object.is_empty();
    }
    if remove_group {
        app.character_sheet.groups.remove(group);
    }
}

fn effective_bool(app: &ResalinatedApp, group: &str, field: &str, default: bool) -> bool {
    stored_value(app, group, field)
        .and_then(|value| value.as_bool())
        .unwrap_or(default)
}

fn effective_number(app: &ResalinatedApp, group: &str, field: &str, default: f64) -> f64 {
    stored_value(app, group, field)
        .and_then(|value| value.as_f64())
        .unwrap_or(default)
}

fn effective_point(app: &ResalinatedApp, group: &str, field: &str, default: (f64, f64)) -> (f64, f64) {
    let Some(value) = stored_value(app, group, field) else {
        return default;
    };
    let Some(object) = value.as_object() else {
        return default;
    };
    (
        object.get("X").and_then(Value::as_f64).unwrap_or(default.0),
        object.get("Y").and_then(Value::as_f64).unwrap_or(default.1),
    )
}

fn field_modified(app: &ResalinatedApp, group: &str, field: &SheetField) -> bool {
    let Some(value) = stored_value(app, group, field.key) else {
        return false;
    };
    match (field.default, field.kind) {
        (SheetValue::Bool(default), SheetFieldKind::Bool) => {
            value.as_bool() != Some(default)
        }
        (SheetValue::Number(default), SheetFieldKind::Number) => {
            value.as_f64() != Some(default)
        }
        (SheetValue::Point(x, y), SheetFieldKind::Point) => {
            let Some(object) = value.as_object() else {
                return true;
            };
            let value_x = object.get("X").and_then(Value::as_f64).unwrap_or(x);
            let value_y = object.get("Y").and_then(Value::as_f64).unwrap_or(y);
            value_x != x || value_y != y
        }
        _ => true,
    }
}

fn group_modified(app: &ResalinatedApp, group_key: &str, fields: &[SheetField]) -> bool {
    fields
        .iter()
        .any(|field| field_modified(app, group_key, field))
}

fn formula_status(text: &str) -> Result<f64, String> {
    let mut context = BTreeMap::new();
    for keyword in sas_parser::value_expr::KNOWN_KEYWORDS {
        context.insert((*keyword).to_string(), 1.0);
    }
    context.insert("vala".into(), 2.0);
    context.insert("valb".into(), 1.0);
    sas_parser::value_expr::evaluate_text(text, &context)
}

fn show_expression_status(ui: &mut Ui, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    match formula_status(text) {
        Ok(value) => {
            ui.label(format!("Preview: {value:.4}"))
                .on_hover_text("Evaluated with sample keyword values.");
        }
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Expression error: {error}"));
        }
    }
}

fn set_formula(app: &mut ResalinatedApp, key: &str, value: Option<String>) {
    if let Some(value) = value {
        let entry = app
            .character_sheet
            .groups
            .entry(FORMULAS_GROUP.to_string())
            .or_insert_with(|| Value::Object(Default::default()));
        if !entry.is_object() {
            *entry = Value::Object(Default::default());
        }
        if let Some(object) = entry.as_object_mut() {
            object.insert(key.to_string(), Value::String(value));
        }
        return;
    }
    let mut remove_group = false;
    if let Some(object) = app
        .character_sheet
        .groups
        .get_mut(FORMULAS_GROUP)
        .and_then(|value| value.as_object_mut())
    {
        object.remove(key);
        remove_group = object.is_empty();
    }
    if remove_group {
        app.character_sheet.groups.remove(FORMULAS_GROUP);
    }
}

fn stored_formula(app: &ResalinatedApp, key: &str) -> Option<String> {
    app.character_sheet
        .groups
        .get(FORMULAS_GROUP)
        .and_then(|value| value.as_object())
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn show_sheet_group(app: &mut ResalinatedApp, ui: &mut Ui, group: &crate::character_sheet::SheetGroup, needle: &str) {
    let group_matches = needle.is_empty()
        || group.key.to_lowercase().contains(needle)
        || group.label.to_lowercase().contains(needle);
    let fields: Vec<SheetField> = group
        .fields
        .iter()
        .copied()
        .filter(|field| {
            group_matches || field.key.to_lowercase().contains(needle)
        })
        .collect();
    if fields.is_empty() {
        return;
    }
    let modified = group_modified(app, group.key, group.fields);
    if app.character_sheet_ui.show_modified && !modified {
        return;
    }
    ui.label(
        egui::RichText::new(group.label)
            .strong()
            .color(if modified { CHANGED_COLOR } else { ui.visuals().text_color() }),
    );
    egui::Grid::new(format!("character_sheet_{}", group.key))
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Field");
            ui.label("Value");
            ui.label("Vanilla");
            ui.label("");
            ui.end_row();
            for field in fields {
                let modified = field_modified(app, group.key, &field);
                if modified {
                    ui.colored_label(CHANGED_COLOR, field.key);
                } else {
                    ui.label(field.key);
                }
                let default_text = match field.default {
                    SheetValue::Bool(default) => {
                        let mut value = effective_bool(app, group.key, field.key, default);
                        if ui.checkbox(&mut value, "").changed() {
                            let next = if value == default {
                                None
                            } else {
                                Some(Value::Bool(value))
                            };
                            set_field(app, group.key, field.key, next);
                        }
                        default.to_string()
                    }
                    SheetValue::Number(default) => {
                        let mut value = effective_number(app, group.key, field.key, default);
                        let speed = if default.abs() < 1.0 { 0.005 } else { 0.1 };
                        if ui
                            .add(
                                egui::DragValue::new(&mut value)
                                    .speed(speed)
                                    .max_decimals(4),
                            )
                            .changed()
                        {
                            let next = if value == default {
                                None
                            } else {
                                serde_json::Number::from_f64(value).map(Value::Number)
                            };
                            set_field(app, group.key, field.key, next);
                        }
                        format!("{default}")
                    }
                    SheetValue::Point(default_x, default_y) => {
                        let (mut x, mut y) =
                            effective_point(app, group.key, field.key, (default_x, default_y));
                        let mut changed = false;
                        ui.horizontal(|ui| {
                            ui.label("X");
                            changed |= ui
                                .add(egui::DragValue::new(&mut x).speed(0.5).max_decimals(3))
                                .changed();
                            ui.label("Y");
                            changed |= ui
                                .add(egui::DragValue::new(&mut y).speed(0.5).max_decimals(3))
                                .changed();
                        });
                        if changed {
                            let next = if x == default_x && y == default_y {
                                None
                            } else {
                                Some(serde_json::json!({ "X": x, "Y": y }))
                            };
                            set_field(app, group.key, field.key, next);
                        }
                        format!("({default_x}, {default_y})")
                    }
                };
                ui.label(default_text);
                if ui
                    .add_enabled(modified, egui::Button::new("Reset"))
                    .clicked()
                {
                    set_field(app, group.key, field.key, None);
                }
                ui.end_row();
            }
        });
    if ui
        .button(format!("Reset {} to vanilla", group.key))
        .clicked()
    {
        app.character_sheet.groups.remove(group.key);
    }
    ui.separator();
}

fn show_char_affixes(app: &mut ResalinatedApp, ui: &mut Ui, needle: &str) {
    let stored = app.character_sheet.groups.get(CHAR_AFFIXES_KEY).cloned();
    let default_rows = default_char_affixes();
    let mut rows = match stored {
        Some(Value::Array(_)) => stored
            .clone()
            .and_then(|value| serde_json::from_value::<Vec<AffixDef>>(value).ok())
            .unwrap_or_else(default_char_affixes),
        Some(_) => default_char_affixes(),
        None => default_char_affixes(),
    };
    let modified = stored.is_some() && rows != default_rows;
    let group_matches = needle.is_empty() || "charaffixes".contains(needle);
    if app.character_sheet_ui.show_modified && !modified {
        return;
    }
    if !group_matches {
        return;
    }
    ui.label(
        egui::RichText::new("Char Affixes")
            .strong()
            .color(if modified { CHANGED_COLOR } else { ui.visuals().text_color() }),
    );
    let mut changed = false;
    let mut remove_row = None;
    for (index, row) in rows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("Affix {}", index + 1));
            changed |= ui
                .add(egui::TextEdit::singleline(&mut row.eid).desired_width(150.0))
                .changed();
            changed |= ui
                .add(egui::TextEdit::singleline(&mut row.value).desired_width(140.0))
                .changed();
            if !row.value.trim().is_empty() {
                match formula_status(&row.value) {
                    Ok(_) => {}
                    Err(error) => {
                        ui.colored_label(egui::Color32::LIGHT_RED, "invalid value")
                            .on_hover_text(error);
                    }
                }
            }
            ui.label("Dur");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut row.duration).desired_width(50.0))
                .changed();
            ui.label("Prop");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut row.property).desired_width(50.0))
                .changed();
            if ui.small_button("x").clicked() {
                remove_row = Some(index);
            }
        });
    }
    if let Some(index) = remove_row {
        rows.remove(index);
        changed = true;
    }
    if ui.button("Add affix").clicked() {
        rows.push(AffixDef {
            eid: "NONE".into(),
            value: "0".into(),
            duration: "0".into(),
            property: "0".into(),
        });
        changed = true;
    }
    if ui.button("Reset char affixes to vanilla").clicked() {
        app.character_sheet.groups.remove(CHAR_AFFIXES_KEY);
    } else if changed {
        if rows == default_rows {
            app.character_sheet.groups.remove(CHAR_AFFIXES_KEY);
        } else {
            app.character_sheet.groups.insert(
                CHAR_AFFIXES_KEY.to_string(),
                serde_json::to_value(&rows).unwrap_or_else(|_| char_affixes_value()),
            );
        }
    }
    ui.separator();
}

/// The SaS2 form of the charAffixes list, edited like item bonuses.
fn show_character_bonuses(app: &mut ResalinatedApp, ui: &mut Ui, needle: &str) {
    let mut ext = sas_parser::sidecars::ItemExt::default();
    ext.affixes = app
        .character_sheet
        .groups
        .get(CHAR_AFFIXES_KEY)
        .and_then(|value| serde_json::from_value::<Vec<AffixDef>>(value.clone()).ok())
        .unwrap_or_default();
    ext.affixes.retain(|affix| affix.eid != "NONE");
    let modified = !ext.affixes.is_empty();
    let matches = needle.is_empty() || "character bonuses charaffixes".contains(needle);
    if !matches || (app.character_sheet_ui.show_modified && !modified) {
        return;
    }
    let before = ext.clone();
    let title = match ext.affixes.len() {
        0 => "Character bonuses".to_string(),
        count => format!("Character bonuses ({count} set)"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("sas2_character_bonus")
        .show(ui, |ui| {
            ui.label("Every character has these, whatever they wear. Percentages are fractions, so 0.25 is +25%.");
            crate::tabs::item_bonus_sas2::show_bonus_groups(ui, &mut ext, "character", false);
        });
    if ext == before {
        return;
    }
    match serde_json::to_value(&ext.affixes) {
        Ok(rows) if !ext.affixes.is_empty() => {
            app.character_sheet.groups.insert(CHAR_AFFIXES_KEY.to_string(), rows);
        }
        _ => {
            app.character_sheet.groups.remove(CHAR_AFFIXES_KEY);
        }
    }
}

fn show_formulas(app: &mut ResalinatedApp, ui: &mut Ui, needle: &str) {
    let formulas_modified = app
        .character_sheet
        .groups
        .get(FORMULAS_GROUP)
        .and_then(|value| value.as_object())
        .is_some_and(|object| !object.is_empty());
    if app.character_sheet_ui.show_modified && !formulas_modified {
        return;
    }
    ui.label(
        egui::RichText::new("Formulas (2.1 compatibility)")
            .strong()
            .color(if formulas_modified { CHANGED_COLOR } else { ui.visuals().text_color() }),
    );
    ui.label(
        "Optional legacy formula strings validated with the shared value expression evaluator.\nValues use sample keywords in the preview.",
    );
    let mut shown = 0;
    for (key, sample) in FORMULA_DEFS {
        if !needle.is_empty() && !key.to_lowercase().contains(needle) {
            continue;
        }
        shown += 1;
        let stored = stored_formula(app, key);
        let mut text = stored.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            if stored.is_some() {
                ui.colored_label(CHANGED_COLOR, *key);
            } else {
                ui.label(*key);
            }
            let response = ui.add(
                egui::TextEdit::singleline(&mut text)
                    .hint_text(*sample)
                    .desired_width(420.0),
            );
            if response.changed() {
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    set_formula(app, key, None);
                } else {
                    set_formula(app, key, Some(trimmed));
                }
            }
            if ui
                .add_enabled(stored.is_some(), egui::Button::new("Reset"))
                .clicked()
            {
                set_formula(app, key, None);
            }
        });
        show_expression_status(ui, &text);
    }
    if shown > 0 && formulas_modified && ui.button("Reset all formulas to vanilla").clicked() {
        app.character_sheet.groups.remove(FORMULAS_GROUP);
    }
    ui.separator();
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let sas2 = app.active_game == Some(sas_parser::Game::Sas2);
    let groups = if sas2 { SAS2_SHEET_GROUPS } else { SHEET_GROUPS };
    ui.heading("Character Sheet");
    if sas2 {
        ui.label(
            "Player constants with the game's values.\nOnly values that differ are stored in rules/charactersheet.json.\nDeath loss ratios go from 0 (keep everything) to 1.",
        );
    } else {
        ui.label(
            "Values that differ from vanilla are stored in rules/charactersheet.json.",
        );
        ui.label(
            "Runtime consumption of these groups is handled by the SaS1Resalter rules patches.\nFormula strings are validated with the shared value expression evaluator.",
        );
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.text_edit_singleline(&mut app.character_sheet_ui.search);
        ui.checkbox(&mut app.character_sheet_ui.show_modified, "Show only modified");
        if ui.button("Reset all character sheet values to vanilla").clicked() {
            app.character_sheet.groups.clear();
        }
    });
    ui.separator();

    let needle = app.character_sheet_ui.search.trim().to_lowercase();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for group in groups {
            show_sheet_group(app, ui, group, &needle);
        }
        if sas2 {
            show_character_bonuses(app, ui, &needle);
        } else {
            show_char_affixes(app, ui, &needle);
            show_formulas(app, ui, &needle);
        }

        let known: Vec<&str> = groups
            .iter()
            .map(|group| group.key)
            .chain([CHAR_AFFIXES_KEY, FORMULAS_GROUP])
            .collect();
        let extra: Vec<String> = app
            .character_sheet
            .groups
            .keys()
            .filter(|key| !known.contains(&key.as_str()))
            .cloned()
            .collect();
        if !extra.is_empty() {
            ui.colored_label(
                egui::Color32::YELLOW,
                "Unknown groups or fields in this preset are preserved unchanged.",
            );
            for key in extra {
                ui.horizontal(|ui| {
                    ui.label(format!("Unknown group: {key}"));
                    if ui.button("Remove").clicked() {
                        app.character_sheet.groups.remove(&key);
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ResalinatedConfig;
    use sas_parser::Edition;

    #[test]
    fn setting_default_removes_field_and_empty_group() {
        let mut app =
            ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
        set_field(
            &mut app,
            "charStats",
            "health",
            Some(Value::from(120.0)),
        );
        assert_eq!(app.character_sheet.groups["charStats"]["health"], 120.0);
        set_field(&mut app, "charStats", "health", None);
        assert!(!app.character_sheet.groups.contains_key("charStats"));
    }

    #[test]
    fn formula_validation_accepts_sodium_expressions_and_rejects_unknown_keywords() {
        assert!(formula_status("lvl > 40 ? lvl * 2 : lvl + 1").is_ok());
        assert!(formula_status("vala * valb + 1").is_ok());
        let error = formula_status("mystery + 1").unwrap_err();
        assert!(error.contains("unknown keyword 'mystery'"), "{error}");
        assert!(formula_status("2 +").is_err());
    }
}
