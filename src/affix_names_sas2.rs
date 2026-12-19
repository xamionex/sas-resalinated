//! The passive item bonuses SaS2Resalter applies. Keep in step with `ItemBonusRules.cs` of the loader.

/// Affix id, label and whether the value is a fraction of 1 shown as a percentage.
pub type Bonus = (&'static str, &'static str, bool);

/// Heading and the bonuses under it.
pub const BONUS_GROUPS: [(&str, &[Bonus]); 6] = [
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
            ("MULT_SP_REGEN", "+% stamina recovery", true),
            ("MULT_POISE_REGEN", "+% poise recovery", true),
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

/// Label and unit of a bonus, or none when the loader does not support the id.
pub fn bonus(eid: &str) -> Option<&'static Bonus> {
    BONUS_GROUPS
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .find(|row| row.0 == eid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bonus_is_listed_once() {
        let ids: Vec<&str> = BONUS_GROUPS
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|row| row.0))
            .collect();
        let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(ids.len(), unique.len());
        assert!(bonus("ADD_MAX_HP").is_some() && bonus("MULT_PARRY_DURATION").is_none());
    }
}
