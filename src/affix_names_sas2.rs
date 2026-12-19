//! The item bonuses SaS2Resalter applies. Keep in step with `ItemBonusRules.cs` of the loader.

/// Affix id, label and whether the value is a fraction of 1 shown as a percentage.
pub type Bonus = (&'static str, &'static str, bool);

/// Heading and the bonuses under it.
pub const BONUS_GROUPS: [(&str, &[Bonus]); 7] = [
    (
        "Pools",
        &[
            ("ADD_MAX_HP", "+ max health", false),
            ("ADD_MAX_MP", "+ max focus", false),
            ("ADD_MAX_SP", "+ max stamina", false),
            ("MULT_MAX_HP", "+% max health", true),
            ("MULT_MAX_MP", "+% max focus", true),
            ("MULT_MAX_SP", "+% max stamina", true),
            ("ADD_EQUIP_LOAD", "+ equip load", false),
        ],
    ),
    (
        "Attack",
        &[
            ("MULT_ALL_TYPE_ATK", "+% all damage", true),
            ("MULT_MELEE_ATK_DAM", "+% melee damage", true),
            ("MULT_RANGED_ATK_DAM", "+% ranged damage", true),
            ("MULT_RUNIC_ATK_DAM", "+% runic damage", true),
            ("MULT_ALCHEMY_DAM", "+% alchemy damage", true),
            ("MULT_ATK_SPEED", "+% attack speed", true),
            ("MULT_ATK_SLIDE", "Slide forward on attack", true),
            ("MULT_STAGGER_ATK", "+% poise damage", true),
            ("MULT_MELEE_ATK_REACH", "+% melee reach", true),
            ("MULT_STAM_COST", "+% attack stamina cost", true),
            ("MULT_RAGE_GAIN", "+% rage buildup", true),
            ("CHANCE_FREE_AMMO", "Chance to keep ammo", true),
        ],
    ),
    (
        "Damage against",
        &[
            ("MULT_DAM_VS_MAGES", "Mages +%", true),
            ("MULT_DAM_VS_MINIONS", "Minions +%", true),
            ("MULT_DAM_VS_UNDEAD", "Undead +%", true),
            ("MULT_DAM_VS_MOBS", "Mobs +%", true),
            ("MULT_DAM_VS_GUARDIANS", "Guardians +%", true),
            ("MULT_DAM_VS_HAZEBURNT", "Hazeburnt +%", true),
            ("MULT_DAM_VS_PLAYERS", "Players +%", true),
        ],
    ),
    (
        "Defense",
        &[
            ("ADD_PHYS_DEF", "+ physical defense", false),
            ("ADD_FIRE_DEF", "+ fire defense", false),
            ("ADD_COLD_DEF", "+ cold defense", false),
            ("ADD_POISON_DEF", "+ poison defense", false),
            ("ADD_LIGHT_DEF", "+ light defense", false),
            ("ADD_DARK_DEF", "+ dark defense", false),
            ("ADD_ELEM_DEF", "+ fire, cold, light and dark", false),
            ("ADD_ALL_DEF", "+ all defense", false),
            ("ADD_STAGGER_DEF", "+ poise", false),
            ("MULT_DAM_REDUCTION", "+% damage reduction", true),
        ],
    ),
    (
        "Recovery",
        &[
            ("ADD_HP_REGEN", "+ health per second", false),
            ("ADD_MP_REGEN", "+ focus per second", false),
            ("ADD_SP_REGEN", "+ stamina per second", false),
            ("MULT_SP_REGEN", "+% stamina recovery", true),
            ("MULT_POISE_REGEN", "+% poise recovery", true),
        ],
    ),
    (
        "Movement and defense timing",
        &[
            ("MULT_RUNSPEED", "+% run speed", true),
            ("ADD_RUNSPEED", "+ run speed", false),
            ("MULT_PARRY_DURATION", "+% parry window", true),
            ("MULT_FALL_DAMAGE_REDUCT", "Less fall damage", true),
            ("ON_FALL_NO_DEATH", "Survive falls (set 1)", false),
        ],
    ),
    (
        "Loot",
        &[
            ("ADD_MORE_ITEMS", "+ item find", false),
            ("MULT_MORE_GOLD", "+% silver", true),
            ("MULT_MORE_SALT", "+% salt", true),
            ("MULT_SILVER_SAVE", "+% silver kept on death", true),
            ("MULT_SALT_SAVE", "+% salt kept on death", true),
        ],
    ),
];

/// Bonuses given when something happens, under one heading per event.
pub const TRIGGER_GROUPS: [(&str, &[Bonus]); 5] = [
    (
        "On hit",
        &[
            ("ADD_HP_HIT", "+ health", false),
            ("ADD_MP_HIT", "+ focus", false),
            ("ADD_SP_HIT", "+ stamina", false),
            ("ADD_SALT_HIT", "+ salt", false),
            ("ADD_GOLD_HIT", "+ silver", false),
            ("ADD_HP_HIT_PERCENT", "+ health, share of damage", true),
            ("ADD_MP_HIT_PERCENT", "+ focus, share of damage", true),
            ("ADD_SP_HIT_PERCENT", "+ stamina, share of damage", true),
            ("ADD_POISON_BUILDUP_HIT", "Poison the enemy", false),
            ("ADD_PLAYER_POISON_HIT", "Poison yourself", false),
        ],
    ),
    (
        "On kill",
        &[
            ("ADD_HP_KILL", "+ health", false),
            ("ADD_MP_KILL", "+ focus", false),
            ("ADD_SP_KILL", "+ stamina", false),
            ("ADD_SALT_KILL", "+ salt", false),
            ("ADD_GOLD_KILL", "+ silver", false),
            ("ADD_PLAYER_POISON_KILL", "Poison yourself", false),
        ],
    ),
    (
        "On parry",
        &[
            ("ADD_HP_PARRY", "+ health", false),
            ("ADD_MP_PARRY", "+ focus", false),
            ("ADD_SP_PARRY", "+ stamina", false),
            ("ADD_SALT_PARRY", "+ salt", false),
            ("ADD_GOLD_PARRY", "+ silver", false),
            ("ADD_POISON_PARRY", "Poison the enemy", false),
        ],
    ),
    (
        "On block",
        &[
            ("ADD_HP_BLOCK", "+ health", false),
            ("ADD_MP_BLOCK", "+ focus", false),
            ("ADD_SP_BLOCK", "+ stamina", false),
            ("ADD_SALT_BLOCK", "+ salt", false),
            ("ADD_GOLD_BLOCK", "+ silver", false),
            ("ADD_POISON_BLOCK", "Poison the enemy", false),
            ("ADD_PLAYER_POISON_BLOCK", "Poison yourself", false),
            ("MULT_THORNS_BLOCK", "Reflect share of damage taken", true),
        ],
    ),
    (
        "When hit",
        &[
            ("ADD_HP_GETHIT", "+ health", false),
            ("ADD_MP_GETHIT", "+ focus", false),
            ("ADD_SP_GETHIT", "+ stamina", false),
            ("ADD_SALT_GETHIT", "+ salt", false),
            ("ADD_GOLD_GETHIT", "+ silver", false),
            ("ADD_POISON_GETHIT", "Poison the enemy", false),
            ("MULT_THORNS_GETHIT", "Reflect share of damage taken", true),
        ],
    ),
];

/// Every bonus of both tables.
pub fn all_bonuses() -> impl Iterator<Item = &'static Bonus> {
    BONUS_GROUPS
        .iter()
        .chain(&TRIGGER_GROUPS)
        .flat_map(|(_, rows)| rows.iter())
}

/// Label and unit of a bonus, or none when the loader does not support the id.
pub fn bonus(eid: &str) -> Option<&'static Bonus> {
    all_bonuses().find(|row| row.0 == eid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bonus_is_listed_once() {
        let ids: Vec<&str> = all_bonuses().map(|row| row.0).collect();
        let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(ids.len(), unique.len());
        assert!(bonus("ADD_MAX_HP").is_some() && bonus("ADD_HP_KILL").is_some() && bonus("MULT_NOT_A_BONUS").is_none());
    }
}
