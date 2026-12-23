//! The items and monsters behind each built in Salt and Sacrifice projectile, from the game's spawn code.

use crate::projectile_rules::Builtin;
use crate::projectile_rules_sas2::BUILTINS;
use sas_parser::char_def::CharDef;
use sas_parser::loot_catalog::{LootCatalog, LootDef, LootFieldValue};
use sas_parser::monster_catalog::MonsterCatalog;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

/// Members of each built in projectile by its id, as catalog indices.
pub type Members = BTreeMap<&'static str, Vec<usize>>;

/// Rune field that picks what the rune does.
const RUNE_FORM: i32 = 1;

/// Projectile a rune starts, by its form and the element of the weapon that carries it.
/// Wave runes that fire a stream go through a source particle and are listed as the stream.
fn rune_particle(form: i32, element: i32) -> Option<i32> {
    Some(match (form, element) {
        (0 | 1, 5 | 14) => 33,
        (0 | 1, 6 | 18) => 110,
        (0 | 1, 10) => 22,
        (0 | 1, 11) => 100,
        (0 | 1, 12) => 88,
        (0 | 1, 37 | 39) => 30,
        (3, 0 | 37) => 22,
        (3, 6) => 33,
        (3, 16 | 18 | 20 | 54) => 30,
        (4, 1 | 13 | 42) => 23,
        (4, 14) => 26,
        (5, 5 | 12) => 26,
        (5, 9) => 33,
        (5, 15) => 30,
        (5, 18) => 23,
        (8, 0 | 18 | 28 | 54) => 26,
        (8, 3 | 9 | 15 | 19 | 39) => 23,
        (8, 4 | 37 | 38 | 40 | 41) => 88,
        (8, 5 | 13 | 14) => 30,
        (8, 8) => 22,
        (8, 10) => 100,
        (8, 11) => 33,
        (8, 16) => 110,
        (9, 0 | 7 | 14 | 17) => 23,
        (9, 4) => 30,
        (9, 5 | 6) => 88,
        (9, 11) => 26,
        (10, 6) => 23,
        (11, 14) => 88,
        (11, 19) => 26,
        (11, 39) => 33,
        (12, 1 | 11 | 19) => 30,
        (12, 20 | 38 | 42) => 33,
        (12, 55) => 110,
        _ => return None,
    })
}

/// Projectile an animation trigger of a monster fires, with the kind of a ranged shot.
fn trigger_shot(trigger: i32) -> Option<(i32, Option<i32>)> {
    Some(match trigger {
        13 | 78 => (22, None),
        14 => (30, None),
        15 => (33, None),
        17 => (26, None),
        18 => (23, None),
        65 => (88, None),
        66 => (106, None),
        92 => (100, None),
        97 => (110, None),
        46 => (55, None),
        50 => (71, None),
        59 | 60 => (82, None),
        26 => (17, Some(0)),
        41 => (17, Some(2)),
        51 => (17, Some(8)),
        58 => (17, Some(9)),
        77 => (17, Some(11)),
        _ => return None,
    })
}

fn builtin(player: bool, particle: i32, kind: Option<i32>) -> Option<&'static Builtin> {
    BUILTINS
        .iter()
        .find(|b| b.player == player && b.particle == particle && b.flags == kind)
}

fn weapon_element(weapon: &LootDef) -> i32 {
    weapon
        .flags
        .iter()
        .copied()
        .find(|flag| matches!(flag, 0..=20 | 28..=42 | 54..=55))
        .unwrap_or(-1)
}

/// Kind of shot a ranged weapon fires.
pub fn ranged_kind(sub_type: i32) -> Option<i32> {
    match sub_type {
        0 => Some(5),
        1 => Some(2),
        3 => Some(0),
        6 => Some(6),
        7 => Some(10),
        8 => Some(12),
        _ => None,
    }
}

fn add(members: &mut Members, group: Option<&'static Builtin>, index: usize) {
    if let Some(group) = group {
        let list = members.entry(group.id).or_default();
        if !list.contains(&index) {
            list.push(index);
        }
    }
}

/// Ranged weapons, throwables and the runes that weapons carry.
pub fn item_members(catalog: &LootCatalog) -> Members {
    let mut members = Members::new();
    let runes: HashMap<&str, (usize, i32)> = catalog
        .loot_defs
        .iter()
        .enumerate()
        .filter(|(_, def)| def.type_ == 7)
        .filter_map(|(index, def)| {
            let field = def.fields.iter().find(|field| field.id == RUNE_FORM)?;
            match field.value {
                LootFieldValue::Int(form) => Some((def.name.as_str(), (index, form))),
                _ => None,
            }
        })
        .collect();
    for (index, def) in catalog.loot_defs.iter().enumerate() {
        match def.type_ {
            1 => {
                let element = weapon_element(def);
                for slot in 0..crate::spell_weapons::WEAPON_MAGIC_SLOT_IDS.len() {
                    if let Some((rune, form)) = crate::spell_weapons::weapon_slot_spell(def, slot)
                        .and_then(|name| runes.get(name))
                        && let Some(particle) = rune_particle(*form, element)
                    {
                        add(&mut members, builtin(true, particle, None), *rune);
                    }
                }
            }
            2 => {
                if let Some(kind) = ranged_kind(def.sub_type) {
                    add(&mut members, builtin(true, 17, Some(kind)), index);
                }
            }
            3 if def.flags.contains(&5) => add(&mut members, builtin(true, 52, None), index),
            _ => {}
        }
    }
    members
}

/// Shot triggers used by the animations of a character.
fn triggers(def: &CharDef) -> HashSet<i32> {
    def.animations
        .iter()
        .flat_map(|animation| &animation.key_frames)
        .filter_map(|key| def.frames.get(usize::try_from(key.frame_ref).ok()?))
        .flat_map(|frame| &frame.parts)
        .filter(|part| part.idx >= 1000)
        .map(|part| part.idx - 1000)
        .collect()
}

/// Monsters and traps whose animations fire a projectile. Reads every character file, so keep the result.
/// Humanoid characters are left out, since they share one set of animations with the player.
pub fn monster_members(game: &Path, catalog: &MonsterCatalog) -> Members {
    let mut members = Members::new();
    let mut known: HashMap<&str, HashSet<i32>> = HashMap::new();
    for (index, monster) in catalog.monsters.iter().enumerate() {
        if !matches!(monster.type_, 1 | 4) {
            continue;
        }
        let used = known.entry(&monster.def).or_insert_with(|| {
            let file = game.join("Character/data").join(format!("{}.zsx", monster.def));
            CharDef::load_from_path(&file).map(|def| triggers(&def)).unwrap_or_default()
        });
        for (particle, kind) in used.iter().filter_map(|trigger| trigger_shot(*trigger)) {
            add(&mut members, builtin(false, particle, kind), index);
        }
    }
    members
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::loot_catalog::LootField;

    fn loot(name: &str, type_: i32, sub_type: i32, flags: &[i32], fields: Vec<(i32, LootFieldValue)>) -> LootDef {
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
            fields: fields
                .into_iter()
                .map(|(id, value)| LootField { id, data_type: 0, value })
                .collect(),
            flags: flags.to_vec(),
            token_loot: String::new(),
            token_cost: 0,
        }
    }

    #[test]
    fn a_rune_belongs_to_the_projectile_its_weapon_element_picks() {
        let rune = || LootFieldValue::String("burst".into());
        let catalog = LootCatalog {
            loot_defs: vec![
                loot("burst", 7, 0, &[], vec![(1, LootFieldValue::Int(8))]),
                loot("fire_sword", 1, 0, &[0], vec![(14, rune())]),
                loot("earth_sword", 1, 0, &[30, 4], vec![(15, rune())]),
                loot("ice_sword", 1, 0, &[13], vec![(14, rune()), (16, rune())]),
                loot("bow", 2, 3, &[2], Vec::new()),
                loot("firebomb", 3, 0, &[3, 5, 14], Vec::new()),
                loot("herb", 3, 0, &[1], Vec::new()),
            ],
            by_name: Default::default(),
            black_starstone_index: None,
            gray_starstone_index: None,
        };
        let members = item_members(&catalog);
        let expected: Members = [
            ("player:area", vec![0]),
            ("player:blast", vec![0]),
            ("player:arrow", vec![4]),
            ("player:bomb", vec![5]),
        ]
        .into();
        assert_eq!(members, expected);
    }

    #[test]
    fn every_listed_shot_has_a_built_in_projectile() {
        for form in 0..=12 {
            for element in -1..=60 {
                if let Some(particle) = rune_particle(form, element) {
                    assert!(builtin(true, particle, None).is_some(), "{form} {element}");
                }
            }
        }
        for (particle, kind) in (0..120).filter_map(trigger_shot) {
            assert!(builtin(false, particle, kind).is_some(), "{particle}");
        }
    }
}
