use crate::atlas::ItemAtlas;
use crate::image_editor::ImageEditor;
use crate::tabs::picker::icon_style;
use eframe::egui;
use sas_ui::TileStyle;
use sas_ui::tiles::{Picture, Tile, TileEntry, TileGrid, TileGroup};
use std::collections::{BTreeMap, HashSet};

/// Which icon set the shared picker is showing.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum IconPickerMode {
    #[default]
    Game,
    Custom,
}

/// Window state for the shared item icon picker.
#[derive(Default)]
pub struct IconPickerState {
    pub open: bool,
    pub mode: IconPickerMode,
    pub search: String,
    pub focus: bool,
}

impl IconPickerState {
    pub fn open_game(&mut self) {
        self.open = true;
        self.mode = IconPickerMode::Game;
        self.search.clear();
        self.focus = true;
    }

    pub fn open_custom(&mut self) {
        self.open = true;
        self.mode = IconPickerMode::Custom;
        self.search.clear();
        self.focus = true;
    }
}

/// The item icon for a raw `img` index. An index past the vanilla capacity is a custom icon.
pub fn picture_for_img(atlas: Option<&ItemAtlas>, editor: Option<&ImageEditor>, img: i32) -> Option<Picture> {
    let custom = editor.filter(|editor| editor.capacity > 0 && img >= editor.capacity as i32).and_then(|editor| {
        let local = img - editor.capacity as i32;
        editor.icons.iter().find(|(index, _)| *index == local)
    });
    if let Some((_, handle)) = custom {
        return Some(Picture::whole(handle).enlarged());
    }
    let atlas = atlas?;
    Some(Picture::cell(atlas.texture.id(), atlas.icon_uv_for_img(img)?))
}

/// Draw an item icon for a raw `img` index, using the custom atlas when the index is past
/// vanilla capacity and the vanilla items atlas otherwise. A missing icon falls back to the
/// shared placeholder tile.
pub fn icon_for_img(
    ui: &mut egui::Ui,
    atlas: Option<&ItemAtlas>,
    editor: Option<&ImageEditor>,
    img: i32,
    size: f32,
) -> egui::Response {
    match picture_for_img(atlas, editor, img) {
        Some(picture) => ui.add(picture.image(size)),
        None => crate::tabs::monster_grid::placeholder_tile(ui, size),
    }
}

/// Build game-icon groups from catalog items, grouped by their item type or loot category.
/// `icons` yields (img, display name, group title) for every item that uses the icon.
pub fn game_icon_groups(
    atlas: &ItemAtlas,
    icons: impl Iterator<Item = (i32, String, String)>,
) -> Vec<TileGroup<i32>> {
    let mut seen: HashSet<i32> = HashSet::new();
    let mut grouped: BTreeMap<String, Vec<(i32, String)>> = BTreeMap::new();
    for (img, label, group) in icons {
        if img < 0 || !atlas.has_icon(img) || !seen.insert(img) {
            continue;
        }
        grouped.entry(group).or_default().push((img, label));
    }
    grouped
        .into_iter()
        .map(|(title, mut entries)| {
            entries.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
            let title = format!("{} ({})", title, entries.len());
            TileGroup::new(title, entries.into_iter().map(|(img, label)| TileEntry::new(img, label)).collect())
        })
        .collect()
}

/// Draw the picker. Returns Some(img) when a new icon is chosen. -1 means no icon.
pub fn show(
    ctx: &egui::Context,
    state: &mut IconPickerState,
    atlas: Option<&ItemAtlas>,
    editor: Option<&ImageEditor>,
    game_groups: &[TileGroup<i32>],
    current: i32,
    style: &TileStyle,
) -> Option<i32> {
    if !state.open {
        return None;
    }
    let mut close = false;
    let mut chosen = None;
    let title = match state.mode {
        IconPickerMode::Game => "Pick icon",
        IconPickerMode::Custom => "Pick custom icon",
    };
    egui::Modal::new(egui::Id::new("sas_icon_picker_modal"))
        .backdrop_color(egui::Color32::from_black_alpha(80))
        .show(ctx, |ui| {
            ui.set_min_width(680.0);
            ui.set_min_height(560.0);
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            ui.horizontal(|ui| {
                ui.heading(title);
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if ui.button("Close").clicked() {
                            close = true;
                        }
                    },
                );
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Search");
                let response = ui.text_edit_singleline(&mut state.search);
                if state.focus {
                    response.request_focus();
                    state.focus = false;
                }
                if ui
                    .button("Clear (-1)")
                    .on_hover_text("Use the framed no-icon placeholder")
                    .clicked()
                {
                    chosen = Some(-1);
                }
                ui.label(format!("Current: {}", current));
            });
            ui.separator();

            let needle = state.search.trim().to_lowercase();
            let capacity = editor.map(|editor| editor.capacity as i32).unwrap_or(0);

            let mut groups: Vec<TileGroup<i32>> = Vec::new();
            match state.mode {
                IconPickerMode::Game => {
                    let mut used: HashSet<i32> = HashSet::new();
                    for group in game_groups {
                        let mut entries: Vec<TileEntry<i32>> = Vec::new();
                        for entry in &group.entries {
                            let img = entry.id;
                            used.insert(img);
                            if !needle.is_empty()
                                && !img.to_string().contains(&needle)
                                && !entry.name.to_lowercase().contains(&needle)
                                && !group.title.to_lowercase().contains(&needle)
                            {
                                continue;
                            }
                            entries.push(entry.clone());
                        }
                        if !entries.is_empty() {
                            groups.push(TileGroup::new(&group.title, entries));
                        }
                    }

                    // Current icon, if the catalog does not reference it.
                    if current >= 0
                        && atlas.is_some_and(|atlas| atlas.has_icon(current))
                        && !used.contains(&current)
                    {
                        groups.push(TileGroup::new("Current icon", vec![TileEntry::new(current, "Current icon")]));
                        used.insert(current);
                    }

                    // Visible atlas cells that no item uses yet. Keep them available so an item
                    // can still be pointed at any real icon in the sheet.
                    if let Some(atlas) = atlas {
                        let unused: Vec<TileEntry<i32>> = (0..atlas.capacity() as i32)
                            .filter(|img| atlas.has_icon(*img) && !used.contains(img))
                            .filter(|img| {
                                needle.is_empty() || img.to_string().contains(&needle)
                            })
                            .map(|img| TileEntry::new(img, format!("Icon {}", img)))
                            .collect();
                        if !unused.is_empty() {
                            groups.push(TileGroup::new(format!("Unused icons ({})", unused.len()), unused));
                        }
                    }
                }
                IconPickerMode::Custom => {
                    if let Some(editor) = editor {
                        let mut rows: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
                        for (local, _) in &editor.icons {
                            let global = capacity + *local;
                            if !needle.is_empty()
                                && !global.to_string().contains(&needle)
                                && !format!("custom {}", local).contains(&needle)
                            {
                                continue;
                            }
                            rows.entry(local / 32).or_default().push(*local);
                        }
                        for (row, mut icons) in rows {
                            icons.sort_unstable();
                            let start = row * 32;
                            let end = start + 31;
                            let entries = icons.into_iter().map(|local| TileEntry::new(capacity + local, format!("Custom {}", local)));
                            groups.push(TileGroup::new(format!("Custom icons {}-{}", start, end), entries.collect()));
                        }
                    }
                }
            }

            if groups.is_empty() {
                match state.mode {
                    IconPickerMode::Game => {
                        ui.label("No game icons match the search.");
                    }
                    IconPickerMode::Custom => {
                        ui.label(
                            "No custom icons yet. Import one in the Item Icons tab, then set the item's Image value here.",
                        );
                    }
                }
                return;
            }

            let picked = TileGrid::new(&icon_style(style)).pick(ui, &groups, Some(&current), |entry| {
                Tile::new(picture_for_img(atlas, editor, entry.id))
            });
            chosen = picked.or(chosen);
        });
    if close || chosen.is_some() {
        state.open = false;
    }
    chosen
}
