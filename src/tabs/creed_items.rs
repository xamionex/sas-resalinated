//! Creed Items tab for Salt and Sanctuary. Edits rules/creeditems.json.

use crate::app::ResalinatedApp;
use crate::sidecars::vanilla_creed;
use crate::tabs::item_picker::{self, ItemPick, ItemPickerEntry, ItemPickerState};
use crate::tabs::picker::{ChoiceEntry, ChoicePicker};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sidecars::CreedItem;
use std::collections::{BTreeMap, HashMap};

const FIELD_WIDTH: f32 = 190.0;

/// NPC names a sanctuary appends the creed suffix to, from `Sanctuary.GetSanctuaryCharMonsterIdx`.
const SANCTUARY_ROLES: [&str; 8] = [
    "priest",
    "merchant",
    "smith",
    "mage",
    "chemist",
    "guide",
    "leader",
    "sellsword",
];

/// Open pickers of the Creed Items tab and the creed field they write to.
#[derive(Default)]
pub struct CreedUi {
    item_picker: ItemPickerState,
    item_target: Option<(i32, usize)>,
    suffix_picker: ChoicePicker,
    suffix_target: Option<i32>,
    suffixes: Vec<String>,
}

/// Creed suffixes that exist in the monster catalog, each with the NPC roles that have a variant.
fn creed_suffixes<'a>(names: impl Iterator<Item = &'a str>) -> BTreeMap<String, Vec<&'static str>> {
    let mut suffixes: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    for name in names {
        for role in SANCTUARY_ROLES {
            if let Some(suffix) = name.strip_prefix(role).filter(|rest| rest.starts_with('_')) {
                suffixes.entry(suffix.to_string()).or_default().push(role);
            }
        }
    }
    suffixes
}

fn suffix_creed(suffix: &str) -> Option<&'static str> {
    (1..=9)
        .find(|id| vanilla_creed(*id).is_some_and(|creed| creed.alt_monster_str == suffix))
        .map(sas_parser::sas1::names::creed_name)
}

fn creed_item(app: &ResalinatedApp, id: i32) -> Option<CreedItem> {
    let mut item = app
        .creed_items
        .creeds
        .get(&id.to_string())
        .cloned()
        .or_else(|| vanilla_creed(id))?;
    item.id = id;
    if item.consumables.len() < 4 {
        item.consumables.resize(4, String::new());
    }
    Some(item)
}

/// Vanilla creeds are not stored, so editing back to the default removes the entry.
fn store(app: &mut ResalinatedApp, mut item: CreedItem) {
    let key = item.id.to_string();
    item.consumables.truncate(4);
    if vanilla_creed(item.id).as_ref() == Some(&item) {
        app.creed_items.creeds.remove(&key);
    } else {
        app.creed_items.creeds.insert(key, item);
    }
}

const SLOT_HELP: [&str; 4] = [
    "HP consumable",
    "MP consumable",
    "Slot 1 consumable",
    "Slot 2 consumable",
];

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Creed Items");
    ui.label(
        "Per-creed altar item names.\nThe save format stores four creed unlock rows per creed, so only four consumables are kept.",
    );
    ui.label(
        "Entries are stored in rules/creeditems.json and applied by SaS1Resalter after Creeds.Init.\nEmpty or vanilla rows use the game defaults.",
    );
    ui.label(
        "Alt monster is the suffix added to a sanctuary NPC's name, so _iron gives smith_iron at a Mountainsmiths sanctuary.\nThe other four are the internal names of consumables, and name/25 means a count of 25.",
    );
    ui.separator();
    if ui.button("Reset all creeds to vanilla").clicked() {
        app.creed_items.creeds.clear();
    }
    ui.separator();

    let entries: Vec<ItemPickerEntry> = app
        .sas1
        .loot
        .as_ref()
        .map(item_picker::entries_from_sas1)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry.category == "Consumable")
        .collect();
    let titles: HashMap<&str, &str> = entries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.title.as_str()))
        .collect();
    let suffixes = app
        .sas1
        .monsters
        .as_ref()
        .map(|catalog| creed_suffixes(catalog.monsters.iter().map(|def| def.name.as_str())))
        .unwrap_or_default();

    let mut changes: Vec<(String, Option<CreedItem>)> = Vec::new();
    let mut pick_item = None;
    let mut pick_suffix = None;
    egui::ScrollArea::both().show(ui, |ui| {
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
                    let stored = app.creed_items.creeds.contains_key(&key);
                    let Some(mut item) = creed_item(app, id) else {
                        continue;
                    };
                    let mut changed = false;
                    let modified = item != vanilla;
                    let name = sas_parser::sas1::names::creed_name(id);
                    if modified {
                        ui.colored_label(CHANGED_COLOR, format!("{name} *"));
                    } else {
                        ui.label(name);
                    }
                    ui.label(id.to_string());
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut item.alt_monster_str)
                                        .desired_width(120.0),
                                )
                                .changed();
                            if ui
                                .add_enabled(!suffixes.is_empty(), egui::Button::new("Pick"))
                                .clicked()
                            {
                                pick_suffix = Some((id, item.alt_monster_str.clone()));
                            }
                        });
                        ui.weak(match suffixes.get(&item.alt_monster_str) {
                            Some(roles) => format!("{} NPC variants", roles.len()),
                            None => "No NPC variants".to_string(),
                        });
                    });
                    for slot in 0..4 {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut item.consumables[slot])
                                            .desired_width(FIELD_WIDTH),
                                    )
                                    .on_hover_text(SLOT_HELP[slot])
                                    .changed();
                                if ui
                                    .add_enabled(!entries.is_empty(), egui::Button::new("Pick"))
                                    .clicked()
                                {
                                    pick_item = Some((id, slot, item.consumables[slot].clone()));
                                }
                            });
                            let value = item.consumables[slot].as_str();
                            let (name, count) = value.split_once('/').unwrap_or((value, ""));
                            ui.weak(match titles.get(name) {
                                Some(title) if count.is_empty() => title.to_string(),
                                Some(title) => format!("{title} x{count}"),
                                None if name.is_empty() => "Empty".to_string(),
                                None => "Unknown consumable".to_string(),
                            });
                        });
                    }
                    if stored
                        && ui
                            .button("Reset")
                            .on_hover_text("Restore this creed from the vanilla game data")
                            .clicked()
                    {
                        changes.push((key.clone(), None));
                    } else if changed {
                        changes.push((key.clone(), Some(item)));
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
            Some(item) => store(app, item),
            None => {
                app.creed_items.creeds.remove(&key);
            }
        }
    }

    if let Some((id, slot, current)) = pick_item {
        let name = current.split('/').next().unwrap_or_default();
        app.creed_ui
            .item_picker
            .open(entries.clone(), Some(name), true);
        app.creed_ui.item_target = Some((id, slot));
    }
    if let Some((id, current)) = pick_suffix {
        let choices = suffixes
            .iter()
            .zip(0..)
            .map(|((suffix, roles), value)| {
                let creed = suffix_creed(suffix).map(|name| format!("{name}: "));
                ChoiceEntry::new(value, suffix.clone()).with_detail(format!(
                    "{}{}",
                    creed.unwrap_or_default(),
                    roles.join(", ")
                ))
            })
            .collect();
        app.creed_ui.suffixes = suffixes.keys().cloned().collect();
        let selected = app
            .creed_ui
            .suffixes
            .iter()
            .position(|suffix| *suffix == current)
            .map(|index| index as i32);
        app.creed_ui.suffix_picker.open(
            "creed_suffix",
            "Pick NPC variant",
            choices,
            selected,
            None,
        );
        app.creed_ui.suffix_target = Some(id);
    }
    show_pickers(app, ui);
}

fn show_pickers(app: &mut ResalinatedApp, ui: &mut Ui) {
    let item_pick = app.creed_ui.item_picker.show(
        ui.ctx(),
        app.sas1.item_atlas.as_ref(),
        Some(&app.sas1.image_editor),
        app.config.item_icon_size,
    );
    if let Some(pick) = item_pick
        && let Some((id, slot)) = app.creed_ui.item_target.take()
        && let Some(mut item) = creed_item(app, id)
    {
        item.consumables[slot] = match pick {
            ItemPick::Name(name) => {
                item_picker::replace_item_preserving_count(&item.consumables[slot], &name)
            }
            ItemPick::Clear => String::new(),
        };
        store(app, item);
    }
    if let Some(choice) = app.creed_ui.suffix_picker.show(ui.ctx())
        && let Some(id) = app.creed_ui.suffix_target.take()
        && let Some(suffix) = app.creed_ui.suffixes.get(choice.value as usize).cloned()
        && let Some(mut item) = creed_item(app, id)
    {
        item.alt_monster_str = suffix;
        store(app, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes_come_from_sanctuary_npc_names_only() {
        let names = [
            "smith_iron",
            "mage_iron",
            "mage_dark",
            "mage",
            "magellan",
            "dread",
        ];
        let suffixes = creed_suffixes(names.into_iter());
        assert_eq!(suffixes.len(), 2);
        assert_eq!(suffixes["_iron"], vec!["smith", "mage"]);
        assert_eq!(suffixes["_dark"], vec!["mage"]);
    }
}
