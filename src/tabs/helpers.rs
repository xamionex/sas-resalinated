//! Scaling & Upgrades tab: Letter Scaling thresholds and named Loot Upgrades groups.

use crate::app::ResalinatedApp;
use crate::sidecars::letter_rows;
use crate::tabs::item_picker::{self, ItemPick, ItemPickerState};
use eframe::egui;
use egui::Ui;
use sas_parser::sidecars::{LootUpgradeGroup, LootUpgradeMaterial};

#[derive(Clone, Debug, Default)]
pub struct HelpersUi {
    pub consumables: crate::tabs::consumable_scripts::ConsumableScriptsUi,
    pub selected_group: Option<String>,
    pub new_group: String,
    picker: ItemPickerState,
    picker_target: Option<PickTarget>,
}

/// The Loot Upgrades field the open item picker writes to.
#[derive(Clone, Debug)]
enum PickTarget {
    Material { group: String, level: usize },
    Item { group: String, index: usize },
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(game) = app.active_game else {
        crate::tabs::utils::not_loaded(ui, "Set a game folder to use the helpers.");
        return;
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        show_letter_scaling(app, ui, game);
        ui.separator();
        match game {
            sas_parser::Game::Sas1 => show_loot_upgrades(app, ui),
            sas_parser::Game::Sas2 => {
                crate::tabs::upgrade_materials::show(app, ui);
                ui.separator();
                crate::tabs::consumable_scripts::show(app, ui);
            }
        }
    });
}

fn show_letter_scaling(app: &mut ResalinatedApp, ui: &mut Ui, game: sas_parser::Game) {
    ui.heading("Letter Scaling");
    ui.label(
        "Thresholds used for the stat scaling letter in item tooltips.\nA scaling value at or above a threshold shows that letter.",
    );
    ui.label(
        "Rows equal to the vanilla threshold are not stored, so an empty rules/letterscaling.json keeps the game's original letters.",
    );
    ui.separator();
    egui::Grid::new("letter_scaling")
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Letter");
            ui.label("Threshold");
            ui.label("Vanilla");
            ui.label("");
            ui.end_row();
            for (label, key, vanilla) in letter_rows(game) {
                let stored = app.letter_scaling.entries.get(key).copied();
                let mut value = stored.unwrap_or(vanilla);
                let modified = stored.is_some();
                if modified {
                    ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
                } else {
                    ui.label(label);
                }
                let response = ui.add(
                    egui::DragValue::new(&mut value)
                        .speed(0.01)
                        .range(0.0..=99.0)
                        .max_decimals(4),
                );
                if response.changed() {
                    if !value.is_finite() || value <= 0.0 || (value - vanilla).abs() < 0.00005 {
                        app.letter_scaling.entries.remove(key);
                    } else {
                        app.letter_scaling.entries.insert(key.to_string(), value);
                    }
                }
                ui.label(format!("{vanilla:.4}"));
                if ui
                    .add_enabled(modified, egui::Button::new("Reset"))
                    .clicked()
                {
                    app.letter_scaling.entries.remove(key);
                }
                ui.end_row();
            }
        });
    if !app.letter_scaling.entries.is_empty() && ui.button("Reset all letters").clicked() {
        app.letter_scaling.entries.clear();
    }
}

fn show_loot_upgrades(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Loot Upgrades");
    ui.label(
        "Named upgrade groups with an arbitrary number of levels.\nLeave Items empty to apply a group to every upgradeable item in its material family, or list item names to target only those items.",
    );
    ui.label(
        "Explicit per-item rules in Shop -> All Upgrades take precedence.\nGroups are saved to rules/lootupgrades.json and applied by SaS1Resalter.",
    );
    ui.separator();

    let first_material = app
        .sas1
        .loot
        .as_ref()
        .and_then(|loot| loot.categories.get(7))
        .and_then(|category| category.items.first())
        .map(|def| def.name.clone())
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("New group:");
        ui.add(egui::TextEdit::singleline(&mut app.helpers_ui.new_group).desired_width(180.0));
        if ui.button("Add group").clicked() {
            let name = app.helpers_ui.new_group.trim().to_string();
            if !name.is_empty() && !app.loot_upgrades.groups.contains_key(&name) {
                app.loot_upgrades.groups.insert(
                    name.clone(),
                    LootUpgradeGroup {
                        materials: vec![LootUpgradeMaterial {
                            name: first_material.clone(),
                            req_count: 1,
                            salt_cost: 0,
                        }],
                        items: Vec::new(),
                    },
                );
                app.helpers_ui.selected_group = Some(name);
                app.helpers_ui.new_group.clear();
            }
        }
    });

    let keys: Vec<String> = app.loot_upgrades.groups.keys().cloned().collect();
    if app
        .helpers_ui
        .selected_group
        .as_ref()
        .is_some_and(|selected| !keys.contains(selected))
    {
        app.helpers_ui.selected_group = None;
    }
    if app.helpers_ui.selected_group.is_none() && !keys.is_empty() {
        app.helpers_ui.selected_group = Some(keys[0].clone());
    }

    ui.horizontal(|ui| {
        ui.label("Group:");
        let selected_label = app
            .helpers_ui
            .selected_group
            .clone()
            .unwrap_or_else(|| "None".to_string());
        egui::ComboBox::from_id_salt("sas1_loot_upgrade_group")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                for key in &keys {
                    ui.selectable_value(&mut app.helpers_ui.selected_group, Some(key.clone()), key);
                }
            });
        let can_remove = app.helpers_ui.selected_group.is_some();
        if ui
            .add_enabled(can_remove, egui::Button::new("Remove group"))
            .clicked()
            && let Some(key) = app.helpers_ui.selected_group.take()
        {
            app.loot_upgrades.groups.remove(&key);
        }
    });

    let Some(selected) = app.helpers_ui.selected_group.clone() else {
        ui.label("Add a group to edit its levels.");
        return;
    };
    let Some(group) = app.loot_upgrades.groups.get_mut(&selected) else {
        return;
    };

    let mut pick = None;
    let materials: Vec<(String, i32)> = app
        .sas1
        .loot
        .as_ref()
        .and_then(|loot| loot.categories.get(7))
        .map(|category| {
            category
                .items
                .iter()
                .map(|def| (def.name.clone(), def.loot_type))
                .collect()
        })
        .unwrap_or_default();
    let family_label = group
        .materials
        .iter()
        .find_map(|entry| {
            materials
                .iter()
                .find(|(name, _)| *name == entry.name)
                .map(|(_, family)| *family)
        })
        .map(crate::sas1_resalinated::material_type_name)
        .unwrap_or("Unknown family");
    ui.label(format!("Group: {selected} ({family_label})"));
    ui.separator();

    ui.label(egui::RichText::new("Target items (optional)").strong());
    let mut remove_item = None;
    for (index, item) in group.items.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("{}:", index + 1));
            ui.add(egui::TextEdit::singleline(item).desired_width(240.0));
            if ui.button("Pick").clicked() {
                pick = Some(PickTarget::Item {
                    group: selected.clone(),
                    index,
                });
            }
            if ui.button("Remove").clicked() {
                remove_item = Some(index);
            }
        });
    }
    if let Some(index) = remove_item {
        group.items.remove(index);
    }
    if ui.button("Add item").clicked() {
        group.items.push(String::new());
    }
    if group.items.is_empty() {
        ui.label(
            egui::RichText::new(
                "The group applies to all upgradeable items in its material family.",
            )
            .small()
            .weak(),
        );
    }
    ui.separator();

    ui.label(egui::RichText::new("Levels").strong());
    let mut action: Option<(usize, i8)> = None;
    egui::Grid::new("sas1_loot_upgrade_levels")
        .num_columns(5)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Level");
            ui.label("Material");
            ui.label("Count");
            ui.label("Salt");
            ui.label("");
            ui.end_row();
            for index in 0..group.materials.len() {
                let entry = &mut group.materials[index];
                ui.label(index.to_string());
                let missing = !materials.iter().any(|(name, _)| *name == entry.name);
                ui.horizontal(|ui| {
                    let color = if missing {
                        egui::Color32::LIGHT_RED
                    } else {
                        ui.visuals().text_color()
                    };
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut entry.name)
                            .desired_width(200.0)
                            .text_color(color),
                    );
                    if missing {
                        response.on_hover_text("This material name does not exist in category 7.");
                    }
                    if ui.button("Pick").clicked() {
                        pick = Some(PickTarget::Material {
                            group: selected.clone(),
                            level: index,
                        });
                    }
                });
                ui.add(
                    egui::DragValue::new(&mut entry.req_count)
                        .speed(1.0)
                        .range(0..=999),
                );
                ui.add(
                    egui::DragValue::new(&mut entry.salt_cost)
                        .speed(50.0)
                        .range(0..=99_999_999),
                );
                ui.horizontal(|ui| {
                    if ui.add_enabled(index > 0, egui::Button::new("Up")).clicked() {
                        action = Some((index, -1));
                    }
                    if ui
                        .add_enabled(index + 1 < group.materials.len(), egui::Button::new("Down"))
                        .clicked()
                    {
                        action = Some((index, 1));
                    }
                    if ui.button("Remove").clicked() {
                        action = Some((index, 0));
                    }
                });
                ui.end_row();
            }
        });
    if let Some((index, delta)) = action {
        if delta == 0 {
            group.materials.remove(index);
        } else {
            let target = (index as i32 + delta as i32) as usize;
            if target < group.materials.len() {
                group.materials.swap(index, target);
            }
        }
    }
    if ui.button("Add level").clicked() {
        let mut next = group
            .materials
            .last()
            .cloned()
            .unwrap_or_else(|| LootUpgradeMaterial {
                name: first_material.clone(),
                req_count: 1,
                salt_cost: 0,
            });
        next.req_count = 1;
        next.salt_cost = 0;
        group.materials.push(next);
    }
    let missing: Vec<String> = group
        .materials
        .iter()
        .enumerate()
        .filter(|(_, entry)| !materials.iter().any(|(name, _)| *name == entry.name))
        .map(|(index, entry)| {
            format!(
                "Level {index}: '{}' was not found in category 7.",
                entry.name
            )
        })
        .collect();
    for warning in missing {
        ui.colored_label(egui::Color32::YELLOW, warning);
    }
    ui.label(
        egui::RichText::new(
            "The number of levels sets the item's maximum upgrade rank.\nThe loader also accepts rules/lootupgrades.json groups directly.",
        )
        .small()
        .weak(),
    );
    if let Some(target) = pick {
        open_picker(app, target);
    }
    show_picker(app, ui);
}

/// The material family the level being picked has to match, taken from the group's other levels.
fn other_levels_family(
    group: &LootUpgradeGroup,
    level: usize,
    family_of: impl Fn(&str) -> Option<i32>,
) -> Option<i32> {
    group
        .materials
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != level)
        .find_map(|(_, entry)| family_of(&entry.name))
}

fn open_picker(app: &mut ResalinatedApp, target: PickTarget) {
    let Some(loot) = app.sas1.loot.as_ref() else {
        return;
    };
    let (entries, current) = match &target {
        PickTarget::Material { group, level } => {
            let Some(group) = app.loot_upgrades.groups.get(group) else {
                return;
            };
            let family = other_levels_family(group, *level, |name| {
                loot.categories
                    .get(7)?
                    .items
                    .iter()
                    .find(|def| def.name == name)
                    .map(|def| def.loot_type)
            });
            (
                item_picker::entries_from_sas1_where(loot, |category, def| {
                    category == 7 && family.is_none_or(|family| def.loot_type == family)
                }),
                group.materials.get(*level).map(|entry| entry.name.clone()),
            )
        }
        PickTarget::Item { group, index } => (
            item_picker::entries_from_sas1_where(loot, |category, _| category <= 2),
            app.loot_upgrades
                .groups
                .get(group)
                .and_then(|group| group.items.get(*index))
                .cloned(),
        ),
    };
    app.helpers_ui
        .picker
        .open(entries, current.as_deref(), false);
    app.helpers_ui.picker_target = Some(target);
}

fn show_picker(app: &mut ResalinatedApp, ui: &mut Ui) {
    let picked = app.helpers_ui.picker.show(
        ui.ctx(),
        app.sas1.item_atlas.as_ref(),
        Some(&app.sas1.image_editor),
        app.config.item_icon_size,
    );
    let Some(ItemPick::Name(name)) = picked else {
        return;
    };
    let groups = &mut app.loot_upgrades.groups;
    let slot = match app.helpers_ui.picker_target.take() {
        Some(PickTarget::Material { group, level }) => groups
            .get_mut(&group)
            .and_then(|group| group.materials.get_mut(level))
            .map(|entry| &mut entry.name),
        Some(PickTarget::Item { group, index }) => groups
            .get_mut(&group)
            .and_then(|group| group.items.get_mut(index)),
        None => None,
    };
    if let Some(slot) = slot {
        *slot = name;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_has_to_match_the_family_of_the_other_levels() {
        let level = |name: &str| LootUpgradeMaterial {
            name: name.into(),
            req_count: 1,
            salt_cost: 0,
        };
        let family = |name: &str| (name != "unknown").then(|| name.len() as i32);
        let mut group = LootUpgradeGroup {
            materials: vec![level("iron"), level("unknown"), level("steel")],
            items: Vec::new(),
        };
        assert_eq!(other_levels_family(&group, 0, family), Some(5));
        assert_eq!(other_levels_family(&group, 2, family), Some(4));
        group.materials.truncate(1);
        assert_eq!(other_levels_family(&group, 0, family), None);
    }
}
