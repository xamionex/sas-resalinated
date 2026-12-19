//! Salt and Sanctuary templates (Manager tab) and custom map selection (Preset Info tab).

use crate::app::ResalinatedApp;
use crate::custom_map::{self, MapSource};
use crate::map_editor::{MapEditor, map_working_path};
use crate::randomizer::RandomizerSettings;
use crate::templates::{
    self, BaseTemplate, SkillTreeTemplate, TemplateSelection, WorldOptions,
};
use egui::Ui;
use sas_parser::sas1::skilltree::SkillTreeCatalog;

#[derive(Default)]
pub struct TemplatesUi {
    pub selection: TemplateSelection,
    pub map: MapSource,
    pub randomizer: RandomizerSettings,
    pub message: Option<String>,
}

/// Create a preset from the selected template out of the loaded game data.
pub fn create_from_template(app: &mut ResalinatedApp) -> Result<String, String> {
    let selection = app.templates_ui.selection;
    let root = app.sas1.root.clone().ok_or("No game folder")?;
    let variant = app.sas1.loot_variant;
    let loot = app.sas1.vanilla_loot.clone().ok_or("No game loot catalog")?;
    let monsters = app
        .sas1
        .vanilla_monsters
        .clone()
        .ok_or("No game monster catalog")?;
    let tree_path = root
        .join("skilltree/data")
        .join(variant)
        .join("skilltree.zsx");
    let tree = SkillTreeCatalog::load(&tree_path)
        .map_err(|error| format!("{}: {error}", tree_path.display()))?;
    let sheets = app.sas1.sheets.as_ref().ok_or("No texture sheets loaded")?;
    let world = WorldOptions {
        map: custom_map::read_source(&app.preset_manager, &app.templates_ui.map, variant, sheets)?,
        randomizer: app.templates_ui.randomizer.clone(),
    };
    let content = templates::build(selection, loot, &tree)?;
    let description = format!(
        "{}, {}{} ({variant})",
        selection.base.label(),
        selection.skill_tree.label(),
        if selection.weapon_variance {
            ", weapon variance"
        } else {
            ""
        }
    );
    let meta = templates::unused_meta(&app.preset_manager, selection.base.label(), &description);
    let name = meta.name.clone();
    templates::create_preset(
        &mut app.preset_manager,
        meta,
        &content,
        &monsters,
        variant,
        &world,
    )?;
    Ok(name)
}

fn preset_choices(app: &ResalinatedApp) -> Vec<(String, String)> {
    custom_map::presets_with_map(&app.preset_manager, app.sas1.loot_variant)
        .into_iter()
        .map(|preset| (preset.folder_name.clone(), preset.display_name()))
        .collect()
}

fn pick_map_file() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Map", &["zax"])
        .pick_file()
}

/// Template picker, plus what the enabled presets will deploy for the world.
pub fn show_manager(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.separator();
    let variant = app.sas1.loot_variant;
    let map = custom_map::deployed_map_preset(&app.preset_manager, variant)
        .map(|preset| preset.display_name())
        .unwrap_or_else(|| "the game".into());
    ui.label(format!("Map on Apply: {map}"));
    if let Some(preset) = custom_map::deployed_randomizer_preset(&app.preset_manager) {
        ui.label(format!("Randomizer on Apply: {}", preset.display_name()));
    }

    let choices = preset_choices(app);
    egui::CollapsingHeader::new("New preset from template").show(ui, |ui| {
        let state = &mut app.templates_ui;
        let selection = &mut state.selection;
        egui::ComboBox::from_label("Base")
            .selected_text(selection.base.label())
            .show_ui(ui, |ui| {
                for base in BaseTemplate::ALL {
                    if ui
                        .selectable_label(selection.base == base, base.label())
                        .on_hover_text(base.description())
                        .clicked()
                    {
                        *selection = TemplateSelection::recommended(base);
                    }
                }
            });
        egui::ComboBox::from_label("Skill tree")
            .selected_text(selection.skill_tree.label())
            .show_ui(ui, |ui| {
                for tree in SkillTreeTemplate::ALL {
                    ui.selectable_value(&mut selection.skill_tree, tree, tree.label())
                        .on_hover_text(tree.description());
                }
            });
        ui.checkbox(&mut selection.weapon_variance, "Add weapon variance")
            .on_hover_text("Player weapon hits roll between 90 and 110 percent. Needs SaS1Resalter.");
        ui.label(selection.base.description());
        ui.label(selection.skill_tree.description());

        let map_label = match &state.map {
            MapSource::Game => "Game map".to_string(),
            MapSource::File(path) => path.display().to_string(),
            MapSource::Preset(folder) => choices
                .iter()
                .find(|choice| &choice.0 == folder)
                .map_or_else(|| folder.clone(), |choice| choice.1.clone()),
        };
        egui::ComboBox::from_label("Custom map")
            .selected_text(map_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.map, MapSource::Game, "Game map");
                for (folder, name) in &choices {
                    ui.selectable_value(
                        &mut state.map,
                        MapSource::Preset(folder.clone()),
                        format!("Map of {name}"),
                    );
                }
                if ui.selectable_label(false, "From a .zax file...").clicked()
                    && let Some(path) = pick_map_file()
                {
                    state.map = MapSource::File(path);
                }
            });
        ui.push_id("template_randomizer", |ui| {
            crate::tabs::randomizer::show(&mut state.randomizer, false, ui);
        });

        if ui.button("Create preset").clicked() {
            app.templates_ui.message = None;
            match create_from_template(app) {
                Ok(name) => {
                    app.error_message = None;
                    app.manager_selected_available = None;
                    app.templates_ui.message =
                        Some(format!("Created '{name}'. Enable it to use it."));
                }
                Err(error) => app.error_message = Some(error),
            }
        }
        if let Some(message) = &app.templates_ui.message {
            ui.colored_label(egui::Color32::GREEN, message);
        }
    });
}

fn replace_map(app: &mut ResalinatedApp, source: MapSource) {
    let result = app
        .sas1
        .sheets
        .as_ref()
        .ok_or_else(|| "No texture sheets loaded".to_string())
        .and_then(|sheets| {
            custom_map::read_source(&app.preset_manager, &source, app.sas1.loot_variant, sheets)
        })
        .and_then(|map| custom_map::set_working_map(app.sas1.classic, map.as_deref()));
    match result {
        Ok(()) => {
            // The Map tab reloads from the new working file.
            app.sas1.map_editor = MapEditor::default();
            app.error_message = None;
        }
        Err(error) => app.error_message = Some(error),
    }
}

/// Custom map of the preset being edited.
pub fn show_custom_map(app: &mut ResalinatedApp, ui: &mut Ui) {
    if app.sas1.root.is_none() {
        return;
    }
    ui.strong("Custom map");
    let custom = map_working_path(app.sas1.classic).exists();
    ui.label(if custom {
        "This preset uses a custom map."
    } else {
        "This preset uses the game map."
    });
    let choices = preset_choices(app);
    let mut source = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("copy_map")
            .selected_text("Copy map from preset")
            .show_ui(ui, |ui| {
                for (folder, name) in &choices {
                    if ui.selectable_label(false, name).clicked() {
                        source = Some(MapSource::Preset(folder.clone()));
                    }
                }
            });
        if ui.button("Use a .zax file...").clicked()
            && let Some(path) = pick_map_file()
        {
            source = Some(MapSource::File(path));
        }
        if ui
            .add_enabled(custom, egui::Button::new("Use game map"))
            .clicked()
        {
            source = Some(MapSource::Game);
        }
    });
    ui.label("Choosing a map replaces the edits on the Map tab. Save the preset to keep it.");
    if let Some(source) = source {
        replace_map(app, source);
    }
    ui.separator();
}
