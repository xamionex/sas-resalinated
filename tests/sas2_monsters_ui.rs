//! Your SaS2 Monsters tab now draws its grid through the shared `TileGrid`. This keeps its behaviour pinned.
mod support;
use eframe::egui;
use sas_parser::monster_catalog::{MonsterCatalog, MonsterDef, MonsterField, MonsterFieldValue};
use sas_resalinated::app::ResalinatedApp;
use sas_resalinated::tabs::monsters;
use std::collections::HashSet;
use support::Screen;

fn def(name: &str, title: &str, type_: i32, sub_type: i32) -> MonsterDef {
    MonsterDef {
        name: name.into(),
        // Real catalogs always carry one entry per language.
        titles: vec![title.into(); 20],
        descriptions: vec![String::new(); 20],
        type_,
        sub_type,
        cost: 0.0,
        img: 0,
        alt_img: 0,
        texture: "tex".into(),
        def: "chardef".into(),
        box_width: 0,
        box_height: 0,
        box_sub_height: 0,
        shadow_width: 0,
        shadow_height: 0,
        fields: Vec::new(),
        flags: Vec::new(),
    }
}

fn catalog() -> MonsterCatalog {
    MonsterCatalog {
        monsters: vec![
            def("rat", "Giant Rat", 1, 0),
            def("wolf", "Grey Wolf", 1, 2),
            def("spike", "Spike Trap", 3, 1),
        ],
        by_name: Default::default(),
    }
}

fn app() -> ResalinatedApp {
    let mut app = ResalinatedApp::default();
    app.vanilla_monster_catalog = Some(catalog());
    app.working_monster_catalog = Some(catalog());
    app
}

fn run(ui: &mut egui::Ui, app: &mut ResalinatedApp) {
    monsters::show(app, ui);
}

/// Click across the grid area and record every monster that can be picked.
/// The sweep stays below the toolbar rows, where the buttons would edit the catalog.
fn pickable(screen: &mut Screen, app: &mut ResalinatedApp) -> HashSet<usize> {
    let mut seen = HashSet::new();
    for y in (150..520).step_by(14) {
        for x in (340..850).step_by(16) {
            screen.click(egui::pos2(x as f32, y as f32), app, &run);
            if let Some(selected) = app.selected_monster_idx {
                seen.insert(selected);
            }
        }
    }
    seen
}

#[test]
fn it_draws_with_every_selection_shape() {
    let mut screen = Screen::new();
    let mut app = app();
    screen.settle(&mut app, &run);
    app.monster_disabled.insert("wolf".into());
    for (single, many) in [(None, vec![]), (Some(0), vec![0]), (Some(1), vec![0, 1, 2]), (Some(99), vec![99])] {
        app.selected_monster_idx = single;
        app.selected_monster_idxs = many.into_iter().collect();
        screen.settle(&mut app, &run);
    }
}

#[test]
fn clicking_a_tile_selects_that_monster_and_search_narrows_the_grid() {
    let mut screen = Screen::new();
    let mut app = app();
    screen.settle(&mut app, &run);
    let all = pickable(&mut screen, &mut app);
    assert!(all.len() >= 2, "expected several monsters to be pickable, got {all:?}");
    assert!(all.iter().all(|i| *i < 3));

    app.monster_search_filter = "trap".into();
    app.selected_monster_idx = None;
    app.selected_monster_idxs.clear();
    screen.settle(&mut app, &run);
    assert_eq!(pickable(&mut screen, &mut app), HashSet::from([2]));
}

#[test]
fn a_disabled_monster_stays_clickable() {
    let mut screen = Screen::new();
    let mut app = app();
    app.monster_disabled.insert("rat".into());
    app.monster_disabled.insert("wolf".into());
    app.monster_disabled.insert("spike".into());
    screen.settle(&mut app, &run);
    let seen = pickable(&mut screen, &mut app);
    assert!(!seen.is_empty(), "disabled tiles are taller, they must still be laid out and clickable");
}

#[test]
fn only_a_single_monster_can_be_renamed() {
    let mut screen = Screen::new();
    let mut app = app();
    app.selected_monster_idx = Some(0);
    screen.settle(&mut app, &run);
    assert!(screen.text("Name:").is_some());
    app.selected_monster_idxs = [0, 1].into();
    screen.settle(&mut app, &run);
    assert!(screen.text("2 monsters selected").is_some());
    assert!(screen.text("Name:").is_none(), "two monsters with the same name do not survive loading the preset");
}

#[test]
fn dragging_the_hitbox_top_edge_changes_only_the_height() {
    use egui::{CursorIcon, Event, Key, Modifiers, PointerButton, pos2};
    let mut screen = Screen::new();
    let mut app = app();
    app.selected_monster_idx = Some(0);
    let monster = &mut app.working_monster_catalog.as_mut().unwrap().monsters[0];
    (monster.box_width, monster.box_height, monster.box_sub_height) = (100, 200, 20);
    screen.settle(&mut app, &run);
    let size = |app: &ResalinatedApp| {
        let monster = &app.working_monster_catalog.as_ref().unwrap().monsters[0];
        (monster.box_width, monster.box_height, monster.box_sub_height)
    };
    let edge = (0..900)
        .step_by(4)
        .flat_map(|y| (400..1400).step_by(8).map(move |x| pos2(x as f32, y as f32)))
        .find(|pos| {
            screen.frame(vec![Event::PointerMoved(*pos)], &mut app, &run);
            screen.cursor == CursorIcon::ResizeVertical
        })
        .expect("the hitbox shows a top handle");
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let end = edge + egui::vec2(0.0, 40.0);
    screen.frame(vec![button(edge, true)], &mut app, &run);
    screen.frame(vec![Event::PointerMoved(edge + egui::vec2(0.0, 20.0))], &mut app, &run);
    screen.frame(vec![Event::PointerMoved(end)], &mut app, &run);
    screen.frame(vec![button(end, false)], &mut app, &run);
    screen.settle(&mut app, &run);
    let (width, height, below) = size(&app);
    assert_eq!((width, below), (100, 20));
    assert!((height - 146).abs() <= 1, "{height}");

    screen.modifiers = Modifiers::COMMAND;
    let undo = Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    screen.frame(vec![undo], &mut app, &run);
    assert_eq!(size(&app), (100, 200, 20));
}

#[test]
fn general_rows_are_left_of_the_list_and_dropdowns_right_of_it() {
    let mut screen = Screen::new();
    screen.size.y = 3000.0;
    let mut app = app();
    app.selected_monster_idx = Some(0);
    screen.settle(&mut app, &run);
    let x = |text: &str| screen.text(text).unwrap_or_else(|| panic!("{text} is not drawn")).x;
    let list = x("Search:");
    for text in ["Name:", "Definition:", "Type:", "Localization", "Clone"] {
        assert!(x(text) < list, "{text}");
    }
    for text in ["Stats", "Defenses", "Behavior", "Hitbox and Render", "Animations", "Sounds", "Drops", "Unused"] {
        assert!(x(text) > list, "{text}");
    }
}

#[test]
fn drawing_a_monster_changes_nothing() {
    let mut screen = Screen::new();
    let mut app = app();
    for index in 0..3 {
        app.selected_monster_idx = Some(index);
        screen.settle(&mut app, &run);
    }
    let bytes = |catalog: &Option<MonsterCatalog>| catalog.as_ref().unwrap().to_bytes().unwrap();
    assert_eq!(bytes(&app.working_monster_catalog), bytes(&app.vanilla_monster_catalog));
}

#[test]
fn fields_and_drops_show_ten_rows_in_a_full_sidebar() {
    for font_size in [12.0, 18.0] {
        let mut screen = Screen::new();
        let mut app = app();
        app.config.sidebar_font_size = font_size;
        let fields = (0..67).map(|id| MonsterField { id, data_type: 0, value: MonsterFieldValue::Float(1.0) });
        app.working_monster_catalog.as_mut().unwrap().monsters[0].fields = fields.collect();
        app.selected_monster_idx = Some(0);
        // A tall window to open the list, then a normal one where the sidebar has to scroll.
        screen.size.y = 4000.0;
        screen.settle(&mut app, &run);
        let header = screen.texts().iter().find(|(text, _)| text.starts_with("Fields (")).unwrap().1;
        screen.click(header, &mut app, &run);
        for _ in 0..10 {
            screen.settle(&mut app, &run);
        }
        screen.size.y = 900.0;
        screen.settle(&mut app, &run);
        let (mut most_fields, mut most_drops) = (0, 0);
        for _ in 0..80 {
            // The left edge of the panel, so the lists themselves do not take the scrolling.
            let wheel = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -60.0),
                phase: egui::TouchPhase::Move,
                modifiers: Default::default(),
            };
            let pointer = egui::Event::PointerMoved(egui::pos2(header.x, 20.0));
            screen.frame(vec![pointer, wheel], &mut app, &run);
            screen.settle(&mut app, &run);
            let count = |matches: &dyn Fn(&str) -> bool| screen.texts().iter().filter(|(text, _)| matches(text)).count();
            let is_field = |text: &str| text.split_once(": ").is_some_and(|(id, _)| id.parse::<i32>().is_ok());
            most_fields = most_fields.max(count(&is_field));
            most_drops = most_drops.max(count(&|text| text.starts_with("Item ") && text.ends_with(':')));
        }
        assert!((10..=12).contains(&most_fields), "{most_fields} fields at font size {font_size}");
        assert_eq!(most_drops, 5, "font size {font_size}");
    }
}
