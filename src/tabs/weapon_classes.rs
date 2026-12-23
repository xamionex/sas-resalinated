//! SaS2 Weapon Classes tab backed by rules/weaponclasses.json.

use crate::app::ResalinatedApp;
use crate::tabs::utils::CHANGED_COLOR;
use crate::weapon_classes::{
    RANGED_SUBTYPES, UNARMED_KEY, VANILLA_UNARMED, WEAPON_SUBTYPES, vanilla_ranged, vanilla_weapon,
};
use eframe::egui;
use egui::Ui;
use sas_parser::loot_names::get_subtype_name;
use sas_parser::sidecars::WeaponClass;
use std::collections::BTreeMap;

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Weapon Classes");
    ui.label(
        "Stamina cost and poise damage for every weapon of a class.\nOnly values that differ from vanilla are stored in rules/weaponclasses.json.",
    );
    if ui.button("Reset all weapon classes to vanilla").clicked() {
        app.weapon_classes = Default::default();
    }
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.strong("Melee");
        let mut melee: Vec<(String, String, f32, Option<f32>)> = (0..WEAPON_SUBTYPES)
            .map(|subtype| {
                let (stamina, poise) = vanilla_weapon(subtype);
                let name = get_subtype_name(1, subtype).to_string();
                (subtype.to_string(), name, stamina, Some(poise))
            })
            .collect();
        melee.push((
            UNARMED_KEY.to_string(),
            "Unarmed".to_string(),
            VANILLA_UNARMED.0,
            Some(VANILLA_UNARMED.1),
        ));
        show_table(ui, "melee", &melee, &mut app.weapon_classes.weapons);
        ui.separator();
        ui.strong("Ranged");
        let ranged: Vec<(String, String, f32, Option<f32>)> = (0..RANGED_SUBTYPES)
            .map(|subtype| {
                let name = get_subtype_name(2, subtype).to_string();
                (subtype.to_string(), name, vanilla_ranged(subtype), None)
            })
            .collect();
        show_table(ui, "ranged", &ranged, &mut app.weapon_classes.ranged);
    });
}

fn value_field(ui: &mut Ui, stored: &mut Option<f32>, vanilla: f32) {
    let mut value = stored.unwrap_or(vanilla);
    let response = ui.add(egui::DragValue::new(&mut value).speed(0.1).range(0.0..=999.0));
    if response.changed() {
        *stored = (value != vanilla).then_some(value);
    }
    response.on_hover_text(format!("Vanilla: {vanilla}"));
}

fn show_table(
    ui: &mut Ui,
    id: &str,
    rows: &[(String, String, f32, Option<f32>)],
    table: &mut BTreeMap<String, WeaponClass>,
) {
    egui::Grid::new(format!("sas2_weapon_classes_{id}"))
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            ui.label("Class");
            ui.label("Stamina cost");
            ui.label(if rows.iter().any(|row| row.3.is_some()) {
                "Poise damage"
            } else {
                ""
            });
            ui.label("");
            ui.end_row();
            for (key, name, stamina, poise) in rows {
                let mut entry = table.get(key).cloned().unwrap_or_default();
                let modified = entry != WeaponClass::default();
                if modified {
                    ui.colored_label(CHANGED_COLOR, name);
                } else {
                    ui.label(name);
                }
                value_field(ui, &mut entry.stamina_cost, *stamina);
                match poise {
                    Some(poise) => value_field(ui, &mut entry.poise_damage, *poise),
                    None => {
                        ui.label("");
                    }
                }
                if ui.add_enabled(modified, egui::Button::new("Reset")).clicked() {
                    entry = WeaponClass::default();
                }
                ui.end_row();
                if entry == WeaponClass::default() {
                    table.remove(key);
                } else {
                    table.insert(key.clone(), entry);
                }
            }
        });
}
