use super::*;
use crate::app::ResalinatedApp;
use crate::config::ResalinatedConfig;
use sas_parser::sas1::catalog::{LOOT_CATEGORIES, LootCategory, LootDef, value_count};
use sas_parser::sas1::map::Sas1Map;
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use sas_parser::{Edition, Game};
use std::fs;
use std::path::PathBuf;

/// Strength node in slot 0, the other stats after it, a class chain, and filler up to the root slot and beyond.
fn tree() -> SkillTreeCatalog {
    let node = |name: &str, node_type: i32, title: &str, value: i32, parent: i32| SkillNode {
        name: name.into(),
        titles: vec![title.into(); 13],
        descriptions: vec!["d".into(); 13],
        base_descriptions: vec![String::new(); 13],
        node_type,
        value,
        cost: value,
        parents: [parent, -1],
        ..Default::default()
    };
    let mut nodes: Vec<SkillNode> = STAT_TYPES
        .iter()
        .map(|&stat| node(&format!("stat{stat}"), stat, "Stat", 1, 16))
        .collect();
    for (rank, value) in [(1, 1), (2, 1), (3, 2), (4, 2), (5, 3)] {
        nodes.push(node(
            &format!("sword{rank}"),
            0,
            &format!("Class {rank} Swordfighter"),
            value,
            16,
        ));
    }
    while nodes.len() < 20 {
        nodes.push(node("pot", 23, "Pouch", 1, -1));
    }
    for (index, node) in nodes.iter_mut().enumerate() {
        node.id = index;
        node.loc_x = index as f32;
    }
    SkillTreeCatalog {
        nodes,
        imgs: Vec::new(),
    }
}

fn loot() -> LootCatalog {
    let mut categories = vec![LootCategory::default(); LOOT_CATEGORIES];
    for category in [0, 1, 2, 5] {
        for rank in 0..=5 {
            let mut values = vec![7.0; value_count(category as i32)];
            for &slot in requirement_slots(category) {
                values[slot] = rank as f32;
            }
            categories[category].items.push(LootDef {
                name: format!("item{category}_{rank}"),
                category: category as i32,
                values,
                ..Default::default()
            });
        }
    }
    LootCatalog { categories }
}

fn requirements(loot: &LootCatalog, category: usize, slot: usize) -> Vec<f32> {
    loot.categories[category]
        .items
        .iter()
        .map(|item| item.values[slot])
        .collect()
}

#[test]
fn base_templates_select_their_recommended_options() {
    let vanilla = TemplateSelection::recommended(BaseTemplate::Vanilla);
    assert_eq!(vanilla.skill_tree, SkillTreeTemplate::Vanilla);
    assert!(!vanilla.weapon_variance);
    let tiered = TemplateSelection::recommended(BaseTemplate::TieredVariance);
    assert_eq!(tiered.skill_tree, SkillTreeTemplate::ThreeRanks);
    assert!(tiered.weapon_variance);

    let content = build(vanilla, loot(), &tree()).unwrap();
    assert_eq!(content.loot, loot());
    assert!(content.skill_tree.is_none() && content.globals.is_none());
    assert!(content.skill_tree_ext.is_empty());
}

#[test]
fn three_ranks_keeps_slots_points_and_equippability() {
    let selection = TemplateSelection::recommended(BaseTemplate::TieredVariance);
    let source = tree();
    let content = build(selection, loot(), &source).unwrap();
    let result = content.skill_tree.unwrap();
    assert_eq!(result.nodes.len(), source.nodes.len());
    for (before, after) in source.nodes.iter().zip(&result.nodes) {
        assert_eq!(
            (before.value, before.cost, before.parents),
            (after.value, after.cost, after.parents)
        );
        if before.name == "sword4" || before.name == "sword5" {
            assert_eq!(after.node_type, 17);
            assert_eq!(after.titles[0], "Stat");
        } else {
            assert_eq!(before, after);
        }
    }
    for (category, slot) in [(0, 5), (0, 6), (1, 9), (2, 8), (5, 0)] {
        assert_eq!(
            requirements(&content.loot, category, slot),
            [0.0, 1.0, 1.0, 2.0, 2.0, 3.0]
        );
    }
    assert_eq!(content.loot.categories[0].items[5].values[0], 7.0);
    assert_eq!(content.globals, Some(weapon_variance_globals()));
}

#[test]
fn stats_only_is_six_reachable_nodes_without_requirements() {
    let selection = TemplateSelection {
        skill_tree: SkillTreeTemplate::StatsOnly,
        ..Default::default()
    };
    let source = tree();
    let content = build(selection, loot(), &source).unwrap();
    let result = content.skill_tree.unwrap();
    assert_eq!(result.nodes.len(), source.nodes.len());
    let enabled: Vec<usize> = (0..result.nodes.len())
        .filter(|&i| result.nodes[i].img >= 0)
        .collect();
    assert_eq!(enabled, [1, 2, 3, 4, 5, ROOT_NODE]);
    let mut types: Vec<i32> = enabled.iter().map(|&i| result.nodes[i].node_type).collect();
    types.sort();
    assert_eq!(types, STAT_TYPES);
    assert_eq!(result.nodes[ROOT_NODE].parents, [-1, -1]);
    for (index, node) in result.nodes.iter().enumerate() {
        assert_eq!(node.id, index);
        if index != ROOT_NODE {
            assert_eq!(node.parents, [ROOT_NODE as i32, -1]);
        }
    }
    assert_eq!(content.skill_tree_ext.nodes.len(), 6);
    for (category, slot) in [(0, 5), (1, 9), (2, 8), (5, 0)] {
        assert_eq!(requirements(&content.loot, category, slot), [0.0; 6]);
    }
}

#[test]
fn unknown_trees_are_refused() {
    let mut broken = tree();
    broken.nodes[6].titles = vec!["Swordfighter".into(); 13];
    let selection = TemplateSelection::recommended(BaseTemplate::TieredVariance);
    assert!(build(selection, loot(), &broken).is_err());
    let selection = TemplateSelection {
        skill_tree: SkillTreeTemplate::StatsOnly,
        ..Default::default()
    };
    assert!(build(selection, loot(), &SkillTreeCatalog::default()).is_err());
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sas1-template-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn template_presets_survive_export_and_import() {
    let dir = temp_dir("zip");
    let mut source = PresetManager::new_at(Game::Sas1, dir.join("a"));
    let content = build(
        TemplateSelection::recommended(BaseTemplate::TieredVariance),
        loot(),
        &tree(),
    )
    .unwrap();
    let world = WorldOptions {
        map: Some(b"map".to_vec()),
        randomizer: RandomizerSettings {
            seed: 5,
            items: true,
            ..Default::default()
        },
    };
    let monsters = MonsterCatalog::default();
    let meta = unused_meta(&source, "Tiered", "d");
    let folder =
        create_preset(&mut source, meta, &content, &monsters, "enhanced", &world).unwrap();
    assert_eq!(unused_meta(&source, "Tiered", "d").name, "Tiered 2");
    assert!(!source.enabled_presets().contains(&folder));

    let zip = dir.join("preset.zip");
    source.export_preset(&folder, &zip).unwrap();
    let mut target = PresetManager::new_at(Game::Sas1, dir.join("b"));
    target.import_preset(&zip).unwrap();
    for file in [
        "loot.zlx",
        "monsters.zox",
        "assets/skilltree/data/enhanced/skilltree.zsx",
        "assets/map/data/enhanced/fortress.zax",
        "rules/globals.json",
        "randomizer.json",
    ] {
        let data = target.get_preset_file(&folder, file);
        assert!(data.is_some(), "{file} missing");
        assert_eq!(data, source.get_preset_file(&folder, file));
    }
    let _ = fs::remove_dir_all(&dir);
}

/// Build every template from copies of the installed data and apply it, skipped without the game.
#[test]
fn installed_data_templates_apply_as_loader_overrides() {
    let installed = Path::new("/mnt/Skyabridged/steamapps/common/Salt and Sanctuary");
    for variant in ["enhanced", "classic"] {
        let files = [
            format!("loot/data/{variant}/loot.zlx"),
            format!("monsters/data/{variant}/monsters.zox"),
            format!("skilltree/data/{variant}/skilltree.zsx"),
        ];
        if files.iter().any(|file| !installed.join(file).exists()) {
            return;
        }
        let loot = LootCatalog::load(&installed.join(&files[0])).unwrap();
        let monsters = MonsterCatalog::load(&installed.join(&files[1])).unwrap();
        let tree = SkillTreeCatalog::load(&installed.join(&files[2])).unwrap();
        for skill_tree in SkillTreeTemplate::ALL {
            let selection = TemplateSelection {
                base: BaseTemplate::Vanilla,
                skill_tree,
                weapon_variance: true,
            };
            let content = build(selection, loot.clone(), &tree).unwrap();
            if let Some(result) = &content.skill_tree {
                assert_eq!(result.nodes.len(), tree.nodes.len());
                let bytes = result.to_bytes().unwrap();
                assert_eq!(&SkillTreeCatalog::from_bytes(&bytes).unwrap(), result);
                let enabled = result.nodes.iter().filter(|node| node.img >= 0).count();
                if skill_tree == SkillTreeTemplate::StatsOnly {
                    assert_eq!(enabled, 6);
                } else {
                    let highest = result
                        .nodes
                        .iter()
                        .filter(|node| node.img >= 0 && is_class_type(node.node_type))
                        .filter_map(class_rank)
                        .max();
                    assert_eq!(highest, Some(3));
                }
            }

            let dir = temp_dir(&format!("apply-{variant}"));
            let game = dir.join("game");
            for file in &files {
                fs::create_dir_all(game.join(file).parent().unwrap()).unwrap();
                fs::copy(installed.join(file), game.join(file)).unwrap();
            }
            let mut app =
                ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
            app.active_game = Some(Game::Sas1);
            app.preset_manager = PresetManager::new_at(Game::Sas1, dir.join("presets"));
            app.sas1.root = Some(game.clone());
            app.sas1.vanilla_loot = Some(loot.clone());
            app.sas1.vanilla_monsters = Some(monsters.clone());
            app.sas1.vanilla_dialog = None;
            // A custom map (here the game map without its last entity) and a randomizer travel with the template.
            let sheets_rel = "texturesheet/data/master.zcm";
            let map_rel = format!("map/data/{variant}/fortress.zax");
            let mut world = WorldOptions::default();
            let mut entities = None;
            if installed.join(sheets_rel).exists() && installed.join(&map_rel).exists() {
                for file in [sheets_rel, map_rel.as_str()] {
                    fs::create_dir_all(game.join(file).parent().unwrap()).unwrap();
                    fs::copy(installed.join(file), game.join(file)).unwrap();
                }
                let sheets = TextureSheetCatalog::load(&game.join(sheets_rel)).unwrap();
                let mut map = Sas1Map::load(&game.join(&map_rel), &sheets).unwrap();
                map.entities.pop();
                world.map = Some(map.to_bytes().unwrap());
                world.randomizer.items = true;
                world.randomizer.seed = 7;
                entities = Some((sheets, map.entities.len()));
            }
            let meta = unused_meta(&app.preset_manager, "T", "");
            let folder = create_preset(
                &mut app.preset_manager,
                meta,
                &content,
                &monsters,
                variant,
                &world,
            )
            .unwrap();
            app.preset_manager.enable_preset(&folder);
            app.apply_enabled_presets();
            assert_eq!(app.error_message, None);

            let loader = crate::sas1_resalinated::loader_root(&game);
            let deployed = loader.join(format!("skilltree/data/{variant}/skilltree.zsx"));
            assert_eq!(deployed.exists(), content.skill_tree.is_some());
            if let Some(result) = &content.skill_tree {
                assert_eq!(fs::read(deployed).unwrap(), result.to_bytes().unwrap());
            }
            assert_eq!(
                loader.join(SKILLTREE_EXT_FILE).exists(),
                !content.skill_tree_ext.is_empty()
            );
            assert!(loader.join(crate::sidecars::GLOBALS_FILE).exists());
            if let Some((sheets, count)) = entities {
                let output = Sas1Map::load(&loader.join(&map_rel), &sheets).unwrap();
                assert_eq!(output.entities.len(), count);
                assert_ne!(Some(output.to_bytes().unwrap()), world.map);
            }
            for file in &files {
                assert_eq!(
                    fs::read(game.join(file)).unwrap(),
                    fs::read(installed.join(file)).unwrap()
                );
            }
            let _ = fs::remove_dir_all(&dir);
        }
    }
}

/// The Manager action, then an editor load and save of the result, on copies of the installed data.
#[test]
fn created_template_preset_keeps_its_content_through_the_editor() {
    let installed = Path::new("/mnt/Skyabridged/steamapps/common/Salt and Sanctuary");
    let files = [
        "loot/data/enhanced/loot.zlx",
        "monsters/data/enhanced/monsters.zox",
        "skilltree/data/enhanced/skilltree.zsx",
    ];
    if files.iter().any(|file| !installed.join(file).exists()) {
        return;
    }
    let dir = temp_dir("editor");
    crate::assets::set_test_working_root_override(Some(dir.join("working")));
    let game = dir.join("game");
    for file in files {
        fs::create_dir_all(game.join(file).parent().unwrap()).unwrap();
        fs::copy(installed.join(file), game.join(file)).unwrap();
    }
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
    app.active_game = Some(Game::Sas1);
    app.preset_manager = PresetManager::new_at(Game::Sas1, dir.join("presets"));
    app.sas1.root = Some(game.clone());
    app.sas1.loot_variant = "enhanced";
    app.sas1.vanilla_loot = Some(LootCatalog::load(&game.join(files[0])).unwrap());
    app.sas1.vanilla_monsters = Some(MonsterCatalog::load(&game.join(files[1])).unwrap());
    app.sas1.vanilla_dialog = None;
    app.sas1.sheets = Some(TextureSheetCatalog::default());
    app.templates_ui.selection = TemplateSelection {
        base: BaseTemplate::Vanilla,
        skill_tree: SkillTreeTemplate::StatsOnly,
        weapon_variance: true,
    };
    let name = crate::tabs::templates::create_from_template(&mut app).unwrap();
    let folder = app
        .preset_manager
        .installed_presets()
        .iter()
        .find(|preset| preset.meta.name == name)
        .unwrap()
        .folder_name
        .clone();
    let saved = |app: &ResalinatedApp| {
        [
            "loot.zlx",
            "assets/skilltree/data/enhanced/skilltree.zsx",
            "skilltree_ext.json",
            "rules/globals.json",
        ]
        .map(|file| app.preset_manager.get_preset_file(&folder, file).unwrap())
    };
    let before = saved(&app);
    app.load_preset(&folder);
    let meta = app.edit_meta.clone();
    app.save_preset(&folder, meta).unwrap();
    assert_eq!(saved(&app), before);
    crate::assets::set_test_working_root_override(None);
    let _ = fs::remove_dir_all(&dir);
}
