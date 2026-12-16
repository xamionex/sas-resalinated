//! Read-only skill tree popup for picking a skill node ID.

use eframe::egui;
use egui::{
    Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Vec2, pos2,
    vec2,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillPick {
    Node(usize),
    Clear,
}

#[derive(Clone, Debug)]
pub struct SkillPickerNode {
    pub index: usize,
    pub title: String,
    pub subtitle: String,
    pub x: f32,
    pub y: f32,
    pub parents: [i32; 2],
    pub icon: Option<Rect>,
    pub tint: Color32,
}

#[derive(Clone, Default)]
pub struct SkillPickerState {
    pub open: bool,
    pub title: String,
    pub note: String,
    pub nodes: Vec<SkillPickerNode>,
    pub interface_tex: Option<TextureHandle>,
    pub interface_size: [usize; 2],
    pub search: String,
    pub focus_search: bool,
    pub scroll: Vec2,
    pub zoom: f32,
    pub needs_frame: bool,
    pub current: Option<i32>,
}

fn color32(rgb: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (rgb[0] * 255.0).clamp(0.0, 255.0) as u8,
        (rgb[1] * 255.0).clamp(0.0, 255.0) as u8,
        (rgb[2] * 255.0).clamp(0.0, 255.0) as u8,
    )
}

fn sas1_node_tint(node_type: i32) -> Color32 {
    let rgb = match node_type {
        17 | 21 => [1.0, 0.7, 0.5],
        18 | 22 => [0.6, 1.0, 0.8],
        19 | 20 => [0.8, 0.6, 1.0],
        23 => [1.0, 0.6, 0.6],
        24 => [0.6, 0.6, 1.0],
        33 => [1.0, 0.82, 0.35],
        34 => [0.5, 0.9, 1.0],
        _ => [1.0, 1.0, 1.0],
    };
    color32(rgb)
}

fn sas2_node_tint(node_type: i32) -> Color32 {
    let rgb = match node_type {
        0 | 2 | 4 => [1.0, 0.9, 0.8],
        1 | 3 | 8 => [0.8, 1.0, 0.9],
        5 | 6 | 7 => [0.9, 0.8, 1.0],
        _ => [1.0, 1.0, 1.0],
    };
    color32(rgb)
}

fn sas1_node_title(node: &sas_parser::sas1::skilltree::SkillNode, language: usize) -> String {
    node.titles
        .get(language)
        .filter(|title| !title.is_empty())
        .or_else(|| node.titles.first().filter(|title| !title.is_empty()))
        .cloned()
        .unwrap_or_else(|| node.name.clone())
}

fn sas2_node_title(node: &sas_parser::skilltree::SkillNode, language: usize) -> String {
    node.titles
        .get(language)
        .filter(|title| !title.is_empty())
        .or_else(|| node.titles.first().filter(|title| !title.is_empty()))
        .cloned()
        .unwrap_or_else(|| node.name.clone())
}

fn sas1_icon_uv(img: i32, size: [usize; 2]) -> Option<Rect> {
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

fn sas2_icon_uv(node_type: i32, size: [usize; 2]) -> Option<Rect> {
    if size[0] == 0 || size[1] == 0 {
        return None;
    }
    let index = sas_parser::skilltree::skill_icon_index(node_type);
    if index < 0 {
        return None;
    }
    let x = (index / 16) * 128;
    let y = (index % 16) * 128;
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

impl SkillPickerState {
    pub fn open_sas1(
        &mut self,
        catalog: Option<&sas_parser::sas1::skilltree::SkillTreeCatalog>,
        interface_tex: Option<TextureHandle>,
        interface_size: [usize; 2],
        language: usize,
        current: i32,
    ) {
        self.title = "Pick skill (Salt and Sanctuary)".to_string();
        self.note = String::new();
        self.nodes.clear();
        if let Some(catalog) = catalog {
            for (index, node) in catalog.nodes.iter().enumerate() {
                if node.img < 0 {
                    continue;
                }
                self.nodes.push(SkillPickerNode {
                    index,
                    title: sas1_node_title(node, language),
                    subtitle: format!("{} (node {})", node.type_name(), index),
                    x: node.loc_x,
                    y: node.loc_y,
                    parents: node.parents,
                    icon: sas1_icon_uv(node.img, interface_size),
                    tint: sas1_node_tint(node.node_type),
                });
            }
            if self.nodes.is_empty() {
                self.note = "This skill tree has no enabled nodes.".to_string();
            }
        } else {
            self.note =
                "No skill tree loaded. Set the game folder or open the Skill Tree tab first."
                    .to_string();
        }
        self.interface_tex = interface_tex;
        self.interface_size = interface_size;
        self.search.clear();
        self.focus_search = true;
        self.scroll = Vec2::ZERO;
        self.zoom = 0.45;
        self.needs_frame = true;
        self.current = (current >= 0).then_some(current);
        self.open = true;
    }

    pub fn open_sas2(
        &mut self,
        catalog: Option<&sas_parser::skilltree::SkillTreeCatalog>,
        interface_tex: Option<TextureHandle>,
        interface_size: [usize; 2],
        language: usize,
        current: i32,
    ) {
        self.title = "Pick skill (Salt and Sacrifice)".to_string();
        self.note = String::new();
        self.nodes.clear();
        if let Some(catalog) = catalog {
            for (index, node) in catalog.nodes.iter().enumerate() {
                if node.is_disabled() {
                    continue;
                }
                self.nodes.push(SkillPickerNode {
                    index,
                    title: sas2_node_title(node, language),
                    subtitle: format!("{} (node {})", node.type_name(), index),
                    x: node.loc_x,
                    y: node.loc_y,
                    parents: node.parents,
                    icon: sas2_icon_uv(node.node_type, interface_size),
                    tint: sas2_node_tint(node.node_type),
                });
            }
            if self.nodes.is_empty() {
                self.note = "This skill tree has no enabled nodes.".to_string();
            }
        } else {
            self.note =
                "No skill tree loaded. Set the game folder or open the Skill Tree tab first."
                    .to_string();
        }
        self.interface_tex = interface_tex;
        self.interface_size = interface_size;
        self.search.clear();
        self.focus_search = true;
        self.scroll = Vec2::ZERO;
        self.zoom = 0.45;
        self.needs_frame = true;
        self.current = (current >= 0).then_some(current);
        self.open = true;
    }

    fn fit_to_nodes(nodes: &[SkillPickerNode], rect: Rect) -> Option<(Vec2, f32)> {
        if nodes.is_empty() {
            return None;
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for node in nodes {
            min_x = min_x.min(node.x);
            min_y = min_y.min(node.y);
            max_x = max_x.max(node.x);
            max_y = max_y.max(node.y);
        }
        let width = (max_x - min_x + 256.0).max(256.0);
        let height = (max_y - min_y + 256.0).max(256.0);
        let fit_x = (rect.width() - 40.0).max(80.0) / width;
        let fit_y = (rect.height() - 40.0).max(80.0) / height;
        Some((
            vec2((min_x + max_x) * 0.5, (min_y + max_y) * 0.5),
            fit_x.min(fit_y).clamp(0.05, 2.0),
        ))
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<SkillPick> {
        if !self.open {
            return None;
        }
        let title = self.title.clone();
        let note = self.note.clone();
        let nodes = &self.nodes;
        let texture = self.interface_tex.clone();
        let current = self.current;
        let mut search = std::mem::take(&mut self.search);
        let mut focus_search = self.focus_search;
        self.focus_search = false;
        let mut scroll = self.scroll;
        let mut zoom = self.zoom;
        let mut needs_frame = self.needs_frame;
        let mut picked = None;
        let mut clear = false;
        let mut close = false;

        const MODAL_WIDTH: f32 = 940.0;
        const LIST_WIDTH: f32 = 230.0;
        const CANVAS_WIDTH: f32 = MODAL_WIDTH - LIST_WIDTH - 24.0;
        const CANVAS_HEIGHT: f32 = 470.0;

        egui::Modal::new(egui::Id::new("sas_skill_picker_modal"))
            .backdrop_color(Color32::from_black_alpha(80))
            .show(ctx, |ui| {
                ui.set_width(MODAL_WIDTH);
                ui.set_min_height(620.0);
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.horizontal(|ui| {
                    ui.heading(&title);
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
                    if focus_search {
                        response.request_focus();
                        focus_search = false;
                    }
                    if ui
                        .button("Frame all")
                        .on_hover_text("Center and fit the whole tree")
                        .clicked()
                    {
                        needs_frame = true;
                    }
                    if ui
                        .button("Clear (-1)")
                        .on_hover_text("Use -1 for an empty skill slot")
                        .clicked()
                    {
                        clear = true;
                    }
                    if let Some(current) = current {
                        ui.label(format!("Current: {}", current));
                    }
                });
                ui.separator();

                if nodes.is_empty() {
                    ui.label(if note.is_empty() {
                        "No skill tree loaded."
                    } else {
                        &note
                    });
                    return;
                }

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(LIST_WIDTH);
                        ui.set_max_width(LIST_WIDTH);
                        let needle = search.trim().to_lowercase();
                        let filtered: Vec<&SkillPickerNode> = nodes
                            .iter()
                            .filter(|node| {
                                needle.is_empty()
                                    || node.title.to_lowercase().contains(&needle)
                                    || node.subtitle.to_lowercase().contains(&needle)
                                    || node.index.to_string().contains(&needle)
                            })
                            .collect();
                        ui.label(format!("Skills ({})", filtered.len()));
                        egui::ScrollArea::vertical()
                            .id_salt("sas_skill_picker_list")
                            .max_height(CANVAS_HEIGHT - 24.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for node in filtered {
                                    let selected = current == Some(node.index as i32);
                                    let label = format!("{} ({})", node.title, node.index);
                                    if ui
                                        .add(
                                            egui::Button::selectable(selected, label)
                                                .truncate(),
                                        )
                                        .on_hover_text(&node.subtitle)
                                        .clicked()
                                    {
                                        picked = Some(node.index);
                                    }
                                }
                            });
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(CANVAS_WIDTH, CANVAS_HEIGHT),
                            Sense::click_and_drag(),
                        );
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 22, 26));

                        if needs_frame {
                            if let Some((new_scroll, new_zoom)) =
                                SkillPickerState::fit_to_nodes(nodes, rect)
                            {
                                scroll = new_scroll;
                                zoom = new_zoom;
                            }
                            needs_frame = false;
                        }

                        let pointer = ui.ctx().pointer_hover_pos();

                        if response.hovered()
                            && let Some(p) = pointer
                        {
                            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
                            if wheel.abs() > 0.01 {
                                let old_zoom = zoom;
                                let factor = (1.0 + wheel * 0.0015).clamp(0.5, 1.5);
                                let new_zoom = (old_zoom * factor).clamp(0.05, 4.0);
                                if (new_zoom - old_zoom).abs() > f32::EPSILON {
                                    let before = (p - rect.center()) / old_zoom + scroll;
                                    scroll = before - (p - rect.center()) / new_zoom;
                                    zoom = new_zoom;
                                }
                            }
                        }
                        if response.dragged() {
                            scroll -= response.drag_delta() / zoom;
                        }

                        let to_screen = |x: f32, y: f32| -> Pos2 {
                            rect.center() + (vec2(x, y) - scroll) * zoom
                        };
                        let pick_radius = (64.0 * zoom).max(14.0);
                        let hovered_node = if response.hovered() {
                            pointer.and_then(|p| {
                                let mut best: Option<(f32, usize)> = None;
                                for node in nodes {
                                    let center = to_screen(node.x, node.y);
                                    let dx = p.x - center.x;
                                    let dy = p.y - center.y;
                                    if dx.abs() <= pick_radius && dy.abs() <= pick_radius {
                                        let d2 = dx * dx + dy * dy;
                                        if best.is_none_or(|(best_d2, _)| d2 < best_d2) {
                                            best = Some((d2, node.index));
                                        }
                                    }
                                }
                                best.map(|(_, index)| index)
                            })
                        } else {
                            None
                        };

                        // Parent links.
                        let link_stroke = Stroke::new(
                            (2.0 * zoom).max(1.0),
                            Color32::from_rgba_unmultiplied(220, 220, 220, 170),
                        );
                        for node in nodes {
                            let child = to_screen(node.x, node.y);
                            for parent in node.parents {
                                if parent < 0 {
                                    continue;
                                }
                                let Some(parent_node) =
                                    nodes.iter().find(|candidate| candidate.index == parent as usize)
                                else {
                                    continue;
                                };
                                let parent_pos = to_screen(parent_node.x, parent_node.y);
                                let direction = child - parent_pos;
                                let distance = direction.length();
                                if distance <= 0.01 {
                                    continue;
                                }
                                let trim = 66.0 * zoom;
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

                        // Nodes.
                        let icon_size = 128.0 * zoom;
                        for node in nodes {
                            let center = to_screen(node.x, node.y);
                            let margin = icon_size + 8.0;
                            if center.x < rect.left() - margin
                                || center.y < rect.top() - margin
                                || center.x > rect.right() + margin
                                || center.y > rect.bottom() + margin
                            {
                                continue;
                            }
                            let icon_rect = Rect::from_center_size(center, Vec2::splat(icon_size));
                            let is_current = current == Some(node.index as i32);
                            let is_hovered = hovered_node == Some(node.index);
                            if let (Some(texture), Some(uv)) = (&texture, node.icon) {
                                painter.image(texture.id(), icon_rect, uv, node.tint);
                            } else {
                                painter.rect_filled(
                                    icon_rect,
                                    4.0,
                                    node.tint.gamma_multiply(0.55),
                                );
                                painter.rect_stroke(
                                    icon_rect,
                                    4.0,
                                    Stroke::new(1.0, Color32::from_white_alpha(120)),
                                    StrokeKind::Inside,
                                );
                                painter.text(
                                    center,
                                    Align2::CENTER_CENTER,
                                    node.index.to_string(),
                                    FontId::proportional((24.0 * zoom).clamp(10.0, 32.0)),
                                    Color32::BLACK,
                                );
                            }
                            if is_current || is_hovered {
                                painter.rect_stroke(
                                    icon_rect.expand(4.0),
                                    4.0,
                                    Stroke::new(
                                        if is_current { 2.5 } else { 1.5 },
                                        Color32::from_rgb(60, 220, 110),
                                    ),
                                    StrokeKind::Inside,
                                );
                            }
                        }

                        // Hover label.
                        if let Some(index) = hovered_node
                            && let Some(node) = nodes.iter().find(|node| node.index == index)
                        {
                            let center = to_screen(node.x, node.y);
                            let icon_rect =
                                Rect::from_center_size(center, Vec2::splat(128.0 * zoom));
                            painter.text(
                                pos2(center.x, icon_rect.bottom() + 12.0),
                                Align2::CENTER_TOP,
                                format!("{} ({})", node.title, node.index),
                                FontId::proportional(14.0),
                                Color32::WHITE,
                            );
                        }

                        // Hint bar.
                        painter.text(
                            rect.left_top() + vec2(10.0, 8.0),
                            Align2::LEFT_TOP,
                            "Click a node to pick it. Drag to pan, wheel to zoom.",
                            FontId::proportional(12.0),
                            Color32::from_white_alpha(190),
                        );

                        if response.clicked()
                            && let Some(index) = hovered_node
                        {
                            picked = Some(index);
                        }
                    });
                });
            });

        self.scroll = scroll;
        self.zoom = zoom;
        self.needs_frame = needs_frame;
        self.search = search;
        self.focus_search = focus_search;

        if let Some(index) = picked {
            self.open = false;
            self.search.clear();
            return Some(SkillPick::Node(index));
        }
        if clear {
            self.open = false;
            self.search.clear();
            return Some(SkillPick::Clear);
        }
        if close {
            self.open = false;
            self.search.clear();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::sas1::skilltree::{SkillNode as Sas1Node, SkillTreeCatalog as Sas1Catalog};
    use sas_parser::skilltree::{SkillNode, SkillTreeCatalog};

    fn sas1_node(index: usize, img: i32) -> Sas1Node {
        Sas1Node {
            id: index,
            name: format!("node_{index}"),
            titles: vec![format!("Title {index}"); 13],
            descriptions: vec![String::new(); 13],
            base_descriptions: vec![String::new(); 13],
            node_type: 0,
            value: 1,
            cost: 1,
            parents: [-1, -1],
            loc_x: index as f32 * 10.0,
            loc_y: 0.0,
            img,
        }
    }

    fn sas2_node(index: usize, node_type: i32) -> SkillNode {
        SkillNode {
            id: index,
            name: format!("node_{index}"),
            titles: vec![format!("Title {index}"); 13],
            descriptions: vec![String::new(); 13],
            base_descriptions: vec![String::new(); 13],
            node_type,
            value: 1,
            cost: 1,
            parents: [-1, -1],
            loc_x: index as f32 * 10.0,
            loc_y: 0.0,
        }
    }

    #[test]
    fn sas1_snapshot_skips_disabled_nodes_and_keeps_index() {
        let catalog = Sas1Catalog {
            nodes: vec![sas1_node(0, 2), sas1_node(1, -1), sas1_node(2, 3)],
            imgs: Vec::new(),
        };
        let mut state = SkillPickerState::default();
        state.open_sas1(Some(&catalog), None, [1024, 2048], 0, 2);
        let indices: Vec<usize> = state.nodes.iter().map(|n| n.index).collect();
        assert_eq!(indices, vec![0, 2]);
        assert_eq!(state.current, Some(2));
    }

    #[test]
    fn sas2_snapshot_skips_disabled_nodes_and_titles() {
        let catalog = SkillTreeCatalog {
            nodes: vec![sas2_node(0, 1), sas2_node(1, -1), sas2_node(2, 3)],
            imgs: Vec::new(),
            trailing: Vec::new(),
        };
        let mut state = SkillPickerState::default();
        state.open_sas2(Some(&catalog), None, [1024, 1024], 0, -1);
        let indices: Vec<usize> = state.nodes.iter().map(|n| n.index).collect();
        assert_eq!(indices, vec![0, 2]);
        assert_eq!(state.current, None);
        assert_eq!(state.nodes[0].title, "Title 0");
    }

    #[test]
    fn missing_tree_sets_a_note_and_stays_usable() {
        let mut state = SkillPickerState::default();
        state.open_sas2(None, None, [0, 0], 0, 3);
        assert!(state.note.contains("No skill tree loaded"));
        assert_eq!(state.current, Some(3));
    }
}
