//! The SaS2 item sidebar: which dropdowns an item has, that every row edits the field its label names, and what several selected items share.
mod support;
use eframe::egui;
use egui::Pos2;
use sas_parser::Edition;
use sas_parser::loot_catalog::{LootCatalog, LootDef, LootField, LootFieldValue};
use sas_parser::loot_names::get_field_name;
use sas_resalinated::app::ResalinatedApp;
use sas_resalinated::config::ResalinatedConfig;
use sas_resalinated::tabs::items;
use support::Screen;

/// Id and data type of every field, in the order of the game file.
fn layout(type_: i32) -> Vec<(i32, i32)> {
    match type_ {
        0 => vec![
            (16, 2), (0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (13, 0), (6, 0), (17, 3), (14, 0), (15, 2),
            (7, 4), (8, 2), (9, 4), (10, 2), (11, 4), (12, 2),
        ],
        1 => vec![
            (23, 2), (0, 0), (1, 0), (31, 0), (32, 0), (17, 2), (18, 2), (19, 2), (21, 2), (20, 2), (27, 3),
            (14, 5), (24, 2), (28, 2), (33, 2), (15, 5), (25, 2), (29, 2), (34, 2), (16, 5), (26, 2), (30, 2), (35, 2),
            (8, 0), (9, 0), (10, 0), (22, 0), (11, 0), (12, 0), (13, 2), (2, 4), (3, 2), (4, 4), (5, 2), (6, 4), (7, 2),
        ],
        2 => vec![
            (20, 2), (0, 0), (1, 0), (14, 2), (15, 2), (16, 2), (18, 2), (17, 2), (8, 0), (9, 0), (10, 0), (19, 0),
            (11, 0), (12, 0), (13, 2), (2, 4), (3, 2), (4, 4), (5, 2), (6, 4), (7, 2),
        ],
        3 => [(0, 3), (38, 2), (1, 2), (2, 4), (39, 3), (40, 3), (41, 2), (3, 3), (4, 2), (5, 2)]
            .into_iter()
            .chain((6..38).map(|id| (id, if id % 2 == 0 { 4 } else { 2 })))
            .collect(),
        4 => vec![(2, 2), (0, 2), (1, 2)],
        6 => vec![(0, 4), (1, 2), (2, 4), (3, 2), (4, 4), (5, 2)],
        7 => vec![(0, 0), (1, 6), (3, 2), (2, 2)],
        8 => vec![(0, 7)],
        _ => Vec::new(),
    }
}

/// Fields the game never reads, so the sidebar marks them.
fn unused(type_: i32) -> &'static [i32] {
    match type_ {
        0 => &[14],
        1 => &[17, 18, 19, 20, 21, 24, 25, 26, 28, 29, 30, 33, 34, 35],
        2 => &[14, 15, 16, 17, 18],
        _ => &[],
    }
}

/// An item whose every value tells which field it is, for example 1031 or loot_14.
fn item(name: &str, type_: i32) -> LootDef {
    let fields = layout(type_)
        .into_iter()
        .map(|(id, data_type)| LootField {
            id,
            data_type,
            value: match data_type {
                0 => LootFieldValue::Float(1000.0 + id as f32),
                2 | 6 => LootFieldValue::Int(1000 + id),
                3 => LootFieldValue::Bool(true),
                _ => LootFieldValue::String(format!("loot_{id}")),
            },
        })
        .collect();
    LootDef {
        id: 0,
        name: name.into(),
        title: vec![name.to_uppercase(); 20],
        description: vec![String::new(); 20],
        type_,
        sub_type: 0,
        cost: 0.0,
        img: -1,
        alt_img: -1,
        texture: String::new(),
        fields,
        flags: Vec::new(),
        token_loot: String::new(),
        token_cost: 0,
    }
}

fn app(defs: Vec<LootDef>) -> ResalinatedApp {
    let catalog = LootCatalog {
        by_name: defs.iter().enumerate().map(|(index, def)| (def.name.clone(), index)).collect(),
        loot_defs: defs,
        black_starstone_index: None,
        gray_starstone_index: None,
    };
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
    app.vanilla_catalog = Some(catalog.clone());
    app.working_catalog = Some(catalog);
    app.selected_item_idx = Some(0);
    app
}

fn run(ui: &mut egui::Ui, app: &mut ResalinatedApp) {
    items::show(app, ui);
}

/// Tall enough to have every row on screen at once.
fn screen(app: &mut ResalinatedApp) -> Screen {
    let mut screen = Screen::new();
    screen.size = egui::vec2(1600.0, 3000.0);
    screen.settle(app, &run);
    screen
}

fn fields(app: &ResalinatedApp) -> &[LootField] {
    &app.working_catalog.as_ref().unwrap().loot_defs[0].fields
}

/// Ids of the fields that have another value than before.
fn changed(now: &[LootField], before: &[LootField]) -> Vec<i32> {
    now.iter()
        .zip(before)
        .filter(|(now, before)| format!("{:?}", now.value) != format!("{:?}", before.value))
        .map(|(now, _)| now.id)
        .collect()
}

/// Titles of the field dropdowns, from top to bottom.
fn dropdowns(screen: &Screen) -> Vec<String> {
    let mut found: Vec<&(String, Pos2)> = screen
        .texts()
        .iter()
        .filter(|(text, _)| {
            ["Stats", "Crafting Loot", "Magic", "Upgrade"].contains(&text.as_str()) || text.starts_with("Fields (")
        })
        .collect();
    found.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    found.into_iter().map(|(text, _)| text.clone()).collect()
}

fn open_all(screen: &mut Screen, app: &mut ResalinatedApp) {
    for title in dropdowns(screen) {
        let header = screen.text(&title).unwrap();
        screen.click(header, app, &run);
        screen.settle(app, &run);
    }
}

/// The lines that start with `label`, from top to bottom: what is drawn right of it.
fn lines(screen: &Screen, label: &str) -> Vec<Vec<String>> {
    let mut starts: Vec<Pos2> = screen
        .texts()
        .iter()
        .filter(|(text, _)| text.trim_end().trim_end_matches(':') == label)
        .map(|(_, pos)| *pos)
        .collect();
    starts.sort_by(|a, b| a.y.total_cmp(&b.y));
    starts
        .into_iter()
        .map(|start| {
            let mut line: Vec<&(String, Pos2)> = screen
                .texts()
                .iter()
                .filter(|(_, pos)| pos.x > start.x && (pos.y - start.y).abs() < 6.0)
                .collect();
            line.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            line.into_iter().map(|(text, _)| text.clone()).collect()
        })
        .collect()
}

/// Whether a drawn line shows the value `item` gave to the field.
fn shows(line: &[String], id: i32, data_type: i32) -> bool {
    match data_type {
        3 => true,
        0 | 2 | 6 => line.iter().any(|text| text.parse() == Ok(1000.0 + id as f32)),
        _ => line.iter().any(|text| text.trim_start_matches("? ") == format!("loot_{id}")),
    }
}

#[test]
fn every_item_type_has_its_own_dropdowns() {
    let expected: [(i32, &[&str]); 9] = [
        (0, &["Stats", "Crafting Loot", "Fields (1)", "Upgrade"]),
        (1, &["Stats", "Crafting Loot", "Magic", "Fields (14)", "Upgrade"]),
        (2, &["Stats", "Crafting Loot", "Fields (5)", "Upgrade"]),
        (3, &["Fields (10)", "Upgrade"]),
        (4, &["Fields (3)"]),
        (5, &[]),
        (6, &["Crafting Loot"]),
        (7, &["Fields (4)"]),
        (8, &["Fields (1)"]),
    ];
    for (type_, titles) in expected {
        let mut app = app(vec![item("thing", type_)]);
        let screen = screen(&mut app);
        assert_eq!(dropdowns(&screen), titles, "type {type_}");
    }
}

#[test]
fn every_row_shows_the_field_its_label_names() {
    for type_ in [0, 1, 2, 4, 6, 7, 8] {
        let mut app = app(vec![item("thing", type_)]);
        let mut screen = screen(&mut app);
        open_all(&mut screen, &mut app);
        for (id, data_type) in layout(type_) {
            let name = get_field_name(type_, id);
            let rows = lines(&screen, name);
            // Magic items have a Cost field besides the Cost of every item, so the value tells the rows apart.
            let shown: Vec<_> = rows.iter().filter(|row| shows(row, id, data_type)).collect();
            assert_eq!(shown.len(), 1, "type {type_}: {name} shows its value once: {rows:?}");
            let marked = shown[0].iter().any(|text| text == "(unused)");
            assert_eq!(marked, unused(type_).contains(&id), "type {type_}: {name} is marked when the game never reads it");
        }
    }
}

#[test]
fn consumables_list_the_materials_of_every_upgrade() {
    let mut app = app(vec![item("potion", 3)]);
    let mut screen = screen(&mut app);
    open_all(&mut screen, &mut app);
    for (offset, label) in (0..).zip(["Material A", "Count A", "Material B", "Count B"]) {
        let rows = lines(&screen, label);
        assert_eq!(rows.len(), 8, "{label}");
        for (level, row) in (0..).zip(&rows) {
            let id = 6 + level * 4 + offset;
            assert!(shows(row, id, if offset % 2 == 0 { 4 } else { 2 }), "{label} of upgrade {level} shows {row:?}");
        }
    }
    for id in [0, 1, 2, 3, 4, 5, 38, 39, 40, 41] {
        assert_eq!(lines(&screen, get_field_name(3, id)).len(), 1, "field {id}");
    }
}

#[test]
fn opening_every_dropdown_changes_nothing() {
    for type_ in 0..=8 {
        let mut app = app(vec![item("thing", type_)]);
        let mut screen = screen(&mut app);
        open_all(&mut screen, &mut app);
        let bytes = |catalog: &Option<LootCatalog>| catalog.as_ref().unwrap().to_bytes().unwrap();
        assert_eq!(bytes(&app.working_catalog), bytes(&app.vanilla_catalog), "type {type_}");
        assert!(app.magic_slot_overrides.is_empty(), "type {type_}");
        assert!(app.item_ext.items.is_empty(), "type {type_}");
    }
}

#[test]
fn typing_in_a_crafting_row_changes_only_that_field() {
    let mut app = app(vec![item("sword", 1)]);
    let mut screen = screen(&mut app);
    open_all(&mut screen, &mut app);
    let box_ = screen.text("loot_6").expect("Crafting Loot 3");
    screen.click(box_, &mut app, &run);
    screen.frame(vec![egui::Event::Text("x".into())], &mut app, &run);
    let vanilla = &app.vanilla_catalog.as_ref().unwrap().loot_defs[0];
    assert_eq!(changed(fields(&app), &vanilla.fields), [6]);

    screen.settle(&mut app, &run);
    let reset = screen.text("Reset").expect("a changed row can be reset");
    screen.click(reset, &mut app, &run);
    let restored = app.working_catalog.as_ref().unwrap().to_bytes().unwrap();
    assert_eq!(restored, app.vanilla_catalog.as_ref().unwrap().to_bytes().unwrap());
}

#[test]
fn removing_a_field_keeps_the_dropdown_open() {
    let mut app = app(vec![item("material", 4)]);
    let mut screen = screen(&mut app);
    open_all(&mut screen, &mut app);
    let remove = screen.text("x").expect("a remove button");
    screen.click(remove, &mut app, &run);
    screen.settle(&mut app, &run);
    assert_eq!(fields(&app).len(), 2);
    assert_eq!(dropdowns(&screen), ["Fields (2)"]);
    assert!(screen.text("x").is_some(), "the rows are still open");
}

#[test]
fn only_a_single_item_can_be_renamed() {
    let mut app = app(vec![item("sword", 1), item("axe", 1)]);
    let mut screen = screen(&mut app);
    assert!(screen.text("Name:").is_some());
    app.selected_item_idxs = [0, 1].into();
    screen.settle(&mut app, &run);
    assert!(screen.text("2 items selected").is_some());
    assert!(screen.text("Name:").is_none(), "two items with the same name do not survive loading the preset");
}

#[test]
fn selected_items_of_different_types_have_no_shared_fields() {
    let mut app = app(vec![item("armor", 0), item("sword", 1)]);
    app.selected_item_idxs = [0, 1].into();
    let screen = screen(&mut app);
    assert!(screen.text("2 items selected").is_some());
    assert!(screen.text("Cost:").is_some(), "what every item has can still be edited");
    assert!(screen.text("Shared Fields").is_none());
}

#[test]
fn a_shared_field_changes_every_selected_item_and_can_be_saved() {
    let mut app = app(vec![item("sword", 1), item("axe", 1), item("spear", 1)]);
    app.selected_item_idxs = [0, 1].into();
    let mut screen = screen(&mut app);
    let row = screen.text("loot_2").expect("Crafting Loot 1");
    screen.click(row, &mut app, &run);
    screen.frame(vec![egui::Event::Text("x".into())], &mut app, &run);

    let bytes = app.working_catalog.as_ref().unwrap().to_bytes().unwrap();
    let saved = LootCatalog::load_from_bytes(&bytes).unwrap();
    let vanilla = app.vanilla_catalog.as_ref().unwrap();
    let edits = |index: usize| changed(&saved.loot_defs[index].fields, &vanilla.loot_defs[index].fields);
    assert_eq!([edits(0), edits(1), edits(2)], [vec![2], vec![2], vec![]], "only the selected items change");
    let differences = changed(&saved.loot_defs[0].fields, &saved.loot_defs[1].fields);
    assert!(differences.is_empty(), "both have the same new value");
}

#[test]
fn several_selected_weapons_share_every_field() {
    let mut app = app(vec![item("sword", 1), item("axe", 1)]);
    app.selected_item_idxs = [0, 1].into();
    let screen = screen(&mut app);
    for (id, _) in layout(1) {
        let name = get_field_name(1, id);
        let rows = lines(&screen, name);
        assert_eq!(rows.len(), 1, "{name}");
        assert_eq!(rows[0].iter().any(|text| text == "(unused)"), unused(1).contains(&id), "{name}");
    }
}

#[test]
fn general_rows_are_left_of_the_list_and_dropdowns_right_of_it() {
    let mut app = app(vec![item("sword", 1)]);
    let screen = screen(&mut app);
    let x = |text: &str| screen.text(text).unwrap_or_else(|| panic!("{text} is not drawn")).x;
    let list = x("Search:");
    for text in ["Name:", "Type:", "Cost:", "Icon:", "Clone"] {
        assert!(x(text) < list, "{text}");
    }
    for text in ["Craft / Equipment menu", "Stats", "Magic", "Fields (14)", "Upgrade"] {
        assert!(x(text) > list, "{text}");
    }
}

#[test]
fn flags_show_ten_rows_in_a_full_sidebar() {
    let mut app = app(vec![item("sword", 0)]);
    let mut screen = screen(&mut app);
    open_all(&mut screen, &mut app);
    let header = screen.texts().iter().find(|(text, _)| text.starts_with("Flags (")).unwrap().1;
    screen.click(header, &mut app, &run);
    for _ in 0..10 {
        screen.settle(&mut app, &run);
    }
    screen.size.y = 500.0;
    let shown = screen.most_visible(egui::pos2(header.x, 20.0), &mut app, &run, |text| text.starts_with('['));
    assert!((10..=12).contains(&shown), "{shown} rows");
}
