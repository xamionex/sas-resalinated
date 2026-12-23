use crate::app::ResalinatedApp;
use crate::config::ResalinatedConfig;
use crate::preset::{PresetManager, PresetMeta};
use crate::sidecars::{CHARACTER_SHEET_FILE, GLOBALS_FILE, LETTER_SCALING_FILE, LOOT_UPGRADES_FILE};
use crate::weapon_classes::WEAPON_CLASSES_FILE;
use sas_parser::sidecars::{LootUpgradeGroup, LootUpgradeMaterial, WeaponClass};
use sas_parser::{Edition, Game};
use std::path::PathBuf;

struct Fixture {
    app: ResalinatedApp,
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sas2-rules-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.preset_manager = PresetManager::new_at(Game::Sas2, dir.join("presets"));
        app.active_game = Some(Game::Sas2);
        app.game_path = Some(dir.join("game"));
        Self { app, dir }
    }

    fn config_file(&self, path: &str) -> PathBuf {
        self.dir
            .join("game/BepInEx/config/amione.SaS2Resalter")
            .join(path)
    }

    fn preset(&mut self, folder: &str) {
        let meta = PresetMeta {
            name: folder.into(),
            version: "1.0.0".into(),
            author: "test".into(),
            description: String::new(),
            editor_version: None,
            folder_override: false,
        };
        self.app
            .preset_manager
            .save_preset_meta(folder, &meta)
            .unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn letter_scaling_round_trips_applies_and_removes_stale_file() {
    let mut fixture = Fixture::new("letters");
    fixture.preset("P1");
    fixture
        .app
        .letter_scaling
        .entries
        .insert("S_Tier".into(), 5.5);
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.letter_scaling = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.letter_scaling.entries["S_Tier"], 5.5);

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    let written = std::fs::read_to_string(fixture.config_file(LETTER_SCALING_FILE)).unwrap();
    assert!(written.contains("5.5"), "{written}");

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file(LETTER_SCALING_FILE).exists());
}

#[test]
fn upgrade_materials_round_trip_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("upgrades");
    fixture.preset("P1");
    fixture.app.loot_upgrades.groups.insert(
        "blades".into(),
        LootUpgradeGroup {
            materials: vec![LootUpgradeMaterial {
                name: "ore".into(),
                req_count: 7,
                salt_cost: 0,
            }],
            items: vec!["sword".into()],
        },
    );
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.loot_upgrades = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.loot_upgrades.groups["blades"].materials[0].req_count, 7);

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    let written = std::fs::read_to_string(fixture.config_file(LOOT_UPGRADES_FILE)).unwrap();
    assert!(written.contains("blades"), "{written}");

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file(LOOT_UPGRADES_FILE).exists());
}

#[test]
fn weapon_classes_merge_per_field_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("classes");
    fixture.preset("Low");
    fixture.preset("High");
    fixture.app.weapon_classes.weapons.insert(
        "9".into(),
        WeaponClass {
            stamina_cost: Some(3.0),
            poise_damage: Some(4.0),
        },
    );
    fixture.app.save_sas2_rules("Low").unwrap();
    fixture.app.weapon_classes.weapons.insert(
        "9".into(),
        WeaponClass {
            stamina_cost: None,
            poise_damage: Some(20.0),
        },
    );
    fixture.app.save_sas2_rules("High").unwrap();

    // The last enabled entry in merge order wins.
    fixture.app.preset_manager.enable_preset("High");
    fixture.app.preset_manager.enable_preset("Low");
    fixture.app.apply_sas2_rules();
    let merged = &fixture.app.weapon_classes.weapons["9"];
    assert_eq!(merged.stamina_cost, Some(3.0));
    assert_eq!(merged.poise_damage, Some(20.0));
    assert!(fixture.config_file(WEAPON_CLASSES_FILE).exists());

    fixture.app.preset_manager.disable_preset("Low").unwrap();
    fixture.app.preset_manager.disable_preset("High").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file(WEAPON_CLASSES_FILE).exists());
}

#[test]
fn character_sheet_round_trip_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("sheet");
    fixture.preset("P1");
    fixture
        .app
        .character_sheet
        .groups
        .insert("charStats".into(), serde_json::json!({ "health": 200.0 }));
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.character_sheet = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.character_sheet.groups["charStats"]["health"], 200.0);

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    let written = std::fs::read_to_string(fixture.config_file(CHARACTER_SHEET_FILE)).unwrap();
    assert!(written.contains("200"), "{written}");

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file(CHARACTER_SHEET_FILE).exists());
}

#[test]
fn globals_round_trip_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("globals");
    fixture.preset("P1");
    fixture
        .app
        .globals
        .groups
        .insert("poisonRules".into(), serde_json::json!({ "DamageRatio": 2.5 }));
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.globals = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.globals.groups["poisonRules"]["DamageRatio"], 2.5);

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    let written = std::fs::read_to_string(fixture.config_file(GLOBALS_FILE)).unwrap();
    assert!(written.contains("poisonRules"), "{written}");

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file(GLOBALS_FILE).exists());
}

#[test]
fn new_texture_name_deploys_entry_and_png() {
    let mut fixture = Fixture::new("textures");
    fixture.preset("P1");
    let mut list = crate::spell_assets::TextureListFile::default();
    list.textures.insert(
        "my_blade".into(),
        crate::spell_assets::TextureEntry {
            sprite_reference: "sword_katana".into(),
            ..Default::default()
        },
    );
    fixture
        .app
        .preset_manager
        .save_preset_file(
            "P1",
            crate::spell_assets::TEXTURE_LIST_FILE,
            &serde_json::to_vec(&list).unwrap(),
        )
        .unwrap();
    let textures = fixture.dir.join("presets/P1/assets/textures");
    std::fs::create_dir_all(&textures).unwrap();
    std::fs::write(textures.join("my_blade.png"), b"png").unwrap();
    fixture.app.preset_manager.enable_preset("P1");

    fixture.app.merge_assets_to_config();
    let (list, _) = fixture.app.merged_asset_sidecars().unwrap();

    assert_eq!(list.textures["my_blade"].sprite_reference, "sword_katana");
    assert!(fixture.config_file("textures/my_blade.png").exists());
}

#[test]
fn skill_ranks_round_trip_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("ranks");
    fixture.preset("P1");
    fixture
        .app
        .skilltree_sas2
        .ext
        .nodes
        .entry("str_1".into())
        .or_default()
        .max_level = Some(8);
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.skilltree_sas2.ext = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.skilltree_sas2.ext.nodes["str_1"].max_level, Some(8));

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    let written = std::fs::read_to_string(fixture.config_file("skilltree_ext.json")).unwrap();
    assert!(written.contains("str_1"), "{written}");

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file("skilltree_ext.json").exists());
}

#[test]
fn projectile_rules_round_trip_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("projectiles");
    fixture.preset("P1");
    let arrow = crate::projectile_rules_sas2::SAS2
        .builtin("player:arrow")
        .unwrap();
    let mut piercing = arrow.settings();
    piercing.pierce = crate::projectile_rules::Pierce::Pierce;
    fixture
        .app
        .projectile_rules
        .file
        .projectiles
        .insert(arrow.id.into(), piercing.clone());
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.projectile_rules = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.projectile_rules.file.projectiles[arrow.id], piercing);

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    assert!(fixture.config_file("rules/projectiles.json").exists());

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file("rules/projectiles.json").exists());
}

#[test]
fn item_bonuses_round_trip_apply_and_remove_stale_file() {
    let mut fixture = Fixture::new("item-bonuses");
    fixture.preset("P1");
    let ext = serde_json::from_value(serde_json::json!({
        "affixes": [{ "eid": "ADD_MAX_HP", "value": "lvl * 2", "duration": "0", "property": "0" }]
    }))
    .unwrap();
    fixture.app.item_ext.items.insert("ring".into(), ext);
    fixture.app.save_sas2_rules("P1").unwrap();

    fixture.app.item_ext = Default::default();
    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.item_ext.items["ring"].affixes[0].value, "lvl * 2");

    fixture.app.preset_manager.enable_preset("P1");
    fixture.app.apply_sas2_rules();
    let written = std::fs::read_to_string(fixture.config_file("item_ext.json")).unwrap();
    assert!(written.contains("lvl * 2"), "{written}");

    fixture.app.preset_manager.disable_preset("P1").unwrap();
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file("item_ext.json").exists());
}

#[test]
fn mage_spawns_merge_per_slot_and_remove_stale_file() {
    use crate::mage_spawns::MAGE_SPAWNS_FILE;
    use sas_parser::sidecars::{MageSlot, MageSpawnsFile};
    let slot = |mage: &str, tier| MageSlot { mage: Some(mage.into()), tier, ..Default::default() };
    let mut fixture = Fixture::new("mages");
    let mut save = |name: &str, slots: Vec<(usize, MageSlot)>| {
        fixture.preset(name);
        fixture.app.mage_spawns = Default::default();
        let mission = fixture.app.mage_spawns.missions.entry("w_village".into()).or_default();
        mission.targets.extend(slots);
        fixture.app.save_sas2_rules(name).unwrap();
        fixture.app.preset_manager.enable_preset(name);
    };
    save("P1", vec![(0, slot("custom_a", Some(9))), (3, slot("custom_a", None))]);
    save("P2", vec![(0, slot("custom_b", None)), (1, MageSlot { off: true, ..Default::default() })]);
    let order = fixture.app.preset_manager.enabled_presets().to_vec();
    let winner = order.iter().rfind(|name| name.starts_with('P')).unwrap().clone();

    fixture.app.apply_sas2_rules();
    let written = std::fs::read(fixture.config_file(MAGE_SPAWNS_FILE)).unwrap();
    let file: MageSpawnsFile = serde_json::from_slice(&written).unwrap();
    let targets = &file.missions["w_village"].targets;
    assert_eq!(targets.len(), 3);
    assert_eq!(targets[&0], if winner == "P1" { slot("custom_a", Some(9)) } else { slot("custom_b", None) });
    assert!(targets[&1].off);
    assert_eq!(targets[&3], slot("custom_a", None));

    fixture.app.load_sas2_rules("P1");
    assert_eq!(fixture.app.mage_spawns.missions["w_village"].targets.len(), 2);
    for name in ["P1", "P2"] {
        fixture.app.preset_manager.disable_preset(name).unwrap();
    }
    fixture.app.apply_sas2_rules();
    assert!(!fixture.config_file(MAGE_SPAWNS_FILE).exists());
}

#[test]
fn gauntlet_changes_merge_per_mage_and_round() {
    use crate::mage_spawns::{gauntlet_start_count, merge_mage_spawns};
    use sas_parser::sidecars::MageSpawnsFile;
    let parse = |json: &str| serde_json::from_str::<MageSpawnsFile>(json).unwrap();
    let mut base = parse(r#"{"gauntlet":{"pool":{"pyromancer":{"mage":"a"},"cryomancer":{"off":true}},"extra":["a"],"tiers":{"5":{"0":"a","1":"a"}}}}"#);
    let overlay = parse(r#"{"gauntlet":{"pool":{"cryomancer":{"mage":"b"}},"extra":["a","b"],"tiers":{"5":{"1":"b"}}}}"#);
    assert_eq!(gauntlet_start_count(&base), 4);
    merge_mage_spawns(&mut base, &overlay);
    let gauntlet = &base.gauntlet;
    assert_eq!(gauntlet.pool["pyromancer"].mage.as_deref(), Some("a"));
    assert!(!gauntlet.pool["cryomancer"].off);
    assert_eq!(gauntlet.extra, ["a", "b"]);
    assert_eq!((gauntlet.tiers[&5][&0].as_str(), gauntlet.tiers[&5][&1].as_str()), ("a", "b"));
    assert_eq!(serde_json::from_slice::<MageSpawnsFile>(&serde_json::to_vec(&base).unwrap()).unwrap(), base);
}
