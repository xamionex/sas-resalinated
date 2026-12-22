//! The monster hitbox drawn to scale over the idle sprite, with edges that can be dragged. Used by both games.

use crate::atlas::HitboxPreview;
use crate::sheet_edit::CellHistory;
use crate::tabs::sheet_widgets::{edit_in_progress, undo_pressed};
use crate::tabs::transform::{BoxFrame, Handles, Rules, Step, pressed_at};
use eframe::egui;
use egui::{Color32, PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2, vec2};

/// Mouse help for the (?) next to the heading.
pub const HINT: &str = "Drag an edge or corner to resize the box. Shift keeps proportions, Alt moves the top and bottom together.\nEsc cancels a drag and Ctrl+Z undoes. The width is always centered.";

/// Box size in world units around the ground origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hitbox {
    pub width: f32,
    /// Extent above the origin.
    pub height: f32,
    /// Extent below the origin. None when the game has no such field, the bottom edge is fixed then.
    pub below: Option<f32>,
}

/// Drag and undo state of the hitbox section.
#[derive(Default)]
pub struct HitboxEditor {
    handles: Handles<Hitbox>,
    history: CellHistory<Hitbox>,
    /// Scale and origin of the drawing, kept during a drag so the box does not shrink away from the pointer.
    view: Option<(f32, Vec2)>,
}

impl HitboxEditor {
    /// The box from before the last edit of this monster if Ctrl+Z was pressed.
    pub fn undo(&mut self, ctx: &egui::Context, monster: &str) -> Option<Hitbox> {
        if !undo_pressed(ctx) {
            return None;
        }
        self.history.undo(monster)?.into_iter().next().flatten()
    }

    /// Note this frame's edits for undo, from the handles and from the number fields.
    pub fn record(&mut self, ctx: &egui::Context, monster: &str, before: Hitbox, after: Hitbox) {
        self.history.record(monster, vec![Some(before)], &[Some(after)], edit_in_progress(ctx));
    }

    /// Draw the box and return its new size while it is dragged.
    pub fn show(&mut self, ui: &mut Ui, hitbox: Hitbox, shadow_width: f32, preview: Option<&HitboxPreview>) -> Option<Hitbox> {
        let width = hitbox.width.max(1.0);
        let height = hitbox.height.max(0.0);
        let below = hitbox.below.unwrap_or(0.0).max(0.0);

        let area = vec2(ui.available_width().min(260.0), 200.0);
        let (rect, response) = ui.allocate_exact_size(area, Sense::drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_gray(28));

        // Extents from the origin that contain both the box and the sprite.
        let mut space = Rect::from_min_max(Pos2::new(-width * 0.5, -height), Pos2::new(width * 0.5, below));
        let sprite = preview.map(|preview| {
            let (x, y) = preview.origin;
            let size = vec2(preview.size.0 as f32, preview.size.1 as f32);
            Rect::from_min_size(Pos2::new(-x, -y), size)
        });
        if let Some(sprite) = sprite {
            space = space.union(sprite);
        }
        let pad = 18.0;
        let room = rect.size() - Vec2::splat(2.0 * pad);
        let scale = (room.x / space.width().max(1.0)).min(room.y / space.height().max(1.0));
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let fitted = (scale, Vec2::splat(pad) - space.min.to_vec2() * scale);
        if !self.handles.active() {
            self.view = Some(fitted);
        }
        let (scale, offset) = self.view.unwrap_or(fitted);
        let origin = rect.min + offset;
        let frame_of = |hitbox: Hitbox| BoxFrame {
            pivot: origin,
            rotation: 0.0,
            min: vec2(-hitbox.width.max(1.0) * 0.5, -hitbox.height.max(0.0)) * scale,
            max: vec2(hitbox.width.max(1.0) * 0.5, hitbox.below.unwrap_or(0.0).max(0.0)) * scale,
        };
        let rules = Rules { center_x: true, fixed_bottom: hitbox.below.is_none(), ..Rules::RESIZE };

        if let Some((press, PointerButton::Primary, _)) = pressed_at(ui, &response)
            && let Some(grip) = frame_of(hitbox).grip_at(press, rules)
        {
            self.handles.begin(grip, press, frame_of(hitbox), rules, 0.0, hitbox);
        }
        let edited = self.handles.update(ui, &response).map(|(step, start)| match step {
            Step::Resize { min, max, .. } => resized(start, min / scale, max / scale),
            _ => start,
        });
        let shown = edited.unwrap_or(hitbox);
        let frame = frame_of(shown);
        self.handles.set_cursor(ui, &response, &frame, rules, false);

        if let (Some(preview), Some(sprite)) = (preview, sprite) {
            painter.image(
                preview.handle.id(),
                Rect::from_min_size(origin + sprite.min.to_vec2() * scale, sprite.size() * scale),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let box_rect = Rect::from_min_max(origin + frame.min, origin + frame.max);
        painter.rect_filled(box_rect, 0.0, Color32::from_rgba_unmultiplied(220, 60, 60, 40));
        painter.rect_stroke(
            box_rect,
            0.0,
            Stroke::new(1.5_f32, Color32::from_rgb(230, 80, 80)),
            egui::StrokeKind::Middle,
        );
        // The shadow only has a width here, drawn on the ground line.
        if shadow_width > 0.0 {
            let half = vec2(shadow_width * 0.5 * scale, 0.0);
            painter.line_segment(
                [origin - half, origin + half],
                Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(120, 120, 180, 160)),
            );
        }
        for arm in [vec2(5.0, 0.0), vec2(0.0, 5.0)] {
            painter.line_segment([origin - arm, origin + arm], Stroke::new(1.5_f32, Color32::from_rgb(255, 220, 80)));
        }
        frame.paint_handles(&painter, rules);
        edited
    }
}

/// The dragged box in whole units. Sides that did not move keep their exact value.
fn resized(start: Hitbox, min: Vec2, max: Vec2) -> Hitbox {
    let pick = |old: f32, new: f32, least: f32| if (new - old).abs() < 0.01 { old } else { new.round().max(least) };
    Hitbox {
        width: pick(start.width, max.x - min.x, 1.0),
        height: pick(start.height, -min.y, if start.below.is_some() { 0.0 } else { 1.0 }),
        below: start.below.map(|below| pick(below, max.y, 0.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragged_boxes_use_whole_units_and_keep_untouched_sides() {
        let start = Hitbox { width: 50.5, height: 80.0, below: Some(4.0) };
        let result = resized(start, vec2(-25.25, -90.4), vec2(25.25, -3.0));
        assert_eq!(result, Hitbox { width: 50.5, height: 90.0, below: Some(0.0) });
        let start = Hitbox { width: 50.0, height: 80.0, below: None };
        assert_eq!(resized(start, Vec2::ZERO, Vec2::ZERO), Hitbox { width: 1.0, height: 1.0, below: None });
    }
}
