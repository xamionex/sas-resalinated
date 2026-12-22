//! Transform handles shared by every canvas: drag an edge or corner to resize, the inside to move and just outside a corner to rotate.
//! Everything here is in screen points. The tabs own their data and turn a `Step` back into their own units.

use eframe::egui;
use egui::emath::Rot2;
use egui::{Color32, CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, Response, Stroke, Ui, Vec2, vec2};
use std::f32::consts::{PI, TAU};

/// What a corner drag does without Shift. Shift always does the opposite.
const CORNERS_KEEP_PROPORTIONS: bool = false;
/// How far from an edge it can still be grabbed.
const GRAB: f32 = 6.0;
/// How far from a corner a rotation can start.
const ROTATE_REACH: f32 = 22.0;
/// Boxes smaller than this on screen only move, their handles would cover them.
const MIN_HANDLE_BOX: f32 = 10.0;
const ROTATE_SNAP: f32 = PI / 12.0;

pub const KEYS_HINT: &str = "drag an edge or corner to resize (Shift keeps proportions, Alt resizes from the center), arrows nudge (Shift by 10), Esc cancels a drag, Ctrl+Z undoes";

/// Which transforms an object allows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rules {
    pub resize: bool,
    pub rotate: bool,
    /// The box is always centered on its pivot, so both sides move together.
    pub center_x: bool,
    /// The bottom edge cannot move.
    pub fixed_bottom: bool,
}

impl Rules {
    pub const RESIZE: Self = Self { resize: true, rotate: false, center_x: false, fixed_bottom: false };
    pub const ALL: Self = Self { rotate: true, ..Self::RESIZE };
    pub const MOVE: Self = Self { resize: false, ..Self::RESIZE };
}

/// A box rotated around its pivot. `min` and `max` are relative to the pivot before rotation, and a mirrored object has `min` past `max`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxFrame {
    pub pivot: Pos2,
    pub rotation: f32,
    pub min: Vec2,
    pub max: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Move,
    Rotate,
    /// -1 is the `min` side, 1 the `max` side and 0 leaves the axis alone.
    Resize(i8, i8),
}

/// The transform since the drag began, always relative to the start of the drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// `raw` is the pointer travel without the Shift axis lock.
    Move { delta: Vec2, raw: Vec2 },
    /// New box around the old pivot. The same result comes from scaling by `factor` and shifting the pivot by `shift`.
    Resize { min: Vec2, max: Vec2, factor: Vec2, shift: Vec2 },
    Rotate(f32),
    Cancel,
}

impl BoxFrame {
    /// A frame for objects without a size.
    pub fn point(pivot: Pos2) -> Self {
        Self { pivot, rotation: 0.0, min: Vec2::ZERO, max: Vec2::ZERO }
    }

    pub fn corners(&self) -> [Pos2; 4] {
        let rot = Rot2::from_angle(self.rotation);
        let (a, b) = (self.min, self.max);
        [a, vec2(b.x, a.y), b, vec2(a.x, b.y)].map(|corner| self.pivot + rot * corner)
    }

    fn to_local(&self, pos: Pos2) -> Vec2 {
        Rot2::from_angle(-self.rotation) * (pos - self.pivot)
    }

    fn sorted(&self) -> Rect {
        Rect::from_two_pos(self.min.to_pos2(), self.max.to_pos2())
    }

    pub fn contains(&self, pos: Pos2) -> bool {
        self.sorted().contains(self.to_local(pos).to_pos2())
    }

    fn shows_handles(&self) -> bool {
        self.sorted().size().max_elem() >= MIN_HANDLE_BOX
    }

    /// The resize or rotate grip under the pointer. Moving is left to the caller, which knows what else is clickable inside the box.
    pub fn grip_at(&self, pos: Pos2, rules: Rules) -> Option<Grip> {
        if !self.shows_handles() {
            return None;
        }
        let area = self.sorted();
        let p = self.to_local(pos).to_pos2();
        if rules.resize && area.expand(GRAB).contains(p) {
            let side = |p: f32, lo: f32, hi: f32, mirrored: bool| {
                let inner = ((hi - lo) * 0.25).min(GRAB);
                let side = if p >= hi - inner && p >= (lo + hi) * 0.5 {
                    1
                } else if p <= lo + inner {
                    -1
                } else {
                    0
                };
                if mirrored { -side } else { side }
            };
            let x = side(p.x, area.min.x, area.max.x, self.min.x > self.max.x);
            let mut y = side(p.y, area.min.y, area.max.y, self.min.y > self.max.y);
            if rules.fixed_bottom && y == 1 {
                y = 0;
            }
            if (x, y) != (0, 0) {
                return Some(Grip::Resize(x, y));
            }
        }
        let near = self.corners().iter().any(|corner| corner.distance(pos) <= ROTATE_REACH);
        (rules.rotate && near && !area.contains(p)).then_some(Grip::Rotate)
    }

    fn resized(&self, (x, y): (i8, i8), delta: Vec2, keep: bool, center: bool, rules: Rules, min_size: f32) -> Step {
        let old = self.max - self.min;
        let side = vec2(x as f32, y as f32);
        let centered = [rules.center_x || center, center && !rules.fixed_bottom];
        let local = Rot2::from_angle(-self.rotation) * delta;
        let mut new = old;
        for axis in 0..2 {
            let growth = side[axis] * local[axis] * if centered[axis] { 2.0 } else { 1.0 };
            if side[axis] != 0.0 {
                let sign = if old[axis] < 0.0 { -1.0 } else { 1.0 };
                new[axis] = sign * ((old[axis] + growth) * sign).max(min_size);
            }
        }
        if keep && x != 0 && y != 0 && old.length_sq() > 0.0 {
            // Project the drag onto the diagonal, so both axes follow the pointer evenly.
            let smallest = (0..2)
                .filter(|axis| old[*axis] != 0.0)
                .map(|axis| min_size / old[axis].abs())
                .fold(0.0, f32::max);
            new = old * (new.dot(old) / old.length_sq()).max(smallest);
        }
        let (mut min, mut max, mut factor) = (self.min, self.max, Vec2::splat(1.0));
        for axis in 0..2 {
            if side[axis] == 0.0 {
                continue;
            }
            let anchor = match (centered[axis], side[axis] > 0.0) {
                (true, _) => 0.5,
                (false, true) => 0.0,
                (false, false) => 1.0,
            };
            min[axis] = self.min[axis] + anchor * (old[axis] - new[axis]);
            max[axis] = min[axis] + new[axis];
            if old[axis] != 0.0 {
                factor[axis] = new[axis] / old[axis];
            }
        }
        let shift = Rot2::from_angle(self.rotation) * (min - self.min * factor);
        Step::Resize { min, max, factor, shift }
    }

    /// Draw the handle squares. The caller draws the outline in its own style.
    pub fn paint_handles(&self, painter: &egui::Painter, rules: Rules) {
        if !rules.resize || !self.shows_handles() {
            return;
        }
        let corners = self.corners();
        let square = |pos: Pos2| {
            painter.rect(
                Rect::from_center_size(pos, Vec2::splat(7.0)),
                0.0,
                Color32::WHITE,
                Stroke::new(1.0_f32, Color32::from_gray(20)),
                egui::StrokeKind::Middle,
            );
        };
        for index in 0..4 {
            let (a, b) = (corners[index], corners[(index + 1) % 4]);
            // Corner 2 to 3 is the bottom edge.
            if !(rules.fixed_bottom && index >= 2) {
                square(a);
            }
            if a.distance(b) >= 32.0 && !(rules.fixed_bottom && index == 2) {
                square(a.lerp(b, 0.5));
            }
        }
    }

    fn cursor(&self, grip: Grip) -> CursorIcon {
        let Grip::Resize(x, y) = grip else {
            return if grip == Grip::Move { CursorIcon::Move } else { CursorIcon::Alias };
        };
        let size = self.max - self.min;
        let direction = vec2(x as f32 * size.x.signum(), y as f32 * size.y.signum());
        let angle = (Rot2::from_angle(self.rotation) * direction).angle();
        match (angle / (PI / 4.0)).round().rem_euclid(4.0) as i32 {
            0 => CursorIcon::ResizeHorizontal,
            1 => CursorIcon::ResizeNwSe,
            2 => CursorIcon::ResizeVertical,
            _ => CursorIcon::ResizeNeSw,
        }
    }
}

struct Drag<T> {
    grip: Grip,
    press: Pos2,
    frame: BoxFrame,
    rules: Rules,
    min_size: f32,
    start: T,
    moved: bool,
    /// Unwrapped rotation, so turning past half a circle does not jump back.
    turn: f32,
}

/// The drag in progress on one canvas. `T` is what the caller needs to rebuild the object from the start of the drag.
pub struct Handles<T> {
    drag: Option<Drag<T>>,
}

impl<T> Default for Handles<T> {
    fn default() -> Self {
        Self { drag: None }
    }
}

impl<T: Clone> Handles<T> {
    pub fn active(&self) -> bool {
        self.drag.is_some()
    }

    pub fn clear(&mut self) {
        self.drag = None;
    }

    /// Begin a drag. `min_size` is the smallest size a resize can reach.
    pub fn begin(&mut self, grip: Grip, press: Pos2, frame: BoxFrame, rules: Rules, min_size: f32, start: T) {
        self.drag = Some(Drag { grip, press, frame, rules, min_size, start, moved: false, turn: 0.0 });
    }

    /// Call every frame. Returns the transform so far together with the start state it applies to.
    pub fn update(&mut self, ui: &Ui, response: &Response) -> Option<(Step, T)> {
        let drag = self.drag.as_mut()?;
        if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            let drag = self.drag.take()?;
            return drag.moved.then_some((Step::Cancel, drag.start));
        }
        let (held, now, modifiers) = ui.input(|input| {
            (input.pointer.primary_down(), input.pointer.interact_pos(), input.modifiers)
        });
        let dragged = response.dragged_by(PointerButton::Primary) || response.drag_stopped_by(PointerButton::Primary);
        let step = now.filter(|_| dragged).map(|now| {
            drag.moved = true;
            (drag.step(now, modifiers), drag.start.clone())
        });
        if !held {
            self.drag = None;
        }
        step
    }

    /// Show what a press at the pointer would do.
    pub fn set_cursor(&self, ui: &Ui, response: &Response, frame: &BoxFrame, rules: Rules, movable: bool) {
        let icon = if let Some(drag) = &self.drag {
            Some(drag.frame.cursor(drag.grip))
        } else if response.contains_pointer() {
            response.hover_pos().and_then(|pos| {
                let inside = movable && frame.contains(pos);
                let grip = frame.grip_at(pos, rules).or(inside.then_some(Grip::Move));
                grip.map(|grip| frame.cursor(grip))
            })
        } else {
            None
        };
        if let Some(icon) = icon {
            ui.ctx().set_cursor_icon(icon);
        }
    }
}

impl<T> Drag<T> {
    fn step(&mut self, now: Pos2, modifiers: Modifiers) -> Step {
        let raw = now - self.press;
        match self.grip {
            Grip::Move => {
                let mut delta = raw;
                if modifiers.shift {
                    if raw.x.abs() >= raw.y.abs() {
                        delta.y = 0.0;
                    } else {
                        delta.x = 0.0;
                    }
                }
                Step::Move { delta, raw }
            }
            Grip::Rotate => {
                let turn = (now - self.frame.pivot).angle() - (self.press - self.frame.pivot).angle();
                self.turn += (turn - self.turn + PI).rem_euclid(TAU) - PI;
                if modifiers.shift {
                    let snapped = ((self.frame.rotation + self.turn) / ROTATE_SNAP).round() * ROTATE_SNAP;
                    Step::Rotate(snapped - self.frame.rotation)
                } else {
                    Step::Rotate(self.turn)
                }
            }
            Grip::Resize(x, y) => {
                let keep = modifiers.shift != CORNERS_KEEP_PROPORTIONS;
                self.frame.resized((x, y), raw, keep, modifiers.alt, self.rules, self.min_size)
            }
        }
    }
}

/// Where an object sits, for objects that store a location, rotation and scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub loc: Vec2,
    pub rotation: f32,
    pub scale: Vec2,
}

impl Placement {
    /// `zoom` is the screen size of one unit.
    pub fn apply(self, step: Step, zoom: f32) -> Self {
        match step {
            Step::Move { delta, .. } => Self { loc: self.loc + delta / zoom, ..self },
            Step::Rotate(turn) => Self { rotation: self.rotation + turn, ..self },
            Step::Resize { factor, shift, .. } => {
                Self { loc: self.loc + shift / zoom, scale: self.scale * factor, ..self }
            }
            Step::Cancel => self,
        }
    }
}

/// Run the drag and the arrow keys for the selected object of a canvas. Returns the object to change and its new placement.
pub fn drive<K: Copy>(
    handles: &mut Handles<(K, Placement)>,
    ui: &Ui,
    response: &Response,
    selected: Option<(K, Placement)>,
    zoom: f32,
) -> Option<(K, Placement)> {
    if let Some((step, (key, start))) = handles.update(ui, response) {
        return Some((key, start.apply(step, zoom)));
    }
    if handles.active() {
        return None;
    }
    let (key, placement) = selected?;
    nudge(ui.ctx()).map(|delta| (key, Placement { loc: placement.loc + delta, ..placement }))
}

/// A primary or secondary press on the canvas this frame.
/// This reads the event itself: on a slow frame the release can share it and egui then forgets the press origin.
pub fn pressed_at(ui: &Ui, response: &Response) -> Option<(Pos2, PointerButton, Modifiers)> {
    let press = ui.input(|input| {
        input.events.iter().find_map(|event| match *event {
            egui::Event::PointerButton {
                pos,
                button: button @ (PointerButton::Primary | PointerButton::Secondary),
                pressed: true,
                modifiers,
            } => Some((pos, button, modifiers)),
            _ => None,
        })
    })?;
    (response.contains_pointer() && response.rect.contains(press.0)).then_some(press)
}

/// Arrow key movement in units: 1 per press, 10 with Shift. None while a widget has the keyboard.
pub fn nudge(ctx: &egui::Context) -> Option<Vec2> {
    if ctx.egui_wants_keyboard_input() {
        return None;
    }
    ctx.input_mut(|input| {
        let modifiers = input.modifiers;
        if modifiers.ctrl || modifiers.command || modifiers.alt {
            return None;
        }
        let mut count = |key| input.count_and_consume_key(Modifiers::NONE, key) as f32;
        let delta = vec2(
            count(Key::ArrowRight) - count(Key::ArrowLeft),
            count(Key::ArrowDown) - count(Key::ArrowUp),
        );
        (delta != Vec2::ZERO).then_some(delta * if modifiers.shift { 10.0 } else { 1.0 })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;
    use std::f32::consts::FRAC_PI_2;

    fn frame() -> BoxFrame {
        BoxFrame { pivot: pos2(100.0, 100.0), rotation: 0.0, min: vec2(-20.0, -40.0), max: vec2(80.0, 60.0) }
    }

    fn resize(frame: BoxFrame, side: (i8, i8), delta: Vec2, keep: bool, center: bool, rules: Rules) -> (Vec2, Vec2) {
        match frame.resized(side, delta, keep, center, rules, 1.0) {
            Step::Resize { min, max, factor, shift } => {
                // Scaling and shifting must land on the same corners as the new box.
                let moved = BoxFrame {
                    pivot: frame.pivot + shift,
                    min: frame.min * factor,
                    max: frame.max * factor,
                    ..frame
                };
                let direct = BoxFrame { min, max, ..frame };
                for (a, b) in moved.corners().iter().zip(direct.corners()) {
                    assert!(a.distance(b) < 0.01, "{a:?} {b:?}");
                }
                (min, max)
            }
            step => panic!("{step:?}"),
        }
    }

    fn drag(grip: Grip, press: Pos2, frame: BoxFrame) -> Drag<()> {
        Drag { grip, press, frame, rules: Rules::ALL, min_size: 1.0, start: (), moved: false, turn: 0.0 }
    }

    #[test]
    fn edges_and_corners_win_over_the_inside_and_rotation_sits_outside() {
        let f = frame();
        let at = |x, y| f.grip_at(pos2(x, y), Rules::ALL);
        assert_eq!(at(80.0, 60.0), Some(Grip::Resize(-1, -1)));
        assert_eq!(at(180.0, 100.0), Some(Grip::Resize(1, 0)));
        assert_eq!(at(130.0, 163.0), Some(Grip::Resize(0, 1)));
        assert_eq!(at(130.0, 110.0), None);
        assert_eq!(at(192.0, 170.0), Some(Grip::Rotate));
        assert_eq!(at(300.0, 300.0), None);
        assert_eq!(f.grip_at(pos2(192.0, 170.0), Rules::RESIZE), None);
        let fixed = Rules { fixed_bottom: true, ..Rules::RESIZE };
        assert_eq!(f.grip_at(pos2(130.0, 160.0), fixed), None);
        assert_eq!(f.grip_at(pos2(180.0, 160.0), fixed), Some(Grip::Resize(1, 0)));
        assert_eq!(BoxFrame::point(f.pivot).grip_at(f.pivot, Rules::ALL), None);
    }

    #[test]
    fn grips_follow_rotation_and_mirroring() {
        // A quarter turn puts the right side at the bottom.
        let turned = BoxFrame { rotation: FRAC_PI_2, ..frame() };
        assert_eq!(turned.grip_at(pos2(100.0, 180.0), Rules::ALL), Some(Grip::Resize(1, 0)));
        assert_eq!(turned.cursor(Grip::Resize(1, 0)), CursorIcon::ResizeVertical);
        assert_eq!(frame().cursor(Grip::Resize(1, -1)), CursorIcon::ResizeNeSw);
        let mirrored = BoxFrame { min: vec2(80.0, -40.0), max: vec2(-20.0, 60.0), ..frame() };
        assert_eq!(mirrored.grip_at(pos2(180.0, 100.0), Rules::ALL), Some(Grip::Resize(-1, 0)));
        let (min, max) = resize(mirrored, (-1, 0), vec2(10.0, 0.0), false, false, Rules::ALL);
        assert_eq!((min.x, max.x), (90.0, -20.0));
    }

    #[test]
    fn resizing_keeps_the_opposite_side_and_modifiers_change_that() {
        let f = frame();
        let d = vec2(10.0, 30.0);
        assert_eq!(resize(f, (1, 0), d, false, false, Rules::ALL), (f.min, vec2(90.0, 60.0)));
        assert_eq!(resize(f, (-1, -1), d, false, false, Rules::ALL), (vec2(-10.0, -10.0), f.max));
        assert_eq!(resize(f, (1, 0), d, false, true, Rules::ALL), (vec2(-30.0, -40.0), vec2(90.0, 60.0)));
        let (min, max) = resize(f, (1, 1), d, true, false, Rules::ALL);
        assert_eq!(min, f.min);
        assert!((max - vec2(100.0, 80.0)).length() < 0.01);
        // A side never crosses the opposite one.
        assert_eq!(resize(f, (1, 0), vec2(-500.0, 0.0), false, false, Rules::ALL).1.x, -19.0);
        let rotated = BoxFrame { rotation: 0.7, ..f };
        resize(rotated, (-1, 1), vec2(13.0, -5.0), true, true, Rules::ALL);
    }

    #[test]
    fn hitbox_rules_center_the_width_and_pin_the_bottom() {
        let f = BoxFrame { min: vec2(-50.0, -100.0), max: vec2(50.0, 0.0), ..frame() };
        let rules = Rules { center_x: true, fixed_bottom: true, ..Rules::RESIZE };
        assert_eq!(
            resize(f, (1, -1), vec2(10.0, -20.0), false, true, rules),
            (vec2(-60.0, -120.0), vec2(60.0, 0.0))
        );
    }

    #[test]
    fn shift_locks_moves_and_snaps_rotation() {
        let shift = Modifiers::SHIFT;
        let mut moving = drag(Grip::Move, pos2(0.0, 0.0), frame());
        let raw = vec2(3.0, -9.0);
        assert_eq!(moving.step(pos2(3.0, -9.0), shift), Step::Move { delta: vec2(0.0, -9.0), raw });
        assert_eq!(moving.step(pos2(3.0, -9.0), Modifiers::NONE), Step::Move { delta: raw, raw });

        let mut turning = drag(Grip::Rotate, pos2(200.0, 100.0), BoxFrame { rotation: 0.1, ..frame() });
        let Step::Rotate(turn) = turning.step(pos2(200.0, 160.0), shift) else { panic!() };
        assert!(((0.1 + turn).to_degrees() - 30.0).abs() < 1.5 || ((0.1 + turn) / ROTATE_SNAP).fract().abs() < 0.001);
        // Going around more than half a circle keeps counting.
        for degrees in [90.0_f32, 170.0, 250.0] {
            let pos = pos2(100.0, 100.0) + 100.0 * Vec2::angled(degrees.to_radians());
            let Step::Rotate(turn) = turning.step(pos, Modifiers::NONE) else { panic!() };
            assert!((turn.to_degrees() - degrees).abs() < 0.1);
        }
    }

    #[test]
    fn placements_scale_with_the_zoom() {
        let start = Placement { loc: vec2(10.0, 10.0), rotation: 0.0, scale: vec2(1.0, -2.0) };
        let step = Step::Resize { min: Vec2::ZERO, max: Vec2::ZERO, factor: vec2(2.0, 3.0), shift: vec2(4.0, 0.0) };
        let placed = start.apply(step, 2.0);
        assert_eq!((placed.loc, placed.scale), (vec2(12.0, 10.0), vec2(2.0, -6.0)));
        assert_eq!(start.apply(Step::Cancel, 2.0), start);
    }
}
