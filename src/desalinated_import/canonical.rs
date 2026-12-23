//! One shape for the loot rows of Desalinated 3.0 and 2.1, with the game's own numbers for types, upgrades and looks.
//!
//! The mod and the baseline go through the same conversion, so a difference between them is a change the mod author made.

use serde_json::{Map, Value, json};

pub const FILES: [&str; 8] = [
    "loot/weapons.sjson",
    "loot/shields.sjson",
    "loot/armors.sjson",
    "loot/rings.sjson",
    "loot/consumables.sjson",
    "loot/magics.sjson",
    "loot/keys.sjson",
    "loot/materials.sjson",
];

const WEAPON_TYPES: [(&str, i32); 23] = [
    ("DAGGER", 0),
    ("SWORD", 1),
    ("HAMMER", 2),
    ("AXE", 3),
    ("SPEAR", 4),
    ("HALBERD", 5),
    ("GREATSWORD", 6),
    ("GREATHAMMER", 7),
    ("BOW", 8),
    ("CROSSBOW", 9),
    ("STAFF", 10),
    ("WHIP", 11),
    ("GREATAXE", 12),
    ("POLEAXE", 13),
    ("OAR", 13),
    ("FLINTLOCK", 14),
    ("TORCH", 15),
    ("WAND", 16),
    ("GREATSCISSOR", 17),
    ("GUNBLADE", 18),
    ("WHIPSWORD", 19),
    ("LONGSWORD", 20),
    ("CHAINWHIP", 21),
];
const SHIELD_TYPES: [(&str, i32); 6] = [
    ("BUCKLER", 0),
    ("HEATER", 1),
    ("KITE", 2),
    ("TOWER", 3),
    ("HACK_1H", 4),
    ("ROUND", 5),
];
const ARMOR_TYPES: [(&str, i32); 4] = [("HELM", 0), ("CHEST", 1), ("GLOVES", 2), ("BOOTS", 3)];
const RING_TYPES: [(&str, i32); 3] = [("RING", 0), ("CHARM", 1), ("BRAND", 2)];
const CONSUMABLE_TYPES: [(&str, i32); 6] = [
    ("QUICK_USE", 0),
    ("LOB", 0),
    ("THROW", 0),
    ("AMMO_ARROW", 1),
    ("AMMO_BOLT", 2),
    ("AMMO_FLINTSHOT", 3),
];
const MAGIC_TYPES: [(&str, i32); 6] = [
    ("ELEM_SPELL", 0),
    ("ELEM_INCANT", 1),
    ("BLOOD_SPELL", 2),
    ("BLOOD_INCANT", 3),
    ("PRAYER_SPELL", 4),
    ("PRAYER_INCANT", 5),
];
const UPGRADES: [(&str, i32); 5] = [
    ("soldier", 0),
    ("drowned", 1),
    ("charred", 2),
    ("frozen", 4),
    ("beast", 5),
];
const COSMETICS: [(&str, i32); 15] = [
    ("NONE", 0),
    ("ROBES", 1),
    ("MASK_HELM", 2),
    ("FEM2", 3),
    ("BEARD_COVER_HELM", 4),
    ("CAPE", 5),
    ("CAPE_FEM2", 6),
    ("SCARF_FEM2", 8),
    ("COAT", 9),
    ("COAT_FEM2", 10),
    ("HAT", 11),
    ("SURCOAT", 12),
    ("SURCOAT_FEM2", 13),
    ("CAPE_SURCOAT", 14),
    ("ROBES_FEM2", 16),
];

/// Damage and defense names in the order canonical rows use.
pub const DAMAGE: [&str; 8] = [
    "blunt",
    "slash",
    "poison",
    "fire",
    "lightning",
    "holy",
    "arcane",
    "stagger",
];
pub const STATS: [&str; 4] = ["strength", "dexterity", "wisdom", "magic"];

pub fn is_caster(weapon_type: i32) -> bool {
    matches!(weapon_type, 10 | 16)
}

pub fn text(value: &Value) -> &str {
    let text = value.as_str().unwrap_or("").trim();
    if text.eq_ignore_ascii_case("null") || text.eq_ignore_ascii_case("none") {
        ""
    } else {
        text
    }
}

pub fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

fn boolean(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| match value.as_str()?.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    })
}

/// A number, or a name looked up in `table`.
fn code(value: &Value, table: &[(&str, i32)]) -> Option<i32> {
    if let Some(number) = value.as_f64() {
        return Some(number as i32);
    }
    let name = value.as_str()?.trim();
    table
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, code)| *code)
}

/// Middle of a "min,max" pair.
fn middle(value: Option<&Value>) -> f64 {
    let Some(value) = value else { return 0.0 };
    if let Some(number) = value.as_f64() {
        return number;
    }
    let parts: Vec<f64> = value
        .as_str()
        .unwrap_or("")
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    if parts.is_empty() {
        0.0
    } else {
        parts.iter().sum::<f64>() / parts.len() as f64
    }
}

pub fn damage(value: &Value) -> Option<Value> {
    let table = value.as_object()?;
    Some(json!(
        DAMAGE.map(|key| middle(table.get(&format!("{key}MinMax"))))
    ))
}

fn numbers(value: &Value, keys: &[&str], factor: f64) -> Option<Value> {
    let table = value.as_object()?;
    Some(json!(
        keys.iter()
            .map(|key| table.get(*key).and_then(number).unwrap_or(0.0) * factor)
            .collect::<Vec<_>>()
    ))
}

/// Names 3.0 gave to affixes of 2.1.
const RENAMED_AFFIXES: [(&str, &str); 2] = [
    ("MULT_EXTRA_MANA", "MULT_MAX_MP"),
    (
        "POTION_BUFF_GOLDEN_WEALTH",
        "POTION_BUFF_MULT_GOLDEN_WEALTH",
    ),
];

const TWO_HANDED: [(&str, &str); 2] = [
    ("ADD_STRENGTH", "twohanded ? str * 0.5 : 0"),
    ("MULT_STAGGER_ATK", "twohanded ? 0.25 : 0"),
];

/// The 3.0 name of an affix.
pub fn affix_name(eid: &str) -> &str {
    RENAMED_AFFIXES
        .iter()
        .find(|(old, _)| *old == eid)
        .map_or(eid, |(_, new)| new)
}

/// Desalinated calls the maximum `hp` and the current value `xhp`. In Resalinated it is the other way around.
const CURRENT_AND_MAX: [(&str, &str); 6] = [
    ("hp", "xhp"),
    ("xhp", "hp"),
    ("mp", "xmp"),
    ("xmp", "mp"),
    ("sp", "xsp"),
    ("xsp", "sp"),
];

/// Translates the keywords of a formula and writes its numbers the same way everywhere, so 0 and 0.0 compare equal.
pub fn formula(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_';
        let end = if is_word(first) {
            rest.find(|c| !is_word(c)).unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (part, after) = rest.split_at(end);
        match part.parse::<f64>() {
            Ok(value) if first.is_ascii_digit() || first == '.' => out.push_str(&value.to_string()),
            _ => out.push_str(
                CURRENT_AND_MAX
                    .iter()
                    .find(|(name, _)| *name == part)
                    .map_or(part, |(_, ours)| ours),
            ),
        }
        rest = after;
    }
    out
}

fn affixes(value: &Value) -> Option<Value> {
    let mut rows: Vec<Value> = value
        .as_array()?
        .iter()
        .filter_map(Value::as_object)
        .filter(|row| !row.get("eid").map(text).unwrap_or("").is_empty())
        .map(|row| {
            json!(
                ["eid", "value", "duration", "property"].map(|key| match row.get(key) {
                    Some(Value::String(value)) => value.trim().to_string(),
                    Some(value) => value.to_string(),
                    None => "0".to_string(),
                })
            )
        })
        .map(|mut row| {
            row[0] = json!(affix_name(row[0].as_str().unwrap_or("")));
            for column in [1, 2] {
                row[column] = json!(formula(row[column].as_str().unwrap_or("0")));
            }
            // 2.1 has a formula for healing by damage dealt, 3.0 and the loader a separate affix.
            if let Some(share) = row[1]
                .as_str()
                .and_then(|value| value.strip_suffix("* DAM"))
                .map(|v| v.trim().to_string())
                && let Some(kind) = row[0]
                    .as_str()
                    .and_then(|eid| eid.split_once("_HIT_"))
                    .map(|(gain, by)| format!("{gain}_HIT_PERCENT_{by}"))
            {
                row[0] = json!(kind);
                row[1] = json!(share);
            }
            // 2.1 wrote this one in percent.
            if row[0] == "POTION_ENCHANT_MULT_STAGGER" && row[1] == "100" {
                row[1] = json!("1");
            }
            row
        })
        // 2.1 lists what two hands do on every weapon. The game does the same by itself.
        .filter(|row| {
            !TWO_HANDED
                .iter()
                .any(|(eid, value)| row[0] == *eid && row[1] == *value)
        })
        .collect();
    rows.sort_by_key(|row| row.to_string());
    Some(Value::Array(rows))
}

/// The class rank a skill node such as `sword_class_4_164` stands for.
pub fn skill_rank(skill: &str) -> Option<i32> {
    skill
        .split_once("_class_")?
        .1
        .split('_')
        .next()?
        .parse()
        .ok()
}

fn upgrade_paths(value: &Value) -> Option<Value> {
    let rows = value
        .as_array()?
        .iter()
        .take(2)
        .filter_map(Value::as_object)
        .map(|row| {
            let first = |keys: [&str; 2]| keys.iter().find_map(|key| row.get(*key));
            json!([
                first(["requiredLoot", "reqLoot"]).map(text).unwrap_or(""),
                first(["secondaryLoot", "outLoot"]).map(text).unwrap_or(""),
                first(["saltCost", "cost"]).and_then(number).unwrap_or(0.0),
                first(["secondaryCount", "reqCount"])
                    .and_then(number)
                    .unwrap_or(0.0),
            ])
        })
        .collect();
    Some(Value::Array(rows))
}

/// Rewrite a loot row. Fields the row does not have stay absent, so the game's value is kept for them.
pub fn loot_row(category: usize, legacy: bool, row: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let get = |keys: &[&str]| keys.iter().find_map(|key| row.get(*key));
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            out.insert(key.to_string(), value);
        }
    };
    let as_number = |value: &Value| number(value).map(Value::from);
    let as_text = |value: &Value| Some(Value::from(text(value)));

    put("name", get(&["name"]).cloned());
    put("title", get(&["title"]).cloned());
    put("desc", get(&["descript", "desc"]).cloned());
    put(
        "image",
        get(&["inventoryImage", "iventoryImage", "image", "img"]).and_then(as_number),
    );
    put("gold", get(&["goldCost", "goldValue"]).and_then(as_number));
    put(
        "affixes",
        get(&[
            "lootAffixes",
            "itemAffixes",
            "magicAffixes",
            "potionAffixes",
        ])
        .and_then(affixes),
    );

    let types: &[(&str, i32)] = match category {
        0 => &WEAPON_TYPES,
        1 => &SHIELD_TYPES,
        2 => &ARMOR_TYPES,
        3 => &RING_TYPES,
        4 => &CONSUMABLE_TYPES,
        5 => &MAGIC_TYPES,
        _ => &[],
    };
    let kind = get(if category == 0 {
        &["weaponType", "type"]
    } else {
        &["type"]
    });
    put(
        "type",
        kind.and_then(|value| code(value, types)).map(Value::from),
    );

    if category <= 2 {
        put("texture", get(&["texture"]).and_then(as_text));
        put("weight", get(&["weight"]).and_then(as_number));
        put(
            "upgrade",
            get(&["upgradeType", "upgrade"])
                .and_then(|value| code(value, &UPGRADES))
                .map(Value::from),
        );
        put(
            "upgrade_factor",
            get(&["upgradeFactor", "upgradeFac"]).and_then(as_number),
        );
        put(
            "paths",
            get(&["transmutePath", "upgradePath"]).and_then(upgrade_paths),
        );
    }
    if category <= 2 || category == 5 {
        if let Some(needs) = get(&["requirements", "equipReqs"]).and_then(Value::as_object) {
            let rank = |keys: [&str; 2]| {
                keys.iter()
                    .find_map(|key| needs.get(*key))
                    .and_then(number)
                    .unwrap_or(0.0)
            };
            put(
                "ranks",
                Some(json!([
                    rank(["primaryClassRank", "primary"]),
                    rank(["secondaryClassRank", "secondary"])
                ])),
            );
            if !legacy {
                let skill = |key: &str| {
                    // "never" keeps a weapon two handed and has to survive.
                    needs.get(key).map(text).unwrap_or("").to_string()
                };
                put(
                    "skills",
                    Some(json!([
                        skill("requiredSkill"),
                        skill("twohandRequiredSkill")
                    ])),
                );
            }
        }
    }

    match category {
        0 => {
            let weapon_type = kind.and_then(|value| code(value, types)).unwrap_or(-1);
            let mut hit = get(&["weaponDamage"]).and_then(damage);
            let mut spell = get(&["weaponSpellDamage"]).and_then(number);
            let elemental = hit
                .as_ref()
                .and_then(Value::as_array)
                .is_some_and(|hit| hit[2..7].iter().any(|value| value.as_f64() > Some(0.0)));
            if let Some(strength) = get(&["weaponSpellStrength"]).and_then(number) {
                // 2.1 gives every weapon a spell strength. Only staffs and wands used it.
                spell = Some(if is_caster(weapon_type) {
                    strength * 1.25
                } else {
                    0.0
                });
                if is_caster(weapon_type) {
                    hit = Some(Value::from(vec![0.0; 8]));
                }
            }
            put("damage", hit);
            put("spell_damage", spell.map(Value::from));
            if let Some(scaling) = get(&["statScaling"]) {
                // 2.1 has one table, halved on weapons with an element.
                if elemental && !is_caster(weapon_type) {
                    let table = numbers(scaling, &STATS, 2.0).unwrap_or(Value::from(vec![0.0; 4]));
                    put("scaling", Some(json!([table[0], table[1], 0.0, 0.0])));
                    put(
                        "element_scaling",
                        Some(json!([0.0, 0.0, table[2], table[3]])),
                    );
                } else {
                    put("scaling", numbers(scaling, &STATS, 1.0));
                    put("element_scaling", Some(Value::from(vec![0.0; 4])));
                }
            } else {
                put(
                    "scaling",
                    get(&["StatScalingPhysical"]).and_then(|v| numbers(v, &STATS, 1.0)),
                );
                put(
                    "element_scaling",
                    get(&["StatScalingElemental"]).and_then(|v| numbers(v, &STATS, 1.0)),
                );
            }
            put(
                "shield_link",
                get(&["weaponShieldLink", "weaponShieldName"]).and_then(as_text),
            );
            put("charm_move", get(&["charmMove"]).cloned());
            if let Some(colors) = get(&["swooshColors"]).and_then(Value::as_object) {
                let channel = |key: &str, slot: usize| {
                    colors
                        .get(key)
                        .and_then(|list| list.get(slot))
                        .and_then(number)
                        .unwrap_or(0.0)
                };
                let slots: Vec<f64> = (0..3)
                    .flat_map(|slot| {
                        ["red", "green", "blue", "alpha", "size"].map(|key| channel(key, slot))
                    })
                    .collect();
                put("swoosh", Some(json!(slots)));
            }
        }
        1 => {
            put(
                "defense",
                get(&["shieldDefense", "armorDefense"]).and_then(|v| numbers(v, &DAMAGE, 1.0)),
            );
            put(
                "parry_time",
                get(&["parryTime", "parry"]).and_then(as_number),
            );
            put("parry_animation", get(&["parryAnim"]).and_then(as_text));
            put("bash_damage", get(&["bashDamage"]).and_then(damage));
            put(
                "bash_scaling",
                get(&["bashScaling", "statScaling"]).and_then(|v| numbers(v, &STATS, 1.0)),
            );
        }
        2 => {
            put(
                "defense",
                get(&["armorDefense"]).and_then(|v| numbers(v, &DAMAGE, 1.0)),
            );
            put(
                "looks",
                get(&["cosmeticFlag", "flags"])
                    .and_then(|v| code(v, &COSMETICS))
                    .map(Value::from),
            );
        }
        3 => put(
            "icon",
            get(&["charmTexture", "cosmeticIcon"]).and_then(as_number),
        ),
        4 | 5 => {
            put(
                "icon",
                get(&["iconImage", "cosmeticIcon"]).and_then(as_number),
            );
            put("effect", get(&["actionEffect"]).and_then(as_text));
            put("missile", get(&["missileName"]).and_then(as_text));
            put("speed", get(&["missileSpeed"]).and_then(as_number));
            put(
                "damage",
                get(&["spellDamage", "itemDamage"]).and_then(damage),
            );
            put(
                "focus",
                get(&["focusCost", "spellFocusCost"]).and_then(as_number),
            );
            let balance = get(&["balanceValue", "spellElemBal"]).and_then(number);
            put("balance", balance.map(|value| Value::from(value.abs())));
            // 2.1 has no type. Lightning is negative there, and blood spells are known by their item type.
            let blood = kind
                .and_then(|value| code(value, types))
                .is_some_and(|kind| kind == 2 || kind == 3);
            put(
                "balance_type",
                match balance {
                    Some(balance) if legacy => Some(Value::from(match balance {
                        0.0 => "NONE",
                        _ if blood => "BLOOD",
                        balance if balance < 0.0 => "LIT",
                        _ => "FIRE",
                    })),
                    _ => get(&["balanceType"]).and_then(as_text),
                },
            );
            put(
                "depletes",
                get(&["consumeDepletes"]).and_then(boolean).map(Value::from),
            );
            // 2.1 leaves out the 10 stamina every cast costs, and scales spells from a higher base.
            let offset = if legacy { 10.0 } else { 0.0 };
            let stamina = get(&["staminaCost", "spellStaminaCost"]).and_then(number);
            put("stamina", stamina.map(|value| Value::from(value + offset)));
            let factor = if legacy && category == 5 { 0.8 } else { 1.0 };
            put(
                "scaling",
                get(&["statScaling"]).and_then(|v| numbers(v, &STATS, factor)),
            );
        }
        7 => put("flags", get(&["id", "flags"]).and_then(as_number)),
        _ => {}
    }
    if legacy && matches!(category, 0 | 4 | 5) {
        put("flags", get(&["flags"]).and_then(as_number));
        put("special", get(&["special"]).and_then(as_number));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_versions_give_the_same_row() {
        let new = json!({
            "name": "a", "weaponType": "LONGSWORD", "upgradeType": "charred",
            "weaponDamage": {"bluntMinMax": "5,5", "slashMinMax": "5,5", "fireMinMax": "10,10"},
            "StatScalingPhysical": {"strength": 0.0, "dexterity": 0.5, "wisdom": 0.0, "magic": 0.0},
            "StatScalingElemental": {"strength": 0.0, "dexterity": 0.0, "wisdom": 0.0, "magic": 4.0},
            "requirements": {"primaryClassRank": 4, "secondaryClassRank": 1},
        });
        let old = json!({
            "name": "a", "type": 20, "upgrade": 2, "weaponSpellStrength": 20,
            "weaponDamage": {"bluntMinMax": "5,5", "slashMinMax": "5,5", "fireMinMax": "10,10"},
            "statScaling": {"strength": 0.0, "dexterity": 0.25, "wisdom": 0.0, "magic": 2.0},
            "equipReqs": {"primary": 4, "secondary": 1},
        });
        let new = loot_row(0, false, new.as_object().unwrap());
        let old = loot_row(0, true, old.as_object().unwrap());
        for key in [
            "name",
            "type",
            "upgrade",
            "damage",
            "scaling",
            "element_scaling",
            "ranks",
        ] {
            assert_eq!(new[key], old[key], "{key}");
        }
    }

    #[test]
    fn affixes_of_both_versions_compare_equal() {
        let old = json!([{ "eid": "MULT_EXTRA_MANA", "value": "fists ? 0.50 : 0" }]);
        let new = json!([{ "eid": "MULT_MAX_MP", "value": "fists ? 0.5 : 0.0", "duration": "0" }]);
        assert_eq!(affixes(&old), affixes(&new));
        let two_handed = json!([{ "eid": "ADD_STRENGTH", "value": "twohanded ? str * 0.5 : 0.0" }]);
        assert_eq!(affixes(&two_handed), Some(json!([])));
        let leech = json!([{ "eid": "ADD_HP_HIT_ATK", "value": "0.03 * DAM" }]);
        assert_eq!(
            affixes(&leech),
            Some(json!([["ADD_HP_HIT_PERCENT_ATK", "0.03", "0", "0"]]))
        );
        assert_eq!(
            formula("100 + wis*scalem2 >= 3.10"),
            "100 + wis*scalem2 >= 3.1"
        );
        assert_eq!(
            formula("xhp/hp <= 0.25 ? 0.5 : 0"),
            "hp/xhp <= 0.25 ? 0.5 : 0"
        );
    }

    #[test]
    fn reads_the_rank_of_a_class_node() {
        assert_eq!(skill_rank("sword_class_4_164"), Some(4));
        assert_eq!(skill_rank("never"), None);
    }
}
