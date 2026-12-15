//! Creed Items tab for Salt and Sanctuary. Edits rules/creeditems.json.

use crate::app::ResalinatedApp;
use crate::sidecars::vanilla_creed;
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;

const SLOT_HELP: [&str; 4] = [
    "HP consumable",
    "MP consumable",
    "Slot 1 consumable",
    "Slot 2 consumable",
];

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Creed Items");
    ui.label(
        "Per-creed altar item names. The save format stores four creed unlock rows per creed, so only four consumables are kept.",
    );
    ui.label(
        "Entries are stored in rules/creeditems.json and applied by SaS1Resalter after Creeds.Init. Empty or vanilla rows use the game defaults.",
    );
    ui.separator();
    if ui.button("Reset all creeds to vanilla").clicked() {
        app.creed_items.creeds.clear();
    }
    ui.separator();

    let mut changes: Vec<(String, Option<sas_parser::sidecars::CreedItem>)> = Vec::new();
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("sas1_creed_items")
            .num_columns(8)
            .striped(true)
            .show(ui, |ui| {
                ui.label("Creed");
                ui.label("ID");
                ui.label("Alt monster");
                ui.label("HP item");
                ui.label("MP item");
                ui.label("Slot 1");
                ui.label("Slot 2");
                ui.label("");
                ui.end_row();

                for id in 1..=9 {
                    let key = id.to_string();
                    let Some(vanilla) = vanilla_creed(id) else {
                        continue;
                    };
                    let stored = app.creed_items.creeds.get(&key).cloned();
                    let mut item = stored.clone().unwrap_or_else(|| vanilla.clone());
                    item.id = id;
                    if item.consumables.len() < 4 {
                        item.consumables.resize(4, String::new());
                    }
                    let mut changed = false;
                    let modified = item != vanilla;
                    let name = sas_parser::sas1::names::creed_name(id);
                    if modified {
                        ui.colored_label(CHANGED_COLOR, format!("{name} *"));
                    } else {
                        ui.label(name);
                    }
                    ui.label(id.to_string());
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut item.alt_monster_str)
                                .desired_width(100.0),
                        )
                        .changed();
                    for slot in 0..4 {
                        let response = ui
                            .add(
                                egui::TextEdit::singleline(&mut item.consumables[slot])
                                    .desired_width(130.0),
                            )
                            .on_hover_text(SLOT_HELP[slot]);
                        changed |= response.changed();
                    }
                    if stored.is_some()
                        && ui
                            .button("Reset")
                            .on_hover_text("Restore this creed from the vanilla game data")
                            .clicked()
                    {
                        changes.push((key.clone(), None));
                    } else if changed {
                        item.consumables.truncate(4);
                        if item == vanilla {
                            changes.push((key.clone(), None));
                        } else {
                            changes.push((key.clone(), Some(item)));
                        }
                    }
                    ui.end_row();
                }
            });

        let extra: Vec<String> = app
            .creed_items
            .creeds
            .keys()
            .filter(|key| {
                key.parse::<i32>()
                    .map(|id| !(1..=9).contains(&id))
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        if !extra.is_empty() {
            ui.separator();
            ui.colored_label(
                egui::Color32::YELLOW,
                "Entries with unknown creed IDs are ignored by the loader.",
            );
            for key in extra {
                ui.horizontal(|ui| {
                    ui.label(format!("Entry key: {key}"));
                    if ui.button("Remove").clicked() {
                        changes.push((key, None));
                    }
                });
            }
        }
    });

    for (key, value) in changes {
        match value {
            Some(item) => {
                app.creed_items.creeds.insert(key, item);
            }
            None => {
                app.creed_items.creeds.remove(&key);
            }
        }
    }
}
