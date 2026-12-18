//! Globals tab backed by rules/globals.json.

use crate::app::ResalinatedApp;
use crate::globals::{GLOBALS_GROUPS, GlobalValue, SAS2_GLOBALS_GROUPS};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use serde_json::Value;

fn stored_value(app: &ResalinatedApp, group: &str, field: &str) -> Option<Value> {
    app.globals
        .groups
        .get(group)
        .and_then(|value| value.as_object())
        .and_then(|object| object.get(field))
        .cloned()
}

fn set_value(app: &mut ResalinatedApp, group: &str, field: &str, value: Option<Value>) {
    let Some(value) = value else {
        let mut remove_group = false;
        if let Some(object) = app
            .globals
            .groups
            .get_mut(group)
            .and_then(|entry| entry.as_object_mut())
        {
            object.remove(field);
            remove_group = object.is_empty();
        }
        if remove_group {
            app.globals.groups.remove(group);
        }
        return;
    };
    let entry = app
        .globals
        .groups
        .entry(group.to_string())
        .or_insert_with(|| Value::Object(Default::default()));
    if !entry.is_object() {
        *entry = Value::Object(Default::default());
    }
    if let Some(object) = entry.as_object_mut() {
        object.insert(field.to_string(), value);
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

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let sas2 = app.active_game == Some(sas_parser::Game::Sas2);
    let groups = if sas2 { SAS2_GLOBALS_GROUPS } else { GLOBALS_GROUPS };
    ui.heading("Globals");
    if sas2 {
        ui.label(
            "Armor defense divisor and status effect rules for players and monsters. Status values are ratios on the game's numbers, 1.0 is vanilla. Only changed values are stored in rules/globals.json.",
        );
    } else {
        ui.label(
            "Global combat, defense, stagger, flask and elemental rules from the Desalinated globals format. Only values that differ from vanilla are stored in rules/globals.json.",
        );
        ui.label(
            "Runtime patches consume these group values in SaS1Resalter. Missing values keep the vanilla game behavior.",
        );
    }
    ui.separator();
    if ui.button("Reset all globals to vanilla").clicked() {
        app.globals.groups.clear();
    }
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for group in groups {
            let group_modified = group.fields.iter().any(|field| {
                let stored = stored_value(app, group.key, field.key);
                match (stored, field.default) {
                    (Some(Value::Bool(value)), GlobalValue::Bool(default)) => value != default,
                    (Some(Value::Number(value)), GlobalValue::Number(default)) => {
                        value.as_f64().is_some_and(|value| value != default)
                    }
                    (Some(_), _) => true,
                    (None, _) => false,
                }
            });
            if group_modified {
                ui.colored_label(CHANGED_COLOR, egui::RichText::new(group.label).strong());
            } else {
                ui.label(egui::RichText::new(group.label).strong());
            }
            egui::Grid::new(format!("globals_{}", group.key))
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Field");
                    ui.label("Value");
                    ui.label("Vanilla");
                    ui.label("");
                    ui.end_row();
                    for field in group.fields {
                        let stored = stored_value(app, group.key, field.key);
                        let modified = match field.default {
                            GlobalValue::Bool(default) => stored
                                .as_ref()
                                .and_then(Value::as_bool)
                                .is_some_and(|stored| stored != default),
                            GlobalValue::Number(default) => stored
                                .as_ref()
                                .and_then(Value::as_f64)
                                .is_some_and(|stored| stored != default),
                        };
                        let default_text = match field.default {
                            GlobalValue::Bool(default) => {
                                let mut value =
                                    effective_bool(app, group.key, field.key, default);
                                if modified {
                                    ui.colored_label(CHANGED_COLOR, field.key);
                                } else {
                                    ui.label(field.key);
                                }
                                let response = ui.checkbox(&mut value, "");
                                if response.changed() {
                                    let next = if value == default {
                                        None
                                    } else {
                                        Some(Value::Bool(value))
                                    };
                                    set_value(app, group.key, field.key, next);
                                }
                                default.to_string()
                            }
                            GlobalValue::Number(default) => {
                                let mut value =
                                    effective_number(app, group.key, field.key, default);
                                if modified {
                                    ui.colored_label(CHANGED_COLOR, field.key);
                                } else {
                                    ui.label(field.key);
                                }
                                let speed = if default.abs() < 1.0 { 0.005 } else { 0.1 };
                                let response = ui.add(
                                    egui::DragValue::new(&mut value)
                                        .speed(speed)
                                        .max_decimals(4),
                                );
                                if response.changed() {
                                    let next = if value == default {
                                        None
                                    } else {
                                        serde_json::Number::from_f64(value).map(Value::Number)
                                    };
                                    set_value(app, group.key, field.key, next);
                                }
                                format!("{default}")
                            }
                        };
                        ui.label(default_text);
                        if ui
                            .add_enabled(modified, egui::Button::new("Reset"))
                            .clicked()
                        {
                            set_value(app, group.key, field.key, None);
                        }
                        ui.end_row();
                    }
                });
            if ui.button(format!("Reset {} to vanilla", group.key)).clicked() {
                app.globals.groups.remove(group.key);
            }
            ui.separator();
        }

        let known: Vec<&str> = groups.iter().map(|group| group.key).collect();
        let extra: Vec<String> = app
            .globals
            .groups
            .keys()
            .filter(|key| !known.contains(&key.as_str()))
            .cloned()
            .collect();
        if !extra.is_empty() {
            ui.colored_label(
                egui::Color32::YELLOW,
                "Unknown groups in this preset are preserved unchanged.",
            );
            for key in extra {
                ui.horizontal(|ui| {
                    ui.label(format!("Unknown group: {key}"));
                    if ui.button("Remove").clicked() {
                        app.globals.groups.remove(&key);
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
        set_value(
            &mut app,
            "damageRules",
            "UsePlayerWeaponVariance",
            Some(Value::Bool(false)),
        );
        assert_eq!(
            app.globals.groups["damageRules"]["UsePlayerWeaponVariance"],
            Value::Bool(false)
        );
        set_value(&mut app, "damageRules", "UsePlayerWeaponVariance", None);
        assert!(!app.globals.groups.contains_key("damageRules"));
    }
}
