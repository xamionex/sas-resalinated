//! Shared popup pickers for IDs and named choices.

use eframe::egui;
use egui::{Color32, Rect, RichText, TextureHandle};
use sas_ui::TileStyle;
use sas_ui::tiles::{Picture, Tile, TileEntry, TileGrid, TileGroup};

/// Icons are picked by how they look, so they are never as small as in some styles.
pub fn icon_style(items: &TileStyle) -> TileStyle {
    TileStyle { picture_size: items.picture_size.max(64.0), ..items.clone() }
}

/// One named choice in a `ChoicePicker`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceEntry {
    pub value: i32,
    pub label: String,
    pub detail: String,
}

impl ChoiceEntry {
    pub fn new(value: i32, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            detail: String::new(),
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
}

/// Result of a popup selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceResult {
    pub tag: &'static str,
    pub value: i32,
}

/// Searchable list popup for enum-like numeric IDs.
#[derive(Clone, Debug, Default)]
pub struct ChoicePicker {
    pub open: bool,
    pub tag: &'static str,
    pub title: String,
    pub search: String,
    pub focus: bool,
    pub entries: Vec<ChoiceEntry>,
    pub current: Option<i32>,
    pub clear_value: Option<i32>,
}

impl ChoicePicker {
    pub fn open(
        &mut self,
        tag: &'static str,
        title: impl Into<String>,
        entries: Vec<ChoiceEntry>,
        current: Option<i32>,
        clear_value: Option<i32>,
    ) {
        self.open = true;
        self.tag = tag;
        self.title = title.into();
        self.search.clear();
        self.focus = true;
        self.entries = entries;
        self.current = current;
        self.clear_value = clear_value;
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<ChoiceResult> {
        if !self.open {
            return None;
        }
        let mut close = false;
        let mut picked: Option<i32> = None;
        egui::Modal::new(egui::Id::new("sas_choice_picker_modal"))
            .backdrop_color(Color32::from_black_alpha(80))
            .show(ctx, |ui| {
                ui.set_min_width(440.0);
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.horizontal(|ui| {
                    ui.heading(&self.title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    let response = ui.text_edit_singleline(&mut self.search);
                    if self.focus {
                        response.request_focus();
                        self.focus = false;
                    }
                    if let Some(value) = self.clear_value
                        && ui
                            .small_button("Clear")
                            .on_hover_text("Set this field to the empty value")
                            .clicked()
                    {
                        picked = Some(value);
                    }
                    if let Some(current) = self.current {
                        ui.label(format!("Current: {}", current));
                    }
                });
                ui.separator();
                let needle = self.search.trim().to_lowercase();
                let mut shown = 0usize;
                egui::ScrollArea::vertical()
                    .id_salt("sas_choice_picker_list")
                    .max_height(460.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &self.entries {
                            if !needle.is_empty()
                                && !entry.value.to_string().contains(&needle)
                                && !entry.label.to_lowercase().contains(&needle)
                                && !entry.detail.to_lowercase().contains(&needle)
                            {
                                continue;
                            }
                            shown += 1;
                            let selected = self.current == Some(entry.value);
                            let text = format!("{}: {}", entry.value, entry.label);
                            let response = ui.add(
                                egui::Button::selectable(selected, RichText::new(text))
                                    .min_size(egui::vec2(ui.available_width(), 0.0)),
                            );
                            if response.clicked() {
                                picked = Some(entry.value);
                            }
                            if !entry.detail.is_empty() {
                                ui.small(&entry.detail);
                            }
                        }
                        if shown == 0 {
                            ui.label("No matches.");
                        }
                    });
            });
        if let Some(value) = picked {
            self.open = false;
            self.search.clear();
            return Some(ChoiceResult {
                tag: self.tag,
                value,
            });
        }
        if close {
            self.open = false;
            self.search.clear();
        }
        None
    }
}

/// One icon tile in an `IconTilePicker`.
#[derive(Clone, Debug)]
pub struct IconTileEntry {
    pub value: i32,
    pub label: String,
    pub uv: Rect,
}

/// Searchable icon tile popup, used for sheet-backed icon IDs.
#[derive(Clone, Debug, Default)]
pub struct IconTilePicker {
    pub open: bool,
    pub tag: &'static str,
    pub title: String,
    pub search: String,
    pub focus: bool,
    pub entries: Vec<IconTileEntry>,
    pub current: Option<i32>,
}

impl IconTilePicker {
    pub fn open(
        &mut self,
        tag: &'static str,
        title: impl Into<String>,
        entries: Vec<IconTileEntry>,
        current: Option<i32>,
    ) {
        self.open = true;
        self.tag = tag;
        self.title = title.into();
        self.search.clear();
        self.focus = true;
        self.entries = entries;
        self.current = current;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texture: Option<&TextureHandle>,
        style: &TileStyle,
    ) -> Option<ChoiceResult> {
        if !self.open {
            return None;
        }
        let mut close = false;
        let mut picked: Option<i32> = None;
        egui::Modal::new(egui::Id::new("sas_icon_tile_picker_modal"))
            .backdrop_color(Color32::from_black_alpha(80))
            .show(ctx, |ui| {
                ui.set_min_width(680.0);
                ui.set_min_height(480.0);
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.horizontal(|ui| {
                    ui.heading(&self.title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    let response = ui.text_edit_singleline(&mut self.search);
                    if self.focus {
                        response.request_focus();
                        self.focus = false;
                    }
                    if let Some(current) = self.current {
                        ui.label(format!("Current: {}", current));
                    }
                });
                ui.separator();

                let needle = self.search.trim().to_lowercase();
                let visible: Vec<&IconTileEntry> = self
                    .entries
                    .iter()
                    .filter(|entry| {
                        needle.is_empty()
                            || entry.value.to_string().contains(&needle)
                            || entry.label.to_lowercase().contains(&needle)
                    })
                    .collect();
                if visible.is_empty() {
                    ui.label("No icons match the search.");
                    return;
                }
                let entries = visible.iter().enumerate().map(|(index, entry)| TileEntry::new(index, &entry.label));
                let group = TileGroup::new(format!("Icons ({})", visible.len()), entries.collect());
                let current = visible.iter().position(|entry| Some(entry.value) == self.current);
                let clicked = TileGrid::new(&icon_style(style)).pick(ui, &[group], current.as_ref(), |entry| {
                    Tile::new(texture.map(|texture| Picture::cell(texture.id(), visible[entry.id].uv)))
                });
                picked = clicked.map(|index| visible[index].value);
            });
        if let Some(value) = picked {
            self.open = false;
            self.search.clear();
            return Some(ChoiceResult {
                tag: self.tag,
                value,
            });
        }
        if close {
            self.open = false;
            self.search.clear();
        }
        None
    }
}
