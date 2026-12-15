//! Salt and Sacrifice weapon rune-slot bindings.
//!
//! Weapon loot defs store their three runic art slots as string fields X, Y and B (field ids
//! 14, 15 and 16). The game resolves those names to loot indices after loading. Both the
//! Spells tab and the Items tab edit the same working catalog fields through these helpers.

use sas_parser::loot_catalog::{LootCatalog, LootDef, LootFieldValue};

pub const WEAPON_MAGIC_SLOT_IDS: [i32; 3] = [14, 15, 16];
pub const WEAPON_MAGIC_SLOT_LABELS: [&str; 3] = ["X", "Y", "B"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponSpellUse {
    pub weapon_name: String,
    pub title: String,
    pub slot_index: usize,
}

pub fn slot_index_for_id(slot_id: i32) -> Option<usize> {
    WEAPON_MAGIC_SLOT_IDS
        .iter()
        .position(|candidate| *candidate == slot_id)
}

pub fn slot_id_for_index(slot_index: usize) -> Option<i32> {
    WEAPON_MAGIC_SLOT_IDS.get(slot_index).copied()
}

pub fn slot_letter(slot_index: usize) -> Option<&'static str> {
    WEAPON_MAGIC_SLOT_LABELS.get(slot_index).copied()
}

pub fn has_weapon_magic_slots(def: &LootDef) -> bool {
    def.type_ == 1
        && WEAPON_MAGIC_SLOT_IDS
            .iter()
            .any(|id| def.fields.iter().any(|field| field.id == *id))
}

fn slot_value(def: &LootDef, slot_index: usize) -> Option<&str> {
    let slot_id = slot_id_for_index(slot_index)?;
    let field = def.fields.iter().find(|field| field.id == slot_id)?;
    match &field.value {
        LootFieldValue::String(value) if !value.is_empty() => Some(value.as_str()),
        _ => None,
    }
}

/// Current spell names in slots X, Y and B. Empty strings and missing fields are None.
pub fn weapon_slots(def: &LootDef) -> [Option<String>; 3] {
    [
        slot_value(def, 0).map(str::to_string),
        slot_value(def, 1).map(str::to_string),
        slot_value(def, 2).map(str::to_string),
    ]
}

pub fn weapon_slot_spell<'a>(def: &'a LootDef, slot_index: usize) -> Option<&'a str> {
    slot_value(def, slot_index)
}

pub fn assign_spell_to_weapon_slot(
    catalog: &mut LootCatalog,
    weapon_name: &str,
    slot_index: usize,
    spell_name: &str,
) -> Result<(), String> {
    let slot_id = slot_id_for_index(slot_index).ok_or("Invalid weapon magic slot")?;
    let def = catalog
        .loot_defs
        .iter_mut()
        .find(|def| def.name == weapon_name)
        .ok_or_else(|| format!("Weapon '{}' not found", weapon_name))?;
    if def.type_ != 1 {
        return Err(format!("'{}' is not a weapon", weapon_name));
    }
    let field = def
        .fields
        .iter_mut()
        .find(|field| field.id == slot_id)
        .ok_or_else(|| format!("Weapon '{}' has no magic slot {}", weapon_name, slot_id))?;
    match &mut field.value {
        LootFieldValue::String(value) => {
            *value = spell_name.to_string();
            Ok(())
        }
        _ => Err(format!(
            "Weapon '{}' magic slot {} is not a string field",
            weapon_name, slot_id
        )),
    }
}

pub fn clear_weapon_slot(
    catalog: &mut LootCatalog,
    weapon_name: &str,
    slot_index: usize,
) -> Result<(), String> {
    assign_spell_to_weapon_slot(catalog, weapon_name, slot_index, "")
}

/// Every weapon/slot assignment pointing at `spell_name`.
pub fn weapons_using_spell(catalog: &LootCatalog, spell_name: &str) -> Vec<WeaponSpellUse> {
    let mut out = Vec::new();
    for def in catalog
        .loot_defs
        .iter()
        .filter(|def| has_weapon_magic_slots(def))
    {
        let title = def
            .title
            .first()
            .filter(|title| !title.is_empty())
            .cloned()
            .unwrap_or_else(|| def.name.clone());
        for (slot_index, value) in weapon_slots(def).into_iter().enumerate() {
            if value.as_deref() == Some(spell_name) {
                out.push(WeaponSpellUse {
                    weapon_name: def.name.clone(),
                    title: title.clone(),
                    slot_index,
                });
            }
        }
    }
    out
}

/// Clear every weapon slot that references `spell_name`. Returns the number of cleared slots.
pub fn clear_spell_from_all_weapons(catalog: &mut LootCatalog, spell_name: &str) -> usize {
    let mut cleared = 0;
    for def in catalog
        .loot_defs
        .iter_mut()
        .filter(|def| has_weapon_magic_slots(def))
    {
        for slot_id in WEAPON_MAGIC_SLOT_IDS {
            if let Some(field) = def.fields.iter_mut().find(|field| field.id == slot_id)
                && let LootFieldValue::String(value) = &mut field.value
                && value == spell_name
            {
                value.clear();
                cleared += 1;
            }
        }
    }
    cleared
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::loot_catalog::{LootDef, LootField};

    fn weapon(name: &str, slots: [&str; 3]) -> LootDef {
        LootDef {
            id: 0,
            name: name.to_string(),
            title: vec![format!("{} title", name)],
            description: vec![String::new()],
            type_: 1,
            sub_type: 0,
            cost: 0.0,
            img: -1,
            alt_img: -1,
            texture: String::new(),
            fields: WEAPON_MAGIC_SLOT_IDS
                .iter()
                .zip(slots)
                .map(|(id, slot)| LootField {
                    id: *id,
                    data_type: 1,
                    value: LootFieldValue::String(slot.to_string()),
                })
                .collect(),
            flags: Vec::new(),
            token_loot: String::new(),
            token_cost: 0,
        }
    }

    fn catalog() -> LootCatalog {
        let defs = vec![
            weapon("sword", ["", "", ""]),
            weapon("staff", ["existing", "custom_spell", ""]),
        ];
        let mut by_name = std::collections::HashMap::new();
        for (index, def) in defs.iter().enumerate() {
            by_name.insert(def.name.clone(), index);
        }
        LootCatalog {
            loot_defs: defs,
            by_name,
            black_starstone_index: None,
            gray_starstone_index: None,
        }
    }

    #[test]
    fn slot_ids_and_labels_map_both_ways() {
        assert_eq!(slot_id_for_index(0), Some(14));
        assert_eq!(slot_id_for_index(1), Some(15));
        assert_eq!(slot_id_for_index(2), Some(16));
        assert_eq!(slot_letter(2), Some("B"));
        assert_eq!(slot_index_for_id(15), Some(1));
        assert!(slot_letter(3).is_none());
    }

    #[test]
    fn assign_and_clear_weapon_slots() {
        let mut catalog = catalog();
        assign_spell_to_weapon_slot(&mut catalog, "sword", 1, "custom_spell").unwrap();
        assert_eq!(
            catalog.loot_defs[0].fields[1].value.value_as_string(),
            Some("custom_spell")
        );
        assert_eq!(
            weapons_using_spell(&catalog, "custom_spell"),
            vec![
                WeaponSpellUse {
                    weapon_name: "sword".to_string(),
                    title: "sword title".to_string(),
                    slot_index: 1,
                },
                WeaponSpellUse {
                    weapon_name: "staff".to_string(),
                    title: "staff title".to_string(),
                    slot_index: 1,
                },
            ]
        );
        let cleared = clear_spell_from_all_weapons(&mut catalog, "custom_spell");
        assert_eq!(cleared, 2);
        assert!(weapons_using_spell(&catalog, "custom_spell").is_empty());
        clear_weapon_slot(&mut catalog, "staff", 0).unwrap();
        assert_eq!(weapon_slots(&catalog.loot_defs[1]), [None, None, None]);
    }

    #[test]
    fn variants_of_invalid_assignments_return_errors() {
        let mut catalog = catalog();
        assert!(assign_spell_to_weapon_slot(&mut catalog, "missing", 0, "x").is_err());
        assert!(assign_spell_to_weapon_slot(&mut catalog, "sword", 3, "x").is_err());
        let mut rune = weapon("rune", ["", "", ""]);
        rune.type_ = 7;
        catalog.loot_defs.push(rune);
        assert!(assign_spell_to_weapon_slot(&mut catalog, "rune", 0, "x").is_err());
    }

    trait FieldValueExt {
        fn value_as_string(&self) -> Option<&str>;
    }

    impl FieldValueExt for LootFieldValue {
        fn value_as_string(&self) -> Option<&str> {
            match self {
                LootFieldValue::String(value) => Some(value),
                _ => None,
            }
        }
    }
}
