//! Map sprite editing shared by both games: replacing images, pivots, effects and the preset's own sprite sheets.
//!
//! Maps store a sheet name and a cell index, so a cell never changes its index here. Freed indexes are not used again either, since a map that isn't open may still hold them.

use crate::map_editor::MapEditor;
use crate::sheet_edit::{self, CellRect};
use eframe::egui::{self, TextureHandle};
use image::RgbaImage;
use sas_parser::Game;
use sas_parser::sas1::map::Sas1Map;
use sas_parser::sas1::texture_sheet::{SpriteCell, TextureSheet, TextureSheetCatalog};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Side of a new sheet of the preset.
const OWN_SHEET_SIZE: u32 = 1024;
/// Texture type of sheets that maps draw from.
pub const MAP_SHEET: i32 = 2;
/// Texture type of breakable objects.
pub const BREAKABLE_SHEET: i32 = 3;

/// SaS1 cell flags that only change how a sprite is drawn.
pub const SAS1_EFFECTS: [(i32, &str); 25] = [
    (1, "Layer bump"),
    (2, "Layer bump x4"),
    (3, "Layer bump x8"),
    (4, "Torch"),
    (5, "Sway"),
    (6, "Candle"),
    (7, "Campfire"),
    (8, "Fog"),
    (17, "Fireplace"),
    (18, "Brazier"),
    (19, "Lantern"),
    (21, "Rain"),
    (25, "Big glowshroom"),
    (26, "Small glowshroom"),
    (34, "Grass"),
    (35, "Slow sway"),
    (61, "Leaf sway"),
    (62, "Branch sway"),
    (63, "Trickle"),
    (64, "Big trickle"),
    (65, "Candle row"),
    (74, "Sprite candle"),
    (88, "Vertical trickle"),
    (89, "Flickering candle"),
    (92, "Brand fire"),
];

/// SaS1 effects that give off fire or water. The game only does that on the two mid layers.
const SAS1_MID_LAYER_EFFECTS: [i32; 7] = [4, 7, 17, 18, 63, 88, 92];

pub fn needs_mid_layer(game: Game, effect: &str) -> bool {
    game == Game::Sas1
        && SAS1_EFFECTS.iter().any(|(id, name)| *name == effect && SAS1_MID_LAYER_EFFECTS.contains(id))
}

/// A sprite by sheet name and cell index, the way maps store it.
pub type SpriteKey = (String, usize);

/// The sheets of one game with the edits of the open preset.
pub trait SpriteStore {
    fn game(&self) -> Game;
    fn sheets(&self) -> &TextureSheetCatalog;
    fn vanilla(&self) -> &TextureSheetCatalog;
    /// The preset's PNG and the game's xnb of a sheet.
    fn files(&self, sheet: &str) -> (PathBuf, PathBuf);
    /// Write name, rectangle and origin of a cell. Its effects stay.
    fn set_cell(&mut self, sheet: &str, index: usize, cell: &SpriteCell);
    /// Put a cell back to how the game has it.
    fn restore_cell(&mut self, sheet: &str, index: usize);
    fn add_sheet(&mut self, name: &str);
    /// Append a cell without effects and return its index.
    fn push_cell(&mut self, sheet: &str, cell: &SpriteCell) -> Result<usize, String>;
    fn remove_cell(&mut self, sheet: &str, index: usize);
    /// Names of the effects a sprite can have.
    fn effects(&self) -> Vec<String>;
    fn effect(&self, sheet: &str, index: usize) -> Option<String>;
    fn set_effect(&mut self, sheet: &str, index: usize, effect: Option<&str>);
    /// The image of a sheet was written to disk.
    fn image_changed(&mut self, sheet: &str);
    /// The map editor of this game.
    fn map_editor(&self) -> &MapEditor;
    fn map_editor_mut(&mut self) -> &mut MapEditor;
    fn texture(&self, sheet: &str) -> Option<TextureHandle>;
    /// Load a sheet for display. One without an image is noted in the map editor, so it isn't tried every frame.
    fn load_texture(&mut self, ctx: &egui::Context, sheet: &str) -> Option<TextureHandle>;
}

fn rect_of(cell: &SpriteCell) -> CellRect {
    (cell.x, cell.y, cell.width, cell.height)
}

pub fn cell<'a>(sheets: &'a TextureSheetCatalog, key: &SpriteKey) -> Option<&'a SpriteCell> {
    sheets.get(&key.0)?.cells.get(key.1)?.as_ref()
}

/// Whether a sheet belongs to the preset instead of the game.
pub fn is_own(store: &dyn SpriteStore, sheet: &str) -> bool {
    store.vanilla().get(sheet).is_none()
}

/// Whether maps refer to the cells of a texture type by index.
pub fn is_map_sheet(kind: i32) -> bool {
    kind == MAP_SHEET || kind == BREAKABLE_SHEET
}

pub fn map_sheets(sheets: &TextureSheetCatalog) -> impl Iterator<Item = &TextureSheet> {
    sheets.sheets.iter().filter(|sheet| is_map_sheet(sheet.kind))
}

/// Why a sprite can't be copied, for sprites the game does more with than drawing them.
pub fn game_use(game: Game, sheets: &TextureSheetCatalog, key: &SpriteKey) -> Option<&'static str> {
    let (sheet, index) = (key.0.as_str(), key.1);
    if sheet == "entities" {
        return Some("The game uses this marker to place things such as doors and triggers, so it can't be copied.");
    }
    if sheets.get(sheet).is_some_and(|sheet| sheet.kind == BREAKABLE_SHEET) {
        return Some("Players can break this object, so it can't be copied.");
    }
    let moving = match game {
        Game::Sas1 => matches!((sheet, index), ("castle", 103) | ("dungeon", 31..=33) | ("swamp", 0 | 3)),
        Game::Sas2 => false,
    };
    moving.then_some("The game builds a moving platform from this sprite and the ones after it, so it can't be copied.")
}

/// Rectangles new pixels have to stay clear of. The places the game's own cells had count too, so a reset can bring them back.
fn occupied(store: &dyn SpriteStore, sheet: &str) -> Vec<CellRect> {
    occupied_by_others(store, sheet, None)
}

fn occupied_by_others(store: &dyn SpriteStore, sheet: &str, except: Option<usize>) -> Vec<CellRect> {
    [store.sheets(), store.vanilla()]
        .into_iter()
        .filter_map(|catalog| catalog.get(sheet))
        .flat_map(|sheet| sheet.cells.iter().enumerate())
        .filter(|(index, _)| Some(*index) != except)
        .filter_map(|(_, cell)| cell.as_ref().map(rect_of))
        .collect()
}

/// Give a sprite a new image. The pivot keeps its relative place.
pub fn replace_image(store: &mut dyn SpriteStore, key: &SpriteKey, image: &RgbaImage) -> Result<(), String> {
    let mut edited = cell(store.sheets(), key).cloned().ok_or("This sprite no longer exists")?;
    let (png, xnb) = store.files(&key.0);
    let current = rect_of(&edited);
    // A sprite that moved away still counts at its old place, or resetting it would paint over this one.
    let others = occupied_by_others(store, &key.0, Some(key.1));
    let (x, y, w, h) =
        sheet_edit::replace_cell_image(&png, &xnb, current, &others, &occupied(store, &key.0), image)?;
    let along = |origin: f32, start: i32, old: i32, new_start: i32, new: i32| {
        new_start as f32 + (origin - start as f32) * new as f32 / old.max(1) as f32
    };
    edited.origin_x = along(edited.origin_x, current.0, current.2, x, w);
    edited.origin_y = along(edited.origin_y, current.1, current.3, y, h);
    (edited.x, edited.y, edited.width, edited.height) = (x, y, w, h);
    store.set_cell(&key.0, key.1, &edited);
    if (x, y) != (current.0, current.1) {
        free_pixels(store, &key.0, current)?;
    }
    store.image_changed(&key.0);
    Ok(())
}

/// Clear the pixels a sprite left behind, unless another cell or the game's own version still needs them.
fn free_pixels(store: &dyn SpriteStore, sheet: &str, rect: CellRect) -> Result<(), String> {
    if occupied(store, sheet).iter().any(|other| sheet_edit::overlaps(rect, *other)) {
        return Ok(());
    }
    sheet_edit::clear_cell(&store.files(sheet).0, rect)
}

/// Delete a sprite of the preset's own sheet. Map undo steps that would bring it back go too.
pub fn delete_sprite(store: &mut dyn SpriteStore, key: &SpriteKey) -> Result<(), String> {
    let rect = cell(store.sheets(), key).map(rect_of).ok_or("This sprite no longer exists")?;
    store.remove_cell(&key.0, key.1);
    let editor = store.map_editor_mut();
    if editor.history.uses(&key.0, key.1) {
        editor.history.clear();
    }
    if editor.palette_sheet == key.0 && usize::try_from(editor.palette_cell.unwrap_or(-1)) == Ok(key.1) {
        editor.palette_cell = None;
    }
    free_pixels(store, &key.0, rect)?;
    store.image_changed(&key.0);
    Ok(())
}

/// The image of a sprite as the preset has it.
pub fn sprite_image(store: &dyn SpriteStore, key: &SpriteKey) -> Result<RgbaImage, String> {
    let cell = cell(store.sheets(), key).ok_or("This sprite no longer exists")?;
    let (png, xnb) = store.files(&key.0);
    sheet_edit::crop_cell(&sheet_edit::load_sheet_image(&png, &xnb)?, rect_of(cell))
}

/// A name no other preset has, so two presets with new sprites work together.
fn new_sheet_name(store: &dyn SpriteStore) -> String {
    let mut seed = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |time| time.as_nanos() as u64)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    loop {
        let name = format!("sprites_{:08x}", seed >> 32);
        if store.sheets().get(&name).is_none() {
            return name;
        }
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    }
}


/// Add a sprite to the preset's own sheet with a centered pivot.
pub fn add_sprite(store: &mut dyn SpriteStore, name: &str, image: &RgbaImage) -> Result<SpriteKey, String> {
    sheet_edit::check_size(image)?;
    let own = map_sheets(store.sheets())
        .filter(|sheet| sheet.kind == MAP_SHEET && is_own(store, &sheet.name))
        .last()
        .map(|sheet| sheet.name.clone());
    let place = |store: &dyn SpriteStore, sheet: &str| {
        let (png, xnb) = store.files(sheet);
        sheet_edit::replace_cell_image(&png, &xnb, (0, 0, 0, 0), &[], &occupied(store, sheet), image)
    };
    let placed = match own {
        Some(sheet) => match place(store, &sheet) {
            Ok(rect) => Some((sheet, rect)),
            Err(_) => {
                // Only a full sheet calls for another one, not one that can't be read.
                let (png, xnb) = store.files(&sheet);
                sheet_edit::load_sheet_image(&png, &xnb)?;
                None
            }
        },
        None => None,
    };
    let (sheet, rect) = match placed {
        Some(placed) => placed,
        None => {
            let sheet = new_sheet_name(store);
            let png = store.files(&sheet).0;
            let rect = sheet_edit::save_blank(&png, OWN_SHEET_SIZE)
                .and_then(|()| place(store, &sheet))
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&png);
                })?;
            store.add_sheet(&sheet);
            (sheet, rect)
        }
    };
    let (x, y, width, height) = rect;
    let index = store.push_cell(
        &sheet,
        &SpriteCell {
            name: name.to_string(),
            x,
            y,
            width,
            height,
            origin_x: x as f32 + width as f32 / 2.0,
            origin_y: y as f32 + height as f32 / 2.0,
            ..Default::default()
        },
    )?;
    store.image_changed(&sheet);
    Ok((sheet, index))
}

/// Add an image file as a sprite named after the file.
pub fn add_file(store: &mut dyn SpriteStore, path: &Path) -> Result<SpriteKey, String> {
    let image = image::open(path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .to_rgba8();
    let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned());
    add_sprite(store, &name.unwrap_or_default(), &image)
}

/// Copy a sprite with its pivot and effect into the preset's own sheet.
pub fn copy_sprite(store: &mut dyn SpriteStore, key: &SpriteKey) -> Result<SpriteKey, String> {
    let source = cell(store.sheets(), key).cloned().ok_or("This sprite no longer exists")?;
    let effect = store.effect(&key.0, key.1);
    let image = sprite_image(store, key)?;
    let copy = add_sprite(store, &source.name, &image)?;
    if let Some(mut edited) = cell(store.sheets(), &copy).cloned() {
        edited.origin_x = edited.x as f32 + source.origin_x - source.x as f32;
        edited.origin_y = edited.y as f32 + source.origin_y - source.y as f32;
        store.set_cell(&copy.0, copy.1, &edited);
    }
    store.set_effect(&copy.0, copy.1, effect.as_deref());
    Ok(copy)
}

/// Bring back the game's image and pivot of a sprite.
pub fn reset_sprite(store: &mut dyn SpriteStore, key: &SpriteKey) -> Result<(), String> {
    let original = cell(store.vanilla(), key).cloned().ok_or("The game has no such sprite")?;
    let (png, xnb) = store.files(&key.0);
    if png.exists() {
        let game = sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())?;
        let mut sheet = sheet_edit::load_sheet_image(&png, &xnb)?;
        sheet_edit::paste_cell(&mut sheet, rect_of(&original), &sheet_edit::crop_cell(&game, rect_of(&original))?)?;
        sheet_edit::save_png(&sheet, &png)?;
        store.restore_cell(&key.0, key.1);
        let same_cells = store.sheets().get(&key.0).map(|sheet| &sheet.cells)
            == store.vanilla().get(&key.0).map(|sheet| &sheet.cells);
        if same_cells && changed_pixels(store, &key.0, &sheet, &game).is_empty() {
            std::fs::remove_file(&png).map_err(|error| format!("{}: {error}", png.display()))?;
        }
    } else {
        store.restore_cell(&key.0, key.1);
    }
    store.image_changed(&key.0);
    Ok(())
}

/// Cells of a sheet whose pixels differ from the game's at the same place.
fn changed_pixels(store: &dyn SpriteStore, sheet: &str, image: &RgbaImage, game: &RgbaImage) -> HashSet<usize> {
    let Some(sheet) = store.vanilla().get(sheet) else {
        return HashSet::new();
    };
    let pixel = |image: &RgbaImage, x: u32, y: u32| {
        image.get_pixel_checked(x, y).map_or([0; 4], |pixel| if pixel[3] == 0 { [0; 4] } else { pixel.0 })
    };
    sheet
        .cells
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| Some((index, cell.as_ref()?)))
        .filter(|(_, cell)| {
            let (x0, y0) = (cell.x.max(0) as u32, cell.y.max(0) as u32);
            let x1 = cell.x.saturating_add(cell.width).max(0) as u32;
            let y1 = cell.y.saturating_add(cell.height).max(0) as u32;
            (y0..y1).any(|y| (x0..x1).any(|x| pixel(image, x, y) != pixel(game, x, y)))
        })
        .map(|(index, _)| index)
        .collect()
}

type Stamp = Option<(SystemTime, u64)>;

/// Remembers which sprites have new pixels, so sheets are only compared after they change on disk.
#[derive(Default)]
pub struct ChangedSprites(HashMap<String, (Stamp, HashSet<usize>)>);

impl ChangedSprites {
    /// Whether a sprite of the game looks different or has another pivot in this preset.
    pub fn contains(&mut self, store: &dyn SpriteStore, sheet: &str, index: usize) -> bool {
        self.of_sheet(store, sheet).contains(&index)
    }

    /// Every changed sprite of one of the game's sheets.
    pub fn of_sheet(&mut self, store: &dyn SpriteStore, sheet: &str) -> HashSet<usize> {
        let (Some(original), Some(current)) = (store.vanilla().get(sheet), store.sheets().get(sheet)) else {
            return HashSet::new();
        };
        let moved = original.cells.iter().enumerate().filter(|(index, cell)| {
            cell.is_some() && current.cells.get(*index) != Some(*cell)
        });
        let mut changed: HashSet<usize> = moved.map(|(index, _)| index).collect();
        let (png, xnb) = store.files(sheet);
        let now = sheet_edit::stamp(&png);
        if now.is_none() {
            return changed;
        }
        if self.0.get(sheet).is_none_or(|(seen, _)| *seen != now) {
            let images = sheet_edit::load_sheet_image(&png, &xnb).and_then(|image| {
                let game = sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())?;
                Ok((image, game))
            });
            let cells = images.map_or_else(
                |_| HashSet::new(),
                |(image, game)| changed_pixels(store, sheet, &image, &game),
            );
            self.0.insert(sheet.to_string(), (now, cells));
        }
        changed.extend(&self.0[sheet].1);
        changed
    }
}

/// How often a map uses each sprite.
pub fn usage(map: &Sas1Map) -> HashMap<SpriteKey, usize> {
    let mut counts = HashMap::new();
    for seg in map.layers.iter().flatten() {
        if let Ok(index) = usize::try_from(seg.idx) {
            *counts.entry((seg.texture.clone(), index)).or_insert(0) += 1;
        }
    }
    counts
}

/// Maps saved in the working folder that use a sprite, except the open one.
pub fn saved_maps_using(store: &dyn SpriteStore, key: &SpriteKey, open: Option<&Path>) -> Result<Vec<String>, String> {
    let game = store.game();
    let paths: Vec<PathBuf> = match game {
        Game::Sas1 => [false, true].map(crate::map_editor::map_working_path).to_vec(),
        Game::Sas2 => {
            let dir = crate::custom_map_sas2::working_dir();
            crate::custom_map_sas2::map_names(&dir).iter().map(|name| dir.join(name)).collect()
        }
    };
    let mut found = Vec::new();
    for path in paths.iter().filter(|path| path.exists() && Some(path.as_path()) != open) {
        let map = crate::map_editor::read_map_file(game, path, store.sheets())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if usage(&map).contains_key(key) {
            found.push(match game {
                Game::Sas1 => path.parent().and_then(Path::file_name),
                Game::Sas2 => path.file_stem(),
            }
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()));
        }
    }
    Ok(found)
}

struct OpenSprite {
    key: SpriteKey,
    temp: PathBuf,
    seen: Stamp,
}

/// Sprites open in the external editor. Unlike cells of the Textures tab they may be saved at another size.
#[derive(Default)]
pub struct OpenSprites(Vec<OpenSprite>);

impl OpenSprites {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Write a sprite to its own PNG and watch it. Returns the file to open.
    pub fn export(&mut self, store: &dyn SpriteStore, key: &SpriteKey) -> Result<PathBuf, String> {
        let folder = match store.game() {
            Game::Sas1 => "map-sas1",
            Game::Sas2 => "map-sas2",
        };
        let temp = sheet_edit::cell_temp_dir().join(folder).join(format!("{}_{}.png", key.0, key.1));
        sheet_edit::save_png(&sprite_image(store, key)?, &temp)?;
        self.forget(key);
        self.0.push(OpenSprite {
            key: key.clone(),
            seen: sheet_edit::stamp(&temp),
            temp: temp.clone(),
        });
        Ok(temp)
    }

    pub fn forget(&mut self, key: &SpriteKey) {
        self.0.retain(|open| open.key != *key);
    }

    /// Take over every sprite saved since the last call. Returns a message when there was one.
    pub fn poll(&mut self, store: &mut dyn SpriteStore) -> Option<String> {
        let mut message = None;
        for open in &mut self.0 {
            let now = sheet_edit::stamp(&open.temp);
            if now.is_none() || now == open.seen {
                continue;
            }
            // A save that is still being written fails to decode and is tried again on the next poll.
            let Ok(image) = image::open(&open.temp).map(|image| image.to_rgba8()) else {
                continue;
            };
            open.seen = now;
            message = Some(match replace_image(store, &open.key, &image) {
                Ok(()) => format!("Updated {} {}", open.key.0, open.key.1),
                Err(error) => format!("Failed to update {} {}: {error}", open.key.0, open.key.1),
            });
        }
        message
    }
}

#[cfg(test)]
#[path = "map_sprites_tests.rs"]
mod tests;
