//! Salt and Sacrifice map tab: picks one of the game's maps and edits it with the shared map editor.

use crate::app::ResalinatedApp;
use crate::custom_map_sas2::{self as maps, MAP_DIR};
use crate::map_editor::{MapEditor, MapFile};
use crate::tabs::map::MapTab;
use crate::map_editor_sas2::sheets_from_master;
use crate::texture_editor::TextureEditor;
use egui::{TextureHandle, Ui};
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Map shown first. Every player starts there.
const FIRST_MAP: &str = "camp.zax";

#[derive(Default)]
pub struct MapTabSas2 {
    pub editor: MapEditor,
    name: String,
    /// Names of the game's maps, with the folder they come from.
    names: Option<(PathBuf, Vec<String>)>,
    /// The preset's sheets in the form the map editor reads.
    pub(crate) sheets: Option<TextureSheetCatalog>,
    /// The game's own sheets.
    pub(crate) vanilla_sheets: Option<TextureSheetCatalog>,
    pub(crate) textures: HashMap<String, TextureHandle>,
    /// Override images as they were when their texture was loaded.
    stamps: HashMap<String, Option<(SystemTime, u64)>>,
}

impl MapTabSas2 {
    /// Forget the open map, so the tab reads it again from the preset being edited.
    pub fn reload(&mut self) {
        self.editor = MapEditor::default();
        self.textures.clear();
        self.stamps.clear();
        self.sheets = None;
        self.vanilla_sheets = None;
    }

    /// Take over the cells of the texture editor.
    pub(crate) fn refresh_sheets(&mut self, source: &TextureEditor) {
        let Some(defs) = &source.flag_defs else {
            return;
        };
        self.sheets = source.master.as_ref().map(|master| sheets_from_master(master, defs));
        if self.vanilla_sheets.is_none() {
            self.vanilla_sheets = source.vanilla_master.as_ref().map(|master| sheets_from_master(master, defs));
        }
        self.editor.issues_revision = u64::MAX;
    }

    /// Load the sheets when there are none yet, or again when `opened`, since other tabs may have edited them.
    pub(crate) fn ensure_sheets(&mut self, source: &mut TextureEditor, root: &Path, opened: bool) {
        source.ensure_loaded(root);
        if opened || self.sheets.is_none() {
            self.refresh_sheets(source);
            let stamps = &mut self.stamps;
            self.textures.retain(|name, _| {
                stamps.get(name).is_some_and(|seen| *seen == image_stamp(root, name))
            });
            stamps.retain(|name, _| self.textures.contains_key(name));
        }
    }

    /// Note how the image of each new texture looked on disk.
    pub(crate) fn stamp_textures(&mut self, root: &Path) {
        for name in self.textures.keys() {
            if !self.stamps.contains_key(name) {
                self.stamps.insert(name.clone(), image_stamp(root, name));
            }
        }
    }

    pub(crate) fn image_changed(&mut self, sheet: &str) {
        self.textures.remove(sheet);
        self.stamps.remove(sheet);
        self.editor.missing_textures.remove(sheet);
    }
}

impl MapTabSas2 {
    /// Load the texture again if its image was saved since.
    pub(crate) fn reload_if_saved(&mut self, root: &Path, sheet: &str) {
        if self.stamps.get(sheet).is_some_and(|seen| *seen != image_stamp(root, sheet)) {
            self.image_changed(sheet);
        }
    }
}

fn image_stamp(root: &Path, name: &str) -> Option<(SystemTime, u64)> {
    crate::sheet_edit::stamp(&TextureEditor::png_override_path(root, name))
}

pub(crate) fn sheet_image(root: &Path, name: &str) -> Option<image::RgbaImage> {
    let png = TextureEditor::png_override_path(root, name);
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
        // The first time there is nothing to forget, and Map Sprites may already have picked a sprite.
        if tab.names.is_some() {
            tab.name.clear();
            tab.reload();
        }
        tab.names = Some((root.clone(), maps::map_names(&root.join(MAP_DIR))));
    }
    let opened = tab.editor.opened(ui.ctx());
    tab.ensure_sheets(&mut app.texture_editor, &root, opened);
    let (Some((_, names)), Some(sheets)) = (&tab.names, &tab.sheets) else {
        ui.label(app.texture_editor.status.as_deref().unwrap_or("master.zcm not loaded."));
        return;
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
    tab.stamp_textures(&root);
}
