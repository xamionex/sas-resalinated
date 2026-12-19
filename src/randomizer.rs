//! Seeded Salt and Sanctuary randomizer for items, normal enemies and bosses.
//!
//! A preset stores only the seed and toggles in `randomizer.json`.
//! Apply generates map overrides from the merged preset maps (or the game maps), so the loader needs nothing beyond its existing file override.
//! Output depends only on the settings, the input map and the loot and monster catalogs.
//!
//! Entities are never added, removed, reordered or moved, only their contents are permuted.
//! Because of that every `flag` stays with its location, and the number of each item and monster in the world is unchanged.
//!
//! Item rules, the item lines that move are `chest` and `drop` lines:
//! - The entity must have a `flag` line, so one time pickups stay one time and repeatable drops are untouched.
//! - Entities with a `boss` line keep all of their drops, which includes boss keys and dice.
//! - Items of the key category, `key_*`, `rune_*` and `dice_*` items and items unknown to the loot catalog stay where they are.
//!
//! Normal enemy rules, the whole monster (catalog index, name and `deadin` flag) moves:
//! - The entity has no script lines other than `deadin`, which skips anything tied to flags, drops, dialog, switches or traps.
//! - The entity is not referenced by any map sequence.
//! - The monster has the catalog type "Monster", which skips NPCs, chests, traps, critters and mimics.
//! - Bosses and the names in [`EXCLUDED_ENEMIES`] stay (Sailors for the scripted boat fight, `blue_blob` FrostGel, guardians and other special spawns).
//! - Monsters only trade places with others of the same movement (ground, flying, perched), size (giant or not) and, optionally, difficulty tier.
//!
//! Boss rules, only the catalog index and name move, so the boss flag and drops stay with the arena:
//! - Only the bosses in [`BOSS_POOL`] move.
//!   Every other boss is stationary, bound to its arena terrain, part of a multi boss fight or part of a scripted or story sequence.
//! - Bosses only trade places with others of the same arena size, floating state and, optionally, early or late tier.
//!
//! The game does not rescale a moved monster's health, damage or salt, which is why difficulty tiers are kept by default.

use sas_parser::sas1::catalog::{LootCatalog, MonsterCatalog, MonsterDef};
use sas_parser::sas1::map::{ENTITY_LAYER, Sas1Map};
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

/// Preset sidecar and loader config file name.
pub const RANDOMIZER_FILE: &str = "randomizer.json";

/// Loot category index of `keys.sjson` items.
const KEY_CATEGORY: usize = 6;

/// `MonsterDef::monster_type` of regular monsters.
const TYPE_MONSTER: i32 = 1;

/// Monsters that never move, following the game's own randomizer and the Desalinated patch notes.
pub const EXCLUDED_ENEMIES: [&str; 18] = [
    "betus",
    "blue_blob",
    "deadlord",
    "gasface",
    "guardian",
    "guardian_cleric",
    "guardian_gen",
    "guardmage",
    "guardmage_cleric",
    "headhorse",
    "hero",
    "leviathan",
    "salad",
    "sailor",
    "saltbat",
    "squidmimic",
    "tortured",
    "unicorn",
];

/// Movable bosses as (name, arena size, tier), with sizes and tiers from the game's `RandomizerMgr`.
pub const BOSS_POOL: [(&str, u8, u8); 15] = [
    ("alchemist", 1, 1),
    ("broken", 1, 3),
    ("dread", 1, 0),
    ("gasbag", 1, 2),
    ("pirate", 1, 2),
    ("cutqueen", 2, 1),
    ("fauxjester", 2, 1),
    ("mummy", 2, 3),
    ("bull", 3, 1),
    ("butterfly", 3, 3),
    ("clay", 3, 3),
    ("cloak", 3, 2),
    ("hippogriff", 3, 3),
    ("lakewitch", 3, 3),
    ("squiddragon", 3, 3),
];

/// Bosses that stay in their own arena.
const FIXED_BOSSES: [&str; 11] = [
    "deadjudge",
    "deadking",
    "deadknight",
    "dragon",
    "inquisitor",
    "monster",
    "monsterwitch",
    "nameless",
    "ruinaxe",
    "ruinghost",
    "torturetree",
];

/// Enemies that start on walls or ceilings.
const PERCHED_ENEMIES: [&str; 5] = ["blob", "fiend", "spider", "spider_blue", "split"];

const TIER_2: &str = "angler bandages bluewraith cult eyeball gaoler gold_archer golem greenspider \
    hangman hookman horsehead imp knight nightmare ogre phantasm skeleton skeleton_archer \
    skeleton_tribe skull sorceror spider spider_blue split torturer torturer_bow witch";
const TIER_3: &str = "arms birdy bluetroll crab cryptkeeper doll eyescorpion horseknight horseman \
    knight_axe lich littlecorn piranha saltknight squidface stonesoul troll";

fn enabled_by_default() -> bool {
    true
}

fn schema_version() -> u32 {
    1
}

/// Contents of `randomizer.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RandomizerSettings {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub seed: u32,
    #[serde(default)]
    pub items: bool,
    #[serde(default)]
    pub enemies: bool,
    #[serde(default)]
    pub bosses: bool,
    /// Keep monsters and bosses within their difficulty tier.
    #[serde(default = "enabled_by_default")]
    pub keep_tiers: bool,
}

impl Default for RandomizerSettings {
    fn default() -> Self {
        Self {
            schema_version: schema_version(),
            seed: 0,
            items: false,
            enemies: false,
            bosses: false,
            keep_tiers: true,
        }
    }
}

impl RandomizerSettings {
    pub fn is_enabled(&self) -> bool {
        self.items || self.enemies || self.bosses
    }

    pub fn from_value(value: &serde_json::Value) -> Result<Self, String> {
        let settings: Self = serde_json::from_value(value.clone())
            .map_err(|error| format!("Invalid {RANDOMIZER_FILE}: {error}"))?;
        if settings.schema_version > schema_version() {
            return Err(format!(
                "{RANDOMIZER_FILE} schema_version {} is newer than this editor supports",
                settings.schema_version
            ));
        }
        Ok(settings)
    }
}

/// SplitMix64, kept local so a seed gives the same world with every build.
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u32, stream: u64) -> Self {
        Self(u64::from(seed) ^ (stream << 32))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub(crate) fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, (self.next() % (i as u64 + 1)) as usize);
        }
    }
}

fn lines(str_flag: &str) -> impl Iterator<Item = &str> {
    str_flag.split('\n').map(str::trim)
}

fn is_boss_entity(str_flag: &str) -> bool {
    lines(str_flag).any(|line| line.starts_with("boss "))
}

/// The item part of a `chest` or `drop` line, for example `arrow/50`.
fn item_of(line: &str) -> Option<(&'static str, &str)> {
    ["chest ", "drop "]
        .into_iter()
        .find_map(|verb| line.strip_prefix(verb).map(|item| (verb, item)))
}

fn shuffle_items(map: &mut Sas1Map, loot: &LootCatalog, seed: u32) {
    let movable: HashSet<&str> = loot
        .categories
        .iter()
        .enumerate()
        .filter(|(category, _)| *category != KEY_CATEGORY)
        .flat_map(|(_, category)| category.items.iter().map(|item| item.name.as_str()))
        .filter(|name| {
            !["key_", "rune_", "dice_"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
        })
        .collect();

    let mut slots = Vec::new();
    let mut pool = Vec::new();
    for (entity_index, entity) in map.entities.iter().enumerate() {
        if is_boss_entity(&entity.str_flag)
            || !lines(&entity.str_flag).any(|line| line.starts_with("flag "))
        {
            continue;
        }
        for (line_index, line) in entity.str_flag.split("\r\n").enumerate() {
            let Some((verb, item)) = item_of(line) else {
                continue;
            };
            let name = item.split('/').next().unwrap_or(item).trim();
            if movable.contains(name) {
                slots.push((entity_index, line_index, verb));
                pool.push(item.to_string());
            }
        }
    }

    Rng::new(seed, 1).shuffle(&mut pool);
    for ((entity_index, line_index, verb), item) in slots.into_iter().zip(pool) {
        let str_flag = &mut map.entities[entity_index].str_flag;
        let mut parts: Vec<String> = str_flag.split("\r\n").map(str::to_string).collect();
        parts[line_index] = format!("{verb}{item}");
        *str_flag = parts.join("\r\n");
    }
}

fn enemy_tier(name: &str) -> u8 {
    if TIER_3.split_whitespace().any(|entry| entry == name) {
        3
    } else if TIER_2.split_whitespace().any(|entry| entry == name) {
        2
    } else {
        1
    }
}

/// Entities whose transforms a map sequence records.
fn sequenced_entities(map: &Sas1Map) -> HashSet<usize> {
    map.sequences
        .iter()
        .flat_map(|sequence| &sequence.states)
        .filter_map(|state| state.layers.get(ENTITY_LAYER).and_then(Option::as_ref))
        .flatten()
        .filter_map(|seg| usize::try_from(seg.id).ok())
        .collect()
}

fn shuffle_enemies(
    map: &mut Sas1Map,
    monsters: &BTreeMap<&str, &MonsterDef>,
    settings: &RandomizerSettings,
) {
    let sequenced = sequenced_entities(map);
    let mut groups: BTreeMap<(u8, bool, u8), Vec<usize>> = BTreeMap::new();
    for (index, entity) in map.entities.iter().enumerate() {
        let name = entity.texture.as_str();
        let Some(def) = monsters.get(name) else {
            continue;
        };
        if def.monster_type != TYPE_MONSTER
            || sequenced.contains(&index)
            || EXCLUDED_ENEMIES.contains(&name)
            || FIXED_BOSSES.contains(&name)
            || BOSS_POOL.iter().any(|boss| boss.0 == name)
            || !lines(&entity.str_flag).all(|line| line.is_empty() || line == "deadin")
        {
            continue;
        }
        let movement = if def.hover {
            1
        } else if PERCHED_ENEMIES.contains(&name) {
            2
        } else {
            0
        };
        let tier = if settings.keep_tiers {
            enemy_tier(name)
        } else {
            0
        };
        groups
            .entry((movement, def.giant, tier))
            .or_default()
            .push(index);
    }

    let mut rng = Rng::new(settings.seed, 2);
    for indices in groups.values() {
        let mut pool: Vec<(i32, String, String)> = indices
            .iter()
            .map(|&index| {
                let entity = &map.entities[index];
                (entity.idx, entity.texture.clone(), entity.str_flag.clone())
            })
            .collect();
        rng.shuffle(&mut pool);
        for (&index, (idx, texture, str_flag)) in indices.iter().zip(pool) {
            let entity = &mut map.entities[index];
            entity.idx = idx;
            entity.texture = texture;
            entity.str_flag = str_flag;
        }
    }
}

fn shuffle_bosses(
    map: &mut Sas1Map,
    monsters: &BTreeMap<&str, &MonsterDef>,
    settings: &RandomizerSettings,
) {
    let mut groups: BTreeMap<(u8, bool, bool), Vec<usize>> = BTreeMap::new();
    for (index, entity) in map.entities.iter().enumerate() {
        let name = entity.texture.as_str();
        let (Some(&(_, size, tier)), Some(def)) = (
            BOSS_POOL.iter().find(|boss| boss.0 == name),
            monsters.get(name),
        ) else {
            continue;
        };
        if !is_boss_entity(&entity.str_flag) {
            continue;
        }
        let late = settings.keep_tiers && tier >= 2;
        groups
            .entry((size, def.hover, late))
            .or_default()
            .push(index);
    }

    let mut rng = Rng::new(settings.seed, 3);
    for indices in groups.values() {
        let mut pool: Vec<(i32, String)> = indices
            .iter()
            .map(|&index| (map.entities[index].idx, map.entities[index].texture.clone()))
            .collect();
        rng.shuffle(&mut pool);
        for (&index, (idx, texture)) in indices.iter().zip(pool) {
            map.entities[index].idx = idx;
            map.entities[index].texture = texture;
        }
    }
}

/// Apply the enabled parts of the randomizer to a map in place.
pub fn randomize(
    map: &mut Sas1Map,
    loot: &LootCatalog,
    monsters: &MonsterCatalog,
    settings: &RandomizerSettings,
) {
    let monsters: BTreeMap<&str, &MonsterDef> = monsters
        .monsters
        .iter()
        .map(|def| (def.name.as_str(), def))
        .collect();
    if settings.items {
        shuffle_items(map, loot, settings.seed);
    }
    if settings.enemies {
        shuffle_enemies(map, &monsters, settings);
    }
    if settings.bosses {
        shuffle_bosses(map, &monsters, settings);
    }
}

/// Write randomized map overrides for both game modes under the loader root.
/// A map that the presets already deployed there is the input, otherwise the game map is.
/// The caller must clear the loader map folder first so an earlier result is never shuffled again.
pub fn write_randomized_maps(
    game_root: &Path,
    loader_root: &Path,
    loot: &LootCatalog,
    monsters: &MonsterCatalog,
    settings: &RandomizerSettings,
) -> Result<(), String> {
    if !settings.is_enabled() {
        return Ok(());
    }
    let sheets_rel = Path::new("texturesheet/data/master.zcm");
    let mut sheets_path = loader_root.join(sheets_rel);
    if !sheets_path.exists() {
        sheets_path = game_root.join(sheets_rel);
    }
    let sheets = TextureSheetCatalog::load(&sheets_path)
        .map_err(|error| format!("{}: {error}", sheets_path.display()))?;

    let mut written = 0;
    for classic in [false, true] {
        let relative = Path::new("map/data")
            .join(crate::sas1_resalinated::variant_name(classic))
            .join(crate::map_editor::MAP_FILE);
        let output = loader_root.join(&relative);
        let input = if output.exists() {
            output.clone()
        } else {
            game_root.join(&relative)
        };
        if !input.exists() {
            continue;
        }
        let mut map = Sas1Map::load(&input, &sheets)
            .map_err(|error| format!("{}: {error}", input.display()))?;
        randomize(&mut map, loot, monsters, settings);
        let bytes = map.to_bytes().map_err(|error| error.to_string())?;
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&output, bytes).map_err(|error| format!("{}: {error}", output.display()))?;
        written += 1;
    }
    if written == 0 {
        return Err("No game map found to randomize".into());
    }
    Ok(())
}

#[cfg(test)]
#[path = "randomizer_tests.rs"]
mod tests;
