//! Bonus section of the SaS2 Items tab, stored as affixes in item_ext.json.

use crate::affix_names_sas2::{BONUS_GROUPS, Bonus, TRIGGER_GROUPS, bonus};
use crate::boost_expression::check_expression;
use crate::tabs::bonus_value::{Variable, formula_help, value_field};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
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

/// Item types whose bonuses count while worn: armor, weapons, ranged weapons and charms (talismans and artifacts).
pub fn supports(item_type: i32) -> bool {
    matches!(item_type, 0 | 1 | 2 | 6)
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

pub fn show(ui: &mut Ui, file: &mut ItemExtFile, item: &str, item_type: i32) {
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
            ui.label("Counts while the item is worn, and for a melee weapon only while it is in hand. Percentages are fractions, so 0.25 is +25%. Event bonuses such as On kill go to whoever wears the item. Press Formula to make a value depend on the character.");
            formula_help(ui, "sas2_formula_help", &VARIABLES);
            for (title, rows) in BONUS_GROUPS {
                ui.label(egui::RichText::new(title).underline());
                show_rows(ui, &mut ext, item, title, rows);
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
                    .id_salt(("sas2_item_trigger", title))
                    .show(ui, |ui| show_rows(ui, &mut ext, item, title, rows));
            }
            show_unsupported(ui, &mut ext);
        });
    if ext == before {
        return;
    }
    if ext.affixes.is_empty() && ext.fields.is_empty() {
        file.items.remove(item);
    } else {
        file.items.insert(item.to_string(), ext);
    }
}

fn show_rows(ui: &mut Ui, ext: &mut ItemExt, item: &str, title: &str, rows: &[Bonus]) {
    egui::Grid::new(("sas2_item_bonus", title))
        .num_columns(2)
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
                ui.end_row();
            }
        });
}

/// Affixes from an imported or hand written file that the loader ignores.
fn show_unsupported(ui: &mut Ui, ext: &mut ItemExt) {
    let mut removed = None;
    for affix in ext.affixes.iter().filter(|affix| bonus(&affix.eid).is_none()) {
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
