//! The SaS2 Mage Spawns tab: slots only store what differs from the game.
mod support;
use eframe::egui;
use sas_parser::missions::{FLAG_HIDDEN, Mission, MissionCatalog, MissionTarget};
use sas_parser::monster_catalog::{MonsterCatalog, MonsterDef};
use sas_parser::sidecars::MageSlot;
use sas_resalinated::app::ResalinatedApp;
use sas_resalinated::tabs::mage_spawns;
use support::Screen;

fn mage(name: &str) -> MonsterDef {
    MonsterDef {
        name: name.into(),
        titles: vec![name.to_uppercase(); 20],
        descriptions: vec![String::new(); 20],
        type_: 1,
        sub_type: 0,
        cost: 0.0,
        img: 0,
        alt_img: 0,
        texture: String::new(),
        def: String::new(),
        box_width: 0,
        box_height: 0,
        box_sub_height: 0,
        shadow_width: 0,
        shadow_height: 0,
        fields: Vec::new(),
        flags: vec![0],
    }
}

fn catalog(names: &[&str]) -> MonsterCatalog {
    MonsterCatalog { monsters: names.iter().map(|name| mage(name)).collect(), by_name: Default::default() }
}

fn target(monster: &str) -> MissionTarget {
    MissionTarget { monster: monster.into(), flags: vec![FLAG_HIDDEN], ..Default::default() }
}

fn app() -> ResalinatedApp {
    let mut app = ResalinatedApp::default();
    app.vanilla_monster_catalog = Some(catalog(&["pyro", "cryo"]));
    app.working_monster_catalog = Some(catalog(&["pyro", "cryo", "mine"]));
    let village = Mission { name: "w_village".into(), area: 1, targets: vec![target("pyro"), target("cryo"), target("pyro")], ..Default::default() };
    app.missions_sas2 = MissionCatalog { missions: vec![village] };
    app
}

fn run(ui: &mut egui::Ui, app: &mut ResalinatedApp) {
    mage_spawns::show(app, ui);
}

fn pick(screen: &mut Screen, app: &mut ResalinatedApp, closed: &str, option: &str) {
    let combo = screen.text(closed).unwrap_or_else(|| panic!("no {closed}"));
    screen.click(combo, app, &run);
    let entry = screen.text(option).unwrap_or_else(|| panic!("no {option}"));
    screen.click(entry, app, &run);
}

#[test]
fn opening_the_tab_stores_nothing() {
    let (mut screen, mut app) = (Screen::new(), app());
    screen.settle(&mut app, &run);
    assert!(app.mage_spawns.missions.is_empty() && app.mage_spawns.minions_from.is_empty());
}

#[test]
fn a_custom_mage_takes_every_slot_of_a_vanilla_one() {
    let (mut screen, mut app) = (Screen::new(), app());
    screen.size = egui::vec2(1800.0, 900.0);
    screen.settle(&mut app, &run);
    pick(&mut screen, &mut app, "Pick a replacement", "MINE (mine)");
    pick(&mut screen, &mut app, "Pick a mage", "PYRO");
    let swap = screen.text("Swap").unwrap();
    screen.click(swap, &mut app, &run);
    let targets = &app.mage_spawns.missions["w_village"].targets;
    assert_eq!(targets.keys().copied().collect::<Vec<_>>(), [0, 2]);
    assert!(targets.values().all(|slot| *slot == MageSlot { mage: Some("mine".into()), ..Default::default() }));
}

#[test]
fn unknown_mages_are_reported_and_defaults_are_dropped() {
    let (mut screen, mut app) = (Screen::new(), app());
    screen.size = egui::vec2(1800.0, 900.0);
    let targets = &mut app.mage_spawns.missions.entry("w_village".into()).or_default().targets;
    targets.insert(0, MageSlot { mage: Some("gone".into()), ..Default::default() });
    targets.insert(1, MageSlot::default());
    screen.settle(&mut app, &run);
    assert!(screen.text("missing").is_some());
    assert_eq!(app.mage_spawns.missions["w_village"].targets.keys().copied().collect::<Vec<_>>(), [0]);
    let reset = screen.text("Reset mission").unwrap();
    screen.click(reset, &mut app, &run);
    assert!(app.mage_spawns.missions.is_empty());
}

#[test]
fn the_gauntlet_page_stores_only_changes_and_takes_bulk_swaps() {
    let (mut screen, mut app) = (Screen::new(), app());
    screen.size = egui::vec2(1900.0, 1400.0);
    app.vanilla_monster_catalog = Some(catalog(&["pyromancer", "cryomancer"]));
    app.working_monster_catalog = Some(catalog(&["pyromancer", "cryomancer", "mine"]));
    screen.settle(&mut app, &run);
    let page = screen.text("Gauntlet").unwrap();
    screen.click(page, &mut app, &run);
    screen.settle(&mut app, &run);
    assert!(app.mage_spawns.gauntlet.is_empty(), "opening the page stores nothing");
    pick(&mut screen, &mut app, "Add a mage", "MINE (mine)");
    assert_eq!(app.mage_spawns.gauntlet.extra, ["mine"]);
    pick(&mut screen, &mut app, "Pick a replacement", "CRYOMANCER");
    pick(&mut screen, &mut app, "Pick a mage", "MINE (mine)");
    let swap = screen.text("Swap").unwrap();
    screen.click(swap, &mut app, &run);
    assert!(app.mage_spawns.gauntlet.pool.is_empty(), "a custom mage is not part of the vanilla pool");
    let reset = screen.text("Reset gauntlet").unwrap();
    screen.click(reset, &mut app, &run);
    assert!(app.mage_spawns.gauntlet.is_empty());
}
