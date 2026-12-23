use super::*;
use crate::map_editor::{MAP_FILE, flag_pairs, read_map_file};
use crate::map_sprites_store::Sas2Sprites;
use crate::sas1_resalinated::Sas1State;
use crate::tabs::map_sas2::MapTabSas2;
use crate::texture_editor::TextureEditor;
use image::Rgba;
use sas_parser::sas1::map::MapSeg;

const SAS1: &str = "/mnt/Skyabridged/steamapps/common/Salt and Sanctuary";
const SAS2: &str = "/home/petar/.local/share/Steam/steamapps/common/Project Mage";

fn temp_working_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sas-map-sprites-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    crate::assets::set_test_working_root_override(Some(dir.clone()));
    dir
}

fn finish(dir: &Path) {
    crate::assets::set_test_working_root_override(None);
    let _ = std::fs::remove_dir_all(dir);
}

fn solid(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba([200, 10, 30, 255]))
}

/// Edit, copy, add, reset and delete sprites of an installed game. `effect` names a sprite with an effect.
fn exercise(store: &mut dyn SpriteStore, sheet: &str, effect: &SpriteKey) {
    let key = map_sheets(store.sheets())
        .find(|candidate| candidate.name == sheet)
        .and_then(|sheet| sheet.cells.iter().position(Option::is_some))
        .map(|index| (sheet.to_string(), index))
        .unwrap();
    let cells = store.sheets().get(sheet).unwrap().cells.clone();
    let original = sprite_image(store, &key).unwrap();
    let mut changed = ChangedSprites::default();
    assert!(!changed.contains(store, sheet, key.1));

    // A larger image moves the sprite, and every other cell keeps its place and look.
    let neighbour = cells.iter().enumerate().skip(key.1 + 1).find_map(|(i, cell)| cell.as_ref().map(|_| i)).unwrap();
    let neighbour = (sheet.to_string(), neighbour);
    let neighbour_image = sprite_image(store, &neighbour).unwrap();
    let larger = solid(original.width() + 40, original.height() + 30);
    replace_image(store, &key, &larger).unwrap();
    assert_eq!(sprite_image(store, &key).unwrap(), larger);
    let now = &store.sheets().get(sheet).unwrap().cells;
    assert_eq!(now.len(), cells.len());
    assert!(now.iter().zip(&cells).enumerate().all(|(index, (a, b))| index == key.1 || a == b));
    assert_eq!(sprite_image(store, &neighbour).unwrap(), neighbour_image);
    assert!(changed.contains(store, sheet, key.1));
    assert!(!changed.contains(store, sheet, neighbour.1));

    reset_sprite(store, &key).unwrap();
    assert_eq!(sprite_image(store, &key).unwrap(), original);
    assert_eq!(store.sheets().get(sheet).unwrap().cells, cells);
    assert!(!store.files(sheet).0.exists(), "an unchanged sheet needs no image");
    assert!(!changed.contains(store, sheet, key.1));

    // Two sprites that share pixels: both edits stay apart, and resetting one keeps the other.
    let rects: Vec<_> = cells.iter().enumerate().filter_map(|(i, cell)| Some((i, rect_of(cell.as_ref()?)))).collect();
    let (one, two) = rects
        .iter()
        .flat_map(|a| rects.iter().map(move |b| (a, b)))
        .find(|(a, b)| a.0 < b.0 && sheet_edit::overlaps(a.1, b.1))
        .map(|(a, b)| ((sheet.to_string(), a.0), (sheet.to_string(), b.0)))
        .unwrap();
    let original = sprite_image(store, &one).unwrap();
    let edit = solid(rect_of(cell(store.sheets(), &two).unwrap()).2 as u32, rect_of(cell(store.sheets(), &two).unwrap()).3 as u32);
    replace_image(store, &one, &solid(original.width(), original.height())).unwrap();
    replace_image(store, &two, &edit).unwrap();
    reset_sprite(store, &one).unwrap();
    assert_eq!(sprite_image(store, &one).unwrap(), original);
    assert_eq!(sprite_image(store, &two).unwrap(), edit);
    reset_sprite(store, &two).unwrap();
    assert!(!store.files(sheet).0.exists());

    // An image that can't be added leaves nothing behind.
    let sheets = store.sheets().sheets.len();
    assert!(add_sprite(store, "huge", &RgbaImage::new(9000, 1)).is_err());
    assert_eq!(store.sheets().sheets.len(), sheets);

    // New sprites share one sheet that belongs to the preset.
    let first = add_sprite(store, "first", &solid(300, 200)).unwrap();
    let second = add_sprite(store, "second", &solid(50, 60)).unwrap();
    assert_eq!(first.0, second.0);
    assert!(is_own(store, &first.0));
    assert_eq!((first.1, second.1), (0, 1));
    assert_eq!(sprite_image(store, &second).unwrap(), solid(50, 60));
    assert_eq!(flag_pairs(store.game(), store.sheets(), &first.0, 0), Ok(0));

    let copy = copy_sprite(store, effect).unwrap();
    assert_eq!(copy.0, first.0);
    let name = store.effect(&effect.0, effect.1);
    assert!(name.is_some());
    assert_eq!(store.effect(&copy.0, copy.1), name);
    assert_eq!(sprite_image(store, &copy).unwrap(), sprite_image(store, effect).unwrap());
    store.set_effect(&copy.0, copy.1, None);
    assert_eq!(store.effect(&copy.0, copy.1), None);

    // A freed index stays free, so a map that still has it never gets another sprite.
    // Neither map undo nor the palette bring the deleted sprite back.
    let mut map = Sas1Map::default();
    map.layers.push(vec![seg_of(&second)]);
    let editor = store.map_editor_mut();
    editor.history.checkpoint(&map, crate::map_editor::EditKind::Objects);
    (editor.palette_sheet, editor.palette_cell) = (second.0.clone(), Some(second.1 as i32));
    delete_sprite(store, &second).unwrap();
    assert!(!store.map_editor().history.can_undo());
    assert_eq!(store.map_editor().palette_cell, None);
    assert!(cell(store.sheets(), &second).is_none());
    assert_eq!(add_sprite(store, "third", &solid(10, 10)).unwrap().1, 3);
}

fn seg_of(key: &SpriteKey) -> MapSeg {
    MapSeg {
        idx: key.1 as i32,
        loc_x: 100.0,
        loc_y: 100.0,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        texture: key.0.clone(),
        flip: 0,
        flags: Vec::new(),
    }
}

fn place(store: &dyn SpriteStore, map: &mut Sas1Map, key: &SpriteKey) {
    map.layers[7].push(seg_of(key));
    let issues = crate::map_editor::validate_map(store.game(), map, Some(store.sheets()), &HashSet::new());
    assert!(issues.iter().all(|issue| !issue.error), "{issues:?}");
}

#[test]
fn sas1_sprites_can_be_edited_added_and_used_on_a_map() {
    let root = Path::new(SAS1);
    if !root.exists() {
        eprintln!("Skipped, the game is not installed");
        return;
    }
    let dir = temp_working_root("sas1");
    let mut state = Sas1State::default();
    state.load(root, false).unwrap();
    let torch = map_sheets(state.sheets())
        .find_map(|sheet| {
            let index = sheet.cells.iter().position(|cell| cell.as_ref().is_some_and(|cell| cell.flags == 4))?;
            Some((sheet.name.clone(), index))
        })
        .unwrap();
    exercise(&mut state, "castle", &torch);

    // Undo in the Textures tab never takes away sprites a map may use.
    let own = state.sheets.as_ref().unwrap().sheets.len() - 1;
    state.sheet_selected = Some(own);
    let before = state.selected_cells();
    let added = state.add_placed_cell(own).unwrap();
    state.record_cells(before.clone(), false);
    let count = added + 1;
    assert_eq!(count, before.unwrap().1.len() + 1, "freed indexes are not used again");
    state.undo_cells();
    assert_eq!(state.selected_cells().unwrap().1.len(), count);
    let before = state.selected_cells();
    state.add_placed_cell(own).unwrap();
    state.record_cells(before, false);
    let after = add_sprite(&mut state, "after", &solid(5, 5)).unwrap();
    state.undo_cells();
    assert!(cell(state.sheets(), &after).is_some());

    let key = add_sprite(&mut state, "placed", &solid(20, 20)).unwrap();
    state.flush_sheets_to_working().unwrap();
    let saved = TextureSheetCatalog::load(&crate::sas1_resalinated::texture_sheet_working_path()).unwrap();
    assert_eq!(saved.get(&key.0).unwrap().kind, MAP_SHEET);

    let mut map = read_map_file(Game::Sas1, &root.join("map/data/enhanced").join(MAP_FILE), &saved).unwrap();
    place(&state, &mut map, &key);
    let path = crate::map_editor::map_working_path(false);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, map.to_bytes().unwrap()).unwrap();
    let reopened = read_map_file(Game::Sas1, &path, &saved).unwrap();
    assert_eq!(usage(&reopened)[&key], 1);
    assert_eq!(saved_maps_using(&state, &key, None).unwrap(), ["enhanced"]);
    assert!(saved_maps_using(&state, &key, Some(&path)).unwrap().is_empty());
    finish(&dir);
}

#[test]
fn sas2_sprites_can_be_edited_added_and_used_on_a_map() {
    let root = Path::new(SAS2);
    if !root.exists() {
        eprintln!("Skipped, the game is not installed");
        return;
    }
    let dir = temp_working_root("sas2");
    let (mut editor, mut map_tab) = (TextureEditor::default(), MapTabSas2::default());
    map_tab.ensure_sheets(&mut editor, root, true);
    let mut store = Sas2Sprites {
        root,
        editor: &mut editor,
        map: &mut map_tab,
    };
    let ivy = store.sheets().get("castle").unwrap().cells.iter().position(|cell| {
        cell.as_ref().is_some_and(|cell| cell.name == "ivy_sway")
    });
    exercise(&mut store, "castle", &("castle".to_string(), ivy.unwrap()));
    assert!(store.effects().contains(&"Torch".to_string()));

    // Undo in the Textures tab never takes away sprites a map may use.
    let own = store.editor.master.as_ref().unwrap().entries.len() - 1;
    store.editor.selected_texture = Some(own);
    let before = store.editor.selected_cells();
    let added = store.editor.add_placed_cell(root, own).unwrap();
    store.editor.record_cells(before.clone(), false);
    assert_eq!(added, before.unwrap().1.len(), "freed indexes are not used again");
    store.editor.undo_cells();
    assert_eq!(store.editor.selected_cells().unwrap().1.len(), added + 1);

    let key = add_sprite(&mut store, "placed", &solid(20, 20)).unwrap();
    store.editor.flush_to_working().unwrap();
    let (_, defs) = crate::catalog::load_texture_catalog(root).unwrap();
    let master = sas_parser::xtexture::MasterTextures::load_from_path(
        &crate::assets::working_root().join(crate::assets::MASTER_REL),
        &defs,
    )
    .unwrap();
    let saved = crate::map_editor_sas2::sheets_from_master(&master, &defs);
    assert_eq!(saved.get(&key.0).unwrap().kind, MAP_SHEET);

    let camp = root.join(crate::custom_map_sas2::MAP_DIR).join("camp.zax");
    let mut map = read_map_file(Game::Sas2, &camp, &saved).unwrap();
    place(&store, &mut map, &key);
    let maps = crate::custom_map_sas2::working_dir();
    std::fs::create_dir_all(&maps).unwrap();
    std::fs::write(maps.join("camp.zax"), crate::map_editor_sas2::write_map(&map).unwrap()).unwrap();
    let reopened = read_map_file(Game::Sas2, &maps.join("camp.zax"), &saved).unwrap();
    assert_eq!(usage(&reopened)[&key], 1);
    assert_eq!(saved_maps_using(&store, &key, None).unwrap(), ["camp"]);
    finish(&dir);
}

/// The missing sprite warning must stay quiet on the game's own maps.
#[test]
fn installed_sas1_maps_only_use_sprites_that_exist() {
    let root = Path::new(SAS1);
    if !root.exists() {
        eprintln!("Skipped, the game is not installed");
        return;
    }
    let sheets = TextureSheetCatalog::load(&root.join("texturesheet/data/master.zcm")).unwrap();
    for variant in ["enhanced", "classic"] {
        let path = root.join("map/data").join(variant).join(MAP_FILE);
        let mut map = read_map_file(Game::Sas1, &path, &sheets).unwrap();
        let issues = crate::map_editor::validate_map(Game::Sas1, &map, Some(&sheets), &HashSet::new());
        assert!(issues.is_empty(), "{variant}: {issues:?}");
        map.layers[7][0].texture = "gone".into();
        let issues = crate::map_editor::validate_map(Game::Sas1, &map, Some(&sheets), &HashSet::new());
        assert!(issues.iter().any(|issue| issue.message.contains("gone")), "{variant}");
    }
}

/// Give a copy of a game folder one edited sprite per sheet (green) and new sprites all over its first map (magenta and copied torches), to look at in the game.
/// Set `MAP_SPRITES_GAME` to the copy.
#[test]
#[ignore = "writes to a copy of the game"]
fn write_a_visible_example_into_a_game_copy() {
    let root = PathBuf::from(std::env::var("MAP_SPRITES_GAME").unwrap());
    let dir = temp_working_root("example");
    let sas1 = root.join("Salt.exe").exists();
    let config = root.join("BepInEx/config").join(if sas1 { "amione.SaS1Resalter" } else { "amione.SaS2Resalter" });
    if sas1 {
        let mut state = Sas1State::default();
        state.load(&root, false).unwrap();
        let relative = Path::new("map/data/enhanced").join(MAP_FILE);
        let map = example_map(&mut state, &root.join(&relative));
        state.flush_sheets_to_working().unwrap();
        let path = crate::assets::working_root_for(Game::Sas1).join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, map.to_bytes().unwrap()).unwrap();
        crate::assets::copy_dir_all(&crate::assets::working_root_for(Game::Sas1), &config).unwrap();
    } else {
        let (mut editor, mut map_tab) = (TextureEditor::default(), MapTabSas2::default());
        map_tab.ensure_sheets(&mut editor, &root, true);
        let mut store = Sas2Sprites {
            root: &root,
            editor: &mut editor,
            map: &mut map_tab,
        };
        let map = example_map(&mut store, &root.join(crate::custom_map_sas2::MAP_DIR).join("camp.zax"));
        store.editor.flush_to_working().unwrap();
        let maps = crate::custom_map_sas2::working_dir();
        std::fs::create_dir_all(&maps).unwrap();
        std::fs::write(maps.join("camp.zax"), crate::map_editor_sas2::write_map(&map).unwrap()).unwrap();
        crate::assets::copy_dir_all(&crate::assets::working_root(), &config).unwrap();
    }
    finish(&dir);
}

fn example_map(store: &mut dyn SpriteStore, path: &Path) -> Sas1Map {
    let game = store.game();
    let mut map = read_map_file(game, path, store.sheets()).unwrap();
    let mut most_used: HashMap<String, (usize, usize)> = HashMap::new();
    for ((sheet, index), count) in usage(&map) {
        let best = most_used.entry(sheet).or_default();
        if count > best.1 {
            *best = (index, count);
        }
    }
    let mut edited: Vec<SpriteKey> = most_used.into_iter().map(|(sheet, (index, _))| (sheet, index)).collect();
    if game == Game::Sas2 {
        // The barrels next to the player in the camp.
        edited.retain(|(sheet, _)| sheet != "camp");
        edited.push(("camp".into(), 2));
    }
    for key in edited {
        if game_use(game, store.sheets(), &key).is_none() {
            let old = sprite_image(store, &key).unwrap();
            let image = RgbaImage::from_pixel(old.width() + 8, old.height() + 8, Rgba([20, 220, 60, 255]));
            replace_image(store, &key, &image).unwrap();
        }
    }
    let new = add_sprite(store, "example", &RgbaImage::from_pixel(120, 120, Rgba([255, 0, 255, 255]))).unwrap();
    let width = map.x_units as f32 * sas_parser::sas1::map::CELL_WIDTH;
    let height = map.y_units as f32 * crate::map_editor::cell_height(game);
    // A copied torch checks that effects work on a new sheet.
    let torch = map_sheets(store.sheets())
        .flat_map(|sheet| (0..sheet.cells.len()).map(|index| (sheet.name.clone(), index)))
        .find(|key| {
            store.effect(&key.0, key.1).as_deref() == Some("Torch") && game_use(game, store.sheets(), key).is_none()
        })
        .unwrap();
    let torch = copy_sprite(store, &torch).unwrap();
    let segs = [&new, &torch].map(|key| {
        place(store, &mut map, key);
        map.layers[7].pop().unwrap()
    });
    // The mid and front layers of each view. SaS1 torches only burn on the mid ones.
    for layer in [5, 6, 15, 16] {
        for x in 1..(width / 500.0) as i32 {
            for y in 1..(height / 500.0) as i32 {
                for (seg, shift) in segs.iter().zip([0.0, 250.0]) {
                    let mut seg = seg.clone();
                    (seg.loc_x, seg.loc_y) = (x as f32 * 500.0 + shift, y as f32 * 500.0);
                    map.layers[layer].push(seg);
                }
            }
        }
    }
    map
}
