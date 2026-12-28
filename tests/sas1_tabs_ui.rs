//! Drives the SaS1 mode of the game editor through real egui frames, with simulated clicks.
mod support;
use eframe::egui;
use sas_resalinated::atlas::{AtlasLayout, ItemAtlas};
use sas_resalinated::config::ResalinatedConfig;
use sas_resalinated::sas1_resalinated::Sas1State;
use sas_resalinated::tabs::Tab;
use sas_parser::char_def::{Animation, Frame, KeyFrame, Part};
use sas_parser::sas1::char_def::Sas1CharDef;
use std::collections::HashSet;
use support::*;

struct World {
    state: Sas1State,
    config: ResalinatedConfig,
    tab: Tab,
    item_ext: sas_parser::sidecars::ItemExtFile,
}

fn run(ui: &mut egui::Ui, world: &mut World) {
    let ctx = ui.ctx().clone();
    match world.tab {
        Tab::Items => world
            .state
            .show_items(ui, &world.config, &mut world.item_ext),
        Tab::Monsters => world.state.show_monsters(ui, &world.config),
        Tab::Textures => world.state.show_textures(ui, &ctx, ""),
        Tab::Animations => world.state.show_animations(ui, &ctx),
        Tab::Images => sas_resalinated::tabs::images::show_sas1(&mut world.state, ui),
        Tab::Shop => sas_resalinated::tabs::shop::sas1::show(&mut world.state, ui, &world.config),
        _ => {}
    }
}

fn world(screen: &Screen) -> World {
    let mut state = Sas1State::default();
    state.loot = Some(loot());
    state.monsters = Some(monsters());
    state.sheets = Some(sheets());
    state.item_atlas = Some(ItemAtlas {
        texture: screen.texture("atlas", 2048, 512),
        width: 2048,
        height: 512,
        layout: AtlasLayout::Sas1,
        cell_nonempty: vec![true; 64],
    });
    state.char_defs = vec!["hero".into(), "drowned_def".into(), "rat_def".into()];
    World {
        state,
        config: ResalinatedConfig::default(),
        tab: Tab::Items,
        item_ext: Default::default(),
    }
}

#[test]
fn every_tab_draws_with_and_without_a_selection() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    for tab in [Tab::Items, Tab::Monsters, Tab::Textures, Tab::Animations, Tab::Images, Tab::Shop] {
        w.tab = tab;
        screen.settle(&mut w, &run);
        w.state.item_selected = Some(1);
        w.state.monster_selected = Some(1);
        w.state.sheet_selected = Some(0);
        w.state.cell_selected = Some(1);
        w.state.char_def_selected = Some(0);
        screen.settle(&mut w, &run);
        // Stale selections after a catalog edit must not panic.
        w.state.item_selected = Some(99);
        w.state.monster_selected = Some(99);
        w.state.sheet_selected = Some(99);
        w.state.cell_selected = Some(99);
        screen.settle(&mut w, &run);
        w.state.item_selected = None;
        w.state.monster_selected = None;
        w.state.sheet_selected = None;
        w.state.cell_selected = None;
    }
}

#[test]
fn every_tab_draws_before_the_game_folder_is_loaded() {
    let mut screen = Screen::new();
    let mut w = World {
        state: Sas1State::default(),
        config: ResalinatedConfig::default(),
        tab: Tab::Items,
        item_ext: Default::default(),
    };
    for tab in [Tab::Items, Tab::Monsters, Tab::Textures, Tab::Animations, Tab::Images, Tab::Shop] {
        w.tab = tab;
        screen.settle(&mut w, &run);
    }
}

#[test]
fn shop_tab_draws_merchant_and_all_shops_views() {
    use sas_parser::sas1::dialog::{DialogCatalog, DialogNode, NpcDialog};

    let mut screen = Screen::new();
    let mut w = world(&screen);
    let catalog = DialogCatalog {
        npcs: vec![NpcDialog {
            name: "merchant_iron".into(),
            nodes: vec![
                DialogNode {
                    name: "store".into(),
                    store_script: vec!["sword_a".into(), "2:shield_a".into()],
                    ..Default::default()
                },
                DialogNode {
                    name: "sell".into(),
                    store_script: vec!["sell".into()],
                    ..Default::default()
                },
                DialogNode {
                    name: "transmute".into(),
                    store_script: vec!["transmute".into(), "returnlevel menu".into()],
                    ..Default::default()
                },
                DialogNode {
                    name: "upgrade".into(),
                    store_script: vec!["upgrade".into(), "returnlevel menu".into()],
                    ..Default::default()
                },
            ],
        }],
    };
    w.state.dialog = Some(catalog.clone());
    w.state.vanilla_dialog = Some(catalog);
    w.tab = Tab::Shop;
    w.state.shop_npc_selected = Some(0);
    w.state.shop_node_selected = Some(0);
    w.state.shop_entry_selected = Some(0);
    screen.settle(&mut w, &run);

    w.state.shop_node_selected = Some(1);
    w.state.shop_entry_selected = None;
    screen.settle(&mut w, &run);

    // Transmute and upgrade nodes open menus, so they link to the matching global editors.
    w.state.shop_node_selected = Some(2);
    screen.settle(&mut w, &run);
    assert!(
        screen.sweep(&mut w, &run, 260..480, 100..200, (10, 10), |w| {
            w.state.shop_all_shops
                && w.state.shop_all_view
                    == sas_resalinated::sas1_resalinated::ShopAllView::Transmutes
        }),
        "transmute menu should link to All Transmutes"
    );

    w.state.shop_all_shops = false;
    w.state.shop_npc_selected = Some(0);
    w.state.shop_node_selected = Some(3);
    screen.settle(&mut w, &run);
    assert!(
        screen.sweep(&mut w, &run, 260..480, 100..200, (10, 10), |w| {
            w.state.shop_all_shops
                && w.state.shop_all_view
                    == sas_resalinated::sas1_resalinated::ShopAllView::Upgrades
        }),
        "upgrade menu should link to All Upgrades"
    );

    w.state.loot.as_mut().unwrap().categories[0].items[0].upgrade_path =
        vec![sas_parser::sas1::UpgradePath {
            req_loot: "sword_c".into(),
            out_loot: "dagger_b".into(),
            cost: 500,
            req_count: 2,
        }];
    w.state.shop_all_shops = true;
    w.state.shop_all_view = sas_resalinated::sas1_resalinated::ShopAllView::Shops;
    screen.settle(&mut w, &run);

    w.state.shop_all_view = sas_resalinated::sas1_resalinated::ShopAllView::Transmutes;
    w.state.shop_all_selected = Some("sword_a".into());
    screen.settle(&mut w, &run);

    // The material picker reuses the add-item window and must render without a shop target.
    w.state.shop_transmute_picker = Some(sas_resalinated::sas1_resalinated::TransmutePick {
        slot: sas_resalinated::sas1_resalinated::TransmutePicker::Material,
        item: "sword_a".into(),
    });
    screen.settle(&mut w, &run);
    w.state.shop_transmute_picker = None;

    // Upgrade materials are category 7 items. The picker lists only material items, not raw type/flags rows.
    let material = |name: &str, title: &str, loot_type: i32, flags: i32| {
        let mut def = loot_def(name, title, 7, loot_type, 0);
        def.flags = flags;
        def
    };
    w.state.loot.as_mut().unwrap().categories[7].items = vec![
        material("white_spark", "Lock of Hair", 2, 0),
        material("white_flame", "A Soldier's Poem", 2, 1),
        material("white_blaze", "A Lord's Orders", 2, 2),
        material("white_nova", "A King's Orders", 2, 3),
        material("red_spark", "Charred Doll", 0, 0),
        material("red_flame", "Charred Locket", 0, 1),
        material("red_blaze", "Charred Reliquary", 0, 2),
        material("red_nova", "Charred Tome", 0, 3),
    ];
    w.state.shop_all_view = sas_resalinated::sas1_resalinated::ShopAllView::Upgrades;
    w.state.shop_all_selected = Some("sword_a".into());
    screen.settle(&mut w, &run);

    w.state.shop_upgrade_material_pick =
        Some(sas_resalinated::sas1_resalinated::UpgradeMaterialPick {
            item: "sword_a".into(),
            level: 0,
            material_type: 2,
        });
    screen.settle(&mut w, &run);
    w.state.shop_upgrade_material_pick = None;

    w.state.shop_new_upgrade_material =
        Some(sas_resalinated::sas1_resalinated::NewUpgradeMaterialState {
            item: "sword_a".into(),
            level: 0,
            material_type: 2,
            name: "custom_upgrade_1".into(),
            title: "Custom Material 1".into(),
            img: 0,
            picking_icon: true,
            error: None,
        });
    w.state.icon_picker.open_game();
    screen.settle(&mut w, &run);
    w.state.icon_picker.open = false;
    w.state.shop_new_upgrade_material = None;
}

#[test]
fn items_without_an_atlas_icon_still_draw_and_click() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Items;
    w.state.loot.as_mut().unwrap().categories[0]
        .items
        .push(loot_def("missing_icon", "Blighted Mechanism", 0, 1, 9999));
    w.state.item_search = "blighted".into();
    screen.settle(&mut w, &run);

    // The out-of-range Image value has no atlas cell, so the tile uses the framed placeholder.
    assert!(w
        .state
        .item_atlas
        .as_ref()
        .unwrap()
        .icon_uv_for_img(9999)
        .is_none());

    let found = screen.sweep(
        &mut w,
        &run,
        340..850,
        110..500,
        (14, 12),
        |world| world.state.item_selected == Some(3),
    );
    assert!(found, "the no-icon placeholder must still be clickable");
}

#[test]
fn clicking_an_item_tile_selects_it_across_categories() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Items;
    screen.settle(&mut w, &run);

    // The first group sits right under the toolbar, where a click would open its dropdown or press New item.
    // A throwaway axe puts a group of its own above the real weapons, so they are all clear of the toolbar.
    w.state.loot.as_mut().unwrap().categories[0]
        .items
        .push(loot_def("axe_z", "Axe", 0, 3, 7));
    screen.settle(&mut w, &run);

    let mut seen = HashSet::new();
    for y in (110..500).step_by(12) {
        for x in (340..850).step_by(14) {
            screen.click(egui::pos2(x as f32, y as f32), &mut w, &run);
            if let Some(selected) = w.state.item_selected {
                seen.insert(selected);
            }
        }
    }
    assert_eq!(w.state.loot.as_ref().unwrap().categories[0].items.len(), 4, "the sweep must not have hit New item");
    assert!(seen.is_superset(&HashSet::from([0, 1, 2])), "every real weapon must be clickable, got {seen:?}");
    assert_eq!(w.state.item_selected_many.len(), 1, "a plain click is a single selection");

    // Armor lives in another category, so the weapon selection must not carry over to it.
    // The grid lists every category, so the armor item is selectable without a category filter.
    w.state.item_search = "helm".into();
    w.state.item_selected = None;
    w.state.item_selected_many.clear();
    screen.settle(&mut w, &run);
    let found = screen.sweep(
        &mut w,
        &run,
        340..850,
        40..400,
        (14, 12),
        |world| world.state.item_selected == Some(4),
    );
    assert!(found, "the armor item must be selectable from the same grid");
}

#[test]
fn icon_picker_modal_blocks_grid_clicks() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Items;
    screen.settle(&mut w, &run);

    // Find a point that selects an item while the picker is closed.
    let mut hit = None;
    'search: for y in (110..260).step_by(10) {
        for x in (340..630).step_by(10) {
            screen.click(egui::pos2(x as f32, y as f32), &mut w, &run);
            if w.state.item_selected.is_some() {
                hit = Some(egui::pos2(x as f32, y as f32));
                break 'search;
            }
        }
    }
    let hit = hit.expect("an item tile must be clickable");

    w.state.item_selected = None;
    w.state.item_selected_many.clear();
    w.state.icon_picker.open_game();
    screen.settle(&mut w, &run);
    screen.click(hit, &mut w, &run);

    assert_eq!(
        w.state.item_selected, None,
        "the icon picker modal must block clicks on the grid behind it"
    );
    assert!(
        w.state.icon_picker.open,
        "a backdrop click must not close the picker"
    );
}

#[test]
fn clicking_a_monster_tile_selects_it() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Monsters;
    screen.settle(&mut w, &run);
    let mut seen = HashSet::new();
    for y in (150..600).step_by(12) {
        for x in (340..850).step_by(14) {
            screen.click(egui::pos2(x as f32, y as f32), &mut w, &run);
            if let Some(selected) = w.state.monster_selected {
                seen.insert(selected);
            }
        }
    }
    assert_eq!(seen, HashSet::from([0, 1, 2]));
    // No game folder, so the sprites cannot be built. That is remembered instead of retried every frame.
    assert!(!w.state.monster_texture_failed.is_empty());
}

#[test]
fn the_monster_search_filters_the_tiles() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Monsters;
    w.state.monster_search = "chest".into();
    screen.settle(&mut w, &run);
    let mut seen = HashSet::new();
    for y in (150..600).step_by(12) {
        for x in (340..850).step_by(14) {
            screen.click(egui::pos2(x as f32, y as f32), &mut w, &run);
            if let Some(selected) = w.state.monster_selected {
                seen.insert(selected);
            }
        }
    }
    assert_eq!(seen, HashSet::from([1]));
}

#[test]
fn clicking_the_sheet_selects_the_smallest_cell_under_the_pointer() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Textures;
    w.state.sheet_selected = Some(0);
    w.state.sheet_textures.insert("sheet_one".into(), screen.texture("sheet_one", 256, 256));
    screen.settle(&mut w, &run);
    let mut seen = HashSet::new();
    // Start below the zoom toolbar and right of the sheet list, so the sweep cannot hit
    // the zoom slider, the Fit button, the sheet buttons, or the sheet name rows.
    for y in (60..800).step_by(6) {
        for x in (260..900).step_by(6) {
            screen.click(egui::pos2(x as f32, y as f32), &mut w, &run);
            if let Some(cell) = w.state.cell_selected {
                seen.insert(cell);
            }
        }
    }
    // Cell 1 sits inside cell 0 and must stay reachable, cell 2 is empty and can never be picked.
    assert_eq!(seen, HashSet::from([0, 1, 3]));
}

#[test]
fn dragging_a_cell_moves_its_origin_and_ctrl_z_undoes_the_whole_drag() {
    use egui::{Event, Modifiers, PointerButton, pos2};

    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Textures;
    w.state.sheet_selected = Some(0);
    w.state.sheet_textures.insert("sheet_one".into(), screen.texture("sheet_one", 256, 256));
    screen.settle(&mut w, &run);
    let geometry = |w: &World| {
        let cell = w.state.sheets.as_ref().unwrap().sheets[0].cells[3].clone().unwrap();
        (cell.x, cell.y, cell.width, cell.height, cell.origin_x, cell.origin_y)
    };
    let found = screen.sweep(&mut w, &run, 260..900, 60..800, (12, 12), |w| {
        w.state.cell_selected == Some(3)
    });
    assert!(found);
    let start = (|| {
        for y in (60..800).step_by(12) {
            for x in (260..900).step_by(12) {
                let pos = pos2(x as f32, y as f32);
                w.state.cell_selected = None;
                screen.click(pos, &mut w, &run);
                if w.state.cell_selected == Some(3) {
                    // Step away from the edge, which would resize instead.
                    return pos + egui::vec2(16.0, 16.0);
                }
            }
        }
        panic!("cell 3 is not on screen");
    })();
    let before = geometry(&w);

    // A press and release can share one frame when frames are slow.
    w.state.cell_selected = None;
    let quick = |pressed| Event::PointerButton {
        pos: start,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    screen.frame(vec![Event::PointerMoved(start)], &mut w, &run);
    screen.frame(vec![quick(true), quick(false)], &mut w, &run);
    assert_eq!(w.state.cell_selected, Some(3));
    screen.settle(&mut w, &run);

    for (button, resize) in [(PointerButton::Primary, false), (PointerButton::Secondary, true)] {
        let event = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
        screen.frame(vec![Event::PointerMoved(start), event(start, true)], &mut w, &run);
        for step in [20.0, 40.0, 60.0] {
            screen.frame(vec![Event::PointerMoved(start + egui::vec2(step, 0.0))], &mut w, &run);
        }
        screen.frame(vec![event(start + egui::vec2(60.0, 0.0), false)], &mut w, &run);
        screen.settle(&mut w, &run);
        let after = geometry(&w);
        if resize {
            assert!(after.2 > before.2);
            assert_eq!((after.0, after.3, after.4), (before.0, before.3, before.4));
        } else {
            assert!(after.0 > before.0);
            assert_eq!(after.4 - before.4, (after.0 - before.0) as f32);
            assert_eq!((after.1, after.2, after.3), (before.1, before.2, before.3));
        }
        assert!(w.state.sheets_dirty);

        let key = |pressed| Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        screen.frame(vec![key(true)], &mut w, &run);
        screen.frame(vec![key(false)], &mut w, &run);
        assert_eq!(geometry(&w), before);
    }
}

#[test]
fn the_character_search_narrows_the_list() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Animations;
    w.state.char_def_search = "rat".into();
    screen.settle(&mut w, &run);
}

#[test]
fn pick_icon_button_opens_the_shared_picker() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Items;
    w.state.item_selected = Some(0);
    screen.settle(&mut w, &run);

    let button = screen.text("Pick icon").expect("the Pick icon button is drawn");
    screen.click(button, &mut w, &run);
    assert!(w.state.icon_picker.open, "the Pick icon button must open the shared picker");
}

#[test]
fn a_custom_icon_draws_from_the_custom_atlas_and_appears_in_the_picker() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Items;
    w.state.image_editor.loaded = true;
    w.state.image_editor.capacity = 64;
    w.state
        .image_editor
        .icons
        .push((0, screen.texture("custom_icon_0", 128, 128)));
    if let Some(loot) = w.state.loot.as_mut() {
        loot.categories[0].items[0].img = 64;
    }
    w.state.item_selected = Some(0);
    screen.settle(&mut w, &run);

    w.state.icon_picker.open_custom();
    screen.settle(&mut w, &run);
}

#[test]
fn animations_tab_draws_a_loaded_character_def() {
    let mut screen = Screen::new();
    let mut w = world(&screen);
    w.tab = Tab::Animations;
    w.state.char_defs = vec!["hero".into()];
    w.state.char_def_selected = Some(0);
    w.state.char_def = Some(Sas1CharDef {
        name: "hero".into(),
        path: "hero".into(),
        tex_name: "hero".into(),
        spec_tex: 0,
        animations: vec![Some(Animation {
            name: "idle".into(),
            key_frames: vec![KeyFrame {
                frame_ref: 0,
                duration: 4,
                lerp: false,
                scripts: vec![],
            }],
        })],
        frames: vec![Some(Frame {
            parts: vec![Part::default()],
        })],
    });
    w.state.animation_selected = Some(0);
    w.state.keyframe_selected = Some(0);
    screen.settle(&mut w, &run);

    w.state.anim_selected_part = Some(0);
    screen.settle(&mut w, &run);

    w.state.anim_playing = true;
    screen.settle(&mut w, &run);
}

#[test]
fn extended_fields_show_only_what_works() {
    let mut screen = Screen::new();
    screen.size = egui::vec2(1600.0, 3000.0);
    let mut w = world(&screen);
    w.state.item_selected = Some(1);
    screen.settle(&mut w, &run);
    let header = screen.text("Extended Item Fields (item_ext.json)").unwrap();
    screen.click(header, &mut w, &run);
    screen.settle(&mut w, &run);
    assert!(screen.text("weaponShieldLink").is_some());
    assert!(screen.text("weaponSpellDamage").is_some());
    assert!(screen.text("swooshColors").is_none());
    assert!(
        screen
            .text("From an older import and without effect: swooshColors")
            .is_none()
    );
    assert!(
        w.item_ext.items.values().all(|ext| ext.fields.is_empty()),
        "drawing stores nothing"
    );
}

#[test]
fn typing_a_new_name_keeps_the_text_box_focused() {
    for tab in [Tab::Items, Tab::Monsters] {
        let mut screen = Screen::new();
        let mut w = world(&screen);
        w.tab = tab;
        w.state.item_selected = Some(0);
        w.state.monster_selected = Some(0);
        w.state.vanilla_loot_index.insert("sword_a".into(), (0, 0));
        w.state.vanilla_monster_index.insert("drowned".into(), 0);
        screen.settle(&mut w, &run);
        let name = screen.text(if tab == Tab::Items { "sword_a" } else { "drowned" }).unwrap();
        screen.click(name, &mut w, &run);
        for letter in ["x", "y", "z"] {
            screen.frame(vec![egui::Event::Text(letter.into())], &mut w, &run);
        }
        let name = match tab {
            Tab::Items => &w.state.loot.as_ref().unwrap().categories[0].items[0].name,
            _ => &w.state.monsters.as_ref().unwrap().monsters[0].name,
        };
        assert!(name.contains("xyz"), "{name}");
    }
}
