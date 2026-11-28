//! Widgets shared by the texture tabs of every game: the searchable sheet list and the zoomable sheet viewer with its cell overlay.
//! The tabs own their data and edit it themselves, these only draw and report what was clicked.

use eframe::egui;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// One cell of a sprite sheet, in source pixels.
pub struct ViewCell {
    pub index: usize,
    /// x, y, width, height.
    pub rect: (i32, i32, i32, i32),
    pub origin: (f32, f32),
}

/// Virtualized list of names: only the rows visible in the scroll viewport are laid out each frame.
/// Returns the row that was clicked. `rows` holds (id, label) pairs.
pub fn name_list(ui: &mut Ui, rows: &[(usize, String)], selected: Option<usize>) -> Option<usize> {
    let mut clicked = None;
    let row_height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, row_height, rows.len(), |ui, row_range| {
            for i in row_range {
                let (id, label) = &rows[i];
                if ui
                    .add(egui::Button::selectable(selected == Some(*id), label.as_str()).truncate())
                    .clicked()
                {
                    clicked = Some(*id);
                }
            }
        });
    clicked
}

/// Like `name_list`, but the list only takes the given height. Used when another section
/// (such as the animation list) sits below it in the same panel.
pub fn name_list_max_height(
    ui: &mut Ui,
    rows: &[(usize, String)],
    selected: Option<usize>,
    max_height: f32,
) -> Option<usize> {
    let mut clicked = None;
    let row_height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    egui::ScrollArea::vertical()
        .max_height(max_height)
        .auto_shrink([false, false])
        .show_rows(ui, row_height, rows.len(), |ui, row_range| {
            for i in row_range {
                let (id, label) = &rows[i];
                if ui
                    .add(egui::Button::selectable(selected == Some(*id), label.as_str()).truncate())
                    .clicked()
                {
                    clicked = Some(*id);
                }
            }
        });
    clicked
}

/// The sprite sheet with a cell-grid overlay. Click a cell to select it.
/// `texture` is None while the sheet image is missing, in which case only a hint is shown.
pub fn sheet_viewer(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    sheet_size: (u32, u32),
    cells: &[ViewCell],
    zoom: &mut f32,
    selected_cell: &mut Option<usize>,
    missing_hint: &str,
) {
    ui.horizontal(|ui| {
        ui.label(format!("Sheet: {}x{}", sheet_size.0, sheet_size.1));
        ui.separator();
        ui.label("Zoom:");
        ui.add(egui::Slider::new(zoom, 0.1..=8.0).logarithmic(true));
        if ui.button("1:1").clicked() {
            *zoom = 1.0;
        }
        if ui
            .button("Fit")
            .on_hover_text("Scale the whole sheet to fit the visible area")
            .clicked()
            && sheet_size.0 > 0
            && sheet_size.1 > 0
        {
            let available = ui.available_size();
            let fit = (available.x / sheet_size.0 as f32)
                .min(available.y / sheet_size.1 as f32)
                .clamp(0.1, 8.0);
            *zoom = fit;
        }
    });
    ui.separator();

    let Some(handle) = texture else {
        ui.colored_label(Color32::YELLOW, missing_hint);
        return;
    };

    let zoom = *zoom;
    // The cell metadata can extend past the image edge. Reserve room for both, so hitbox
    // overlays at the border are not clipped by the scroll content.
    let mut content_w = sheet_size.0 as f32;
    let mut content_h = sheet_size.1 as f32;
    for cell in cells {
        content_w = content_w.max((cell.rect.0 + cell.rect.2) as f32);
        content_h = content_h.max((cell.rect.1 + cell.rect.3) as f32);
    }
    let image_size = Vec2::new(sheet_size.0 as f32 * zoom, sheet_size.1 as f32 * zoom);
    let size = Vec2::new(content_w * zoom, content_h * zoom);

    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show_viewport(ui, |ui, viewport| {
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let image_rect = Rect::from_min_size(rect.min, image_size);

            egui::Image::from_texture(handle).paint_at(ui, image_rect);

            let painter = ui.painter_at(rect);

            // Map a source-space rect to screen-space.
            let to_screen =
                |x: f32, y: f32| Pos2::new(rect.min.x + x * zoom, rect.min.y + y * zoom);

            // Source-space area under the scroll viewport, with a small overscan so partially
            // visible cells and their outlines are still drawn.
            let view_min = (viewport.min - rect.min) / zoom;
            let view_max = (viewport.max - rect.min) / zoom;
            let visible = Rect::from_min_max(
                Pos2::new(view_min.x, view_min.y),
                Pos2::new(view_max.x, view_max.y),
            )
            .expand(8.0);

            for cell in cells {
                let (sx, sy, sw, sh) = cell.rect;
                if sw <= 0 || sh <= 0 {
                    continue;
                }
                let source_rect = Rect::from_min_max(
                    Pos2::new(sx as f32, sy as f32),
                    Pos2::new((sx + sw) as f32, (sy + sh) as f32),
                );
                if !visible.intersects(source_rect) {
                    continue;
                }
                let cell_rect = Rect::from_min_max(
                    to_screen(sx as f32, sy as f32),
                    to_screen((sx + sw) as f32, (sy + sh) as f32),
                );
                let selected = *selected_cell == Some(cell.index);
                let stroke = if selected {
                    Stroke::new(2.0_f32, Color32::YELLOW)
                } else {
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 200, 255, 160))
                };
                painter.rect_stroke(cell_rect, 0.0, stroke, egui::StrokeKind::Middle);

                // Origin marker.
                let (ox, oy) = cell.origin;
                let op = to_screen(ox, oy);
                let oc = if selected {
                    Color32::YELLOW
                } else {
                    Color32::from_rgb(255, 120, 0)
                };
                painter.line_segment(
                    [op - Vec2::new(4.0, 0.0), op + Vec2::new(4.0, 0.0)],
                    Stroke::new(1.5_f32, oc),
                );
                painter.line_segment(
                    [op - Vec2::new(0.0, 4.0), op + Vec2::new(0.0, 4.0)],
                    Stroke::new(1.5_f32, oc),
                );
            }

            // Click selects the topmost (smallest-area) cell under the pointer.
            if response.clicked() {
                if let Some(p) = response.interact_pointer_pos() {
                    let lx = (p.x - rect.min.x) / zoom;
                    let ly = (p.y - rect.min.y) / zoom;
                    if let Some(index) = cell_at(cells, lx, ly) {
                        *selected_cell = Some(index);
                    }
                }
            }
        });
}

/// The smallest cell containing the source-space point, so a small sprite on top of a large one stays clickable.
pub fn cell_at(cells: &[ViewCell], lx: f32, ly: f32) -> Option<usize> {
    let mut best: Option<(usize, i64)> = None;
    for cell in cells {
        let (sx, sy, sw, sh) = cell.rect;
        if sw <= 0 || sh <= 0 {
            continue;
        }
        if lx >= sx as f32 && lx < (sx + sw) as f32 && ly >= sy as f32 && ly < (sy + sh) as f32 {
            let area = sw as i64 * sh as i64;
            if best.map_or(true, |(_, a)| area < a) {
                best = Some((cell.index, area));
            }
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(index: usize, x: i32, y: i32, w: i32, h: i32) -> ViewCell {
        ViewCell {
            index,
            rect: (x, y, w, h),
            origin: (0.0, 0.0),
        }
    }

    #[test]
    fn the_smallest_cell_under_the_pointer_wins() {
        let cells = [
            cell(0, 0, 0, 100, 100),
            cell(1, 10, 10, 20, 20),
            cell(2, 200, 0, 10, 10),
        ];
        assert_eq!(cell_at(&cells, 15.0, 15.0), Some(1));
        assert_eq!(cell_at(&cells, 50.0, 50.0), Some(0));
        assert_eq!(cell_at(&cells, 205.0, 5.0), Some(2));
        assert_eq!(cell_at(&cells, 150.0, 150.0), None);
    }

    #[test]
    fn empty_cells_are_never_hit() {
        let cells = [cell(0, 0, 0, 0, 50), cell(1, 0, 0, 50, -3)];
        assert_eq!(cell_at(&cells, 1.0, 1.0), None);
    }
}
