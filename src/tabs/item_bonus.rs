//! Bonus, Shoots and Pierce fields of the SaS1 Items tab.
//!
//! These are friendlier views of the item's affixes and action effect in item_ext.json, which SaS1Resalter applies.

use crate::tabs::bonus_value::{Variable, formula_help, value_field};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sas1::catalog::LootDef;
use sas_parser::sas1::loot_names;
use sas_parser::sidecars::{AffixDef, ItemExt};
use serde_json::Value;

/// Weapon types of the game's `LootDef.type`.
const BOW: i32 = 8;
const CROSSBOW: i32 = 9;
const FLINTLOCK: i32 = 14;
const GUNBLADE: i32 = 18;

const MISSILE_OVERRIDE: &str = "WEAPON_MISSILE_EFFECT_OVERRIDE";
const GUNBLADE_OVERRIDE: &str = "GUNBLADE_RANGED_OVERRIDE";
const ARROW_PIERCE: &str = "CHANCE_PIERCING_ARROWS";

/// Shot effects built into SaS1Resalter.
pub const SHOT_EFFECTS: [&str; 12] = [
    "litBolt",
    "litBoltSingle",
    "litArc",
    "flashFire",
    "fireball",
    "darkCoil",
    "darkCoilSingle",
    "darkSwarm",
    "darkSwarmSingle",
    "poisonGas",
    "poisonGasInstant",
    "holyRay",
];

const CUSTOM_SHOTS: &str = "sas1_custom_shots";

/// Names of the preset's custom projectiles, offered next to the built in effects.
pub fn set_custom_shots(ctx: &egui::Context, names: Vec<String>) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(CUSTOM_SHOTS), names));
}

/// Heading and the (affix, label) rows under it.
type BonusGroup = (&'static str, &'static [(&'static str, &'static str)]);

/// What SaS1Resalter provides to item affix formulas.
const VARIABLES: [Variable; 22] = [
    ("lvl", "Character level"),
    ("str", "Strength"),
    ("end", "Endurance"),
    ("dex", "Dexterity"),
    ("will", "Willpower"),
    ("mag", "Magic"),
    ("wis", "Wisdom"),
    ("vit", "Vitality, 0 without custom stats"),
    ("luck", "Luck, 0 without custom stats"),
    ("hp", "Current health"),
    ("xhp", "Max health"),
    ("mp", "Current focus"),
    ("xmp", "Max focus"),
    ("sp", "Current stamina"),
    ("xsp", "Max stamina"),
    ("twohanded", "1 while the weapon is held in two hands"),
    ("fists", "1 while no weapon is held"),
    ("mainrank", "Upgrade level of the weapon"),
    ("gold", "Gold held"),
    ("salt", "Salt held"),
    ("scalem", "Magic scaling"),
    ("scalew", "Wisdom scaling"),
];

const BONUS_GROUPS: [BonusGroup; 3] = [
    (
        "Loot",
        &[
            ("MULT_MORE_GOLD", "+% gold"),
            ("MULT_MORE_SALT", "+% salt"),
            ("ADD_MORE_ITEMS", "+ item find"),
        ],
    ),
    (
        "Gains",
        &[
            ("ADD_HP_HIT_ATK", "HP per weapon hit"),
            ("ADD_HP_HIT_SPELL", "HP per spell hit"),
            ("ADD_MP_HIT_ATK", "Focus per weapon hit"),
            ("ADD_MP_HIT_SPELL", "Focus per spell hit"),
            ("ADD_SP_HIT_ATK", "Stamina per weapon hit"),
            ("ADD_SP_HIT_SPELL", "Stamina per spell hit"),
            ("ADD_SALT_HIT_ATK", "Salt per weapon hit"),
            ("ADD_SALT_HIT_SPELL", "Salt per spell hit"),
            ("ADD_HP_KILL", "HP per kill"),
            ("ADD_MP_KILL", "Focus per kill"),
            ("ADD_SP_KILL", "Stamina per kill"),
            ("ADD_SALT_KILL", "Salt per kill"),
        ],
    ),
    (
        "Combat",
        &[
            ("MULT_MELEE_ATK_DAM", "+% melee damage"),
            ("MULT_MELEE_ATK_CRIT_CHANCE", "Melee crit chance"),
            ("MULT_MELEE_ATK_CRIT_DAM", "+% melee crit damage"),
            ("MULT_MELEE_ATK_SPEED", "+% melee speed"),
            ("MULT_RANGED_ATK_SPEED", "+% ranged speed"),
            ("MULT_STAGGER_ATK", "+% stagger damage"),
            ("MULT_BARRAGE_HITS", "Barrage hits"),
            ("CHANCE_PIERCING_DAGGERS", "Thrown dagger pierce"),
        ],
    ),
];

fn affix<'a>(ext: &'a ItemExt, eid: &str) -> Option<&'a AffixDef> {
    ext.affixes.iter().find(|affix| affix.eid == eid)
}

/// Set the first affix of this kind, adding it when the item has none.
fn set_affix(ext: &mut ItemExt, eid: &str, value: &str, property: &str) {
    match ext.affixes.iter_mut().find(|affix| affix.eid == eid) {
        Some(affix) => {
            affix.value = value.to_string();
            affix.property = property.to_string();
        }
        None => ext.affixes.push(AffixDef {
            eid: eid.to_string(),
            value: value.to_string(),
            duration: "0".to_string(),
            property: property.to_string(),
        }),
    }
}

fn remove_affix(ext: &mut ItemExt, eid: &str) {
    ext.affixes.retain(|affix| affix.eid != eid);
}

/// Percent limits up and down, then flat ones.
pub(crate) const VARIATION_IDS: [&str; 4] = [
    "MULT_DAM_VAR_PLUS",
    "MULT_DAM_VAR_MINUS",
    "ADD_DAM_VAR_PLUS",
    "ADD_DAM_VAR_MINUS",
];

/// The damage variation row. Both limits take a number or a formula of their own.
pub(crate) fn show_variation(
    ui: &mut Ui,
    ext: &mut ItemExt,
    key: &str,
    check: fn(&str) -> Result<f64, String>,
    variables: &[super::bonus_value::Variable],
) {
    let set = |ext: &ItemExt, ids: &[&str]| ids.iter().any(|eid| affix(ext, eid).is_some());
    let mode_id = egui::Id::new(("damage_variation_flat", key));
    let flat = if set(ext, &VARIATION_IDS[..2]) {
        false
    } else {
        set(ext, &VARIATION_IDS[2..]) || ui.data(|data| data.get_temp(mode_id)).unwrap_or(true)
    };
    ui.label(egui::RichText::new("Variation").underline())
        .on_hover_text("Each hit rolls evenly between the two limits.\nPercentages are fractions, so 0.25 is 25%.\nLimits from several items add up.");
    ui.horizontal(|ui| {
        if set(ext, &VARIATION_IDS) {
            ui.colored_label(CHANGED_COLOR, "Damage");
        } else {
            ui.label("Damage");
        }
        let mut chosen = flat;
        egui::ComboBox::from_id_salt(("damage_variation_mode", key))
            .width(70.0)
            .selected_text(if flat { "flat" } else { "percent" })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, true, "flat");
                ui.selectable_value(&mut chosen, false, "percent");
            });
        let (ids, speed) = if flat {
            (&VARIATION_IDS[2..], 1.0)
        } else {
            (&VARIATION_IDS[..2], 0.01)
        };
        for (sign, eid) in ["+", "-"].into_iter().zip(ids) {
            ui.label(sign);
            let mut value = affix(ext, eid).map(|a| a.value.clone()).unwrap_or_default();
            if value_field(ui, (key, *eid), &mut value, speed, Some(""), check, variables) {
                if value.is_empty() {
                    remove_affix(ext, eid);
                } else {
                    set_affix(ext, eid, &value, "0");
                }
            }
        }
        if chosen != flat {
            ui.data_mut(|data| data.insert_temp(mode_id, chosen));
            // The values move over to the other kind.
            let other = if chosen { &VARIATION_IDS[2..] } else { &VARIATION_IDS[..2] };
            for (from, to) in ids.iter().zip(other) {
                if let Some(value) = affix(ext, from).map(|a| a.value.clone()) {
                    remove_affix(ext, from);
                    set_affix(ext, to, &value, "0");
                }
            }
        }
    });
}

fn show_bonus(ui: &mut Ui, ext: &mut ItemExt, item: &str) {
    let count = BONUS_GROUPS
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .filter(|(eid, _)| affix(ext, eid).is_some())
        .count();
    let title = match count {
        0 => "Bonus".to_string(),
        count => format!("Bonus ({count} set)"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("sas1_item_bonus")
        .show(ui, |ui| {
            ui.label("Percentages are fractions, so 0.25 is +25%. Press Formula to make a value depend on the character.");
            formula_help(ui, "sas1_formula_help", &VARIABLES);
            show_variation(ui, ext, item, super::item_ext::expression_status, &VARIABLES);
            for (title, rows) in BONUS_GROUPS {
                ui.label(egui::RichText::new(title).underline());
                egui::Grid::new(("sas1_item_bonus", title))
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (eid, label) in rows {
                            let current = affix(ext, eid);
                            let mut value = current.map(|a| a.value.clone()).unwrap_or_default();
                            let property = current.map(|a| a.property.clone()).unwrap_or_else(|| "0".into());
                            if current.is_some() {
                                ui.colored_label(CHANGED_COLOR, *label);
                            } else {
                                ui.label(*label);
                            }
                            let speed = if eid.starts_with("ADD_") { 1.0 } else { 0.01 };
                            if value_field(ui, (item, *eid), &mut value, speed, Some(""), super::item_ext::expression_status, &VARIABLES) {
                                if value.is_empty() {
                                    remove_affix(ext, eid);
                                } else {
                                    set_affix(ext, eid, &value, &property);
                                }
                            }
                            ui.end_row();
                        }
                    });
            }
        });
}

/// A shot name with a list of the built-in effects. Returns the new name when it changed, empty for the game's own shot.
fn shot_field(ui: &mut Ui, current: &str) -> Option<String> {
    shot_field_with(ui, current, &SHOT_EFFECTS)
}

/// The same field for a game with its own list of built-in effects.
pub(crate) fn shot_field_with(ui: &mut Ui, current: &str, built_in: &[&str]) -> Option<String> {
    let mut name = current.to_string();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Shoots");
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text("game default")
                    .desired_width(200.0),
            )
            .changed();
        egui::ComboBox::from_id_salt("sas1_item_shot")
            .selected_text("Pick")
            .show_ui(ui, |ui| {
                if ui.selectable_label(current.is_empty(), "Game default").clicked() {
                    name.clear();
                    changed = true;
                }
                let custom: Vec<String> = ui
                    .data(|data| data.get_temp(egui::Id::new(CUSTOM_SHOTS)))
                    .unwrap_or_default();
                for effect in built_in.iter().copied().chain(custom.iter().map(String::as_str)) {
                    if ui.selectable_label(current == effect, effect).clicked() {
                        name = effect.to_string();
                        changed = true;
                    }
                }
                if custom.is_empty() {
                    ui.weak("To add your own, clone a projectile in the Projectiles tab.");
                }
            });
    });
    changed.then_some(name)
}

fn show_weapon_shot(ui: &mut Ui, ext: &mut ItemExt, item: &str, weapon_type: i32) {
    let eid = if weapon_type == GUNBLADE {
        GUNBLADE_OVERRIDE
    } else {
        MISSILE_OVERRIDE
    };
    let current = affix(ext, eid).map(|a| a.property.clone()).unwrap_or_default();
    if let Some(name) = shot_field(ui, &current) {
        if name.is_empty() {
            remove_affix(ext, eid);
        } else {
            set_affix(ext, eid, "1", &name);
        }
    }
    if weapon_type == GUNBLADE {
        ui.label("A gunblade also accepts the name of a pistol item, whose action effect it then fires.");
    }

    let mut pierce = affix(ext, ARROW_PIERCE).map(|a| a.value.clone());
    let mut enabled = pierce.is_some();
    if ui.checkbox(&mut enabled, "Pierce enemies").changed() {
        if enabled {
            set_affix(ext, ARROW_PIERCE, "1", "0");
        } else {
            remove_affix(ext, ARROW_PIERCE);
        }
        pierce = enabled.then(|| "1".to_string());
    }
    if let Some(mut kept) = pierce {
        ui.horizontal(|ui| {
            ui.label("Damage kept per extra target");
            if value_field(ui, (item, ARROW_PIERCE), &mut kept, 0.01, Some("1"), super::item_ext::expression_status, &VARIABLES)
                && !kept.is_empty()
            {
                set_affix(ext, ARROW_PIERCE, &kept, "0");
            }
        });
    }
}

fn show_consumable_shot(ui: &mut Ui, ext: &mut ItemExt) {
    let current = ext
        .fields
        .get("actionEffect")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if let Some(name) = shot_field(ui, &current) {
        if name.is_empty() {
            ext.fields.remove("actionEffect");
        } else {
            ext.fields.insert("actionEffect".into(), Value::String(name));
        }
    }
}

/// The friendly fields an item of this kind has.
pub fn show(ui: &mut Ui, def: &LootDef, ext: &mut ItemExt) {
    match def.category {
        loot_names::CATEGORY_WEAPON => {
            if [BOW, CROSSBOW, FLINTLOCK, GUNBLADE].contains(&def.loot_type) {
                show_weapon_shot(ui, ext, &def.name, def.loot_type);
            }
            show_bonus(ui, ext, &def.name);
        }
        loot_names::CATEGORY_SHIELD | loot_names::CATEGORY_ARMOR | loot_names::CATEGORY_RING => {
            show_bonus(ui, ext, &def.name);
        }
        loot_names::CATEGORY_CONSUMABLE => show_consumable_shot(ui, ext),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_a_bonus_updates_the_existing_affix() {
        let mut ext = ItemExt::default();
        set_affix(&mut ext, "MULT_MORE_GOLD", "0.1", "0");
        set_affix(&mut ext, "MULT_MORE_GOLD", "0.25", "0");
        assert_eq!(ext.affixes.len(), 1);
        assert_eq!(affix(&ext, "MULT_MORE_GOLD").unwrap().value, "0.25");
        remove_affix(&mut ext, "MULT_MORE_GOLD");
        assert!(ext.affixes.is_empty());
    }

    #[test]
    fn every_bonus_and_shot_affix_is_a_known_one() {
        let known = |eid: &str| crate::affix_names::AFFIX_INFOS.iter().any(|(name, _)| *name == eid);
        let rows = BONUS_GROUPS.iter().flat_map(|(_, rows)| rows.iter().map(|row| row.0));
        for eid in rows.chain([MISSILE_OVERRIDE, GUNBLADE_OVERRIDE, ARROW_PIERCE]) {
            assert!(known(eid), "{eid}");
        }
    }
}
