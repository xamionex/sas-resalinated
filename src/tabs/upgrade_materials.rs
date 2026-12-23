//! SaS2 upgrade material groups, stored in rules/lootupgrades.json.

use crate::app::ResalinatedApp;
use eframe::egui;
use egui::Ui;
use sas_parser::sidecars::{LootUpgradeGroup, LootUpgradeMaterial};

/// The game upgrades from +0 to +10. A longer group raises the limit of its items.
const LEVELS: usize = 10;
const MAX_LEVELS: usize = 99;
const MATERIAL_TYPE: i32 = 4;

fn vanilla_level() -> LootUpgradeMaterial {
    LootUpgradeMaterial {
        name: String::new(),
        req_count: 0,
        salt_cost: 0,
    }
}

fn new_group() -> LootUpgradeGroup {
    LootUpgradeGroup {
        materials: (0..LEVELS).map(|_| vanilla_level()).collect(),
        items: Vec::new(),
    }
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Upgrade Materials");
    ui.label(
        "Material and count per upgrade level.\nA blank material or a count of 0 keeps the game's value.\nGroups that list an item win over groups with no items, which apply to every weapon, armor and ranged item.",
    );
    let (materials, upgradeable) = app
        .working_catalog
        .as_ref()
        .map(|catalog| {
            let names = |filter: fn(i32) -> bool| -> Vec<String> {
                catalog
                    .loot_defs
                    .iter()
                    .filter(|def| filter(def.type_))
                    .map(|def| def.name.clone())
                    .collect()
            };
            (
                names(|kind| kind == MATERIAL_TYPE),
                names(|kind| (0..=2).contains(&kind)),
            )
        })
        .unwrap_or_default();

    ui.horizontal(|ui| {
        ui.label("New group:");
        ui.add(egui::TextEdit::singleline(&mut app.helpers_ui.new_group).desired_width(180.0));
        let name = app.helpers_ui.new_group.trim().to_string();
        let usable = !name.is_empty() && !app.loot_upgrades.groups.contains_key(&name);
        if ui.add_enabled(usable, egui::Button::new("Add group")).clicked() {
            app.loot_upgrades.groups.insert(name.clone(), new_group());
            app.helpers_ui.selected_group = Some(name);
            app.helpers_ui.new_group.clear();
        }
    });

    let keys: Vec<String> = app.loot_upgrades.groups.keys().cloned().collect();
    let selected = app
        .helpers_ui
        .selected_group
        .clone()
        .filter(|name| keys.contains(name))
        .or_else(|| keys.first().cloned());
    app.helpers_ui.selected_group = selected.clone();
    let Some(selected) = selected else {
        ui.label("Add a group to edit its levels.");
        return;
    };
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.label("Group:");
        egui::ComboBox::from_id_salt("sas2_upgrade_group")
            .selected_text(selected.as_str())
            .show_ui(ui, |ui| {
                for key in &keys {
                    ui.selectable_value(&mut app.helpers_ui.selected_group, Some(key.clone()), key);
                }
            });
        remove = ui.button("Remove group").clicked();
    });
    if remove {
        app.loot_upgrades.groups.remove(&selected);
        return;
    }
    let Some(group) = app.loot_upgrades.groups.get_mut(&selected) else {
        return;
    };
    show_items(ui, group, &upgradeable);
    show_levels(ui, group, &materials);
}

/// An item name with a list to pick from. A name the list does not have is shown in red.
pub(crate) fn name_field(ui: &mut Ui, name: &mut String, known: &[String], hint: &str) {
    let color = if name.is_empty() || known.contains(name) {
        ui.visuals().text_color()
    } else {
        egui::Color32::LIGHT_RED
    };
    ui.add(
        egui::TextEdit::singleline(name)
            .hint_text(hint)
            .text_color(color)
            .desired_width(220.0),
    );
    ui.menu_button("Pick", |ui| {
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for candidate in known {
                if ui.button(candidate).clicked() {
                    *name = candidate.clone();
                    ui.close();
                }
            }
        });
    });
}

fn show_items(ui: &mut Ui, group: &mut LootUpgradeGroup, upgradeable: &[String]) {
    ui.label(egui::RichText::new("Items (none = every upgradeable item)").strong());
    let mut remove = None;
    for (index, item) in group.items.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            name_field(ui, item, upgradeable, "item name");
            if ui.button("Remove").clicked() {
                remove = Some(index);
            }
        });
    }
    if let Some(index) = remove {
        group.items.remove(index);
    }
    if ui.button("Add item").clicked() {
        group.items.push(String::new());
    }
}

fn show_levels(ui: &mut Ui, group: &mut LootUpgradeGroup, materials: &[String]) {
    while group.materials.len() < LEVELS {
        group.materials.push(vanilla_level());
    }
    egui::Grid::new("sas2_upgrade_levels")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Upgrade");
            ui.label("Material");
            ui.label("Count");
            ui.end_row();
            for (level, entry) in group.materials.iter_mut().enumerate() {
                ui.label(format!("+{} to +{}", level, level + 1));
                ui.horizontal(|ui| name_field(ui, &mut entry.name, materials, "vanilla"));
                ui.add(egui::DragValue::new(&mut entry.req_count).range(0..=999));
                ui.end_row();
            }
        });
    ui.horizontal(|ui| {
        let count = group.materials.len();
        if ui
            .add_enabled(count < MAX_LEVELS, egui::Button::new("Add level"))
            .on_hover_text("Let the items of this group go above +10.\nA blank level uses the material of +9 to +10.\nWithout the loader the game counts such an item as +10.")
            .clicked()
        {
            group.materials.push(vanilla_level());
        }
        if ui
            .add_enabled(count > LEVELS, egui::Button::new("Remove level"))
            .clicked()
        {
            group.materials.pop();
        }
    });
}
