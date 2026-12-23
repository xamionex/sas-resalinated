//! Map tab: layers, sprite segs, entities, collision and area painting and sequence recording.
//! Both games use it, see `map_sas2.rs` for the Salt and Sacrifice side.

use crate::anim_history::ui_history_signature;
use crate::map_editor::{
    EditKind, LAYER_INFO, MapEditor, MapFile, MapOverlay, MapTool, begin_recording, cell_height,
    collision_count, collision_name, delete_object, draw_order, duplicate_object, fill_rect, finish_recording,
    flag_pairs, is_underground, layer_depth, move_object, paint_cells, parallax_scale, read_map_file, record_node,
    validate_map,
};
use crate::sas1_resalinated::Sas1State;
use crate::tabs::transform::{BoxFrame, Grip, KEYS_HINT, Placement, Rules, drive};
use eframe::egui;
use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle,
    TextureId, Ui, Vec2, pos2, vec2,
};
use sas_parser::Game;
use sas_parser::sas1::map::{
    CELL_WIDTH, ENTITY_LAYER, LAYER_COUNT, MapEntity, MapSeg, MapSequence, Sas1Map,
    SegFlags, SequenceState,
};
use sas_parser::sas1::texture_sheet::{SpriteCell, TextureSheetCatalog};
use std::collections::{HashMap, HashSet};

/// Mark the map changed. A macro so it only borrows the two fields while `map` is borrowed.
macro_rules! touch {
    ($editor:expr) => {{
        $editor.dirty = true;
        $editor.revision = crate::map_editor::next_revision();
    }};
}

/// Sheet images loaded per frame, so panning into new areas does not stall the UI.
const TEXTURE_LOADS_PER_FRAME: usize = 2;
/// Area ids listed in the area brush palette, as many as the game's own maps use.
fn area_count(game: Game) -> u8 {
    match game {
        Game::Sas1 => 27,
        Game::Sas2 => 39,
    }
}

fn code_color(code: u8, area: bool) -> Color32 {
    if code == 0 {
        return Color32::TRANSPARENT;
    }
    if !area && code == 1 {
        return Color32::from_rgb(235, 235, 235);
    }
    let hue = (code as f32 * 0.618_034).fract();
    let rgb = egui::ecolor::Hsva::new(hue, 0.75, 0.95, 1.0).to_srgb();
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn grid_image(map: &Sas1Map, area: bool, x0: i32, y0: i32, x1: i32, y1: i32) -> egui::ColorImage {
    let width = (x1 - x0 + 1).max(0) as usize;
    let height = (y1 - y0 + 1).max(0) as usize;
    let grid = if area { &map.area } else { &map.collision };
    let mut pixels = Vec::with_capacity(width * height);
    for y in y0..=y1 {
        for x in x0..=x1 {
            pixels.push(code_color(grid[(x * map.y_units + y) as usize], area));
        }
    }
    egui::ColorImage::new([width, height], pixels)
}

/// Seg corners relative to its location, before rotation: the cell origin sits at `loc`.
fn seg_local_corners(cell: &SpriteCell, seg: &MapSeg) -> [Vec2; 4] {
    // A mirrored sprite keeps its place and measures the origin from its right edge.
    let origin_x = if seg.flip != 0 {
        (cell.x + cell.width) as f32 - cell.origin_x
    } else {
        cell.origin_x - cell.x as f32
    } * seg.scale_x;
    let origin_y = (cell.origin_y - cell.y as f32) * seg.scale_y;
    let width = cell.width as f32 * seg.scale_x;
    let height = cell.height as f32 * seg.scale_y;
    [
        vec2(-origin_x, -origin_y),
        vec2(width - origin_x, -origin_y),
        vec2(width - origin_x, height - origin_y),
        vec2(-origin_x, height - origin_y),
    ]
}

fn seg_cell<'a>(sheets: &'a TextureSheetCatalog, seg: &MapSeg) -> Option<&'a SpriteCell> {
    let sheet = sheets.get(&seg.texture).or_else(|| sheets.sheets.first())?;
    sheet.cells.get(usize::try_from(seg.idx).ok()?)?.as_ref()
}

/// The seg's box on screen. A seg whose cell is missing has no size.
fn seg_frame(view: &View, sheets: &TextureSheetCatalog, seg: &MapSeg, layer: usize) -> BoxFrame {
    let pivot = view.to_screen(vec2(seg.loc_x, seg.loc_y), layer);
    let Some(cell) = seg_cell(sheets, seg) else {
        return BoxFrame::point(pivot);
    };
    let scale = view.zoom * view.layer_scale(layer);
    let corners = seg_local_corners(cell, seg);
    BoxFrame {
        pivot,
        rotation: seg.rotation,
        min: corners[0] * scale,
        max: corners[2] * scale,
    }
}

fn rotate(v: Vec2, rotation: f32) -> Vec2 {
    let (sin, cos) = rotation.sin_cos();
    vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

fn point_in_seg(sheets: &TextureSheetCatalog, seg: &MapSeg, world: Vec2) -> bool {
    let Some(cell) = seg_cell(sheets, seg) else {
        return (world - vec2(seg.loc_x, seg.loc_y)).length() < 24.0;
    };
    let local = rotate(world - vec2(seg.loc_x, seg.loc_y), -seg.rotation);
    let corners = seg_local_corners(cell, seg);
    let (min_x, max_x) = corners
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), c| {
            (lo.min(c.x), hi.max(c.x))
        });
    let (min_y, max_y) = corners
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), c| {
            (lo.min(c.y), hi.max(c.y))
        });
    local.x >= min_x && local.x <= max_x && local.y >= min_y && local.y <= max_y
}

/// Sidebar height kept for the brush or palette section before the layer list starts scrolling.
const MAP_TOOL_SECTION_HEIGHT: f32 = 260.0;

/// Scroll list that takes the sidebar height left above the footer drawn by `footer`.
/// The footer height is measured each frame, so wrapped buttons never push content off the panel.
fn list_with_footer(
    ui: &mut Ui,
    id: &'static str,
    list: impl FnOnce(&mut Ui),
    footer: impl FnOnce(&mut Ui),
) {
    let footer_id = egui::Id::new((id, "footer_height"));
    let known: f32 = ui
        .data(|data| data.get_temp(footer_id))
        .unwrap_or(ui.spacing().interact_size.y * 2.0);
    let height = (ui.available_height() - known - ui.spacing().item_spacing.y).max(24.0);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .min_scrolled_height(24.0)
        .auto_shrink([false, true])
        .show(ui, list);
    let measured = ui.scope(footer).response.rect.height();
    if (measured - known).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(footer_id, measured));
        ui.ctx().request_repaint();
    }
}

/// Canvas text on a dark badge in the style of the icon count badges, wrapped to `max_width`.
/// `anchor` is the badge's left top corner, or its left bottom corner when `bottom` is set.
pub(crate) fn paint_canvas_badge(
    painter: &egui::Painter,
    anchor: Pos2,
    bottom: bool,
    text: String,
    color: Color32,
    max_width: f32,
) -> Rect {
    let pad = vec2(6.0, 3.0);
    let wrap = (max_width - pad.x * 2.0).max(40.0);
    let galley = painter.layout(text, FontId::proportional(13.0), color, wrap);
    let size = galley.size() + pad * 2.0;
    let min = if bottom {
        anchor - vec2(0.0, size.y)
    } else {
        anchor
    };
    let rect = Rect::from_min_size(min, size);
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(180));
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, Color32::from_gray(120)),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, color);
    rect
}

/// World and screen mapping for one canvas frame.
#[derive(Clone, Copy)]
struct View {
    rect: Rect,
    center: Vec2,
    zoom: f32,
    parallax: bool,
    game: Game,
}

impl View {
    fn layer_scale(&self, layer: usize) -> f32 {
        if self.parallax {
            parallax_scale(layer_depth(self.game, layer))
        } else {
            1.0
        }
    }

    fn to_screen(&self, world: Vec2, layer: usize) -> Pos2 {
        self.rect.center() + (world - self.center) * self.zoom * self.layer_scale(layer)
    }

    fn to_world(&self, screen: Pos2, layer: usize) -> Vec2 {
        (screen - self.rect.center()) / (self.zoom * self.layer_scale(layer)) + self.center
    }

    fn cell_at(&self, screen: Pos2) -> (i32, i32) {
        let world = self.to_world(screen, ENTITY_LAYER);
        (
            (world.x / CELL_WIDTH).floor() as i32,
            (world.y / cell_height(self.game)).floor() as i32,
        )
    }
}

/// Objects of a layer under the pointer, topmost first.
fn objects_at(
    map: &Sas1Map,
    sheets: &TextureSheetCatalog,
    layer: usize,
    view: &View,
    screen: Pos2,
) -> Vec<usize> {
    let world = view.to_world(screen, layer);
    if layer == ENTITY_LAYER {
        let radius = 28.0 / (view.zoom * view.layer_scale(layer));
        return map
            .entities
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, entity)| {
                (world - vec2(entity.loc_x, entity.loc_y - 40.0)).length() <= radius.max(40.0)
            })
            .map(|(index, _)| index)
            .collect();
    }
    map.layers[layer]
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, seg)| point_in_seg(sheets, seg, world))
        .map(|(index, _)| index)
        .collect()
}

/// What a press selects and what a click moves on to, from the objects under the pointer.
/// A selected object stays selected on press, so it can be dragged from below others.
fn pick_object(
    hits: &[(usize, usize)],
    current: Option<(usize, usize)>,
) -> (Option<(usize, usize)>, Option<(usize, usize)>) {
    match hits.iter().position(|hit| Some(*hit) == current) {
        Some(at) => (current, Some(hits[(at + 1) % hits.len()])),
        None => (hits.first().copied(), None),
    }
}

fn sync_flags(game: Game, sheets: Option<&TextureSheetCatalog>, seg: &mut MapSeg) {
    let Some(sheets) = sheets else { return };
    if let Ok(needs) = flag_pairs(game, sheets, &seg.texture, seg.idx) {
        seg.flags.resize(needs, SegFlags::default());
    }
}

/// The map tab of either game, borrowing what it needs from the app.
pub struct MapTab<'a> {
    pub map_editor: &'a mut MapEditor,
    pub sheet_textures: &'a mut HashMap<String, TextureHandle>,
    pub load_sheet: &'a dyn Fn(&str) -> Option<image::RgbaImage>,
    pub monsters: &'a dyn Fn() -> Vec<String>,
    /// Sprites drawn per frame before the canvas asks the user to zoom in. 0 has no limit.
    pub max_sprites: usize,
}

impl Sas1State {
    pub fn show_map(&mut self, ui: &mut Ui, ctx: &egui::Context, max_sprites: usize) {
        let Some(root) = self.root.clone() else {
            crate::tabs::utils::not_loaded(ui, "Set the Salt and Sanctuary game folder to edit the map.");
            return;
        };
        let Some(sheets) = self.sheets.as_ref() else {
            ui.label("Texture sheets are not loaded.");
            return;
        };
        self.map_editor.opened(ctx);
        let monsters = &self.monsters;
        MapTab {
            map_editor: &mut self.map_editor,
            sheet_textures: &mut self.sheet_textures,
            load_sheet: &|name| crate::sas1_resalinated::sheet_image(&root, name),
            monsters: &|| {
                monsters
                    .iter()
                    .flat_map(|catalog| &catalog.monsters)
                    .map(|monster| monster.name.clone())
                    .collect()
            },
            max_sprites,
        }
        .show(
            ui,
            ctx,
            MapFile::Sas1 {
                root: root.clone(),
                classic: self.classic,
            },
            sheets,
        );
    }
}

impl MapTab<'_> {
    pub fn show(&mut self, ui: &mut Ui, ctx: &egui::Context, file: MapFile, sheets: &TextureSheetCatalog) {
        if self.map_editor.file.as_ref() != Some(&file) {
            self.map_editor.load(file, sheets);
        }

        if !ctx.text_edit_focused() {
            let ctrl = ctx.input(|input| input.modifiers.ctrl || input.modifiers.command);
            let shift = ctx.input(|input| input.modifiers.shift);
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Z)) {
                self.map_undo(shift);
            } else if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Y)) {
                self.map_undo(true);
            }
            if ctx.input(|input| input.key_pressed(egui::Key::Delete)) {
                self.map_delete_selected();
            }
        }

        egui::Panel::top("sas1_map_toolbar")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .show(ui, |ui| self.show_map_toolbar(ui, sheets));

        if self.map_editor.map.is_none() {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.label("No map loaded.");
            });
            return;
        }

        egui::Panel::left("sas1_map_left")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(270.0)
            .min_size(220.0)
            .show(ui, |ui| self.show_map_left(ui, sheets));
        egui::Panel::right("sas1_map_inspector")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(340.0)
            .min_size(280.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("sas1_map_inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.show_map_inspector(ui, sheets));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(0)))
            .show(ui, |ui| self.show_map_canvas(ui, ctx, sheets));

        let pointer_down = ctx.input(|input| input.pointer.any_down());
        if !pointer_down && ui_history_signature(ctx).focused == 0 {
            self.map_editor.history.end_edit();
        }
        if !pointer_down && self.map_editor.issues_revision != self.map_editor.revision {
            let monsters: HashSet<String> = (self.monsters)().into_iter().collect();
            if let Some(map) = self.map_editor.map.as_ref() {
                self.map_editor.issues =
                    validate_map(self.map_editor.game(), map, Some(sheets), &monsters);
            }
            self.map_editor.issues_revision = self.map_editor.revision;
        }
    }

    fn map_undo(&mut self, redo: bool) {
        let editor = &mut self.map_editor;
        let Some(map) = editor.map.as_mut() else {
            return;
        };
        let done = if redo {
            editor.history.redo(map)
        } else {
            editor.history.undo(map)
        };
        if done {
            editor.selected = None;
            editor.handles.clear();
            editor.recording = None;
            editor.overlay_dirty = true;
            touch!(editor);
            editor.status = if redo {
                "Redid map edit"
            } else {
                "Undid map edit"
            }
            .into();
        }
    }

    fn map_delete_selected(&mut self) {
        let editor = &mut self.map_editor;
        let (Some(map), Some(index)) = (editor.map.as_mut(), editor.selected) else {
            return;
        };
        if editor.recording.is_some() {
            editor.status = "Finish recording before removing objects.".into();
            return;
        }
        editor.history.checkpoint(map, EditKind::Objects);
        if delete_object(map, editor.selected_layer, index) {
            editor.selected = None;
            editor.history.end_edit();
            touch!(editor);
        }
    }

    fn show_map_toolbar(&mut self, ui: &mut Ui, sheets: &TextureSheetCatalog) {
        let Some(file) = self.map_editor.file.clone() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Map ({})", file.label()));
            ui.separator();
            let editor = &self.map_editor;
            let (can_undo, can_redo) = (editor.history.can_undo(), editor.history.can_redo());
            if ui
                .add_enabled(can_undo, egui::Button::new("Undo"))
                .on_hover_text("Undo map edit (Ctrl+Z)")
                .clicked()
            {
                self.map_undo(false);
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("Redo"))
                .on_hover_text("Redo map edit (Ctrl+Y or Ctrl+Shift+Z)")
                .clicked()
            {
                self.map_undo(true);
            }
            ui.separator();
            let editor = &mut self.map_editor;
            if ui.button("Frame map").clicked() {
                editor.frame_requested = true;
            }
            if ui.button("Zoom -").clicked() {
                editor.zoom = (editor.zoom / 1.25).clamp(0.005, 8.0);
            }
            if ui.button("Zoom +").clicked() {
                editor.zoom = (editor.zoom * 1.25).clamp(0.005, 8.0);
            }
            ui.checkbox(&mut editor.parallax, "Parallax").on_hover_text(
                "Scale back and fore layers around the view center like the game camera",
            );
            ui.checkbox(&mut editor.underground, "Show underground view")
                .on_hover_text("Draw the inside layers (11 to 18) in front. Off draws the outside layers (0 to 10) in front.");
            ui.checkbox(&mut editor.dim_other_view, "Dim other view")
                .on_hover_text("Dim the outside layers in the underground view, and the inside layers in the outside view");
            ui.end_row();
            ui.label("Tool:");
            ui.selectable_value(&mut editor.tool, MapTool::Select, "Select");
            // Picking a paint tool also shows its grid, so strokes are visible.
            if ui
                .selectable_value(&mut editor.tool, MapTool::Collision, "Collision")
                .clicked()
            {
                editor.overlay = MapOverlay::Collision;
            }
            if ui
                .selectable_value(&mut editor.tool, MapTool::Area, "Area")
                .clicked()
            {
                editor.overlay = MapOverlay::Area;
            }
            ui.separator();
            ui.label("Overlay:");
            egui::ComboBox::from_id_salt("sas1_map_overlay")
                .selected_text(match editor.overlay {
                    MapOverlay::None => "None",
                    MapOverlay::Collision => "Collision",
                    MapOverlay::Area => "Area",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut editor.overlay, MapOverlay::None, "None");
                    ui.selectable_value(&mut editor.overlay, MapOverlay::Collision, "Collision");
                    ui.selectable_value(&mut editor.overlay, MapOverlay::Area, "Area");
                });
            ui.add(egui::Slider::new(&mut editor.overlay_alpha, 0.05..=1.0).text("alpha"));
            ui.separator();
            if ui
                .button("Reload")
                .on_hover_text(
                    "Reload the working override or the game map, dropping unsaved edits",
                )
                .clicked()
            {
                editor.load(file.clone(), sheets);
            }
            if ui
                .button("Revert to game map")
                .on_hover_text(
                    "Delete the working override map; the preset save then stores no map",
                )
                .clicked()
            {
                editor.revert_to_game(sheets);
            }
            if editor.dirty {
                ui.colored_label(Color32::YELLOW, "Modified (saved with the preset)");
            } else if file.working_path().exists() {
                ui.colored_label(Color32::LIGHT_GREEN, "Preset map override");
            }
        });
        if !self.map_editor.status.is_empty() {
            let color = if self.map_editor.status.starts_with("Failed") {
                Color32::RED
            } else {
                Color32::LIGHT_BLUE
            };
            ui.colored_label(color, &self.map_editor.status);
        }
    }

    fn show_map_left(&mut self, ui: &mut Ui, sheets: &TextureSheetCatalog) {
        let editor = &mut self.map_editor;
        let game = editor.game();
        let Some(map) = editor.map.as_ref() else {
            return;
        };
        ui.heading("Layers");
        ui.checkbox(
            &mut editor.dim_other_layers,
            "Dim layers other than the selected one",
        );
        let counts: Vec<usize> = (0..LAYER_COUNT)
            .map(|layer| {
                if layer == ENTITY_LAYER {
                    map.entities.len()
                } else {
                    map.layers[layer].len()
                }
            })
            .collect();
        // Short windows scroll the layers beside the tool list instead of nesting scroll areas.
        let available = ui.available_height();
        let layers_height = (available - MAP_TOOL_SECTION_HEIGHT).max(available * 0.5);
        egui::ScrollArea::vertical()
            .id_salt("sas1_map_layers")
            .max_height(layers_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (layer, (name, _)) in LAYER_INFO.iter().enumerate() {
                    let depth = layer_depth(game, layer);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut editor.layer_visible[layer], "");
                        let label = format!("{layer} {name}  d{depth}  ({})", counts[layer]);
                        if ui
                            .selectable_label(editor.selected_layer == layer, label)
                            .clicked()
                            && editor.selected_layer != layer
                        {
                            editor.selected_layer = layer;
                            editor.selected = None;
                            editor.tool = MapTool::Select;
                        }
                    });
                }
            });
        ui.horizontal(|ui| {
            if ui.small_button("Show all").clicked() {
                editor.layer_visible = [true; LAYER_COUNT];
            }
            if ui.small_button("Only selected").clicked() {
                editor.layer_visible = [false; LAYER_COUNT];
                editor.layer_visible[editor.selected_layer] = true;
            }
        });
        ui.separator();
        match editor.tool {
            MapTool::Collision | MapTool::Area => self.show_map_brush(ui),
            MapTool::Select if editor.selected_layer == ENTITY_LAYER => {
                self.show_map_monster_palette(ui)
            }
            MapTool::Select => self.show_map_sprite_palette(ui, sheets),
        }
    }

    fn show_map_brush(&mut self, ui: &mut Ui) {
        let editor = &mut self.map_editor;
        let area = editor.tool == MapTool::Area;
        let game = editor.game();
        ui.heading(if area {
            "Area brush"
        } else {
            "Collision brush"
        });
        ui.small("Left drag paints, right drag clears to 0. Rectangle mode fills the dragged box.");
        ui.horizontal(|ui| {
            ui.label("Radius");
            ui.add(egui::DragValue::new(&mut editor.brush_radius).range(0..=20));
            ui.checkbox(&mut editor.rect_mode, "Rectangle");
        });
        let mut brush_value = editor.brush_value;
        let mut other_code = editor.brush_value;
        list_with_footer(
            ui,
            "sas1_map_brush_list",
            |ui| {
                let count = if area {
                    area_count(game)
                } else {
                    collision_count(game)
                };
                for code in 0..count {
                    let label = if area {
                        format!("area {code}")
                    } else {
                        format!("{code} {}", collision_name(game, code))
                    };
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, code_color(code, area));
                        ui.painter().rect_stroke(
                            rect,
                            2.0,
                            Stroke::new(1.0, Color32::GRAY),
                            StrokeKind::Inside,
                        );
                        ui.selectable_value(&mut brush_value, code, label);
                    });
                }
            },
            |ui| {
                ui.horizontal(|ui| {
                    ui.label("Other code");
                    ui.add(egui::DragValue::new(&mut other_code));
                });
            },
        );
        editor.brush_value = if other_code != editor.brush_value {
            other_code
        } else {
            brush_value
        };
    }

    fn show_map_sprite_palette(&mut self, ui: &mut Ui, sheets: &TextureSheetCatalog) {
        let editor = &mut self.map_editor;
        ui.heading("Sprite palette");
        let map_sheets: Vec<&str> = sheets
            .sheets
            .iter()
            .filter(|sheet| sheet.kind == 2 || sheet.kind == 3)
            .map(|sheet| sheet.name.as_str())
            .collect();
        egui::ComboBox::from_id_salt("sas1_map_palette_sheet")
            .selected_text(if editor.palette_sheet.is_empty() {
                "- sheet -"
            } else {
                editor.palette_sheet.as_str()
            })
            .height(400.0)
            .show_ui(ui, |ui| {
                for name in &map_sheets {
                    if ui
                        .selectable_label(editor.palette_sheet == *name, *name)
                        .clicked()
                    {
                        editor.palette_sheet = name.to_string();
                        editor.palette_cell = None;
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut editor.palette_search);
        });
        let needle = editor.palette_search.trim().to_lowercase();
        let sheet = sheets.get(&editor.palette_sheet);
        let can_place = editor.palette_cell.is_some()
            && editor.selected_layer < ENTITY_LAYER
            && editor.recording.is_none();
        let has_selection = editor.selected.is_some();
        let mut place = false;
        let mut replace = false;
        list_with_footer(
            ui,
            "sas1_map_palette_cells",
            |ui| {
                let Some(sheet) = sheet else {
                    ui.small("Pick a map sheet (texture types 2 and 3).");
                    return;
                };
                for (index, cell) in sheet.cells.iter().enumerate() {
                    let Some(cell) = cell else { continue };
                    let label = format!("{index} {}  {}x{}", cell.name, cell.width, cell.height);
                    if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                        continue;
                    }
                    if ui
                        .selectable_label(editor.palette_cell == Some(index as i32), label)
                        .clicked()
                    {
                        editor.palette_cell = Some(index as i32);
                    }
                }
            },
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    place = ui
                        .add_enabled(can_place, egui::Button::new("Place at view center"))
                        .clicked();
                    replace = ui
                        .add_enabled(
                            can_place && has_selection,
                            egui::Button::new("Replace selected cell"),
                        )
                        .on_hover_text("Use this sheet cell for the selected seg")
                        .clicked();
                });
                ui.small("Shift+click on the canvas also places the cell at the cursor.");
            },
        );
        if place {
            let center = editor.center;
            self.map_place_seg(center, Some(sheets));
        }
        if replace {
            let editor = &mut self.map_editor;
            let game = editor.game();
            if let (Some(map), Some(index), Some(cell)) =
                (editor.map.as_mut(), editor.selected, editor.palette_cell)
            {
                editor.history.checkpoint(map, EditKind::Objects);
                if let Some(seg) = map.layers[editor.selected_layer].get_mut(index) {
                    seg.texture = editor.palette_sheet.clone();
                    seg.idx = cell;
                    seg.scale_x = 1.0;
                    seg.scale_y = 1.0;
                    sync_flags(game, Some(sheets), seg);
                }
                editor.history.end_edit();
                touch!(editor);
            }
        }
    }

    fn map_place_seg(&mut self, world: Vec2, sheets: Option<&TextureSheetCatalog>) {
        let editor = &mut self.map_editor;
        let game = editor.game();
        let (Some(map), Some(cell)) = (editor.map.as_mut(), editor.palette_cell) else {
            return;
        };
        let layer = editor.selected_layer;
        if layer >= ENTITY_LAYER || editor.recording.is_some() {
            return;
        }
        let mut seg = MapSeg {
            idx: cell,
            loc_x: world.x,
            loc_y: world.y,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            texture: editor.palette_sheet.clone(),
            flip: 0,
            flags: Vec::new(),
        };
        sync_flags(game, sheets, &mut seg);
        // Smash sheets (type 3) store the cell name as the string flag, like MapEdit.
        if let (Some(sheets), Some(flags)) = (sheets, seg.flags.first_mut())
            && let Some(sheet) = sheets.get(&seg.texture)
            && sheet.kind == 3
            && let Some(Some(sprite)) = sheet.cells.get(cell as usize)
        {
            flags.str_flag = sprite.name.clone();
        }
        editor.history.checkpoint(map, EditKind::Objects);
        map.layers[layer].push(seg);
        editor.selected = Some(map.layers[layer].len() - 1);
        editor.history.end_edit();
        touch!(editor);
    }

    fn show_map_monster_palette(&mut self, ui: &mut Ui) {
        let names = (self.monsters)();
        let editor = &mut self.map_editor;
        ui.heading("Monster palette");
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut editor.monster_search);
        });
        let needle = editor.monster_search.trim().to_lowercase();
        let can = !editor.entity_monster.is_empty() && editor.recording.is_none();
        let has_selection = editor.selected.is_some();
        let mut place = false;
        let mut replace = false;
        list_with_footer(
            ui,
            "sas1_map_monsters",
            |ui| {
                for name in &names {
                    if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                        continue;
                    }
                    if ui
                        .selectable_label(editor.entity_monster == *name, name)
                        .clicked()
                    {
                        editor.entity_monster = name.clone();
                    }
                }
            },
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    place = ui
                        .add_enabled(can, egui::Button::new("Place at view center"))
                        .clicked();
                    replace = ui
                        .add_enabled(can && has_selection, egui::Button::new("Set selected"))
                        .clicked();
                });
            },
        );
        let (Some(map), monster) = (editor.map.as_mut(), editor.entity_monster.clone()) else {
            return;
        };
        if place {
            editor.history.checkpoint(map, EditKind::Objects);
            map.entities.push(MapEntity {
                idx: 0,
                loc_x: editor.center.x,
                loc_y: editor.center.y,
                int_flag: 0,
                texture: monster,
                str_flag: String::new(),
            });
            editor.selected = Some(map.entities.len() - 1);
            editor.history.end_edit();
            touch!(editor);
        } else if replace
            && let Some(index) = editor.selected
            && index < map.entities.len()
        {
            editor.history.checkpoint(map, EditKind::Objects);
            map.entities[index].texture = monster;
            editor.history.end_edit();
            touch!(editor);
        }
    }

    fn show_map_inspector(&mut self, ui: &mut Ui, sheets: &TextureSheetCatalog) {
        self.show_map_selection(ui, sheets);
        ui.separator();
        self.show_map_sequences(ui);
        ui.separator();
        self.show_map_file_tools(ui, sheets);
        ui.separator();
        let editor = &mut self.map_editor;
        let errors = editor.issues.iter().filter(|issue| issue.error).count();
        ui.heading(format!(
            "Validation ({} errors, {} warnings)",
            errors,
            editor.issues.len() - errors
        ));
        if editor.issues.is_empty() {
            ui.small("No issues found.");
        }
        for issue in &editor.issues {
            let color = if issue.error {
                Color32::from_rgb(255, 90, 90)
            } else {
                Color32::YELLOW
            };
            ui.add(egui::Label::new(egui::RichText::new(&issue.message).color(color)).wrap());
        }
    }

    fn show_map_selection(&mut self, ui: &mut Ui, sheets: &TextureSheetCatalog) {
        let editor = &mut self.map_editor;
        let game = editor.game();
        let layer = editor.selected_layer;
        let Some(map) = editor.map.as_mut() else {
            return;
        };
        let Some(index) = editor.selected else {
            ui.heading(format!("Layer {layer} {}", LAYER_INFO[layer].0));
            ui.label("Click an object on the selected layer to edit it.");
            return;
        };
        let before = map.clone_object(layer, index);
        let mut changed = false;
        let mut action: Option<&str> = None;
        if layer == ENTITY_LAYER {
            let Some(entity) = map.entities.get_mut(index) else {
                editor.selected = None;
                return;
            };
            ui.heading(format!("Entity {index}"));
            egui::Grid::new("sas1_map_entity")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("monster");
                    changed |= ui.text_edit_singleline(&mut entity.texture).changed();
                    ui.end_row();
                    ui.label("x");
                    changed |= ui.add(egui::DragValue::new(&mut entity.loc_x)).changed();
                    ui.end_row();
                    ui.label("y");
                    changed |= ui.add(egui::DragValue::new(&mut entity.loc_y)).changed();
                    ui.end_row();
                    ui.label("facing");
                    ui.horizontal(|ui| {
                        changed |= ui.selectable_value(&mut entity.int_flag, 0, "0").changed();
                        changed |= ui.selectable_value(&mut entity.int_flag, 1, "1").changed();
                        changed |= ui.add(egui::DragValue::new(&mut entity.int_flag)).changed();
                    });
                    ui.end_row();
                    ui.label("idx");
                    changed |= ui.add(egui::DragValue::new(&mut entity.idx)).changed();
                    ui.end_row();
                });
            ui.label(match game {
                Game::Sas1 => "Script (str flag): npcstyle, boss, flag, trap, deadin, chest, drop, switch, plat ...",
                Game::Sas2 => "Script (str flag): flag, enabledflag, disabledflag, missionshow, missionhide, boss, drop, idle, uptier, lock, zip, candelabra",
            });
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut entity.str_flag)
                        .code_editor()
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                )
                .changed();
        } else {
            let Some(seg) = map.layers[layer].get_mut(index) else {
                editor.selected = None;
                return;
            };
            ui.heading(format!("Layer {layer} seg {index}"));
            egui::Grid::new("sas1_map_seg")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("texture");
                    changed |= ui.text_edit_singleline(&mut seg.texture).changed();
                    ui.end_row();
                    ui.label("cell");
                    changed |= ui.add(egui::DragValue::new(&mut seg.idx)).changed();
                    ui.end_row();
                    ui.label("x");
                    changed |= ui.add(egui::DragValue::new(&mut seg.loc_x)).changed();
                    ui.end_row();
                    ui.label("y");
                    changed |= ui.add(egui::DragValue::new(&mut seg.loc_y)).changed();
                    ui.end_row();
                    ui.label("rotation");
                    changed |= ui
                        .add(egui::DragValue::new(&mut seg.rotation).speed(0.01))
                        .changed();
                    ui.end_row();
                    ui.label("scale x");
                    changed |= ui
                        .add(egui::DragValue::new(&mut seg.scale_x).speed(0.01))
                        .changed();
                    ui.end_row();
                    ui.label("scale y");
                    changed |= ui
                        .add(egui::DragValue::new(&mut seg.scale_y).speed(0.01))
                        .changed();
                    ui.end_row();
                    if game == Game::Sas2 {
                        ui.label("mirrored");
                        let mut mirrored = seg.flip != 0;
                        if ui.checkbox(&mut mirrored, "").changed() {
                            seg.flip = mirrored.into();
                            changed = true;
                        }
                        ui.end_row();
                    }
                });
            if let Some(cell) = seg_cell(sheets, seg) {
                ui.small(format!(
                    "cell '{}' {}x{}",
                    cell.name, cell.width, cell.height
                ));
            } else {
                ui.colored_label(Color32::YELLOW, "Cell not found in the texture sheet.");
            }
            if changed {
                sync_flags(game, Some(sheets), seg);
            }
            if !seg.flags.is_empty() {
                ui.label("Flags (stored for this texture and cell)");
            }
            for flags in &mut seg.flags {
                ui.horizontal(|ui| {
                    ui.label("str");
                    changed |= ui.text_edit_singleline(&mut flags.str_flag).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("int");
                    changed |= ui.add(egui::DragValue::new(&mut flags.int_flag)).changed();
                });
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Rotate 90").clicked() {
                    action = Some("rot+");
                }
                if ui.button("Rotate -90").clicked() {
                    action = Some("rot-");
                }
                if ui.button("Scale x2").clicked() {
                    action = Some("x2");
                }
                if ui.button("Scale x0.5").clicked() {
                    action = Some("x05");
                }
                if ui.button("Mirror").clicked() {
                    action = Some("mirror");
                }
            });
        }
        let len = if layer == ENTITY_LAYER {
            map.entities.len()
        } else {
            map.layers[layer].len()
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button("Duplicate").clicked() {
                action = Some("dup");
            }
            if ui.button("Delete").clicked() {
                action = Some("del");
            }
            if ui
                .add_enabled(index > 0, egui::Button::new("Back"))
                .clicked()
            {
                action = Some("back");
            }
            if ui
                .add_enabled(index > 0, egui::Button::new("Down"))
                .clicked()
            {
                action = Some("down");
            }
            if ui
                .add_enabled(index + 1 < len, egui::Button::new("Up"))
                .clicked()
            {
                action = Some("up");
            }
            if ui
                .add_enabled(index + 1 < len, egui::Button::new("Front"))
                .clicked()
            {
                action = Some("front");
            }
        });
        if ui.button("Frame selection").clicked()
            && let Some(position) = map.object_position(layer, index)
        {
            editor.center = position;
            editor.zoom = editor.zoom.max(0.5);
        }

        if changed {
            // The field edit already happened; record the pre-edit object as the undo state.
            if let Some(before) = before {
                let mut snapshot_map = map.clone_without_grids();
                snapshot_map.restore_object(layer, index, before);
                editor.history.checkpoint(&snapshot_map, EditKind::Objects);
            }
            touch!(editor);
        }
        if let Some(action) = action {
            if editor.recording.is_some()
                && matches!(action, "dup" | "del" | "back" | "down" | "up" | "front")
            {
                editor.status =
                    "Finish recording before adding, removing or reordering objects.".into();
                return;
            }
            editor.history.checkpoint(map, EditKind::Objects);
            let selected = match action {
                "dup" => duplicate_object(map, layer, index),
                "del" => {
                    delete_object(map, layer, index);
                    None
                }
                "back" => move_object(map, layer, index, 0).then_some(0),
                "down" => move_object(map, layer, index, index - 1).then_some(index - 1),
                "up" => move_object(map, layer, index, index + 1).then_some(index + 1),
                "front" => move_object(map, layer, index, len - 1).then_some(len - 1),
                transform => {
                    if let Some(seg) = map.layers.get_mut(layer).and_then(|l| l.get_mut(index)) {
                        match transform {
                            "rot+" => seg.rotation += std::f32::consts::FRAC_PI_2,
                            "rot-" => seg.rotation -= std::f32::consts::FRAC_PI_2,
                            "x2" => {
                                seg.scale_x *= 2.0;
                                seg.scale_y *= 2.0;
                            }
                            "x05" => {
                                seg.scale_x *= 0.5;
                                seg.scale_y *= 0.5;
                            }
                            _ if game == Game::Sas2 => seg.flip = u8::from(seg.flip == 0),
                            _ => seg.scale_x = -seg.scale_x,
                        }
                    }
                    Some(index)
                }
            };
            editor.selected = selected;
            editor.history.end_edit();
            touch!(editor);
        }
    }

    fn show_map_sequences(&mut self, ui: &mut Ui) {
        let editor = &mut self.map_editor;
        let Some(map) = editor.map.as_mut() else {
            return;
        };
        ui.heading("Sequences");
        ui.small("Sequences move segs and swap collision when triggered by name. Each recorded node is an off/on state pair.");
        // Collapsed full list, so the inspector keeps a single scrollbar.
        egui::CollapsingHeader::new(format!("All sequences ({})", map.sequences.len()))
            .id_salt("sas1_map_sequences")
            .default_open(false)
            .show(ui, |ui| {
                for (index, sequence) in map.sequences.iter().enumerate() {
                    let label = format!(
                        "{index} {}  {} node{}",
                        sequence.name,
                        sequence.states.len() / 2,
                        if sequence.states.len() == 2 { "" } else { "s" }
                    );
                    if ui
                        .selectable_label(editor.selected_sequence == Some(index), label)
                        .clicked()
                    {
                        editor.selected_sequence = Some(index);
                    }
                }
            });
        let recording = editor.recording.is_some();
        let mut add = false;
        let mut delete = false;
        ui.horizontal(|ui| {
            add = ui
                .add_enabled(!recording, egui::Button::new("New sequence"))
                .clicked();
            delete = ui
                .add_enabled(
                    !recording && editor.selected_sequence.is_some(),
                    egui::Button::new("Delete"),
                )
                .clicked();
        });
        if add {
            editor.history.checkpoint(map, EditKind::Objects);
            map.sequences.push(MapSequence {
                name: format!("sequence{}", map.sequences.len()),
                states: Vec::new(),
                script: Vec::new(),
            });
            editor.selected_sequence = Some(map.sequences.len() - 1);
            editor.history.end_edit();
            touch!(editor);
        }
        if delete && let Some(index) = editor.selected_sequence {
            editor.history.checkpoint(map, EditKind::Objects);
            map.sequences.remove(index);
            editor.selected_sequence = None;
            editor.history.end_edit();
            touch!(editor);
            return;
        }
        let Some(index) = editor
            .selected_sequence
            .filter(|i| *i < map.sequences.len())
        else {
            return;
        };
        let before = map.sequences[index].clone();
        let mut script = map.sequences[index].script.join("\n");
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("name");
            changed |= ui
                .text_edit_singleline(&mut map.sequences[index].name)
                .changed();
        });
        ui.label("Script lines (isstonedoor, iswooddoor, isladder, setduration N ...)");
        if ui
            .add(
                egui::TextEdit::multiline(&mut script)
                    .code_editor()
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            map.sequences[index].script = script
                .lines()
                .map(str::to_string)
                .filter(|line| !line.is_empty())
                .collect();
            changed = true;
        }
        if changed {
            let mut snapshot_map = map.clone_without_grids();
            snapshot_map.sequences[index] = before;
            editor.history.checkpoint(&snapshot_map, EditKind::Objects);
            touch!(editor);
        }
        ui.horizontal_wrapped(|ui| {
            if !recording {
                if ui
                    .button("Begin recording")
                    .on_hover_text("Move segs and paint collision, then Record node. Finish restores the off state.")
                    .clicked()
                {
                    editor.recording = Some((index, begin_recording(map)));
                    editor.status = format!("Recording '{}'", map.sequences[index].name);
                }
                if ui
                    .add_enabled(
                        !map.sequences[index].states.is_empty(),
                        egui::Button::new("Clear nodes"),
                    )
                    .clicked()
                {
                    editor.history.checkpoint(map, EditKind::Objects);
                    map.sequences[index].states.clear();
                    editor.history.end_edit();
                    touch!(editor);
                }
            } else if let Some((recording_index, baseline)) = editor.recording.as_mut() {
                let recording_index = *recording_index;
                if ui.button("Record node").clicked() {
                    let snapshot = map.clone_without_grids();
                    let mut sequence = map.sequences[recording_index].clone();
                    match record_node(map, &mut sequence, baseline) {
                        Ok(count) => {
                            editor.history.checkpoint(&snapshot, EditKind::Objects);
                            map.sequences[recording_index] = sequence;
                            editor.history.end_edit();
                            touch!(editor);
                            editor.status = format!("Recorded a node with {count} changes.");
                        }
                        Err(error) => editor.status = error,
                    }
                }
                if ui.button("Finish recording").clicked()
                    && let Some((_, baseline)) = editor.recording.take()
                {
                    editor.history.checkpoint(map, EditKind::All);
                    finish_recording(map, baseline);
                    editor.history.end_edit();
                    editor.overlay_dirty = true;
                    touch!(editor);
                    editor.status = "Finished recording; the map is back in the off state.".into();
                }
            }
        });
        if recording {
            ui.colored_label(
                Color32::from_rgb(255, 140, 60),
                "Recording: only move segs and paint collision.",
            );
        }
    }

    fn show_map_file_tools(&mut self, ui: &mut Ui, sheets: &TextureSheetCatalog) {
        let editor = &mut self.map_editor;
        let game = editor.game();
        let Some(map) = editor.map.as_mut() else {
            return;
        };
        ui.heading("Map");
        ui.label(format!(
            "{} x {} cells ({:.0} x {:.0} world units), {} segs, {} entities, {} sequences",
            map.x_units,
            map.y_units,
            map.x_units as f32 * CELL_WIDTH,
            map.y_units as f32 * cell_height(game),
            map.layers.iter().map(Vec::len).sum::<usize>(),
            map.entities.len(),
            map.sequences.len()
        ));
        if !map.trailing.is_empty() {
            ui.small(format!(
                "{} stale bytes after the sequence list (left by MapEdit). The game ignores them.",
                map.trailing.len()
            ));
        }
        ui.horizontal(|ui| {
            ui.label("size");
            ui.add(egui::DragValue::new(&mut editor.new_size.0).range(1..=8000));
            ui.add(egui::DragValue::new(&mut editor.new_size.1).range(1..=8000));
        });
        let recording = editor.recording.is_some();
        let mut resize = false;
        let mut new_map = false;
        ui.horizontal_wrapped(|ui| {
            resize = ui
                .add_enabled(!recording, egui::Button::new("Resize"))
                .on_hover_text("Keep existing cells and segs; new cells start empty")
                .clicked();
            new_map = ui
                .add_enabled(!recording, egui::Button::new("New blank map"))
                .on_hover_text("Replace the map with an empty one of this size; the game still loads it under the same name")
                .clicked();
        });
        if resize {
            editor.history.checkpoint(map, EditKind::Grids);
            map.resize(editor.new_size.0, editor.new_size.1);
            editor.history.end_edit();
            editor.overlay_dirty = true;
            editor.collision_tex = None;
            editor.area_tex = None;
            touch!(editor);
        }
        if new_map {
            let blank = Sas1Map::new_blank(editor.new_size.0, editor.new_size.1);
            editor.set_map(blank, "Created a blank map.".into());
            touch!(editor);
        }
        ui.label("Import .zax");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut editor.import_path)
                    .desired_width(180.0)
                    .hint_text("path to a .zax file"),
            );
            if ui.button("Browse").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Salt map", &["zax"])
                    .pick_file()
            {
                editor.import_path = path.display().to_string();
            }
        });
        if ui
            .add_enabled(
                !recording && !editor.import_path.trim().is_empty(),
                egui::Button::new("Import map"),
            )
            .on_hover_text(
                "Replace the map with the file, for example one from another mod",
            )
            .clicked()
        {
            let path = std::path::PathBuf::from(editor.import_path.trim());
            match read_map_file(game, &path, sheets) {
                Ok(map) => {
                    editor.set_map(map, format!("Imported {}", path.display()));
                    touch!(editor);
                }
                Err(error) => {
                    editor.status = format!("Failed to import {}: {error}", path.display())
                }
            }
        }
    }

    fn show_map_canvas(&mut self, ui: &mut Ui, ctx: &egui::Context, sheets: &TextureSheetCatalog) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 18, 22));
        let game = self.map_editor.game();
        let cell_height = cell_height(game);

        // Frame the whole map once the canvas size is known.
        {
            let editor = &mut self.map_editor;
            let Some(map) = editor.map.as_ref() else {
                return;
            };
            if editor.frame_requested {
                editor.frame_requested = false;
                let width = (map.x_units as f32 * CELL_WIDTH).max(1.0);
                let height = (map.y_units as f32 * cell_height).max(1.0);
                editor.center = vec2(width * 0.5, height * 0.5);
                editor.zoom = ((rect.width() - 20.0) / width)
                    .min((rect.height() - 20.0) / height)
                    .clamp(0.005, 8.0);
            }
        }
        self.map_canvas_input(ui, &response, rect, sheets);
        self.map_update_overlays(ctx);

        let view = View {
            rect,
            center: self.map_editor.center,
            zoom: self.map_editor.zoom,
            parallax: self.map_editor.parallax,
            game,
        };
        let drawn = self.map_draw_segs(&painter, ctx, &view, sheets);
        let editor = &self.map_editor;
        let Some(map) = editor.map.as_ref() else {
            return;
        };

        // Collision or area overlay, always in gameplay space.
        let grid_tex = match editor.overlay {
            MapOverlay::Collision => editor.collision_tex.as_ref(),
            MapOverlay::Area => editor.area_tex.as_ref(),
            MapOverlay::None => None,
        };
        let map_rect = Rect::from_min_max(
            view.to_screen(Vec2::ZERO, ENTITY_LAYER),
            view.to_screen(
                vec2(
                    map.x_units as f32 * CELL_WIDTH,
                    map.y_units as f32 * cell_height,
                ),
                ENTITY_LAYER,
            ),
        );
        if let Some(texture) = grid_tex {
            painter.image(
                texture.id(),
                map_rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::from_white_alpha((editor.overlay_alpha * 255.0) as u8),
            );
        }
        painter.rect_stroke(
            map_rect,
            0.0,
            Stroke::new(1.0, Color32::from_gray(90)),
            StrokeKind::Outside,
        );
        let cell_px = cell_height * view.zoom;
        if cell_px >= 10.0 && editor.tool != MapTool::Select {
            let stroke = Stroke::new(1.0, Color32::from_white_alpha(25));
            let top_left = view.to_world(rect.min, ENTITY_LAYER);
            let bottom_right = view.to_world(rect.max, ENTITY_LAYER);
            let x0 = (top_left.x / CELL_WIDTH).floor().max(0.0) as i32;
            let x1 = ((bottom_right.x / CELL_WIDTH).ceil() as i32).min(map.x_units);
            let y0 = (top_left.y / cell_height).floor().max(0.0) as i32;
            let y1 = ((bottom_right.y / cell_height).ceil() as i32).min(map.y_units);
            for x in x0..=x1 {
                let a = view.to_screen(
                    vec2(x as f32 * CELL_WIDTH, y0 as f32 * cell_height),
                    ENTITY_LAYER,
                );
                let b = view.to_screen(
                    vec2(x as f32 * CELL_WIDTH, y1 as f32 * cell_height),
                    ENTITY_LAYER,
                );
                painter.line_segment([a, b], stroke);
            }
            for y in y0..=y1 {
                let a = view.to_screen(
                    vec2(x0 as f32 * CELL_WIDTH, y as f32 * cell_height),
                    ENTITY_LAYER,
                );
                let b = view.to_screen(
                    vec2(x1 as f32 * CELL_WIDTH, y as f32 * cell_height),
                    ENTITY_LAYER,
                );
                painter.line_segment([a, b], stroke);
            }
        }

        // Entities.
        if editor.layer_visible[ENTITY_LAYER] {
            let font = FontId::proportional(11.0);
            for (index, entity) in map.entities.iter().enumerate() {
                let pos = view.to_screen(vec2(entity.loc_x, entity.loc_y), ENTITY_LAYER);
                if !rect.expand(40.0).contains(pos) {
                    continue;
                }
                let selected =
                    editor.selected_layer == ENTITY_LAYER && editor.selected == Some(index);
                let color = if selected {
                    Color32::from_rgb(80, 230, 120)
                } else {
                    Color32::from_rgb(255, 120, 200)
                };
                if view.zoom < 0.05 && !selected {
                    painter.circle_filled(pos, 1.5, color);
                    continue;
                }
                let head = pos + vec2(0.0, -40.0 * view.zoom);
                painter.line_segment([pos, head], Stroke::new(1.5, color));
                painter.circle_stroke(head, 6.0, Stroke::new(2.0, color));
                let facing = if entity.int_flag == 1 { 1.0 } else { -1.0 };
                painter.line_segment(
                    [head, head + vec2(10.0 * facing, 0.0)],
                    Stroke::new(2.0, color),
                );
                if view.zoom >= 0.15 || selected {
                    painter.text(
                        head + vec2(0.0, -9.0),
                        Align2::CENTER_BOTTOM,
                        &entity.texture,
                        font.clone(),
                        color,
                    );
                }
            }
        }

        // Selected sequence: off (red) and on (green) positions per node.
        if let Some(sequence) = editor
            .selected_sequence
            .and_then(|index| map.sequences.get(index))
        {
            for pair in sequence.states.chunks(2) {
                let [off, on] = pair else { continue };
                for (layer, (a, b)) in off.layers.iter().zip(&on.layers).enumerate() {
                    let (Some(a), Some(b)) = (a, b) else { continue };
                    for (from, to) in a.iter().zip(b) {
                        let p0 = view.to_screen(vec2(from.loc_x, from.loc_y), layer);
                        let p1 = view.to_screen(vec2(to.loc_x, to.loc_y), layer);
                        painter.line_segment(
                            [p0, p1],
                            Stroke::new(1.5, Color32::from_rgb(255, 200, 60)),
                        );
                        painter.circle_filled(p0, 4.0, Color32::from_rgb(230, 70, 70));
                        painter.circle_filled(p1, 4.0, Color32::from_rgb(70, 220, 90));
                    }
                }
                draw_patch(
                    &painter,
                    &view,
                    off,
                    Color32::from_rgba_unmultiplied(230, 70, 70, 90),
                );
                draw_patch(
                    &painter,
                    &view,
                    on,
                    Color32::from_rgba_unmultiplied(70, 220, 90, 90),
                );
            }
        }

        // Selection outline.
        if let Some(index) = editor.selected
            && editor.selected_layer < ENTITY_LAYER
            && let Some(seg) = map.layers[editor.selected_layer].get(index)
        {
            let frame = seg_frame(&view, sheets, seg, editor.selected_layer);
            let anchor = frame.pivot;
            match seg_cell(sheets, seg) {
                Some(_) => {
                    let corners = frame.corners();
                    for edge in 0..4 {
                        painter.line_segment(
                            [corners[edge], corners[(edge + 1) % 4]],
                            Stroke::new(2.0, Color32::from_rgb(80, 230, 120)),
                        );
                    }
                    if editor.tool == MapTool::Select {
                        frame.paint_handles(&painter, Rules::ALL);
                        editor.handles.set_cursor(ui, &response, &frame, Rules::ALL, true);
                    }
                }
                None => {
                    painter.circle_stroke(
                        anchor,
                        10.0,
                        Stroke::new(2.0, Color32::from_rgb(80, 230, 120)),
                    );
                }
            }
            painter.circle_filled(anchor, 3.0, Color32::from_rgb(255, 220, 80));
        }

        // Brush preview and rectangle in paint modes.
        if editor.tool != MapTool::Select
            && let Some(pointer) = response.hover_pos()
        {
            let (cx, cy) = view.cell_at(pointer);
            let (x0, y0, x1, y1) = match (editor.rect_mode, editor.rect_start) {
                (true, Some((sx, sy))) => (sx.min(cx), sy.min(cy), sx.max(cx), sy.max(cy)),
                _ => (
                    cx - editor.brush_radius,
                    cy - editor.brush_radius,
                    cx + editor.brush_radius,
                    cy + editor.brush_radius,
                ),
            };
            let a = view.to_screen(
                vec2(x0 as f32 * CELL_WIDTH, y0 as f32 * cell_height),
                ENTITY_LAYER,
            );
            let b = view.to_screen(
                vec2((x1 + 1) as f32 * CELL_WIDTH, (y1 + 1) as f32 * cell_height),
                ENTITY_LAYER,
            );
            painter.rect_stroke(
                Rect::from_two_pos(a, b),
                0.0,
                Stroke::new(1.5, Color32::YELLOW),
                StrokeKind::Inside,
            );
        }

        // Hints and cursor info.
        let hint = match editor.tool {
            MapTool::Select => {
                format!("Select: click an object on the selected layer (Ctrl+click any visible layer), click again for the one below, drag to move, right drag rotates (Shift scales), Shift+click places the palette cell, middle drag pans, wheel zooms.\nOn the selected seg drag just outside a corner to rotate (Shift snaps), {KEYS_HINT}")
            }
            MapTool::Collision | MapTool::Area => {
                "Paint: left drag paints the brush value, right drag clears to 0, middle drag pans, wheel zooms".to_string()
            }
        };
        let badge_width = rect.width() - 16.0;
        let hint_rect = paint_canvas_badge(
            &painter,
            rect.left_top() + vec2(8.0, 8.0),
            false,
            hint,
            Color32::WHITE,
            badge_width,
        );
        if drawn.1 {
            paint_canvas_badge(
                &painter,
                hint_rect.left_bottom() + vec2(0.0, 4.0),
                false,
                format!(
                    "{} sprites in view, showing the front {}. Zoom in, hide layers or raise the limit in Settings -> Configure -> Display.",
                    drawn.0, self.max_sprites
                ),
                Color32::YELLOW,
                badge_width,
            );
        }
        if let Some(pointer) = response.hover_pos() {
            let world = view.to_world(pointer, ENTITY_LAYER);
            let (cx, cy) = view.cell_at(pointer);
            let mut info = format!(
                "zoom {:.3}  world {:.0},{:.0}  cell {},{}",
                view.zoom, world.x, world.y, cx, cy
            );
            if let Some(index) = map.cell_index(cx, cy) {
                info.push_str(&format!(
                    "  {}  area {}",
                    collision_name(game, map.collision[index]),
                    map.area[index]
                ));
            }
            paint_canvas_badge(
                &painter,
                rect.left_bottom() + vec2(8.0, -8.0),
                true,
                info,
                Color32::WHITE,
                badge_width,
            );
        }
        if self.map_editor.dragging {
            ctx.request_repaint();
        }
    }

    fn map_canvas_input(
        &mut self,
        ui: &mut Ui,
        response: &egui::Response,
        rect: Rect,
        sheets: &TextureSheetCatalog,
    ) {
        let editor = &mut self.map_editor;
        let view = View {
            rect,
            center: editor.center,
            zoom: editor.zoom,
            parallax: editor.parallax,
            game: editor.game(),
        };
        let hovered = response.hovered() || response.is_pointer_button_down_on();
        let pointer = ui.input(|input| input.pointer.hover_pos());
        let delta = ui.input(|input| input.pointer.delta());
        let shift = ui.input(|input| input.modifiers.shift);
        let ctrl = ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
        if hovered && !editor.handles.active() && let Some(p) = pointer {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel.abs() > 0.01 {
                let before = view.to_world(p, ENTITY_LAYER);
                editor.zoom =
                    (editor.zoom * (1.0 + wheel * 0.0015).clamp(0.5, 1.5)).clamp(0.005, 8.0);
                editor.center = before - (p - rect.center()) / editor.zoom;
            }
            if ui.input(|input| input.pointer.middle_down()) && delta != Vec2::ZERO {
                editor.center -= delta / editor.zoom;
            }
        }
        let Some(map) = editor.map.as_mut() else {
            return;
        };
        // Hit-test on the raw press at its origin: drag_started only fires past the drag
        // threshold, when the pointer may already have left a thin seg.
        let primary_pressed =
            response.hovered() && ui.input(|input| input.pointer.primary_pressed());
        let press_origin = ui.input(|input| input.pointer.press_origin());
        let secondary_down = response.dragged_by(egui::PointerButton::Secondary)
            || response.clicked_by(egui::PointerButton::Secondary);
        let released = ui.input(|input| input.pointer.any_released());

        match editor.tool {
            MapTool::Select => {
                if ui.input(|input| input.pointer.any_pressed()) {
                    // An edit still open from a text field must not become part of the drag.
                    editor.history.end_edit();
                }
                if ui.input(|input| input.key_pressed(egui::Key::Escape) && input.pointer.any_down()) {
                    editor.handles.clear();
                    if editor.history.cancel_edit(map) {
                        touch!(editor);
                    }
                }
                let on_handle = press_origin.or(pointer).filter(|_| primary_pressed).and_then(|p| {
                    let layer = editor.selected_layer;
                    let seg = map.layers.get(layer)?.get(editor.selected?)?;
                    let frame = seg_frame(&view, sheets, seg, layer);
                    Some((p, frame, frame.grip_at(p, Rules::ALL)?))
                });
                if let Some((p, frame, grip)) = on_handle
                    && let Some(start) = selected_placement(map, editor.selected_layer, editor.selected)
                {
                    editor.click_next = None;
                    editor.dragging = true;
                    editor.handles.begin(grip, p, frame, Rules::ALL, 1.0, start);
                } else if primary_pressed && let Some(p) = press_origin.or(pointer) {
                    let layer = editor.selected_layer;
                    if shift && layer < ENTITY_LAYER && editor.palette_cell.is_some() {
                        let world = view.to_world(p, layer);
                        let _ = map;
                        self.map_place_seg(world, Some(sheets));
                        return;
                    }
                    // Ctrl+click picks from every visible layer.
                    let hits: Vec<(usize, usize)> = std::iter::once(ENTITY_LAYER)
                        .chain(draw_order(editor.underground).into_iter().rev())
                        .filter(|candidate| {
                            if ctrl {
                                editor.layer_visible[*candidate]
                            } else {
                                *candidate == layer
                            }
                        })
                        .flat_map(|candidate| {
                            objects_at(map, sheets, candidate, &view, p)
                                .into_iter()
                                .map(move |index| (candidate, index))
                        })
                        .collect();
                    let (pressed, next) =
                        pick_object(&hits, editor.selected.map(|index| (layer, index)));
                    if let Some((hit_layer, _)) = pressed {
                        editor.selected_layer = hit_layer;
                    }
                    editor.selected = pressed.map(|(_, index)| index);
                    editor.click_next = next;
                    editor.dragging = editor.selected.is_some();
                    if let Some(start) = selected_placement(map, editor.selected_layer, editor.selected) {
                        editor.handles.begin(Grip::Move, p, BoxFrame::point(p), Rules::MOVE, 1.0, start);
                    }
                }
                if response.clicked_by(egui::PointerButton::Primary)
                    && let Some((next_layer, index)) = editor.click_next.take()
                {
                    editor.selected_layer = next_layer;
                    editor.selected = Some(index);
                }
                let layer = editor.selected_layer;
                let selected = selected_placement(map, layer, editor.selected);
                let scale = view.zoom * view.layer_scale(layer);
                if let Some(((layer, index), target)) =
                    drive(&mut editor.handles, ui, response, selected, scale)
                    && map.placement(layer, index).is_some_and(|current| current != target)
                {
                    editor.history.checkpoint(map, EditKind::Objects);
                    map.set_placement(layer, index, target);
                    touch!(editor);
                }
                if let Some(index) = editor.selected
                    && delta != Vec2::ZERO
                {
                    if secondary_down && layer < ENTITY_LAYER {
                        editor.history.checkpoint(map, EditKind::Objects);
                        if let Some(seg) = map.layers[layer].get_mut(index) {
                            if shift {
                                let factor = (1.0 + delta.x * 0.01).clamp(0.5, 2.0);
                                seg.scale_x *= factor;
                                seg.scale_y *= factor;
                            } else {
                                seg.rotation += delta.x * 0.01;
                            }
                        }
                        touch!(editor);
                    } else if secondary_down && layer == ENTITY_LAYER {
                        editor.history.checkpoint(map, EditKind::Objects);
                        if let Some(entity) = map.entities.get_mut(index) {
                            entity.int_flag = if delta.x > 0.0 { 1 } else { 0 };
                        }
                        touch!(editor);
                    }
                }
                if released {
                    editor.dragging = false;
                    editor.click_next = None;
                }
            }
            MapTool::Collision | MapTool::Area => {
                let area = editor.tool == MapTool::Area;
                let Some(p) = pointer else { return };
                let (cx, cy) = view.cell_at(p);
                let primary = ui.input(|input| input.pointer.primary_down()) && hovered;
                let secondary = ui.input(|input| input.pointer.secondary_down()) && hovered;
                if editor.rect_mode {
                    if (primary || secondary) && editor.rect_start.is_none() {
                        editor.rect_start = Some((cx, cy));
                    }
                    if released && let Some((sx, sy)) = editor.rect_start.take() {
                        let value = if ui.input(|input| {
                            input
                                .pointer
                                .button_released(egui::PointerButton::Secondary)
                        }) {
                            0
                        } else {
                            editor.brush_value
                        };
                        editor.history.checkpoint(map, EditKind::Grids);
                        if fill_rect(map, area, sx, sy, cx, cy, value).is_some() {
                            editor.overlay_dirty = true;
                            touch!(editor);
                        }
                        editor.history.end_edit();
                    }
                } else if primary || secondary {
                    let value = if secondary { 0 } else { editor.brush_value };
                    let r = editor.brush_radius;
                    let would_change = (cx - r..=cx + r).any(|x| {
                        (cy - r..=cy + r).any(|y| {
                            map.cell_index(x, y).is_some_and(|i| {
                                (if area { map.area[i] } else { map.collision[i] }) != value
                            })
                        })
                    });
                    if would_change {
                        editor.history.checkpoint(map, EditKind::Grids);
                        if let Some(bounds) = paint_cells(map, area, cx, cy, r, value) {
                            editor.pending_overlay.push((area, bounds));
                            touch!(editor);
                        }
                    }
                }
            }
        }
    }

    fn map_update_overlays(&mut self, ctx: &egui::Context) {
        let editor = &mut self.map_editor;
        let Some(map) = editor.map.as_ref() else {
            return;
        };
        if map.x_units <= 0 || map.y_units <= 0 {
            return;
        }
        let options = egui::TextureOptions::NEAREST;
        if editor.overlay_dirty || editor.collision_tex.is_none() || editor.area_tex.is_none() {
            let (x1, y1) = (map.x_units - 1, map.y_units - 1);
            editor.collision_tex = Some(ctx.load_texture(
                "sas1_map_collision",
                grid_image(map, false, 0, 0, x1, y1),
                options,
            ));
            editor.area_tex = Some(ctx.load_texture(
                "sas1_map_area",
                grid_image(map, true, 0, 0, x1, y1),
                options,
            ));
            editor.overlay_dirty = false;
            editor.pending_overlay.clear();
            return;
        }
        for (area, (x0, y0, x1, y1)) in std::mem::take(&mut editor.pending_overlay) {
            let texture = if area {
                editor.area_tex.as_mut()
            } else {
                editor.collision_tex.as_mut()
            };
            if let Some(texture) = texture {
                texture.set_partial(
                    [x0 as usize, y0 as usize],
                    grid_image(map, area, x0, y0, x1, y1),
                    options,
                );
            }
        }
    }

    /// Draw visible segs layer by layer, batching consecutive segs that share a sheet.
    /// Returns (visible sprite count, truncated).
    fn map_draw_segs(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        view: &View,
        sheets: &TextureSheetCatalog,
    ) -> (usize, bool) {
        // Collect visible segs and the sheets they need.
        let mut visible: Vec<(usize, usize)> = Vec::new();
        let mut needed: Vec<String> = Vec::new();
        {
            let editor = &self.map_editor;
            let Some(map) = editor.map.as_ref() else {
                return (0, false);
            };
            let mut seen = HashSet::new();
            for layer in draw_order(editor.underground) {
                if !editor.layer_visible[layer] {
                    continue;
                }
                let scale = view.zoom * view.layer_scale(layer);
                for (index, seg) in map.layers[layer].iter().enumerate() {
                    let Some(cell) = seg_cell(sheets, seg) else {
                        continue;
                    };
                    let radius = (cell.width.max(cell.height) as f32)
                        * seg.scale_x.abs().max(seg.scale_y.abs())
                        * scale;
                    if radius < 0.5 {
                        continue;
                    }
                    let pos = view.to_screen(vec2(seg.loc_x, seg.loc_y), layer);
                    if !view.rect.expand(radius).contains(pos) {
                        continue;
                    }
                    visible.push((layer, index));
                    if seen.insert(seg.texture.as_str()) {
                        needed.push(seg.texture.clone());
                    }
                }
            }
        }
        let total = visible.len();
        let hidden = match self.max_sprites {
            0 => 0,
            limit => total.saturating_sub(limit),
        };
        let truncated = hidden > 0;
        // Keep the front sprites, so the shown view is never the part left out.
        visible.drain(..hidden);

        // Load a few missing sheet images per frame.
        let mut loads = 0;
        let mut pending = false;
        for name in &needed {
            if self.sheet_textures.contains_key(name)
                || self.map_editor.missing_textures.contains(name)
            {
                continue;
            }
            if loads >= TEXTURE_LOADS_PER_FRAME {
                pending = true;
                break;
            }
            loads += 1;
            match (self.load_sheet)(name) {
                Some(image) => {
                    let handle = crate::sas1_resalinated::upload_sheet(ctx, name, image);
                    self.sheet_textures.insert(name.clone(), handle);
                }
                None => {
                    self.map_editor.missing_textures.insert(name.clone());
                }
            }
        }
        if pending {
            ctx.request_repaint();
        }

        let editor = &self.map_editor;
        let Some(map) = editor.map.as_ref() else {
            return (total, truncated);
        };
        let textures: HashMap<&str, &TextureHandle> = self
            .sheet_textures
            .iter()
            .map(|(name, handle)| (name.as_str(), handle))
            .collect();
        let mut mesh: Option<(TextureId, Mesh)> = None;
        let flush = |mesh: &mut Option<(TextureId, Mesh)>| {
            if let Some((_, finished)) = mesh.take() {
                painter.add(Shape::mesh(finished));
            }
        };
        for (layer, index) in visible {
            let seg = &map.layers[layer][index];
            let Some(cell) = seg_cell(sheets, seg) else {
                continue;
            };
            let texture = textures.get(seg.texture.as_str()).or_else(|| {
                sheets
                    .sheets
                    .first()
                    .and_then(|sheet| textures.get(sheet.name.as_str()))
            });
            let anchor = view.to_screen(vec2(seg.loc_x, seg.loc_y), layer);
            let scale = view.zoom * view.layer_scale(layer);
            let corners =
                seg_local_corners(cell, seg).map(|c| anchor + rotate(c, seg.rotation) * scale);
            let dim = editor.dim_other_layers && layer != editor.selected_layer;
            let alpha = if editor.dim_other_view && is_underground(layer) != editor.underground {
                60
            } else if dim {
                150
            } else {
                255
            };
            let Some(texture) = texture else {
                flush(&mut mesh);
                painter.add(Shape::closed_line(
                    corners.to_vec(),
                    Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(150, 150, 200, alpha / 2),
                    ),
                ));
                continue;
            };
            let size = texture.size_vec2();
            if size.x <= 0.0 || size.y <= 0.0 {
                continue;
            }
            let mut uv = Rect::from_min_max(
                pos2(cell.x as f32 / size.x, cell.y as f32 / size.y),
                pos2(
                    (cell.x + cell.width) as f32 / size.x,
                    (cell.y + cell.height) as f32 / size.y,
                ),
            );
            if seg.flip != 0 {
                std::mem::swap(&mut uv.min.x, &mut uv.max.x);
            }
            let id = texture.id();
            if mesh.as_ref().is_some_and(|(current, _)| *current != id) {
                flush(&mut mesh);
            }
            let (_, target) = mesh.get_or_insert_with(|| (id, Mesh::with_texture(id)));
            let base = target.vertices.len() as u32;
            let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
            for (pos, uv) in corners.iter().zip([
                pos2(uv.min.x, uv.min.y),
                pos2(uv.max.x, uv.min.y),
                pos2(uv.max.x, uv.max.y),
                pos2(uv.min.x, uv.max.y),
            ]) {
                target.vertices.push(Vertex {
                    pos: *pos,
                    uv,
                    color: tint,
                });
            }
            target
                .indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        flush(&mut mesh);
        (total, truncated)
    }
}

/// Key and placement of the selected object, to start a drag or nudge from.
fn selected_placement(
    map: &Sas1Map,
    layer: usize,
    selected: Option<usize>,
) -> Option<((usize, usize), Placement)> {
    let index = selected?;
    Some(((layer, index), map.placement(layer, index)?))
}

fn draw_patch(painter: &egui::Painter, view: &View, state: &SequenceState, color: Color32) {
    if state.col_width <= 0 || state.col_height <= 0 {
        return;
    }
    let a = view.to_screen(
        vec2(
            state.col_x as f32 * CELL_WIDTH,
            state.col_y as f32 * cell_height(view.game),
        ),
        ENTITY_LAYER,
    );
    let b = view.to_screen(
        vec2(
            (state.col_x + state.col_width) as f32 * CELL_WIDTH,
            (state.col_y + state.col_height) as f32 * cell_height(view.game),
        ),
        ENTITY_LAYER,
    );
    painter.rect_stroke(
        Rect::from_two_pos(a, b),
        0.0,
        Stroke::new(1.5, color),
        StrokeKind::Inside,
    );
}

/// Object helpers used by the inspector and canvas.
trait MapObjects {
    fn clone_object(&self, layer: usize, index: usize) -> Option<MapObject>;
    fn restore_object(&mut self, layer: usize, index: usize, object: MapObject);
    fn clone_without_grids(&self) -> Sas1Map;
    fn object_position(&self, layer: usize, index: usize) -> Option<Vec2>;
    fn placement(&self, layer: usize, index: usize) -> Option<Placement>;
    fn set_placement(&mut self, layer: usize, index: usize, placement: Placement);
}

enum MapObject {
    Seg(MapSeg),
    Entity(MapEntity),
}

impl MapObjects for Sas1Map {
    fn clone_object(&self, layer: usize, index: usize) -> Option<MapObject> {
        if layer == ENTITY_LAYER {
            self.entities.get(index).cloned().map(MapObject::Entity)
        } else {
            self.layers
                .get(layer)?
                .get(index)
                .cloned()
                .map(MapObject::Seg)
        }
    }

    fn restore_object(&mut self, layer: usize, index: usize, object: MapObject) {
        match object {
            MapObject::Entity(entity) => {
                if let Some(slot) = self.entities.get_mut(index) {
                    *slot = entity;
                }
            }
            MapObject::Seg(seg) => {
                if let Some(slot) = self.layers.get_mut(layer).and_then(|l| l.get_mut(index)) {
                    *slot = seg;
                }
            }
        }
    }

    /// Copy of the object data only; grids stay empty because object snapshots ignore them.
    fn clone_without_grids(&self) -> Sas1Map {
        Sas1Map {
            x_units: self.x_units,
            y_units: self.y_units,
            layers: self.layers.clone(),
            entities: self.entities.clone(),
            collision: Vec::new(),
            area: Vec::new(),
            sequences: self.sequences.clone(),
            trailing: self.trailing.clone(),
        }
    }

    fn object_position(&self, layer: usize, index: usize) -> Option<Vec2> {
        if layer == ENTITY_LAYER {
            self.entities.get(index).map(|e| vec2(e.loc_x, e.loc_y))
        } else {
            self.layers
                .get(layer)?
                .get(index)
                .map(|s| vec2(s.loc_x, s.loc_y))
        }
    }

    /// Entities only have a location.
    fn placement(&self, layer: usize, index: usize) -> Option<Placement> {
        let loc = self.object_position(layer, index)?;
        let seg = self.layers.get(layer).and_then(|segs| segs.get(index));
        Some(Placement {
            loc,
            rotation: seg.map_or(0.0, |seg| seg.rotation),
            scale: seg.map_or(vec2(1.0, 1.0), |seg| vec2(seg.scale_x, seg.scale_y)),
        })
    }

    fn set_placement(&mut self, layer: usize, index: usize, placement: Placement) {
        if layer == ENTITY_LAYER {
            if let Some(entity) = self.entities.get_mut(index) {
                (entity.loc_x, entity.loc_y) = placement.loc.into();
            }
        } else if let Some(seg) = self.layers.get_mut(layer).and_then(|l| l.get_mut(index)) {
            (seg.loc_x, seg.loc_y) = placement.loc.into();
            (seg.scale_x, seg.scale_y) = placement.scale.into();
            seg.rotation = placement.rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::sas1::texture_sheet::TextureSheet;

    fn sheets() -> TextureSheetCatalog {
        let mut catalog = TextureSheetCatalog::default();
        catalog.by_name.insert("rocks".into(), 0);
        catalog.sheets.push(TextureSheet {
            name: "rocks".into(),
            kind: 2,
            cells: vec![Some(SpriteCell {
                x: 10,
                y: 20,
                width: 100,
                height: 50,
                origin_x: 60.0,
                origin_y: 45.0,
                ..Default::default()
            })],
        });
        catalog
    }

    #[test]
    fn seg_hit_test_uses_origin_scale_and_rotation() {
        let catalog = sheets();
        let mut seg = MapSeg {
            texture: "rocks".into(),
            loc_x: 1000.0,
            loc_y: 500.0,
            scale_x: 1.0,
            scale_y: 1.0,
            ..Default::default()
        };
        // Origin is 50 right and 25 down of the cell's top left corner.
        assert!(point_in_seg(
            &catalog,
            &seg,
            vec2(1000.0 - 49.0, 500.0 - 24.0)
        ));
        assert!(!point_in_seg(&catalog, &seg, vec2(1000.0 - 51.0, 500.0)));
        // Mirroring swaps the distances to the left and right edges.
        let mut catalog = catalog;
        catalog.sheets[0].cells[0].as_mut().unwrap().origin_x = 30.0;
        assert!(!point_in_seg(&catalog, &seg, vec2(1000.0 - 70.0, 500.0)));
        seg.flip = 1;
        assert!(point_in_seg(&catalog, &seg, vec2(1000.0 - 70.0, 500.0)));
        seg.flip = 0;
        catalog.sheets[0].cells[0].as_mut().unwrap().origin_x = 60.0;
        seg.scale_x = 2.0;
        assert!(point_in_seg(&catalog, &seg, vec2(1000.0 - 99.0, 500.0)));
        seg.scale_x = 1.0;
        seg.rotation = std::f32::consts::FRAC_PI_2;
        assert!(point_in_seg(&catalog, &seg, vec2(1000.0, 500.0 + 49.0)));
    }

    #[test]
    fn clicking_again_cycles_through_stacked_objects() {
        let hits = [(14, 5), (14, 2), (6, 9)];
        assert_eq!(pick_object(&hits, None), (Some((14, 5)), None));
        assert_eq!(pick_object(&hits, Some((3, 1))), (Some((14, 5)), None));
        assert_eq!(pick_object(&hits, Some((14, 5))), (Some((14, 5)), Some((14, 2))));
        assert_eq!(pick_object(&hits, Some((6, 9))), (Some((6, 9)), Some((14, 5))));
        assert_eq!(pick_object(&[], Some((6, 9))), (None, None));
    }

    #[test]
    fn view_round_trips_and_parallax_scales_layers() {
        let view = View {
            rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            center: vec2(500.0, 300.0),
            zoom: 0.5,
            parallax: true,
            game: Game::Sas1,
        };
        let world = vec2(700.0, 100.0);
        for layer in [0, 7, ENTITY_LAYER] {
            let back = view.to_world(view.to_screen(world, layer), layer);
            assert!((back - world).length() < 0.01);
        }
        assert!(view.layer_scale(0) < view.layer_scale(ENTITY_LAYER));
        assert_eq!(
            view.cell_at(view.to_screen(vec2(130.0, 70.0), ENTITY_LAYER)),
            (2, 2)
        );
    }

    #[test]
    fn grid_image_colors_codes_by_cell() {
        let mut map = Sas1Map::new_blank(2, 2);
        map.collision[1] = 1;
        let image = grid_image(&map, false, 0, 0, 1, 1);
        assert_eq!(image.size, [2, 2]);
        assert_eq!(image.pixels[0], Color32::TRANSPARENT);
        // Cell (0, 1) is the second row of the image.
        assert_eq!(image.pixels[2], code_color(1, false));
    }
}
