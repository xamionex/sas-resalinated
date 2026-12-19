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
    let tiered = TemplateSelection::recommended(BaseTemplate::DreamersVision);
    assert_eq!(tiered.skill_tree, SkillTreeTemplate::ThreeRanks);
    assert!(tiered.weapon_variance);

    let content = build(vanilla, loot(), &tree()).unwrap();
    assert_eq!(content.loot, loot());
    assert!(content.skill_tree.is_none() && content.globals.is_none());
    assert!(content.skill_tree_ext.is_empty());
}

#[test]
fn three_ranks_keeps_slots_points_and_equippability() {
    let selection = TemplateSelection {
        base: BaseTemplate::Vanilla,
        ..TemplateSelection::recommended(BaseTemplate::DreamersVision)
    };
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
    let selection = TemplateSelection::recommended(BaseTemplate::DreamersVision);
    assert!(build(selection, loot(), &broken).is_err());
    let selection = TemplateSelection {
        skill_tree: SkillTreeTemplate::StatsOnly,
        ..Default::default()
    };
    assert!(build(selection, loot(), &SkillTreeCatalog::default()).is_err());
}

/// The items the Dreamers Vision base names, with the values it reads.
fn dreamers_loot() -> LootCatalog {
    let mut categories = vec![LootCategory::default(); LOOT_CATEGORIES];
    let mut add = |category: usize, name: &str, loot_type: i32, set: &[(usize, f32)]| {
        let mut values = vec![0.0; value_count(category as i32)];
        for &(index, value) in set {
            values[index] = value;
        }
        categories[category].items.push(LootDef {
            name: name.into(),
            title: vec![name.into(); 13],
            desc: vec![name.into(); 13],
            category: category as i32,
            loot_type,
            weight: 8.0,
            values,
            upgrade_path: vec![Default::default(); 1],
            ..Default::default()
        });
    };
    add(0, "sword_gun", 18, &[(0, 14.0), (2, 2.5), (5, 2.0)]);
    add(0, "gun_flintlock", 14, &[(0, 20.0), (2, 1.98), (5, 1.0)]);
    add(0, "staff_wood", 10, &[(0, 14.0), (4, 2.25), (5, 2.0)]);
    add(
        0,
        "halberd",
        13,
        &[
            (0, 14.0),
            (1, 0.9),
            (2, 0.98),
            (5, 4.0),
            (10, 0.5),
            (24, 3.0),
        ],
    );
    add(0, "great", 6, &[(1, 3.0), (2, 0.5), (5, 5.0), (6, 3.0)]);
    add(0, "axe_gold", 3, &[(1, 3.8), (2, 1.2), (5, 5.0)]);
    add(0, "bow_long", 8, &[(2, 2.0)]);
    add(1, "shield_iron", 1, &[(0, 72.0), (2, 100.0), (9, 1.0)]);
    add(2, "guide_helm", 0, &[(8, 3.0)]);
    add(2, "merchant_boots", 3, &[]);
    categories[2].items[0].special = 9;
    LootCatalog { categories }
}

fn item<'a>(loot: &'a LootCatalog, name: &str) -> &'a LootDef {
    loot.categories
        .iter()
        .flat_map(|category| &category.items)
        .find(|item| item.name == name)
        .unwrap()
}

fn affixes(content: &TemplateContent, name: &str) -> Vec<(String, String)> {
    content.item_ext.items[name]
        .affixes
        .iter()
        .map(|affix| (affix.eid.clone(), affix.value.clone()))
        .collect()
}

#[test]
fn dreamers_vision_writes_the_mod_into_editor_fields() {
    let selection = TemplateSelection {
        base: BaseTemplate::DreamersVision,
        skill_tree: SkillTreeTemplate::Vanilla,
        weapon_variance: true,
    };
    let content = build(selection, dreamers_loot(), &tree()).unwrap();
    let loot = &content.loot;

    let blade = item(loot, "gunblade_lightning");
    assert_eq!(blade.title[0], "Mjöllnir");
    assert_eq!(
        (
            blade.values[0],
            blade.values[1],
            blade.values[2],
            blade.values[9]
        ),
        (14.0, 2.0, 0.0, 2.0)
    );
    assert_eq!(
        (blade.flags, blade.special, blade.upgrade_fac),
        (2, 11, 1.07)
    );
    assert_eq!(blade.upgrade_path[0].req_loot, "dice_hippogriff");
    assert_eq!(
        content.item_ext.items["gunblade_lightning"].affixes[1].property,
        "LitArc"
    );
    let pistol = item(loot, "pistol_lightning");
    assert_eq!(
        (pistol.values[0], pistol.values[7], pistol.flags),
        (20.0, 1.0, 2)
    );

    for name in ["staff_battle", "staff_wood"] {
        let staff = item(loot, name);
        assert_eq!(
            (staff.values[0], staff.values[4], staff.special),
            (16.0, 0.8, 11)
        );
        assert_eq!((staff.values[10], staff.values[24]), (0.5, 3.0));
    }
    assert_eq!(item(loot, "staff_battle").weight, 11.0);
    assert_eq!(item(loot, "staff_wood").weight, 8.0);
    assert_eq!(
        content.item_ext.items["staff_battle"].fields["weaponShieldLink"],
        "shield_staffparry"
    );
    let parry = &content.item_ext.items["shield_staffparry"].fields;
    assert_eq!(parry["parryAnim"], "hpdstrong");
    assert_eq!(parry["parryTime"], 0.0);
    assert_eq!(item(loot, "shield_staffparry").weight, 0.0);

    // Dual scaling: 0.9 and 0.98 rise by half, 0.5 next to another stat is dropped.
    let halberd = item(loot, "halberd");
    assert!((halberd.values[1] - 1.35).abs() < 0.001 && (halberd.values[2] - 1.47).abs() < 0.001);
    assert_eq!(
        (item(loot, "great").values[1], item(loot, "great").values[2]),
        (3.0, 0.0)
    );
    let axe = item(loot, "axe_gold");
    assert!((axe.values[1] - 1.52).abs() < 0.001 && (axe.values[2] - 1.8).abs() < 0.001);
    assert_eq!((axe.weight, axe.upgrade_fac), (18.0, 1.15));

    let requirement =
        |name: &str| content.item_ext.items[name].fields["requirements"]["requiredSkill"].clone();
    assert_eq!(requirement("halberd"), "twohand");
    assert_eq!(requirement("great"), "never");

    assert_eq!(affixes(&content, "bow_long")[0].0, "CHANCE_PIERCING_ARROWS");
    assert_eq!(affixes(&content, "bow_long")[1].0, "MULT_RANGED_ATK_SPEED");
    assert_eq!(item(loot, "guide_helm").special, 0);
    assert_eq!(
        affixes(&content, "guide_helm"),
        [("MULT_MORE_SALT".into(), "0.05".into())]
    );
    assert_eq!(
        affixes(&content, "merchant_boots"),
        [("MULT_MORE_GOLD".into(), "0.10".into())]
    );
    assert_eq!(item(loot, "shield_iron").values[0], 144.0);
    assert_eq!(item(loot, "shield_iron").values[9], 1.0);

    let globals = content.globals.as_ref().unwrap();
    assert_eq!(
        globals.groups["damageRules"]["UsePlayerWeaponVariance"],
        true
    );
    assert_eq!(
        globals.groups["damageRules"]["UseEnemyDamageVariance"],
        true
    );
    let sheet = content.character_sheet.as_ref().unwrap();
    assert_eq!(sheet.groups["charStats"]["maxLevel"], 600);
    assert_eq!(sheet.groups["items"]["InactiveLoadoutCostsEquipLoad"], true);
}

#[test]
fn dreamers_vision_with_three_ranks_shrinks_loot_tiers() {
    let selection = TemplateSelection::recommended(BaseTemplate::DreamersVision);
    let content = build(selection, loot(), &tree()).unwrap();
    for (category, slot) in [(0, 5), (1, 9), (2, 8), (5, 0)] {
        assert_eq!(
            requirements(&content.loot, category, slot),
            [0.0, 1.0, 2.0, 2.0, 3.0, 3.0]
        );
    }
    assert_eq!(
        requirements(&content.loot, 0, 6),
        [0.0, 1.0, 1.0, 2.0, 4.0, 5.0]
    );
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
        TemplateSelection::recommended(BaseTemplate::DreamersVision),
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
    let folder = create_preset(&mut source, meta, &content, &monsters, "enhanced", &world).unwrap();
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
        "rules/charactersheet.json",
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
        for (base, skill_tree) in BaseTemplate::ALL
            .into_iter()
            .flat_map(|base| SkillTreeTemplate::ALL.map(|tree| (base, tree)))
        {
            let selection = TemplateSelection {
                base,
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
            let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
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
            if base == BaseTemplate::DreamersVision {
                assert!(loader.join(crate::sidecars::CHARACTER_SHEET_FILE).exists());
                assert!(loader.join(crate::sidecars::ITEM_EXT_FILE).exists());
                for added in ["gunblade_lightning", "pistol_lightning", "staff_battle"] {
                    assert!(
                        content.loot.categories[0]
                            .items
                            .iter()
                            .any(|item| item.name == added)
                    );
                }
            }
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
    for base in BaseTemplate::ALL {
        template_preset_round_trip(&mut app, base);
    }
    crate::assets::set_test_working_root_override(None);
    let _ = fs::remove_dir_all(&dir);
}

fn template_preset_round_trip(app: &mut ResalinatedApp, base: BaseTemplate) {
    app.templates_ui.selection = TemplateSelection {
        base,
        skill_tree: SkillTreeTemplate::StatsOnly,
        weapon_variance: true,
    };
    let name = crate::tabs::templates::create_from_template(app).unwrap();
    let folder = app
        .preset_manager
        .installed_presets()
        .iter()
        .find(|preset| preset.meta.name == name)
        .unwrap()
        .folder_name
        .clone();
    let saved = |app: &ResalinatedApp| {
        let mut files = vec![
            "loot.zlx",
            "assets/skilltree/data/enhanced/skilltree.zsx",
            "skilltree_ext.json",
            "rules/globals.json",
        ];
        if base == BaseTemplate::DreamersVision {
            files.extend(["rules/charactersheet.json", "item_ext.json"]);
        }
        files
            .into_iter()
            .map(|file| {
                (
                    file,
                    app.preset_manager.get_preset_file(&folder, file).unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = saved(app);
    app.load_preset(&folder);
    let meta = app.edit_meta.clone();
    app.save_preset(&folder, meta).unwrap();
    for ((file, before), (_, after)) in before.iter().zip(saved(app)) {
        assert!(*before == after, "{base:?}: the editor changed {file}");
    }
}

/// Apply the Dreamers Vision preset to a copy of the game for in-game checks: `SAS1_DEPLOY_GAME=<copy> cargo test --lib deploy_dreamers -- --ignored`.
#[test]
#[ignore]
fn deploy_dreamers_preset_to_a_game_copy() {
    let Some(game) = std::env::var_os("SAS1_DEPLOY_GAME").map(PathBuf::from) else {
        return;
    };
    assert!(
        game.starts_with("/tmp"),
        "only a copy of the game may be written"
    );
    let dir = temp_dir("deploy");
    let loot = LootCatalog::load(&game.join("loot/data/enhanced/loot.zlx")).unwrap();
    let monsters = MonsterCatalog::load(&game.join("monsters/data/enhanced/monsters.zox")).unwrap();
    let tree = SkillTreeCatalog::load(&game.join("skilltree/data/enhanced/skilltree.zsx")).unwrap();
    let selection = TemplateSelection::recommended(BaseTemplate::DreamersVision);
    let content = build(selection, loot.clone(), &tree).unwrap();
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
    app.active_game = Some(Game::Sas1);
    app.preset_manager = PresetManager::new_at(Game::Sas1, dir.join("presets"));
    app.sas1.root = Some(game.clone());
    app.sas1.vanilla_loot = Some(loot);
    app.sas1.vanilla_monsters = Some(monsters.clone());
    app.sas1.vanilla_dialog = None;
    let meta = unused_meta(&app.preset_manager, "Dreamers Vision", "");
    let folder = create_preset(
        &mut app.preset_manager,
        meta,
        &content,
        &monsters,
        "enhanced",
        &WorldOptions::default(),
    )
    .unwrap();
    app.preset_manager.enable_preset(&folder);
    app.apply_enabled_presets();
    assert_eq!(app.error_message, None);
    let _ = fs::remove_dir_all(&dir);
}
