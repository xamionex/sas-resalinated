use crate::atlas::ItemAtlas;
use crate::image_editor::ImageEditor;
use crate::tabs::monster_grid::{TileEntry, TileGroup, TileSelection, monster_label, tile_grid};
use crate::tabs::multisel::GridSel;
use eframe::egui;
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

/// Draw an item icon for a raw `img` index, using the custom atlas when the index is past
/// vanilla capacity and the vanilla items atlas otherwise. A missing icon falls back to the
/// shared placeholder tile.
pub fn icon_for_img(
    ui: &mut egui::Ui,
    atlas: Option<&ItemAtlas>,
    editor: Option<&ImageEditor>,
    img: i32,
    size: f32,
    clickable: bool,
) -> egui::Response {
    if let Some(editor) = editor {
        let cap = editor.capacity as i32;
        if cap > 0 && img >= cap {
            let local = img - cap;
            if let Some((_, handle)) = editor.icons.iter().find(|(index, _)| *index == local) {
                let image = egui::Image::from_texture(handle)
                    .fit_to_exact_size(egui::vec2(size, size));
                return if clickable {
                    ui.add(egui::Button::image(image))
                } else {
                    ui.add(image)
                };
            }
        }
    }
    if let (Some(atlas), Some(uv)) = (atlas, atlas.and_then(|atlas| atlas.icon_uv_for_img(img))) {
        let image = egui::Image::from_texture(&atlas.texture)
            .fit_to_exact_size(egui::vec2(size, size))
            .uv(uv);
        return if clickable {
            ui.add(egui::Button::image(image))
        } else {
            ui.add(image)
        };
    }
    crate::tabs::monster_grid::placeholder_tile(ui, size)
}

/// Build game-icon groups from catalog items, grouped by their item type or loot category.
/// `icons` yields (img, display name, group title) for every item that uses the icon.
pub fn game_icon_groups(
    atlas: &ItemAtlas,
    icons: impl Iterator<Item = (i32, String, String)>,
) -> Vec<TileGroup> {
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
            TileGroup {
                title: format!("{} ({})", title, entries.len()),
                entries: entries
                    .into_iter()
                    .map(|(img, label)| TileEntry {
                        id: img.max(0) as usize,
                        display_name: label,
                        extra_lines: 0,
                    })
                    .collect(),
                ..Default::default()
            }
        })
        .collect()
}

/// Draw the picker. Returns Some(img) when a new icon is chosen. -1 means no icon.
pub fn show(
    ctx: &egui::Context,
    state: &mut IconPickerState,
    atlas: Option<&ItemAtlas>,
    editor: Option<&ImageEditor>,
    game_groups: &[TileGroup],
    current: i32,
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
            let icon_size = 64.0;
            let capacity = editor.map(|editor| editor.capacity as i32).unwrap_or(0);

            let mut groups: Vec<TileGroup> = Vec::new();
            match state.mode {
                IconPickerMode::Game => {
                    let mut used: HashSet<i32> = HashSet::new();
                    for group in game_groups {
                        let mut entries: Vec<TileEntry> = Vec::new();
                        for entry in &group.entries {
                            let img = entry.id as i32;
                            used.insert(img);
                            if !needle.is_empty()
                                && !img.to_string().contains(&needle)
                                && !entry.display_name.to_lowercase().contains(&needle)
                                && !group.title.to_lowercase().contains(&needle)
                            {
                                continue;
                            }
                            entries.push(TileEntry {
                                id: entry.id,
                                display_name: entry.display_name.clone(),
                                extra_lines: 0,
                            });
                        }
                        if !entries.is_empty() {
                            groups.push(TileGroup {
                                title: group.title.clone(),
                                entries,
                                ..Default::default()
                            });
                        }
                    }

                    // Current icon, if the catalog does not reference it.
                    if current >= 0
                        && atlas.is_some_and(|atlas| atlas.has_icon(current))
                        && !used.contains(&current)
                    {
                        groups.push(TileGroup {
                            title: "Current icon".to_string(),
                            entries: vec![TileEntry {
                                id: current as usize,
                                display_name: "Current icon".to_string(),
                                extra_lines: 0,
                            }],
                            ..Default::default()
                        });
                        used.insert(current);
                    }

                    // Visible atlas cells that no item uses yet. Keep them available so an item
                    // can still be pointed at any real icon in the sheet.
                    if let Some(atlas) = atlas {
                        let unused: Vec<TileEntry> = (0..atlas.capacity() as i32)
                            .filter(|img| atlas.has_icon(*img) && !used.contains(img))
                            .filter(|img| {
                                needle.is_empty() || img.to_string().contains(&needle)
                            })
                            .map(|img| TileEntry {
                                id: img as usize,
                                display_name: format!("Icon {}", img),
                                extra_lines: 0,
                            })
                            .collect();
                        if !unused.is_empty() {
                            groups.push(TileGroup {
                                title: format!("Unused icons ({})", unused.len()),
                                entries: unused,
                                ..Default::default()
                            });
                        }
                    }
                }
                IconPickerMode::Custom => {
                    if let Some(editor) = editor {
                        let mut rows: BTreeMap<i32, Vec<(i32, String, egui::TextureHandle)>> =
                            BTreeMap::new();
                        for (local, handle) in &editor.icons {
                            let global = capacity + *local;
                            if !needle.is_empty()
                                && !global.to_string().contains(&needle)
                                && !format!("custom {}", local).contains(&needle)
                            {
                                continue;
                            }
                            rows.entry(local / 32).or_default().push((
                                *local,
                                format!("Custom {}", local),
                                handle.clone(),
                            ));
                        }
                        for (row, mut entries) in rows {
                            entries.sort_by_key(|(local, _, _)| *local);
                            let start = row * 32;
                            let end = start + 31;
                            groups.push(TileGroup {
                                title: format!("Custom icons {}-{}", start, end),
                                entries: entries
                                    .into_iter()
                                    .map(|(local, label, _)| TileEntry {
                                        id: (capacity + local).max(0) as usize,
                                        display_name: label,
                                        extra_lines: 0,
                                    })
                                    .collect(),
                                ..Default::default()
                            });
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

            let mut gsel = GridSel::default();
            let mut selected = (current >= 0).then_some(current as usize);
            let mut many = HashSet::new();
            let editor_ref = editor;
            let atlas_ref = atlas;
            let mode = state.mode;
            tile_grid(
                ui,
                icon_size,
                ui.style()
                    .text_styles
                    .get(&egui::TextStyle::Body)
                    .map(|font| font.size)
                    .unwrap_or(12.0),
                ui.style()
                    .text_styles
                    .get(&egui::TextStyle::Body)
                    .map(|font| font.size)
                    .unwrap_or(13.0),
                &groups,
                false,
                TileSelection {
                    gsel: &mut gsel,
                    selected: &mut selected,
                    selected_many: &mut many,
                },
                &mut |ui, entry, metrics, is_sel| {
                    let global = entry.id as i32;
                    let handle = if mode == IconPickerMode::Custom {
                        editor_ref.and_then(|editor| {
                            editor
                                .icons
                                .iter()
                                .find(|(local, _)| capacity + *local == global)
                                .map(|(_, handle)| handle.clone())
                        })
                    } else {
                        None
                    };
                    let response = if let Some(handle) = handle {
                        ui.add(egui::Button::image(
                            egui::Image::from_texture(&handle)
                                .fit_to_exact_size(egui::vec2(icon_size, icon_size)),
                        ))
                    } else if let Some(atlas) = atlas_ref
                        && let Some(uv) = atlas.icon_uv_for_img(global)
                    {
                        ui.add(egui::Button::image(
                            egui::Image::from_texture(&atlas.texture)
                                .fit_to_exact_size(egui::vec2(icon_size, icon_size))
                                .uv(uv),
                        ))
                    } else {
                        crate::tabs::monster_grid::placeholder_tile(ui, icon_size)
                    };
                    ui.set_max_width(response.rect.width());
                    monster_label(ui, &entry.display_name, metrics.font_size, is_sel);
                    if response.clicked() {
                        chosen = Some(global);
                    }
                    response
                },
            );
        });
    if close || chosen.is_some() {
        state.open = false;
    }
    chosen
}
