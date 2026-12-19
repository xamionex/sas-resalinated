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
    let dir = maps::working_dir();
    let custom = maps::map_names(&dir);
    if custom.is_empty() {
        ui.label("This preset uses the game maps.");
    }
    let mut result = Ok(());
    for name in &custom {
        ui.horizontal(|ui| {
            ui.label(name);
            if ui.button("Use game map").clicked() {
                result = std::fs::remove_file(dir.join(name)).map_err(|error| format!("{name}: {error}"));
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
            result = maps::add_to_working(&root, replaced, &path);
        }
        egui::ComboBox::from_id_salt("sas2_copy_maps")
            .selected_text("Copy maps from preset")
            .show_ui(ui, |ui| {
                for preset in maps::presets_with_maps(&app.preset_manager) {
                    if ui.selectable_label(false, preset.display_name()).clicked() {
                        result = maps::copy_from_preset(&app.preset_manager, &root, &preset.folder_name);
                    }
                }
            });
    });
    ui.label("Save the preset to keep the maps. Everyone online needs the same maps.");
    if let Err(error) = result {
        app.error_message = Some(error);
    }
    ui.separator();
}
