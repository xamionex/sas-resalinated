//! The animation frame preview with draggable parts. Used by both games.

use crate::anim_editor::AnimGizmoMode;
use crate::anim_tools;
use crate::atlas::{PartBox, PartPreview};
use crate::tabs::transform::{BoxFrame, Grip, Handles, Rules, Step, nudge, pressed_at};
use eframe::egui;
use egui::{Color32, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, vec2};
use sas_parser::char_def::Frame;

#[derive(Default)]
pub struct PartCanvas {
    handles: Handles<(usize, Frame)>,
    view: Option<View>,
}

/// Kept during a drag, because the image is cropped again after every change and would slide under the pointer.
#[derive(Clone, Copy)]
struct View {
    scale: f32,
    size: Vec2,
    /// Character origin relative to the canvas corner.
    origin: Vec2,
}

/// What the user did this frame.
#[derive(Clone, Copy, Default)]
pub struct PartEdit {
    pub pressed: bool,
    pub changed: bool,
}

impl PartCanvas {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        preview: &PartPreview,
        mode: AnimGizmoMode,
        selected: &mut Option<usize>,
        frame: &mut Frame,
    ) -> PartEdit {
        let fit = ui.available_size() / preview.handle.size_vec2();
        let scale = fit.min_elem().clamp(0.1, 4.0);
        let fitted = View { scale, size: preview.handle.size_vec2() * scale, origin: preview.origin * scale };
        if !self.handles.active() {
            self.view = Some(fitted);
        }
        let view = self.view.unwrap_or(fitted);
        egui::ScrollArea::both()
            .id_salt("anim_part_canvas")
            .show(ui, |ui| self.canvas(ui, preview, view, mode, selected, frame))
            .inner
    }

    fn canvas(
        &mut self,
        ui: &mut Ui,
        preview: &PartPreview,
        view: View,
        mode: AnimGizmoMode,
        selected: &mut Option<usize>,
        frame: &mut Frame,
    ) -> PartEdit {
        let (rect, response) = ui.allocate_exact_size(view.size, Sense::click_and_drag());
        let scale = view.scale;
        let corner = rect.min + view.origin - preview.origin * scale;
        ui.painter().image(
            preview.handle.id(),
            Rect::from_min_size(corner, preview.handle.size_vec2() * scale),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        let screen = |part: &PartBox| BoxFrame {
            pivot: corner + part.pivot * scale,
            rotation: part.rotation,
            min: part.min * scale,
            max: part.max * scale,
        };
        let frame_of = |index: Option<usize>| preview.parts.iter().find(|part| Some(part.index) == index).map(screen);

        let mut edit = PartEdit::default();
        if let Some((press, PointerButton::Primary, _)) = pressed_at(ui, &response) {
            edit.pressed = true;
            let current = frame_of(*selected);
            let mut grip = current.and_then(|current| current.grip_at(press, Rules::ALL));
            if grip.is_none() {
                // The selected part keeps the press, so a part below others can still be dragged.
                if !current.is_some_and(|current| current.contains(press)) {
                    *selected = preview.parts.iter().rev().find(|part| screen(part).contains(press)).map(|part| part.index);
                }
                grip = Some(Grip::Move);
            }
            if let (Some(grip), Some(index), Some(current)) = (grip, *selected, frame_of(*selected)) {
                self.handles.begin(grip, press, current, Rules::ALL, 1.0, (index, frame.clone()));
            }
        }
        if let Some((step, (index, start))) = self.handles.update(ui, &response) {
            let shift = ui.input(|input| input.modifiers.shift);
            *frame = start;
            edit.changed = apply(frame, index, step, scale, mode, shift).is_ok();
        } else if !self.handles.active()
            && let Some(index) = *selected
            && let Some(delta) = nudge(ui.ctx())
        {
            edit.pressed = true;
            edit.changed = anim_tools::move_part(frame, index, delta.x, delta.y).is_ok();
        }
        if edit.changed {
            // The image and the boxes are one frame behind the edit.
            ui.ctx().request_repaint();
        }

        if let Some(current) = frame_of(*selected) {
            self.handles.set_cursor(ui, &response, &current, Rules::ALL, true);
            paint_selection(ui.painter(), &current, scale);
        }
        edit
    }
}

/// Apply a drag to the frame as it was when the drag began.
fn apply(frame: &mut Frame, index: usize, step: Step, scale: f32, mode: AnimGizmoMode, shift: bool) -> Result<(), String> {
    match step {
        Step::Move { delta, raw } => match mode {
            AnimGizmoMode::Move => anim_tools::move_part(frame, index, delta.x / scale, delta.y / scale),
            AnimGizmoMode::Rotate => {
                let speed = if shift { 0.005 } else { 0.02 };
                anim_tools::rotate_part(frame, index, raw.x / scale * speed)
            }
            AnimGizmoMode::Scale => {
                let factor = |travel: f32| (travel / scale * 0.01).exp().clamp(0.05, 20.0);
                let x = factor(raw.x);
                anim_tools::scale_part(frame, index, x, if shift { x } else { factor(raw.y) })
            }
        },
        Step::Rotate(turn) => anim_tools::rotate_part(frame, index, turn),
        Step::Resize { factor, shift, .. } => {
            anim_tools::scale_part(frame, index, factor.x, factor.y)?;
            anim_tools::move_part(frame, index, shift.x / scale, shift.y / scale)
        }
        Step::Cancel => Ok(()),
    }
}

fn paint_selection(painter: &egui::Painter, frame: &BoxFrame, scale: f32) {
    painter.add(Shape::convex_polygon(
        frame.corners().to_vec(),
        Color32::from_rgba_unmultiplied(60, 200, 255, 30),
        Stroke::new(1.5_f32, Color32::from_rgb(60, 200, 255)),
    ));
    // The crosshair marks the point the part rotates around.
    let stroke = Stroke::new(1.5_f32, Color32::from_rgb(255, 220, 80));
    let arm = 6.0_f32.max(4.0 * scale);
    for arm in [vec2(arm, 0.0), vec2(0.0, arm)] {
        painter.line_segment([frame.pivot - arm, frame.pivot + arm], stroke);
    }
    painter.circle_stroke(frame.pivot, 3.0_f32.max(2.0 * scale), stroke);
    frame.paint_handles(painter, Rules::ALL);
}
