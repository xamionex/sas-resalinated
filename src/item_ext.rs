//! Extended item sidecar helpers for item_ext.json.

use sas_parser::sidecars::ItemExt;
use serde_json::Value;

/// Keys of a damage table, each holding a "min,max" text.
pub const DAMAGE_KEYS: [&str; 8] = [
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

/// Fields SaS1Resalter uses, by loot category.
pub fn working_fields(category: i32) -> &'static [&'static str] {
    use sas_parser::sas1::loot_names::*;
    match category {
        CATEGORY_WEAPON => &["weaponShieldLink", "weaponSpellDamage", "requirements"],
        CATEGORY_SHIELD => &["parryAnim", "parryTime", "bashDamage", "bashScaling"],
        CATEGORY_CONSUMABLE => &[
            "actionEffect",
            "affixesReplaceEffect",
            "consumeDepletes",
            "staminaCost",
            "focusCost",
        ],
        CATEGORY_MAGIC => &["affixesReplaceEffect"],
        _ => &[],
    }
}

/// The middle of a "min,max" text, which is what the loader uses.
pub fn range_middle(value: Option<&Value>) -> f64 {
    let Some(text) = value.and_then(Value::as_str) else {
        return value.and_then(Value::as_f64).unwrap_or(0.0);
    };
    let numbers: Vec<f64> = text
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    if numbers.is_empty() {
        0.0
    } else {
        numbers.iter().sum::<f64>() / numbers.len() as f64
    }
}

pub fn item_ext_is_empty(ext: &ItemExt) -> bool {
    ext.fields.is_empty() && ext.affixes.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_middle_of_a_range() {
        assert_eq!(range_middle(Some(&json!("10,20"))), 15.0);
        assert_eq!(range_middle(Some(&json!(7))), 7.0);
        assert_eq!(range_middle(None), 0.0);
        assert!(item_ext_is_empty(&ItemExt::default()));
    }
}
