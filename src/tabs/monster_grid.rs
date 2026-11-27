//! The monster/item grid used by the Monsters tab and the Hazeburnt Spawns tab.
//!
//! Tiles are sprite buttons (assembled from the monster's char def and texture) with the display
//! name wrapped one word per line underneath, plus an optional short note line. Both tabs share
//! the same metrics so the grids line up the same way.

use crate::tabs::multisel::GridSel;
use eframe::egui;
use egui::Ui;
use std::collections::HashSet;

/// Layout metrics of one grid: icon size, fonts and the paddings the tiles consume.
pub struct GridMetrics {
    pub icon_size: f32,
    pub font_size: f32,
    pub category_font_size: f32,
    pub label_h: f32,
    pub spacing_x: f32,
    pub spacing_y: f32,
    pub pad_x: f32,
    pub pad_y: f32,
}

impl GridMetrics {
    pub fn new(
        ui: &Ui,
        icon_size: f32,
        font_size: f32,
        category_font_size: f32,
        spacing_x: f32,
        spacing_y: f32,
    ) -> Self {
        Self {
            icon_size,
            font_size,
            category_font_size,
            label_h: ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(font_size))),
            spacing_x,
            spacing_y,
            pad_x: 2.0 * ui.spacing().button_padding.x,
            pad_y: 2.0 * ui.spacing().button_padding.y,
        }
    }

    /// Number of lines a name takes when wrapped to the tile width.
    pub fn wrapped_line_count(&self, ui: &Ui, name: &str) -> usize {
        let font = egui::FontId::proportional(self.font_size);
        let width = self.icon_size + self.pad_x;
        ui.fonts_mut(|fonts| {
            fonts
                .layout(name.to_owned(), font, egui::Color32::WHITE, width)
                .rows
                .len()
        })
        .max(1)
    }

    /// Size of one tile. `extra_lines` counts the note lines under the name.
    /// Every tile reserves the framed button size, because missing icons now draw the same frame as image buttons.
    pub fn tile_size(&self, display_name: &str, _has_icon: bool, extra_lines: usize) -> egui::Vec2 {
        let word_count = display_name.split_whitespace().count();
        let width = self.icon_size + self.pad_x;
        let height = self.icon_size
            + self.pad_y
            + (word_count + extra_lines) as f32 * (self.label_h + self.spacing_y);
        egui::vec2(width, height)
    }
}

/// A clickable tile with the normal button frame and no image.
/// Used when an item or monster has no icon, so a missing icon still shows a background and a selection outline can be seen.
pub fn placeholder_tile(ui: &mut Ui, icon_size: f32) -> egui::Response {
    let pad = ui.spacing().button_padding;
    let size = egui::vec2(icon_size + 2.0 * pad.x, icon_size + 2.0 * pad.y);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let visuals = ui.style().interact(&response);
    let mut stroke = visuals.bg_stroke;
    if stroke.color.a() == 0 {
        // Some themes use a transparent button border. The no-icon tile should still have a visible outline.
        stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    }
    ui.painter().rect(
        rect,
        2.0,
        visuals.weak_bg_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "?",
        egui::FontId::proportional(icon_size * 0.4),
        visuals.text_color(),
    );
    response.on_hover_text("No icon: the Image value is missing or outside the item atlas.")
}

/// Name label: one word per line, centered, tinted when selected.
/// Yellow used by the modified-item indicators across the editor.
pub const MODIFIED_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 220, 80);

/// Selectable list row that turns yellow and gets a yellow outline when modified.
pub fn modified_selectable_label(
    ui: &mut Ui,
    selected: bool,
    text: impl Into<egui::WidgetText>,
    modified: bool,
) -> egui::Response {
    let text = text.into();
    let text = if modified {
        text.color(MODIFIED_COLOR)
    } else {
        text
    };
    ui.selectable_label(selected, text)
}

pub fn monster_label_styled(
    ui: &mut Ui,
    title: &str,
    font_size: f32,
    selected: bool,
    modified: bool,
) {
    let color = if modified {
        MODIFIED_COLOR
    } else if selected {
        egui::Color32::LIGHT_GREEN
    } else {
        ui.visuals().text_color()
    };
    for word in title.split_whitespace() {
        ui.add(
            egui::Label::new(egui::RichText::new(word).size(font_size).color(color))
                .wrap_mode(egui::TextWrapMode::Truncate)
                .halign(egui::Align::Center)
                .show_tooltip_when_elided(false),
        );
    }
}

pub fn monster_label(ui: &mut Ui, title: &str, font_size: f32, selected: bool) {
    monster_label_styled(ui, title, font_size, selected, false);
}

/// Name label that wraps at spaces when the line is too long, centered under the icon.
pub fn wrapped_label_styled(
    ui: &mut Ui,
    title: &str,
    font_size: f32,
    selected: bool,
    modified: bool,
) {
    let color = if modified {
        MODIFIED_COLOR
    } else if selected {
        egui::Color32::LIGHT_GREEN
    } else {
        ui.visuals().text_color()
    };
    ui.vertical_centered(|ui| {
        ui.add(
            egui::Label::new(egui::RichText::new(title).size(font_size).color(color))
                .wrap_mode(egui::TextWrapMode::Wrap)
                .halign(egui::Align::Center),
        );
    });
}

pub fn wrapped_label(ui: &mut Ui, title: &str, font_size: f32, selected: bool) {
    wrapped_label_styled(ui, title, font_size, selected, false);
}

/// Draws one tile: sprite button (or a placeholder while the texture loads), the wrapped name and
/// an optional one-line note. Returns the button response so the caller can wire selection or
/// toggling; call it inside a `ui.vertical` so the labels stack under the sprite.
pub fn monster_tile(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    display_name: &str,
    metrics: &GridMetrics,
    selected: bool,
    note: Option<(&str, egui::Color32)>,
) -> egui::Response {
    monster_tile_styled(ui, texture, display_name, metrics, selected, note, false)
}

pub fn monster_tile_styled(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    display_name: &str,
    metrics: &GridMetrics,
    selected: bool,
    note: Option<(&str, egui::Color32)>,
    modified: bool,
) -> egui::Response {
    // Always reserve and draw the same framed tile, so sprites with different transparent
    // margins still line up and keep the same visible outline.
    let pad = ui.spacing().button_padding;
    let size = egui::vec2(
        metrics.icon_size + 2.0 * pad.x,
        metrics.icon_size + 2.0 * pad.y,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let visuals = ui.style().interact(&response);
    let mut stroke = visuals.bg_stroke;
    if stroke.color.a() == 0 {
        stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    }
    ui.painter().rect(
        rect,
        2.0,
        visuals.weak_bg_fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    if let Some(texture) = texture {
        let inner = rect.shrink2(pad);
        let size = texture.size_vec2();
        let scale = (inner.width() / size.x.max(1.0))
            .min(inner.height() / size.y.max(1.0))
            .min(1.0)
            .max(0.01);
        let fitted = egui::vec2(size.x * scale, size.y * scale);
        let fitted_rect = egui::Rect::from_center_size(inner.center(), fitted);
        egui::Image::from_texture(texture).paint_at(ui, fitted_rect);
    } else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "?",
            egui::FontId::proportional(metrics.icon_size * 0.4),
            visuals.text_color(),
        );
    }
    ui.set_max_width(rect.width());
    crate::tabs::monster_grid::wrapped_label_styled(
        ui,
        display_name,
        metrics.font_size,
        selected,
        modified,
    );
    if let Some((text, color)) = note {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .size((metrics.font_size - 1.0).max(6.0))
                    .color(color),
            )
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_tooltip_when_elided(true),
        );
    }
    response
}

/// One tile of a `tile_grid`. The grid only needs the layout facts, the caller draws the content.
pub struct TileEntry {
    /// Opaque to the grid, handed back through the selection sets.
    pub id: usize,
    pub display_name: String,
    /// Lines the caller draws under the name, so culled tiles keep the exact height.
    pub extra_lines: usize,
}

/// A titled run of tiles, such as one monster type.
pub struct TileGroup {
    pub title: String,
    pub entries: Vec<TileEntry>,
}

/// Selection state of a `tile_grid`, owned by the tab.
pub struct TileSelection<'a> {
    pub gsel: &'a mut GridSel<usize>,
    pub selected: &'a mut Option<usize>,
    /// A plain click also puts the clicked tile here.
    pub selected_many: &'a mut HashSet<usize>,
}

/// Grouped grid of tiles with click, ctrl+click, shift+click and shift+drag box selection.
/// Only tiles inside the scroll viewport are drawn, the others still take their exact space so positions and the scrollbar stay right.
/// `draw_tile` draws one tile inside a `ui.vertical` and returns the response of its image button. The grid adds the selection outline.
pub fn tile_grid(
    ui: &mut Ui,
    icon_size: f32,
    font_size: f32,
    category_font_size: f32,
    groups: &[TileGroup],
    wrap_names: bool,
    selection: TileSelection,
    draw_tile: &mut dyn FnMut(&mut Ui, &TileEntry, &GridMetrics, bool) -> egui::Response,
) {
    let TileSelection {
        gsel,
        selected,
        selected_many,
    } = selection;

    // Selection gesture state (click / ctrl+click / shift+click / shift+drag box).
    gsel.begin(ui);

    // Full display order (every tile, not just visible ones) so shift+click ranges work across scrolled-out entries.
    gsel.display_order.clear();
    for group in groups {
        for entry in &group.entries {
            gsel.display_order.push(entry.id);
        }
    }

    egui::ScrollArea::both()
        .scroll_source(crate::tabs::multisel::grid_scroll_source(ui))
        .auto_shrink([false; 2])
        .show_viewport(ui, |ui, viewport| {
            // Only tiles whose x-range intersects the visible viewport are laid out each frame.
            // Culled tiles still advance the grid cursor via allocate_space with the exact cell size, so positions, row heights and the scrollbar stay exact while the widget count stays proportional to the viewport.
            let metrics = GridMetrics::new(ui, icon_size, font_size, category_font_size, 8.0, 8.0);
            let overscan = 3.0 * (metrics.icon_size + metrics.pad_x);
            let vp_min = viewport.min.x - overscan;
            let vp_max = viewport.max.x + overscan;

            for group in groups {
                ui.style_mut().interaction.selectable_labels = false;
                ui.label(
                    egui::RichText::new(&group.title)
                        .strong()
                        .size(metrics.category_font_size),
                );

                egui::Grid::new(&group.title)
                    .spacing([metrics.spacing_x, metrics.spacing_y])
                    .show(ui, |ui| {
                        // All tiles in a group reserve the same height, so a longer name does not
                        // vertically shift its neighbours in the row.
                        let max_lines = group
                            .entries
                            .iter()
                            .map(|entry| {
                                let lines = if wrap_names {
                                    metrics.wrapped_line_count(ui, &entry.display_name)
                                } else {
                                    entry.display_name.split_whitespace().count().max(1)
                                };
                                lines + entry.extra_lines
                            })
                            .max()
                            .unwrap_or(1);
                        let tile_height = metrics.icon_size
                            + metrics.pad_y
                            + max_lines as f32 * (metrics.label_h + metrics.spacing_y);
                        let tile_size = egui::vec2(metrics.icon_size + metrics.pad_x, tile_height);

                        let mut x = 0.0f32;
                        for entry in &group.entries {
                            let start = x;
                            let end = x + tile_size.x;
                            x = end + metrics.spacing_x;
                            if end < vp_min || start > vp_max {
                                ui.allocate_space(tile_size);
                                continue;
                            }

                            let mut response_slot = None;
                            ui.allocate_ui_with_layout(
                                tile_size,
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_max_width(tile_size.x);
                                    let is_sel = *selected == Some(entry.id)
                                        || selected_many.contains(&entry.id)
                                        || gsel.is_box_hit(&entry.id);
                                    let response = draw_tile(ui, entry, &metrics, is_sel);
                                    response_slot = Some((response, is_sel));
                                },
                            );
                            if let Some((response, is_sel)) = response_slot {
                                gsel.cell(response.rect, entry.id);
                                crate::tabs::multisel::paint_sel_outline(ui, response.rect, is_sel);
                            }
                        }
                    });

                ui.add_space(8.0);
            }

            gsel.update_target();
            gsel.paint(ui);
            gsel.end(ui, selected_many, selected);
        });
}
