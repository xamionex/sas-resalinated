//! Salt and Sanctuary character classes tab.

use crate::app::ResalinatedApp;
use crate::charclass::{
    CHARCLASS_KEYS, CHARCLASS_STARTING_SKILL_SLOTS, CHARCLASS_TITLE_COUNT, default_class,
    effective_class,
};
use crate::tabs::utils::{CHANGED_COLOR, language_name, language_short};
use eframe::egui;
use egui::{Color32, Ui};
use sas_parser::Game;

#[derive(Clone, Debug, Default)]
pub struct CharclassesUi {
    pub selected: usize,
    pub language: usize,
    pub status: Option<String>,
}

fn changed_label(ui: &mut Ui, label: &str, changed: bool) {
    if changed {
        ui.colored_label(CHANGED_COLOR, label);
    } else {
        ui.label(label);
    }
}

fn slot_array(
    ui: &mut Ui,
    id: &str,
    title: &str,
    slots: &mut [String],
    vanilla: &[String],
    help: &str,
) {
    ui.label(egui::RichText::new(title).strong()).on_hover_text(help);
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([12.0, 4.0])
        .striped(true)
        .show(ui, |ui| {
            for (index, slot) in slots.iter_mut().enumerate() {
                let changed = vanilla.get(index).is_none_or(|value| value != slot);
                changed_label(ui, &format!("Slot {}:", index + 1), changed);
                ui.add(egui::TextEdit::singleline(slot).desired_width(280.0));
                ui.end_row();
            }
        });
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    if app.active_game != Some(Game::Sas1) {
        ui.label("Character classes are only available for Salt and Sanctuary.");
        return;
    }

    let mut selected = app.charclasses_ui.selected.min(CHARCLASS_KEYS.len() - 1);
    egui::Panel::left("charclasses_list_panel")
        .resizable(true)
        .default_size(220.0)
        .show(ui, |ui| {
            ui.heading("Character Classes");
            ui.label(
                egui::RichText::new(
                    "8 starting classes. Only classes changed from vanilla are stored in the preset.",
                )
                .small()
                .weak(),
            );
            ui.separator();
            for (index, key) in CHARCLASS_KEYS.iter().enumerate() {
                let default = default_class(index);
                let title = app
                    .charclasses
                    .classes
                    .get(*key)
                    .and_then(|class| class.titles.first())
                    .filter(|title| !title.is_empty())
                    .cloned()
                    .unwrap_or_else(|| default.titles[0].clone());
                let modified = app
                    .charclasses
                    .classes
                    .get(*key)
                    .is_some_and(|class| !class.is_empty());
                let label = format!("{}{}", title, if modified { " *" } else { "" });
                if ui
                    .selectable_label(selected == index, label)
                    .on_hover_text(format!("Internal key: {}", key))
                    .clicked()
                {
                    selected = index;
                }
            }
            ui.separator();
            ui.label(
                egui::RichText::new(
                    "Starting skills: only 2 fit in the save. Extra Desalinated skills cannot be stored safely.",
                )
                .small()
                .weak(),
            );
            if let Some(status) = &app.charclasses_ui.status {
                ui.colored_label(Color32::LIGHT_GREEN, status);
            }
        });
    app.charclasses_ui.selected = selected;

    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let key = CHARCLASS_KEYS[selected];
            let vanilla = default_class(selected);
            let mut class = effective_class(&app.charclasses, selected);
            let before = class.clone();
            let mut reset = false;

            ui.horizontal(|ui| {
                let title = class
                    .titles
                    .first()
                    .filter(|title| !title.is_empty())
                    .cloned()
                    .unwrap_or_else(|| vanilla.titles[0].clone());
                ui.heading(format!("{} ({})", title, key));
                if class != vanilla
                    && ui
                        .button("Reset to Vanilla")
                        .on_hover_text("Remove this class from the preset and restore the game values")
                        .clicked()
                {
                    reset = true;
                }
            });
            if reset {
                class = vanilla.clone();
                app.charclasses_ui.status = Some(format!("Reset {} to vanilla", key));
            }
            if class != vanilla {
                ui.colored_label(CHANGED_COLOR, "Modified from vanilla");
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Title language:");
                let language = app.charclasses_ui.language.min(CHARCLASS_TITLE_COUNT - 1);
                egui::ComboBox::from_id_salt("charclass_language")
                    .selected_text(language_name(Game::Sas1, language))
                    .show_ui(ui, |ui| {
                        for index in 0..CHARCLASS_TITLE_COUNT {
                            ui.selectable_value(
                                &mut app.charclasses_ui.language,
                                index,
                                format!(
                                    "{} {}",
                                    language_short(Game::Sas1, index),
                                    language_name(Game::Sas1, index)
                                ),
                            );
                        }
                    });
            });
            let language = app.charclasses_ui.language.min(CHARCLASS_TITLE_COUNT - 1);
            ui.horizontal(|ui| {
                changed_label(
                    ui,
                    &format!("Title ({}):", language_short(Game::Sas1, language)),
                    class.titles[language] != vanilla.titles[language],
                );
                ui.add(
                    egui::TextEdit::singleline(&mut class.titles[language])
                        .desired_width(320.0),
                )
                .on_hover_text(
                    "Empty keeps the game's vanilla localized title for this language.",
                );
            });

            ui.separator();
            ui.label(egui::RichText::new("Armor slots").strong());
            egui::Grid::new("charclass_armor")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    changed_label(ui, "Helm:", class.helm != vanilla.helm);
                    ui.add(egui::TextEdit::singleline(&mut class.helm).desired_width(280.0));
                    ui.end_row();
                    changed_label(ui, "Armor:", class.armor != vanilla.armor);
                    ui.add(egui::TextEdit::singleline(&mut class.armor).desired_width(280.0));
                    ui.end_row();
                    changed_label(ui, "Gloves:", class.gloves != vanilla.gloves);
                    ui.add(egui::TextEdit::singleline(&mut class.gloves).desired_width(280.0));
                    ui.end_row();
                    changed_label(ui, "Boots:", class.boots != vanilla.boots);
                    ui.add(egui::TextEdit::singleline(&mut class.boots).desired_width(280.0));
                    ui.end_row();
                });

            ui.separator();
            ui.label(egui::RichText::new("Weapon loadouts").strong())
                .on_hover_text("Two loadouts of mainhand, offhand and charm. Use empty strings for no item.");
            ui.horizontal(|ui| {
                ui.add_sized([80.0, 18.0], egui::Label::new(""));
                ui.add_sized([180.0, 18.0], egui::Label::new("Mainhand"));
                ui.add_sized([180.0, 18.0], egui::Label::new("Offhand"));
                ui.add_sized([180.0, 18.0], egui::Label::new("Charm"));
            });
            for row in 0..2 {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [80.0, 18.0],
                        egui::Label::new(format!("Loadout {}:", row + 1)),
                    );
                    for col in 0..3 {
                        let changed = class.loadout[row][col] != vanilla.loadout[row][col];
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut class.loadout[row][col])
                                .text_color(if changed {
                                    CHANGED_COLOR
                                } else {
                                    ui.visuals().text_color()
                                })
                                .desired_width(170.0),
                        );
                        if changed {
                            response.on_hover_text("Modified from vanilla");
                        }
                    }
                });
            }

            ui.separator();
            slot_array(
                ui,
                "charclass_consumables",
                "Consumables (6 hotbar slots)",
                &mut class.consumables,
                &vanilla.consumables,
                "Item names, optionally with a count such as waterpot/5.",
            );
            ui.add_space(8.0);
            slot_array(
                ui,
                "charclass_incantations",
                "Incantations (6 hotbar slots)",
                &mut class.incantations,
                &vanilla.incantations,
                "Prayer or spell names, one per slot.",
            );

            ui.separator();
            slot_array(
                ui,
                "charclass_rings",
                "Rings (4 slots)",
                &mut class.rings,
                &vanilla.rings,
                "Starting ring item names.",
            );

            ui.separator();
            ui.label(egui::RichText::new("Starting skills").strong());
            ui.label(
                egui::RichText::new(
                    "The save stores only two class skill unlocks. Use -1 for an empty slot.",
                )
                .small()
                .weak(),
            );
            egui::Grid::new("charclass_starting_skills")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    for slot in 0..CHARCLASS_STARTING_SKILL_SLOTS {
                        changed_label(
                            ui,
                            &format!("Skill {}:", slot + 1),
                            class.starting_skills[slot] != vanilla.starting_skills[slot],
                        );
                        ui.add(
                            egui::DragValue::new(&mut class.starting_skills[slot])
                                .speed(1)
                                .range(-1..=499),
                        );
                        ui.end_row();
                    }
                });
            if let Some(catalog) = app.sas1.skilltree.catalog.as_ref() {
                let mut warnings = Vec::new();
                for (slot, id) in class.starting_skills.iter().enumerate() {
                    if *id >= 0 && (*id as usize) >= catalog.nodes.len() {
                        warnings.push(format!(
                            "Skill {} points at node {} but the loaded tree has {} nodes.",
                            slot + 1,
                            id,
                            catalog.nodes.len()
                        ));
                    }
                }
                for warning in warnings {
                    ui.colored_label(Color32::YELLOW, warning);
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                changed_label(
                    ui,
                    "Starting level:",
                    class.starting_level != vanilla.starting_level,
                );
                ui.add(
                    egui::DragValue::new(&mut class.starting_level)
                        .speed(1)
                        .range(1..=999),
                );
            });
            ui.label(
                egui::RichText::new(
                    "Starting level is applied to new characters created with this class.",
                )
                .small()
                .weak(),
            );

            if class != before && !reset {
                app.charclasses_ui.status = None;
            }
            if class == vanilla {
                app.charclasses.classes.remove(key);
            } else {
                app.charclasses
                    .classes
                    .insert(key.to_string(), class.normalized());
            }
        });
    });
}
