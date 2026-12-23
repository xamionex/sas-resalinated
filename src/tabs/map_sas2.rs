//! Salt and Sacrifice map tab: picks one of the game's maps and edits it with the shared map editor.

use crate::app::ResalinatedApp;
use crate::custom_map_sas2::{self as maps, MAP_DIR};
use crate::map_editor::{MapEditor, MapFile};
use crate::tabs::map::MapTab;
use egui::{TextureHandle, Ui};
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Map shown first. Every player starts there.
const FIRST_MAP: &str = "camp.zax";

#[derive(Default)]
pub struct MapTabSas2 {
    pub editor: MapEditor,
    name: String,
    /// Names of the game's maps, with the folder they come from.
    names: Option<(PathBuf, Vec<String>)>,
    sheets: Option<Result<TextureSheetCatalog, String>>,
    textures: HashMap<String, TextureHandle>,
}

impl MapTabSas2 {
    /// Forget the open map, so the tab reads it again from the preset being edited.
    pub fn reload(&mut self) {
        self.editor = MapEditor::default();
        self.textures.clear();
    }
}

fn sheet_image(root: &Path, name: &str) -> Option<image::RgbaImage> {
    let png = crate::texture_editor::TextureEditor::png_override_path(root, name);
    if png.exists() {
        return Some(image::open(&png).ok()?.to_rgba8());
    }
    let path = root.join("Content/gfx").join(format!("{name}.xnb"));
    sas_parser::xnb_loader::load_texture_from_path(&path.display().to_string()).ok()
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(root) = app.game_path.clone() else {
        crate::tabs::utils::not_loaded(ui, "Set the Salt and Sacrifice game folder to edit the maps.");
        return;
    };
    let tab = &mut app.map_sas2;
    if tab.names.as_ref().is_none_or(|(dir, _)| *dir != root) {
        tab.names = Some((root.clone(), maps::map_names(&root.join(MAP_DIR))));
        tab.sheets = Some(
            crate::catalog::load_texture_catalog(&root)
                .map(|(master, defs)| crate::map_editor_sas2::sheets_from_master(&master, &defs)),
        );
        tab.name.clear();
        tab.reload();
    }
    let (Some((_, names)), Some(sheets)) = (&tab.names, &tab.sheets) else {
        return;
    };
    let sheets = match sheets {
        Ok(sheets) => sheets,
        Err(error) => {
            ui.label(error);
            return;
        }
    };
    if tab.name.is_empty() {
        let first = names.iter().find(|name| *name == FIRST_MAP).or(names.first());
        let Some(first) = first else {
            ui.label("The game folder has no maps.");
            return;
        };
        tab.name = first.clone();
    }

    let mut chosen = tab.name.clone();
    ui.horizontal(|ui| {
        ui.label("Map:");
        let custom = maps::map_names(&maps::working_dir());
        egui::ComboBox::from_id_salt("sas2_map_name")
            .selected_text(chosen.trim_end_matches(".zax"))
            .height(400.0)
            .show_ui(ui, |ui| {
                for name in names {
                    let mut label = name.trim_end_matches(".zax").to_string();
                    if custom.contains(name) {
                        label.push_str(" (in this preset)");
                    }
                    ui.selectable_value(&mut chosen, name.clone(), label);
                }
            });
        ui.label("Everyone online needs the same maps.");
    });
    if chosen != tab.name {
        // Edits stay with the preset being edited, so several maps can change before it is saved.
        match tab.editor.flush_to_working() {
            Ok(()) => {
                tab.name = chosen;
                tab.textures.clear();
            }
            Err(error) => tab.editor.status = format!("Failed to keep this map: {error}"),
        }
    }

    let monsters = &app.working_monster_catalog;
    let ctx = ui.ctx().clone();
    MapTab {
        map_editor: &mut tab.editor,
        sheet_textures: &mut tab.textures,
        load_sheet: &|name| sheet_image(&root, name),
        monsters: &|| {
            monsters
                .iter()
                .flat_map(|catalog| &catalog.monsters)
                .map(|monster| monster.name.clone())
                .collect()
        },
        max_sprites: app.config.map_max_sprites,
    }
    .show(
        ui,
        &ctx,
        MapFile::Sas2 {
            root: root.clone(),
            name: tab.name.clone(),
        },
        sheets,
    );
}
