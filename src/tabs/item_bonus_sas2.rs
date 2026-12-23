//! Bonus editors of SaS2: the Items tab (item_ext.json), the character sheet and skill nodes.

use crate::affix_names_sas2::{BONUS_GROUPS, Bonus, TRIGGER_GROUPS, all_bonuses, bonus};
use crate::boost_expression::check_expression;
use crate::tabs::bonus_value::{Variable, formula_help, value_field};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sas1::skilltree_ext::{SkillAffixExt, SkillTreeExtFile};
use sas_parser::sidecars::{AffixDef, ItemExt, ItemExtFile};

/// The keywords of `BOOST_KEYWORDS` with what they hold.
const VARIABLES: [Variable; 14] = [
    ("lvl", "Character level"),
    ("str", "Strength"),
    ("dex", "Dexterity"),
    ("vit", "Vitality"),
    ("will", "Will"),
    ("end", "Endurance"),
    ("mag", "Arcana"),
    ("wis", "Conviction"),
    ("luck", "Luck"),
    ("hp", "Current health"),
    ("mp", "Current focus"),
    ("sp", "Current stamina"),
    ("gold", "Silver held"),
    ("salt", "Salt held"),
];

const TYPE_CONSUMABLE: i32 = 3;
const TYPE_RANGED: i32 = 2;
const TYPE_WEAPON: i32 = 1;

/// Item types with bonuses: armor, weapons, ranged weapons and charms (talismans and artifacts) while worn, consumables after use.
pub fn supports(item_type: i32) -> bool {
    matches!(item_type, 0 | 1 | 2 | 6 | TYPE_CONSUMABLE)
}

/// Replace the item's bonus, or remove it when the value is empty.
fn set_bonus(ext: &mut ItemExt, eid: &str, value: &str) {
    if value.is_empty() {
        ext.affixes.retain(|affix| affix.eid != eid);
        return;
    }
    match ext.affixes.iter_mut().find(|affix| affix.eid == eid) {
        Some(affix) => affix.value = value.to_string(),
        None => ext.affixes.push(AffixDef {
            eid: eid.to_string(),
            value: value.to_string(),
            duration: "0".to_string(),
            property: "0".to_string(),
        }),
    }
}

/// Move the bonuses to the item's new name.
pub fn rename(file: &mut ItemExtFile, from: &str, to: &str) {
    if let Some(ext) = file.items.remove(from) {
        file.items.insert(to.to_string(), ext);
    }
}

/// Own values of one weapon: field key, label, default when switched on and the multiplier flag.
fn weapon_rows(item_type: i32, sub_type: i32) -> Vec<(&'static str, &'static str, f64, bool)> {
    let melee = item_type == TYPE_WEAPON;
    let stamina = if melee {
        crate::weapon_classes::vanilla_weapon(sub_type).0
    } else {
        crate::weapon_classes::vanilla_ranged(sub_type)
    };
    let mut rows = vec![("stamina_cost", "Stamina cost", f64::from(stamina), false)];
    if melee {
        let poise = crate::weapon_classes::vanilla_weapon(sub_type).1;
        rows.push(("poise_damage", "Poise damage", f64::from(poise), false));
    }
    rows.push(("attack_speed", "Attack speed", 1.0, true));
    if melee {
        rows.push(("reach", "Melee reach", 1.0, true));
        rows.push(("cast_speed", "Runic cast speed", 1.0, true));
    }
    rows
}

fn show_weapon_stats(ui: &mut Ui, ext: &mut ItemExt, item_type: i32, sub_type: i32) {
    let rows = weapon_rows(item_type, sub_type);
    let parry = item_type == TYPE_WEAPON;
    let set = rows.iter().filter(|row| ext.fields.contains_key(row.0)).count()
        + usize::from(ext.fields.contains_key("attack_on_parry"));
    let title = match set {
        0 => "Weapon stats".to_string(),
        set => format!("Weapon stats ({set} set)"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("sas2_weapon_stats")
        .show(ui, |ui| {
            ui.label("Tick a stat to change it. Stats without a tick keep their normal value.\nSpeed and reach are multiplied: 1 is normal, 1.2 is 20% more and 0.5 is half.\nMore reach only hits further away. The weapon still looks the same size.");
            egui::Grid::new("sas2_weapon_stats_grid").num_columns(2).show(ui, |ui| {
                for (key, label, default, multiplier) in rows {
                    let mut value = ext.fields.get(key).and_then(|value| value.as_f64());
                    let mut own = value.is_some();
                    if ui.checkbox(&mut own, label).changed() {
                        value = own.then_some(default);
                        match value {
                            Some(value) => ext.fields.insert(key.to_string(), value.into()),
                            None => ext.fields.remove(key),
                        };
                    }
                    if let Some(mut number) = value {
                        let (speed, range) = if multiplier {
                            (0.01, 0.25..=3.0)
                        } else {
                            (0.5, 0.0..=1000.0)
                        };
                        if ui.add(egui::DragValue::new(&mut number).speed(speed).range(range)).changed() {
                            ext.fields.insert(key.to_string(), number.into());
                        }
                    }
                    ui.end_row();
                }
            });
            if parry {
                let mut attack = ext.fields.contains_key("attack_on_parry");
                if ui
                    .checkbox(&mut attack, "Attack on parry")
                    .on_hover_text("A successful parry starts this weapon's light attack at once.")
                    .changed()
                {
                    if attack {
                        ext.fields.insert("attack_on_parry".to_string(), true.into());
                    } else {
                        ext.fields.remove("attack_on_parry");
                    }
                }
            }
        });
}

pub fn show(ui: &mut Ui, file: &mut ItemExtFile, item: &str, item_type: i32, sub_type: i32) {
    if !supports(item_type) {
        return;
    }
    let mut ext = file.items.get(item).cloned().unwrap_or_default();
    let before = ext.clone();
    let title = match ext.affixes.len() {
        0 => "Bonus".to_string(),
        count => format!("Bonus ({count} set)"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("sas2_item_bonus")
        .show(ui, |ui| {
            let timed = item_type == TYPE_CONSUMABLE;
            ui.label(if timed {
                "Given to whoever uses the item, for the set number of seconds.\nUsing it again restarts the time.\nPercentages are fractions, so 0.25 is +25%."
            } else {
                "Counts while the item is worn, and for a melee weapon only while it is in hand.\nPercentages are fractions, so 0.25 is +25%.\nEvent bonuses such as On kill go to whoever wears the item."
            });
            show_bonus_groups(ui, &mut ext, item, timed);
        });
    if matches!(item_type, TYPE_WEAPON | TYPE_RANGED) {
        show_weapon_stats(ui, &mut ext, item_type, sub_type);
    }
    if matches!(item_type, TYPE_RANGED | TYPE_CONSUMABLE) {
        show_shot(ui, &mut ext, timed_hint(item_type));
    }
    if ext == before {
        return;
    }
    if ext.affixes.is_empty() && ext.fields.is_empty() {
        file.items.remove(item);
    } else {
        file.items.insert(item.to_string(), ext);
    }
}

fn timed_hint(item_type: i32) -> &'static str {
    if item_type == TYPE_CONSUMABLE {
        "Thrown items only.\nFires one of your custom projectiles instead of the game's own.\nMake one in the Projectiles tab with Clone."
    } else {
        "Fires one of your custom projectiles instead of the game's own.\nMake one in the Projectiles tab with Clone."
    }
}

fn show_shot(ui: &mut Ui, ext: &mut ItemExt, hint: &str) {
    let current = ext
        .fields
        .get("shoots")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    let row = ui.scope(|ui| crate::tabs::item_bonus::shot_field_with(ui, &current, &[]));
    row.response.on_hover_text(hint);
    let Some(name) = row.inner else {
        return;
    };
    if name.is_empty() {
        ext.fields.remove("shoots");
    } else {
        ext.fields.insert("shoots".to_string(), name.into());
    }
}

/// Every bonus with its value field. `timed` adds the duration of consumable bonuses.
pub fn show_bonus_groups(ui: &mut Ui, ext: &mut ItemExt, key: &str, timed: bool) {
    ui.label("Press Formula to make a value depend on the character.");
    formula_help(ui, "sas2_formula_help", &VARIABLES);
    // Timed bonuses of consumables need a duration per value, which the variation row does not have.
    if !timed {
        crate::tabs::item_bonus::show_variation(ui, ext, key, check_expression, &VARIABLES);
    }
    for (title, rows) in BONUS_GROUPS {
        ui.label(egui::RichText::new(title).underline());
        show_rows(ui, ext, key, timed, title, rows);
    }
    for (title, rows) in TRIGGER_GROUPS {
        let count = ext
            .affixes
            .iter()
            .filter(|affix| rows.iter().any(|row| row.0 == affix.eid))
            .count();
        let heading = match count {
            0 => title.to_string(),
            count => format!("{title} ({count} set)"),
        };
        egui::CollapsingHeader::new(heading)
            .id_salt(("sas2_bonus_trigger", key, title))
            .show(ui, |ui| show_rows(ui, ext, key, timed, title, rows));
    }
    show_unsupported(ui, ext);
}

/// The group and label of a bonus, for lists that are not split into groups.
fn full_label(eid: &str) -> String {
    BONUS_GROUPS
        .iter()
        .chain(&TRIGGER_GROUPS)
        .find_map(|(title, rows)| {
            let row = rows.iter().find(|row| row.0 == eid)?;
            Some(format!("{title}: {}", row.1))
        })
        .unwrap_or_else(|| format!("{eid} (not supported)"))
}

/// Bonuses of one skill node, each from a rank on. `key` is the node's skilltree_ext.json entry.
pub fn show_skill_bonuses(ui: &mut Ui, file: &mut SkillTreeExtFile, key: &str) {
    let mut entry = file.nodes.get(key).cloned().unwrap_or_default();
    let before = entry.clone();
    let title = match entry.affixes.len() {
        0 => "Rank bonuses".to_string(),
        count => format!("Rank bonuses ({count})"),
    };
    egui::CollapsingHeader::new(title)
        .id_salt("sas2_skill_bonus")
        .show(ui, |ui| {
            ui.label("Each bonus counts once the node has at least that rank.");
            formula_help(ui, "sas2_skill_formula_help", &VARIABLES);
            let mut removed = None;
            for (index, affix) in entry.affixes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label("Rank");
                    ui.add(egui::DragValue::new(&mut affix.rank).range(1..=99));
                    egui::ComboBox::from_id_salt(("sas2_skill_bonus_id", index))
                        .width(260.0)
                        .selected_text(full_label(&affix.eid))
                        .show_ui(ui, |ui| {
                            for row in all_bonuses() {
                                ui.selectable_value(&mut affix.eid, row.0.to_string(), full_label(row.0));
                            }
                        });
                    let speed = if bonus(&affix.eid).is_some_and(|row| row.2) { 0.01 } else { 1.0 };
                    value_field(ui, (key, index), &mut affix.value, speed, Some(""), check_expression, &VARIABLES);
                    if ui.small_button("x").on_hover_text("Remove").clicked() {
                        removed = Some(index);
                    }
                });
            }
            if let Some(index) = removed {
                entry.affixes.remove(index);
            }
            if ui.button("Add bonus").clicked() {
                entry.affixes.push(SkillAffixExt {
                    rank: 1,
                    eid: "ADD_MAX_HP".to_string(),
                    value: "10".to_string(),
                    duration: String::new(),
                    property: String::new(),
                });
            }
        });
    if entry == before {
        return;
    }
    if entry.is_empty() {
        file.nodes.remove(key);
    } else {
        file.nodes.insert(key.to_string(), entry);
    }
}

/// The duration of a consumable bonus, empty for the loader's 30 seconds.
fn duration_field(ui: &mut Ui, affix: &mut AffixDef) {
    let mut text = if affix.duration == "0" { String::new() } else { affix.duration.clone() };
    ui.horizontal(|ui| {
        ui.label("for");
        if ui
            .add(egui::TextEdit::singleline(&mut text).hint_text("30").desired_width(60.0))
            .on_hover_text("Seconds, a number or a formula")
            .changed()
        {
            affix.duration = if text.trim().is_empty() { "0".to_string() } else { text.clone() };
        }
        ui.label("s");
        if !text.trim().is_empty()
            && let Err(error) = check_expression(&text)
        {
            ui.colored_label(egui::Color32::LIGHT_RED, "invalid").on_hover_text(error);
        }
    });
}

fn show_rows(ui: &mut Ui, ext: &mut ItemExt, item: &str, timed: bool, title: &str, rows: &[Bonus]) {
    egui::Grid::new(("sas2_item_bonus", item, title))
        .num_columns(if timed { 3 } else { 2 })
        .show(ui, |ui| {
            for &(eid, label, fraction) in rows {
                let current = ext.affixes.iter().find(|affix| affix.eid == eid);
                let mut value = current.map(|a| a.value.clone()).unwrap_or_default();
                if current.is_some() {
                    ui.colored_label(CHANGED_COLOR, label);
                } else {
                    ui.label(label);
                }
                let speed = if fraction { 0.01 } else { 1.0 };
                if value_field(ui, (item, eid), &mut value, speed, Some(""), check_expression, &VARIABLES) {
                    set_bonus(ext, eid, &value);
                }
                if timed
                    && let Some(affix) = ext.affixes.iter_mut().find(|affix| affix.eid == eid)
                {
                    duration_field(ui, affix);
                }
                ui.end_row();
            }
        });
}

/// Affixes from an imported or hand written file that the loader ignores.
fn show_unsupported(ui: &mut Ui, ext: &mut ItemExt) {
    let mut removed = None;
    for affix in ext.affixes.iter().filter(|affix| {
        bonus(&affix.eid).is_none() && !crate::tabs::item_bonus::VARIATION_IDS.contains(&affix.eid.as_str())
    }) {
        ui.horizontal(|ui| {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                format!("{} is not supported on this game", affix.eid),
            );
            if ui.small_button("Remove").clicked() {
                removed = Some(affix.eid.clone());
            }
        });
    }
    if let Some(eid) = removed {
        set_bonus(ext, &eid, "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_lists_exactly_the_loader_keywords() {
        let names: Vec<&str> = VARIABLES.iter().map(|variable| variable.0).collect();
        assert_eq!(names, crate::boost_expression::BOOST_KEYWORDS);
    }

    #[test]
    fn bonuses_are_updated_removed_and_follow_a_rename() {
        let mut file = ItemExtFile::default();
        let mut ext = ItemExt::default();
        set_bonus(&mut ext, "ADD_MAX_HP", "5");
        set_bonus(&mut ext, "ADD_MAX_HP", "10");
        assert_eq!(ext.affixes.len(), 1);
        assert_eq!(ext.affixes[0].value, "10");
        file.items.insert("old".into(), ext.clone());
        rename(&mut file, "old", "new");
        assert!(file.items.contains_key("new") && !file.items.contains_key("old"));
        set_bonus(&mut ext, "ADD_MAX_HP", "");
        assert!(ext.affixes.is_empty());
    }
}
