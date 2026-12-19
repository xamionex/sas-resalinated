//! Custom maps of the Salt and Sacrifice preset being edited (Preset Info tab).

use crate::app::ResalinatedApp;
use crate::custom_map_sas2::{self as maps, MAP_DIR};
use egui::Ui;

#[derive(Default)]
pub struct CustomMapsUi {
    replaced: String,
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(root) = app.game_path.clone() else {
        return;
    };
    ui.strong("Custom maps");
    ui.label("Edit a map in the Map tab or replace it with a file here.");
    let dir = maps::working_dir();
    let custom = maps::map_names(&dir);
    if custom.is_empty() {
        ui.label("This preset uses the game maps.");
    }
    let mut result = Ok(());
    let mut changed = false;
    let editor = &mut app.map_sas2.editor;
    for name in &custom {
        ui.horizontal(|ui| {
            ui.label(name);
            if ui.button("Use game map").clicked() {
                changed = true;
                result = editor.flush_to_working().and_then(|()| {
                    std::fs::remove_file(dir.join(name)).map_err(|error| format!("{name}: {error}"))
                });
            }
        });
    }
    ui.horizontal(|ui| {
        let replaced = &mut app.custom_maps_ui.replaced;
        egui::ComboBox::from_id_salt("sas2_replaced_map")
            .selected_text(if replaced.is_empty() { "Map to replace" } else { replaced.as_str() })
            .show_ui(ui, |ui| {
                for name in maps::map_names(&root.join(MAP_DIR)) {
                    ui.selectable_value(replaced, name.clone(), name);
                }
            });
        if ui
            .add_enabled(!replaced.is_empty(), egui::Button::new("Use a .zax file..."))
            .clicked()
            && let Some(path) = rfd::FileDialog::new().add_filter("Map", &["zax"]).pick_file()
        {
            changed = true;
            result = editor
                .flush_to_working()
                .and_then(|()| maps::add_to_working(&root, replaced, &path));
        }
        egui::ComboBox::from_id_salt("sas2_copy_maps")
            .selected_text("Copy maps from preset")
            .show_ui(ui, |ui| {
                for preset in maps::presets_with_maps(&app.preset_manager) {
                    if ui.selectable_label(false, preset.display_name()).clicked() {
                        changed = true;
                        result = editor.flush_to_working().and_then(|()| {
                            maps::copy_from_preset(&app.preset_manager, &root, &preset.folder_name)
                        });
                    }
                }
            });
    });
    ui.label("Save the preset to keep the maps. Everyone online needs the same maps.");
    // Unsaved map edits that could not be written stay open in the Map tab.
    if changed && !app.map_sas2.editor.dirty {
        app.map_sas2.reload();
    }
    if let Err(error) = result {
        app.error_message = Some(error);
    }
    ui.separator();
}
