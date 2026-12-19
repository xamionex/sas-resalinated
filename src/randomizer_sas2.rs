//! Seeded Salt and Sacrifice item randomizer.
//!
//! Items trade places between the one time pickups of all maps, so the number of each item in the world is unchanged.
//! The item lines that move are `drop` lines of entities with a `flag` line:
//! - Doors, switches and lifts use `drop` for the part they move. Those names are not items, so they stay.
//! - Keys, tomes and traversal tools stay, because they open the way forward.
//! - A pickup that several maps or entities share by its flag gets the same item everywhere.

use crate::custom_map_sas2::{MAP_DIR, map_names};
use crate::randomizer::{RandomizerSettings, Rng};
use sas_parser::loot_catalog::LootCatalog;
use sas_parser::map::MapData;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Names of the maps written by Apply, so a map from elsewhere is never replaced or removed.
const WRITTEN_FILE: &str = "applied_maps.json";

const TYPE_CONSUMABLE: i32 = 3;
const SUBTYPE_TOOL: i32 = 2;
const TYPE_KEY: i32 = 5;

/// Stream of the random numbers, so items do not follow another shuffle with the same seed.
const ITEM_STREAM: u64 = 1;

fn movable_items(loot: &LootCatalog) -> HashSet<&str> {
    loot.loot_defs
        .iter()
        .filter(|def| def.type_ != TYPE_KEY && (def.type_, def.sub_type) != (TYPE_CONSUMABLE, SUBTYPE_TOOL))
        .map(|def| def.name.as_str())
        .collect()
}

/// Shuffle the items of all `maps` in place. The order of the maps is part of the result.
pub fn shuffle_items(maps: &mut [MapData], loot: &LootCatalog, seed: u32) {
    type Key = (String, usize, String);
    let movable = movable_items(loot);
    let mut slots: Vec<(usize, usize, usize, Key)> = Vec::new();
    let mut keys: Vec<Key> = Vec::new();
    let mut seen: HashSet<Key> = HashSet::new();
    for (map_index, map) in maps.iter().enumerate() {
        for (entity_index, entity) in map.entities.iter().enumerate() {
            let lines = || entity.str_flag.split('\n').map(|line| line.trim_end_matches('\r'));
            let Some(flag) = lines().find_map(|line| line.strip_prefix("flag ")) else {
                continue;
            };
            let mut ordinal = 0;
            for (line_index, line) in lines().enumerate() {
                let Some(item) = line.strip_prefix("drop ") else {
                    continue;
                };
                if !movable.contains(item.split('/').next().unwrap_or(item).trim()) {
                    continue;
                }
                let key = (flag.to_string(), ordinal, item.to_string());
                ordinal += 1;
                if seen.insert(key.clone()) {
                    keys.push(key.clone());
                }
                slots.push((map_index, entity_index, line_index, key));
            }
        }
    }

    let mut pool: Vec<String> = keys.iter().map(|key| key.2.clone()).collect();
    Rng::new(seed, ITEM_STREAM).shuffle(&mut pool);
    let assigned: HashMap<Key, String> = keys.into_iter().zip(pool).collect();
    for (map_index, entity_index, line_index, key) in slots {
        let text = &mut maps[map_index].entities[entity_index].str_flag;
        let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let end = if lines[line_index].ends_with('\r') { "\r" } else { "" };
        lines[line_index] = format!("drop {}{end}", assigned[&key]);
        *text = lines.join("\n");
    }
}

/// Remove the maps of an earlier Apply. Maps from elsewhere stay.
fn remove_written(written_path: &Path, output_dir: &Path) -> Result<(), String> {
    let Ok(data) = fs::read(written_path) else {
        return Ok(());
    };
    let names: Vec<String> = serde_json::from_slice(&data)
        .map_err(|error| format!("{}: {error}", written_path.display()))?;
    for name in names.iter().filter(|name| !name.contains(['/', '\\'])) {
        let path = output_dir.join(name);
        if path.exists() {
            fs::remove_file(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        }
    }
    fs::remove_file(written_path).map_err(|error| error.to_string())
}

/// Write the custom maps below the loader folder, shuffled together with the game maps when the randomizer is on. Maps of an earlier Apply are removed first.
pub fn write_maps(
    game_root: &Path,
    loader_root: &Path,
    loot: &LootCatalog,
    settings: Option<&RandomizerSettings>,
    custom: &BTreeMap<String, PathBuf>,
) -> Result<(), String> {
    let written_path = loader_root.join(WRITTEN_FILE);
    let output_dir = loader_root.join(MAP_DIR);
    remove_written(&written_path, &output_dir)?;
    let settings = settings.filter(|settings| settings.items);
    if settings.is_none() && custom.is_empty() {
        return Ok(());
    }

    let (master, flag_defs) = crate::catalog::load_texture_catalog(game_root)?;
    let input_dir = game_root.join(MAP_DIR);
    let mut names: Vec<String> = custom.keys().cloned().collect();
    if settings.is_some() {
        names.extend(map_names(&input_dir));
    }
    // The order is part of the shuffle, and the result has to be the same for everyone online.
    names.sort();
    names.dedup();
    let mut maps = Vec::new();
    for name in &names {
        if output_dir.join(name).exists() {
            return Err(format!("{name} already has an override in {}, remove it first", output_dir.display()));
        }
        let path = custom.get(name).cloned().unwrap_or_else(|| input_dir.join(name));
        let data = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        maps.push(
            MapData::load_from_bytes(&data, &master, &flag_defs)
                .map_err(|error| format!("{}: {error}", path.display()))?,
        );
    }
    let before: Vec<Vec<String>> = maps.iter().map(entity_texts).collect();
    if let Some(settings) = settings {
        shuffle_items(&mut maps, loot, settings.seed);
    }

    fs::create_dir_all(&output_dir).map_err(|error| error.to_string())?;
    let written: Vec<usize> = (0..maps.len())
        .filter(|&i| custom.contains_key(&names[i]) || entity_texts(&maps[i]) != before[i])
        .collect();
    let written_names: Vec<&String> = written.iter().map(|&i| &names[i]).collect();
    let list = serde_json::to_vec_pretty(&written_names).map_err(|error| error.to_string())?;
    // Written first, so a failure below still lets the next Apply clean up.
    fs::write(&written_path, list).map_err(|error| error.to_string())?;
    for index in written {
        let bytes = maps[index].to_bytes().map_err(|error| format!("{}: {error}", names[index]))?;
        let path = output_dir.join(&names[index]);
        fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}

fn entity_texts(map: &MapData) -> Vec<String> {
    map.entities.iter().map(|entity| entity.str_flag.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::loot_catalog::LootDef;
    use sas_parser::map::MapEntity;

    fn item(name: &str, type_: i32, sub_type: i32) -> LootDef {
        LootDef {
            id: 0,
            name: name.into(),
            title: Vec::new(),
            description: Vec::new(),
            type_,
            sub_type,
            cost: 0.0,
            img: 0,
            alt_img: 0,
            texture: String::new(),
            fields: Vec::new(),
            flags: Vec::new(),
            token_loot: String::new(),
            token_cost: 0,
        }
    }

    fn map(texts: &[&str]) -> MapData {
        let entity = |text: &&str| MapEntity {
            idx: 0,
            loc: (0.0, 0.0),
            int_flag: 0,
            texture: "sack".into(),
            str_flag: text.to_string(),
        };
        MapData { entities: texts.iter().map(entity).collect(), ..Default::default() }
    }

    fn drops(maps: &[MapData]) -> Vec<String> {
        let mut all: Vec<String> = maps
            .iter()
            .flat_map(entity_texts)
            .flat_map(|text| text.split("\r\n").map(str::to_string).collect::<Vec<_>>())
            .filter(|line| line.starts_with("drop "))
            .collect();
        all.sort();
        all
    }

    #[test]
    fn only_items_of_one_time_pickups_move_and_none_are_lost() {
        let mut loot = LootCatalog {
            loot_defs: vec![item("hook", 3, 2), item("key", 5, 0)],
            by_name: Default::default(),
            black_starstone_index: None,
            gray_starstone_index: None,
        };
        let names: Vec<String> = (0..20).map(|i| format!("item{i}")).collect();
        loot.loot_defs.extend(names.iter().map(|name| item(name, 4, 0)));
        let texts: Vec<String> = names.iter().map(|n| format!("flag f_{n}\r\ndrop {n}/3\r\nuptier 2")).collect();
        let mut texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let fixed = ["flag a\r\ndrop key", "drop hook\r\nflag b", "drop item1", "flag c\r\ndrop some_door"];
        texts.extend(fixed);
        let original = vec![map(&texts), map(&[texts[4]])];

        let mut first = original.clone();
        shuffle_items(&mut first, &loot, 7);
        let mut second = original.clone();
        shuffle_items(&mut second, &loot, 7);
        assert_eq!(entity_texts(&first[0]), entity_texts(&second[0]));
        assert_ne!(entity_texts(&first[0]), entity_texts(&original[0]));
        assert_eq!(drops(&first[..1]), drops(&original[..1]));
        assert_eq!(entity_texts(&first[0])[20..], fixed);
        // The pickup both maps share.
        assert_eq!(first[0].entities[4].str_flag, first[1].entities[0].str_flag);
        assert!(first[0].entities[0].str_flag.ends_with("\r\nuptier 2"));
    }
}
