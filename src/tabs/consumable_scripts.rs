//! SaS2 consumable script bindings, stored in spell_defs.json under the item name.

use crate::app::ResalinatedApp;
use crate::script::graph::starter_graph_script;
use crate::spells::SpellDef;
use eframe::egui;
use egui::Ui;

const CONSUMABLE_TYPE: i32 = 3;

#[derive(Clone, Debug, Default)]
pub struct ConsumableScriptsUi {
    pub item: String,
}

/// Bind the starter script of an item, creating it when missing.
pub fn bind_item(app: &mut ResalinatedApp, item: &str) {
    let id = format!("{item}_script");
    app.spell_scripts
        .scripts
        .entry(id.clone())
        .or_insert_with(|| starter_graph_script(&id, &format!("{item} script")));
    app.spell_defs
        .spells
        .entry(item.to_string())
        .or_default()
        .script_id = id;
}

fn unbind_item(app: &mut ResalinatedApp, item: &str) {
    if let Some(def) = app.spell_defs.spells.get_mut(item) {
        def.script_id.clear();
        def.replace_effect = false;
        def.keep_item = false;
        if *def == SpellDef::default() {
            app.spell_defs.spells.remove(item);
        }
    }
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Consumable Scripts");
    ui.label(
        "Run a spell script when a consumable takes effect.\nItems that are eaten, drunk or crushed reach that moment; thrown items and ammunition do not.",
    );
    let consumables: Vec<String> = app
        .working_catalog
        .as_ref()
        .map(|catalog| {
            catalog
                .loot_defs
                .iter()
                .filter(|def| def.type_ == CONSUMABLE_TYPE)
                .map(|def| def.name.clone())
                .collect()
        })
        .unwrap_or_default();
    let bound: Vec<String> = app
        .spell_defs
        .spells
        .iter()
        .filter(|(name, def)| !def.script_id.is_empty() && consumables.contains(name))
        .map(|(name, _)| name.clone())
        .collect();

    ui.horizontal(|ui| {
        let selected = app.helpers_ui.consumables.item.clone();
        egui::ComboBox::from_id_salt("consumable_script_item")
            .selected_text(if selected.is_empty() {
                "Pick consumable"
            } else {
                selected.as_str()
            })
            .show_ui(ui, |ui| {
                for name in consumables.iter().filter(|name| !bound.contains(name)) {
                    ui.selectable_value(&mut app.helpers_ui.consumables.item, name.clone(), name);
                }
            });
        let usable = consumables.contains(&selected) && !bound.contains(&selected);
        if ui.add_enabled(usable, egui::Button::new("Add script")).clicked() {
            bind_item(app, &selected);
        }
    });

    let scripts: Vec<String> = app.spell_scripts.scripts.keys().cloned().collect();
    let mut remove = None;
    let mut edit = None;
    egui::Grid::new("consumable_scripts")
        .num_columns(5)
        .striped(true)
        .show(ui, |ui| {
            for item in &bound {
                let Some(def) = app.spell_defs.spells.get_mut(item) else {
                    continue;
                };
                ui.label(item);
                egui::ComboBox::from_id_salt(("consumable_script", item))
                    .selected_text(def.script_id.as_str())
                    .show_ui(ui, |ui| {
                        for id in &scripts {
                            ui.selectable_value(&mut def.script_id, id.clone(), id);
                        }
                    });
                ui.checkbox(&mut def.replace_effect, "replace item effect")
                    .on_hover_text("Skip the game's effect and use one item up before running the script.");
                ui.add_enabled(
                    def.replace_effect,
                    egui::Checkbox::new(&mut def.keep_item, "keep item"),
                );
                ui.horizontal(|ui| {
                    if ui.button("Edit script").clicked() {
                        edit = Some(item.clone());
                    }
                    if ui.button("Remove").clicked() {
                        remove = Some(item.clone());
                    }
                });
                ui.end_row();
            }
        });
    if let Some(item) = remove {
        unbind_item(app, &item);
    }
    if let Some(item) = edit {
        app.spells_ui.selected = Some(item);
        app.spell_editor.snapshot = None;
        app.spell_editor.snapshot_for = None;
        crate::tabs::spell_nodes::clear_editor_for_new_script(&mut app.spell_editor);
        app.spell_editor.open = true;
    }
    crate::tabs::spell_nodes::show_overlay(app, ui.ctx());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ResalinatedConfig;
    use sas_parser::Edition;

    #[test]
    fn binding_creates_a_script_and_unbinding_drops_the_entry() {
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        bind_item(&mut app, "potion");
        assert_eq!(app.spell_defs.spells["potion"].script_id, "potion_script");
        assert!(app.spell_scripts.scripts.contains_key("potion_script"));

        app.spell_defs.spells.get_mut("potion").unwrap().replace_effect = true;
        let json = serde_json::to_string(&app.spell_defs).unwrap();
        assert!(json.contains("\"replace_effect\":true"), "{json}");
        assert!(!json.contains("keep_item"), "{json}");

        unbind_item(&mut app, "potion");
        assert!(!app.spell_defs.spells.contains_key("potion"));
    }
}
