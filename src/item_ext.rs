//! Extended item sidecar helpers for item_ext.json.

use sas_parser::sas1::catalog::LootDef;
use sas_parser::sidecars::ItemExt;
use serde_json::{Value, json};

pub const ITEM_EXT_FIELD_KEYS: [&str; 8] = [
    "bluntMinMax",
    "slashMinMax",
    "poisonMinMax",
    "fireMinMax",
    "lightningMinMax",
    "holyMinMax",
    "arcaneMinMax",
    "staggerMinMax",
];

pub const SCALING_KEYS: [&str; 4] = ["strength", "dexterity", "wisdom", "magic"];
pub const REQUIREMENT_NUMBER_KEYS: [&str; 5] = [
    "primaryClassRank",
    "secondaryClassRank",
    "reqSkillRank",
    "reqSkillRank2",
    "twohandRequiredSkillRank",
];
pub const REQUIREMENT_TEXT_KEYS: [&str; 3] = [
    "requiredSkill",
    "requiredSkill2",
    "twohandRequiredSkill",
];

pub fn requirements_default() -> Value {
    json!({
        "primaryClassRank": 0,
        "secondaryClassRank": 0,
        "requiredSkill": "",
        "reqSkillRank": 0,
        "requiredSkill2": "",
        "reqSkillRank2": 0,
        "twohandRequiredSkill": "",
        "twohandRequiredSkillRank": 0
    })
}

pub fn damage_table_default() -> Value {
    let mut object = serde_json::Map::new();
    for key in ITEM_EXT_FIELD_KEYS {
        object.insert(key.to_string(), Value::String("0,0".into()));
    }
    Value::Object(object)
}

pub fn scaling_default(physical: bool, def: &LootDef) -> Value {
    let value = |index: usize| -> f64 {
        if !physical {
            return 0.0;
        }
        def.values
            .get(index)
            .copied()
            .map(f64::from)
            .unwrap_or(0.0)
    };
    json!({
        "strength": value(1),
        "dexterity": value(2),
        "wisdom": value(4),
        "magic": value(3)
    })
}

pub fn swoosh_default() -> Value {
    json!({
        "red": [0.0, 0.0, 0.0],
        "blue": [0.0, 0.0, 0.0],
        "green": [0.0, 0.0, 0.0],
        "alpha": [0.0, 0.0, 0.0],
        "size": [0.0, 0.0, 0.0]
    })
}

pub fn transmute_path_default() -> Value {
    Value::Array(Vec::new())
}

pub fn item_ext_is_empty(ext: &ItemExt) -> bool {
    ext.fields.is_empty() && ext.affixes.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_ext_defaults_match_desalinated_shapes() {
        assert!(item_ext_is_empty(&ItemExt::default()));
        assert_eq!(requirements_default()["primaryClassRank"], 0);
        assert_eq!(damage_table_default()["blazeMinMax"], Value::Null);
        assert_eq!(damage_table_default()["bluntMinMax"], "0,0");
        assert_eq!(swoosh_default()["size"], json!([0.0, 0.0, 0.0]));
        assert_eq!(transmute_path_default(), json!([]));
        let mut def = LootDef::default();
        def.values = vec![0.0, 0.5, 2.0, 0.25, 1.0];
        let physical = scaling_default(true, &def);
        assert_eq!(physical["strength"], 0.5);
        assert_eq!(physical["dexterity"], 2.0);
        assert_eq!(physical["wisdom"], 1.0);
        assert_eq!(physical["magic"], 0.25);
        assert_eq!(scaling_default(false, &def)["strength"], 0.0);
    }
}
