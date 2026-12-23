use super::*;
use sas_parser::sas1::catalog::{LootCategory, LootDef, MonsterDef};
use sas_parser::sidecars::ItemExtFile;
use std::fs;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sas-mod-import-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (path, text) in files {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A game with the Branding Iron, whose attack is higher than in the edition Desalinated follows.
fn game() -> GameData {
    let mut values = vec![0.0; 25];
    values[..10].copy_from_slice(&[42.0, 0.0, 0.16, 0.0, 0.0, 4.0, 1.0, 0.0, 0.0, 3.7]);
    let mut categories = vec![LootCategory::default(); 8];
    categories[0].items.push(LootDef {
        name: "sword_flame".into(),
        title: vec!["Branding Iron".into(); 13],
        desc: vec!["Own text".into(); 13],
        loot_type: 20,
        flags: 1,
        special: 3,
        values,
        upgrade_path: vec![Default::default(); 2],
        ..Default::default()
    });
    GameData {
        loot: Some(LootCatalog { categories }),
        ..Default::default()
    }
}

const FLAME: &str = r#"[{ name = "sword_flame", weaponType = "LONGSWORD", weight = 8.0,
    weaponDamage = { bluntMinMax = "BLUNT", slashMinMax = "5.25,5.25", fireMinMax = "10.5,10.5" },
    StatScalingPhysical = { strength = 0.0, dexterity = 0.2, wisdom = 0.0, magic = 0.0 },
    StatScalingElemental = { strength = 0.0, dexterity = 0.0, wisdom = 0.0, magic = 4.625 },
    lootAffixes = [{ eid = "NONE", value = "0", duration = "0", property = "0" }] }]"#;

fn weapon<'a>(imported: &'a ImportedPreset, name: &str) -> &'a LootDef {
    imported.loot.as_ref().unwrap().find(name).unwrap()
}

#[test]
fn an_untouched_item_stays_the_games_own() {
    let same = FLAME.replace("BLUNT", "5.25,5.25");
    let mod_folder = Folder::new("same", &[("gamedata/3.0/loot/weapons.sjson", &same)]);
    assert!(
        import_mod(&mod_folder.0, &game()).is_err(),
        "a mod without changes has nothing to import"
    );
    let new = same.replace(
        "}] }]",
        "}] }, { name = \"sword_new\", weaponType = \"LONGSWORD\" }]",
    );
    let mod_folder = Folder::new("same-and-new", &[("gamedata/3.0/loot/weapons.sjson", &new)]);
    let game = game();
    let imported = import_mod(&mod_folder.0, &game).unwrap();
    assert_eq!(
        weapon(&imported, "sword_flame"),
        &game.loot.unwrap().categories[0].items[0]
    );
    assert_eq!(weapon(&imported, "sword_new").loot_type, 20);
    assert!(!imported.files.contains_key(crate::sidecars::ITEM_EXT_FILE));
}

#[test]
fn a_change_moves_the_games_number_by_the_same_share() {
    let mod_folder = Folder::new(
        "change",
        &[(
            "gamedata/3.0/loot/weapons.sjson",
            &FLAME.replace("BLUNT", "26.25,26.25").replace("8.0", "9.5"),
        )],
    );
    let imported = import_mod(&mod_folder.0, &game()).unwrap();
    let sword = weapon(&imported, "sword_flame");
    // 21 became 42 in the mod and the game has 42.
    assert_eq!(sword.values[0], 84.0);
    assert_eq!(sword.values[7], 0.25);
    assert_eq!((sword.weight, sword.flags, sword.values[9]), (9.5, 1, 3.7));
    assert_eq!(sword.desc[0], "Own text");
}

#[test]
fn a_weapon_pack_adds_native_items_and_stock() {
    let mod_folder = Folder::new(
        "pack",
        &[
            (
                "Big Sword/weapons.txt",
                r#"{ title = ["Big"], descript = ["Text"], name = "sword_big", weaponType = "GREATSWORD",
            upgradeFactor = 1.06, upgradeType = "charred", inventoryImage = 389, texture = "sword_big", weight = 22.0, goldCost = 10.0,
            charmMove = "NO_MOVE", weaponShieldLink = "WeaponBlockHeavy_Base", weaponSpellDamage = 40.0,
            weaponDamage = { bluntMinMax = "0,0", slashMinMax = "22.5,22.5", lightningMinMax = "7.5,7.5", staggerMinMax = "10,10" },
            StatScalingPhysical = { strength = 1.25, dexterity = 0.0, wisdom = 0.0, magic = 0.0 },
            StatScalingElemental = { strength = 0.0, dexterity = 0.0, wisdom = 0.0, magic = 2.5 },
            requirements = { primaryClassRank = 5, secondaryClassRank = 0, requiredSkill = "sword_class_5_301", twohandRequiredSkill = "sword_class_5_301" },
            lootAffixes = [{ eid = "ADD_MELEE_ATK_REACH", value = "60", duration = "0", property = "0" }] }"#,
            ),
            ("Big Sword/dialog.txt", "          \"sword_big\","),
            ("Big Sword/readme.txt", "hello"),
        ],
    );
    let mut game = game();
    game.dialog = Some(DialogCatalog {
        npcs: vec![sas_parser::sas1::NpcDialog {
            name: "nomad".into(),
            nodes: vec![sas_parser::sas1::DialogNode {
                name: "shop".into(),
                ..Default::default()
            }],
        }],
    });
    let imported = import_mod(&mod_folder.0, &game).unwrap();
    let sword = weapon(&imported, "sword_big");
    assert_eq!(
        (sword.loot_type, sword.upgrade, sword.flags, sword.special),
        (6, 2, 2, 12)
    );
    assert_eq!((sword.values[0], sword.values[7]), (30.0, 0.25));
    assert_eq!(
        (sword.values[1], sword.values[5], sword.values[9]),
        (1.0, 5.0, 2.0)
    );
    assert_eq!(sword.title, vec!["Big"; 13]);
    let ext: ItemExtFile =
        serde_json::from_slice(&imported.files[crate::sidecars::ITEM_EXT_FILE]).unwrap();
    let ext = &ext.items["sword_big"];
    assert_eq!(ext.fields["requirements"]["requiredSkill"], "twohand");
    assert_eq!(ext.fields["weaponSpellDamage"], 32.0);
    let eids: Vec<_> = ext.affixes.iter().map(|affix| affix.eid.as_str()).collect();
    assert_eq!(eids, ["ADD_MELEE_ATK_REACH", "ADD_STAGGER_ATK"]);
    let shop = DialogCatalog::from_bytes(&imported.files["shop_edits.zdx"]).unwrap();
    assert_eq!(shop.npcs[0].nodes[0].store_script, ["sword_big"]);
}

#[test]
fn rules_equal_to_vanilla_are_left_out() {
    let mod_folder = Folder::new(
        "rules",
        &[
            (
                "gamedata/2.1/rules/rules.sjson",
                "RedPotionBase_Val = 5, ChargeAtkDam_Val = 0.25, UniqueRings_On = true",
            ),
            (
                "gamedata/2.1/hits/hitstable.sjson",
                r#"[
            { name = "TRIGGER_SLASH_LIGHT", hitRatio = 1.0, staggerBonus = 10.0, staminaCost = 10.0, staminaCostOneHand = 10.0, staminaFreeze = 1.0 },
            { name = "TRIGGER_SLASH_MED", hitRatio = 1.5, staggerBonus = 10.0, staminaCost = 10.0, staminaCostOneHand = 10.0, staminaFreeze = 1.0 }]"#,
            ),
        ],
    );
    let imported = import_mod(&mod_folder.0, &GameData::default()).unwrap();
    let sheet: Value =
        serde_json::from_slice(&imported.files[crate::sidecars::CHARACTER_SHEET_FILE]).unwrap();
    assert_eq!(
        sheet["groups"],
        serde_json::json!({ "sanctuary": { "RedPotions": 5 } })
    );
    let hits: Value =
        serde_json::from_slice(&imported.files[crate::sidecars::HIT_TABLE_FILE]).unwrap();
    assert_eq!(hits["triggers"].as_object().unwrap().len(), 1);
    assert_eq!(
        hits["triggers"]["TRIGGER_SLASH_MED"]["damage_percent"],
        150.0
    );
}

#[test]
fn game_files_are_merged_into_the_games_data() {
    let mut mod_loot = LootCatalog {
        categories: vec![LootCategory::default(); 8],
    };
    mod_loot.categories[1].items.push(LootDef {
        name: "shield_new".into(),
        title: vec![String::new(); 13],
        desc: vec![String::new(); 13],
        category: 1,
        values: vec![0.0; 13],
        upgrade_path: vec![Default::default(); 2],
        ..Default::default()
    });
    let monsters = MonsterCatalog {
        monsters: vec![MonsterDef {
            name: "zombie".into(),
            title: vec![String::new(); 13],
            desc: vec![String::new(); 13],
            hp: 5.0,
            drops: vec![Default::default(); 6],
            ..Default::default()
        }],
    };
    let mod_folder = Folder::new("raw", &[("Mod/readme.txt", "")]);
    for (path, bytes) in [
        (
            "Mod/loot/data/enhanced/loot.zlx",
            mod_loot.to_bytes().unwrap(),
        ),
        (
            "Mod/monsters/data/classic/monsters.zox",
            monsters.to_bytes().unwrap(),
        ),
    ] {
        let path = mod_folder.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let imported = import_mod(&mod_folder.0, &game()).unwrap();
    assert!(imported.loot.as_ref().unwrap().find("shield_new").is_some());
    assert!(
        imported
            .loot
            .as_ref()
            .unwrap()
            .find("sword_flame")
            .is_some()
    );
    assert_eq!(imported.monsters.unwrap().monsters[0].hp, 5.0);
    assert_eq!(
        imported.summary.warnings.len(),
        1,
        "the classic monsters were used for enhanced"
    );
}

#[test]
fn a_folder_without_a_mod_is_refused() {
    let folder = Folder::new("empty", &[("readme.txt", "hello")]);
    assert!(import_mod(&folder.0, &GameData::default()).is_err());
}

fn real_game(root: &Path) -> GameData {
    let classic = std::env::var("SAS1_CLASSIC").is_ok();
    let variant = crate::sas1_resalinated::variant_name(classic);
    let data = |folder: &str, file: &str| root.join(folder).join("data").join(variant).join(file);
    GameData {
        classic,
        loot: Some(LootCatalog::load(&data("loot", "loot.zlx")).unwrap()),
        monsters: Some(MonsterCatalog::load(&data("monsters", "monsters.zox")).unwrap()),
        dialog: Some(DialogCatalog::load(&data("dialog", "dialog.zdx")).unwrap()),
        sheets: Some(
            TextureSheetCatalog::load(&root.join("texturesheet/data/master.zcm")).unwrap(),
        ),
        skill_tree: Some(SkillTreeCatalog::load(&data("skilltree", "skilltree.zsx")).unwrap()),
        root: Some(root.to_path_buf()),
    }
}

/// Prints the report of real mods. Set `SAS1_GAME` to the game folder and `SAS1_MODS` to mod folders separated by `:`.
#[test]
#[ignore = "needs the game and downloaded mods"]
fn report_real_mods() {
    let root = PathBuf::from(std::env::var("SAS1_GAME").unwrap());
    let game = real_game(&root);
    for folder in std::env::var("SAS1_MODS").unwrap().split(':') {
        println!("===== {folder}");
        match import_mod(Path::new(folder), &game) {
            Ok(imported) => {
                println!("{}", imported.summary.report());
                for (path, bytes) in &imported.files {
                    println!("{path}: {} bytes", bytes.len());
                }
                if let Ok(out) = std::env::var("SAS1_OUT") {
                    let out = Path::new(&out).join(Path::new(folder).file_name().unwrap());
                    for (path, bytes) in &imported.files {
                        fs::create_dir_all(out.join(path).parent().unwrap()).unwrap();
                        fs::write(out.join(path), bytes).unwrap();
                    }
                    if let Some(loot) = &imported.loot {
                        fs::create_dir_all(&out).unwrap();
                        loot.save(&out.join("loot.zlx")).unwrap();
                    }
                }
            }
            Err(error) => println!("{error}"),
        }
    }
}

#[test]
fn imports_legacy_21_charclass_folder() {
    let dir = std::env::temp_dir().join(format!(
        "desalinated-import-21-charclass-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    let root = dir.join("gamedata/2.1");
    fs::create_dir_all(root.join("loot")).unwrap();
    fs::create_dir_all(root.join("charclass")).unwrap();
    fs::write(
        root.join("charclass/charclass.sjson"),
        r#"[{ eid_name = "Knight", helm = "knight_helm", armor = "knight_armor", gloves = "knight_gloves", boots = "knight_boots", loadout = [["sword", "shield_banner", "charm_a"], ["sword", "", ""]], consumable = ["waterpot/5", "", "", "", "", ""], incantation = ["", "", "", "", "", ""], ring = ["ring_spirit", "", "", ""], startingSkill = [0, 50, 99], startingLevel = 4 }]"#,
    )
    .unwrap();

    let imported = import_mod(&dir, &GameData::default()).unwrap();
    let file_bytes = imported
        .files
        .get(crate::charclass::CHARCLASS_FILE)
        .expect("legacy 2.1 charclass.sjson should import");
    let file = CharacterClassesFile::parse(file_bytes).unwrap();
    let knight = &file.classes["knight"];
    assert_eq!(knight.titles[0], "Knight");
    assert_eq!(knight.helm, "knight_helm");
    assert_eq!(knight.armor, "knight_armor");
    assert_eq!(knight.gloves, "knight_gloves");
    assert_eq!(knight.boots, "knight_boots");
    assert_eq!(knight.loadout[0], ["sword", "shield_banner", "charm_a"]);
    assert_eq!(knight.consumables[0], "waterpot/5");
    assert_eq!(knight.rings[0], "ring_spirit");
    assert_eq!(knight.starting_skills, [0, 50]);
    assert_eq!(knight.starting_level, 4);
    assert!(
        imported
            .summary
            .warnings
            .iter()
            .any(|warning| warning.contains("dropped 1 extra slots"))
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Imports mods and applies them to a copy of the game for in-game checks.
/// Set `SAS1_DEPLOY_GAME` to the copy and `SAS1_MODS` to mod folders separated by `:`.
#[test]
#[ignore = "writes to a copy of the game"]
fn deploy_mods_to_a_game_copy() {
    let root = PathBuf::from(std::env::var("SAS1_DEPLOY_GAME").unwrap());
    assert!(
        root.starts_with("/tmp"),
        "only a copy of the game may be written"
    );
    let game = real_game(&root);
    let presets = Folder::new("deploy", &[]);
    let mut app = ResalinatedApp::with_config(
        crate::config::ResalinatedConfig::default(),
        sas_parser::Edition::Sas1,
    );
    app.active_game = Some(sas_parser::Game::Sas1);
    app.preset_manager =
        crate::preset::PresetManager::new_at(sas_parser::Game::Sas1, presets.0.join("presets"));
    app.sas1.classic = game.classic;
    app.sas1.root = game.root;
    app.sas1.vanilla_loot = game.loot;
    app.sas1.vanilla_monsters = game.monsters;
    app.sas1.vanilla_dialog = game.dialog;
    app.sas1.vanilla_sheets = game.sheets;
    for folder in std::env::var("SAS1_MODS").unwrap().split(':') {
        let name = Path::new(folder)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let preset = import_folder_into_preset(&mut app, Path::new(folder), &name).unwrap();
        app.preset_manager.enable_preset(&preset);
    }
    app.apply_enabled_presets();
    assert_eq!(app.error_message, None);
}
