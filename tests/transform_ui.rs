//! Drives the transform handles of every editor through real egui frames. Handles are found by the cursor they show.
mod support;
use eframe::egui;
use egui::{CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use sas_parser::char_def::{Animation, Frame, KeyFrame, Part};
use sas_parser::sas1::char_def::Sas1CharDef;
use sas_parser::sas1::map::{MapSeg, Sas1Map};
use sas_parser::sas1::skilltree::SkillImg;
use sas_parser::sas1::sprite::SpriteRenderer;
use sas_resalinated::config::ResalinatedConfig;
use sas_resalinated::map_editor::MapFile;
use sas_resalinated::sas1_resalinated::Sas1State;
use sas_resalinated::skilltree_sas2::{LogosCell, SkillTreeSas2Editor};
use support::*;

const ROOT: &str = "/nonexistent-sas-resalinated-test";

/// One editor under test: how to draw it and how to read the edited object.
struct Rig<W> {
    screen: Screen,
    world: W,
    run: fn(&mut egui::Ui, &mut W),
}

impl<W> Rig<W> {
    fn new(screen: Screen, world: W, run: fn(&mut egui::Ui, &mut W)) -> Self {
        let mut rig = Self { screen, world, run };
        rig.screen.settle(&mut rig.world, &rig.run);
        rig
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.screen.frame(events, &mut self.world, &self.run);
    }

    /// The first point of `area` that shows `icon`, scanning rows from the top.
    fn find(&mut self, icon: CursorIcon, area: Rect, step: usize) -> Pos2 {
        for y in (area.min.y as i32..area.max.y as i32).step_by(step) {
            for x in (area.min.x as i32..area.max.x as i32).step_by(step) {
                let pos = pos2(x as f32, y as f32);
                self.frame(vec![Event::PointerMoved(pos)]);
                if self.screen.cursor == icon {
                    return pos;
                }
            }
        }
        panic!("no {icon:?} handle in {area:?}")
    }

    /// The top left corner of the selected box, a little inside the grab zone.
    /// Status texts can wrap the toolbar differently after an edit, so look again before every drag.
    fn corner(&mut self, near: Option<Pos2>) -> Pos2 {
        let area = near.map_or(Rect::from_min_size(Pos2::ZERO, self.screen.size), |near| {
            Rect::from_center_size(near, vec2(80.0, 80.0))
        });
        let step = if near.is_some() { 3 } else { 8 };
        self.find(CursorIcon::ResizeNwSe, area, step)
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        let modifiers = self.screen.modifiers;
        self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }]);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.screen.modifiers = modifiers;
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.screen.modifiers = Modifiers::NONE;
        self.frame(Vec::new());
    }

    /// Press, move in steps while the modifiers are held, then release or cancel with Escape first.
    fn drag(&mut self, start: Pos2, delta: Vec2, held: Modifiers, cancel: bool) {
        self.frame(vec![Event::PointerMoved(start)]);
        self.button(start, true);
        self.screen.modifiers = held;
        for step in 1..=4 {
            self.frame(vec![Event::PointerMoved(start + delta * step as f32 / 4.0)]);
        }
        if cancel {
            self.key(Key::Escape, held);
        }
        // Waiting longer than the typing timeout must not split the undo step.
        for _ in 0..30 {
            self.frame(Vec::new());
        }
        self.screen.modifiers = held;
        self.frame(vec![Event::PointerMoved(start + delta * 1.01)]);
        self.button(start + delta * 1.01, false);
        self.screen.modifiers = Modifiers::NONE;
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    fn undo(&mut self) {
        self.key(Key::Z, Modifiers::COMMAND);
        self.frame(Vec::new());
    }
}

fn state() -> Sas1State {
    let mut state = Sas1State::default();
    state.monsters = Some(monsters());
    state.sheets = Some(sheets());
    state.root = Some(ROOT.into());
    state
}

#[test]
fn texture_cells_resize_from_edges_and_corners() {
    let screen = Screen::new();
    let mut state = state();
    state.sheet_selected = Some(0);
    state.cell_selected = Some(3);
    state.sheet_textures.insert("sheet_one".into(), screen.texture("sheet_one", 256, 256));
    let mut rig = Rig::new(screen, state, |ui, state| {
        let ctx = ui.ctx().clone();
        state.show_textures(ui, &ctx, "")
    });
    let cell = |rig: &Rig<Sas1State>| {
        let cell = rig.world.sheets.as_ref().unwrap().sheets[0].cells[3].clone().unwrap();
        ((cell.x, cell.y, cell.width, cell.height), (cell.origin_x, cell.origin_y))
    };
    let before = cell(&rig);
    assert_eq!(before.0, (150, 150, 40, 40));

    let corner = rig.corner(None);
    rig.drag(corner, vec2(-30.0, -60.0), Modifiers::NONE, false);
    let ((x, y, w, h), origin) = cell(&rig);
    assert!(x < 150 && y < x, "free corner drag: {x} {y}");
    assert_eq!((x + w, y + h, origin), (190, 190, before.1));
    rig.undo();
    assert_eq!(cell(&rig), before, "one undo reverts the whole drag");

    rig.drag(corner, vec2(-30.0, -60.0), Modifiers::SHIFT, false);
    let ((x, y, w, h), _) = cell(&rig);
    assert!(w > 40 && w == h, "Shift keeps proportions: {w}x{h}");
    assert_eq!((x + w, y + h), (190, 190));
    rig.undo();

    rig.drag(corner, vec2(-30.0, -30.0), Modifiers::ALT, false);
    let ((x, _, w, _), _) = cell(&rig);
    assert!(w > 40);
    assert_eq!(2 * x + w, 340, "Alt keeps the center");
    rig.undo();
    assert_eq!(cell(&rig), before);

    rig.drag(corner, vec2(-30.0, -30.0), Modifiers::NONE, true);
    assert_eq!(cell(&rig), before, "Escape cancels");

    // The first match right of the corner row is the right edge, the left edge is left of the corner.
    let right = Rect::from_min_size(corner + vec2(30.0, 30.0), vec2(400.0, 10.0));
    let edge = rig.find(CursorIcon::ResizeHorizontal, right, 4);
    rig.drag(edge, vec2(40.0, 25.0), Modifiers::NONE, false);
    let ((x, y, w, h), _) = cell(&rig);
    assert!(w > 40);
    assert_eq!((x, y, h), (150, 150, 40), "an edge only changes its own axis");
    rig.undo();
    assert_eq!(cell(&rig), before, "the canceled drag left no undo step");

    rig.key(Key::ArrowRight, Modifiers::NONE);
    rig.key(Key::ArrowUp, Modifiers::SHIFT);
    assert_eq!(cell(&rig), ((151, 140, 40, 40), (before.1.0 + 1.0, before.1.1 - 10.0)));
    rig.undo();
    rig.undo();
    assert_eq!(cell(&rig), before);

    let inside = corner + vec2(30.0, 30.0);
    rig.drag(inside, vec2(60.0, 20.0), Modifiers::SHIFT, false);
    let ((x, y, w, h), _) = cell(&rig);
    assert!(x > 150);
    assert_eq!((y, w, h), (150, 40, 40), "Shift locks the move to one axis");
}

#[test]
fn sas1_hitbox_edges_drag_with_a_fixed_bottom() {
    let mut state = state();
    let monster = &mut state.monsters.as_mut().unwrap().monsters[0];
    (monster.box_width, monster.box_height) = (100.0, 200.0);
    state.monster_selected = Some(0);
    // Tall enough to show the hitbox section without scrolling.
    let mut screen = Screen::new();
    screen.size.y = 4000.0;
    let mut rig = Rig::new(screen, state, |ui, state| state.show_monsters(ui, &ResalinatedConfig::default()));
    let size = |rig: &Rig<Sas1State>| {
        let monster = &rig.world.monsters.as_ref().unwrap().monsters[0];
        (monster.box_width, monster.box_height)
    };
    let edge = rig.find(CursorIcon::ResizeVertical, Rect::from_min_max(pos2(700.0, 0.0), pos2(1400.0, 4000.0)), 8);
    rig.drag(edge, vec2(0.0, 41.0), Modifiers::NONE, false);
    let (width, height) = size(&rig);
    assert_eq!(width, 100.0);
    assert!(height < 170.0 && height.fract() == 0.0, "{height}");
    rig.undo();
    assert_eq!(size(&rig), (100.0, 200.0));

    // Below the top edge, so the first match is the left side.
    let below = Rect::from_min_size(edge + vec2(-16.0, 60.0), vec2(120.0, 4.0));
    let side = rig.find(CursorIcon::ResizeHorizontal, below, 4);
    rig.drag(side, vec2(-10.0, 0.0), Modifiers::NONE, false);
    let (width, height) = size(&rig);
    // The drawing shows 200 units over 164 points, and both sides follow the pointer.
    assert!((width - 100.0 - 2.0 * 10.1 * 200.0 / 164.0).abs() <= 1.0, "{width}");
    assert_eq!(height, 200.0);
}

fn image_checks<W>(rig: &mut Rig<W>, read: fn(&W) -> [f32; 5]) {
    let before = read(&rig.world);
    assert_eq!(before[2..], [0.0, 1.0, 1.0]);
    let corner = rig.corner(None);
    rig.drag(corner, vec2(-20.0, -40.0), Modifiers::NONE, false);
    let after = read(&rig.world);
    assert!(after[3] > 1.0 && after[4] > after[3], "{after:?}");
    rig.undo();
    assert_eq!(read(&rig.world), before);

    let corner = rig.corner(Some(corner));
    rig.drag(corner, vec2(-20.0, -40.0), Modifiers::SHIFT, false);
    let after = read(&rig.world);
    assert!(after[3] > 1.0 && (after[3] - after[4]).abs() < 0.001, "{after:?}");
    rig.undo();

    let corner = rig.corner(Some(corner));
    rig.drag(corner, vec2(-20.0, -40.0), Modifiers::NONE, true);
    assert_eq!(read(&rig.world), before, "Escape cancels");

    // Just outside the corner is the rotation ring.
    let outside = rig.corner(Some(corner)) + vec2(-7.0, -7.0);
    rig.frame(vec![Event::PointerMoved(outside)]);
    assert_eq!(rig.screen.cursor, CursorIcon::Alias);
    rig.drag(outside, vec2(60.0, -10.0), Modifiers::SHIFT, false);
    let after = read(&rig.world);
    let steps = after[2].to_degrees() / 15.0;
    assert!(steps.abs() > 0.5 && (steps - steps.round()).abs() < 0.001, "{after:?}");
    assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[3]));
    rig.undo();
    assert_eq!(read(&rig.world), before);

    rig.key(Key::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(read(&rig.world)[0], before[0] - 10.0);
    rig.undo();
    assert_eq!(read(&rig.world), before);
}

#[test]
fn map_segs_resize_rotate_and_nudge() {
    let mut state = state();
    let mut map = Sas1Map::new_blank(20, 20);
    map.layers[7].push(MapSeg {
        texture: "sheet_one".into(),
        idx: 0,
        loc_x: 500.0,
        loc_y: 400.0,
        scale_x: 1.0,
        scale_y: 1.0,
        ..Default::default()
    });
    state.map_editor.set_map(map, String::new());
    state.map_editor.file = Some(MapFile::Sas1 { root: ROOT.into(), classic: false });
    state.map_editor.selected_layer = 7;
    state.map_editor.selected = Some(0);
    let mut rig = Rig::new(Screen::new(), state, |ui, state| {
        let ctx = ui.ctx().clone();
        state.map_editor.selected = Some(0);
        state.show_map(ui, &ctx, 0)
    });
    image_checks(&mut rig, |state| {
        let seg = &state.map_editor.map.as_ref().unwrap().layers[7][0];
        [seg.loc_x, seg.loc_y, seg.rotation, seg.scale_x, seg.scale_y]
    });
}

#[test]
fn sas1_skill_tree_backgrounds_resize_and_rotate() {
    let screen = Screen::new();
    let mut state = state();
    let mut sheet = sheets().sheets.remove(0);
    sheet.name = "logosegs".into();
    let sheets = state.sheets.as_mut().unwrap();
    sheets.by_name.insert("logosegs".into(), sheets.sheets.len() as _);
    sheets.sheets.push(sheet);
    let tree = &mut state.skilltree;
    tree.logosegs_tex = Some(screen.texture("logosegs", 256, 256));
    tree.logosegs_size = [256, 256];
    tree.texture_root = Some(ROOT.into());
    let mut catalog = sas_parser::sas1::skilltree::SkillTreeCatalog::default();
    catalog.imgs.push(SkillImg { img: 0, loc_x: 0.0, loc_y: 0.0, rotation: 0.0, scale_x: 1.0, scale_y: 1.0 });
    tree.catalog = Some(catalog);
    tree.image_mode = true;
    tree.selected_image = Some(0);
    tree.zoom = 1.0;
    let mut rig = Rig::new(screen, state, |ui, state| {
        let ctx = ui.ctx().clone();
        state.show_skilltree(ui, &ctx, &ResalinatedConfig::default())
    });
    image_checks(&mut rig, |state| {
        let image = &state.skilltree.catalog.as_ref().unwrap().imgs[0];
        [image.loc_x, image.loc_y, image.rotation, image.scale_x, image.scale_y]
    });
}

#[test]
fn sas2_skill_tree_backgrounds_resize_and_rotate() {
    let screen = Screen::new();
    let mut tree = SkillTreeSas2Editor::default();
    tree.root = Some(ROOT.into());
    tree.texture_root = Some(ROOT.into());
    tree.logos_tex = Some(screen.texture("logos", 256, 256));
    tree.logos_size = [256, 256];
    tree.logos_cells = vec![Some(LogosCell {
        name: "logo".into(),
        x: 0,
        y: 0,
        width: 120,
        height: 120,
        origin_x: 60.0,
        origin_y: 60.0,
    })];
    let mut catalog = sas_parser::skilltree::SkillTreeCatalog::default();
    catalog.imgs.push(sas_parser::skilltree::SkillImg {
        img: 0,
        loc_x: 0.0,
        loc_y: 0.0,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    });
    tree.catalog = Some(catalog);
    tree.image_mode = true;
    tree.selected_image = Some(0);
    tree.zoom = 1.0;
    let mut rig = Rig::new(screen, tree, |ui, tree| {
        let ctx = ui.ctx().clone();
        tree.show_skilltree(ui, &ctx)
    });
    image_checks(&mut rig, |tree| {
        let image = &tree.catalog.as_ref().unwrap().imgs[0];
        [image.loc_x, image.loc_y, image.rotation, image.scale_x, image.scale_y]
    });
}

#[test]
fn animation_parts_resize_rotate_and_nudge() {
    let mut state = state();
    let mut named = sheets();
    named.by_name.insert("sheet_one".into(), 0);
    state.renderer = Some(SpriteRenderer::new(ROOT, named));
    let part = |x: f32| Part { idx: 0, location: (x, 0.0), scaling: (2.0, 2.0), parent: -1, ..Default::default() };
    let key = KeyFrame { frame_ref: 0, duration: 4, lerp: false, scripts: vec![] };
    state.char_def = Some(Sas1CharDef {
        name: "hero".into(),
        path: "hero".into(),
        tex_name: "sheet_one".into(),
        spec_tex: 0,
        animations: vec![Some(Animation { name: "idle".into(), key_frames: vec![key] })],
        frames: vec![Some(Frame { parts: vec![part(0.0), part(300.0)] })],
    });
    state.animation_selected = Some(0);
    state.keyframe_selected = Some(0);
    state.anim_selected_part = Some(0);
    let mut rig = Rig::new(Screen::new(), state, |ui, state| {
        let ctx = ui.ctx().clone();
        state.show_animations(ui, &ctx)
    });
    image_checks(&mut rig, |state| {
        let part = &state.char_def.as_ref().unwrap().frames[0].as_ref().unwrap().parts[0];
        [part.location.0, part.location.1, part.rotation, part.scaling.0 / 2.0, part.scaling.1 / 2.0]
    });
}

/// Click a button of the part inspector by its label.
fn part_button(rig: &mut Rig<Sas1State>, label: &str) {
    let pos = rig.screen.text(label).unwrap_or_else(|| panic!("no {label} button"));
    rig.frame(vec![Event::PointerMoved(pos)]);
    rig.button(pos, true);
    rig.button(pos, false);
    rig.frame(Vec::new());
}

#[test]
fn part_buttons_leave_the_parents_of_other_parts_alone() {
    let mut state = state();
    let part = |parent: i32| Part { idx: 0, scaling: (2.0, 2.0), parent, ..Default::default() };
    let key = KeyFrame { frame_ref: 0, duration: 4, lerp: false, scripts: vec![] };
    let frame = Frame { parts: vec![part(-1), part(0), part(-1), part(0)] };
    state.char_def = Some(Sas1CharDef {
        name: "hero".into(),
        path: "hero".into(),
        tex_name: "sheet_one".into(),
        spec_tex: 0,
        animations: vec![Some(Animation { name: "idle".into(), key_frames: vec![key] })],
        frames: vec![Some(frame.clone())],
    });
    state.animation_selected = Some(0);
    state.keyframe_selected = Some(0);
    let mut screen = Screen::new();
    screen.size.y = 2000.0;
    let mut rig = Rig::new(screen, state, |ui, state| {
        let ctx = ui.ctx().clone();
        state.show_animations(ui, &ctx)
    });
    let mut parents_after = |selected: usize, label: &str| {
        rig.world.char_def.as_mut().unwrap().frames[0] = Some(frame.clone());
        rig.world.anim_selected_part = Some(selected);
        for _ in 0..3 {
            rig.frame(Vec::new());
        }
        part_button(&mut rig, label);
        let parts = &rig.world.char_def.as_ref().unwrap().frames[0].as_ref().unwrap().parts;
        parts.iter().map(|part| part.parent).collect::<Vec<_>>()
    };
    // Removing the last part used to index past the end.
    assert_eq!(parents_after(3, "Remove"), [-1, 0, -1]);
    assert_eq!(parents_after(1, "Remove"), [-1, -1, 0]);
    assert_eq!(parents_after(1, "Down"), [-1, -1, 0, 0]);
    assert_eq!(parents_after(1, "Detach"), [-1, -1, -1, 0]);
}
