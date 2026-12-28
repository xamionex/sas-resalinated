//! A headless egui screen that can run frames and click, plus small hand-built SaS1 catalogs.
#![allow(dead_code)]
use eframe::egui;
use egui::{Event, PointerButton, Pos2, RawInput, Rect, vec2};
use sas_parser::sas1::catalog::{LootCatalog, LootCategory, LootDef, MonsterCatalog, MonsterDef};
use sas_parser::sas1::{SpriteCell, TextureSheet, TextureSheetCatalog};
use std::ops::Range;

pub struct Screen {
    pub ctx: egui::Context,
    time: f64,
    /// Keys held during the next frames.
    pub modifiers: egui::Modifiers,
    /// Cursor shown by the last frame.
    pub cursor: egui::CursorIcon,
    pub size: egui::Vec2,
    /// Every text drawn by the last frame with its center.
    texts: Vec<(String, Pos2)>,
}

impl Screen {
    pub fn new() -> Self {
        Self { ctx: egui::Context::default(), time: 0.0, modifiers: Default::default(), cursor: Default::default(), size: vec2(1400.0, 900.0), texts: Vec::new() }
    }

    pub fn texture(&self, name: &str, width: usize, height: usize) -> egui::TextureHandle {
        let image = egui::ColorImage::filled([width, height], egui::Color32::GRAY);
        self.ctx.load_texture(name, image, Default::default())
    }

    pub fn frame<W>(&mut self, events: Vec<Event>, world: &mut W, run: &impl Fn(&mut egui::Ui, &mut W)) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events: std::iter::once(Event::ModifiersChanged(self.modifiers)).chain(events).collect(),
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| run(ui, world));
        });
        self.cursor = output.platform_output.cursor_icon;
        self.texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some((text.galley.text().to_string(), text.visual_bounding_rect().center())),
                _ => None,
            })
            .collect();
        // There is no renderer here, so texture uploads have nowhere to go.
        output.textures_delta.clear();
    }

    /// Every text drawn by the last frame with its center.
    pub fn texts(&self) -> &[(String, Pos2)] {
        &self.texts
    }

    /// Center of the last drawn text that reads exactly `label`.
    pub fn text(&self, label: &str) -> Option<Pos2> {
        self.texts.iter().rev().find(|(text, _)| text == label).map(|(_, pos)| *pos)
    }

    pub fn settle<W>(&mut self, world: &mut W, run: &impl Fn(&mut egui::Ui, &mut W)) {
        for _ in 0..3 {
            self.frame(Vec::new(), world, run);
        }
    }

    pub fn click<W>(&mut self, pos: Pos2, world: &mut W, run: &impl Fn(&mut egui::Ui, &mut W)) {
        let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame(vec![Event::PointerMoved(pos), press(true)], world, run);
        self.frame(vec![press(false)], world, run);
        self.frame(Vec::new(), world, run);
    }

    /// Scroll down with the pointer at `pos` and return the most texts that were visible at once and that `matches` accepts.
    pub fn most_visible<W>(&mut self, pos: Pos2, world: &mut W, run: &impl Fn(&mut egui::Ui, &mut W), matches: impl Fn(&str) -> bool) -> usize {
        let mut most = 0;
        for _ in 0..80 {
            let wheel = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -60.0),
                phase: egui::TouchPhase::Move,
                modifiers: Default::default(),
            };
            self.frame(vec![Event::PointerMoved(pos), wheel], world, run);
            self.settle(world, run);
            most = most.max(self.texts.iter().filter(|(text, _)| matches(text)).count());
        }
        most
    }

    /// Click across a region, row by row, until `done` returns true.
    pub fn sweep<W>(
        &mut self,
        world: &mut W,
        run: &impl Fn(&mut egui::Ui, &mut W),
        xs: Range<i32>,
        ys: Range<i32>,
        step: (usize, usize),
        mut done: impl FnMut(&W) -> bool,
    ) -> bool {
        for y in ys.step_by(step.1) {
            for x in xs.clone().step_by(step.0) {
                self.click(Pos2::new(x as f32, y as f32), world, run);
                if done(world) {
                    return true;
                }
            }
        }
        false
    }
}

pub fn loot_def(name: &str, title: &str, category: i32, loot_type: i32, img: i32) -> LootDef {
    LootDef {
        name: name.into(),
        title: vec![title.into(); 13],
        desc: vec![String::new(); 13],
        category,
        loot_type,
        img,
        values: vec![0.0; sas_parser::sas1::catalog::value_count(category)],
        ..Default::default()
    }
}

/// Weapons (a sword and a dagger, so two subtype groups) and one armor piece.
pub fn loot() -> LootCatalog {
    let mut categories = vec![LootCategory::default(); 8];
    categories[0].items = vec![
        loot_def("sword_a", "Short Sword", 0, 1, 3),
        loot_def("dagger_b", "Dagger", 0, 0, 4),
        loot_def("sword_c", "Long Sword", 0, 1, 5),
    ];
    categories[2].items = vec![loot_def("helm_a", "Iron Helm", 2, 0, 6)];
    LootCatalog { categories }
}

pub fn monster(name: &str, title: &str, monster_type: i32) -> MonsterDef {
    MonsterDef {
        name: name.into(),
        title: vec![title.into(); 13],
        desc: vec![String::new(); 13],
        def: format!("{name}_def"),
        monster_type,
        bestiary: true,
        ..Default::default()
    }
}

pub fn monsters() -> MonsterCatalog {
    MonsterCatalog {
        monsters: vec![monster("drowned", "Drowned", 1), monster("old_chest", "Old Chest", 2), monster("rat", "Rat", 1)],
    }
}

pub fn sheets() -> TextureSheetCatalog {
    let cell = |name: &str, x, y, w, h| {
        Some(SpriteCell {
            name: name.into(),
            x,
            y,
            width: w,
            height: h,
            origin_x: 2.0,
            origin_y: 2.0,
            char_ref: 0,
            flags: 0,
        })
    };
    TextureSheetCatalog {
        sheets: vec![
            TextureSheet {
                name: "sheet_one".into(),
                kind: 0,
                cells: vec![cell("big", 0, 0, 120, 120), cell("small", 10, 10, 20, 20), None, cell("far", 150, 150, 40, 40)],
            },
            TextureSheet { name: "sheet_two".into(), kind: 0, cells: vec![] },
        ],
        by_name: Default::default(),
    }
}
