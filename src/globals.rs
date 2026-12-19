//! Desalinated globals group and field definitions with vanilla defaults.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlobalValue {
    Bool(bool),
    Number(f64),
}

impl GlobalValue {
    pub fn to_json(self) -> Value {
        match self {
            GlobalValue::Bool(value) => Value::Bool(value),
            GlobalValue::Number(value) => serde_json::Number::from_f64(value)
                .map(Value::Number)
                .unwrap_or(Value::Null),
        }
    }

    pub fn as_bool(self) -> Option<bool> {
        match self {
            GlobalValue::Bool(value) => Some(value),
            GlobalValue::Number(_) => None,
        }
    }

    pub fn as_number(self) -> Option<f64> {
        match self {
            GlobalValue::Number(value) => Some(value),
            GlobalValue::Bool(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GlobalField {
    pub key: &'static str,
    pub default: GlobalValue,
}

#[derive(Clone, Copy, Debug)]
pub struct GlobalGroup {
    pub key: &'static str,
    pub label: &'static str,
    pub fields: &'static [GlobalField],
}

pub const GLOBALS_GROUPS: &[GlobalGroup] = &[
    GlobalGroup {
        key: "damageRules",
        label: "Damage Rules",
        fields: &[
            GlobalField { key: "UsePlayerWeaponVariance", default: GlobalValue::Bool(true) },
            GlobalField { key: "UseEnemyDamageVariance", default: GlobalValue::Bool(false) },
            GlobalField { key: "EnemyAtkVariance_Val", default: GlobalValue::Number(0.0) },
            GlobalField { key: "BuffsIgnoreBlock", default: GlobalValue::Bool(true) },
        ],
    },
    GlobalGroup {
        key: "defenseRules",
        label: "Defense Rules",
        fields: &[
            GlobalField { key: "ArmorDefenseDivisor", default: GlobalValue::Number(200.0) },
            GlobalField { key: "ArmorPoiseDivisor", default: GlobalValue::Number(40.0) },
            GlobalField { key: "UseEnemyEvade", default: GlobalValue::Bool(false) },
            GlobalField { key: "MaxEvadeChance", default: GlobalValue::Number(0.0) },
        ],
    },
    GlobalGroup {
        key: "staggerMonsterRules",
        label: "Stagger Monster Rules",
        fields: &[
            GlobalField { key: "Stagger_EnemyPoiseBreakResetRatio", default: GlobalValue::Number(1.0) },
            GlobalField { key: "Stagger_EnemyPoiseResetDecayTime", default: GlobalValue::Number(4.0) },
            GlobalField { key: "Stagger_EnemyDurationRatio", default: GlobalValue::Number(1.0) },
            GlobalField { key: "Stagger_EnemyKnockbackRatio", default: GlobalValue::Number(1.0) },
        ],
    },
    GlobalGroup {
        key: "defiledFlaskRules",
        label: "Defiled Flask Rules",
        fields: &[
            GlobalField { key: "DefiledBonusDamageRatio", default: GlobalValue::Number(0.25) },
            GlobalField { key: "DefiledResistFactor", default: GlobalValue::Number(0.0) },
        ],
    },
    GlobalGroup {
        key: "poisonDamageRules",
        label: "Poison Damage Rules",
        fields: &[
            GlobalField { key: "PoisonBaseBuildup_Val", default: GlobalValue::Number(1.0) },
            GlobalField { key: "PoisonBurstDamRatio_Val", default: GlobalValue::Number(0.0) },
            GlobalField { key: "PoisonDotRatio_Val", default: GlobalValue::Number(2.0) },
            GlobalField { key: "PoisonDuration_Val", default: GlobalValue::Number(20.0) },
        ],
    },
    GlobalGroup {
        key: "fireDamageRules",
        label: "Fire Damage Rules",
        fields: &[
            GlobalField { key: "FireBurstDamRatio_Val", default: GlobalValue::Number(0.75) },
            GlobalField { key: "FireDotRatio_Val", default: GlobalValue::Number(0.25) },
            GlobalField { key: "FireDotDuration_Val", default: GlobalValue::Number(1.0) },
            GlobalField { key: "FireBonusWoundsRatio_Val", default: GlobalValue::Number(0.025) },
        ],
    },
    GlobalGroup {
        key: "lightningDamageRules",
        label: "Lightning Damage Rules",
        fields: &[
            GlobalField { key: "LitBurstDamRatio_Val", default: GlobalValue::Number(0.75) },
            GlobalField { key: "LitDotRatio_Val", default: GlobalValue::Number(0.25) },
            GlobalField { key: "LitDotDuration_Val", default: GlobalValue::Number(0.25) },
            GlobalField { key: "LitDrainStaminaRatio_Val", default: GlobalValue::Number(0.05) },
        ],
    },
    GlobalGroup {
        key: "arcaneDamageRules",
        label: "Arcane Damage Rules",
        fields: &[
            GlobalField { key: "ArcaneBurstDamRatio", default: GlobalValue::Number(1.0) },
            GlobalField { key: "ArcaneDotRatio", default: GlobalValue::Number(0.0) },
            GlobalField { key: "ArcaneDotDuration", default: GlobalValue::Number(0.25) },
            GlobalField { key: "ArcaneAddFatigueRatio", default: GlobalValue::Number(0.0) },
        ],
    },
];

/// SaS2 rules read by SaS2Resalter. Status values are ratios on the game's own numbers.
pub const SAS2_GLOBALS_GROUPS: &[GlobalGroup] = &[
    GlobalGroup {
        key: "defenseRules",
        label: "Defense Rules",
        fields: &[number("ArmorDefenseDivisor", 100.0)],
    },
    GlobalGroup {
        key: "staggerMonsterRules",
        label: "Stagger Monster Rules",
        fields: &[
            number("Stagger_EnemyPoiseBreakResetRatio", 1.0),
            number("Stagger_EnemyPoiseRegenRatio", 1.0),
            number("Stagger_EnemyKnockbackRatio", 1.0),
        ],
    },
    GlobalGroup {
        key: "poisonRules",
        label: "Poisoned",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0), number("BuildupRatio", 1.0), number("ThresholdRatio", 1.0)],
    },
    GlobalGroup {
        key: "burningRules",
        label: "Burning",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0)],
    },
    GlobalGroup {
        key: "frozenRules",
        label: "Frozen",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0), number("BuildupRatio", 1.0), number("ThresholdRatio", 1.0)],
    },
    GlobalGroup {
        key: "electrifiedRules",
        label: "Electrified",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0)],
    },
    GlobalGroup {
        key: "confusedRules",
        label: "Confused",
        fields: &[number("DurationRatio", 1.0), number("BuildupRatio", 1.0), number("ThresholdRatio", 1.0)],
    },
    GlobalGroup {
        key: "fungusRules",
        label: "Fungused",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0), number("BuildupRatio", 1.0), number("ThresholdRatio", 1.0)],
    },
    GlobalGroup {
        key: "chilledRules",
        label: "Chilled",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0)],
    },
    GlobalGroup {
        key: "shockedRules",
        label: "Shocked",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0), number("BuildupRatio", 1.0), number("ThresholdRatio", 1.0)],
    },
    GlobalGroup {
        key: "cursedRules",
        label: "Cursed",
        fields: &[number("DamageRatio", 1.0), number("DurationRatio", 1.0), number("BuildupRatio", 1.0), number("ThresholdRatio", 1.0)],
    },
];

const fn number(key: &'static str, value: f64) -> GlobalField {
    GlobalField {
        key,
        default: GlobalValue::Number(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globals_definitions_cover_all_desalinated_groups() {
        assert_eq!(GLOBALS_GROUPS.len(), 8);
        let fields: usize = GLOBALS_GROUPS.iter().map(|group| group.fields.len()).sum();
        assert_eq!(fields, 30);
        let sas2: usize = SAS2_GLOBALS_GROUPS.iter().map(|group| group.fields.len()).sum();
        assert_eq!((SAS2_GLOBALS_GROUPS.len(), sas2), (11, 33));
        let flash = GLOBALS_GROUPS
            .iter()
            .find(|group| group.key == "damageRules")
            .unwrap();
        assert_eq!(
            flash.fields[0].default,
            GlobalValue::Bool(true)
        );
        let arcane = GLOBALS_GROUPS
            .iter()
            .find(|group| group.key == "arcaneDamageRules")
            .unwrap();
        assert_eq!(arcane.fields[0].default, GlobalValue::Number(1.0));
    }
}
