//! Headless UI checks for the grouped, wrapping tab bar.
mod support;

use eframe::egui::{self, Rect};
use sas_parser::Game;
use sas_resalinated::tabs::{self, Tab, TabBarLayout};
use std::cell::RefCell;
use std::rc::Rc;
use support::Screen;

struct World {
    active: Tab,
    game: Game,
    use_dropdown: bool,
    font_size: f32,
    layout: Rc<RefCell<TabBarLayout>>,
}

fn world(game: Game, use_dropdown: bool, font_size: f32) -> World {
    World {
        active: Tab::Manager,
        game,
        use_dropdown,
        font_size,
        layout: Rc::new(RefCell::new(TabBarLayout::default())),
    }
}

fn run(ui: &mut egui::Ui, world: &mut World) {
    ui.horizontal_wrapped(|ui| {
        let layout = tabs::tab_bar(
            ui,
            world.font_size,
            &mut world.active,
            world.game,
            world.use_dropdown,
        );
        *world.layout.borrow_mut() = layout;
    });
}

fn tab_rect(world: &World, tab: Tab) -> Rect {
    world
        .layout
        .borrow()
        .tabs
        .iter()
        .find(|(candidate, _)| *candidate == tab)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("tab {tab:?} was not drawn"))
}

fn group_rect(world: &World, label: &str) -> Rect {
    world
        .layout
        .borrow()
        .groups
        .iter()
        .find(|(candidate, _)| *candidate == label)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("group {label} was not drawn"))
}

fn drawn_tabs(world: &World) -> Vec<Tab> {
    world
        .layout
        .borrow()
        .tabs
        .iter()
        .map(|(tab, _)| *tab)
        .collect()
}

#[test]
fn inline_tabs_wrap_in_grouped_order_and_stay_clickable() {
    let mut screen = Screen::new();
    // Large font forces several lines inside the 1400 px test viewport.
    let mut w = world(Game::Sas2, false, 32.0);
    screen.settle(&mut w, &run);

    assert!(w.layout.borrow().groups.is_empty());
    let mut rects: Vec<(Tab, Rect)> = w.layout.borrow().tabs.clone();
    let expected: Vec<Tab> = tabs::game_tabs(Game::Sas2)
        .into_iter()
        .map(|entry| entry.tab)
        .collect();
    assert_eq!(rects.len(), expected.len());
    rects.sort_by(|a, b| {
        (a.1.min.y, a.1.min.x)
            .partial_cmp(&(b.1.min.y, b.1.min.x))
            .unwrap()
    });
    let actual: Vec<Tab> = rects.iter().map(|(tab, _)| *tab).collect();
    assert_eq!(actual, expected);

    let rows: std::collections::HashSet<i32> = rects
        .iter()
        .map(|(_, rect)| rect.min.y.round() as i32)
        .collect();
    assert!(
        rows.len() > 1,
        "expected inline tabs to wrap onto several rows"
    );

    let spells = tab_rect(&w, Tab::Spells).center();
    screen.click(spells, &mut w, &run);
    assert_eq!(w.active, Tab::Spells);
}

#[test]
fn equipment_and_characters_dropdowns_open_on_hover_and_click() {
    let mut screen = Screen::new();
    let mut w = world(Game::Sas2, true, 14.0);
    screen.settle(&mut w, &run);

    let groups: Vec<&'static str> = w
        .layout
        .borrow()
        .groups
        .iter()
        .map(|(label, _)| *label)
        .collect();
    assert_eq!(groups, vec!["Equipment", "Characters"]);
    assert!(!drawn_tabs(&w).contains(&Tab::Items));
    assert!(!drawn_tabs(&w).contains(&Tab::Monsters));
    assert!(drawn_tabs(&w).contains(&Tab::Projectiles));

    // Hovering Equipment opens its dropdown without a click.
    let equipment = group_rect(&w, "Equipment").center();
    screen.frame(vec![egui::Event::PointerMoved(equipment)], &mut w, &run);
    screen.settle(&mut w, &run);
    let hovered_members = drawn_tabs(&w);
    assert!(hovered_members.contains(&Tab::Items));
    assert!(hovered_members.contains(&Tab::Talismans));
    assert!(hovered_members.contains(&Tab::Artifacts));

    let talisman = tab_rect(&w, Tab::Talismans).center();
    screen.click(talisman, &mut w, &run);
    screen.settle(&mut w, &run);
    assert_eq!(w.active, Tab::Talismans);
    assert!(!drawn_tabs(&w).contains(&Tab::Talismans));

    // Clicking the Characters parent opens its dropdown too.
    let characters = group_rect(&w, "Characters").center();
    screen.click(characters, &mut w, &run);
    screen.settle(&mut w, &run);
    let character_members = drawn_tabs(&w);
    for tab in [
        Tab::Monsters,
        Tab::Animations,
        Tab::CharClasses,
        Tab::HazeburntSpawns,
    ] {
        assert!(
            character_members.contains(&tab),
            "{tab:?} should be in the Characters dropdown"
        );
    }
    let animations = tab_rect(&w, Tab::Animations).center();
    screen.click(animations, &mut w, &run);
    screen.settle(&mut w, &run);
    assert_eq!(w.active, Tab::Animations);

    // Ungrouped tabs remain direct buttons.
    let projectiles = tab_rect(&w, Tab::Projectiles).center();
    screen.click(projectiles, &mut w, &run);
    assert_eq!(w.active, Tab::Projectiles);
}

#[test]
fn sas1_uses_only_the_characters_dropdown_and_keeps_items_direct() {
    let mut screen = Screen::new();
    let mut w = world(Game::Sas1, true, 14.0);
    screen.settle(&mut w, &run);

    let groups: Vec<&'static str> = w
        .layout
        .borrow()
        .groups
        .iter()
        .map(|(label, _)| *label)
        .collect();
    assert_eq!(groups, vec!["Characters"]);
    assert_eq!(
        drawn_tabs(&w),
        vec![
            Tab::Manager,
            Tab::PresetInfo,
            Tab::Items,
            Tab::Textures,
            Tab::SkillTree,
            Tab::Map,
            Tab::Images,
            Tab::Shop,
            Tab::Spells,
            Tab::CreedItems,
            Tab::Helpers,
            Tab::Globals,
            Tab::HitTable,
            Tab::CharacterSheet,
        ]
    );

    let characters = group_rect(&w, "Characters").center();
    screen.click(characters, &mut w, &run);
    screen.settle(&mut w, &run);
    let open = drawn_tabs(&w);
    assert!(open.contains(&Tab::Monsters));
    assert!(open.contains(&Tab::Animations));
    assert!(open.contains(&Tab::CharClasses));
    assert!(!open.contains(&Tab::HazeburntSpawns));

    let monsters = tab_rect(&w, Tab::Monsters).center();
    screen.click(monsters, &mut w, &run);
    assert_eq!(w.active, Tab::Monsters);
}
