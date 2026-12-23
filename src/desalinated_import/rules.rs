//! Game rules of a mod: character sheet, globals and hit table. Rows equal to Desalinated's own are left to the game.

use super::baseline::{Baseline, same};
use super::canonical::number;
use super::{ImportedPreset, read_sjson, str_of, write_json_file};
use sas_parser::sidecars::{
    CharacterSheetFile, GlobalsFile, HitRow, HitTableFile, SIDECAR_SCHEMA_VERSION,
};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

const SHEET: &str = "characters/charactersheet.sjson";
const GLOBALS: &str = "characters/globals.sjson";
const HITS: &str = "hits/hitstable.sjson";

/// Where 2.1's flat rules went in 3.0: file, group, key and what to add to the number.
#[rustfmt::skip]
const LEGACY_RULES: &[(&str, &str, &str, &str, f64)] = &[
    ("ShareRareLootAndKeys", SHEET, "items", "Coop_RareLootAndKeysShared", 0.0),
    ("UniqueRings_On", SHEET, "items", "RingsDontStack", 0.0),
    ("StaticMPCosts_On", SHEET, "items", "FocusCostsAreStatic", 0.0),
    ("WeaponUpgrades_On", SHEET, "upgrades", "WeaponUpgradesEnabled", 0.0),
    ("ArmorUpgrades_On", SHEET, "upgrades", "ArmorUpgradesEnabled", 0.0),
    ("ShieldUpgrades_On", SHEET, "upgrades", "ShieldUpgradesEnabled", 0.0),
    ("ClassNodesGiveStats_On", SHEET, "skillTree", "ClassSkillsGiveStats", 0.0),
    ("MultiplicativeSkillAffix_On", SHEET, "scalingRules", "SkillAffixBonusesAreMultiplicative", 0.0),
    ("StatSoftCap_Val", SHEET, "scalingRules", "Stats_Softcap", 0.0),
    ("BlockDamToStamina_On", SHEET, "blockRules", "BlockDamageAbsorbedByStamina", 0.0),
    ("AdditiveShieldDefense_On", SHEET, "blockRules", "ShieldAddsDefense", 0.0),
    ("BlockStaminaRatio_Val", SHEET, "blockRules", "BlockStaggerStaminaMultiplier", 0.0),
    ("AllowNegativeStamina_On", SHEET, "stamina", "StaminaCanGoNegative", 0.0),
    ("RollStaminaCost_Val", SHEET, "stamina", "Cost_DodgeRoll", 0.0),
    ("JumpStaminaCost_Val", SHEET, "stamina", "Cost_Jump", 0.0),
    ("JumpBlockStaminaCost_Val", SHEET, "stamina", "Cost_BlockJump", 0.0),
    ("DartStaminaCost_Val", SHEET, "stamina", "Cost_DartBrand", 0.0),
    ("BlockStaminaRegenRatio", SHEET, "stamina", "Regen_BlockMultiplier", 0.0),
    ("SpecialRequestKickFlipDart_On", SHEET, "mobility", "DartBrandFrom_Kickflip_Uppercut", 0.0),
    ("PlayerRunSpeedBase_Val", SHEET, "mobility", "RunSpeed_BaseSpeed", 0.0),
    ("PlayerSpeedEquipFactor_Val", SHEET, "mobility", "RunSpeed_EquipFactor", 0.0),
    ("RedPotionBase_Val", SHEET, "sanctuary", "RedPotions", 0.0),
    ("BluePotionBase_Val", SHEET, "sanctuary", "BluePotions", 0.0),
    ("CreedItemOneBase_Val", SHEET, "sanctuary", "CreedItemOne", 0.0),
    ("CreedItemTwoBase_Val", SHEET, "sanctuary", "CreedItemTwo", 0.0),
    ("SanctuaryBonus_Val", SHEET, "sanctuary", "NPCSanctuaryMultiplier", 0.0),
    ("ChargeAtkDam_Val", SHEET, "chargeAttacks", "Melee_DamageRatio", 1.0),
    ("ChargeAtkStam_Val", SHEET, "chargeAttacks", "Melee_StaminaRatio", 1.0),
    ("DamageToWoundsRatio_Val", SHEET, "WoundsAndFatigue", "Wounds_DamageRatio", 0.0),
    ("MaxWoundingRatio_Val", SHEET, "WoundsAndFatigue", "Wounds_MaximumHP", 0.0),
    ("StaminaToFatigueRatio_Val", SHEET, "WoundsAndFatigue", "Fatigue_StaminaRatio", 0.0),
    ("MaxFatigueRatio_Val", SHEET, "WoundsAndFatigue", "Fatigue_MaxSP", 0.0),
    ("CharStaggerDurationRatio_Val", SHEET, "stagger", "Stagger_DurationRatio", 0.0),
    ("CharStaggerKnockbackRatio_Val", SHEET, "stagger", "Stagger_KnockbackRatio", 0.0),
    ("EnemyAtkVariance_Val", GLOBALS, "damageRules", "EnemyAtkVariance_Val", 0.0),
    ("DefiledBonusDamRatio_Val", GLOBALS, "defiledFlaskRules", "DefiledBonusDamageRatio", 0.0),
    ("BloodiedResistRatio_Val", GLOBALS, "defiledFlaskRules", "DefiledResistFactor", 0.0),
    ("PoisonBaseBuildup_Val", GLOBALS, "poisonDamageRules", "PoisonBaseBuildup_Val", 0.0),
    ("PoisonBurstDamRatio_Val", GLOBALS, "poisonDamageRules", "PoisonBurstDamRatio_Val", 0.0),
    ("PoisonDotRatio_Val", GLOBALS, "poisonDamageRules", "PoisonDotRatio_Val", 0.0),
    ("PoisonDuration_Val", GLOBALS, "poisonDamageRules", "PoisonDuration_Val", 0.0),
    ("FireBurstDamRatio_Val", GLOBALS, "fireDamageRules", "FireBurstDamRatio_Val", 0.0),
    ("FireDotRatio_Val", GLOBALS, "fireDamageRules", "FireDotRatio_Val", 0.0),
    ("FireDotDuration_Val", GLOBALS, "fireDamageRules", "FireDotDuration_Val", 0.0),
    ("FireBonuseWoundsRatio_Val", GLOBALS, "fireDamageRules", "FireBonusWoundsRatio_Val", 0.0),
    ("LitBurstDamRatio_Val", GLOBALS, "lightningDamageRules", "LitBurstDamRatio_Val", 0.0),
    ("LitDotRatio_Val", GLOBALS, "lightningDamageRules", "LitDotRatio_Val", 0.0),
    ("LitDotDuration_Val", GLOBALS, "lightningDamageRules", "LitDotDuration_Val", 0.0),
    ("LitDrainStaminaRatio_Val", GLOBALS, "lightningDamageRules", "LitDrainStaminaRatio_Val", 0.0),
    ("ArcaneBurstDamRatio", GLOBALS, "arcaneDamageRules", "ArcaneBurstDamRatio", 0.0),
    ("ArcaneDotRatio", GLOBALS, "arcaneDamageRules", "ArcaneDotRatio", 0.0),
    ("ArcaneDotDuration", GLOBALS, "arcaneDamageRules", "ArcaneDotDuration", 0.0),
    ("ArcaneGenFatigueRatio", GLOBALS, "arcaneDamageRules", "ArcaneAddFatigueRatio", 0.0),
];

/// Drop the keys of a grouped file that Desalinated ships with the same value.
fn changes(file: &str, groups: Map<String, Value>) -> BTreeMap<String, Value> {
    let base = Baseline::get().file(file);
    groups
        .into_iter()
        .filter_map(|(name, value)| {
            let base = base.and_then(|base| base.get(&name));
            match (value, base) {
                (Value::Object(mut keys), Some(Value::Object(base))) => {
                    keys.retain(|key, value| !base.get(key).is_some_and(|base| same(value, base)));
                    (!keys.is_empty()).then_some((name, Value::Object(keys)))
                }
                (value, Some(base)) if same(&value, base) => None,
                (value, _) => Some((name, value)),
            }
        })
        .collect()
}

fn object(value: Option<Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// The sheet and globals groups in a 2.1 `rules.sjson`.
fn legacy_rules(
    rules: &Map<String, Value>,
    imported: &mut ImportedPreset,
) -> [Map<String, Value>; 2] {
    let mut out = [Map::new(), Map::new()];
    for (key, value) in rules {
        let Some((_, file, group, name, add)) = LEGACY_RULES.iter().find(|rule| rule.0 == key)
        else {
            imported
                .summary
                .unmapped_field(&format!("rules.sjson: {key}"));
            continue;
        };
        let value = match number(value) {
            Some(value) if *add != 0.0 => (value + add).into(),
            _ => value.clone(),
        };
        let groups = &mut out[usize::from(*file == GLOBALS)];
        if let Value::Object(group) = groups.entry(*group).or_insert_with(|| Map::new().into()) {
            group.insert(name.to_string(), value);
        }
    }
    out
}

pub fn rules(root: &Path, imported: &mut ImportedPreset) {
    let mut sheet = object(read_sjson(root, SHEET, &mut imported.summary));
    let mut globals = object(read_sjson(root, GLOBALS, &mut imported.summary));
    let legacy = object(read_sjson(root, "rules/rules.sjson", &mut imported.summary));
    if !legacy.is_empty() {
        [sheet, globals] = legacy_rules(&legacy, imported);
    }
    let mut formulas = object(read_sjson(
        root,
        "rules/formulas.sjson",
        &mut imported.summary,
    ));
    formulas.retain(|key, value| {
        !crate::character_sheet::FORMULA_DEFS
            .iter()
            .any(|(name, usual)| name == key && value.as_str() == Some(usual))
    });
    let mut groups = changes(SHEET, sheet);
    if !formulas.is_empty() {
        groups.insert(
            crate::character_sheet::FORMULAS_GROUP.into(),
            Value::Object(formulas),
        );
    }
    imported
        .summary
        .mapped("character sheet groups", groups.len());
    if !groups.is_empty() {
        let file = CharacterSheetFile {
            schema_version: SIDECAR_SCHEMA_VERSION,
            groups,
        };
        let _ = write_json_file(imported, crate::sidecars::CHARACTER_SHEET_FILE, &file);
    }
    let groups = changes(GLOBALS, globals);
    imported.summary.mapped("global rule groups", groups.len());
    if !groups.is_empty() {
        let file = GlobalsFile {
            schema_version: SIDECAR_SCHEMA_VERSION,
            groups,
        };
        let _ = write_json_file(imported, crate::sidecars::GLOBALS_FILE, &file);
    }
}

fn hit_row(row: &Map<String, Value>) -> HitRow {
    let read = |keys: [&str; 2], fallback: f64| {
        keys.iter()
            .find_map(|key| row.get(*key))
            .and_then(number)
            .unwrap_or(fallback) as f32
    };
    HitRow {
        damage_percent: read(["damagePercent", "hitRatio"], 1.0) * 100.0,
        stagger_add: read(["staggerAdd", "staggerBonus"], 0.0),
        stamina_cost: read(["staminaCost", ""], 0.0),
        stamina_cost_one_hand: read(["staminaCostOneHand", ""], 0.0),
        stamina_regen_freeze: read(["staminaRegenFreeze", "staminaFreeze"], 0.0),
    }
}

pub fn hit_table(root: &Path, imported: &mut ImportedPreset) {
    let Some(Value::Array(rows)) = read_sjson(root, HITS, &mut imported.summary) else {
        return;
    };
    let close = |a: f32, b: f32| (a - b).abs() < 0.001;
    let mut triggers = BTreeMap::new();
    for row in rows.iter().filter_map(Value::as_object) {
        let name = str_of(row.get("name"), "").trim();
        let Some(old) = Baseline::get().row(HITS, name).map(hit_row) else {
            // 2.1 also lists monster attacks and ammo, which the loader cannot change.
            imported.summary.skipped(
                "hit table rows of 2.1 that 3.0 and the loader do not have",
                name,
            );
            continue;
        };
        let new = hit_row(row);
        let unchanged = {
            close(old.damage_percent, new.damage_percent)
                && close(old.stagger_add, new.stagger_add)
                && close(old.stamina_cost, new.stamina_cost)
                && close(old.stamina_cost_one_hand, new.stamina_cost_one_hand)
                && close(old.stamina_regen_freeze, new.stamina_regen_freeze)
        };
        if !unchanged {
            triggers.insert(name.to_string(), new);
        }
    }
    imported.summary.mapped("hit table rows", triggers.len());
    if !triggers.is_empty() {
        let file = HitTableFile {
            schema_version: SIDECAR_SCHEMA_VERSION,
            triggers,
        };
        let _ = write_json_file(imported, crate::sidecars::HIT_TABLE_FILE, &file);
    }
}
