//! Salt and Sanctuary skill tree tab.

use crate::anim_history::ui_history_signature;
use crate::config::ResalinatedConfig;
use crate::sas1_resalinated::Sas1State;
use crate::skilltree::{
    IssueLevel, MAX_SKILL_NODES, SKILLTREE_LANGUAGE_NAMES, SkillAffixExt, SkillTreeDrag,
    SkillTreeEditor, add_skill_image, add_skill_node, delete_skill_image, disable_skill_node,
    duplicate_skill_node, effective_max_level, enable_skill_node, export_localization_json,
    extension_key, import_localization_json, move_ext_key, move_skill_image,
    set_skill_node_parent, toggle_skill_node_parent, validate_skilltree,
};
use crate::tabs::transform::{BoxFrame, Grip, KEYS_HINT, Placement, Rules, drive, pressed_at};
use eframe::egui;
use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
    pos2, vec2,
};
use sas_parser::sas1::skilltree::{
    NODE_TYPE_COUNT, NODE_TYPE_NAMES, SkillImg, SkillNode, SkillTreeCatalog, node_type_name,
};
use sas_parser::sas1::texture_sheet::{SpriteCell, TextureSheet};
use sas_parser::xnb_loader::load_texture_from_path;
use std::fs;

fn color32(rgb: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (rgb[0] * 255.0).clamp(0.0, 255.0) as u8,
        (rgb[1] * 255.0).clamp(0.0, 255.0) as u8,
        (rgb[2] * 255.0).clamp(0.0, 255.0) as u8,
    )
}

/// Type tint used by Salt Tools SkillTreeDraw.
fn node_tint(node_type: i32) -> [f32; 3] {
    match node_type {
        17 | 21 => [1.0, 0.7, 0.5],
        18 | 22 => [0.6, 1.0, 0.8],
        19 | 20 => [0.8, 0.6, 1.0],
        23 => [1.0, 0.6, 0.6],
        24 => [0.6, 0.6, 1.0],
        33 => [1.0, 0.82, 0.35],
        34 => [0.5, 0.9, 1.0],
        _ => [1.0, 1.0, 1.0],
    }
}

fn node_title(node: &SkillNode, language: usize) -> String {
    node.titles
        .get(language)
        .filter(|title| !title.is_empty())
        .or_else(|| node.titles.first())
        .filter(|title| !title.is_empty())
        .cloned()
        .unwrap_or_else(|| node.name.clone())
}

fn node_label(node: &SkillNode, language: usize) -> String {
    if node.img < 0 {
        "____".to_string()
    } else {
        node_title(node, language)
    }
}

/// Interface sheet cell for a skill icon index, matching SkillTreeDraw.GetSkillRect.
fn skill_icon_uv(img: i32, size: [usize; 2]) -> Option<Rect> {
    if img < 0 || size[0] == 0 || size[1] == 0 {
        return None;
    }
    let cell = img + 1;
    let x = (cell % 16) * 128;
    let y = (cell / 16) * 128 + 1024;
    if x + 128 > size[0] as i32 || y + 128 > size[1] as i32 {
        return None;
    }
    let w = size[0] as f32;
    let h = size[1] as f32;
    Some(Rect::from_min_max(
        pos2(x as f32 / w, y as f32 / h),
        pos2((x + 128) as f32 / w, (y + 128) as f32 / h),
    ))
}

pub(crate) fn skill_icon_tile_entries(size: [usize; 2]) -> Vec<crate::tabs::picker::IconTileEntry> {
    let mut entries = Vec::new();
    for img in 0..4096 {
        match skill_icon_uv(img, size) {
            Some(uv) => entries.push(crate::tabs::picker::IconTileEntry {
                value: img,
                label: format!("Icon {}", img),
                uv,
            }),
            None => break,
        }
    }
    entries
}

fn logosegs_cell_entries(
    cells: &[Option<SpriteCell>],
) -> Vec<crate::tabs::picker::ChoiceEntry> {
    cells
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| {
            cell.as_ref().map(|cell| {
                let name = if cell.name.is_empty() {
                    format!("cell {}", index)
                } else {
                    cell.name.clone()
                };
                crate::tabs::picker::ChoiceEntry::new(index as i32, name)
                    .with_detail(format!("{}x{} at {},{}", cell.width, cell.height, cell.x, cell.y))
            })
        })
        .collect()
}

fn cell_uv(cell: &SpriteCell, size: [usize; 2]) -> Option<Rect> {
    if cell.width <= 0 || cell.height <= 0 || size[0] == 0 || size[1] == 0 {
        return None;
    }
    let x0 = cell.x.max(0) as f32;
    let y0 = cell.y.max(0) as f32;
    let x1 = (cell.x + cell.width).min(size[0] as i32) as f32;
    let y1 = (cell.y + cell.height).min(size[1] as i32) as f32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let w = size[0] as f32;
    let h = size[1] as f32;
    Some(Rect::from_min_max(
        pos2(x0 / w, y0 / h),
        pos2(x1 / w, y1 / h),
    ))
}

fn palette_cells(sheet: Option<&TextureSheet>) -> Vec<(i32, String)> {
    let Some(sheet) = sheet else {
        return Vec::new();
    };
    sheet
        .cells
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| {
            let cell = cell.as_ref()?;
            if cell.name.is_empty() {
                return None;
            }
            Some((index as i32, cell.name.clone()))
        })
        .collect()
}

fn logosegs_cells(
    sheets: Option<&sas_parser::sas1::TextureSheetCatalog>,
) -> Vec<Option<SpriteCell>> {
    sheets
        .and_then(|catalog| catalog.get("logosegs"))
        .map(|sheet| sheet.cells.clone())
        .unwrap_or_default()
}

/// Cell-relative corners for one placed background image, before rotation and zoom.
/// The loc is the cell origin point, matching XTexture.Draw in Salt Tools and the game.
fn image_local_corners(cell: &SpriteCell, image: &SkillImg) -> [(f32, f32); 4] {
    let origin_x = (cell.origin_x - cell.x as f32) * image.scale_x;
    let origin_y = (cell.origin_y - cell.y as f32) * image.scale_y;
    let width = cell.width as f32 * image.scale_x;
    let height = cell.height as f32 * image.scale_y;
    [
        (-origin_x, -origin_y),
        (width - origin_x, -origin_y),
        (width - origin_x, height - origin_y),
        (-origin_x, height - origin_y),
    ]
}

fn point_in_image(cells: &[Option<SpriteCell>], image: &SkillImg, world: Vec2) -> bool {
    let Ok(cell_index) = usize::try_from(image.img) else {
        return false;
    };
    let Some(Some(cell)) = cells.get(cell_index) else {
        return false;
    };
    let dx = world.x - image.loc_x;
    let dy = world.y - image.loc_y;
    let (sin, cos) = (-image.rotation).sin_cos();
    let local_x = dx * cos - dy * sin;
    let local_y = dx * sin + dy * cos;
    let corners = image_local_corners(cell, image);
    let min_x = corners
        .iter()
        .map(|(x, _)| *x)
        .fold(f32::INFINITY, f32::min);
    let max_x = corners
        .iter()
        .map(|(x, _)| *x)
        .fold(f32::NEG_INFINITY, f32::max);
    let min_y = corners
        .iter()
        .map(|(_, y)| *y)
        .fold(f32::INFINITY, f32::min);
    let max_y = corners
        .iter()
        .map(|(_, y)| *y)
        .fold(f32::NEG_INFINITY, f32::max);
    local_x >= min_x && local_x <= max_x && local_y >= min_y && local_y <= max_y
}

fn image_at(
    catalog: &SkillTreeCatalog,
    cells: &[Option<SpriteCell>],
    world: Vec2,
) -> Option<usize> {
    catalog
        .imgs
        .iter()
        .enumerate()
        .rev()
        .find(|(_, image)| point_in_image(cells, image, world))
        .map(|(index, _)| index)
}

fn node_at(catalog: &SkillTreeCatalog, world: Vec2) -> Option<usize> {
    catalog
        .nodes
        .iter()
        .enumerate()
        .rev()
        .find(|(_, node)| {
            node.img >= 0
                && (world.x - node.loc_x).abs() <= 64.0
                && (world.y - node.loc_y).abs() <= 64.0
        })
        .map(|(index, _)| index)
}

fn image_frame(cell: &SpriteCell, image: &SkillImg, anchor: Pos2, zoom: f32) -> BoxFrame {
    let corners = image_local_corners(cell, image);
    BoxFrame {
        pivot: anchor,
        rotation: image.rotation,
        min: Vec2::from(corners[0]) * zoom,
        max: Vec2::from(corners[2]) * zoom,
    }
}

fn image_placement(image: &SkillImg) -> Placement {
    Placement {
        loc: vec2(image.loc_x, image.loc_y),
        rotation: image.rotation,
        scale: vec2(image.scale_x, image.scale_y),
    }
}

fn draw_rotated_image(
    painter: &egui::Painter,
    texture: &TextureHandle,
    corners: [Pos2; 4],
    uv: Rect,
    tint: Color32,
) {
    let uvs = [
        pos2(uv.min.x, uv.min.y),
        pos2(uv.max.x, uv.min.y),
        pos2(uv.max.x, uv.max.y),
        pos2(uv.min.x, uv.max.y),
    ];
    let mut mesh = Mesh::with_texture(texture.id());
    for (pos, uv) in corners.iter().zip(uvs) {
        mesh.vertices.push(Vertex {
            pos: *pos,
            uv,
            color: tint,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

fn fallback_sheet_name() -> String {
    "?".to_string()
}

impl Sas1State {
    pub fn show_skilltree(&mut self, ui: &mut Ui, ctx: &egui::Context, config: &ResalinatedConfig) {
        if !ctx.text_edit_focused() {
            let ctrl = ctx.input(|input| input.modifiers.ctrl || input.modifiers.command);
            let shift = ctx.input(|input| input.modifiers.shift);
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Z)) {
                if shift {
                    self.skilltree.pending_redo = true;
                } else {
                    self.skilltree.pending_undo = true;
                }
            }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Y)) {
                self.skilltree.pending_redo = true;
            }
        }

        if self.root.is_none() {
            ui.centered_and_justified(|ui| {
                crate::tabs::utils::not_loaded(ui, "Set the Salt and Sanctuary game folder to edit the skill tree.");
            });
            return;
        }

        self.ensure_skilltree_textures(ctx);

        egui::Panel::top("sas1_skilltree_toolbar")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .show(ui, |ui| {
                self.show_skilltree_toolbar(ui);
            });

        if self.skilltree.catalog.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    ui.label("No skill tree loaded.");
                    if !self.skilltree.status.is_empty() {
                        ui.colored_label(Color32::LIGHT_BLUE, &self.skilltree.status);
                    }
                    if ui.button("Reload").clicked() {
                        let ext = Some(self.skilltree.ext.clone());
                        self.reload_skilltree(ext);
                    }
                });
            return;
        }

        egui::Panel::left("sas1_skilltree_left")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(280.0)
            .min_size(210.0)
            .show(ui, |ui| {
                self.show_skilltree_left(ui);
            });

        egui::Panel::right("sas1_skilltree_inspector")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(380.0)
            .min_size(300.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("sas1_skilltree_inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.show_skilltree_inspector(ui, config);
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .show(ui, |ui| {
                self.show_skilltree_canvas(ui);
            });

        self.show_skilltree_localization_window(ctx);
        self.show_skilltree_localization_table_window(ctx);

        if self.skilltree.pending_undo {
            self.skilltree.pending_undo = false;
            self.skilltree.undo_history();
        } else if self.skilltree.pending_redo {
            self.skilltree.pending_redo = false;
            self.skilltree.redo_history();
        }
        let signature = ui_history_signature(ui.ctx());
        let time = ui.input(|input| input.time);
        self.skilltree.observe_history(signature, time);
    }

    pub(crate) fn ensure_skilltree_textures(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.skilltree.texture_root.as_deref() == Some(root.as_path()) {
            return;
        }
        self.skilltree.texture_root = Some(root.clone());
        self.skilltree.interface_tex = None;
        self.skilltree.logosegs_tex = None;
        self.skilltree.interface_size = [0, 0];
        self.skilltree.logosegs_size = [0, 0];

        let interface_path = root.join("Content/gfx/interface.xnb");
        if let Ok(image) = load_texture_from_path(interface_path.to_str().unwrap_or("")) {
            let size = [image.width() as usize, image.height() as usize];
            let pixels = image.into_vec();
            let color = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
            self.skilltree.interface_size = size;
            self.skilltree.interface_tex =
                Some(ctx.load_texture("sas1_skilltree_interface", color, Default::default()));
        }
        let logosegs_path = root.join("Content/gfx/logosegs.xnb");
        if let Ok(image) = load_texture_from_path(logosegs_path.to_str().unwrap_or("")) {
            let size = [image.width() as usize, image.height() as usize];
            let pixels = image.into_vec();
            let color = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
            self.skilltree.logosegs_size = size;
            self.skilltree.logosegs_tex =
                Some(ctx.load_texture("sas1_skilltree_logosegs", color, Default::default()));
        }
    }

    fn show_skilltree_toolbar(&mut self, ui: &mut Ui) {
        let variant = if self.classic { "classic" } else { "enhanced" };
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Skill tree ({})", variant));
            ui.separator();
            if ui
                .add_enabled(self.skilltree.history.can_undo(), egui::Button::new("Undo"))
                .on_hover_text("Undo skill tree edit (Ctrl+Z)")
                .clicked()
            {
                self.skilltree.pending_undo = true;
            }
            if ui
                .add_enabled(self.skilltree.history.can_redo(), egui::Button::new("Redo"))
                .on_hover_text("Redo skill tree edit (Ctrl+Y or Ctrl+Shift+Z)")
                .clicked()
            {
                self.skilltree.pending_redo = true;
            }
            ui.separator();
            if ui.button("Frame all").clicked() {
                self.skilltree.frame_all_requested = true;
            }
            if ui.button("Zoom -").clicked() {
                self.skilltree.zoom = (self.skilltree.zoom / 1.1).clamp(0.05, 4.0);
            }
            if ui.button("Zoom +").clicked() {
                self.skilltree.zoom = (self.skilltree.zoom * 1.1).clamp(0.05, 4.0);
            }
            let mode = if self.skilltree.image_mode {
                "Mode: Backgrounds"
            } else {
                "Mode: Nodes"
            };
            let mode_hint = "Switch between editing nodes and the placed background image layers.\nClicking a list entry also switches the mode.";
            if ui
                .selectable_label(self.skilltree.image_mode, mode)
                .on_hover_text(mode_hint)
                .clicked()
            {
                self.skilltree.image_mode = !self.skilltree.image_mode;
            }
            ui.checkbox(&mut self.skilltree.show_incomplete, "Show incomplete");
            if ui
                .selectable_label(self.skilltree.localization_open, "Localization JSON...")
                .on_hover_text("Import or export the 13-language text table for every node")
                .clicked()
            {
                self.skilltree.localization_open = !self.skilltree.localization_open;
                if self.skilltree.localization_open && self.skilltree.localization_text.is_empty() {
                    if let Some(catalog) = self.skilltree.catalog.as_ref() {
                        self.skilltree.localization_text = export_localization_json(catalog);
                    }
                }
            }
            ui.separator();
            if ui
                .button("Reload from disk")
                .on_hover_text("Reload the tree file from the working override or the game file")
                .clicked()
            {
                let ext = Some(self.skilltree.ext.clone());
                self.reload_skilltree(ext);
            }
            if ui
                .add_enabled(
                    self.skilltree.vanilla.is_some(),
                    egui::Button::new("Revert to vanilla"),
                )
                .on_hover_text("Restore the tree from the game file; the preset save stores the reverted tree")
                .clicked()
            {
                self.revert_skilltree_to_vanilla();
            }
            if self.skilltree.dirty {
                ui.colored_label(Color32::YELLOW, "Modified (saved with the preset)");
            }
        });
        if !self.skilltree.status.is_empty() {
            let color = if self.skilltree.status.starts_with("Failed") {
                Color32::RED
            } else {
                Color32::LIGHT_BLUE
            };
            ui.colored_label(color, &self.skilltree.status);
        }
    }

    fn show_skilltree_localization_window(&mut self, ctx: &egui::Context) {
        if !self.skilltree.localization_open {
            return;
        }
        let mut open = self.skilltree.localization_open;
        egui::Window::new("Skill tree localization JSON")
            .open(&mut open)
            .default_width(560.0)
            .default_height(460.0)
            .show(ctx, |ui| {
                ui.small(
                    "Every node has index, name, titles, descriptions and base_descriptions for all 13 languages.\nImport matches by unique node name, or by index and name for duplicate names.\nEmpty text vectors keep the existing text.",
                );
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button("Export current tree")
                        .on_hover_text("Fill the text box with the current tree's localized text")
                        .clicked()
                    {
                        match self.skilltree.catalog.as_ref() {
                            Some(catalog) => {
                                self.skilltree.localization_text =
                                    export_localization_json(catalog);
                                self.skilltree.status =
                                    "Exported skill tree localization to the text box.".to_string();
                            }
                            None => {
                                self.skilltree.status = "No skill tree loaded.".to_string();
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            !self.skilltree.localization_text.is_empty(),
                            egui::Button::new("Copy"),
                        )
                        .on_hover_text("Copy the JSON to the clipboard")
                        .clicked()
                    {
                        ui.ctx().copy_text(self.skilltree.localization_text.clone());
                        self.skilltree.status = "Copied localization JSON.".to_string();
                    }
                    if ui
                        .add_enabled(
                            !self.skilltree.localization_text.trim().is_empty(),
                            egui::Button::new("Apply to tree"),
                        )
                        .on_hover_text("Update node text from the JSON in the text box")
                        .clicked()
                    {
                        let text = self.skilltree.localization_text.clone();
                        let result = self
                            .skilltree
                            .catalog
                            .as_mut()
                            .ok_or_else(|| "No skill tree loaded.".to_string())
                            .and_then(|catalog| import_localization_json(catalog, &text));
                        match result {
                            Ok(summary) => {
                                if summary.updated > 0 {
                                    self.skilltree.dirty = true;
                                }
                                let mut message = format!(
                                    "Applied localization: {} updated, {} unchanged",
                                    summary.updated, summary.unchanged
                                );
                                if !summary.skipped.is_empty() {
                                    message.push_str(&format!(
                                        ", {} skipped ({})",
                                        summary.skipped.len(),
                                        summary.skipped.join(", ")
                                    ));
                                }
                                message.push('.');
                                self.skilltree.status = message;
                            }
                            Err(error) => self.skilltree.status = error,
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("File:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.skilltree.localization_path)
                            .desired_width(260.0)
                            .hint_text("path to a localization .json file"),
                    );
                    if ui
                        .add_enabled(
                            !self.skilltree.localization_path.trim().is_empty(),
                            egui::Button::new("Save file"),
                        )
                        .on_hover_text("Write the text box contents to the file path")
                        .clicked()
                    {
                        let path = self.skilltree.localization_path.trim().to_string();
                        if self.skilltree.localization_text.trim().is_empty()
                            && let Some(catalog) = self.skilltree.catalog.as_ref()
                        {
                            self.skilltree.localization_text =
                                export_localization_json(catalog);
                        }
                        match fs::write(&path, &self.skilltree.localization_text) {
                            Ok(()) => {
                                self.skilltree.status =
                                    format!("Saved localization JSON to {path}.");
                            }
                            Err(error) => {
                                self.skilltree.status =
                                    format!("Failed to save localization JSON: {error}");
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            !self.skilltree.localization_path.trim().is_empty(),
                            egui::Button::new("Load file"),
                        )
                        .on_hover_text("Read a JSON file into the text box")
                        .clicked()
                    {
                        let path = self.skilltree.localization_path.trim().to_string();
                        match fs::read_to_string(&path) {
                            Ok(text) => {
                                self.skilltree.localization_text = text;
                                self.skilltree.status = format!(
                                    "Loaded localization JSON from {path}; press Apply to tree."
                                );
                            }
                            Err(error) => {
                                self.skilltree.status =
                                    format!("Failed to load localization JSON: {error}");
                            }
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("sas1_skilltree_loc_json_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.skilltree.localization_text)
                                .code_editor()
                                .desired_rows(16)
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        self.skilltree.localization_open = open;
    }

    fn show_skilltree_localization_table_window(&mut self, ctx: &egui::Context) {
        if !self.skilltree.localization_table_open {
            return;
        }
        let mut open = self.skilltree.localization_table_open;
        let selected = self.skilltree.selected_node;
        egui::Window::new("Skill tree localization table")
            .open(&mut open)
            .default_width(980.0)
            .default_height(520.0)
            .resizable(true)
            .show(ctx, |ui| {
                let Some(index) = selected else {
                    ui.label("Select a node on the canvas or in the list.");
                    return;
                };
                let Some(node) = self
                    .skilltree
                    .catalog
                    .as_mut()
                    .and_then(|catalog| catalog.nodes.get_mut(index))
                else {
                    ui.label("The selected node no longer exists.");
                    return;
                };
                ui.label(format!(
                    "Node {}: {} ({})",
                    index,
                    node.name,
                    node.type_name()
                ));
                ensure_language_vectors(node);
                let mut dirty = false;
                egui::ScrollArea::both()
                    .id_salt("sas1_skilltree_loc_table_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("sas1_skilltree_loc_table")
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("language");
                                ui.strong("title");
                                ui.strong("description");
                                ui.strong("base description");
                                ui.end_row();
                                for (lang, name) in SKILLTREE_LANGUAGE_NAMES.iter().enumerate() {
                                    ui.label(*name);
                                    if ui
                                        .add_sized(
                                            [170.0, 20.0],
                                            egui::TextEdit::singleline(&mut node.titles[lang]),
                                        )
                                        .changed()
                                    {
                                        dirty = true;
                                    }
                                    if ui
                                        .add_sized(
                                            [300.0, 48.0],
                                            egui::TextEdit::multiline(&mut node.descriptions[lang]),
                                        )
                                        .changed()
                                    {
                                        dirty = true;
                                    }
                                    if ui
                                        .add_sized(
                                            [220.0, 48.0],
                                            egui::TextEdit::multiline(
                                                &mut node.base_descriptions[lang],
                                            ),
                                        )
                                        .changed()
                                    {
                                        dirty = true;
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                if dirty {
                    self.skilltree.dirty = true;
                }
            });
        self.skilltree.localization_table_open = open;
    }

    fn show_skilltree_left(&mut self, ui: &mut Ui) {
        ui.heading("Nodes");
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut self.skilltree.node_search);
        });

        let language = self.skilltree.language;
        let node_search = self.skilltree.node_search.trim().to_lowercase();
        let visible: Vec<usize> = self
            .skilltree
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, node)| {
                        node_search.is_empty()
                            || node.name.to_lowercase().contains(&node_search)
                            || node_titles_match(node, &node_search)
                    })
                    .map(|(index, _)| index)
                    .collect()
            })
            .unwrap_or_default();
        let selected_node = self.skilltree.selected_node;
        let row_height = ui
            .text_style_height(&egui::TextStyle::Body)
            .max(ui.spacing().interact_size.y);
        egui::ScrollArea::vertical()
            .id_salt("sas1_skilltree_nodes")
            .max_height(330.0)
            .auto_shrink([false, false])
            .show_rows(ui, row_height, visible.len(), |ui, row_range| {
                for row in row_range {
                    let index = visible[row];
                    let label = match self
                        .skilltree
                        .catalog
                        .as_ref()
                        .and_then(|c| c.nodes.get(index))
                    {
                        Some(node) => format!("{} ({})", node_label(node, language), index),
                        None => continue,
                    };
                    if ui
                        .add(
                            egui::Button::selectable(selected_node == Some(index), label)
                                .truncate(),
                        )
                        .clicked()
                    {
                        self.skilltree.select_node(index);
                    }
                }
            });

        if let Some(catalog) = self.skilltree.catalog.as_ref() {
            let disabled = catalog.nodes.iter().filter(|node| node.img < 0).count();
            let described = catalog
                .nodes
                .iter()
                .filter(|node| {
                    node.img >= 0 && node.descriptions.first().is_some_and(|d| !d.is_empty())
                })
                .count();
            let enabled = catalog.nodes.len().saturating_sub(disabled);
            ui.small(format!(
                "Enabled {}  Disabled {}  Described {}/{}  Limit {}",
                enabled, disabled, described, enabled, MAX_SKILL_NODES
            ));
        }

        let selected = self.skilltree.selected_node;
        ui.horizontal_wrapped(|ui| {
            let can_new = self
                .skilltree
                .catalog
                .as_ref()
                .is_some_and(|catalog| catalog.nodes.len() < MAX_SKILL_NODES);
            if ui
                .add_enabled(can_new, egui::Button::new("New"))
                .on_hover_text("Add a blank node at the center of the canvas")
                .clicked()
            {
                let loc = (self.skilltree.scroll.x, self.skilltree.scroll.y);
                if let Some(catalog) = self.skilltree.catalog.as_mut()
                    && let Some(index) = add_skill_node(catalog, loc)
                {
                    self.skilltree.dirty = true;
                    self.skilltree.select_node(index);
                }
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Copy"))
                .on_hover_text("Duplicate the selected node, reusing the first disabled slot")
                .clicked()
                && let Some(index) = selected
            {
                let result = self
                    .skilltree
                    .catalog
                    .as_mut()
                    .ok_or("No skill tree loaded.".to_string())
                    .and_then(|catalog| duplicate_skill_node(catalog, index));
                match result {
                    Ok(Some(new_index)) => {
                        self.skilltree.dirty = true;
                        self.skilltree.select_node(new_index);
                    }
                    Ok(None) => {}
                    Err(error) => self.skilltree.status = error,
                }
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Disable"))
                .on_hover_text("Hide the node and clear links to it; Copy reuses disabled slots")
                .clicked()
                && let Some(index) = selected
            {
                let result = self
                    .skilltree
                    .catalog
                    .as_mut()
                    .ok_or("No skill tree loaded.".to_string())
                    .and_then(|catalog| disable_skill_node(catalog, index));
                match result {
                    Ok(()) => {
                        self.skilltree.dirty = true;
                        self.skilltree.selected_node = None;
                        self.skilltree.selected_nodes.clear();
                        self.skilltree.status = format!("Disabled node {}.", index);
                    }
                    Err(error) => self.skilltree.status = error,
                }
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|index| {
                        self.skilltree
                            .catalog
                            .as_ref()
                            .and_then(|catalog| catalog.nodes.get(index))
                            .is_some_and(|node| node.img < 0)
                    }),
                    egui::Button::new("Enable"),
                )
                .clicked()
                && let Some(index) = selected
            {
                let result = self
                    .skilltree
                    .catalog
                    .as_mut()
                    .ok_or("No skill tree loaded.".to_string())
                    .and_then(|catalog| enable_skill_node(catalog, index));
                match result {
                    Ok(()) => {
                        self.skilltree.dirty = true;
                        self.skilltree.status = format!("Enabled node {}.", index);
                    }
                    Err(error) => self.skilltree.status = error,
                }
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Frame"))
                .on_hover_text("Center the canvas on the selected node")
                .clicked()
                && let Some(index) = selected
                && let Some(node) = self
                    .skilltree
                    .catalog
                    .as_ref()
                    .and_then(|catalog| catalog.nodes.get(index))
            {
                self.skilltree.scroll = vec2(node.loc_x, node.loc_y);
                self.skilltree.zoom = self.skilltree.zoom.max(0.5);
            }
        });

        ui.separator();
        self.show_skilltree_images(ui);
    }

    fn show_skilltree_images(&mut self, ui: &mut Ui) {
        let palette = palette_cells(
            self.sheets
                .as_ref()
                .and_then(|catalog| catalog.get("logosegs")),
        );
        let cells = logosegs_cells(self.sheets.as_ref());
        let variant = if self.classic { "Classic" } else { "Enhanced" };
        ui.heading(format!("Background images ({})", variant));
        ui.small(
            "Background layers are saved per mode.\nDouble-click a logosegs cell or use Add image.\nImages draw under nodes at 35% alpha.",
        );

        let images: Vec<(usize, String)> = self
            .skilltree
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .imgs
                    .iter()
                    .enumerate()
                    .map(|(index, image)| {
                        let name = usize::try_from(image.img)
                            .ok()
                            .and_then(|index| cells.get(index))
                            .and_then(|cell| cell.as_ref())
                            .map(|cell| cell.name.clone())
                            .unwrap_or_else(|| format!("cell {}", image.img));
                        (
                            index,
                            format!("{} {}  {:.0},{:.0}", index, name, image.loc_x, image.loc_y),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let selected_image = self.skilltree.selected_image;
        let image_count = images.len();
        egui::ScrollArea::vertical()
            .id_salt("sas1_skilltree_image_list")
            .max_height(120.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, label) in &images {
                    if ui
                        .selectable_label(selected_image == Some(*index), label)
                        .clicked()
                    {
                        self.skilltree.image_mode = true;
                        self.skilltree.selected_image = Some(*index);
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            let selected = self.skilltree.selected_image;
            if ui
                .add_enabled(
                    selected.is_some_and(|index| index > 0),
                    egui::Button::new("Up"),
                )
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.skilltree.catalog.as_mut()
            {
                self.skilltree.selected_image = move_skill_image(catalog, index, index - 1);
                self.skilltree.dirty = true;
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|index| index + 1 < image_count),
                    egui::Button::new("Down"),
                )
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.skilltree.catalog.as_mut()
            {
                self.skilltree.selected_image = move_skill_image(catalog, index, index + 1);
                self.skilltree.dirty = true;
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|index| index > 0),
                    egui::Button::new("Back"),
                )
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.skilltree.catalog.as_mut()
            {
                self.skilltree.selected_image = move_skill_image(catalog, index, 0);
                self.skilltree.dirty = true;
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|index| index + 1 < image_count),
                    egui::Button::new("Front"),
                )
                .clicked()
                && let Some(index) = selected
                && image_count > 0
                && let Some(catalog) = self.skilltree.catalog.as_mut()
            {
                self.skilltree.selected_image = move_skill_image(catalog, index, image_count - 1);
                self.skilltree.dirty = true;
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Remove"))
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.skilltree.catalog.as_mut()
            {
                if delete_skill_image(catalog, index) {
                    self.skilltree.selected_image = if catalog.imgs.is_empty() {
                        None
                    } else {
                        Some(index.min(catalog.imgs.len() - 1))
                    };
                    self.skilltree.dirty = true;
                }
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Palette:");
            ui.text_edit_singleline(&mut self.skilltree.palette_search);
        });
        let needle = self.skilltree.palette_search.trim().to_lowercase();
        let filtered: Vec<(i32, String)> = palette
            .iter()
            .filter(|(_, name)| needle.is_empty() || name.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        let selected_palette = self.skilltree.palette_selected;
        let mut add_cell: Option<i32> = None;
        egui::ScrollArea::vertical()
            .id_salt("sas1_skilltree_palette")
            .max_height(160.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if palette.is_empty() {
                    ui.label("logosegs sheet cells are not available.");
                    return;
                }
                for (cell, name) in &filtered {
                    let label = format!("{}  {}", cell, name);
                    let response =
                        ui.selectable_label(selected_palette == Some(*cell as usize), label);
                    if response.clicked() {
                        self.skilltree.palette_selected = Some(*cell as usize);
                    }
                    if response.double_clicked() {
                        add_cell = Some(*cell);
                    }
                }
            });
        let can_add = self
            .skilltree
            .palette_selected
            .is_some_and(|cell| palette.iter().any(|(index, _)| *index == cell as i32));
        if ui
            .add_enabled(can_add, egui::Button::new("Add image at canvas center"))
            .clicked()
        {
            add_cell = self.skilltree.palette_selected.map(|cell| cell as i32);
        }
        if let Some(cell) = add_cell {
            let loc = (self.skilltree.scroll.x, self.skilltree.scroll.y);
            if let Some(catalog) = self.skilltree.catalog.as_mut() {
                let index = add_skill_image(catalog, cell, loc);
                self.skilltree.image_mode = true;
                self.skilltree.selected_image = Some(index);
                self.skilltree.dirty = true;
            }
        }
    }

    fn show_skilltree_inspector(&mut self, ui: &mut Ui, config: &ResalinatedConfig) {
        ui.horizontal(|ui| {
            ui.label("Language:");
            let current = self
                .skilltree
                .language
                .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
            egui::ComboBox::from_id_salt("sas1_skilltree_language")
                .selected_text(SKILLTREE_LANGUAGE_NAMES[current])
                .show_ui(ui, |ui| {
                    for (index, name) in SKILLTREE_LANGUAGE_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.skilltree.language, index, *name);
                    }
                });
        });

        if self.skilltree.image_mode {
            self.show_skilltree_image_inspector(ui);
            ui.separator();
        }

        let language = self
            .skilltree
            .language
            .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
        let selected_node = self.skilltree.selected_node;
        let node_choices: Vec<(i32, String)> = self
            .skilltree
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .nodes
                    .iter()
                    .enumerate()
                    .map(|(index, node)| {
                        (
                            index as i32,
                            format!("{} ({})", node_label(node, language), index),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();

        if selected_node.is_none()
            && !(self.skilltree.image_mode && self.skilltree.selected_image.is_some())
        {
            ui.label("Select a node on the canvas or in the list.");
        }

        let old_ext_key = selected_node.and_then(|index| {
            self.skilltree
                .catalog
                .as_ref()
                .and_then(|catalog| extension_key(catalog, index))
        });
        let mut parent_changes: Vec<(usize, i32)> = Vec::new();
        let mut frame_to: Option<(f32, f32)> = None;
        let mut name_changed = false;
        let mut open_node_icon_picker = false;
        let mut open_loc_table = false;
        if let Some(index) = selected_node {
            let SkillTreeEditor {
                catalog,
                dirty,
                status,
                ..
            } = &mut self.skilltree;
            if let Some(catalog_mut) = catalog.as_mut()
                && let Some(node) = catalog_mut.nodes.get_mut(index)
            {
                ui.heading(format!("Node {} ({})", index, node.type_name()));
                if node.img < 0 {
                    ui.colored_label(
                        Color32::YELLOW,
                        "Disabled (img is -1). Copy can reuse this slot.",
                    );
                }
                let old_name = node.name.clone();
                ui.horizontal(|ui| {
                    ui.label("name");
                    let response = ui.text_edit_singleline(&mut node.name);
                    if response.changed() {
                        if node.name.trim().is_empty() {
                            node.name = old_name.clone();
                        } else if node.name != old_name {
                            name_changed = true;
                            *dirty = true;
                        } else {
                            *dirty = true;
                        }
                    }
                });

                ensure_language_vectors(node);
                ui.label(format!("Title ({})", SKILLTREE_LANGUAGE_NAMES[language]));
                if ui
                    .text_edit_singleline(&mut node.titles[language])
                    .changed()
                {
                    *dirty = true;
                }
                ui.label(format!(
                    "Description ({})",
                    SKILLTREE_LANGUAGE_NAMES[language]
                ));
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut node.descriptions[language]).desired_rows(4),
                    )
                    .changed()
                {
                    *dirty = true;
                }
                ui.label(format!(
                    "Base description ({})",
                    SKILLTREE_LANGUAGE_NAMES[language]
                ));
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut node.base_descriptions[language])
                            .desired_rows(3),
                    )
                    .changed()
                {
                    *dirty = true;
                }
                if ui
                    .button("Edit localization table (13 languages)...")
                    .on_hover_text(
                        "Edit title, description and base description for every language in one table",
                    )
                    .clicked()
                {
                    open_loc_table = true;
                }

                egui::Grid::new("sas1_skilltree_node_fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("type");
                        let current = node_type_name(node.node_type);
                        egui::ComboBox::from_id_salt("sas1_skilltree_node_type")
                            .selected_text(format!("{}: {}", node.node_type, current))
                            .show_ui(ui, |ui| {
                                for type_index in 0..NODE_TYPE_COUNT as i32 {
                                    let label = format!(
                                        "{}: {}",
                                        type_index, NODE_TYPE_NAMES[type_index as usize]
                                    );
                                    if ui
                                        .selectable_value(&mut node.node_type, type_index, label)
                                        .changed()
                                    {
                                        *dirty = true;
                                    }
                                }
                            });
                        ui.end_row();
                        ui.label("value");
                        if ui.add(egui::DragValue::new(&mut node.value)).changed() {
                            *dirty = true;
                        }
                        ui.end_row();
                        ui.label("cost");
                        if ui.add(egui::DragValue::new(&mut node.cost)).changed() {
                            *dirty = true;
                        }
                        ui.end_row();
                        ui.label("x");
                        if ui
                            .add(egui::DragValue::new(&mut node.loc_x).speed(0.5))
                            .changed()
                        {
                            *dirty = true;
                        }
                        ui.end_row();
                        ui.label("y");
                        if ui
                            .add(egui::DragValue::new(&mut node.loc_y).speed(0.5))
                            .changed()
                        {
                            *dirty = true;
                        }
                        ui.end_row();
                        ui.label("image id");
                        ui.horizontal(|ui| {
                            if ui
                                .add(egui::DragValue::new(&mut node.img).range(-1..=512))
                                .changed()
                            {
                                *dirty = true;
                            }
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick a skill icon from the interface sheet")
                                .clicked()
                            {
                                open_node_icon_picker = true;
                            }
                        });
                        ui.end_row();
                    });

                for (slot, label) in [(0usize, "parent 1"), (1usize, "parent 2")] {
                    let current = node.parents[slot];
                    let current_label = if current < 0 {
                        "none".to_string()
                    } else {
                        node_choices
                            .get(current as usize)
                            .map(|(_, name)| name.clone())
                            .unwrap_or_else(|| format!("{} (missing)", current))
                    };
                    ui.horizontal(|ui| {
                        ui.label(label);
                        egui::ComboBox::from_id_salt(("sas1_skilltree_parent", slot))
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(current < 0, "none").clicked()
                                    && current >= 0
                                {
                                    parent_changes.push((slot, -1));
                                }
                                for (choice, name) in &node_choices {
                                    if *choice == index as i32 {
                                        continue;
                                    }
                                    if ui.selectable_label(current == *choice, name).clicked()
                                        && current != *choice
                                    {
                                        parent_changes.push((slot, *choice));
                                    }
                                }
                            });
                    });
                }
                if ui.button("Frame node").clicked() {
                    frame_to = Some((node.loc_x, node.loc_y));
                }
            }
            if let Some(catalog_mut) = catalog.as_mut() {
                for (slot, parent) in parent_changes {
                    match set_skill_node_parent(catalog_mut, index, slot, parent) {
                        Ok(()) => *dirty = true,
                        Err(error) => *status = error,
                    }
                }
            }
        }
        if open_loc_table {
            self.skilltree.localization_table_open = true;
        }

        if open_node_icon_picker {
            let entries = skill_icon_tile_entries(self.skilltree.interface_size);
            let current = selected_node.and_then(|index| {
                self.skilltree
                    .catalog
                    .as_ref()
                    .and_then(|catalog| catalog.nodes.get(index))
                    .map(|node| node.img)
            });
            self.icon_tile_picker.open(
                "sas1_skilltree_node_img",
                "Pick skill icon",
                entries,
                current,
            );
        }
        if self.icon_tile_picker.open {
            let texture = self.skilltree.interface_tex.clone();
            if let Some(result) = self.icon_tile_picker.show(ui.ctx(), texture.as_ref(), &config.style.items) {
                if result.tag == "sas1_skilltree_node_img"
                    && let Some(index) = selected_node
                    && let Some(node) = self
                        .skilltree
                        .catalog
                        .as_mut()
                        .and_then(|catalog| catalog.nodes.get_mut(index))
                {
                    node.img = result.value;
                    self.skilltree.dirty = true;
                }
            }
        }

        if let Some(index) = selected_node {
            if name_changed {
                let new_ext_key = self
                    .skilltree
                    .catalog
                    .as_ref()
                    .and_then(|catalog| extension_key(catalog, index));
                if let (Some(old_key), Some(new_key)) = (old_ext_key, new_ext_key)
                    && old_key != new_key
                {
                    move_ext_key(&mut self.skilltree.ext, &old_key, &new_key);
                    self.skilltree.dirty = true;
                }
            }
            let node_key = self
                .skilltree
                .catalog
                .as_ref()
                .and_then(|catalog| extension_key(catalog, index));
            let SkillTreeEditor {
                catalog,
                ext,
                dirty,
                ..
            } = &mut self.skilltree;
            if let (Some(key), Some(catalog_ref)) = (node_key, catalog.as_ref())
                && let Some(node) = catalog_ref.nodes.get(index)
            {
                let node_is_extended = node.is_extended_type();
                let node_type = node.node_type;
                let base_max = node.max_unlock();
                let max_level = effective_max_level(node, ext);
                ui.separator();
                ui.heading("Extensions");
                ui.small(format!(
                    "Stored in {} under key '{}'. Rank cap: {}. Type {}: {}.",
                    crate::skilltree::SKILLTREE_EXT_FILE,
                    key,
                    max_level,
                    node_type,
                    if node_is_extended {
                        "extended type, gameplay support needs the loader/P2.14 work"
                    } else {
                        "vanilla type"
                    }
                ));
                let remove_empty;
                {
                    let entry = ext.nodes.entry(key.clone()).or_default();
                    let mut override_max = entry.max_level.is_some();
                    if ui
                        .checkbox(&mut override_max, "Override max level")
                        .changed()
                    {
                        if override_max {
                            entry.max_level = Some(max_level.max(1));
                        } else {
                            entry.max_level = None;
                        }
                        *dirty = true;
                    }
                    if let Some(max) = entry.max_level.as_mut()
                        && ui.add(egui::DragValue::new(max).range(1..=99)).changed()
                    {
                        *dirty = true;
                    }
                    let cap = entry.max_level.unwrap_or(base_max).max(1);
                    ui.label(format!("Per-rank affixes (rank 1 to {})", cap));
                    let mut remove_affix = None;
                    for (affix_index, affix) in entry.affixes.iter_mut().enumerate() {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(format!("#{}", affix_index + 1));
                                ui.label("rank");
                                if ui
                                    .add(egui::DragValue::new(&mut affix.rank).range(1..=cap))
                                    .changed()
                                {
                                    *dirty = true;
                                }
                                if ui.button("Remove").clicked() {
                                    remove_affix = Some(affix_index);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("eid");
                                if ui.text_edit_singleline(&mut affix.eid).changed() {
                                    *dirty = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("value");
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut affix.value)
                                            .desired_width(70.0),
                                    )
                                    .changed()
                                {
                                    *dirty = true;
                                }
                                ui.label("duration");
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut affix.duration)
                                            .desired_width(55.0),
                                    )
                                    .changed()
                                {
                                    *dirty = true;
                                }
                                ui.label("property");
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut affix.property)
                                            .desired_width(55.0),
                                    )
                                    .changed()
                                {
                                    *dirty = true;
                                }
                            });
                        });
                    }
                    if let Some(remove) = remove_affix {
                        entry.affixes.remove(remove);
                        *dirty = true;
                    }
                    if ui.button("Add affix").clicked() {
                        entry.affixes.push(SkillAffixExt::default());
                        *dirty = true;
                    }
                    remove_empty = entry.is_empty();
                    if entry.max_level.is_none() && base_max != max_level {
                        ui.small(format!(
                            "Default game max rank for this node type is {}.",
                            base_max
                        ));
                    }
                }
                if remove_empty {
                    ext.nodes.remove(&key);
                }
            }
        }
        if let Some((x, y)) = frame_to {
            self.skilltree.scroll = vec2(x, y);
            self.skilltree.zoom = self.skilltree.zoom.max(0.5);
        }
        ui.separator();
        self.show_skilltree_validation(ui);
    }

    fn show_skilltree_image_inspector(&mut self, ui: &mut Ui) {
        let cells = logosegs_cells(self.sheets.as_ref());
        let Some(index) = self.skilltree.selected_image else {
            ui.label("Background image mode: click a placed image.");
            return;
        };
        let Some(mut image) = self
            .skilltree
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.imgs.get(index))
            .cloned()
        else {
            self.skilltree.selected_image = None;
            return;
        };
        let mut changed = false;
        let mut pick_cell = false;
        ui.heading(format!("Background image {}", index));
        let cell_name = usize::try_from(image.img)
            .ok()
            .and_then(|index| cells.get(index))
            .and_then(|cell| cell.as_ref())
            .map(|cell| cell.name.clone())
            .unwrap_or_else(fallback_sheet_name);
        ui.label(format!("logosegs cell {}  {}", image.img, cell_name));
        egui::Grid::new("sas1_skilltree_image_fields")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("cell");
                ui.horizontal(|ui| {
                    if ui.add(egui::DragValue::new(&mut image.img)).changed() {
                        changed = true;
                    }
                    if ui
                        .small_button("Pick")
                        .on_hover_text("Pick a logosegs sheet cell")
                        .clicked()
                    {
                        pick_cell = true;
                    }
                });
                ui.end_row();
                ui.label("x");
                if ui
                    .add(egui::DragValue::new(&mut image.loc_x).speed(0.5))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();
                ui.label("y");
                if ui
                    .add(egui::DragValue::new(&mut image.loc_y).speed(0.5))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();
                ui.label("rotation");
                if ui
                    .add(egui::DragValue::new(&mut image.rotation).speed(0.01))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();
                ui.label("scale x");
                if ui
                    .add(egui::DragValue::new(&mut image.scale_x).speed(0.01))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();
                ui.label("scale y");
                if ui
                    .add(egui::DragValue::new(&mut image.scale_y).speed(0.01))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button("Scale x1.1").clicked() {
                image.scale_x *= 1.1;
                image.scale_y *= 1.1;
                changed = true;
            }
            if ui.button("Scale /1.1").clicked() {
                image.scale_x /= 1.1;
                image.scale_y /= 1.1;
                changed = true;
            }
            if ui.button("Reset rotation").clicked() {
                image.rotation = 0.0;
                changed = true;
            }
        });
        if pick_cell {
            let entries = logosegs_cell_entries(&cells);
            self.choice_picker.open(
                "sas1_skilltree_image_cell",
                "Pick background image cell",
                entries,
                Some(image.img),
                None,
            );
        }
        if self.choice_picker.open {
            if let Some(result) = self.choice_picker.show(ui.ctx()) {
                if result.tag == "sas1_skilltree_image_cell" {
                    image.img = result.value;
                    changed = true;
                }
            }
        }
        if changed
            && let Some(catalog) = self.skilltree.catalog.as_mut()
            && let Some(slot) = catalog.imgs.get_mut(index)
        {
            *slot = image;
            self.skilltree.dirty = true;
        }
    }

    fn show_skilltree_validation(&mut self, ui: &mut Ui) {
        let issues = self
            .skilltree
            .catalog
            .as_ref()
            .map(|catalog| validate_skilltree(catalog, &self.skilltree.ext))
            .unwrap_or_default();
        let errors: Vec<&crate::skilltree::SkillTreeIssue> = issues
            .iter()
            .filter(|issue| issue.level == IssueLevel::Error)
            .collect();
        let warnings: Vec<&crate::skilltree::SkillTreeIssue> = issues
            .iter()
            .filter(|issue| issue.level == IssueLevel::Warning)
            .collect();
        ui.heading(format!(
            "Validation ({} errors, {} warnings)",
            errors.len(),
            warnings.len()
        ));
        if issues.is_empty() {
            ui.small("No structural issues found.");
            return;
        }
        let mut select = None;
        for issue in &errors {
            let label = egui::RichText::new(format!("- {}", issue.message))
                .color(Color32::from_rgb(255, 90, 90));
            if let Some(node) = issue.node {
                let response = ui.add(egui::Label::new(label).wrap().sense(Sense::click()));
                if response.clicked() {
                    select = Some(node);
                }
            } else {
                ui.add(egui::Label::new(label).wrap());
            }
        }
        if !warnings.is_empty() {
            egui::CollapsingHeader::new(format!("Warnings ({})", warnings.len()))
                .default_open(false)
                .show(ui, |ui| {
                    for issue in &warnings {
                        let label = egui::RichText::new(format!("- {}", issue.message))
                            .color(Color32::YELLOW);
                        if let Some(node) = issue.node {
                            let response =
                                ui.add(egui::Label::new(label).wrap().sense(Sense::click()));
                            if response.clicked() {
                                select = Some(node);
                            }
                        } else {
                            ui.add(egui::Label::new(label).wrap());
                        }
                    }
                });
        }
        if let Some(node) = select {
            self.skilltree.select_node(node);
        }
    }

    fn show_skilltree_canvas(&mut self, ui: &mut Ui) {
        let cells = logosegs_cells(self.sheets.as_ref());
        let (interface_tex, interface_size, logosegs_tex, logosegs_size) = {
            let editor = &self.skilltree;
            (
                editor.interface_tex.clone(),
                editor.interface_size,
                editor.logosegs_tex.clone(),
                editor.logosegs_size,
            )
        };
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 22, 26));

        // Process a pending frame-all once the viewport size is known.
        if self.skilltree.frame_all_requested {
            self.skilltree.frame_all_requested = false;
            if let Some(catalog) = self.skilltree.catalog.as_ref() {
                let enabled: Vec<(f32, f32)> = catalog
                    .nodes
                    .iter()
                    .filter(|node| node.img >= 0)
                    .map(|node| (node.loc_x, node.loc_y))
                    .collect();
                if !enabled.is_empty() {
                    let mut min_x = f32::INFINITY;
                    let mut min_y = f32::INFINITY;
                    let mut max_x = f32::NEG_INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for (x, y) in enabled {
                        min_x = min_x.min(x);
                        min_y = min_y.min(y);
                        max_x = max_x.max(x);
                        max_y = max_y.max(y);
                    }
                    let width = (max_x - min_x + 256.0).max(256.0);
                    let height = (max_y - min_y + 256.0).max(256.0);
                    let fit_x = (rect.width() - 60.0).max(80.0) / width;
                    let fit_y = (rect.height() - 60.0).max(80.0) / height;
                    self.skilltree.zoom = fit_x.min(fit_y).clamp(0.05, 2.0);
                    self.skilltree.scroll = vec2((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
                }
            }
        }

        let show_incomplete = self.skilltree.show_incomplete;
        let language = self
            .skilltree
            .language
            .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
        let SkillTreeEditor {
            catalog,
            ext: _,
            dirty,
            status,
            selected_node,
            selected_nodes,
            scroll,
            zoom,
            image_mode,
            selected_image,
            box_select,
            drag_mode,
            image_handles,
            ..
        } = &mut self.skilltree;

        let pointer_on_canvas = response.hovered() || response.is_pointer_button_down_on();
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let primary_pressed = ui.input(|input| input.pointer.primary_pressed());
        let primary_down = ui.input(|input| input.pointer.primary_down());
        let primary_released = ui.input(|input| input.pointer.primary_released());
        let middle_down = ui.input(|input| input.pointer.middle_down());
        let delta = ui.input(|input| input.pointer.delta());
        let ctrl = ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
        let shift = ui.input(|input| input.modifiers.shift);

        if pointer_on_canvas
            && !image_handles.active()
            && let Some(p) = pointer
        {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel.abs() > 0.01 {
                let old_zoom = *zoom;
                let factor = (1.0 + wheel * 0.0015).clamp(0.5, 1.5);
                let new_zoom = (old_zoom * factor).clamp(0.05, 4.0);
                if (new_zoom - old_zoom).abs() > f32::EPSILON {
                    let world_before = (p - rect.center()) / old_zoom + *scroll;
                    *scroll = world_before - (p - rect.center()) / new_zoom;
                    *zoom = new_zoom;
                }
            }
            if middle_down && delta != Vec2::ZERO {
                *scroll -= delta / *zoom;
            }
        }

        let zoom_now = *zoom;
        let scroll_now = *scroll;
        let world_at = |screen: Pos2| -> Vec2 { (screen - rect.center()) / zoom_now + scroll_now };
        let screen_to_world = |w: Vec2| -> Pos2 { rect.center() + (w - scroll_now) * zoom_now };

        if *image_mode
            && let Some(catalog) = catalog.as_mut()
        {
            if let Some((press, egui::PointerButton::Primary, _)) = pressed_at(ui, &response) {
                let frame_of = |index: Option<usize>| {
                    let image = catalog.imgs.get(index?)?;
                    let cell = cells.get(usize::try_from(image.img).ok()?)?.as_ref()?;
                    let anchor = screen_to_world(vec2(image.loc_x, image.loc_y));
                    Some(image_frame(cell, image, anchor, zoom_now))
                };
                let grip = frame_of(*selected_image).and_then(|frame| frame.grip_at(press, Rules::ALL));
                if grip.is_none() {
                    *selected_image = image_at(catalog, &cells, world_at(press));
                }
                if let (Some(index), Some(frame)) = (*selected_image, frame_of(*selected_image)) {
                    let start = (index, image_placement(&catalog.imgs[index]));
                    image_handles.begin(grip.unwrap_or(Grip::Move), press, frame, Rules::ALL, 1.0, start);
                }
            }
            let selected = selected_image
                .and_then(|index| Some((index, image_placement(catalog.imgs.get(index)?))));
            if let Some((index, placement)) = drive(image_handles, ui, &response, selected, zoom_now)
                && let Some(image) = catalog.imgs.get_mut(index)
                && image_placement(image) != placement
            {
                (image.loc_x, image.loc_y) = placement.loc.into();
                (image.scale_x, image.scale_y) = placement.scale.into();
                image.rotation = placement.rotation;
                *dirty = true;
            }
        }

        if pointer_on_canvas
            && let Some(p) = pointer
            && let Some(catalog_ref) = catalog.as_mut()
        {
            let world = world_at(p);
            let hovered_node = if *image_mode {
                None
            } else {
                node_at(catalog_ref, world)
            };
            if primary_pressed && !*image_mode {
                if ctrl {
                    if let Some(hover) = hovered_node {
                        if let Some(selected) = *selected_node {
                            match toggle_skill_node_parent(catalog_ref, selected, hover) {
                                Ok(true) => {
                                    *dirty = true;
                                    *status = format!(
                                        "Updated parents of node {} with node {}.",
                                        selected, hover
                                    );
                                }
                                Ok(false) => {}
                                Err(error) => *status = error,
                            }
                        } else {
                            *selected_node = Some(hover);
                            selected_nodes.clear();
                            selected_nodes.insert(hover);
                        }
                    }
                    *drag_mode = SkillTreeDrag::None;
                    *box_select = None;
                } else if let Some(hover) = hovered_node {
                    if shift {
                        if !selected_nodes.remove(&hover) {
                            selected_nodes.insert(hover);
                        }
                        *selected_node = if selected_nodes.contains(&hover) {
                            Some(hover)
                        } else {
                            selected_nodes.iter().next().copied()
                        };
                    } else if !selected_nodes.contains(&hover) {
                        selected_nodes.clear();
                        selected_nodes.insert(hover);
                        *selected_node = Some(hover);
                    } else {
                        *selected_node = Some(hover);
                    }
                    *drag_mode = SkillTreeDrag::Nodes;
                    *box_select = None;
                } else {
                    if !shift {
                        selected_nodes.clear();
                        *selected_node = None;
                    }
                    *box_select = Some((p, p));
                    *drag_mode = SkillTreeDrag::Box;
                }
            }
            if primary_down {
                match *drag_mode {
                    SkillTreeDrag::Nodes if delta != Vec2::ZERO => {
                        for index in selected_nodes.iter() {
                            if let Some(node) = catalog_ref.nodes.get_mut(*index)
                                && node.img >= 0
                            {
                                node.loc_x += delta.x / zoom_now;
                                node.loc_y += delta.y / zoom_now;
                                *dirty = true;
                            }
                        }
                    }
                    SkillTreeDrag::Box => {
                        if let Some((_, current)) = box_select.as_mut() {
                            *current = p;
                        }
                    }
                    _ => {}
                }
            }
            if primary_released {
                if *drag_mode == SkillTreeDrag::Box
                    && let Some((start, end)) = box_select.take()
                {
                    let select_rect = Rect::from_two_pos(start, end);
                    if select_rect.width() > 3.0 || select_rect.height() > 3.0 {
                        if !shift {
                            selected_nodes.clear();
                        }
                        for (index, node) in catalog_ref.nodes.iter().enumerate() {
                            if node.img < 0 {
                                continue;
                            }
                            let center = screen_to_world(vec2(node.loc_x, node.loc_y));
                            if select_rect.contains(center) {
                                selected_nodes.insert(index);
                            }
                        }
                        *selected_node = selected_nodes.iter().next().copied();
                    }
                }
                *drag_mode = SkillTreeDrag::None;
                *box_select = None;
            }
        }

        // Drawing phase: take immutable snapshots of transient state.
        let zoom_draw = *zoom;
        let scroll_draw = *scroll;
        let to_screen =
            |x: f32, y: f32| -> Pos2 { rect.center() + (vec2(x, y) - scroll_draw) * zoom_draw };
        let world_draw =
            |screen: Pos2| -> Vec2 { (screen - rect.center()) / zoom_draw + scroll_draw };
        let hovered_node = if *image_mode {
            None
        } else {
            pointer.and_then(|p| {
                if rect.contains(p) {
                    catalog
                        .as_ref()
                        .and_then(|catalog| node_at(catalog, world_draw(p)))
                } else {
                    None
                }
            })
        };

        let Some(catalog_ref) = catalog.as_ref() else {
            return;
        };

        // Background image layers.
        let mut selected_frame = None;
        if let Some(texture) = &logosegs_tex {
            for (index, image) in catalog_ref.imgs.iter().enumerate() {
                let Ok(cell_index) = usize::try_from(image.img) else {
                    continue;
                };
                let Some(Some(cell)) = cells.get(cell_index) else {
                    continue;
                };
                let Some(uv) = cell_uv(cell, logosegs_size) else {
                    continue;
                };
                let anchor = to_screen(image.loc_x, image.loc_y);
                let frame = image_frame(cell, image, anchor, zoom_draw);
                let corners = frame.corners();
                draw_rotated_image(
                    &painter,
                    texture,
                    corners,
                    uv,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                );
                if *image_mode && *selected_image == Some(index) {
                    for edge in 0..4 {
                        painter.line_segment(
                            [corners[edge], corners[(edge + 1) % 4]],
                            Stroke::new(2.0, Color32::from_rgb(80, 220, 120)),
                        );
                    }
                    selected_frame = Some(frame);
                }
            }
        }

        // Parent links.
        let link_stroke = Stroke::new(
            (2.0 * zoom_draw).max(1.0),
            Color32::from_rgba_unmultiplied(220, 220, 220, 170),
        );
        for node in &catalog_ref.nodes {
            if node.img < 0 {
                continue;
            }
            let child = to_screen(node.loc_x, node.loc_y);
            for parent in node.parents {
                if parent < 0 {
                    continue;
                }
                let Some(parent_node) = catalog_ref.nodes.get(parent as usize) else {
                    continue;
                };
                if parent_node.img < 0 {
                    continue;
                }
                let parent_pos = to_screen(parent_node.loc_x, parent_node.loc_y);
                let direction = child - parent_pos;
                let distance = direction.length();
                if distance <= 0.01 {
                    continue;
                }
                let trim = 66.0 * zoom_draw;
                if distance <= trim * 2.0 {
                    painter.line_segment([parent_pos, child], link_stroke);
                } else {
                    let unit = direction / distance;
                    painter
                        .line_segment([parent_pos + unit * trim, child - unit * trim], link_stroke);
                }
            }
        }

        // Node icons.
        let icon_size = 128.0 * zoom_draw;
        for (index, node) in catalog_ref.nodes.iter().enumerate() {
            if node.img < 0 {
                continue;
            }
            let center = to_screen(node.loc_x, node.loc_y);
            let margin = icon_size + 8.0;
            if center.x < rect.left() - margin
                || center.y < rect.top() - margin
                || center.x > rect.right() + margin
                || center.y > rect.bottom() + margin
            {
                continue;
            }
            let tint = color32(node_tint(node.node_type));
            let icon_rect = Rect::from_center_size(center, Vec2::splat(icon_size));
            let uv = skill_icon_uv(node.img, interface_size);
            match (&interface_tex, uv) {
                (Some(texture), Some(uv)) => {
                    painter.image(texture.id(), icon_rect, uv, tint);
                }
                _ => {
                    painter.rect_filled(icon_rect, 4.0, tint.gamma_multiply(0.55));
                    painter.rect_stroke(
                        icon_rect,
                        4.0,
                        Stroke::new(1.0, Color32::from_white_alpha(120)),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        center,
                        Align2::CENTER_CENTER,
                        node.img.to_string(),
                        FontId::proportional((16.0 * zoom_draw).clamp(8.0, 32.0)),
                        Color32::BLACK,
                    );
                }
            }
            let selected = *selected_node == Some(index) || selected_nodes.contains(&index);
            if selected {
                painter.rect_stroke(
                    icon_rect.expand(4.0),
                    4.0,
                    Stroke::new(2.5, Color32::from_rgb(60, 220, 110)),
                    StrokeKind::Inside,
                );
            } else if hovered_node == Some(index) {
                painter.rect_stroke(
                    icon_rect.expand(4.0),
                    4.0,
                    Stroke::new(1.5, Color32::from_rgba_unmultiplied(60, 220, 110, 180)),
                    StrokeKind::Inside,
                );
            }
        }

        // Incomplete desc highlight and selection labels.
        for (index, node) in catalog_ref.nodes.iter().enumerate() {
            if node.img < 0 {
                continue;
            }
            let center = to_screen(node.loc_x, node.loc_y);
            let icon_rect = Rect::from_center_size(center, Vec2::splat(icon_size));
            if show_incomplete && node.descriptions.first().is_none_or(String::is_empty) {
                painter.rect_stroke(
                    icon_rect.expand(10.0),
                    4.0,
                    Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 230, 0, 180)),
                    StrokeKind::Inside,
                );
            }
            if *selected_node == Some(index) || hovered_node == Some(index) {
                let label = format!("{} ({})", node_label(node, language), index);
                painter.text(
                    pos2(center.x, icon_rect.bottom() + 12.0),
                    Align2::CENTER_TOP,
                    label,
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }
        }

        // Box selection overlay.
        if *drag_mode == SkillTreeDrag::Box
            && let Some((start, end)) = *box_select
        {
            let selection = Rect::from_two_pos(start, end);
            painter.rect_filled(
                selection,
                0.0,
                Color32::from_rgba_unmultiplied(80, 160, 255, 40),
            );
            painter.rect_stroke(
                selection,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(90, 170, 255)),
                StrokeKind::Inside,
            );
        }

        if let Some(frame) = selected_frame {
            frame.paint_handles(&painter, Rules::ALL);
            image_handles.set_cursor(ui, &response, &frame, Rules::ALL, true);
        }

        // Canvas overlays.
        let mode_hint = if *image_mode {
            format!("Backgrounds: click/drag to move, middle drag pan, wheel zoom.\nOn the selected image drag just outside a corner to rotate (Shift snaps), {KEYS_HINT}")
        } else {
            "Nodes: drag to move, Ctrl+click sets parent, Shift+click multi-select, middle drag pan, wheel zoom".to_string()
        };
        crate::tabs::map::paint_canvas_badge(
            &painter,
            rect.left_top() + vec2(6.0, 6.0),
            false,
            mode_hint,
            Color32::from_white_alpha(190),
            rect.width() - 12.0,
        );
        if let Some(p) = pointer
            && rect.contains(p)
        {
            let world = world_at(p);
            let mut info = format!(
                "zoom {:.2}  world {:.0},{:.0}  cell {},{ }",
                zoom_draw,
                world.x,
                world.y,
                world.x / 64.0,
                world.y / 32.0
            );
            if let Some(hover) = hovered_node
                && let Some(node) = catalog_ref.nodes.get(hover)
            {
                info.push_str(&format!(
                    "  node {}: {} [type {} {}]",
                    hover,
                    node.name,
                    node.node_type,
                    node.type_name()
                ));
            }
            painter.text(
                rect.left_bottom() + vec2(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                info,
                FontId::proportional(12.0),
                Color32::from_white_alpha(170),
            );
        }
    }
}

fn node_titles_match(node: &SkillNode, needle: &str) -> bool {
    node.titles
        .iter()
        .any(|title| title.to_lowercase().contains(needle))
        || node
            .descriptions
            .iter()
            .any(|desc| desc.to_lowercase().contains(needle))
}

fn ensure_language_vectors(node: &mut SkillNode) {
    let count = SKILLTREE_LANGUAGE_NAMES.len();
    node.titles.resize(count, String::new());
    node.descriptions.resize(count, String::new());
    node.base_descriptions.resize(count, String::new());
}
