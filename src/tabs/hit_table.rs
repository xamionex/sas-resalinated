//! SaS1 Hit Table tab backed by rules/hitstable.json.

use crate::app::ResalinatedApp;
use crate::hit_table_defaults::HIT_TRIGGERS;
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sidecars::HitRow;

#[derive(Clone, Debug, Default)]
pub struct HitTableUi {
    pub search: String,
    pub show_modified: bool,
}

fn show_row(ui: &mut Ui, id: i32, name: &str, row: &mut HitRow, modified: bool) -> bool {
    if modified {
        ui.colored_label(CHANGED_COLOR, id.to_string());
        ui.colored_label(CHANGED_COLOR, name);
    } else {
        ui.label(id.to_string());
        ui.label(name);
    }
    ui.add(
        egui::DragValue::new(&mut row.damage_percent)
            .speed(1.0)
            .range(0.0..=10000.0)
            .max_decimals(3),
    );
    ui.add(
        egui::DragValue::new(&mut row.stagger_add)
            .speed(0.5)
            .range(-1000.0..=10000.0)
            .max_decimals(3),
    );
    ui.add(
        egui::DragValue::new(&mut row.stamina_cost)
            .speed(0.5)
            .range(-1000.0..=10000.0)
            .max_decimals(3),
    );
    ui.add(
        egui::DragValue::new(&mut row.stamina_cost_one_hand)
            .speed(0.5)
            .range(-1000.0..=10000.0)
            .max_decimals(3),
    );
    ui.add(
        egui::DragValue::new(&mut row.stamina_regen_freeze)
            .speed(0.05)
            .range(-100.0..=100.0)
            .max_decimals(3),
    );
    ui.add_enabled(modified, egui::Button::new("Reset"))
        .clicked()
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Hit Table");
    ui.label(
        "Per-trigger hit values from the Desalinated hitstable format.\nDamage is stored as percent points (100.0 = 100%); stamina -1 disables the stamina cost.",
    );
    ui.label(
        "Only rows that differ from vanilla are stored in rules/hitstable.json.\nRuntime patches consume these rows in SaS1Resalter.",
    );
    ui.separator();
    let mut reset_all = false;
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.text_edit_singleline(&mut app.hit_table_ui.search);
        ui.checkbox(&mut app.hit_table_ui.show_modified, "Show only modified");
        if ui.button("Reset all triggers to vanilla").clicked() {
            reset_all = true;
        }
    });
    if reset_all {
        app.hit_table.triggers.clear();
    }
    ui.separator();

    let needle = app.hit_table_ui.search.trim().to_lowercase();
    let mut changes: Vec<(String, Option<HitRow>)> = Vec::new();
    let mut extra_removals: Vec<String> = Vec::new();
    egui::ScrollArea::both().show(ui, |ui| {
        egui::Grid::new("sas1_hit_table")
            .num_columns(8)
            .striped(true)
            .show(ui, |ui| {
                ui.label("ID");
                ui.label("Trigger");
                ui.label("Damage %");
                ui.label("Stagger Add");
                ui.label("Stamina Cost");
                ui.label("One Hand");
                ui.label("Regen Freeze");
                ui.label("");
                ui.end_row();

                for trigger in HIT_TRIGGERS {
                    let stored = app.hit_table.triggers.get(trigger.name).cloned();
                    let mut row = stored.unwrap_or_else(|| trigger.row.clone());
                    let modified = row != trigger.row;
                    if !needle.is_empty()
                        && !trigger.name.to_lowercase().contains(&needle)
                        && !trigger.id.to_string().contains(&needle)
                    {
                        continue;
                    }
                    if app.hit_table_ui.show_modified && !modified {
                        continue;
                    }
                    let before = row.clone();
                    let reset = show_row(ui, trigger.id, trigger.name, &mut row, modified);
                    if reset || (row != before && row == trigger.row) {
                        changes.push((trigger.name.to_string(), None));
                    } else if row != before {
                        changes.push((trigger.name.to_string(), Some(row)));
                    }
                    ui.end_row();
                }
            });

        let known: Vec<&str> = HIT_TRIGGERS.iter().map(|trigger| trigger.name).collect();
        let extra: Vec<String> = app
            .hit_table
            .triggers
            .keys()
            .filter(|key| !known.contains(&key.as_str()))
            .cloned()
            .collect();
        if !extra.is_empty() {
            ui.separator();
            ui.colored_label(
                egui::Color32::YELLOW,
                "Extra trigger names in this preset are preserved unchanged.",
            );
            for key in extra {
                ui.horizontal(|ui| {
                    ui.label(format!("Extra trigger: {key}"));
                    if ui.button("Remove").clicked() {
                        extra_removals.push(key);
                    }
                });
            }
        }
    });

    for (name, row) in changes {
        match row {
            Some(row) => {
                app.hit_table.triggers.insert(name, row);
            }
            None => {
                app.hit_table.triggers.remove(&name);
            }
        }
    }
    for key in extra_removals {
        app.hit_table.triggers.remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_defaults_cover_known_trigger_ids() {
        assert_eq!(HIT_TRIGGERS.len(), 108);
        let light = HIT_TRIGGERS.iter().find(|trigger| trigger.name == "TRIGGER_SLASH_LIGHT").unwrap();
        assert_eq!(light.id, 0);
        assert_eq!(light.row.damage_percent, 100.0);
        assert_eq!(light.row.stamina_cost, 10.0);
    }
}
