//! The "Dreamers Vision" base: the Dreamers Vision demo mod by Zephyrus Greene, ported from Desalinated with permission.
//!
//! Every change is written to a field the editor shows: item numbers and custom items go to the loot catalog, affixes and special item behaviour to `item_ext.json`, and game rules to the two rules files.
//! Numbers are in the game's own units. Desalinated multiplies weapon scaling by 1.25 on import, so its thresholds and values are divided by 1.25 here.

use sas_parser::sas1::catalog::{LootCatalog, LootDef, UpgradePath, value_count};
use sas_parser::sidecars::{AffixDef, CharacterSheetFile, GlobalsFile, ItemExt, ItemExtFile};
use serde_json::{Value, json};

const WEAPON: usize = 0;
const SHIELD: usize = 1;
const ARMOR: usize = 2;

const SPEAR_TYPES: [i32; 4] = [4, 5, 13, 23];
const GREAT_TYPES: [i32; 4] = [6, 7, 12, 17];
const BOW_TYPE: i32 = 8;

/// Indices into a weapon's values.
const ATTACK: usize = 0;
const STRENGTH: usize = 1;
const DEXTERITY: usize = 2;
const WISDOM: usize = 3;
const MAGIC: usize = 4;
const CLASS_RANK: usize = 5;
const ELEMENT_SHARE: usize = 7;
const ELEMENT_SCALING: usize = 9;
const SWOOSH: std::ops::Range<usize> = 10..25;

const FLAG_LIGHTNING: i32 = 2;
const SPECIAL_BLUNT: i32 = 11;

pub struct Rules {
    pub item_ext: ItemExtFile,
    pub globals: GlobalsFile,
    pub character_sheet: CharacterSheetFile,
}

fn globals() -> GlobalsFile {
    let mut file = GlobalsFile::default();
    for (group, values) in [
        (
            "staggerMonsterRules",
            json!({
                "Stagger_EnemyPoiseBreakResetRatio": 3.0,
                "Stagger_EnemyKnockbackRatio": 1.0,
                "Stagger_EnemyDurationRatio": 2.0,
            }),
        ),
        (
            "arcaneDamageRules",
            json!({
                "ArcaneAddFatigueRatio": 0.05,
                "ArcaneBurstDamRatio": 0.75,
                "ArcaneDotRatio": 0.25,
                "ArcaneDotDuration": 1.0,
            }),
        ),
        (
            "poisonDamageRules",
            json!({
                "PoisonBaseBuildup_Val": 4.0,
                "PoisonDotRatio_Val": 1.0,
                "PoisonDuration_Val": 10.0,
            }),
        ),
        ("defenseRules", json!({ "ArmorPoiseDivisor": 30.0 })),
        (
            "damageRules",
            json!({ "UseEnemyDamageVariance": true, "EnemyAtkVariance_Val": 0.05 }),
        ),
    ] {
        file.groups.insert(group.into(), values);
    }
    file
}

fn character_sheet() -> CharacterSheetFile {
    let mut file = CharacterSheetFile::default();
    for (group, values) in [
        (
            "stagger",
            json!({
                "Stagger_DurationRatio": 1.0,
                "Stagger_KnockbackRatio": 1.0,
                "Stagger_BigHitPoiseRatio": 0.0,
                "Stagger_BigHitWeightRatio": 1.0 / 180.0,
            }),
        ),
        ("stamina", json!({ "Regen_PauseFactor": 0.67 })),
        (
            "chargeAttacks",
            json!({
                "Melee_DamageRatio": 1.5,
                "Melee_StaminaRatio": 2.0,
                "Bow_BowsUseChargeup": true,
                "Bow_ArrowDistanceRatio": 1.5,
                "Bow_BowAimDurationRatio": 1.5,
                "Bow_DamageRatio": 2.0,
            }),
        ),
        ("charStats", json!({ "maxLevel": 600 })),
        (
            "blockRules",
            json!({
                "BlockIsDirectional": true,
                "BlockDamageAbsorbedByStamina": true,
                "ArmorBenefitsBlock": false,
                "ShieldAddsDefense": true,
                "BlockStaminaRegenPause": 2.0,
                "BlockBaseStaminaCost": 20.0,
                "BlockStaminaDamageOverflowRatio": 0.5,
            }),
        ),
        // Desalinated's split dual scaling also turns off the two handed strength boost.
        (
            "items",
            json!({ "InactiveLoadoutCostsEquipLoad": true, "DisableTwohandStrengthBoost": true }),
        ),
        ("scalingRules", json!({ "CustomDualStatsOn": true })),
    ] {
        file.groups.insert(group.into(), values);
    }
    file
}

fn affix(eid: &str, value: &str) -> AffixDef {
    timed_affix(eid, value, "0", "0")
}

fn timed_affix(eid: &str, value: &str, duration: &str, property: &str) -> AffixDef {
    AffixDef {
        eid: eid.into(),
        value: value.into(),
        duration: duration.into(),
        property: property.into(),
    }
}

fn entry<'a>(ext: &'a mut ItemExtFile, name: &str) -> &'a mut ItemExt {
    ext.items.entry(name.into()).or_default()
}

fn set_value(item: &mut LootDef, index: usize, value: f32) {
    if let Some(slot) = item.values.get_mut(index) {
        *slot = value;
    }
}

fn find(loot: &LootCatalog, category: usize, name: &str) -> Option<LootDef> {
    loot.categories
        .get(category)?
        .items
        .iter()
        .find(|item| item.name == name)
        .cloned()
}

fn renamed(mut item: LootDef, name: &str, title: &str, desc: &str) -> LootDef {
    item.name = name.into();
    item.title.iter_mut().for_each(|text| *text = title.into());
    item.desc.iter_mut().for_each(|text| *text = desc.into());
    item
}

fn add_gunblade(loot: &mut LootCatalog, ext: &mut ItemExtFile) {
    let (Some(sword), Some(pistol)) = (
        find(loot, WEAPON, "sword_gun"),
        find(loot, WEAPON, "gun_flintlock"),
    ) else {
        return;
    };

    let mut pistol = pistol;
    pistol.name = "pistol_lightning".into();
    pistol.upgrade_fac = 1.07;
    pistol.flags = FLAG_LIGHTNING;
    for (index, value) in [
        (ATTACK, 20.0),
        (STRENGTH, 0.0),
        (DEXTERITY, 2.0),
        (WISDOM, 0.0),
        (MAGIC, 0.0),
        (ELEMENT_SHARE, 1.0),
        (ELEMENT_SCALING, 2.0),
    ] {
        set_value(&mut pistol, index, value);
    }

    let mut blade = renamed(
        sword,
        "gunblade_lightning",
        "Mjöllnir",
        "A dull and heavy sword that can be loaded with flintshot. It hums with energy.\r\nShoots lightning.",
    );
    blade.upgrade_fac = 1.07;
    blade.flags = FLAG_LIGHTNING;
    blade.special = SPECIAL_BLUNT;
    for (index, value) in [
        (ATTACK, 14.0),
        (STRENGTH, 2.0),
        (DEXTERITY, 0.0),
        (WISDOM, 0.0),
        (MAGIC, 0.0),
        (ELEMENT_SHARE, 0.5),
        (ELEMENT_SCALING, 2.0),
    ] {
        set_value(&mut blade, index, value);
    }
    if let Some(path) = blade.upgrade_path.first_mut() {
        *path = UpgradePath {
            req_loot: "dice_hippogriff".into(),
            out_loot: "amber_flame".into(),
            cost: 10000,
            req_count: 1,
        };
    }
    entry(ext, &blade.name).affixes = vec![
        timed_affix("GUNBLADE_RANGED_OVERRIDE", "1", "0", "pistol_lightning"),
        timed_affix("WEAPON_MISSILE_EFFECT_OVERRIDE", "1", "800", "LitArc"),
    ];
    loot.categories[WEAPON].items.extend([pistol, blade]);
}

fn add_battle_staff(loot: &mut LootCatalog, ext: &mut ItemExtFile) {
    let (Some(wood), Some(halberd)) = (
        find(loot, WEAPON, "staff_wood"),
        find(loot, WEAPON, "halberd"),
    ) else {
        return;
    };

    // The mod's staff shares its damage, scaling and swing colours with the Wooden Staff, so both get them.
    let strike = |staff: &mut LootDef| {
        staff.special = SPECIAL_BLUNT;
        set_value(staff, ATTACK, 16.0);
        set_value(staff, MAGIC, 0.8);
        for index in SWOOSH {
            if let Some(&value) = halberd.values.get(index) {
                set_value(staff, index, value);
            }
        }
    };
    for staff in &mut loot.categories[WEAPON].items {
        if staff.name == "staff_wood" {
            strike(staff);
        }
    }
    let mut staff = renamed(
        wood,
        "staff_battle",
        "Battle Staff",
        "A worn but sturdy wooden staff created for those that sought close combat in addition to the arcane arts.\r\n\r\nAttacks on Parry. Cannot Parry.",
    );
    strike(&mut staff);
    staff.upgrade_fac = 1.15;
    staff.weight = 11.0;
    let battle = entry(ext, &staff.name);
    battle
        .fields
        .insert("weaponShieldLink".into(), json!("shield_staffparry"));
    battle.affixes = vec![
        affix("MULT_MELEE_ATK_SPEED", "-0.2"),
        affix("POTION_BUFF_MANAHIT_ATK", "2"),
    ];
    loot.categories[WEAPON].items.push(staff);

    let Some(shield) = loot
        .categories
        .get(SHIELD)
        .and_then(|category| category.items.first())
        .cloned()
    else {
        return;
    };
    let mut parry = renamed(
        shield,
        "shield_staffparry",
        "[empty]",
        "[empty] This should not appear",
    );
    parry.loot_type = 0;
    parry.flags = 0;
    parry.special = 0;
    parry.weight = 0.0;
    parry.upgrade_fac = 1.08;
    parry.values = vec![0.0; value_count(SHIELD as i32)];
    parry
        .upgrade_path
        .iter_mut()
        .for_each(|path| *path = UpgradePath::default());
    let fields = &mut entry(ext, &parry.name).fields;
    fields.insert("parryAnim".into(), json!("hpdstrong"));
    fields.insert("parryTime".into(), json!(0.0));
    loot.categories[SHIELD].items.push(parry);
}

/// Stats a weapon scales with, counting the stat its element scales with.
fn scaling_stats(item: &LootDef) -> usize {
    let value = |index: usize| item.values.get(index).copied().unwrap_or(0.0);
    let mut used = [STRENGTH, DEXTERITY, WISDOM, MAGIC].map(|index| value(index) > 0.0);
    if value(ELEMENT_SCALING) > 0.0 {
        match item.flags {
            1 | 2 | 6 => used[3] = true,
            4 | 5 => used[2] = true,
            3 => used[1] = true,
            _ => {}
        }
    }
    used.into_iter().filter(|&used| used).count()
}

/// Weapons scaling with several stats lose their weak scalings and gain on the middling ones.
fn convert_dual_stats(item: &mut LootDef) {
    if scaling_stats(item) < 2 {
        return;
    }
    for index in [STRENGTH, DEXTERITY, WISDOM, MAGIC, ELEMENT_SCALING] {
        if let Some(value) = item.values.get_mut(index) {
            if *value < 0.8 {
                *value = 0.0;
            } else if *value < 1.6 {
                *value *= 1.5;
            }
        }
    }
}

fn convert_weapon(item: &mut LootDef, ext: &mut ItemExtFile) {
    convert_dual_stats(item);
    let name = item.name.clone();
    if item.loot_type == BOW_TYPE {
        entry(ext, &name)
            .affixes
            .push(affix("CHANCE_PIERCING_ARROWS", "1.0"));
    }
    if item.values.get(CLASS_RANK).is_some_and(|&rank| rank > 0.0) {
        let one_handed = if SPEAR_TYPES.contains(&item.loot_type) {
            Some("twohand")
        } else if GREAT_TYPES.contains(&item.loot_type) {
            Some("never")
        } else {
            None
        };
        if let Some(skill) = one_handed {
            entry(ext, &name)
                .fields
                .insert("requirements".into(), json!({ "requiredSkill": skill }));
        }
    }
    let affixes = match name.as_str() {
        "axe_gold" => {
            item.weight *= 2.25;
            item.upgrade_fac = 1.15;
            if let Some(strength) = item.values.get_mut(STRENGTH) {
                *strength *= 0.4;
            }
            vec![
                affix("MULT_MELEE_ATK_DAM", "gold > lvl * 2000 ? 0.35 : 0.0"),
                affix("ICON_SWORD", "gold > lvl * 2000 ? 1 : 0.0"),
            ]
        }
        "dagger_jagged" => {
            // The mod replaces the dagger's health leech.
            item.flags = 0;
            vec![
                affix("ADD_HP_HIT_ATK", "5.0"),
                affix("ADD_HP_HIT_SPELL", "0.5"),
            ]
        }
        "bow_long" => vec![affix("MULT_RANGED_ATK_SPEED", "0.5")],
        "bow_gold" => vec![affix("MULT_STAGGER_ATK", "1.00")],
        "dagger_curved" => vec![
            affix("MULT_MELEE_ATK_CRIT_CHANCE", "0.35"),
            affix("MULT_MELEE_ATK_CRIT_DAM", "1.00"),
        ],
        "bow_red" => vec![affix("ADD_HP_HIT_ATK", "5")],
        "wand_butterfly" => vec![affix("MULT_BARRAGE_HITS", "5")],
        "staff_lakewitch" => vec![affix("ADD_HP_KILL", "10"), affix("ADD_MP_HIT_SPELL", "1")],
        "scythe_wicked" => vec![affix("ADD_SALT_HIT_ATK", "5")],
        "gun_teeth" => vec![timed_affix(
            "WEAPON_MISSILE_EFFECT_OVERRIDE",
            "1",
            "1200",
            "PoisonGasInstant",
        )],
        _ => Vec::new(),
    };
    if !affixes.is_empty() {
        entry(ext, &name).affixes.extend(affixes);
    }
}

fn convert_armor(item: &mut LootDef, ext: &mut ItemExtFile) {
    let Some((set, piece)) = item.name.split_once('_') else {
        return;
    };
    let added = match (set, piece) {
        ("heavygold", "armor" | "helm" | "boots" | "gloves") => affix("MULT_MORE_GOLD", "0.25"),
        ("merchant", "armor" | "helm" | "boots" | "gloves") => affix("MULT_MORE_GOLD", "0.10"),
        ("jester", "armor" | "boots") => affix("ADD_MORE_ITEMS", "8"),
        ("guide", "armor" | "helm" | "boots" | "gloves") => {
            // The mod replaces the set's built in bonuses with this one.
            item.special = 0;
            affix("MULT_MORE_SALT", "0.05")
        }
        _ => return,
    };
    entry(ext, &item.name).affixes.push(added);
}

/// With shields adding to defense, Desalinated doubles every shield's stability and damage reductions.
fn double_shield_defense(item: &mut LootDef) {
    for index in [0, 2, 3, 4, 5, 6, 7, 8] {
        if let Some(value) = item.values.get_mut(index) {
            *value *= 2.0;
        }
    }
}

/// Add the mod's custom items to `loot`, change the existing ones and return the sidecar files.
pub fn apply(loot: &mut LootCatalog) -> Rules {
    let mut ext = ItemExtFile::default();
    if loot.categories.len() > ARMOR {
        add_gunblade(loot, &mut ext);
        add_battle_staff(loot, &mut ext);
        for item in &mut loot.categories[WEAPON].items {
            convert_weapon(item, &mut ext);
        }
        for item in &mut loot.categories[SHIELD].items {
            double_shield_defense(item);
        }
        for item in &mut loot.categories[ARMOR].items {
            convert_armor(item, &mut ext);
        }
    }
    Rules {
        item_ext: ext,
        globals: globals(),
        character_sheet: character_sheet(),
    }
}

/// Item requirements for this base with three class ranks, as Desalinated shrinks its loot tiers.
pub fn shrink_loot_tiers(loot: &mut LootCatalog) {
    for (category, entries) in loot.categories.iter_mut().enumerate() {
        let (primary, secondary) = match category {
            0 => (5, 6),
            1 => (9, 10),
            2 => (8, 9),
            5 => (0, 1),
            _ => continue,
        };
        for item in &mut entries.items {
            if let Some(value) = item.values.get_mut(primary) {
                *value = match *value as i32 {
                    3 => 2.0,
                    4 | 5 => 3.0,
                    _ => *value,
                };
            }
            if let Some(value) = item.values.get_mut(secondary) {
                *value = match *value as i32 {
                    2 => 1.0,
                    3 => 2.0,
                    _ => *value,
                };
            }
        }
    }
}

/// Merge another globals file into `base`, key by key within each group.
pub fn merge_globals(base: &mut GlobalsFile, other: GlobalsFile) {
    for (group, values) in other.groups {
        match (base.groups.get_mut(&group), values) {
            (Some(Value::Object(current)), Value::Object(added)) => current.extend(added),
            (_, values) => {
                base.groups.insert(group, values);
            }
        }
    }
}
