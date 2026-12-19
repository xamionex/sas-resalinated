//! Searchable item catalog picker used by the Character Classes tab.

use crate::atlas::ItemAtlas;
use crate::image_editor::ImageEditor;
use crate::tabs::icon_picker;
use crate::tabs::monster_grid::{TileEntry, TileGroup, TileSelection, monster_label, tile_grid};
use crate::tabs::multisel::GridSel;
use eframe::egui;
use egui::Color32;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemPickerEntry {
    pub name: String,
    pub title: String,
    pub category: String,
    pub img: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemPick {
    Name(String),
    Clear,
}

/// Replace the item name in a slot while keeping any `/count` suffix.
pub fn replace_item_preserving_count(slot: &str, name: &str) -> String {
    match slot.find('/') {
        Some(index) => format!("{}{}", name, &slot[index..]),
        None => name.to_string(),
    }
}

fn title_or_name(title: &[String], name: &str) -> String {
    title
        .iter()
        .find(|title| !title.is_empty())
        .cloned()
        .unwrap_or_else(|| name.to_string())
}

pub fn entries_from_sas1(loot: &sas_parser::sas1::LootCatalog) -> Vec<ItemPickerEntry> {
    entries_from_sas1_where(loot, |_, _| true)
}

/// Entries of the items accepted by `keep`, which receives the category index and the item.
pub fn entries_from_sas1_where(
    loot: &sas_parser::sas1::LootCatalog,
    keep: impl Fn(usize, &sas_parser::sas1::catalog::LootDef) -> bool,
) -> Vec<ItemPickerEntry> {
    let mut entries = Vec::new();
    for (category_index, category) in loot.categories.iter().enumerate() {
        let category_name =
            sas_parser::sas1::loot_names::category_name(category_index as i32).to_string();
        for item in category.items.iter().filter(|item| keep(category_index, item)) {
            entries.push(ItemPickerEntry {
                name: item.name.clone(),
                title: title_or_name(&item.title, &item.name),
                category: category_name.clone(),
                img: item.img,
            });
        }
    }
    entries
}

pub fn entries_from_sas2(catalog: &sas_parser::loot_catalog::LootCatalog) -> Vec<ItemPickerEntry> {
    catalog
        .loot_defs
        .iter()
        .map(|def| ItemPickerEntry {
            name: def.name.clone(),
            title: title_or_name(&def.title, &def.name),
            category: sas_parser::loot_names::get_type_name(def.type_).to_string(),
            img: def.img,
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct ItemPickerState {
    pub open: bool,
    pub search: String,
    pub focus: bool,
    pub entries: Vec<ItemPickerEntry>,
    pub current: Option<String>,
    pub allow_clear: bool,
}

impl ItemPickerState {
    pub fn open(&mut self, entries: Vec<ItemPickerEntry>, current: Option<&str>, allow_clear: bool) {
        self.open = true;
        self.search.clear();
        self.focus = true;
        self.entries = entries;
        self.current = current
            .filter(|name| !name.trim().is_empty())
            .map(str::to_string);
        self.allow_clear = allow_clear;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        atlas: Option<&ItemAtlas>,
        editor: Option<&ImageEditor>,
        icon_size: f32,
    ) -> Option<ItemPick> {
        if !self.open {
            return None;
        }
        let mut search = std::mem::take(&mut self.search);
        let mut focus = self.focus;
        self.focus = false;
        let current = self.current.clone();
        let allow_clear = self.allow_clear;
        let entries = &self.entries;
        let mut close = false;
        let mut chosen: Option<usize> = None;
        let mut clear = false;

        egui::Modal::new(egui::Id::new("sas_item_picker_modal"))
            .backdrop_color(Color32::from_black_alpha(80))
            .show(ctx, |ui| {
                ui.set_min_width(760.0);
                ui.set_min_height(560.0);
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.horizontal(|ui| {
                    ui.heading("Pick item");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    let response = ui.text_edit_singleline(&mut search);
                    if focus {
                        response.request_focus();
                        focus = false;
                    }
                    if allow_clear
                        && ui
                            .button("Clear")
                            .on_hover_text("Remove the item from this slot")
                            .clicked()
                    {
                        clear = true;
                    }
                    if let Some(current) = &current {
                        ui.label(format!("Current: {}", current));
                    }
                });
                ui.separator();

                let needle = search.trim().to_lowercase();
                let visible: Vec<usize> = entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| {
                        needle.is_empty()
                            || entry.name.to_lowercase().contains(&needle)
                            || entry.title.to_lowercase().contains(&needle)
                            || entry.category.to_lowercase().contains(&needle)
                    })
                    .map(|(index, _)| index)
                    .collect();
                if visible.is_empty() {
                    ui.label("No items match the search.");
                    return;
                }

                let mut grouped: BTreeMap<String, Vec<TileEntry>> = BTreeMap::new();
                for &index in &visible {
                    let entry = &entries[index];
                    grouped
                        .entry(entry.category.clone())
                        .or_default()
                        .push(TileEntry {
                            id: index,
                            display_name: entry.title.clone(),
                            extra_lines: 0,
                        });
                }
                let groups: Vec<TileGroup> = grouped
                    .into_iter()
                    .map(|(title, entries)| TileGroup {
                        title: format!("{} ({})", title, entries.len()),
                        entries,
                        ..Default::default()
                    })
                    .collect();
                let mut gsel = GridSel::default();
                let mut selected = visible.iter().copied().find(|index| {
                    current.as_deref() == Some(entries[*index].name.as_str())
                });
                let mut many = HashSet::new();
                let font_size = ui
                    .style()
                    .text_styles
                    .get(&egui::TextStyle::Body)
                    .map(|font| font.size)
                    .unwrap_or(13.0);
                tile_grid(
                    ui,
                    icon_size,
                    font_size,
                    font_size,
                    &groups,
                    true,
                    TileSelection {
                        gsel: &mut gsel,
                        selected: &mut selected,
                        selected_many: &mut many,
                    },
                    &mut |ui, entry, metrics, is_sel| {
                        let item = &entries[entry.id];
                        let response =
                            icon_picker::icon_for_img(ui, atlas, editor, item.img, icon_size, true);
                        ui.set_max_width(response.rect.width());
                        monster_label(ui, &entry.display_name, metrics.font_size, is_sel);
                        if response.clicked() {
                            chosen = Some(entry.id);
                        }
                        response.on_hover_text(format!("{} ({})", item.title, item.name))
                    },
                );
            });

        self.search = search;
        if let Some(index) = chosen {
            let pick = self.entries.get(index).map(|entry| entry.name.clone());
            self.open = false;
            self.search.clear();
            self.current = None;
            return pick.map(ItemPick::Name);
        }
        if clear {
            self.open = false;
            self.search.clear();
            self.current = None;
            return Some(ItemPick::Clear);
        }
        if close {
            self.open = false;
            self.search.clear();
            self.current = None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_suffix_is_preserved_when_replacing_consumable_name() {
        assert_eq!(
            replace_item_preserving_count("waterpot/5", "focus_potion"),
            "focus_potion/5"
        );
        assert_eq!(
            replace_item_preserving_count("waterpot", "focus_potion"),
            "focus_potion"
        );
        assert_eq!(replace_item_preserving_count("", "focus_potion"), "focus_potion");
    }
}
