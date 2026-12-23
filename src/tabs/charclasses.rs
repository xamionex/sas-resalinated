//! Character classes tab for Salt and Sanctuary and Salt and Sacrifice.

use crate::app::ResalinatedApp;
use crate::charclass::{
    CHARCLASS_KEYS, CHARCLASS_STARTING_SKILL_SLOTS, CHARCLASS_TITLE_COUNT, CharacterClassDef,
    NamedCharacterClassDef, blank_custom_class as s1_blank_custom_class,
    default_class as s1_default_class, effective_class as s1_effective_class,
    effective_classes as s1_effective_classes,
};
use crate::tabs::item_picker::{self, ItemPickerState};
use crate::tabs::skill_picker::{SkillPick, SkillPickerState};
use crate::tabs::utils::{CHANGED_COLOR, language_name, language_short};
use eframe::egui;
use egui::{Color32, Ui};
use sas_parser::Game;
use sas_parser::charclass_sas2::{
    SAS2_CHARCLASS_KEYS, SAS2_CHARCLASS_TITLE_COUNT, SAS2_STARTING_SKILL_SLOTS,
    SAS2_STAT_COUNT, NamedSas2ClassDef, Sas2ClassDef, blank_custom_class as s2_blank_custom_class,
    default_class as s2_default_class, effective_class as s2_effective_class,
    effective_classes as s2_effective_classes,
};
use std::collections::HashSet;

/// Which Character Classes item-name field an item picker is filling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassItemField {
    Helm,
    Armor,
    Gloves,
    Boots,
    Loadout(usize, usize),
    Consumable(usize),
    Incantation(usize),
    Ring(usize),
    Weapon,
    Ranged,
    Ammunition,
    Ring1,
    Ring2,
    Amulet,
    Dagger,
}

#[derive(Clone, Default)]
pub struct CharclassesUi {
    /// Selected combined class index: 0..7 vanilla, 8.. custom classes in file order.
    pub selected: usize,
    pub language: usize,
    pub status: Option<String>,
    pub skill_picker: SkillPickerState,
    pub skill_picker_slot: Option<usize>,
    pub item_picker: ItemPickerState,
    pub item_picker_target: Option<ClassItemField>,
}

fn sas1_item_value(class: &CharacterClassDef, field: ClassItemField) -> String {
    match field {
        ClassItemField::Helm => class.helm.clone(),
        ClassItemField::Armor => class.armor.clone(),
        ClassItemField::Gloves => class.gloves.clone(),
        ClassItemField::Boots => class.boots.clone(),
        ClassItemField::Loadout(row, col) => class
            .loadout
            .get(row)
            .and_then(|row| row.get(col))
            .cloned()
            .unwrap_or_default(),
        ClassItemField::Consumable(slot) => {
            class.consumables.get(slot).cloned().unwrap_or_default()
        }
        ClassItemField::Incantation(slot) => {
            class.incantations.get(slot).cloned().unwrap_or_default()
        }
        ClassItemField::Ring(slot) => class.rings.get(slot).cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

fn sas2_item_value(class: &Sas2ClassDef, field: ClassItemField) -> String {
    match field {
        ClassItemField::Helm => class.helm.clone(),
        ClassItemField::Armor => class.armor.clone(),
        ClassItemField::Gloves => class.gloves.clone(),
        ClassItemField::Boots => class.boots.clone(),
        ClassItemField::Weapon => class.weapon.clone(),
        ClassItemField::Ranged => class.ranged.clone(),
        ClassItemField::Ammunition => class.ammunition.clone(),
        ClassItemField::Ring1 => class.ring1.clone(),
        ClassItemField::Ring2 => class.ring2.clone(),
        ClassItemField::Amulet => class.amulet.clone(),
        ClassItemField::Dagger => class.dagger.clone(),
        ClassItemField::Consumable(slot) => {
            class.consumables.get(slot).cloned().unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn set_slot_text(slot: &mut String, name: Option<&str>, keep_count: bool) {
    *slot = match name {
        Some(name) if keep_count => item_picker::replace_item_preserving_count(slot, name),
        Some(name) => name.to_string(),
        None => String::new(),
    };
}

fn apply_sas1_item_pick(class: &mut CharacterClassDef, field: ClassItemField, name: Option<&str>) {
    match field {
        ClassItemField::Helm => set_slot_text(&mut class.helm, name, false),
        ClassItemField::Armor => set_slot_text(&mut class.armor, name, false),
        ClassItemField::Gloves => set_slot_text(&mut class.gloves, name, false),
        ClassItemField::Boots => set_slot_text(&mut class.boots, name, false),
        ClassItemField::Loadout(row, col) => {
            if let Some(slot) = class.loadout.get_mut(row).and_then(|row| row.get_mut(col)) {
                set_slot_text(slot, name, false);
            }
        }
        ClassItemField::Consumable(slot) => {
            if let Some(value) = class.consumables.get_mut(slot) {
                set_slot_text(value, name, true);
            }
        }
        ClassItemField::Incantation(slot) => {
            if let Some(value) = class.incantations.get_mut(slot) {
                set_slot_text(value, name, false);
            }
        }
        ClassItemField::Ring(slot) => {
            if let Some(value) = class.rings.get_mut(slot) {
                set_slot_text(value, name, false);
            }
        }
        _ => {}
    }
}

fn apply_sas2_item_pick(class: &mut Sas2ClassDef, field: ClassItemField, name: Option<&str>) {
    match field {
        ClassItemField::Helm => set_slot_text(&mut class.helm, name, false),
        ClassItemField::Armor => set_slot_text(&mut class.armor, name, false),
        ClassItemField::Gloves => set_slot_text(&mut class.gloves, name, false),
        ClassItemField::Boots => set_slot_text(&mut class.boots, name, false),
        ClassItemField::Weapon => set_slot_text(&mut class.weapon, name, false),
        ClassItemField::Ranged => set_slot_text(&mut class.ranged, name, false),
        ClassItemField::Ammunition => set_slot_text(&mut class.ammunition, name, false),
        ClassItemField::Ring1 => set_slot_text(&mut class.ring1, name, false),
        ClassItemField::Ring2 => set_slot_text(&mut class.ring2, name, false),
        ClassItemField::Amulet => set_slot_text(&mut class.amulet, name, false),
        ClassItemField::Dagger => set_slot_text(&mut class.dagger, name, false),
        ClassItemField::Consumable(slot) => {
            if let Some(value) = class.consumables.get_mut(slot) {
                set_slot_text(value, name, true);
            }
        }
        _ => {}
    }
}

fn sas1_skill_label(
    catalog: Option<&sas_parser::sas1::skilltree::SkillTreeCatalog>,
    id: i32,
    language: usize,
) -> String {
    if id < 0 {
        return "empty".to_string();
    }
    match catalog.and_then(|catalog| catalog.nodes.get(id as usize)) {
        Some(node) => {
            let title = node
                .titles
                .get(language)
                .filter(|title| !title.is_empty())
                .or_else(|| node.titles.first().filter(|title| !title.is_empty()))
                .cloned()
                .unwrap_or_else(|| node.name.clone());
            format!("{} ({})", title, id)
        }
        None => format!("missing node {}", id),
    }
}

fn sas2_skill_label(
    catalog: Option<&sas_parser::skilltree::SkillTreeCatalog>,
    id: i32,
    language: usize,
) -> String {
    if id < 0 {
        return "empty".to_string();
    }
    match catalog.and_then(|catalog| catalog.nodes.get(id as usize)) {
        Some(node) => {
            let title = node
                .titles
                .get(language)
                .filter(|title| !title.is_empty())
                .or_else(|| node.titles.first().filter(|title| !title.is_empty()))
                .cloned()
                .unwrap_or_else(|| node.name.clone());
            format!("{} ({})", title, id)
        }
        None => format!("missing node {}", id),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClassAction {
    New,
    Clone,
    Remove,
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
    field_for: impl Fn(usize) -> ClassItemField,
    pick_item: &mut Option<ClassItemField>,
) {
    ui.label(egui::RichText::new(title).strong())
        .on_hover_text(help);
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([12.0, 4.0])
        .striped(true)
        .show(ui, |ui| {
            for (index, slot) in slots.iter_mut().enumerate() {
                let changed = vanilla.get(index).is_none_or(|value| value != slot);
                changed_label(ui, &format!("Slot {}:", index + 1), changed);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(slot).desired_width(260.0));
                    if ui
                        .small_button("Pick")
                        .on_hover_text("Pick an item from the catalog")
                        .clicked()
                    {
                        *pick_item = Some(field_for(index));
                    }
                });
                ui.end_row();
            }
        });
}

fn language_selector(ui: &mut Ui, ui_state: &mut CharclassesUi, game: Game, title_count: usize) {
    let language = ui_state.language.min(title_count - 1);
    ui.horizontal(|ui| {
        ui.label("Title language:");
        egui::ComboBox::from_id_salt("charclass_language")
            .selected_text(format!(
                "{} {}",
                language_short(game, language),
                language_name(game, language)
            ))
            .show_ui(ui, |ui| {
                for index in 0..title_count {
                    ui.selectable_value(
                        &mut ui_state.language,
                        index,
                        format!(
                            "{} {}",
                            language_short(game, index),
                            language_name(game, index)
                        ),
                    );
                }
            });
    });
}

fn unique_custom_key<'a>(
    vanilla_keys: &[&str],
    custom_keys: impl Iterator<Item = &'a str>,
) -> String {
    let mut used: HashSet<String> = vanilla_keys
        .iter()
        .map(|key| key.to_ascii_lowercase())
        .collect();
    for key in custom_keys {
        used.insert(key.to_ascii_lowercase());
    }
    let mut suffix = 1;
    loop {
        let candidate = format!("custom_{suffix}");
        if !used.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn class_title(titles: &[String], fallback: &str) -> String {
    titles
        .first()
        .filter(|title| !title.is_empty())
        .cloned()
        .unwrap_or_else(|| fallback.to_string())
}

fn selected_u8(value: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        value.min(len - 1)
    }
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    match app.active_game.unwrap_or(Game::Sas2) {
        Game::Sas1 => show_sas1(app, ui),
        Game::Sas2 => show_sas2(app, ui),
    }
}

/// One row in the left class list.
struct ClassEntry {
    title: String,
    key: String,
    custom: bool,
    modified: bool,
}

fn show_sas1(app: &mut ResalinatedApp, ui: &mut Ui) {
    let entries: Vec<ClassEntry> = {
        let classes = s1_effective_classes(&app.charclasses);
        classes
            .iter()
            .enumerate()
            .map(|(index, class)| {
                let custom = index >= CHARCLASS_KEYS.len();
                let key = if custom {
                    app.charclasses
                        .custom_classes
                        .get(index - CHARCLASS_KEYS.len())
                        .map(|entry| entry.key.clone())
                        .unwrap_or_default()
                } else {
                    CHARCLASS_KEYS[index].to_string()
                };
                let fallback = if custom {
                    "Custom"
                } else {
                    CHARCLASS_KEYS[index]
                };
                ClassEntry {
                    title: class_title(&class.titles, fallback),
                    key,
                    custom,
                    modified: !custom && class != &s1_default_class(index),
                }
            })
            .collect()
    };
    let mut selected = selected_u8(app.charclasses_ui.selected, entries.len());
    let mut action: Option<ClassAction> = None;

    egui::Panel::left("charclasses_list_panel")
        .resizable(true)
        .default_size(240.0)
        .show(ui, |ui| {
            ui.heading("Character Classes");
            ui.label(
                egui::RichText::new(
                    "8 vanilla classes plus custom classes appended after them.\nOnly changed vanilla classes and custom classes are stored in the preset.",
                )
                .small()
                .weak(),
            );
            ui.separator();
            for (index, entry) in entries.iter().enumerate() {
                let suffix = if entry.custom {
                    " [custom]"
                } else if entry.modified {
                    " *"
                } else {
                    ""
                };
                let label = format!("{}{}", entry.title, suffix);
                let hover = if entry.custom {
                    format!("Custom class key: {}", entry.key)
                } else {
                    format!("Internal key: {}", entry.key)
                };
                if ui
                    .selectable_label(selected == index, label)
                    .on_hover_text(hover)
                    .clicked()
                {
                    selected = index;
                }
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("New Class")
                    .on_hover_text("Add a new blank class after the vanilla classes")
                    .clicked()
                {
                    action = Some(ClassAction::New);
                }
                if ui
                    .button("Clone")
                    .on_hover_text("Add a custom copy of the selected class")
                    .clicked()
                {
                    action = Some(ClassAction::Clone);
                }
                if ui
                    .add_enabled(
                        entries.get(selected).is_some_and(|entry| entry.custom),
                        egui::Button::new("Remove"),
                    )
                    .on_hover_text("Remove the selected custom class")
                    .clicked()
                {
                    action = Some(ClassAction::Remove);
                }
            });
            ui.label(
                egui::RichText::new(
                    "Starting skills: the save stores only 2 class skill unlocks per character.",
                )
                .small()
                .weak(),
            );
            if let Some(status) = &app.charclasses_ui.status {
                ui.colored_label(Color32::LIGHT_GREEN, status);
            }
        });

    match action {
        Some(ClassAction::New) => {
            let key = unique_custom_key(
                &CHARCLASS_KEYS,
                app.charclasses.custom_classes.iter().map(|entry| entry.key.as_str()),
            );
            let class = s1_blank_custom_class();
            app.charclasses.custom_classes.push(NamedCharacterClassDef {
                key: key.clone(),
                class,
            });
            selected = CHARCLASS_KEYS.len() + app.charclasses.custom_classes.len() - 1;
            app.charclasses_ui.status = Some(format!("Added custom class {key}"));
        }
        Some(ClassAction::Clone) => {
            if selected < entries.len() {
                let mut class = if selected < CHARCLASS_KEYS.len() {
                    s1_effective_class(&app.charclasses, selected)
                } else {
                    app.charclasses
                        .custom_classes
                        .get(selected - CHARCLASS_KEYS.len())
                        .map(|entry| entry.class.clone().normalized())
                        .unwrap_or_else(s1_blank_custom_class)
                };
                let key = unique_custom_key(
                    &CHARCLASS_KEYS,
                    app.charclasses.custom_classes.iter().map(|entry| entry.key.as_str()),
                );
                let title = class_title(&class.titles, "Class");
                class.titles[0] = format!("{title} Copy");
                app.charclasses.custom_classes.push(NamedCharacterClassDef {
                    key: key.clone(),
                    class,
                });
                selected = CHARCLASS_KEYS.len() + app.charclasses.custom_classes.len() - 1;
                app.charclasses_ui.status = Some(format!("Cloned class to {key}"));
            }
        }
        Some(ClassAction::Remove) => {
            if selected >= CHARCLASS_KEYS.len() {
                let index = selected - CHARCLASS_KEYS.len();
                if index < app.charclasses.custom_classes.len() {
                    let removed = app.charclasses.custom_classes.remove(index);
                    app.charclasses_ui.status = Some(format!("Removed custom class {}", removed.key));
                    selected = selected.saturating_sub(1);
                }
            }
        }
        None => {}
    }
    let total = CHARCLASS_KEYS.len() + app.charclasses.custom_classes.len();
    selected = selected_u8(selected, total);
    app.charclasses_ui.selected = selected;

    let key = if selected < CHARCLASS_KEYS.len() {
        CHARCLASS_KEYS[selected].to_string()
    } else {
        app.charclasses
            .custom_classes
            .get(selected - CHARCLASS_KEYS.len())
            .map(|entry| entry.key.clone())
            .unwrap_or_default()
    };
    let custom = selected >= CHARCLASS_KEYS.len();
    let vanilla = if custom {
        s1_blank_custom_class()
    } else {
        s1_default_class(selected)
    };
    let mut class = if custom {
        app.charclasses
            .custom_classes
            .get(selected - CHARCLASS_KEYS.len())
            .map(|entry| entry.class.clone().normalized())
            .unwrap_or_else(s1_blank_custom_class)
    } else {
        s1_effective_class(&app.charclasses, selected)
    };
    let before = class.clone();
    let mut reset = false;
    let mut remove_custom = false;
    let mut pick_skill: Option<usize> = None;
    let mut pick_item: Option<ClassItemField> = None;

    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                let title = class_title(&class.titles, &key);
                ui.heading(format!("{} ({})", title, key));
                if custom {
                    ui.colored_label(Color32::LIGHT_BLUE, "Custom class");
                } else if class != vanilla {
                    ui.colored_label(CHANGED_COLOR, "Modified from vanilla");
                    if ui
                        .button("Reset to Vanilla")
                        .on_hover_text("Remove this class override and restore the game values")
                        .clicked()
                    {
                        reset = true;
                    }
                }
                if custom && ui.button("Remove Custom Class").clicked() {
                    remove_custom = true;
                }
            });
            if reset {
                class = vanilla.clone();
                app.charclasses_ui.status = Some(format!("Reset {} to vanilla", key));
            }
            if remove_custom {
                if let Some(index) = selected.checked_sub(CHARCLASS_KEYS.len()) {
                    if index < app.charclasses.custom_classes.len() {
                        let removed = app.charclasses.custom_classes.remove(index);
                        app.charclasses_ui.status =
                            Some(format!("Removed custom class {}", removed.key));
                        app.charclasses_ui.selected = selected.saturating_sub(1);
                    }
                }
                return;
            }

            ui.separator();
            language_selector(ui, &mut app.charclasses_ui, Game::Sas1, CHARCLASS_TITLE_COUNT);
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
                .on_hover_text("Empty keeps the game's vanilla localized title for this language.");
            });

            ui.separator();
            ui.label(egui::RichText::new("Armor slots").strong());
            egui::Grid::new("charclass_armor")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    for (label, field, base, target) in [
                        (
                            "Helm:",
                            &mut class.helm,
                            &vanilla.helm,
                            ClassItemField::Helm,
                        ),
                        (
                            "Armor:",
                            &mut class.armor,
                            &vanilla.armor,
                            ClassItemField::Armor,
                        ),
                        (
                            "Gloves:",
                            &mut class.gloves,
                            &vanilla.gloves,
                            ClassItemField::Gloves,
                        ),
                        (
                            "Boots:",
                            &mut class.boots,
                            &vanilla.boots,
                            ClassItemField::Boots,
                        ),
                    ] {
                        changed_label(ui, label, field != base);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(field).desired_width(260.0),
                            );
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick an item from the catalog")
                                .clicked()
                            {
                                pick_item = Some(target);
                            }
                        });
                        ui.end_row();
                    }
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
                        ui.horizontal(|ui| {
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut class.loadout[row][col])
                                    .text_color(if changed {
                                        CHANGED_COLOR
                                    } else {
                                        ui.visuals().text_color()
                                    })
                                    .desired_width(150.0),
                            );
                            if changed {
                                response.on_hover_text("Modified from vanilla");
                            }
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick an item from the catalog")
                                .clicked()
                            {
                                pick_item = Some(ClassItemField::Loadout(row, col));
                            }
                        });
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
                |slot| ClassItemField::Consumable(slot),
                &mut pick_item,
            );
            ui.add_space(8.0);
            slot_array(
                ui,
                "charclass_incantations",
                "Incantations (6 hotbar slots)",
                &mut class.incantations,
                &vanilla.incantations,
                "Prayer or spell names, one per slot.",
                |slot| ClassItemField::Incantation(slot),
                &mut pick_item,
            );
            ui.separator();
            slot_array(
                ui,
                "charclass_rings",
                "Rings (4 slots)",
                &mut class.rings,
                &vanilla.rings,
                "Starting ring item names.",
                |slot| ClassItemField::Ring(slot),
                &mut pick_item,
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
                    let language = app
                        .sas1
                        .skilltree
                        .language
                        .min(crate::skilltree::SKILLTREE_LANGUAGE_NAMES.len() - 1);
                    for slot in 0..CHARCLASS_STARTING_SKILL_SLOTS {
                        changed_label(
                            ui,
                            &format!("Skill {}:", slot + 1),
                            class.starting_skills[slot] != vanilla.starting_skills[slot],
                        );
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut class.starting_skills[slot])
                                    .speed(1)
                                    .range(-1..=499),
                            );
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick a skill node from the drawn skill tree")
                                .clicked()
                            {
                                pick_skill = Some(slot);
                            }
                            let label = sas1_skill_label(
                                app.sas1.skilltree.catalog.as_ref(),
                                class.starting_skills[slot],
                                language,
                            );
                            ui.small(label);
                        });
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
                egui::RichText::new("Starting level is applied to new characters created with this class.")
                    .small()
                    .weak(),
            );
        });
    });

    if remove_custom {
        return;
    }

    if let Some(slot) = pick_skill {
        app.sas1.ensure_skilltree_textures(ui.ctx());
        let current = class.starting_skills.get(slot).copied().unwrap_or(-1);
        let tex = app.sas1.skilltree.interface_tex.clone();
        let size = app.sas1.skilltree.interface_size;
        let language = app.sas1.skilltree.language;
        let ResalinatedApp {
            charclasses_ui,
            sas1,
            ..
        } = &mut *app;
        charclasses_ui.skill_picker.open_sas1(
            sas1.skilltree.catalog.as_ref(),
            tex,
            size,
            language,
            current,
        );
        charclasses_ui.skill_picker_slot = Some(slot);
    }
    if let Some(target) = pick_item {
        let entries = app
            .sas1
            .loot
            .as_ref()
            .map(item_picker::entries_from_sas1)
            .unwrap_or_default();
        let current = sas1_item_value(&class, target);
        let ResalinatedApp {
            charclasses_ui, ..
        } = &mut *app;
        charclasses_ui.item_picker.open(entries, Some(&current), true);
        charclasses_ui.item_picker_target = Some(target);
    }
    if app.charclasses_ui.skill_picker.open {
        if let Some(outcome) = app.charclasses_ui.skill_picker.show(ui.ctx()) {
            if let Some(slot) = app.charclasses_ui.skill_picker_slot.take() {
                if slot >= class.starting_skills.len() {
                    class.starting_skills.resize(slot + 1, -1);
                }
                class.starting_skills[slot] = match outcome {
                    SkillPick::Node(index) => index as i32,
                    SkillPick::Clear => -1,
                };
            }
        }
        if !app.charclasses_ui.skill_picker.open {
            app.charclasses_ui.skill_picker_slot = None;
        }
    }
    let item_outcome = {
        let ResalinatedApp {
            charclasses_ui,
            sas1,
            config,
            ..
        } = &mut *app;
        charclasses_ui.item_picker.show(
            ui.ctx(),
            sas1.item_atlas.as_ref(),
            Some(&sas1.image_editor),
            config.item_icon_size,
        )
    };
    if let Some(outcome) = item_outcome {
        if let Some(target) = app.charclasses_ui.item_picker_target.take() {
            match outcome {
                item_picker::ItemPick::Name(name) => {
                    apply_sas1_item_pick(&mut class, target, Some(&name));
                }
                item_picker::ItemPick::Clear => apply_sas1_item_pick(&mut class, target, None),
            }
        }
    }
    if !app.charclasses_ui.item_picker.open {
        app.charclasses_ui.item_picker_target = None;
    }

    if class != before {
        app.charclasses_ui.status = None;
    }
    if custom {
        if let Some(entry) = app
            .charclasses
            .custom_classes
            .get_mut(selected - CHARCLASS_KEYS.len())
        {
            entry.class = class.normalized();
        }
    } else if class == vanilla {
        app.charclasses.classes.remove(&key);
    } else {
        app.charclasses
            .classes
            .insert(key.clone(), class.normalized());
    }
}

fn show_sas2(app: &mut ResalinatedApp, ui: &mut Ui) {
    let entries: Vec<ClassEntry> = {
        let classes = s2_effective_classes(&app.charclasses_sas2);
        classes
            .iter()
            .enumerate()
            .map(|(index, class)| {
                let custom = index >= SAS2_CHARCLASS_KEYS.len();
                let key = if custom {
                    app.charclasses_sas2
                        .custom_classes
                        .get(index - SAS2_CHARCLASS_KEYS.len())
                        .map(|entry| entry.key.clone())
                        .unwrap_or_default()
                } else {
                    SAS2_CHARCLASS_KEYS[index].to_string()
                };
                let fallback = if custom {
                    "Custom"
                } else {
                    SAS2_CHARCLASS_KEYS[index]
                };
                ClassEntry {
                    title: class_title(&class.titles, fallback),
                    key,
                    custom,
                    modified: !custom && class != &s2_default_class(index),
                }
            })
            .collect()
    };
    let mut selected = selected_u8(app.charclasses_ui.selected, entries.len());
    let mut action: Option<ClassAction> = None;

    egui::Panel::left("charclasses_list_panel")
        .resizable(true)
        .default_size(240.0)
        .show(ui, |ui| {
            ui.heading("Character Classes (Salt and Sacrifice)");
            ui.label(
                egui::RichText::new(
                    "8 vanilla classes plus custom classes appended after them.\nOnly changed vanilla classes and custom classes are stored in the preset.",
                )
                .small()
                .weak(),
            );
            ui.separator();
            for (index, entry) in entries.iter().enumerate() {
                let suffix = if entry.custom {
                    " [custom]"
                } else if entry.modified {
                    " *"
                } else {
                    ""
                };
                let label = format!("{}{}", entry.title, suffix);
                let hover = if entry.custom {
                    format!("Custom class key: {}", entry.key)
                } else {
                    format!("Internal key: {}", entry.key)
                };
                if ui
                    .selectable_label(selected == index, label)
                    .on_hover_text(hover)
                    .clicked()
                {
                    selected = index;
                }
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("New Class")
                    .on_hover_text("Add a new blank class after the vanilla classes")
                    .clicked()
                {
                    action = Some(ClassAction::New);
                }
                if ui
                    .button("Clone")
                    .on_hover_text("Add a custom copy of the selected class")
                    .clicked()
                {
                    action = Some(ClassAction::Clone);
                }
                if ui
                    .add_enabled(
                        entries.get(selected).is_some_and(|entry| entry.custom),
                        egui::Button::new("Remove"),
                    )
                    .on_hover_text("Remove the selected custom class")
                    .clicked()
                {
                    action = Some(ClassAction::Remove);
                }
            });
            ui.label(
                egui::RichText::new(
                    "Class skill unlocks: the save stores 3 class unlock slots per character.",
                )
                .small()
                .weak(),
            );
            if let Some(status) = &app.charclasses_ui.status {
                ui.colored_label(Color32::LIGHT_GREEN, status);
            }
        });

    match action {
        Some(ClassAction::New) => {
            let key = unique_custom_key(
                &SAS2_CHARCLASS_KEYS,
                app.charclasses_sas2
                    .custom_classes
                    .iter()
                    .map(|entry| entry.key.as_str()),
            );
            let class = s2_blank_custom_class();
            app.charclasses_sas2
                .custom_classes
                .push(NamedSas2ClassDef {
                    key: key.clone(),
                    class,
                });
            selected = SAS2_CHARCLASS_KEYS.len() + app.charclasses_sas2.custom_classes.len() - 1;
            app.charclasses_ui.status = Some(format!("Added custom class {key}"));
        }
        Some(ClassAction::Clone) => {
            if selected < entries.len() {
                let mut class = if selected < SAS2_CHARCLASS_KEYS.len() {
                    s2_effective_class(&app.charclasses_sas2, selected)
                } else {
                    app.charclasses_sas2
                        .custom_classes
                        .get(selected - SAS2_CHARCLASS_KEYS.len())
                        .map(|entry| entry.class.clone().normalized())
                        .unwrap_or_else(s2_blank_custom_class)
                };
                let key = unique_custom_key(
                    &SAS2_CHARCLASS_KEYS,
                    app.charclasses_sas2
                        .custom_classes
                        .iter()
                        .map(|entry| entry.key.as_str()),
                );
                let title = class_title(&class.titles, "Class");
                class.titles[0] = format!("{title} Copy");
                app.charclasses_sas2
                    .custom_classes
                    .push(NamedSas2ClassDef {
                        key: key.clone(),
                        class,
                    });
                selected =
                    SAS2_CHARCLASS_KEYS.len() + app.charclasses_sas2.custom_classes.len() - 1;
                app.charclasses_ui.status = Some(format!("Cloned class to {key}"));
            }
        }
        Some(ClassAction::Remove) => {
            if selected >= SAS2_CHARCLASS_KEYS.len() {
                let index = selected - SAS2_CHARCLASS_KEYS.len();
                if index < app.charclasses_sas2.custom_classes.len() {
                    let removed = app.charclasses_sas2.custom_classes.remove(index);
                    app.charclasses_ui.status =
                        Some(format!("Removed custom class {}", removed.key));
                    selected = selected.saturating_sub(1);
                }
            }
        }
        None => {}
    }
    let total = SAS2_CHARCLASS_KEYS.len() + app.charclasses_sas2.custom_classes.len();
    selected = selected_u8(selected, total);
    app.charclasses_ui.selected = selected;

    let key = if selected < SAS2_CHARCLASS_KEYS.len() {
        SAS2_CHARCLASS_KEYS[selected].to_string()
    } else {
        app.charclasses_sas2
            .custom_classes
            .get(selected - SAS2_CHARCLASS_KEYS.len())
            .map(|entry| entry.key.clone())
            .unwrap_or_default()
    };
    let custom = selected >= SAS2_CHARCLASS_KEYS.len();
    let vanilla = if custom {
        s2_blank_custom_class()
    } else {
        s2_default_class(selected)
    };
    let mut class = if custom {
        app.charclasses_sas2
            .custom_classes
            .get(selected - SAS2_CHARCLASS_KEYS.len())
            .map(|entry| entry.class.clone().normalized())
            .unwrap_or_else(s2_blank_custom_class)
    } else {
        s2_effective_class(&app.charclasses_sas2, selected)
    };
    let before = class.clone();
    let mut reset = false;
    let mut remove_custom = false;
    let mut pick_skill: Option<usize> = None;
    let mut pick_item: Option<ClassItemField> = None;

    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                let title = class_title(&class.titles, &key);
                ui.heading(format!("{} ({})", title, key));
                if custom {
                    ui.colored_label(Color32::LIGHT_BLUE, "Custom class");
                } else if class != vanilla {
                    ui.colored_label(CHANGED_COLOR, "Modified from vanilla");
                    if ui
                        .button("Reset to Vanilla")
                        .on_hover_text("Remove this class override and restore the game values")
                        .clicked()
                    {
                        reset = true;
                    }
                }
                if custom && ui.button("Remove Custom Class").clicked() {
                    remove_custom = true;
                }
            });
            if reset {
                class = vanilla.clone();
                app.charclasses_ui.status = Some(format!("Reset {} to vanilla", key));
            }
            if remove_custom {
                if let Some(index) = selected.checked_sub(SAS2_CHARCLASS_KEYS.len()) {
                    if index < app.charclasses_sas2.custom_classes.len() {
                        let removed = app.charclasses_sas2.custom_classes.remove(index);
                        app.charclasses_ui.status =
                            Some(format!("Removed custom class {}", removed.key));
                        app.charclasses_ui.selected = selected.saturating_sub(1);
                    }
                }
                return;
            }

            ui.separator();
            language_selector(ui, &mut app.charclasses_ui, Game::Sas2, SAS2_CHARCLASS_TITLE_COUNT);
            let language = app.charclasses_ui.language.min(SAS2_CHARCLASS_TITLE_COUNT - 1);
            ui.horizontal(|ui| {
                changed_label(
                    ui,
                    &format!("Title ({}):", language_short(Game::Sas2, language)),
                    class.titles[language] != vanilla.titles[language],
                );
                ui.add(
                    egui::TextEdit::singleline(&mut class.titles[language])
                        .desired_width(320.0),
                )
                .on_hover_text("Empty keeps the game's vanilla localized title for this language.");
            });

            ui.separator();
            ui.label(egui::RichText::new("Starting gear").strong())
                .on_hover_text("Item names. Empty removes the slot; unknown names resolve to no item.");
            egui::Grid::new("charclass_s2_gear")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    let mut gear_row =
                        |ui: &mut Ui, label: &str, field: &mut String, base: &str, target| {
                            changed_label(ui, label, field != base);
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(field).desired_width(260.0));
                                if ui
                                    .small_button("Pick")
                                    .on_hover_text("Pick an item from the catalog")
                                    .clicked()
                                {
                                    pick_item = Some(target);
                                }
                            });
                            ui.end_row();
                        };
                    gear_row(ui, "Helm:", &mut class.helm, &vanilla.helm, ClassItemField::Helm);
                    gear_row(ui, "Armor:", &mut class.armor, &vanilla.armor, ClassItemField::Armor);
                    gear_row(
                        ui,
                        "Gloves:",
                        &mut class.gloves,
                        &vanilla.gloves,
                        ClassItemField::Gloves,
                    );
                    gear_row(ui, "Boots:", &mut class.boots, &vanilla.boots, ClassItemField::Boots);
                    gear_row(
                        ui,
                        "Weapon:",
                        &mut class.weapon,
                        &vanilla.weapon,
                        ClassItemField::Weapon,
                    );
                    gear_row(
                        ui,
                        "Ranged:",
                        &mut class.ranged,
                        &vanilla.ranged,
                        ClassItemField::Ranged,
                    );
                    gear_row(
                        ui,
                        "Ammunition:",
                        &mut class.ammunition,
                        &vanilla.ammunition,
                        ClassItemField::Ammunition,
                    );
                    gear_row(
                        ui,
                        "Ring 1:",
                        &mut class.ring1,
                        &vanilla.ring1,
                        ClassItemField::Ring1,
                    );
                    gear_row(
                        ui,
                        "Ring 2:",
                        &mut class.ring2,
                        &vanilla.ring2,
                        ClassItemField::Ring2,
                    );
                    gear_row(
                        ui,
                        "Amulet:",
                        &mut class.amulet,
                        &vanilla.amulet,
                        ClassItemField::Amulet,
                    );
                    gear_row(
                        ui,
                        "Dagger:",
                        &mut class.dagger,
                        &vanilla.dagger,
                        ClassItemField::Dagger,
                    );
                });

            ui.separator();
            slot_array(
                ui,
                "charclass_s2_consumables",
                "Consumables (5 hotbar slots)",
                &mut class.consumables,
                &vanilla.consumables,
                "Item names, optionally with a count such as focus_potion/5.",
                |slot| ClassItemField::Consumable(slot),
                &mut pick_item,
            );

            ui.separator();
            ui.label(egui::RichText::new("Starting stats").strong());
            let stat_names = [
                "Strength",
                "Dexterity",
                "Vitality",
                "Will",
                "Endurance",
                "Arcana",
                "Conviction",
                "Resolve",
                "Luck",
            ];
            egui::Grid::new("charclass_s2_stats")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    for index in 0..SAS2_STAT_COUNT {
                        changed_label(
                            ui,
                            &format!("{}:", stat_names[index]),
                            class.stats[index] != vanilla.stats[index],
                        );
                        ui.add(
                            egui::DragValue::new(&mut class.stats[index])
                                .speed(1)
                                .range(0..=999),
                        );
                        ui.end_row();
                    }
                });

            ui.separator();
            ui.label(egui::RichText::new("Starting skills").strong());
            ui.label(
                egui::RichText::new(
                    "The save stores three class skill unlocks. Use -1 for an empty slot.",
                )
                .small()
                .weak(),
            );
            egui::Grid::new("charclass_s2_starting_skills")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    let language = app
                        .skilltree_sas2
                        .language
                        .min(crate::skilltree::SKILLTREE_LANGUAGE_NAMES.len() - 1);
                    for slot in 0..SAS2_STARTING_SKILL_SLOTS {
                        changed_label(
                            ui,
                            &format!("Skill {}:", slot + 1),
                            class.starting_skills[slot] != vanilla.starting_skills[slot],
                        );
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut class.starting_skills[slot])
                                    .speed(1)
                                    .range(-1..=499),
                            );
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick a skill node from the drawn skill tree")
                                .clicked()
                            {
                                pick_skill = Some(slot);
                            }
                            let label = sas2_skill_label(
                                app.skilltree_sas2.catalog.as_ref(),
                                class.starting_skills[slot],
                                language,
                            );
                            ui.small(label);
                        });
                        ui.end_row();
                    }
                });
            if let Some(catalog) = app.skilltree_sas2.catalog.as_ref() {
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

        });
    });

    if remove_custom {
        return;
    }

    if let Some(slot) = pick_skill {
        if let Some(root) = app.skilltree_sas2.root.clone() {
            app.skilltree_sas2.ensure_textures(ui.ctx(), &root);
        }
        let current = class.starting_skills.get(slot).copied().unwrap_or(-1);
        let tex = app.skilltree_sas2.interface_tex.clone();
        let size = app.skilltree_sas2.interface_size;
        let language = app.skilltree_sas2.language;
        let ResalinatedApp {
            charclasses_ui,
            skilltree_sas2,
            ..
        } = &mut *app;
        charclasses_ui.skill_picker.open_sas2(
            skilltree_sas2.catalog.as_ref(),
            tex,
            size,
            language,
            current,
        );
        charclasses_ui.skill_picker_slot = Some(slot);
    }
    if let Some(target) = pick_item {
        let entries = app
            .working_catalog
            .as_ref()
            .map(item_picker::entries_from_sas2)
            .unwrap_or_default();
        let current = sas2_item_value(&class, target);
        let ResalinatedApp {
            charclasses_ui, ..
        } = &mut *app;
        charclasses_ui.item_picker.open(entries, Some(&current), true);
        charclasses_ui.item_picker_target = Some(target);
    }
    if app.charclasses_ui.skill_picker.open {
        if let Some(outcome) = app.charclasses_ui.skill_picker.show(ui.ctx()) {
            if let Some(slot) = app.charclasses_ui.skill_picker_slot.take() {
                if slot >= class.starting_skills.len() {
                    class.starting_skills.resize(slot + 1, -1);
                }
                class.starting_skills[slot] = match outcome {
                    SkillPick::Node(index) => index as i32,
                    SkillPick::Clear => -1,
                };
            }
        }
        if !app.charclasses_ui.skill_picker.open {
            app.charclasses_ui.skill_picker_slot = None;
        }
    }
    let item_outcome = {
        let ResalinatedApp {
            charclasses_ui,
            item_atlas,
            image_editor,
            config,
            ..
        } = &mut *app;
        charclasses_ui.item_picker.show(
            ui.ctx(),
            item_atlas.as_ref(),
            Some(image_editor),
            config.item_icon_size,
        )
    };
    if let Some(outcome) = item_outcome {
        if let Some(target) = app.charclasses_ui.item_picker_target.take() {
            match outcome {
                item_picker::ItemPick::Name(name) => {
                    apply_sas2_item_pick(&mut class, target, Some(&name));
                }
                item_picker::ItemPick::Clear => apply_sas2_item_pick(&mut class, target, None),
            }
        }
    }
    if !app.charclasses_ui.item_picker.open {
        app.charclasses_ui.item_picker_target = None;
    }

    if class != before {
        app.charclasses_ui.status = None;
    }
    if custom {
        if let Some(entry) = app
            .charclasses_sas2
            .custom_classes
            .get_mut(selected - SAS2_CHARCLASS_KEYS.len())
        {
            entry.class = class.normalized();
        }
    } else if class == vanilla {
        app.charclasses_sas2.classes.remove(&key);
    } else {
        app.charclasses_sas2
            .classes
            .insert(key.clone(), class.normalized());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sas1_item_pick_updates_gear_loadout_and_consumable_count() {
        let mut class = CharacterClassDef {
            loadout: vec![vec![String::new(); 3]; 2],
            consumables: vec!["waterpot/5".into(), String::new(), String::new(), String::new(), String::new(), String::new()],
            incantations: vec![String::new(); 6],
            rings: vec![String::new(); 4],
            ..Default::default()
        };
        apply_sas1_item_pick(&mut class, ClassItemField::Helm, Some("knight_helm"));
        assert_eq!(class.helm, "knight_helm");
        assert_eq!(sas1_item_value(&class, ClassItemField::Helm), "knight_helm");
        apply_sas1_item_pick(&mut class, ClassItemField::Loadout(0, 1), Some("shield_buckler"));
        assert_eq!(class.loadout[0][1], "shield_buckler");
        assert_eq!(
            sas1_item_value(&class, ClassItemField::Loadout(0, 1)),
            "shield_buckler"
        );
        assert_eq!(
            sas1_item_value(&class, ClassItemField::Consumable(0)),
            "waterpot/5"
        );
        apply_sas1_item_pick(&mut class, ClassItemField::Consumable(0), Some("focus_potion"));
        assert_eq!(class.consumables[0], "focus_potion/5");
        apply_sas1_item_pick(&mut class, ClassItemField::Consumable(0), None);
        assert_eq!(class.consumables[0], "");
        apply_sas1_item_pick(&mut class, ClassItemField::Incantation(2), Some("fireball"));
        assert_eq!(class.incantations[2], "fireball");
        apply_sas1_item_pick(&mut class, ClassItemField::Ring(3), Some("ring_strength"));
        assert_eq!(class.rings[3], "ring_strength");
    }

    #[test]
    fn sas2_item_pick_updates_gear_and_consumable_count() {
        let mut class = Sas2ClassDef {
            consumables: vec!["potion/2".into(), String::new(), String::new(), String::new(), String::new()],
            ..Default::default()
        };
        apply_sas2_item_pick(&mut class, ClassItemField::Weapon, Some("dagger_base"));
        assert_eq!(class.weapon, "dagger_base");
        assert_eq!(sas2_item_value(&class, ClassItemField::Weapon), "dagger_base");
        apply_sas2_item_pick(&mut class, ClassItemField::Ring1, Some("ring_strength"));
        assert_eq!(class.ring1, "ring_strength");
        apply_sas2_item_pick(&mut class, ClassItemField::Dagger, Some("dagger_side"));
        assert_eq!(class.dagger, "dagger_side");
        apply_sas2_item_pick(&mut class, ClassItemField::Consumable(0), Some("focus_potion"));
        assert_eq!(class.consumables[0], "focus_potion/2");
        apply_sas2_item_pick(&mut class, ClassItemField::Consumable(0), None);
        assert_eq!(class.consumables[0], "");
    }
}
