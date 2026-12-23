//! Map Sprites tab: every sprite the maps can use, editing them, and adding new ones to the preset.

use crate::app::ResalinatedApp;
use crate::map_editor::{MapEditor, MapTool};
use crate::map_sprites::{
    self as sprites, BREAKABLE_SHEET, ChangedSprites, MAP_SHEET, OpenSprites, SpriteKey, SpriteStore,
};
use crate::map_sprites_store::Sas2Sprites;
use crate::atlas::MonsterTextureCache;
use crate::tabs::Tab;
use crate::tabs::monster_grid::{
    GridMetrics, TileEntry, TileGroup, TileSelection, monster_tile_styled, placeholder_tile, tile_grid,
    wrapped_label_styled,
};
use crate::tabs::multisel::GridSel;
use eframe::egui;
use egui::{Color32, Rect, Sense, Stroke, TextureHandle, Ui, Vec2, pos2, vec2};
use sas_parser::Game;
use sas_parser::monster_catalog::MonsterDef;
use sas_parser::sas1::map::ENTITY_LAYER;
use sas_parser::sas1::texture_sheet::SpriteCell;
use std::collections::{HashMap, HashSet};

/// Sheet images loaded per frame, so scrolling does not stall the UI.
const TEXTURE_LOADS_PER_FRAME: usize = 1;
const PREVIEW_HEIGHT: f32 = 260.0;
/// SaS2 monster types that are part of the map, with their group titles.
const OBJECT_TYPES: [(i32, &str); 4] = [(2, "Chests"), (3, "Switches"), (4, "Traps"), (7, "Travel")];
const OBJECT_NOTE: &str = "(edited in Textures and Animations)";

#[derive(Clone, PartialEq)]
enum Selected {
    Sprite(SpriteKey),
    /// Index in the SaS2 monster catalog.
    Object(usize),
}

#[derive(Default)]
pub struct MapSpritesTab {
    search: String,
    /// Only this sheet is shown. Empty shows all.
    sheet: String,
    only_changed: bool,
    only_used: bool,
    selected: Option<Selected>,
    grid: GridSel<usize>,
    changed: ChangedSprites,
    open: OpenSprites,
    /// Sprite counts of the open map at this revision.
    usage: Option<(u64, HashMap<SpriteKey, usize>)>,
    status: String,
}

impl MapSpritesTab {
    pub fn is_editing(&self) -> bool {
        !self.open.is_empty()
    }

    /// Start over for another preset. Its sprites aren't the ones open in the image editor.
    pub fn reset(&mut self) {
        let was_editing = self.is_editing();
        *self = Self::default();
        if was_editing {
            self.status = "Another preset was loaded, so sprites that are still open in your image editor no longer update. Open them again here.".into();
        }
    }

    fn report(&mut self, result: Result<String, String>) {
        self.status = result.unwrap_or_else(|error| format!("Failed: {error}"));
    }

    fn count(&self, key: &SpriteKey) -> usize {
        self.usage.as_ref().and_then(|(_, counts)| counts.get(key).copied()).unwrap_or(0)
    }
}

/// What the tab wants from the rest of the app after drawing.
enum Request {
    OpenTexture(String),
    Place(SpriteKey),
}

/// Take over sprites saved in an external editor. Runs on every tab.
pub fn poll(app: &mut ResalinatedApp) {
    if !app.map_sprites.is_editing() {
        return;
    }
    let mut state = std::mem::take(&mut app.map_sprites);
    let message = if app.active_game == Some(Game::Sas1) {
        state.open.poll(&mut app.sas1)
    } else if let Some(root) = app.game_path.clone() {
        app.map_sas2.ensure_sheets(&mut app.texture_editor, &root, false);
        state.open.poll(&mut Sas2Sprites {
            root: &root,
            editor: &mut app.texture_editor,
            map: &mut app.map_sas2,
        })
    } else {
        None
    };
    if let Some(message) = message {
        state.status = message;
    }
    app.map_sprites = state;
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let mut state = std::mem::take(&mut app.map_sprites);
    let options = Options {
        icon_size: app.config.item_icon_size,
        font_size: app.config.grid_font_size,
        category_font_size: app.config.category_font_size,
        external_editor: app.config.external_image_editor.clone(),
        language: app.monster_language,
    };
    let request = if app.active_game == Some(Game::Sas1) {
        if app.sas1.sheets.is_none() || app.sas1.root.is_none() {
            crate::tabs::utils::not_loaded(ui, "Set the Salt and Sanctuary game folder to edit map sprites.");
            None
        } else {
            app.sas1.map_editor.opened(ui.ctx());
            show_tab(&mut state, &mut app.sas1, None, &options, ui)
        }
    } else if let Some(root) = app.game_path.clone() {
        let opened = app.map_sas2.editor.opened(ui.ctx());
        app.map_sas2.ensure_sheets(&mut app.texture_editor, &root, opened);
        if app.map_sas2.sheets.is_none() {
            ui.label(app.texture_editor.status.as_deref().unwrap_or("master.zcm not loaded."));
            app.map_sprites = state;
            return;
        }
        let monsters = app.working_monster_catalog.as_ref().map_or(&[][..], |catalog| &catalog.monsters);
        let request = show_tab(
            &mut state,
            &mut Sas2Sprites {
                root: &root,
                editor: &mut app.texture_editor,
                map: &mut app.map_sas2,
            },
            Some(Objects {
                monsters,
                textures: &mut app.monster_texture_cache,
            }),
            &options,
            ui,
        );
        app.map_sas2.stamp_textures(&root);
        request
    } else {
        crate::tabs::utils::not_loaded(ui, "Set the Salt and Sacrifice game folder to edit map sprites.");
        None
    };
    app.map_sprites = state;

    match request {
        Some(Request::OpenTexture(name)) => {
            let editor = &mut app.texture_editor;
            let index = editor
                .master
                .as_ref()
                .and_then(|master| master.entries.iter().position(|(n, _)| String::from_utf8_lossy(n) == name));
            if index.is_some() {
                editor.search.clear();
                editor.selected_texture = index;
                editor.selected_cell = None;
                app.active_tab = Tab::Textures;
            }
        }
        Some(Request::Place(key)) => {
            let editor = match app.active_game {
                Some(Game::Sas1) => &mut app.sas1.map_editor,
                _ => &mut app.map_sas2.editor,
            };
            pick_in_palette(editor, key);
            app.active_tab = Tab::Map;
        }
        None => {}
    }
}

fn pick_in_palette(editor: &mut MapEditor, (sheet, index): SpriteKey) {
    editor.tool = MapTool::Select;
    if editor.selected_layer >= ENTITY_LAYER {
        editor.selected_layer = MapEditor::default().selected_layer;
        editor.selected = None;
    }
    editor.palette_sheet = sheet;
    editor.palette_cell = i32::try_from(index).ok();
    editor.palette_search.clear();
}

struct Options {
    icon_size: f32,
    font_size: f32,
    category_font_size: f32,
    external_editor: String,
    language: usize,
}

struct Objects<'a> {
    monsters: &'a [MonsterDef],
    textures: &'a mut MonsterTextureCache,
}

fn object_title(def: &MonsterDef, language: usize) -> &str {
    def.titles
        .get(language)
        .filter(|title| !title.is_empty())
        .or_else(|| def.titles.first().filter(|title| !title.is_empty()))
        .unwrap_or(&def.name)
}

fn sheet_label(store: &dyn SpriteStore, sheet: &str) -> String {
    if sprites::is_own(store, sheet) {
        format!("New sprites ({sheet})")
    } else {
        sheet.to_string()
    }
}

fn show_tab(
    state: &mut MapSpritesTab,
    store: &mut dyn SpriteStore,
    mut objects: Option<Objects>,
    options: &Options,
    ui: &mut Ui,
) -> Option<Request> {
    let editor = store.map_editor();
    let revision = editor.revision;
    match &editor.map {
        Some(map) if state.usage.as_ref().is_none_or(|(seen, _)| *seen != revision) => {
            state.usage = Some((revision, sprites::usage(map)));
        }
        None => state.usage = None,
        _ => {}
    }

    let mut request = None;
    egui::Panel::top("map_sprites_toolbar")
        .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::same(2)))
        .show(ui, |ui| show_toolbar(state, store, ui));
    egui::Panel::right("map_sprites_details")
        .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::same(4)))
        .resizable(true)
        .default_size(340.0)
        .min_size(280.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match state.selected.clone() {
                Some(Selected::Sprite(key)) => request = show_sprite(state, store, &key, options, ui),
                Some(Selected::Object(index)) => {
                    let def = objects.as_ref().and_then(|objects| objects.monsters.get(index));
                    request = def.and_then(|def| show_object(def, options, ui));
                }
                None => {
                    ui.label("Select a sprite to edit it.");
                }
            });
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::same(2)))
        .show(ui, |ui| show_grid(state, store, objects.as_mut(), options, ui));
    request
}

fn show_toolbar(state: &mut MapSpritesTab, store: &mut dyn SpriteStore, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Add sprites")
            .on_hover_text("Pick one or more images.\nThey are saved with this preset, and you can place them in the Map tab.")
            .clicked()
            && let Some(paths) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "gif", "tga"])
                .pick_files()
        {
            let mut errors = Vec::new();
            let mut added = 0;
            for path in &paths {
                match sprites::add_file(store, path) {
                    Ok(key) => {
                        added += 1;
                        state.sheet.clear();
                        state.search.clear();
                        state.selected = Some(Selected::Sprite(key));
                    }
                    Err(error) => errors.push(error),
                }
            }
            state.report(if errors.is_empty() {
                Ok(format!("Added {added} sprites"))
            } else {
                Err(errors.join(" "))
            });
        }
        ui.separator();
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut state.search).desired_width(160.0));
        ui.label("Sheet:");
        let shown = if state.sheet.is_empty() {
            "All".to_string()
        } else {
            sheet_label(store, &state.sheet)
        };
        egui::ComboBox::from_id_salt("map_sprites_sheet")
            .selected_text(shown)
            .height(400.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.sheet, String::new(), "All");
                for sheet in sprites::map_sheets(store.sheets()) {
                    ui.selectable_value(&mut state.sheet, sheet.name.clone(), sheet_label(store, &sheet.name));
                }
            });
        ui.checkbox(&mut state.only_changed, "Only changed");
        ui.add_enabled(state.usage.is_some(), egui::Checkbox::new(&mut state.only_used, "Only on the open map"))
            .on_disabled_hover_text("Open the Map tab once to load a map.");
        ui.label("Everyone online needs the same preset.");
    });
    if !state.status.is_empty() {
        let color = if state.status.starts_with("Failed") { Color32::RED } else { Color32::LIGHT_BLUE };
        ui.colored_label(color, &state.status);
    }
}

fn show_grid(
    state: &mut MapSpritesTab,
    store: &mut dyn SpriteStore,
    mut objects: Option<&mut Objects>,
    options: &Options,
    ui: &mut Ui,
) {
    let needle = state.search.trim().to_lowercase();
    let only_used = state.only_used && state.usage.is_some();
    let mut tiles: Vec<Selected> = Vec::new();
    let mut changed: HashSet<usize> = HashSet::new();
    let mut groups: Vec<TileGroup> = Vec::new();
    let mut names: Vec<(bool, String)> = sprites::map_sheets(store.sheets())
        .filter(|sheet| state.sheet.is_empty() || state.sheet == sheet.name)
        .map(|sheet| (!sprites::is_own(store, &sheet.name), sheet.name.clone()))
        .collect();
    // New sprites come first, the game's sheets keep their order.
    names.sort_by_key(|(game, _)| *game);
    for (game, name) in names {
        let Some(sheet) = store.sheets().get(&name) else { continue };
        let sheet_matches = name.to_lowercase().contains(&needle);
        let mut entries = Vec::new();
        let edited = state.changed.of_sheet(store, &name);
        for (index, cell) in sheet.cells.iter().enumerate() {
            let Some(cell) = cell else { continue };
            if !sheet_matches && !cell.name.to_lowercase().contains(&needle) {
                continue;
            }
            let key = (name.clone(), index);
            let used = state.count(&key) > 0;
            let is_changed = !game || edited.contains(&index);
            if (only_used && !used) || (state.only_changed && !is_changed) {
                continue;
            }
            if is_changed && game {
                changed.insert(tiles.len());
            }
            entries.push(TileEntry {
                id: tiles.len(),
                display_name: if cell.name.is_empty() { index.to_string() } else { cell.name.clone() },
                extra_lines: usize::from(used),
            });
            tiles.push(Selected::Sprite(key));
        }
        if !entries.is_empty() {
            groups.push(TileGroup {
                title: sheet_label(store, &name),
                entries,
                ..Default::default()
            });
        }
    }
    if let Some(objects) = &objects
        && state.sheet.is_empty()
        && !state.only_changed
        && !only_used
    {
        for (kind, title) in OBJECT_TYPES {
            let mut entries = Vec::new();
            for (index, def) in objects.monsters.iter().enumerate().filter(|(_, def)| def.type_ == kind) {
                let name = object_title(def, options.language);
                let matches = [name, title, def.name.as_str()];
                if !matches.iter().any(|text| text.to_lowercase().contains(&needle)) {
                    continue;
                }
                entries.push(TileEntry {
                    id: tiles.len(),
                    display_name: name.to_string(),
                    extra_lines: 0,
                });
                tiles.push(Selected::Object(index));
            }
            if !entries.is_empty() {
                groups.push(TileGroup {
                    title: title.to_string(),
                    title_suffix: OBJECT_NOTE.to_string(),
                    entries,
                    ..Default::default()
                });
            }
        }
    }
    if groups.is_empty() {
        ui.label("No sprites match.");
        return;
    }

    let mut selected = state.selected.as_ref().and_then(|now| tiles.iter().position(|tile| tile == now));
    let before = selected;
    let mut many: HashSet<usize> = selected.into_iter().collect();
    let mut loads = 0;
    let mut grid = std::mem::take(&mut state.grid);
    tile_grid(
        ui,
        options.icon_size,
        options.font_size,
        options.category_font_size,
        &groups,
        true,
        TileSelection {
            gsel: &mut grid,
            selected: &mut selected,
            selected_many: &mut many,
        },
        &mut |ui, entry, metrics, is_selected| match &tiles[entry.id] {
            Selected::Sprite(key) => {
                let texture = visible_texture(store, &key.0, &mut loads, metrics, ui);
                let cell = sprites::cell(store.sheets(), key).cloned().unwrap_or_default();
                let response = match &texture {
                    Some(texture) => sprite_tile(ui, texture, &cell, metrics),
                    None => placeholder_tile(ui, metrics.icon_size),
                };
                wrapped_label_styled(
                    ui,
                    &entry.display_name,
                    metrics.font_size,
                    is_selected,
                    changed.contains(&entry.id),
                );
                if entry.extra_lines > 0 {
                    let count = format!("{}x", state.count(key));
                    ui.vertical_centered(|ui| ui.colored_label(Color32::GRAY, count));
                }
                response.on_hover_text(format!("{} {}, {}x{}", key.0, key.1, cell.width, cell.height))
            }
            Selected::Object(index) => {
                let texture = objects.as_mut().and_then(|objects| {
                    let def = &objects.monsters[*index];
                    if def.texture.is_empty() || !tile_visible(ui, metrics) {
                        return None;
                    }
                    objects.textures.get_or_assemble(ui.ctx(), &def.def, &def.texture)
                });
                monster_tile_styled(ui, texture.as_ref(), &entry.display_name, metrics, is_selected, None, false)
            }
        },
    );
    state.grid = grid;
    if selected != before {
        state.selected = selected.map(|id| tiles[id].clone());
    }
}

fn tile_visible(ui: &Ui, metrics: &GridMetrics) -> bool {
    ui.is_rect_visible(Rect::from_min_size(ui.next_widget_position(), Vec2::splat(metrics.icon_size)))
}

/// The sheet's texture if the next tile is on screen. Missing ones load a few per frame.
fn visible_texture(
    store: &mut dyn SpriteStore,
    sheet: &str,
    loads: &mut usize,
    metrics: &GridMetrics,
    ui: &Ui,
) -> Option<TextureHandle> {
    if !tile_visible(ui, metrics) {
        return None;
    }
    if let Some(texture) = store.texture(sheet) {
        return Some(texture);
    }
    if store.map_editor().missing_textures.contains(sheet) {
        return None;
    }
    if *loads >= TEXTURE_LOADS_PER_FRAME {
        ui.ctx().request_repaint();
        return None;
    }
    *loads += 1;
    store.load_texture(ui.ctx(), sheet)
}

/// A tile framed like [`placeholder_tile`], with the sprite in it.
fn sprite_tile(ui: &mut Ui, texture: &TextureHandle, cell: &SpriteCell, metrics: &GridMetrics) -> egui::Response {
    let size = vec2(metrics.icon_size + metrics.pad_x, metrics.icon_size + metrics.pad_y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    ui.painter().rect_filled(rect, 2.0, ui.style().interact(&response).weak_bg_fill);
    paint_sprite(ui, texture, cell, Rect::from_center_size(rect.center(), Vec2::splat(metrics.icon_size)));
    response
}

/// Draw a sprite as large as fits in `area`. Returns the rectangle it covers.
fn paint_sprite(ui: &Ui, texture: &TextureHandle, cell: &SpriteCell, area: Rect) -> Rect {
    let size = vec2(cell.width.max(1) as f32, cell.height.max(1) as f32);
    let scale = (area.width() / size.x).min(area.height() / size.y).min(4.0);
    let rect = Rect::from_center_size(area.center(), size * scale);
    let sheet = texture.size_vec2();
    let uv = Rect::from_min_size(
        pos2(cell.x as f32 / sheet.x, cell.y as f32 / sheet.y),
        vec2(size.x / sheet.x, size.y / sheet.y),
    );
    ui.painter().with_clip_rect(ui.clip_rect().intersect(area)).image(texture.id(), rect, uv, Color32::WHITE);
    rect
}

fn show_object(def: &MonsterDef, options: &Options, ui: &mut Ui) -> Option<Request> {
    ui.heading(object_title(def, options.language));
    ui.label(format!("Texture: {}", def.texture));
    ui.label(format!("Animation: {}", def.def));
    ui.label("Edit this object in the Textures and Animations tabs.");
    ui.label("To place it, use the Entities layer in the Map tab.");
    let open = ui
        .add_enabled(!def.texture.is_empty(), egui::Button::new("Show in Textures"))
        .clicked();
    open.then(|| Request::OpenTexture(def.texture.clone()))
}

fn show_sprite(
    state: &mut MapSpritesTab,
    store: &mut dyn SpriteStore,
    key: &SpriteKey,
    options: &Options,
    ui: &mut Ui,
) -> Option<Request> {
    let Some(cell) = sprites::cell(store.sheets(), key).cloned() else {
        state.selected = None;
        return None;
    };
    let own = sprites::is_own(store, &key.0);
    let kind = store.sheets().get(&key.0).map_or(MAP_SHEET, |sheet| sheet.kind);
    let mut edited = cell.clone();
    let mut request = None;

    if own {
        ui.horizontal(|ui| {
            ui.label("Name:");
            ui.text_edit_singleline(&mut edited.name);
        });
    } else {
        ui.heading(if cell.name.is_empty() { "Unnamed sprite" } else { &cell.name });
    }
    ui.label(format!("{} {}, {}x{}", key.0, key.1, cell.width, cell.height));
    let used = state.count(key);
    if state.usage.is_some() {
        ui.label(format!("Used {used} times on the open map"));
    }
    let game_use = sprites::game_use(store.game(), store.sheets(), key);
    if let Some(note) = game_use {
        ui.colored_label(Color32::YELLOW, note);
    }
    if kind != BREAKABLE_SHEET && !own {
        ui.label("A change shows everywhere this sprite is used. Make a copy to change only some of them.");
    }

    show_preview(store, &key.0, &mut edited, ui);
    ui.horizontal(|ui| {
        ui.label("Pivot:");
        let (mut x, mut y) = (edited.origin_x - cell.x as f32, edited.origin_y - cell.y as f32);
        ui.add(egui::DragValue::new(&mut x).speed(0.5).prefix("x "));
        ui.add(egui::DragValue::new(&mut y).speed(0.5).prefix("y "));
        if ui.small_button("Center").clicked() {
            (x, y) = (cell.width as f32 / 2.0, cell.height as f32 / 2.0);
        }
        if ui.small_button("Bottom").clicked() {
            (x, y) = (cell.width as f32 / 2.0, cell.height as f32);
        }
        (edited.origin_x, edited.origin_y) = (cell.x as f32 + x, cell.y as f32 + y);
    });
    ui.small("The pivot is the point the map places and rotates the sprite by.");

    if own && kind == MAP_SHEET {
        let now = store.effect(&key.0, key.1);
        let mut chosen = now.clone();
        egui::ComboBox::from_label("Effect")
            .selected_text(now.as_deref().unwrap_or("None"))
            .height(400.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, "None");
                for effect in store.effects() {
                    ui.selectable_value(&mut chosen, Some(effect.clone()), effect);
                }
            });
        if chosen != now {
            store.set_effect(&key.0, key.1, chosen.as_deref());
        }
    }
    if store.effect(&key.0, key.1).is_some_and(|effect| sprites::needs_mid_layer(store.game(), &effect)) {
        ui.label("The fire or water only shows on the layers 5 Outside mid and 15 Inside mid.");
    }
    if edited != cell {
        store.set_cell(&key.0, key.1, &edited);
    }

    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Place on map")
            .on_hover_text("Pick this sprite in the Map tab.\nShift+click the map there to place it.")
            .clicked()
        {
            request = Some(Request::Place(key.clone()));
        }
        if ui
            .button("Replace image")
            .on_hover_text("The new image can have another size.")
            .clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "gif", "tga"])
                .pick_file()
        {
            let result = image::open(&path)
                .map_err(|error| format!("{}: {error}", path.display()))
                .and_then(|image| sprites::replace_image(store, key, &image.to_rgba8()));
            state.report(result.map(|()| "Replaced the image".to_string()));
        }
        if ui
            .button("Open in editor")
            .on_hover_text("Edit only this sprite. Each save shows up here.\nPick the program in Settings.")
            .clicked()
        {
            let result = state.open.export(store, key).and_then(|path| {
                crate::sheet_edit::launch_editor(&path, &options.external_editor)?;
                Ok(format!("Opened {}", path.display()))
            });
            state.report(result);
        }
        if ui
            .add_enabled(game_use.is_none(), egui::Button::new("Make a copy"))
            .on_hover_text("Add a separate sprite with this image, pivot and effect to the preset.")
            .clicked()
        {
            match sprites::copy_sprite(store, key) {
                Ok(copy) => {
                    state.status = format!("Copied to {} {}", copy.0, copy.1);
                    state.selected = Some(Selected::Sprite(copy));
                }
                Err(error) => state.report(Err(error)),
            }
        }
        if own {
            if ui
                .add_enabled(used == 0, egui::Button::new("Delete"))
                .on_disabled_hover_text("The open map uses this sprite. Remove it there first.")
                .clicked()
            {
                let open_map = store.map_editor().file.as_ref().map(|file| file.working_path());
                // Without a loaded map its saved file is checked instead.
                let open_map = open_map.filter(|_| state.usage.is_some());
                let result = sprites::saved_maps_using(store, key, open_map.as_deref()).and_then(|maps| {
                    if !maps.is_empty() {
                        return Err(format!("These maps still use the sprite: {}", maps.join(", ")));
                    }
                    sprites::delete_sprite(store, key)
                });
                if result.is_ok() {
                    state.open.forget(key);
                    state.selected = None;
                }
                state.report(result.map(|()| "Deleted the sprite".to_string()));
            }
        } else {
            let changed = state.changed.contains(store, &key.0, key.1);
            if ui
                .add_enabled(changed, egui::Button::new("Reset"))
                .on_hover_text("Bring back the game's image and pivot.")
                .clicked()
            {
                let result = sprites::reset_sprite(store, key);
                state.open.forget(key);
                state.report(result.map(|()| "Reset the sprite".to_string()));
            }
        }
    });
    request
}

/// The sprite with its pivot. Click or drag to move the pivot.
fn show_preview(store: &mut dyn SpriteStore, sheet: &str, cell: &mut SpriteCell, ui: &mut Ui) {
    let (area, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_HEIGHT), Sense::click_and_drag());
    ui.painter().rect_filled(area, 2.0, ui.visuals().extreme_bg_color);
    let texture = store.texture(sheet).or_else(|| store.load_texture(ui.ctx(), sheet));
    let Some(texture) = texture else {
        ui.painter().text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            "The sheet image is missing.",
            egui::FontId::proportional(13.0),
            Color32::YELLOW,
        );
        return;
    };
    let drawn = paint_sprite(ui, &texture, cell, area.shrink(12.0));
    let scale = drawn.width() / cell.width.max(1) as f32;
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
    {
        let at = ((pointer - drawn.min) / scale).round();
        (cell.origin_x, cell.origin_y) = (cell.x as f32 + at.x, cell.y as f32 + at.y);
    }
    let pivot = drawn.min + vec2(cell.origin_x - cell.x as f32, cell.origin_y - cell.y as f32) * scale;
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_stroke(drawn, 0.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Outside);
    for (width, color) in [(3.0, Color32::BLACK), (1.0, Color32::YELLOW)] {
        let stroke = Stroke::new(width, color);
        painter.line_segment([pivot - vec2(8.0, 0.0), pivot + vec2(8.0, 0.0)], stroke);
        painter.line_segment([pivot - vec2(0.0, 8.0), pivot + vec2(0.0, 8.0)], stroke);
    }
}
