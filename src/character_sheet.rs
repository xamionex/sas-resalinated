//! Desalinated Character Sheet group and field definitions with vanilla defaults.
use sas_parser::sidecars::AffixDef;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetValue {
    Bool(bool),
    Number(f64),
    Point(f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetFieldKind {
    Bool,
    Number,
    Point,
}

#[derive(Clone, Copy, Debug)]
pub struct SheetField {
    pub key: &'static str,
    pub kind: SheetFieldKind,
    pub default: SheetValue,
}

#[derive(Clone, Copy, Debug)]
pub struct SheetGroup {
    pub key: &'static str,
    pub label: &'static str,
    pub fields: &'static [SheetField],
}

pub const CHAR_AFFIXES_KEY: &str = "charAffixes";
pub const FORMULAS_GROUP: &str = "formulas";

pub const SHEET_GROUPS: &[SheetGroup] = &[
    SheetGroup {
        key: "charStats",
        label: "CharStats",
        fields: &[
            SheetField { key: "strength", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "dexterity", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "magic", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "endurance", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "willpower", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "wisdom", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "health", kind: SheetFieldKind::Number, default: SheetValue::Number(100.0) },
            SheetField { key: "focus", kind: SheetFieldKind::Number, default: SheetValue::Number(15.0) },
            SheetField { key: "stamina", kind: SheetFieldKind::Number, default: SheetValue::Number(30.0) },
            SheetField { key: "equipload", kind: SheetFieldKind::Number, default: SheetValue::Number(35.0) },
            SheetField { key: "droprate", kind: SheetFieldKind::Number, default: SheetValue::Number(25.0) },
            SheetField { key: "maxLevel", kind: SheetFieldKind::Number, default: SheetValue::Number(549.0) },
        ],
    },
    SheetGroup {
        key: "scalingRules",
        label: "ScalingRules",
        fields: &[
            SheetField { key: "Stats_Softcap", kind: SheetFieldKind::Number, default: SheetValue::Number(50.0) },
            SheetField { key: "Stats_SoftcapRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.1) },
            SheetField { key: "Stats_SoftercapRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.5) },
            SheetField { key: "CustomDualStatsOn", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "Stats_DualWeaponSoftcap", kind: SheetFieldKind::Number, default: SheetValue::Number(30.0) },
            SheetField { key: "Stats_TriWeaponSoftcap", kind: SheetFieldKind::Number, default: SheetValue::Number(22.0) },
            SheetField { key: "Stats_QuadWeaponSoftcap", kind: SheetFieldKind::Number, default: SheetValue::Number(18.0) },
            SheetField { key: "glovesFistScalingOn", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "heathPerLevel", kind: SheetFieldKind::Number, default: SheetValue::Number(2.0) },
            SheetField { key: "healthPerVit", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "defensePerLevel", kind: SheetFieldKind::Number, default: SheetValue::Number(1.125) },
            SheetField { key: "focusPerWill", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "staminaPerWill", kind: SheetFieldKind::Number, default: SheetValue::Number(10.0) },
            SheetField { key: "dropratePerWill", kind: SheetFieldKind::Number, default: SheetValue::Number(3.0) },
            SheetField { key: "dropratePerLuck", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "loadPerEnd", kind: SheetFieldKind::Number, default: SheetValue::Number(1.5) },
            SheetField { key: "BuffAffixBonusesAreMultiplicative", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "SkillAffixBonusesAreMultiplicative", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "CharAffixBonusesAreMultiplicative", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
        ],
    },
    SheetGroup {
        key: "sanctuary",
        label: "Sanctuary",
        fields: &[
            SheetField { key: "RedPotions", kind: SheetFieldKind::Number, default: SheetValue::Number(3.0) },
            SheetField { key: "BluePotions", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "CreedItemOne", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "CreedItemTwo", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "CreedItemThree", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "CreedItemFour", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "NPCSanctuaryMultiplier", kind: SheetFieldKind::Number, default: SheetValue::Number(0.1) },
        ],
    },
    SheetGroup {
        key: "items",
        label: "Items",
        fields: &[
            SheetField { key: "RingsDontStack", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "Coop_RareLootAndKeysShared", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "ItemDropsAlternateFormula", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "FocusCostsAreStatic", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "DisableTwohandStrengthBoost", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "DisableTwohandStaggerBoost", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "InactiveLoadoutCostsEquipLoad", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "DisableArrowDropsFromKills", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
        ],
    },
    SheetGroup {
        key: "upgrades",
        label: "Upgrades",
        fields: &[
            SheetField { key: "WeaponUpgradesEnabled", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "ArmorUpgradesEnabled", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "ShieldUpgradesEnabled", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "MaxItemRank", kind: SheetFieldKind::Number, default: SheetValue::Number(7.0) },
        ],
    },
    SheetGroup {
        key: "skillTree",
        label: "SkillTree",
        fields: &[
            SheetField { key: "ClassSkillsGiveStats", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
        ],
    },
    SheetGroup {
        key: "blockRules",
        label: "BlockRules",
        fields: &[
            SheetField { key: "BlockDamageAbsorbedByStamina", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "BlockStaminaDamageOverflowRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "ShieldAddsDefense", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "BlockIsDirectional", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "ArmorBenefitsBlock", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "BlockBaseStaminaCost", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "BlockStaggerStaminaMultiplier", kind: SheetFieldKind::Number, default: SheetValue::Number(2.0) },
            SheetField { key: "BlockStaminaRegenPause", kind: SheetFieldKind::Number, default: SheetValue::Number(1.0) },
        ],
    },
    SheetGroup {
        key: "stamina",
        label: "Stamina",
        fields: &[
            SheetField { key: "Regen", kind: SheetFieldKind::Number, default: SheetValue::Number(180.0) },
            SheetField { key: "Regen_EquipFactor", kind: SheetFieldKind::Number, default: SheetValue::Number(60.0) },
            SheetField { key: "Regen_BlockMultiplier", kind: SheetFieldKind::Number, default: SheetValue::Number(0.1875) },
            SheetField { key: "Regen_PauseFactor", kind: SheetFieldKind::Number, default: SheetValue::Number(1.0) },
            SheetField { key: "Cost_DodgeRoll", kind: SheetFieldKind::Number, default: SheetValue::Number(40.0) },
            SheetField { key: "Cost_Jump", kind: SheetFieldKind::Number, default: SheetValue::Number(5.0) },
            SheetField { key: "Cost_BlockJump", kind: SheetFieldKind::Number, default: SheetValue::Number(15.0) },
            SheetField { key: "Cost_DartBrand", kind: SheetFieldKind::Number, default: SheetValue::Number(30.0) },
            SheetField { key: "StaminaCanGoNegative", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
        ],
    },
    SheetGroup {
        key: "mobility",
        label: "Mobility",
        fields: &[
            SheetField { key: "RunSpeed_BaseSpeed", kind: SheetFieldKind::Number, default: SheetValue::Number(500.0) },
            SheetField { key: "RunSpeed_EquipFactor", kind: SheetFieldKind::Number, default: SheetValue::Number(150.0) },
            SheetField { key: "DartBrandFrom_Kickflip_Uppercut", kind: SheetFieldKind::Bool, default: SheetValue::Bool(true) },
            SheetField { key: "Roll_Fast", kind: SheetFieldKind::Number, default: SheetValue::Number(0.25) },
            SheetField { key: "Roll_Normal", kind: SheetFieldKind::Number, default: SheetValue::Number(0.5) },
            SheetField { key: "Roll_Slow", kind: SheetFieldKind::Number, default: SheetValue::Number(0.75) },
            SheetField { key: "Roll_Clunky", kind: SheetFieldKind::Number, default: SheetValue::Number(1.0) },
        ],
    },
    SheetGroup {
        key: "chargeAttacks",
        label: "ChargeAttacks",
        fields: &[
            SheetField { key: "Melee_DamageRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.25) },
            SheetField { key: "Melee_StaminaRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.25) },
            SheetField { key: "Melee_StaggerRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.25) },
            SheetField { key: "Melee_StaggerBonus", kind: SheetFieldKind::Number, default: SheetValue::Number(10.0) },
            SheetField { key: "Melee_ShieldBreakerPoiseBonus", kind: SheetFieldKind::Number, default: SheetValue::Number(50.0) },
            SheetField { key: "Bow_BowsUseChargeup", kind: SheetFieldKind::Bool, default: SheetValue::Bool(false) },
            SheetField { key: "Bow_DamageRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(2.0) },
            SheetField { key: "Bow_ArrowDistanceRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.5) },
            SheetField { key: "Bow_BowAimDurationRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.0) },
        ],
    },
    SheetGroup {
        key: "WoundsAndFatigue",
        label: "WoundsAndFatigue",
        fields: &[
            SheetField { key: "Wounds_DamageRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.1) },
            SheetField { key: "Wounds_MaximumHP", kind: SheetFieldKind::Number, default: SheetValue::Number(0.5) },
            SheetField { key: "Fatigue_StaminaRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0025) },
            SheetField { key: "Fatigue_MaxSP", kind: SheetFieldKind::Number, default: SheetValue::Number(0.5) },
        ],
    },
    SheetGroup {
        key: "stagger",
        label: "Stagger",
        fields: &[
            SheetField { key: "Stagger_DurationRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.0) },
            SheetField { key: "Stagger_KnockbackRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(1.0) },
            SheetField { key: "Stagger_BigHitPoiseRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
            SheetField { key: "Stagger_BigHitWeightRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.0) },
        ],
    },
    SheetGroup {
        key: "deathRespawn",
        label: "DeathRespawn",
        fields: &[
            SheetField { key: "Death_GoldLossRatio", kind: SheetFieldKind::Number, default: SheetValue::Number(0.1) },
            SheetField { key: "Respawn_StartingLocation", kind: SheetFieldKind::Point, default: SheetValue::Point(3377.0, 4951.0) },
            SheetField { key: "Respawn_DefaultLocation", kind: SheetFieldKind::Point, default: SheetValue::Point(900.0, 14800.0) },
        ],
    },
    SheetGroup {
        key: "fallDamage",
        label: "FallDamage",
        fields: &[
            SheetField { key: "fall_Pain", kind: SheetFieldKind::Number, default: SheetValue::Number(0.25) },
            SheetField { key: "fall_LedgePain", kind: SheetFieldKind::Number, default: SheetValue::Number(0.49) },
            SheetField { key: "fall_GreaterPain", kind: SheetFieldKind::Number, default: SheetValue::Number(0.49) },
            SheetField { key: "fall_DeathAltPain", kind: SheetFieldKind::Number, default: SheetValue::Number(0.99) },
        ],
    },];

/// SaS2 constants that SaS2Resalter reads, with the game's values. Loss ratios are limited to 0 to 1.
pub const SAS2_SHEET_GROUPS: &[SheetGroup] = &[
    SheetGroup {
        key: "charStats",
        label: "CharStats",
        fields: &[
            number("health", 83.0),
            number("stamina", 62.0),
            number("focus", 10.0),
            number("equipload", 14.0),
        ],
    },
    SheetGroup {
        key: "scalingRules",
        label: "ScalingRules",
        fields: &[
            number("Stats_Softcap", 40.0),
            number("Stats_SoftcapRatio", 0.25),
            number("healthPerVit", 2.0),
        ],
    },
    SheetGroup {
        key: "stamina",
        label: "Stamina",
        fields: &[
            number("Regen", 35.0),
            number("Regen_EquipFactor", 5.0),
            number("Cost_DodgeRoll", 15.0),
            number("Cost_Sprint", 7.5),
        ],
    },
    SheetGroup {
        key: "mobility",
        label: "Mobility",
        fields: &[
            number("RunSpeed_BaseSpeed", 450.0),
            number("Roll_Fast", 0.25),
            number("Roll_Normal", 0.5),
            number("Roll_Slow", 0.75),
            number("Roll_Clunky", 1.0),
        ],
    },
    SheetGroup {
        key: "blockRules",
        label: "BlockRules",
        fields: &[
            number("BlockStaggerStaminaMultiplier", 1.25),
        ],
    },
    SheetGroup {
        key: "parry",
        label: "Parry",
        fields: &[
            number("Parry_Window", 0.15),
        ],
    },
    SheetGroup {
        key: "deathRespawn",
        label: "DeathRespawn",
        fields: &[
            number("Death_XPLossRatio", 1.0),
            number("Death_SilverLossRatio", 0.5),
        ],
    },
    SheetGroup {
        key: "shop",
        label: "Shop",
        fields: &[
            number("SellRatio", 0.5),
        ],
    },
    SheetGroup {
        key: "levelRules",
        label: "LevelRules",
        fields: &[
            number("MaxLevel", 999.0),
        ],
    },
    SheetGroup {
        key: "fallDamage",
        label: "FallDamage",
        fields: &[
            number("fall_Threshold", 800.0),
            number("fall_Divisor", 3000.0),
        ],
    },
];

const fn number(key: &'static str, value: f64) -> SheetField {
    SheetField {
        key,
        kind: SheetFieldKind::Number,
        default: SheetValue::Number(value),
    }
}

pub const FORMULA_DEFS: &[(&str, &str)] = &[
    (
        "CharHealthPool_Formula",
        "lvl > 40 ? (2 * (40 + 0.5 * (lvl-40)) + 100) : lvl*2 + 100",
    ),
    ("CharFocusPool_Formula", "5*will + 20"),
    ("CharStaminaPool_Formula", "10*will + 35"),
    ("CharEquipPool_Formula", "2*end + 20"),
    (
        "SoftCapStat_Formula",
        "vala > valb ? valb + (vala - valb) * 0.1 : vala",
    ),
    (
        "SofterCapStat_Formula",
        "vala > valb ? valb + (vala - valb) * 0.3 : vala",
    ),
    ("CharResistAll_Formula", "1.125*lvl"),
    ("StaminaRegen_Formula", "eqp < 1 ? (180 - 60 * eqp) : 45"),
    ("ChargeAtkDam_Formula", "vala * valb"),
    ("ChargeAtkAddStagger_Formula", "50 * vala"),
    ("DropRate_Formula", "(vala / 100) * (valb / (valb + 200))"),
    ("MagicCost_Formula", "vala * (0.55*eqp + 0.45)"),
    ("IncantCost_Formula", "vala * (0.65*eqp + 0.35)"),
    ("PrayerCost_Formula", "vala * (0.5*(1-eqp) + 0.5)"),
    ("WeaponSpellPower_Formula", "vala * (valb * scalew + 0.5)"),
    ("ElemFeedbackDamage_Formula", "0.25*(hp-wds)"),
];

pub fn default_char_affixes() -> Vec<AffixDef> {
    vec![AffixDef {
        eid: "NONE".into(),
        value: "0".into(),
        duration: "0".into(),
        property: "0".into(),
    }]
}

pub fn char_affixes_value() -> serde_json::Value {
    serde_json::to_value(default_char_affixes()).unwrap_or(serde_json::Value::Array(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_definitions_cover_all_desalinated_groups() {
        assert_eq!(SHEET_GROUPS.len(), 14);
        let fields: usize = SHEET_GROUPS.iter().map(|group| group.fields.len()).sum();
        assert_eq!(fields, 99);
        let respawn = SHEET_GROUPS
            .iter()
            .find(|group| group.key == "deathRespawn")
            .unwrap();
        assert!(respawn.fields.iter().any(|field| {
            field.key == "Respawn_StartingLocation"
                && field.default == SheetValue::Point(3377.0, 4951.0)
        }));
        let sas2: usize = SAS2_SHEET_GROUPS.iter().map(|group| group.fields.len()).sum();
        assert_eq!(sas2, 24);
        assert_eq!(default_char_affixes()[0].eid, "NONE");
        assert_eq!(FORMULA_DEFS.len(), 16);
    }
}
