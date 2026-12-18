use super::*;
use crate::app::ResalinatedApp;
use crate::config::ResalinatedConfig;
use crate::preset::{PresetManager, PresetMeta};
use sas_parser::sas1::catalog::{LOOT_CATEGORIES, LootCategory, LootDef};
use sas_parser::sas1::map::{MapEntity, MapSequence, SequenceSeg, SequenceState};
use sas_parser::{Edition, Game};
use std::path::PathBuf;

fn loot() -> LootCatalog {
    let mut categories = vec![LootCategory::default(); LOOT_CATEGORIES];
    let mut add = |category: usize, name: &str| {
        categories[category].items.push(LootDef {
            name: name.into(),
            ..Default::default()
        });
    };
    for i in 0..12 {
        add(4, &format!("potion{i}"));
    }
    add(KEY_CATEGORY, "earth_bag");
    add(4, "key_x");
    add(7, "rune_x");
    add(7, "dice_x");
    LootCatalog { categories }
}

fn monster(name: &str) -> MonsterDef {
    MonsterDef {
        name: name.into(),
        monster_type: TYPE_MONSTER,
        hover: matches!(name, "bat" | "imp" | "gasbag" | "lakewitch"),
        ..Default::default()
    }
}

fn monsters() -> MonsterCatalog {
    let mut names = vec![
        "soldier", "rags", "bandit", "raider", "dog", "drowned", "bat", "imp", "sailor",
        "blue_blob", "troll",
    ];
    names.extend(BOSS_POOL.iter().map(|boss| boss.0));
    names.extend(FIXED_BOSSES);
    let mut monsters: Vec<MonsterDef> = names.into_iter().map(monster).collect();
    for npc in ["sack", "oldman"] {
        let mut def = monster(npc);
        def.monster_type = 0;
        monsters.push(def);
    }
    MonsterCatalog { monsters }
}

fn map() -> Sas1Map {
    let mut map = Sas1Map::new_blank(4, 4);
    let mut add = |texture: &str, str_flag: String| {
        let x = map.entities.len() as f32;
        map.entities.push(MapEntity {
            idx: x as i32,
            loc_x: x,
            texture: texture.into(),
            str_flag,
            ..Default::default()
        });
    };
    for i in 0..12 {
        add("sack", format!("flag s{i}\r\nchest potion{i}/{i}"));
    }
    add("sack", "flag k\r\nchest key_x\r\nchest rune_x\r\nchest earth_bag\r\nchest dice_x\r\nchest unknown".into());
    add("soldier", "drop potion0".into());
    for name in ["soldier", "rags", "bandit", "raider", "dog", "drowned", "bat", "imp"] {
        add(name, String::new());
        add(name, "deadin".into());
    }
    add("sailor", String::new());
    add("blue_blob", String::new());
    add("troll", "flag t\r\ndrop potion1".into());
    add("troll", "enabledflag dragon".into());
    add("oldman", "npcstyle 4".into());
    // Referenced by the sequence below.
    add("troll", String::new());
    for (name, _, _) in BOSS_POOL {
        add(name, format!("boss {name}\r\ndrop dice_{name}\r\ndrop key_x"));
    }
    for name in FIXED_BOSSES {
        add(name, format!("boss {name}\r\ndrop dice_{name}"));
    }
    let sequenced = map.entities.iter().rposition(|e| e.texture == "troll").unwrap();
    let mut state = SequenceState {
        layers: vec![None; ENTITY_LAYER + 1],
        ..Default::default()
    };
    state.layers[ENTITY_LAYER] = Some(vec![SequenceSeg {
        id: sequenced as i32,
        ..Default::default()
    }]);
    map.sequences.push(MapSequence {
        name: "gate".into(),
        states: vec![state],
        script: Vec::new(),
    });
    map
}

fn settings(seed: u32) -> RandomizerSettings {
    RandomizerSettings {
        seed,
        items: true,
        enemies: true,
        bosses: true,
        ..Default::default()
    }
}

fn randomized(settings: &RandomizerSettings) -> Sas1Map {
    let mut out = map();
    randomize(&mut out, &loot(), &monsters(), settings);
    out
}

fn item_lines(map: &Sas1Map) -> Vec<String> {
    let mut items: Vec<String> = map
        .entities
        .iter()
        .flat_map(|e| e.str_flag.split("\r\n"))
        .filter(|line| item_of(line).is_some())
        .map(|line| item_of(line).unwrap().1.to_string())
        .collect();
    items.sort();
    items
}

fn textures(map: &Sas1Map) -> Vec<String> {
    let mut out: Vec<String> = map.entities.iter().map(|e| e.texture.clone()).collect();
    out.sort();
    out
}

#[test]
fn same_seed_is_byte_identical_and_seeds_differ() {
    let first = randomized(&settings(7)).to_bytes().unwrap();
    assert_eq!(first, randomized(&settings(7)).to_bytes().unwrap());
    assert_ne!(first, randomized(&settings(8)).to_bytes().unwrap());
    assert_ne!(first, map().to_bytes().unwrap());
}

#[test]
fn contents_are_only_permuted() {
    let vanilla = map();
    for seed in 0..20 {
        let out = randomized(&settings(seed));
        assert_eq!(item_lines(&out), item_lines(&vanilla));
        assert_eq!(textures(&out), textures(&vanilla));
        for (before, after) in vanilla.entities.iter().zip(&out.entities) {
            assert_eq!(before.loc_x, after.loc_x);
            let flags = |text: &str| {
                text.split("\r\n")
                    .filter(|line| line.starts_with("flag ") || line.starts_with("boss "))
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            };
            assert_eq!(flags(&before.str_flag), flags(&after.str_flag));
        }
    }
}

#[test]
fn exclusions_stay_in_place() {
    let vanilla = map();
    let sequenced = *sequenced_entities(&vanilla).iter().next().unwrap();
    for seed in 0..50 {
        let out = randomized(&settings(seed));
        for (index, (before, after)) in vanilla.entities.iter().zip(&out.entities).enumerate() {
            let name = before.texture.as_str();
            let fixed = index == sequenced
                || EXCLUDED_ENEMIES.contains(&name)
                || FIXED_BOSSES.contains(&name)
                || ["sack", "oldman", "troll"].contains(&name);
            if fixed {
                assert_eq!(name, after.texture, "entity {index}");
            }
            if before.str_flag.contains("key_x") {
                assert_eq!(before.str_flag, after.str_flag);
            }
            // Drops without a one time flag are repeatable and never change.
            if before.str_flag == "drop potion0" {
                assert_eq!(after.str_flag, before.str_flag);
            }
        }
    }
}

#[test]
fn monsters_stay_within_their_group() {
    let pool = |name: &str| BOSS_POOL.iter().find(|boss| boss.0 == name).copied();
    for seed in 0..50 {
        let out = randomized(&settings(seed));
        for (before, after) in map().entities.iter().zip(&out.entities) {
            let flying = |name: &str| ["bat", "imp"].contains(&name);
            assert_eq!(flying(&before.texture), flying(&after.texture));
            if let Some((name, size, tier)) = pool(&before.texture) {
                let (new_name, new_size, new_tier) = pool(&after.texture).unwrap();
                assert_eq!(size, new_size);
                assert_eq!(tier >= 2, new_tier >= 2);
                let floating = |name: &str| ["gasbag", "lakewitch"].contains(&name);
                assert_eq!(floating(name), floating(new_name));
            }
        }
    }
}

#[test]
fn toggles_are_independent() {
    let all = randomized(&settings(3));
    let items = randomized(&RandomizerSettings {
        enemies: false,
        bosses: false,
        ..settings(3)
    });
    assert_eq!(textures(&items), textures(&map()));
    for (a, b) in all.entities.iter().zip(&items.entities) {
        if a.str_flag.contains("chest ") {
            assert_eq!(a.str_flag, b.str_flag);
        }
    }
    assert_eq!(randomized(&RandomizerSettings::default()), map());
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sas1-rand-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn settings_survive_preset_export_and_import() {
    let dir = temp_dir("zip");
    let meta = PresetMeta {
        name: "Seed".into(),
        version: "1".into(),
        author: "A".into(),
        description: String::new(),
        editor_version: None,
        folder_override: true,
    };
    let mut source = PresetManager::new_at(Game::Sas1, dir.join("a"));
    source.create_preset("Seed", meta, b"loot").unwrap();
    let bytes = serde_json::to_vec_pretty(&settings(1234)).unwrap();
    source
        .save_preset_file("Seed", RANDOMIZER_FILE, &bytes)
        .unwrap();
    let zip = dir.join("seed.zip");
    source.export_preset("Seed", &zip).unwrap();

    let mut target = PresetManager::new_at(Game::Sas1, dir.join("b"));
    target.import_preset(&zip).unwrap();
    let data = target.get_preset_file("Seed", RANDOMIZER_FILE).unwrap();
    let value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        RandomizerSettings::from_value(&value).unwrap(),
        settings(1234)
    );
    assert!(RandomizerSettings::from_value(&serde_json::json!({"schema_version": 2})).is_err());
    let _ = fs::remove_dir_all(&dir);
}

/// Full Apply against copies of the installed data, skipped without the game.
#[test]
fn apply_writes_overrides_only_for_enabled_presets() {
    let installed = Path::new("/mnt/Skyabridged/steamapps/common/Salt and Sanctuary");
    let files = [
        "texturesheet/data/master.zcm",
        "map/data/enhanced/fortress.zax",
        "loot/data/enhanced/loot.zlx",
        "monsters/data/enhanced/monsters.zox",
    ];
    if files.iter().any(|file| !installed.join(file).exists()) {
        return;
    }
    let dir = temp_dir("apply");
    let game = dir.join("game");
    for file in files {
        fs::create_dir_all(game.join(file).parent().unwrap()).unwrap();
        fs::copy(installed.join(file), game.join(file)).unwrap();
    }
    let map_rel = Path::new(files[1]);
    let original = fs::read(game.join(map_rel)).unwrap();

    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
    app.active_game = Some(Game::Sas1);
    app.preset_manager = PresetManager::new_at(Game::Sas1, dir.join("presets"));
    app.sas1.root = Some(game.clone());
    app.sas1.vanilla_loot = Some(LootCatalog::load(&game.join(files[2])).unwrap());
    app.sas1.vanilla_monsters = Some(MonsterCatalog::load(&game.join(files[3])).unwrap());
    app.sas1.vanilla_dialog = None;
    app.preset_manager
        .save_preset_file(
            "Seed",
            RANDOMIZER_FILE,
            &serde_json::to_vec(&settings(42)).unwrap(),
        )
        .unwrap();
    app.preset_manager.enable_preset("Seed");

    let output = crate::sas1_resalinated::loader_root(&game).join(map_rel);
    app.apply_enabled_presets();
    assert_eq!(app.error_message, None);
    let first = fs::read(&output).unwrap();
    assert_ne!(first, original);
    app.apply_enabled_presets();
    assert_eq!(first, fs::read(&output).unwrap(), "Apply must be repeatable");

    let sheets = TextureSheetCatalog::load(&game.join(files[0])).unwrap();
    let before = Sas1Map::from_bytes(&original, &sheets).unwrap();
    let after = Sas1Map::from_bytes(&first, &sheets).unwrap();
    assert_eq!(item_lines(&before), item_lines(&after));
    assert_eq!(textures(&before), textures(&after));
    let changed = |boss: bool| {
        before
            .entities
            .iter()
            .zip(&after.entities)
            .filter(|(a, b)| a.texture != b.texture && is_boss_entity(&a.str_flag) == boss)
            .count()
    };
    let items = before
        .entities
        .iter()
        .zip(&after.entities)
        .filter(|(a, b)| a.str_flag != b.str_flag && a.str_flag.contains("chest "))
        .count();
    eprintln!(
        "randomized: {items} containers, {} enemies, {} bosses",
        changed(false),
        changed(true)
    );
    assert!(items > 100 && changed(false) > 100 && changed(true) > 0);

    // A map from another enabled preset is the input, here with its last entity removed.
    let mut custom = before.clone();
    custom.entities.pop();
    app.preset_manager
        .save_preset_file(
            "Map",
            "assets/map/data/enhanced/fortress.zax",
            &custom.to_bytes().unwrap(),
        )
        .unwrap();
    app.preset_manager.enable_preset("Map");
    assert_eq!(
        crate::assets::preset_assets_root(&dir.join("presets/Map")),
        dir.join("presets/Map/assets")
    );
    app.apply_enabled_presets();
    let merged = Sas1Map::load(&output, &sheets).unwrap();
    assert_eq!(merged.entities.len(), custom.entities.len());
    assert_eq!(item_lines(&merged), item_lines(&custom));
    assert_ne!(merged, custom);

    app.preset_manager.disable_preset("Map").unwrap();
    app.preset_manager.disable_preset("Seed").unwrap();
    app.apply_enabled_presets();
    assert!(!output.exists());
    assert_eq!(fs::read(game.join(map_rel)).unwrap(), original);
    let _ = fs::remove_dir_all(&dir);
}
