//! Built in Salt and Sacrifice projectiles, from the game's spawn code.
//!
//! `flags` is the particle's aux value, which picks the kind of a ranged shot. None matches every aux value, as for spells where it is the element.

use crate::projectile_members::ranged_kind;
use crate::projectile_rules::{
    Builtin, Catalog, Field, Icon, Pierce, ProjectilesFile, member_key,
};
use sas_parser::loot_catalog::LootDef;

pub const ELEMENTS: [&str; 6] = ["physical", "fire", "cold", "poison", "light", "dark"];

pub const SAS2: Catalog = Catalog {
    builtins: BUILTINS,
    elements: &ELEMENTS,
};

const RANGED: i32 = 17;
const BOMB: i32 = 52;

const fn entry(
    id: &'static str, icon: &'static str,
    name: &'static str,
    group: &'static str,
    player: bool,
    particle: i32,
    aux: Option<i32>,
    speed: f32,
    gravity: f32,
) -> Builtin {
    Builtin {
        id,
        name,
        group,
        player,
        particle,
        flags: aux,
        spawn_flags: match aux {
            Some(aux) => aux,
            None => 0,
        },
        layer: "normal",
        speed,
        gravity,
        icon: Icon::Item(icon),
        sas2: true,
    }
}

const fn shot(id: &'static str, icon: &'static str, name: &'static str, player: bool, aux: i32, gravity: f32) -> Builtin {
    let group = if player { "Weapon shots" } else { "Shots" };
    entry(id, icon, name, group, player, RANGED, Some(aux), 1600.0, gravity)
}

const fn spell(id: &'static str, icon: &'static str, name: &'static str, player: bool, particle: i32) -> Builtin {
    entry(id, icon, name, "Spells", player, particle, None, 500.0, 0.0)
}

pub const BUILTINS: &[Builtin] = &[
    shot("player:arrow", "arrow", "Bow arrows", true, 0, 1200.0),
    shot("player:bolt", "crossbow_simple", "Crossbow bolts", true, 2, 1200.0),
    shot("player:throwing_dagger", "throwing_dagger", "Throwing daggers", true, 5, 1200.0),
    shot("player:throwing_axe", "throwing_axe", "Throwing axes", true, 6, 2000.0),
    shot("player:channel", "channeler_sage", "Channeled shot", true, 10, 0.0),
    shot("player:runed_throw", "mech_thrown", "Runed throwing weapons", true, 12, 2000.0),
    entry("player:bomb", "firebomb", "Bombs", "Thrown items", true, BOMB, None, 1600.0, 2000.0),
    spell("player:blast", "magic_blast", "Blast spells", true, 30),
    spell("player:seeker", "magic_seekers", "Seeker spells", true, 33),
    spell("player:area", "elem_fungal_column", "Area spells", true, 26),
    spell("player:bomb_spell", "elem_terra_blast", "Bomb spells", true, 23),
    spell("player:column", "magic_column", "Column spells", true, 88),
    spell("player:nova", "elem_neuro_explosion", "Nova spells", true, 100),
    spell("player:meteor", "elem_pyro_column", "Meteor spells", true, 110),
    spell("player:laser", "elem_lumini_wave", "Laser spells", true, 106),
    spell("player:stream", "elem_dragon_blast", "Stream spells", true, 22),
    shot("enemy:arrow", "arrow", "Arrows", false, 0, 1200.0),
    shot("enemy:bolt", "crossbow_wood", "Crossbow bolts", false, 2, 1200.0),
    shot("enemy:heavy_arrow", "bow_simple", "Goatman and skeleton shots", false, 8, 1200.0),
    shot("enemy:dart", "dark_dagger", "Sackboy darts", false, 9, 1200.0),
    shot("enemy:blowgun", "venom_dagger", "Blowgun darts", false, 11, 1200.0),
    entry("enemy:magic_shot", "magic_orbs", "Magic shots", "Spells", false, 55, None, 1600.0, 0.0),
    entry("enemy:lobbed", "elem_pyro_explosion", "Lobbed spells", "Spells", false, 71, None, 1000.0, 2000.0),
    entry("enemy:potion", "poisonbomb", "Thrown potions", "Thrown items", false, 82, None, 1000.0, 2000.0),
    entry("enemy:breath", "elem_pyro_wave", "Breath", "Spells", false, 120, None, 50.0, 700.0),
    spell("enemy:blast", "magic_blast", "Blast spells", false, 30),
    spell("enemy:seeker", "magic_seekers", "Seeker spells", false, 33),
    spell("enemy:area", "elem_fungal_column", "Area spells", false, 26),
    spell("enemy:bomb_spell", "elem_terra_blast", "Bomb spells", false, 23),
    spell("enemy:column", "magic_column", "Column spells", false, 88),
    spell("enemy:nova", "elem_neuro_explosion", "Nova spells", false, 100),
    spell("enemy:meteor", "elem_pyro_column", "Meteor spells", false, 110),
    spell("enemy:laser", "elem_lumini_wave", "Laser spells", false, 106),
    spell("enemy:stream", "elem_dragon_blast", "Stream spells", false, 22),
];

/// Particles that only place a spell's hits.
fn places_hits(particle: i32) -> bool {
    matches!(particle, 22 | 23 | 26 | 30 | 33 | 88 | 100 | 106 | 110)
}

fn runed_throw(builtin: &Builtin) -> bool {
    builtin.particle == RANGED && builtin.flags == Some(12)
}

pub fn blocked(builtin: &Builtin, field: Field) -> Option<&'static str> {
    if places_hits(builtin.particle) {
        return match field {
            Field::Damage | Field::Element | Field::OnHit | Field::OnExpire => None,
            _ => Some("the spell places its own hits, which move on their own"),
        };
    }
    match field {
        Field::Gravity | Field::Lifetime | Field::Size | Field::Pierce if runed_throw(builtin) => {
            Some("it turns into a spell projectile on launch")
        }
        Field::Gravity if matches!(builtin.particle, 55 | 120) => {
            Some("the game picks its arc by element")
        }
        Field::Gravity if builtin.flags == Some(10) => Some("it flies straight"),
        _ => None,
    }
}

pub fn clone_blocked(builtin: &Builtin) -> Option<&'static str> {
    if runed_throw(builtin) {
        return Some("it takes its element from the equipped weapon");
    }
    (places_hits(builtin.particle) || matches!(builtin.particle, 55 | 71 | 120))
        .then_some("spells are customized in the Spells tab")
}

pub fn note(builtin: &Builtin) -> Option<&'static str> {
    if builtin.player && builtin.particle == RANGED {
        Some("With some elemental weapons the shot turns into a spell projectile, which keeps damage, element and size.")
    } else {
        None
    }
}

/// Elemental weapons whose shot turns into a spell projectile, which its projectile rule does not reach.
fn turns_into_spell(aux: i32, weapon: &LootDef) -> bool {
    let element = weapon.flags.iter().find(|flag| **flag <= 20);
    match (aux, element) {
        (0, Some(2)) | (2, Some(5)) | (10, Some(9 | 11 | 19)) | (12, _) => true,
        _ => false,
    }
}

/// The projectile whose own Pierce setting overrides the Pierce tab for this item. `shoots` is the item's custom projectile.
pub fn pierce_override(
    file: &ProjectilesFile,
    shoots: Option<&str>,
    item: &LootDef,
) -> Option<(String, Pierce)> {
    let (particle, aux) = match item.type_ {
        2 => (RANGED, ranged_kind(item.sub_type).unwrap_or(-1)),
        3 if item.flags.contains(&5) => (BOMB, 0),
        _ => return None,
    };
    let custom = shoots.and_then(|name| file.custom.get_key_value(name));
    let (name, pierce, particle, aux) = if let Some((name, custom)) = custom {
        (name.as_str(), custom.pierce, custom.particle, custom.spawn_flags.unwrap_or(0))
    } else {
        let builtin = BUILTINS.iter().find(|b| {
            b.player && b.particle == particle && b.flags.is_none_or(|flags| flags == aux)
        })?;
        let own = file.members.get(&member_key(builtin.id, &format!("item:{}", item.name)));
        let pierce = own
            .filter(|settings| !settings.pierce.is_follow())
            .or_else(|| file.projectiles.get(builtin.id))?
            .pierce;
        (builtin.name, pierce, particle, aux)
    };
    if pierce.is_follow() || (particle == RANGED && turns_into_spell(aux, item)) {
        return None;
    }
    Some((name.to_string(), pierce))
}

/// Every projectile with its own Pierce setting, as shown in the Pierce tab.
/// `title` names a source such as "item:bow".
pub fn pierce_overrides(file: &ProjectilesFile, title: impl Fn(&str) -> String) -> Vec<String> {
    let builtins = BUILTINS.iter().filter_map(|builtin| {
        let pierce = file.projectiles.get(builtin.id)?.pierce;
        let side = if builtin.player { "player" } else { "enemy" };
        (!pierce.is_follow()).then(|| format!("{} ({side}, {})", builtin.name, pierce.label(true)))
    });
    let custom = file.custom.iter().filter(|(_, settings)| !settings.pierce.is_follow());
    let members = file
        .members
        .values()
        .filter(|settings| !settings.pierce.is_follow())
        .map(|settings| format!("{} ({}, {})", title(&settings.source), settings.side, settings.pierce.label(true)));
    builtins
        .chain(members)
        .chain(custom.map(|(name, settings)| format!("{name} (custom, {})", settings.pierce.label(true))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loot(type_: i32, sub_type: i32, flags: &[i32]) -> LootDef {
        LootDef {
            id: 0,
            name: "item".into(),
            title: Vec::new(),
            description: Vec::new(),
            type_,
            sub_type,
            cost: 0.0,
            img: 0,
            alt_img: 0,
            texture: String::new(),
            fields: Vec::new(),
            flags: flags.to_vec(),
            token_loot: String::new(),
            token_cost: 0,
        }
    }

    #[test]
    fn pierce_overrides_follow_the_shot_an_item_fires() {
        let mut file = ProjectilesFile::default();
        let (bow, electro_bow) = (loot(2, 3, &[]), loot(2, 3, &[2]));
        let (bolt, rune) = (loot(2, 1, &[]), loot(7, 0, &[]));
        let bomb = loot(3, 0, &[3, 5, 14]);
        assert_eq!(pierce_override(&file, None, &bow), None);
        for (id, pierce) in [("player:arrow", Pierce::Never), ("player:bomb", Pierce::Pierce), ("enemy:arrow", Pierce::Pierce)] {
            let mut settings = SAS2.builtin(id).unwrap().settings();
            settings.pierce = pierce;
            file.projectiles.insert(id.into(), settings);
        }
        assert_eq!(pierce_override(&file, None, &bow), Some(("Bow arrows".into(), Pierce::Never)));
        assert_eq!(pierce_override(&file, None, &bomb), Some(("Bombs".into(), Pierce::Pierce)));
        // This bow's arrow becomes a spell projectile, which still uses the Pierce tab.
        assert_eq!(pierce_override(&file, None, &electro_bow), None);
        assert_eq!(pierce_override(&file, None, &bolt), None);
        assert_eq!(pierce_override(&file, None, &rune), None);

        // One bow can differ from all other bows.
        let mut own = SAS2.builtin("player:arrow").unwrap().member_settings("item:item");
        own.pierce = Pierce::Pierce;
        file.members.insert(member_key("player:arrow", "item:item"), own);
        assert_eq!(pierce_override(&file, None, &bow), Some(("Bow arrows".into(), Pierce::Pierce)));

        // A custom projectile replaces the shot, so its own setting counts.
        let mut custom = SAS2.builtin("player:bolt").unwrap().clone_settings(None);
        file.custom.insert("plain".into(), custom.clone());
        custom.pierce = Pierce::Pierce;
        file.custom.insert("lance".into(), custom);
        assert_eq!(pierce_override(&file, Some("plain"), &bow), None);
        assert_eq!(pierce_override(&file, Some("lance"), &electro_bow), Some(("lance".into(), Pierce::Pierce)));
        assert_eq!(
            pierce_overrides(&file, str::to_uppercase),
            ["Bow arrows (player, Never pierce)", "Bombs (player, Pierce)", "Arrows (enemy, Pierce)", "ITEM:ITEM (player, Pierce)", "lance (custom, Pierce)"]
        );
    }

    #[test]
    fn ids_are_unique_and_each_entry_matches_one_spawn() {
        for (index, a) in BUILTINS.iter().enumerate() {
            for b in &BUILTINS[index + 1..] {
                assert_ne!(a.id, b.id);
                assert!(
                    (a.player, a.particle, a.flags) != (b.player, b.particle, b.flags),
                    "{} and {}",
                    a.id,
                    b.id
                );
            }
        }
    }

    #[test]
    fn clones_keep_the_kind_of_their_shot() {
        let bolt = SAS2.builtin("player:bolt").unwrap().clone_settings(None);
        assert_eq!((bolt.particle, bolt.spawn_flags, bolt.base_speed), (17, Some(2), Some(1600.0)));
        assert!(SAS2.builtin("player:blast").unwrap().clone_blocked().is_some());
    }
}
