//! Bonus section of the SaS2 Items tab, stored as affixes in item_ext.json.

use crate::affix_names_sas2::{BONUS_GROUPS, bonus};
use crate::boost_expression::check_expression;
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::sidecars::{AffixDef, ItemExt, ItemExtFile};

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
    let title = egui::RichText::new("Bonus").strong();
    let title = if ext.affixes.is_empty() {
        title
    } else {
        title.color(CHANGED_COLOR)
    };
    egui::CollapsingHeader::new(title)
        .id_salt("sas2_item_bonus")
        .show(ui, |ui| {
            ui.label("Counts while the item is worn, and for a melee weapon only while it is in hand. Percentages are fractions, so 0.25 is +25%. Formulas such as lvl * 2 work too.");
            for (title, rows) in BONUS_GROUPS {
                ui.label(egui::RichText::new(title).underline());
                egui::Grid::new(("sas2_item_bonus", title))
                    .num_columns(2)
                    .show(ui, |ui| {
                        for &(eid, label, _) in rows {
                            let current = ext.affixes.iter().find(|affix| affix.eid == eid);
                            let mut value = current.map(|a| a.value.clone()).unwrap_or_default();
                            if current.is_some() {
                                ui.colored_label(CHANGED_COLOR, label);
                            } else {
                                ui.label(label);
                            }
                            if value_field(ui, &mut value) {
                                set_bonus(&mut ext, eid, &value);
                            }
                            ui.end_row();
                        }
                    });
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

/// True when the text changed.
fn value_field(ui: &mut Ui, value: &mut String) -> bool {
    ui.horizontal(|ui| {
        let changed = ui
            .add(
                egui::TextEdit::singleline(value)
                    .hint_text("none")
                    .desired_width(160.0),
            )
            .changed();
        if !value.trim().is_empty()
            && let Err(error) = check_expression(value)
        {
            ui.colored_label(egui::Color32::LIGHT_RED, "invalid")
                .on_hover_text(error);
        }
        changed
    })
    .inner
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
