//! Salt and Sacrifice skill tree tab.

use crate::anim_history::ui_history_signature;
use crate::skilltree::{
    IssueLevel, MAX_SKILL_NODES, SKILLTREE_LANGUAGE_NAMES, SkillTreeDrag, SkillTreeIssue,
};
use crate::skilltree_sas2::{
    LogosCell, SkillTreeSas2Editor, add_image, add_node, delete_image, disable_node,
    duplicate_node, enable_node, extension_key, is_stat_node, max_rank_override, move_image,
    set_node_parent, toggle_node_parent, validate_catalog,
};
use crate::skilltree::move_ext_key;
use crate::tabs::transform::{BoxFrame, Grip, KEYS_HINT, Placement, Rules, drive, pressed_at};
use eframe::egui;
use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
    pos2, vec2,
};
use sas_parser::sas1::skilltree_ext::SkillTreeExtFile;
use sas_parser::skilltree::{
    NODE_TYPE_COUNT, NODE_TYPE_NAMES, SkillImg, SkillNode, SkillTreeCatalog, node_type_name,
    skill_icon_index,
};
use sas_parser::subflags::SubFlagDefCatalog;
use sas_parser::xtexture::XTextureRaw;
use sas_parser::xnb_loader::load_texture_from_path;

fn color32(rgb: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (rgb[0] * 255.0).clamp(0.0, 255.0) as u8,
        (rgb[1] * 255.0).clamp(0.0, 255.0) as u8,
        (rgb[2] * 255.0).clamp(0.0, 255.0) as u8,
    )
}

fn node_tint(node_type: i32) -> [f32; 3] {
    match node_type {
        0 | 2 | 4 => [1.0, 0.9, 0.8],
        1 | 3 | 8 => [0.8, 1.0, 0.9],
        5 | 6 | 7 => [0.9, 0.8, 1.0],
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
    if node.is_disabled() {
        "____".to_string()
    } else {
        node_title(node, language)
    }
}

fn icon_uv(node_type: i32, size: [usize; 2]) -> Option<Rect> {
    let index = skill_icon_index(node_type);
    if index < 0 {
        return None;
    }
    let cell = index;
    let x = (cell / 16) * 128;
    let y = (cell % 16) * 128;
    if x + 128 > size[0] as i32 || y + 128 > size[1] as i32 || size[0] == 0 || size[1] == 0 {
        return None;
    }
    let w = size[0] as f32;
    let h = size[1] as f32;
    Some(Rect::from_min_max(
        pos2(x as f32 / w, y as f32 / h),
        pos2((x + 128) as f32 / w, (y + 128) as f32 / h),
    ))
}

fn cell_uv(cell: &LogosCell, size: [usize; 2]) -> Option<Rect> {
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

fn image_local_corners(cell: &LogosCell, image: &SkillImg) -> [(f32, f32); 4] {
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

fn image_frame(cell: &LogosCell, image: &SkillImg, anchor: Pos2, zoom: f32) -> BoxFrame {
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

fn point_in_image(cells: &[Option<LogosCell>], image: &SkillImg, world: Vec2) -> bool {
    let Ok(index) = usize::try_from(image.img) else {
        return false;
    };
    let Some(Some(cell)) = cells.get(index) else {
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
    cells: &[Option<LogosCell>],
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
            !node.is_disabled()
                && (world.x - node.loc_x).abs() <= 64.0
                && (world.y - node.loc_y).abs() <= 64.0
        })
        .map(|(index, _)| index)
}

impl SkillTreeSas2Editor {
    pub fn show_skilltree(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if !ctx.text_edit_focused() {
            let ctrl = ctx.input(|input| input.modifiers.ctrl || input.modifiers.command);
            let shift = ctx.input(|input| input.modifiers.shift);
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Z)) {
                if shift {
                    self.pending_redo = true;
                } else {
                    self.pending_undo = true;
                }
            }
            if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Y)) {
                self.pending_redo = true;
            }
        }

        let Some(root) = self.root.clone() else {
            ui.centered_and_justified(|ui| {
                crate::tabs::utils::not_loaded(ui, "Set the Salt and Sacrifice game folder to edit the skill tree.");
            });
            return;
        };
        self.ensure_textures(ctx, &root);

        egui::Panel::top("sas2_skilltree_toolbar")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .show(ui, |ui| {
                self.show_toolbar(ui);
            });

        if self.catalog.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    ui.label("No skill tree loaded.");
                    if !self.status.is_empty() {
                        ui.colored_label(Color32::LIGHT_BLUE, &self.status);
                    }
                    if ui.button("Reload").clicked() {
                        self.reload(&root);
                    }
                });
            return;
        }

        egui::Panel::left("sas2_skilltree_left")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(280.0)
            .min_size(210.0)
            .show(ui, |ui| {
                self.show_left(ui);
            });

        egui::Panel::right("sas2_skilltree_inspector")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(380.0)
            .min_size(300.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("sas2_skilltree_inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.show_inspector(ui);
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .show(ui, |ui| {
                self.show_canvas(ui);
            });

        self.show_localization_windows(ctx);

        if self.pending_undo {
            self.pending_undo = false;
            self.undo_history();
        } else if self.pending_redo {
            self.pending_redo = false;
            self.redo_history();
        }
        let signature = ui_history_signature(ui.ctx());
        let time = ui.input(|input| input.time);
        self.observe_history(signature, time);
    }

    pub(crate) fn ensure_textures(&mut self, ctx: &egui::Context, root: &std::path::Path) {
        if self.texture_root.as_deref() == Some(root) {
            return;
        }
        self.texture_root = Some(root.to_path_buf());
        self.interface_tex = None;
        self.interface_size = [0, 0];
        self.logos_tex = None;
        self.logos_size = [0, 0];
        self.logos_cells.clear();

        let interface_path = root.join("Content/gfx/interface.xnb");
        if let Ok(image) = load_texture_from_path(interface_path.to_str().unwrap_or("")) {
            let size = [image.width() as usize, image.height() as usize];
            let pixels = image.into_vec();
            let color = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
            self.interface_size = size;
            self.interface_tex =
                Some(ctx.load_texture("sas2_skilltree_interface", color, Default::default()));
        }
        let logos_path = root.join("Content/gfx/logos.xnb");
        if let Ok(image) = load_texture_from_path(logos_path.to_str().unwrap_or("")) {
            let size = [image.width() as usize, image.height() as usize];
            let pixels = image.into_vec();
            let color = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
            self.logos_size = size;
            self.logos_tex = Some(ctx.load_texture("sas2_skilltree_logos", color, Default::default()));
        }
        let flags_path = root.join("Content/gfx/flagdefs.zfd");
        let logos_zsx = root.join("Content/gfx/logos.zsx");
        if let Ok(flags) = SubFlagDefCatalog::load_from_path(&flags_path)
            && let Ok(raw) = XTextureRaw::load_from_path(&logos_zsx, &flags)
        {
            self.logos_cells = raw
                .cells
                .into_iter()
                .map(|cell| {
                    cell.map(|cell| LogosCell {
                        name: cell.name().into_owned(),
                        x: cell.src_rect.0,
                        y: cell.src_rect.1,
                        width: cell.src_rect.2,
                        height: cell.src_rect.3,
                        origin_x: cell.origin.0,
                        origin_y: cell.origin.1,
                    })
                })
                .collect();
        }
    }

    fn show_toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Skill tree (Salt and Sacrifice)");
            ui.separator();
            if ui
                .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                .on_hover_text("Undo skill tree edit (Ctrl+Z)")
                .clicked()
            {
                self.pending_undo = true;
            }
            if ui
                .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                .on_hover_text("Redo skill tree edit (Ctrl+Y or Ctrl+Shift+Z)")
                .clicked()
            {
                self.pending_redo = true;
            }
            ui.separator();
            if ui.button("Frame all").clicked() {
                self.frame_all_requested = true;
            }
            if ui.button("Zoom -").clicked() {
                self.zoom = (self.zoom / 1.1).clamp(0.05, 4.0);
            }
            if ui.button("Zoom +").clicked() {
                self.zoom = (self.zoom * 1.1).clamp(0.05, 4.0);
            }
            let mode = if self.image_mode {
                "Mode: Backgrounds"
            } else {
                "Mode: Nodes"
            };
            if ui
                .selectable_label(self.image_mode, mode)
                .on_hover_text("Switch between node editing and background image editing")
                .clicked()
            {
                self.image_mode = !self.image_mode;
            }
            ui.checkbox(&mut self.show_incomplete, "Show incomplete");
            if ui
                .selectable_label(self.localization.table_open, "Localization table")
                .on_hover_text("Edit all 13 languages of the selected node")
                .clicked()
            {
                self.localization.table_open = !self.localization.table_open;
            }
            if ui
                .selectable_label(self.localization.json_open, "Localization JSON...")
                .on_hover_text("Import or export the 13-language text table for every node")
                .clicked()
            {
                self.localization.json_open = !self.localization.json_open;
                if self.localization.json_open
                    && self.localization.text.is_empty()
                    && let Ok(text) = self.export_localization()
                {
                    self.localization.text = text;
                }
            }
            ui.separator();
            if ui.button("Reload from disk").clicked()
                && let Some(root) = self.root.clone()
            {
                self.reload(&root);
            }
            if ui
                .add_enabled(self.vanilla.is_some(), egui::Button::new("Revert to vanilla"))
                .clicked()
            {
                self.revert_to_vanilla();
            }
            if self.dirty {
                ui.colored_label(Color32::YELLOW, "Modified (saved with the preset)");
            }
        });
        if !self.status.is_empty() {
            let color = if self.status.starts_with("Failed") {
                Color32::RED
            } else {
                Color32::LIGHT_BLUE
            };
            ui.colored_label(color, &self.status);
        }
    }

    fn show_left(&mut self, ui: &mut Ui) {
        ui.heading("Nodes");
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut self.node_search);
        });
        let language = self
            .language
            .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
        let needle = self.node_search.trim().to_lowercase();
        let visible: Vec<usize> = self
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, node)| {
                        needle.is_empty()
                            || node.name.to_lowercase().contains(&needle)
                            || node
                                .titles
                                .iter()
                                .any(|title| title.to_lowercase().contains(&needle))
                            || node
                                .descriptions
                                .iter()
                                .any(|desc| desc.to_lowercase().contains(&needle))
                    })
                    .map(|(index, _)| index)
                    .collect()
            })
            .unwrap_or_default();
        let selected = self.selected_node;
        let row_height = ui
            .text_style_height(&egui::TextStyle::Body)
            .max(ui.spacing().interact_size.y);
        egui::ScrollArea::vertical()
            .id_salt("sas2_skilltree_nodes")
            .max_height(330.0)
            .auto_shrink([false, false])
            .show_rows(ui, row_height, visible.len(), |ui, row_range| {
                for row in row_range {
                    let index = visible[row];
                    let label = match self.catalog.as_ref().and_then(|c| c.nodes.get(index)) {
                        Some(node) => format!("{} ({})", node_label(node, language), index),
                        None => continue,
                    };
                    if ui
                        .add(egui::Button::selectable(selected == Some(index), label).truncate())
                        .clicked()
                    {
                        self.select_node(index);
                    }
                }
            });
        if let Some(catalog) = self.catalog.as_ref() {
            let disabled = catalog.nodes.iter().filter(|n| n.is_disabled()).count();
            let described = catalog
                .nodes
                .iter()
                .filter(|n| !n.is_disabled() && n.descriptions.first().is_some_and(|d| !d.is_empty()))
                .count();
            let enabled = catalog.nodes.len().saturating_sub(disabled);
            ui.small(format!(
                "Enabled {}  Disabled {}  Described {}/{}  Limit {}",
                enabled, disabled, described, enabled, MAX_SKILL_NODES
            ));
        }

        ui.horizontal_wrapped(|ui| {
            let can_new = self
                .catalog
                .as_ref()
                .is_some_and(|catalog| catalog.nodes.len() < MAX_SKILL_NODES);
            if ui
                .add_enabled(can_new, egui::Button::new("New"))
                .on_hover_text("Add a blank node at the center of the canvas")
                .clicked()
            {
                let loc = (self.scroll.x, self.scroll.y);
                if let Some(catalog) = self.catalog.as_mut()
                    && let Some(index) = add_node(catalog, loc)
                {
                    self.dirty = true;
                    self.select_node(index);
                }
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Copy"))
                .on_hover_text("Duplicate the selected node, reusing a disabled slot")
                .clicked()
                && let Some(index) = selected
            {
                let result = self
                    .catalog
                    .as_mut()
                    .ok_or("No skill tree loaded.".to_string())
                    .and_then(|catalog| duplicate_node(catalog, index));
                match result {
                    Ok(Some(new_index)) => {
                        self.dirty = true;
                        self.select_node(new_index);
                    }
                    Ok(None) => {}
                    Err(error) => self.status = error,
                }
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Disable"))
                .on_hover_text("Set type to -1 and clear links; the game skips disabled nodes")
                .clicked()
                && let Some(index) = selected
            {
                let result = self
                    .catalog
                    .as_mut()
                    .ok_or("No skill tree loaded.".to_string())
                    .and_then(|catalog| disable_node(catalog, index));
                match result {
                    Ok(()) => {
                        self.dirty = true;
                        self.selected_node = None;
                        self.selected_nodes.clear();
                        self.status = format!("Disabled node {}.", index);
                    }
                    Err(error) => self.status = error,
                }
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|index| {
                        self.catalog
                            .as_ref()
                            .and_then(|catalog| catalog.nodes.get(index))
                            .is_some_and(|node| node.is_disabled())
                    }),
                    egui::Button::new("Enable"),
                )
                .clicked()
                && let Some(index) = selected
            {
                let result = self
                    .catalog
                    .as_mut()
                    .ok_or("No skill tree loaded.".to_string())
                    .and_then(|catalog| enable_node(catalog, index));
                match result {
                    Ok(()) => {
                        self.dirty = true;
                        self.status = format!("Enabled node {} (type reset to 0).", index);
                    }
                    Err(error) => self.status = error,
                }
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Frame"))
                .clicked()
                && let Some(index) = selected
                && let Some(node) = self
                    .catalog
                    .as_ref()
                    .and_then(|catalog| catalog.nodes.get(index))
            {
                self.scroll = vec2(node.loc_x, node.loc_y);
                self.zoom = self.zoom.max(0.5);
            }
        });
        ui.separator();
        self.show_images(ui);
    }

    fn show_images(&mut self, ui: &mut Ui) {
        ui.heading("Background images");
        ui.small("Uses the logos sheet. Images draw under nodes at 35% alpha.");
        let images: Vec<(usize, String)> = self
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
                            .and_then(|index| self.logos_cells.get(index))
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
        let selected = self.selected_image;
        let image_count = images.len();
        egui::ScrollArea::vertical()
            .id_salt("sas2_skilltree_image_list")
            .max_height(120.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, label) in &images {
                    if ui.selectable_label(selected == Some(*index), label).clicked() {
                        self.image_mode = true;
                        self.selected_image = Some(*index);
                    }
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(selected.is_some_and(|i| i > 0), egui::Button::new("Up"))
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.catalog.as_mut()
            {
                self.selected_image = move_image(catalog, index, index - 1);
                self.dirty = true;
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|i| i + 1 < image_count),
                    egui::Button::new("Down"),
                )
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.catalog.as_mut()
            {
                self.selected_image = move_image(catalog, index, index + 1);
                self.dirty = true;
            }
            if ui
                .add_enabled(selected.is_some_and(|i| i > 0), egui::Button::new("Back"))
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.catalog.as_mut()
            {
                self.selected_image = move_image(catalog, index, 0);
                self.dirty = true;
            }
            if ui
                .add_enabled(
                    selected.is_some_and(|i| i + 1 < image_count),
                    egui::Button::new("Front"),
                )
                .clicked()
                && let Some(index) = selected
                && image_count > 0
                && let Some(catalog) = self.catalog.as_mut()
            {
                self.selected_image = move_image(catalog, index, image_count - 1);
                self.dirty = true;
            }
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Remove"))
                .clicked()
                && let Some(index) = selected
                && let Some(catalog) = self.catalog.as_mut()
                && delete_image(catalog, index)
            {
                self.selected_image = if catalog.imgs.is_empty() {
                    None
                } else {
                    Some(index.min(catalog.imgs.len() - 1))
                };
                self.dirty = true;
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Palette:");
            ui.text_edit_singleline(&mut self.palette_search);
        });
        let needle = self.palette_search.trim().to_lowercase();
        let palette: Vec<(i32, String)> = self
            .logos_cells
            .iter()
            .enumerate()
            .filter_map(|(index, cell)| {
                let cell = cell.as_ref()?;
                if !needle.is_empty() && !cell.name.to_lowercase().contains(&needle) {
                    return None;
                }
                Some((index as i32, cell.name.clone()))
            })
            .collect();
        let selected_palette = self.palette_selected;
        let mut add_cell: Option<i32> = None;
        egui::ScrollArea::vertical()
            .id_salt("sas2_skilltree_palette")
            .max_height(160.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.logos_cells.is_empty() {
                    ui.label("logos.zsx cells are not available.");
                    return;
                }
                for (cell, name) in &palette {
                    let response =
                        ui.selectable_label(selected_palette == Some(*cell as usize), format!("{}  {}", cell, name));
                    if response.clicked() {
                        self.palette_selected = Some(*cell as usize);
                    }
                    if response.double_clicked() {
                        add_cell = Some(*cell);
                    }
                }
            });
        let can_add = self
            .palette_selected
            .is_some_and(|cell| (cell as i32) < self.logos_cells.len() as i32);
        if ui
            .add_enabled(can_add, egui::Button::new("Add image at canvas center"))
            .clicked()
        {
            add_cell = self.palette_selected.map(|cell| cell as i32);
        }
        if let Some(cell) = add_cell {
            let loc = (self.scroll.x, self.scroll.y);
            if let Some(catalog) = self.catalog.as_mut() {
                let index = add_image(catalog, cell, loc);
                self.image_mode = true;
                self.selected_image = Some(index);
                self.dirty = true;
            }
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Language:");
            let current = self
                .language
                .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
            egui::ComboBox::from_id_salt("sas2_skilltree_language")
                .selected_text(SKILLTREE_LANGUAGE_NAMES[current])
                .show_ui(ui, |ui| {
                    for (index, name) in SKILLTREE_LANGUAGE_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.language, index, *name);
                    }
                });
        });
        if self.image_mode {
            self.show_image_inspector(ui);
            ui.separator();
        }
        let language = self
            .language
            .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
        let selected = self.selected_node;
        let node_choices: Vec<(i32, String)> = self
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
        if selected.is_none() && !(self.image_mode && self.selected_image.is_some()) {
            ui.label("Select a node on the canvas or in the list.");
        }
        let mut parent_changes: Vec<(usize, i32)> = Vec::new();
        let mut frame_to = None;
        if let Some(index) = selected {
            let key = self
                .catalog
                .as_ref()
                .and_then(|catalog| extension_key(catalog, index));
            let mut renamed = false;
            if let Some(catalog) = self.catalog.as_mut()
                && let Some(node) = catalog.nodes.get_mut(index)
            {
                ui.heading(format!("Node {} ({})", index, node.type_name()));
                if node.is_disabled() {
                    ui.colored_label(Color32::YELLOW, "Disabled (type is -1). Copy reuses this slot.");
                }
                ui.horizontal(|ui| {
                    ui.label("name");
                    if ui.text_edit_singleline(&mut node.name).changed() {
                        self.dirty = true;
                        renamed = true;
                    }
                });
                ensure_language_vectors(node);
                ui.label(format!("Title ({})", SKILLTREE_LANGUAGE_NAMES[language]));
                if ui
                    .text_edit_singleline(&mut node.titles[language])
                    .changed()
                {
                    self.dirty = true;
                }
                ui.label(format!(
                    "Description ({})",
                    SKILLTREE_LANGUAGE_NAMES[language]
                ));
                if ui
                    .add(egui::TextEdit::multiline(&mut node.descriptions[language]).desired_rows(4))
                    .changed()
                {
                    self.dirty = true;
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
                    self.dirty = true;
                }
                egui::Grid::new("sas2_skilltree_node_fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("type");
                        let current = node_type_name(node.node_type);
                        egui::ComboBox::from_id_salt("sas2_skilltree_node_type")
                            .selected_text(if node.node_type < 0 {
                                "Disabled".to_string()
                            } else {
                                format!("{}: {}", node.node_type, current)
                            })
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
                                        self.dirty = true;
                                    }
                                }
                            });
                        ui.end_row();
                        ui.label("value");
                        if ui.add(egui::DragValue::new(&mut node.value)).changed() {
                            self.dirty = true;
                        }
                        ui.end_row();
                        ui.label("cost");
                        if ui.add(egui::DragValue::new(&mut node.cost)).changed() {
                            self.dirty = true;
                        }
                        ui.end_row();
                        if is_stat_node(node) {
                            ui.label("max rank");
                            show_max_rank(ui, &mut self.ext, node, key.as_deref());
                            ui.end_row();
                        }
                        ui.label("x");
                        if ui
                            .add(egui::DragValue::new(&mut node.loc_x).speed(0.5))
                            .changed()
                        {
                            self.dirty = true;
                        }
                        ui.end_row();
                        ui.label("y");
                        if ui
                            .add(egui::DragValue::new(&mut node.loc_y).speed(0.5))
                            .changed()
                        {
                            self.dirty = true;
                        }
                        ui.end_row();
                    });
                if let Some(key) = key.as_deref() {
                    crate::tabs::item_bonus_sas2::show_skill_bonuses(ui, &mut self.ext, key);
                }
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
                        egui::ComboBox::from_id_salt(("sas2_skilltree_parent", slot))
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
            if renamed
                && let Some(old) = key
                && let Some(new) = self
                    .catalog
                    .as_ref()
                    .and_then(|catalog| extension_key(catalog, index))
            {
                move_ext_key(&mut self.ext, &old, &new);
            }
            if let Some(catalog) = self.catalog.as_mut() {
                for (slot, parent) in parent_changes {
                    match set_node_parent(catalog, index, slot, parent) {
                        Ok(()) => self.dirty = true,
                        Err(error) => self.status = error,
                    }
                }
            }
        }
        if let Some((x, y)) = frame_to {
            self.scroll = vec2(x, y);
            self.zoom = self.zoom.max(0.5);
        }
        ui.separator();
        self.show_validation(ui);
    }

    fn show_image_inspector(&mut self, ui: &mut Ui) {
        let Some(index) = self.selected_image else {
            ui.label("Background image mode: click a placed image.");
            return;
        };
        let Some(mut image) = self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.imgs.get(index))
            .cloned()
        else {
            self.selected_image = None;
            return;
        };
        let mut changed = false;
        let mut pick_cell = false;
        ui.heading(format!("Background image {}", index));
        let cell_name = usize::try_from(image.img)
            .ok()
            .and_then(|index| self.logos_cells.get(index))
            .and_then(|cell| cell.as_ref())
            .map(|cell| cell.name.clone())
            .unwrap_or_else(|| format!("cell {}", image.img));
        ui.label(format!("logos cell {}  {}", image.img, cell_name));
        egui::Grid::new("sas2_skilltree_image_fields")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("cell");
                ui.horizontal(|ui| {
                    if ui.add(egui::DragValue::new(&mut image.img)).changed() {
                        changed = true;
                    }
                    if ui
                        .small_button("Pick")
                        .on_hover_text("Pick a logos sheet cell")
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
            let entries: Vec<crate::tabs::picker::ChoiceEntry> = self
                .logos_cells
                .iter()
                .enumerate()
                .filter_map(|(cell_index, cell)| {
                    cell.as_ref().map(|cell| {
                        let name = if cell.name.is_empty() {
                            format!("cell {}", cell_index)
                        } else {
                            cell.name.clone()
                        };
                        crate::tabs::picker::ChoiceEntry::new(cell_index as i32, name).with_detail(
                            format!("{}x{} at {},{}", cell.width, cell.height, cell.x, cell.y),
                        )
                    })
                })
                .collect();
            self.choice_picker.open(
                "sas2_skilltree_image_cell",
                "Pick background image cell",
                entries,
                Some(image.img),
                None,
            );
        }
        if self.choice_picker.open {
            if let Some(result) = self.choice_picker.show(ui.ctx()) {
                if result.tag == "sas2_skilltree_image_cell" {
                    image.img = result.value;
                    changed = true;
                }
            }
        }
        if changed
            && let Some(catalog) = self.catalog.as_mut()
            && let Some(slot) = catalog.imgs.get_mut(index)
        {
            *slot = image;
            self.dirty = true;
        }
    }

    fn show_validation(&mut self, ui: &mut Ui) {
        let issues = self
            .catalog
            .as_ref()
            .map(validate_catalog)
            .unwrap_or_default();
        let errors: Vec<&SkillTreeIssue> = issues
            .iter()
            .filter(|issue| issue.level == IssueLevel::Error)
            .collect();
        let warnings: Vec<&SkillTreeIssue> = issues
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
        for issue in errors {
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
                    for issue in warnings {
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
            self.select_node(node);
        }
    }

    fn show_canvas(&mut self, ui: &mut Ui) {
        let cells = self.logos_cells.clone();
        let interface_tex = self.interface_tex.clone();
        let interface_size = self.interface_size;
        let logos_tex = self.logos_tex.clone();
        let logos_size = self.logos_size;
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 22, 26));

        if self.frame_all_requested {
            self.frame_all_requested = false;
            if let Some(catalog) = self.catalog.as_ref() {
                let enabled: Vec<(f32, f32)> = catalog
                    .nodes
                    .iter()
                    .filter(|node| !node.is_disabled())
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
                    self.zoom = fit_x.min(fit_y).clamp(0.05, 2.0);
                    self.scroll = vec2((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
                }
            }
        }

        let show_incomplete = self.show_incomplete;
        let language = self
            .language
            .min(SKILLTREE_LANGUAGE_NAMES.len() - 1);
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
            && !self.image_handles.active()
            && let Some(p) = pointer
        {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel.abs() > 0.01 {
                let old_zoom = self.zoom;
                let factor = (1.0 + wheel * 0.0015).clamp(0.5, 1.5);
                let new_zoom = (old_zoom * factor).clamp(0.05, 4.0);
                if (new_zoom - old_zoom).abs() > f32::EPSILON {
                    let world_before = (p - rect.center()) / old_zoom + self.scroll;
                    self.scroll = world_before - (p - rect.center()) / new_zoom;
                    self.zoom = new_zoom;
                }
            }
            if middle_down && delta != Vec2::ZERO {
                self.scroll -= delta / self.zoom;
            }
        }

        let zoom_now = self.zoom;
        let scroll_now = self.scroll;
        let world_at = |screen: Pos2| -> Vec2 {
            (screen - rect.center()) / zoom_now + scroll_now
        };
        let screen_to_world = |w: Vec2| -> Pos2 {
            rect.center() + (w - scroll_now) * zoom_now
        };

        if self.image_mode
            && let Some(catalog) = self.catalog.as_mut()
        {
            if let Some((press, egui::PointerButton::Primary, _)) = pressed_at(ui, &response) {
                let frame_of = |index: Option<usize>| {
                    let image = catalog.imgs.get(index?)?;
                    let cell = cells.get(usize::try_from(image.img).ok()?)?.as_ref()?;
                    let anchor = screen_to_world(vec2(image.loc_x, image.loc_y));
                    Some(image_frame(cell, image, anchor, zoom_now))
                };
                let grip = frame_of(self.selected_image).and_then(|frame| frame.grip_at(press, Rules::ALL));
                if grip.is_none() {
                    self.selected_image = image_at(catalog, &cells, world_at(press));
                }
                if let (Some(index), Some(frame)) = (self.selected_image, frame_of(self.selected_image)) {
                    let start = (index, image_placement(&catalog.imgs[index]));
                    self.image_handles.begin(grip.unwrap_or(Grip::Move), press, frame, Rules::ALL, 1.0, start);
                }
            }
            let selected = self.selected_image
                .and_then(|index| Some((index, image_placement(catalog.imgs.get(index)?))));
            if let Some((index, placement)) = drive(&mut self.image_handles, ui, &response, selected, zoom_now)
                && let Some(image) = catalog.imgs.get_mut(index)
                && image_placement(image) != placement
            {
                (image.loc_x, image.loc_y) = placement.loc.into();
                (image.scale_x, image.scale_y) = placement.scale.into();
                image.rotation = placement.rotation;
                self.dirty = true;
            }
        }

        if pointer_on_canvas
            && let Some(p) = pointer
            && let Some(catalog) = self.catalog.as_mut()
        {
            let world = world_at(p);
            let hovered_node = if self.image_mode {
                None
            } else {
                node_at(catalog, world)
            };
            if primary_pressed && !self.image_mode {
                if ctrl {
                    if let Some(hover) = hovered_node {
                        if let Some(selected) = self.selected_node {
                            match toggle_node_parent(catalog, selected, hover) {
                                Ok(true) => {
                                    self.dirty = true;
                                    self.status = format!(
                                        "Updated parents of node {} with node {}.",
                                        selected, hover
                                    );
                                }
                                Ok(false) => {}
                                Err(error) => self.status = error,
                            }
                        } else {
                            self.selected_node = Some(hover);
                            self.selected_nodes.clear();
                            self.selected_nodes.insert(hover);
                        }
                    }
                    self.drag_mode = SkillTreeDrag::None;
                    self.box_select = None;
                } else if let Some(hover) = hovered_node {
                    if shift {
                        if !self.selected_nodes.remove(&hover) {
                            self.selected_nodes.insert(hover);
                        }
                        self.selected_node = if self.selected_nodes.contains(&hover) {
                            Some(hover)
                        } else {
                            self.selected_nodes.iter().next().copied()
                        };
                    } else if !self.selected_nodes.contains(&hover) {
                        self.selected_nodes.clear();
                        self.selected_nodes.insert(hover);
                        self.selected_node = Some(hover);
                    } else {
                        self.selected_node = Some(hover);
                    }
                    self.drag_mode = SkillTreeDrag::Nodes;
                    self.box_select = None;
                } else {
                    if !shift {
                        self.selected_nodes.clear();
                        self.selected_node = None;
                    }
                    self.box_select = Some((p, p));
                    self.drag_mode = SkillTreeDrag::Box;
                }
            }
            if primary_down {
                match self.drag_mode {
                    SkillTreeDrag::Nodes if delta != Vec2::ZERO => {
                        for index in self.selected_nodes.iter() {
                            if let Some(node) = catalog.nodes.get_mut(*index)
                                && !node.is_disabled()
                            {
                                node.loc_x += delta.x / zoom_now;
                                node.loc_y += delta.y / zoom_now;
                                self.dirty = true;
                            }
                        }
                    }
                    SkillTreeDrag::Box => {
                        if let Some((_, current)) = self.box_select.as_mut() {
                            *current = p;
                        }
                    }
                    _ => {}
                }
            }
            if primary_released {
                if self.drag_mode == SkillTreeDrag::Box
                    && let Some((start, end)) = self.box_select.take()
                {
                    let select_rect = Rect::from_two_pos(start, end);
                    if select_rect.width() > 3.0 || select_rect.height() > 3.0 {
                        if !shift {
                            self.selected_nodes.clear();
                        }
                        for (index, node) in catalog.nodes.iter().enumerate() {
                            if node.is_disabled() {
                                continue;
                            }
                            let center = screen_to_world(vec2(node.loc_x, node.loc_y));
                            if select_rect.contains(center) {
                                self.selected_nodes.insert(index);
                            }
                        }
                        self.selected_node = self.selected_nodes.iter().next().copied();
                    }
                }
                self.drag_mode = SkillTreeDrag::None;
                self.box_select = None;
            }
        }

        let zoom_draw = self.zoom;
        let scroll_draw = self.scroll;
        let to_screen = |x: f32, y: f32| -> Pos2 {
            rect.center() + (vec2(x, y) - scroll_draw) * zoom_draw
        };
        let world_draw = |screen: Pos2| -> Vec2 {
            (screen - rect.center()) / zoom_draw + scroll_draw
        };
        let hovered_node = if self.image_mode {
            None
        } else {
            pointer.and_then(|p| {
                if rect.contains(p) {
                    self.catalog
                        .as_ref()
                        .and_then(|catalog| node_at(catalog, world_draw(p)))
                } else {
                    None
                }
            })
        };
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };

        let mut selected_frame = None;
        if let Some(texture) = &logos_tex {
            for (index, image) in catalog.imgs.iter().enumerate() {
                let Ok(cell_index) = usize::try_from(image.img) else {
                    continue;
                };
                let Some(Some(cell)) = cells.get(cell_index) else {
                    continue;
                };
                let Some(uv) = cell_uv(cell, logos_size) else {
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
                if self.image_mode && self.selected_image == Some(index) {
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

        let link_stroke = Stroke::new(
            (2.0 * zoom_draw).max(1.0),
            Color32::from_rgba_unmultiplied(220, 220, 220, 170),
        );
        for node in &catalog.nodes {
            if node.is_disabled() {
                continue;
            }
            let child = to_screen(node.loc_x, node.loc_y);
            for parent in node.parents {
                if parent < 0 {
                    continue;
                }
                let Some(parent_node) = catalog.nodes.get(parent as usize) else {
                    continue;
                };
                if parent_node.is_disabled() {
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
                    painter.line_segment(
                        [parent_pos + unit * trim, child - unit * trim],
                        link_stroke,
                    );
                }
            }
        }

        let icon_size = 128.0 * zoom_draw;
        for (index, node) in catalog.nodes.iter().enumerate() {
            if node.is_disabled() {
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
            let uv = icon_uv(node.node_type, interface_size);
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
                        node.node_type.to_string(),
                        FontId::proportional((16.0 * zoom_draw).clamp(8.0, 32.0)),
                        Color32::BLACK,
                    );
                }
            }
            let selected = self.selected_node == Some(index)
                || self.selected_nodes.contains(&index);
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

        for (index, node) in catalog.nodes.iter().enumerate() {
            if node.is_disabled() {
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
            if self.selected_node == Some(index) || hovered_node == Some(index) {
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

        if self.drag_mode == SkillTreeDrag::Box
            && let Some((start, end)) = self.box_select
        {
            let selection = Rect::from_two_pos(start, end);
            painter.rect_filled(selection, 0.0, Color32::from_rgba_unmultiplied(80, 160, 255, 40));
            painter.rect_stroke(
                selection,
                0.0,
                Stroke::new(1.0, Color32::from_rgb(90, 170, 255)),
                StrokeKind::Inside,
            );
        }

        if let Some(frame) = selected_frame {
            frame.paint_handles(&painter, Rules::ALL);
            self.image_handles.set_cursor(ui, &response, &frame, Rules::ALL, true);
        }

        let mode_hint = if self.image_mode {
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
            let world = world_draw(p);
            let mut info = format!(
                "zoom {:.2}  world {:.0},{:.0}  cell {}",
                zoom_draw,
                world.x,
                world.y,
                world.x / 64.0
            );
            if let Some(hover) = hovered_node
                && let Some(node) = catalog.nodes.get(hover)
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

fn show_max_rank(ui: &mut Ui, ext: &mut SkillTreeExtFile, node: &SkillNode, key: Option<&str>) {
    let Some(key) = key else {
        return;
    };
    let current = max_rank_override(ext, node);
    ui.horizontal(|ui| {
        let mut set = current.is_some();
        let toggled = ui
            .checkbox(&mut set, "override")
            .on_hover_text("The game allows 5 ranks.\nWith this set, every rank of a node with a value above 1 adds that value.\nWithout it such a node only counts once.")
            .changed();
        let mut rank = current.unwrap_or(5);
        let dragged = set
            && ui
                .add(egui::DragValue::new(&mut rank).range(1..=99))
                .changed();
        if toggled && !set {
            for key in [key, node.name.as_str()] {
                if let Some(entry) = ext.nodes.get_mut(key) {
                    entry.max_level = None;
                    if entry.is_empty() {
                        ext.nodes.remove(key);
                    }
                }
            }
        } else if set && (toggled || dragged) {
            ext.nodes.entry(key.to_string()).or_default().max_level = Some(rank);
        }
    });
}

pub(crate) fn ensure_language_vectors(node: &mut SkillNode) {
    let count = SKILLTREE_LANGUAGE_NAMES.len();
    node.titles.resize(count, String::new());
    node.descriptions.resize(count, String::new());
    node.base_descriptions.resize(count, String::new());
}
