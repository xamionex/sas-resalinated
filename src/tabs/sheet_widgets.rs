//! Widgets shared by the texture tabs of every game: the searchable sheet list, the pan and zoom sheet canvas and the cell list.
//! The tabs own their data and edit it themselves, these only draw and report what the user did.

use crate::sheet_edit::CellRect;
use crate::tabs::map::paint_canvas_badge;
use eframe::egui;
use egui::{Color32, PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2};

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

/// Pan and zoom state of the sheet canvas.
pub struct SheetCanvas {
    pub zoom: f32,
    /// Sheet pixel shown at the canvas center.
    pan: Vec2,
    /// Texture the view was set up for. Another one is fitted again.
    shown: Option<String>,
    /// Canvas size of the last fit, kept until the user pans or zooms so resizing refits.
    fitted: Option<Vec2>,
    reveal: bool,
    drag: Option<CellDrag>,
}

impl Default for SheetCanvas {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vec2::ZERO,
            shown: None,
            fitted: None,
            reveal: false,
            drag: None,
        }
    }
}

impl SheetCanvas {
    /// Fit the sheet again on the next frame.
    pub fn refit(&mut self) {
        self.shown = None;
    }

    /// Pan to the selected cell on the next frame if it is off screen.
    pub fn reveal_selected(&mut self) {
        self.reveal = true;
    }
}

struct CellDrag {
    index: usize,
    button: PointerButton,
    press: Pos2,
    rect: CellRect,
    origin: (f32, f32),
}

/// New geometry for one cell, produced by the mouse.
pub struct CellChange {
    pub index: usize,
    pub rect: CellRect,
    pub origin: (f32, f32),
}

const MIN_ZOOM: f32 = 0.02;
const MAX_ZOOM: f32 = 32.0;
/// Space kept clear of the sheet for the corner badges when fitting.
const BADGE_MARGIN: Vec2 = Vec2::new(8.0, 30.0);
const HINT: &str = "Wheel zoom, middle drag pan, click select, left drag move cell, right drag resize, Shift+click set origin, Ctrl+Z undo";

/// Zoom and pan that show all of `bounds` (sheet pixels) centered in a canvas of `size`.
pub fn fit_view(bounds: Rect, size: Vec2) -> (f32, Vec2) {
    let area = (size - BADGE_MARGIN * 2.0).max(Vec2::splat(1.0));
    let zoom = (area.x / bounds.width().max(1.0))
        .min(area.y / bounds.height().max(1.0))
        .clamp(MIN_ZOOM, MAX_ZOOM);
    (zoom, bounds.center().to_vec2())
}

/// The area covered by the image and every cell, including cells past the image edge.
fn content_bounds(sheet_size: (u32, u32), cells: &[ViewCell]) -> Rect {
    let mut bounds = Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(sheet_size.0 as f32, sheet_size.1 as f32),
    );
    for cell in cells {
        if cell.rect.2 > 0 && cell.rect.3 > 0 {
            bounds = bounds.union(source_rect(cell.rect));
        }
    }
    bounds
}

fn source_rect((x, y, w, h): CellRect) -> Rect {
    Rect::from_min_size(
        Pos2::new(x as f32, y as f32),
        Vec2::new(w.max(0) as f32, h.max(0) as f32),
    )
}

/// Move a cell and its origin by whole pixels. A cell on the sheet cannot leave past the top or left edge.
fn moved(rect: CellRect, origin: (f32, f32), delta: Vec2) -> (CellRect, (f32, f32)) {
    let x = rect.0.saturating_add(delta.x.round() as i32).max(rect.0.min(0));
    let y = rect.1.saturating_add(delta.y.round() as i32).max(rect.1.min(0));
    (
        (x, y, rect.2, rect.3),
        (
            origin.0 + (x - rect.0) as f32,
            origin.1 + (y - rect.1) as f32,
        ),
    )
}

fn resized(rect: CellRect, delta: Vec2) -> CellRect {
    let w = rect.2.saturating_add(delta.x.round() as i32).max(1);
    let h = rect.3.saturating_add(delta.y.round() as i32).max(1);
    (rect.0, rect.1, w, h)
}

/// The sprite sheet on a pan and zoom canvas with the cell overlay.
/// `texture` is None while the sheet image is missing, cells are still editable then.
pub fn sheet_canvas(
    ui: &mut Ui,
    canvas: &mut SheetCanvas,
    name: &str,
    texture: Option<&egui::TextureHandle>,
    sheet_size: (u32, u32),
    cells: &[ViewCell],
    selected_cell: &mut Option<usize>,
    missing_hint: &str,
) -> Option<CellChange> {
    let mut fit = canvas.shown.as_deref() != Some(name);
    ui.horizontal(|ui| {
        ui.label(format!("Sheet: {}x{}", sheet_size.0, sheet_size.1));
        ui.separator();
        ui.label("Zoom:");
        let slider = egui::Slider::new(&mut canvas.zoom, MIN_ZOOM..=MAX_ZOOM).logarithmic(true);
        if ui.add(slider).changed() {
            canvas.fitted = None;
        }
        if ui.button("1:1").clicked() {
            canvas.zoom = 1.0;
            canvas.fitted = None;
        }
        fit |= ui
            .button("Fit")
            .on_hover_text("Scale the whole sheet to fit the visible area")
            .clicked();
    });
    ui.separator();

    let (rect, response) =
        ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let bounds = content_bounds(sheet_size, cells);
    if fit || canvas.fitted.is_some_and(|size| size != rect.size()) {
        (canvas.zoom, canvas.pan) = fit_view(bounds, rect.size());
        canvas.fitted = Some(rect.size());
        canvas.shown = Some(name.to_string());
        canvas.drag = None;
    }

    if std::mem::take(&mut canvas.reveal)
        && let Some(cell) = cells.iter().find(|cell| Some(cell.index) == *selected_cell)
    {
        let target = source_rect(cell.rect);
        let half = (rect.size() * 0.5 - BADGE_MARGIN).max(Vec2::splat(1.0)) / canvas.zoom;
        let view = Rect::from_center_size(canvas.pan.to_pos2(), half * 2.0);
        if !view.contains_rect(target) {
            canvas.zoom = canvas.zoom.min(fit_view(target, rect.size()).0);
            canvas.pan = target.center().to_vec2();
            canvas.fitted = None;
        }
    }

    if let Some(p) = response.hover_pos() {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel.abs() > 0.01 {
            let before = canvas.pan + (p - rect.center()) / canvas.zoom;
            canvas.zoom =
                (canvas.zoom * (1.0 + wheel * 0.0015).clamp(0.5, 1.5)).clamp(MIN_ZOOM, MAX_ZOOM);
            canvas.pan = before - (p - rect.center()) / canvas.zoom;
            canvas.fitted = None;
        }
    }
    if response.dragged_by(PointerButton::Middle) && response.drag_delta() != Vec2::ZERO {
        canvas.pan -= response.drag_delta() / canvas.zoom;
        canvas.fitted = None;
    }

    let (zoom, pan) = (canvas.zoom, canvas.pan);
    let to_source = |p: Pos2| (pan + (p - rect.center()) / zoom).to_pos2();
    let to_screen = |p: Pos2| rect.center() + (p.to_vec2() - pan) * zoom;
    let mut change = None;

    // Read the press event itself: on a slow frame the release can share it and egui then forgets the press origin.
    let press = ui.input(|input| {
        input.events.iter().find_map(|event| match *event {
            egui::Event::PointerButton {
                pos,
                button: button @ (PointerButton::Primary | PointerButton::Secondary),
                pressed: true,
                modifiers,
            } => Some((pos, button == PointerButton::Primary, modifiers.shift)),
            _ => None,
        })
    });
    if let Some((press, primary, shift)) = press
        && response.contains_pointer()
        && rect.contains(press)
    {
        let at = to_source(press);
        let hit = cell_at(cells, at.x, at.y);
        let find = |index: Option<usize>| cells.iter().find(|cell| Some(cell.index) == index);
        if primary && shift {
            if let Some(cell) = find(*selected_cell) {
                change = Some(CellChange {
                    index: cell.index,
                    rect: cell.rect,
                    origin: (at.x.round(), at.y.round()),
                });
            }
        } else {
            // A left click on empty space deselects, a right drag there resizes the selection.
            if primary || hit.is_some() {
                *selected_cell = hit;
            }
            canvas.drag = find(*selected_cell).map(|cell| CellDrag {
                index: cell.index,
                button: if primary {
                    PointerButton::Primary
                } else {
                    PointerButton::Secondary
                },
                press,
                rect: cell.rect,
                origin: cell.origin,
            });
        }
    }

    if let Some(drag) = &canvas.drag {
        let (held, now) = ui.input(|input| {
            (
                input.pointer.button_down(drag.button),
                input.pointer.interact_pos(),
            )
        });
        if (response.dragged_by(drag.button) || response.drag_stopped_by(drag.button))
            && let Some(now) = now
        {
            let delta = (now - drag.press) / zoom;
            let (rect, origin) = if drag.button == PointerButton::Primary {
                moved(drag.rect, drag.origin, delta)
            } else {
                (resized(drag.rect, delta), drag.origin)
            };
            change = Some(CellChange {
                index: drag.index,
                rect,
                origin,
            });
        }
        if !held {
            canvas.drag = None;
        }
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
    let image_size = Vec2::new(sheet_size.0 as f32, sheet_size.1 as f32);
    let image_rect = Rect::from_min_size(to_screen(Pos2::ZERO), image_size * zoom);
    if let Some(handle) = texture {
        painter.image(
            handle.id(),
            image_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(
            image_rect,
            0.0,
            Stroke::new(1.0_f32, Color32::from_gray(90)),
            egui::StrokeKind::Outside,
        );
    }

    // The selected cell is drawn last so it stays on top.
    let selected = *selected_cell;
    let ordered = cells
        .iter()
        .filter(|cell| Some(cell.index) != selected)
        .chain(cells.iter().filter(|cell| Some(cell.index) == selected));
    for cell in ordered {
        let is_selected = Some(cell.index) == selected;
        let (cell_rect, origin) = match &change {
            Some(change) if change.index == cell.index => (change.rect, change.origin),
            _ => (cell.rect, cell.origin),
        };
        if cell_rect.2 <= 0 || cell_rect.3 <= 0 {
            continue;
        }
        let source = source_rect(cell_rect);
        let screen = Rect::from_min_max(to_screen(source.min), to_screen(source.max));
        let origin = to_screen(Pos2::new(origin.0, origin.1));
        if !rect.intersects(screen) && !rect.contains(origin) {
            continue;
        }
        let (stroke, marker) = if is_selected {
            (Stroke::new(2.0_f32, Color32::YELLOW), Color32::YELLOW)
        } else {
            (
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 200, 255, 160)),
                Color32::from_rgb(255, 120, 0),
            )
        };
        painter.rect_stroke(screen, 0.0, stroke, egui::StrokeKind::Middle);
        let arm = if is_selected { 7.0 } else { 4.0 };
        for offset in [Vec2::new(arm, 0.0), Vec2::new(0.0, arm)] {
            painter.line_segment(
                [origin - offset, origin + offset],
                Stroke::new(1.5_f32, marker),
            );
        }
    }

    let width = rect.width() - 16.0;
    let hint = paint_canvas_badge(
        &painter,
        rect.left_top() + Vec2::new(8.0, 8.0),
        false,
        HINT.to_string(),
        Color32::WHITE,
        width,
    );
    if texture.is_none() {
        paint_canvas_badge(
            &painter,
            hint.left_bottom() + Vec2::new(0.0, 4.0),
            false,
            missing_hint.to_string(),
            Color32::YELLOW,
            width,
        );
    }
    let mut info = format!("zoom {zoom:.2}");
    if let Some(p) = response.hover_pos() {
        let at = to_source(p);
        info.push_str(&format!("  pixel {},{}", at.x.floor(), at.y.floor()));
    }
    paint_canvas_badge(
        &painter,
        rect.left_bottom() + Vec2::new(8.0, -8.0),
        true,
        info,
        Color32::WHITE,
        width,
    );
    change
}

/// What the buttons of the cell list asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CellAction {
    Add,
    Remove,
    EditPixels,
}

/// The cell list with its buttons. `rows` holds (cell index, label) pairs.
/// Returns the pressed button and whether another row was picked.
pub fn cell_list(
    ui: &mut Ui,
    rows: &[(usize, String)],
    selected: &mut Option<usize>,
) -> (Option<CellAction>, bool) {
    let mut action = None;
    let has_selection = rows.iter().any(|(index, _)| Some(*index) == *selected);
    ui.heading("Cells");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Add Cell")
            .on_hover_text("New cell in free space, sized like the selected one")
            .clicked()
        {
            action = Some(CellAction::Add);
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Remove"))
            .on_hover_text("Set the selected cell slot empty")
            .clicked()
        {
            action = Some(CellAction::Remove);
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Edit cell in editor"))
            .on_hover_text("Open only this cell in the external editor. Saving it at the same size updates the sheet.")
            .clicked()
        {
            action = Some(CellAction::EditPixels);
        }
    });
    let row_height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    let pitch = row_height + ui.spacing().item_spacing.y;
    let mut area = egui::ScrollArea::vertical()
        .id_salt("sheet_cell_list")
        .max_height(pitch * 8.0)
        .auto_shrink([false, true]);
    // Keep the row in view when the selection was made somewhere else.
    let seen_id = ui.id().with("sheet_cell_list_seen");
    let seen: Option<Option<usize>> = ui.data(|data| data.get_temp(seen_id));
    if seen != Some(*selected)
        && let Some(row) = rows.iter().position(|(index, _)| Some(*index) == *selected)
    {
        area = area.vertical_scroll_offset((row as f32 - 3.0).max(0.0) * pitch);
    }
    let mut picked = false;
    area.show_rows(ui, row_height, rows.len(), |ui, range| {
        for (index, label) in &rows[range] {
            if ui
                .add(egui::Button::selectable(*selected == Some(*index), label.as_str()).truncate())
                .clicked()
            {
                *selected = Some(*index);
                picked = true;
            }
        }
    });
    ui.data_mut(|data| data.insert_temp(seen_id, *selected));
    (action, picked)
}

/// Label of one cell in the list.
pub fn cell_label(index: usize, name: &str, width: i32, height: i32) -> String {
    if name.is_empty() {
        format!("{index}  {width}x{height}")
    } else {
        format!("{index}  {name}  {width}x{height}")
    }
}

/// Numeric editors for the geometry every game's cells have. Call inside a two column grid.
pub fn geometry_fields(ui: &mut Ui, rect: [&mut i32; 4], origin: [&mut f32; 2]) {
    for (label, value) in ["x", "y", "width", "height"].into_iter().zip(rect) {
        ui.label(label);
        ui.add(egui::DragValue::new(value));
        ui.end_row();
    }
    for (label, value) in ["origin x", "origin y"].into_iter().zip(origin) {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.5));
        ui.end_row();
    }
}

/// Ctrl+Z while no text field has the keyboard.
pub fn undo_pressed(ctx: &egui::Context) -> bool {
    !ctx.egui_wants_keyboard_input()
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Z))
}

/// Whether an edit gesture is still going on, so its changes stay one undo step.
pub fn edit_in_progress(ctx: &egui::Context) -> bool {
    ctx.input(|input| input.pointer.any_down()) || ctx.egui_wants_keyboard_input()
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
    fn fit_shows_the_whole_sheet_centered() {
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(2000.0, 1000.0));
        let (zoom, pan) = fit_view(bounds, Vec2::new(1016.0, 860.0));
        assert_eq!(zoom, 0.5);
        assert_eq!(pan, Vec2::new(1000.0, 500.0));
        // Small sheets are magnified, and the height can be the limit.
        let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 200.0));
        assert_eq!(fit_view(bounds, Vec2::new(1016.0, 860.0)).0, 4.0);
    }

    #[test]
    fn content_bounds_include_cells_past_the_image() {
        let bounds = content_bounds((64, 64), &[cell(0, 32, 64, 64, 64), cell(1, 500, 0, 0, 9)]);
        assert_eq!(bounds.max, Pos2::new(96.0, 128.0));
    }

    #[test]
    fn moving_carries_the_origin_and_resizing_keeps_one_pixel() {
        let (rect, origin) = moved((5, 5, 10, 10), (10.0, 10.0), Vec2::new(-20.0, 3.4));
        assert_eq!(rect, (0, 8, 10, 10));
        assert_eq!(origin, (5.0, 13.0));
        assert_eq!(resized((5, 5, 10, 10), Vec2::new(-40.0, 2.6)), (5, 5, 1, 13));
    }

    #[test]
    fn empty_cells_are_never_hit() {
        let cells = [cell(0, 0, 0, 0, 50), cell(1, 0, 0, 50, -3)];
        assert_eq!(cell_at(&cells, 1.0, 1.0), None);
    }
}
