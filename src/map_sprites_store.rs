//! Where each game keeps its map sheets: [`SpriteStore`] for the SaS1 state and for the SaS2 texture editor.

use crate::map_editor::MapEditor;
use crate::map_sprites::{MAP_SHEET, SAS1_EFFECTS, SpriteStore};
use crate::sas1_resalinated::{Sas1State, texture_override_path};
use crate::tabs::map_sas2::MapTabSas2;
use crate::texture_editor::TextureEditor;
use eframe::egui::{self, TextureHandle};
use sas_parser::Game;
use sas_parser::sas1::texture_sheet::{SpriteCell, TextureSheet, TextureSheetCatalog};
use sas_parser::subflags::SubFlagDefCatalog;
use sas_parser::xtexture::{XSpriteRaw, XSubFlagRaw, XTextureRaw};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static NO_SHEETS: LazyLock<TextureSheetCatalog> = LazyLock::new(TextureSheetCatalog::default);

fn xnb_path(root: &Path, sheet: &str) -> PathBuf {
    root.join("Content/gfx").join(format!("{sheet}.xnb"))
}

impl Sas1State {
    fn sprite_cell(&mut self, sheet: &str, index: usize) -> Option<&mut Option<SpriteCell>> {
        self.sheets_dirty = true;
        self.cell_history.forget(sheet);
        self.map_editor.issues_revision = u64::MAX;
        self.sheets.as_mut()?.get_mut(sheet)?.cells.get_mut(index)
    }
}

impl SpriteStore for Sas1State {
    fn game(&self) -> Game {
        Game::Sas1
    }

    fn sheets(&self) -> &TextureSheetCatalog {
        self.sheets.as_ref().unwrap_or(&NO_SHEETS)
    }

    fn vanilla(&self) -> &TextureSheetCatalog {
        self.vanilla_sheets.as_ref().unwrap_or(&NO_SHEETS)
    }

    fn files(&self, sheet: &str) -> (PathBuf, PathBuf) {
        let root = self.root.clone().unwrap_or_default();
        (texture_override_path(sheet), xnb_path(&root, sheet))
    }

    fn set_cell(&mut self, sheet: &str, index: usize, cell: &SpriteCell) {
        if let Some(Some(slot)) = self.sprite_cell(sheet, index) {
            let (char_ref, flags) = (slot.char_ref, slot.flags);
            *slot = SpriteCell {
                char_ref,
                flags,
                ..cell.clone()
            };
        }
    }

    fn restore_cell(&mut self, sheet: &str, index: usize) {
        let original = self.vanilla().get(sheet).and_then(|sheet| sheet.cells.get(index).cloned());
        if let (Some(original), Some(slot)) = (original, self.sprite_cell(sheet, index)) {
            *slot = original;
        }
    }

    fn add_sheet(&mut self, name: &str) {
        if let Some(catalog) = self.sheets.as_mut() {
            catalog.by_name.insert(name.to_string(), catalog.sheets.len());
            catalog.sheets.push(TextureSheet {
                name: name.to_string(),
                kind: MAP_SHEET,
                cells: Vec::new(),
            });
            self.sheets_dirty = true;
        }
    }

    fn push_cell(&mut self, sheet: &str, cell: &SpriteCell) -> Result<usize, String> {
        self.cell_history.forget(sheet);
        let sheet = self
            .sheets
            .as_mut()
            .and_then(|catalog| catalog.get_mut(sheet))
            .ok_or("The sheet no longer exists")?;
        sheet.cells.push(Some(cell.clone()));
        self.sheets_dirty = true;
        Ok(sheet.cells.len() - 1)
    }

    fn remove_cell(&mut self, sheet: &str, index: usize) {
        if let Some(slot) = self.sprite_cell(sheet, index) {
            *slot = None;
        }
    }

    fn effects(&self) -> Vec<String> {
        SAS1_EFFECTS.iter().map(|(_, name)| name.to_string()).collect()
    }

    fn effect(&self, sheet: &str, index: usize) -> Option<String> {
        let flags = self.sheets().get(sheet)?.cells.get(index)?.as_ref()?.flags;
        let (_, name) = SAS1_EFFECTS.iter().find(|(id, _)| *id == flags)?;
        Some(name.to_string())
    }

    fn set_effect(&mut self, sheet: &str, index: usize, effect: Option<&str>) {
        let flags = SAS1_EFFECTS
            .iter()
            .find(|(_, name)| Some(*name) == effect)
            .map_or(0, |(id, _)| *id);
        if let Some(Some(slot)) = self.sprite_cell(sheet, index) {
            slot.flags = flags;
        }
    }

    fn image_changed(&mut self, sheet: &str) {
        self.sheet_textures.remove(sheet);
        self.map_editor.missing_textures.remove(sheet);
        self.map_editor.issues_revision = u64::MAX;
    }

    fn map_editor(&self) -> &MapEditor {
        &self.map_editor
    }

    fn map_editor_mut(&mut self) -> &mut MapEditor {
        &mut self.map_editor
    }

    fn texture(&self, sheet: &str) -> Option<TextureHandle> {
        self.sheet_textures.get(sheet).cloned()
    }

    fn load_texture(&mut self, ctx: &egui::Context, sheet: &str) -> Option<TextureHandle> {
        let texture = self.sheet_texture(ctx, sheet);
        if texture.is_none() {
            self.map_editor.missing_textures.insert(sheet.to_string());
        }
        texture
    }
}

/// The SaS2 sheets live in the texture editor, and the map tab has a copy in the form the map editor reads.
pub struct Sas2Sprites<'a> {
    pub root: &'a Path,
    pub editor: &'a mut TextureEditor,
    pub map: &'a mut MapTabSas2,
}

/// Name of the drawing effect a subflag stands for. The game's own names start with a dash.
fn sas2_effect<'a>(flag: &XSubFlagRaw, defs: &'a SubFlagDefCatalog) -> Option<&'a str> {
    let def = defs.defs.get(usize::try_from(flag.flag_def_idx).ok()?)?;
    if def.name != "Map Flag" || def.index_type0 != 4 {
        return None;
    }
    let (name, _) = def.item_list.get(usize::try_from(flag.index0).ok()?)?;
    let effect = name.strip_prefix('-')?;
    (!matches!(effect, "NoRender" | "WaterLevel")).then_some(effect)
}

impl Sas2Sprites<'_> {
    fn sheet_mut(&mut self, sheet: &str) -> Option<&mut XTextureRaw> {
        self.editor.dirty = true;
        self.editor.history.forget(sheet);
        self.editor.master.as_mut()?.get_mut(sheet)
    }

    fn cell_mut(&mut self, sheet: &str, index: usize) -> Option<&mut Option<XSpriteRaw>> {
        self.sheet_mut(sheet)?.cells.get_mut(index)
    }

    fn cell(&self, sheet: &str, index: usize) -> Option<&XSpriteRaw> {
        self.editor.master.as_ref()?.get(sheet)?.cells.get(index)?.as_ref()
    }

    /// Bring the map tab's copy up to date after an edit.
    fn sync(&mut self) {
        self.map.refresh_sheets(self.editor);
    }

    /// Effects of the game's map sprites with one example each. The example is copied, so every field is one the game uses.
    fn examples(&self) -> Vec<(String, XSubFlagRaw)> {
        let (Some(master), Some(defs)) = (&self.editor.vanilla_master, &self.editor.flag_defs) else {
            return Vec::new();
        };
        let mut examples: Vec<(String, XSubFlagRaw)> = Vec::new();
        let map_sheets = master.entries.iter().filter(|(_, sheet)| sheet.texture_type == MAP_SHEET);
        for flag in map_sheets.flat_map(|(_, sheet)| sheet.cells.iter().flatten()).flat_map(|cell| &cell.subflags) {
            if let Some(name) = sas2_effect(flag, defs)
                && !examples.iter().any(|(known, _)| known == name)
            {
                examples.push((name.to_string(), flag.clone()));
            }
        }
        examples.sort_by(|a, b| a.0.cmp(&b.0));
        examples
    }
}

impl SpriteStore for Sas2Sprites<'_> {
    fn game(&self) -> Game {
        Game::Sas2
    }

    fn sheets(&self) -> &TextureSheetCatalog {
        self.map.sheets.as_ref().unwrap_or(&NO_SHEETS)
    }

    fn vanilla(&self) -> &TextureSheetCatalog {
        self.map.vanilla_sheets.as_ref().unwrap_or(&NO_SHEETS)
    }

    fn files(&self, sheet: &str) -> (PathBuf, PathBuf) {
        (TextureEditor::png_override_path(self.root, sheet), xnb_path(self.root, sheet))
    }

    fn set_cell(&mut self, sheet: &str, index: usize, cell: &SpriteCell) {
        if let Some(Some(slot)) = self.cell_mut(sheet, index) {
            slot.src_rect = (cell.x, cell.y, cell.width, cell.height);
            slot.origin = (cell.origin_x, cell.origin_y);
            // Game names may not be valid UTF-8, so one that wasn't edited keeps its bytes.
            if slot.name() != cell.name {
                slot.name_bytes = cell.name.clone().into_bytes();
            }
        }
        self.sync();
    }

    fn restore_cell(&mut self, sheet: &str, index: usize) {
        let original = self
            .editor
            .vanilla_master
            .as_ref()
            .and_then(|master| master.get(sheet)?.cells.get(index).cloned());
        if let (Some(original), Some(slot)) = (original, self.cell_mut(sheet, index)) {
            *slot = original;
        }
        self.sync();
    }

    fn add_sheet(&mut self, name: &str) {
        if let Some(master) = self.editor.master.as_mut() {
            master.entries.push((
                name.as_bytes().to_vec(),
                XTextureRaw {
                    texture_type: MAP_SHEET,
                    cells: Vec::new(),
                },
            ));
            self.editor.dirty = true;
        }
        self.sync();
    }

    fn push_cell(&mut self, sheet: &str, cell: &SpriteCell) -> Result<usize, String> {
        let sheet = self.sheet_mut(sheet).ok_or("The sheet no longer exists")?;
        sheet.cells.push(Some(XSpriteRaw {
            name_bytes: cell.name.clone().into_bytes(),
            src_rect: (cell.x, cell.y, cell.width, cell.height),
            origin: (cell.origin_x, cell.origin_y),
            ..Default::default()
        }));
        let index = sheet.cells.len() - 1;
        self.sync();
        Ok(index)
    }

    fn remove_cell(&mut self, sheet: &str, index: usize) {
        if let Some(slot) = self.cell_mut(sheet, index) {
            *slot = None;
        }
        self.sync();
    }

    fn effects(&self) -> Vec<String> {
        self.examples().into_iter().map(|(name, _)| name).collect()
    }

    fn effect(&self, sheet: &str, index: usize) -> Option<String> {
        let defs = self.editor.flag_defs.as_ref()?;
        let flags = &self.cell(sheet, index)?.subflags;
        flags.iter().find_map(|flag| sas2_effect(flag, defs)).map(str::to_string)
    }

    fn set_effect(&mut self, sheet: &str, index: usize, effect: Option<&str>) {
        let flag = self
            .examples()
            .into_iter()
            .find(|(name, _)| Some(name.as_str()) == effect)
            .map(|(_, flag)| flag);
        if let Some(Some(slot)) = self.cell_mut(sheet, index) {
            slot.subflags = flag.into_iter().collect();
        }
        self.sync();
    }

    fn image_changed(&mut self, sheet: &str) {
        self.editor.sheet_for = None;
        self.map.image_changed(sheet);
    }

    fn map_editor(&self) -> &MapEditor {
        &self.map.editor
    }

    fn map_editor_mut(&mut self) -> &mut MapEditor {
        &mut self.map.editor
    }

    fn texture(&self, sheet: &str) -> Option<TextureHandle> {
        self.map.textures.get(sheet).cloned()
    }

    fn load_texture(&mut self, ctx: &egui::Context, sheet: &str) -> Option<TextureHandle> {
        let Some(image) = crate::tabs::map_sas2::sheet_image(self.root, sheet) else {
            self.map.editor.missing_textures.insert(sheet.to_string());
            return None;
        };
        let texture = crate::sas1_resalinated::upload_sheet(ctx, sheet, image);
        self.map.textures.insert(sheet.to_string(), texture.clone());
        Some(texture)
    }
}
