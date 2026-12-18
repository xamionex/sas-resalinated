use egui::TextureHandle;
use image::RgbaImage;
use image::imageops::FilterType;
use sas_parser::Game;
use sas_parser::xnb_loader::load_texture_from_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Editor state for the Item Icons tab: add custom item icons so custom items don't reuse a vanilla
/// icon.
///
/// Vanilla icons live in `items.xnb` (128x128 tiles). That atlas can't grow (a taller texture
/// exceeds the runtime max), so custom icons live in a SEPARATE atlas (`custom_items.png`) at their
/// own local indices, an item references one with `img = vanilla_capacity + local_index`, and the
/// loader redirects those draws to the custom atlas.
/// Icons are edited in the game's working-assets folder and only composited into the live config
/// (`textures/custom_items.png`) on Apply.
const COLS: u32 = 32;
const TILE: u32 = 128;

#[derive(Default)]
pub struct ImageEditor {
    pub loaded: bool,
    pub game: Option<Game>,
    pub base_dir: PathBuf,
    /// Vanilla atlas slot count. An item's custom icon is `capacity + local`.
    pub capacity: u32,
    pub vanilla_size: (u32, u32),
    /// (local index, preview handle) for each custom icon in the working folder.
    pub icons: Vec<(i32, TextureHandle)>,
    pub status: Option<String>,
}

impl ImageEditor {
    pub fn icons_dir(&self) -> PathBuf {
        self.base_dir.join(crate::assets::ICONS_DIR)
    }

    fn items_xnb(game_path: &Path) -> PathBuf {
        game_path.join("Content").join("gfx").join("items.xnb")
    }

    pub fn ensure_loaded(
        &mut self,
        ctx: &egui::Context,
        game_path: &Path,
        game: Game,
        base_dir: &Path,
    ) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.game = Some(game);
        self.base_dir = base_dir.to_path_buf();
        self.reload(ctx, game_path);
    }

    pub fn reload(&mut self, ctx: &egui::Context, game_path: &Path) {
        let game = self.game.unwrap_or(Game::Sas2);
        match load_texture_from_path(Self::items_xnb(game_path).to_str().unwrap_or("")) {
            Ok(img) => {
                self.vanilla_size = (img.width(), img.height());
                self.capacity = match game {
                    Game::Sas1 => {
                        let blocks = ((img.width() + 2047) / 2048).max(1);
                        let rows = (img.height() / TILE).max(1);
                        blocks * rows * 16
                    }
                    Game::Sas2 => (img.height() / TILE).max(1) * COLS,
                };
            }
            Err(e) => {
                self.status = Some(format!("Could not read items.xnb: {}", e));
                self.capacity = 1024;
            }
        }

        self.icons.clear();
        let mut found = icon_indices(&self.icons_dir());
        found.sort();
        for index in found {
            let png = self.icons_dir().join(format!("{}.png", index));
            if let Ok(img) = image::open(&png) {
                let rgba = img.to_rgba8();
                let (w, h) = (rgba.width() as usize, rgba.height() as usize);
                let ci = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
                let handle =
                    ctx.load_texture(format!("custom_icon_{}", index), ci, Default::default());
                self.icons.push((index, handle));
            }
        }
    }

    /// Global `img` value an item should use to show the custom icon at `local`.
    pub fn global_img(&self, local: i32) -> i32 {
        self.capacity as i32 + local
    }

    /// Lowest free local index in the custom atlas (0..1023).
    pub fn next_free_local(&self) -> Option<i32> {
        let taken: HashSet<i32> = self.icons.iter().map(|(i, _)| *i).collect();
        (0..(COLS * COLS) as i32).find(|i| !taken.contains(i))
    }

    /// Import an image as the next free custom icon (resized to 128x128). Returns its local index.
    pub fn import_icon(
        &mut self,
        ctx: &egui::Context,
        game_path: &Path,
        src: &Path,
    ) -> Result<i32, String> {
        let local = self
            .next_free_local()
            .ok_or("No free custom-icon slots left")?;
        let dir = self.icons_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create icons dir: {}", e))?;
        let img = image::open(src).map_err(|e| format!("Failed to read image: {}", e))?;
        let icon = image::imageops::resize(&img.to_rgba8(), TILE, TILE, FilterType::Lanczos3);
        icon.save(dir.join(format!("{}.png", local)))
            .map_err(|e| format!("Failed to write icon: {}", e))?;
        self.reload(ctx, game_path);
        Ok(local)
    }

    pub fn delete_icon(&mut self, ctx: &egui::Context, game_path: &Path, local: i32) {
        let png = self.icons_dir().join(format!("{}.png", local));
        let _ = std::fs::remove_file(&png);
        self.reload(ctx, game_path);
    }
}

/// Local indices of every `<n>.png` in an icons folder.
pub fn icon_indices(dir: &Path) -> Vec<i32> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("png") {
                if let Some(i) = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse().ok())
                {
                    out.push(i);
                }
            }
        }
    }
    out
}

/// Composite `icons_dir/<local>.png` files into a single custom atlas PNG (32-col grid, 128px tiles) at `dest`.
/// Used at Apply time on the merged icon set. No-op (removes dest) if empty.
pub fn build_custom_atlas(icons_dir: &Path, dest: &Path) -> Result<(), String> {
    let mut indices = icon_indices(icons_dir);
    indices.sort();
    if indices.is_empty() {
        let _ = std::fs::remove_file(dest);
        return Ok(());
    }
    let max = *indices.iter().max().unwrap() as u32;
    let rows = (max / COLS) + 1;
    let mut atlas = RgbaImage::new(COLS * TILE, rows * TILE);
    for local in indices {
        let png = icons_dir.join(format!("{}.png", local));
        if let Ok(img) = image::open(&png) {
            let icon = image::imageops::resize(&img.to_rgba8(), TILE, TILE, FilterType::Lanczos3);
            let x = ((local as u32) % COLS) * TILE;
            let y = ((local as u32) / COLS) * TILE;
            image::imageops::replace(&mut atlas, &icon, x as i64, y as i64);
        }
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create dir: {}", e))?;
    }
    atlas
        .save(dest)
        .map_err(|e| format!("Failed to write custom atlas: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sas_resalinated_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn custom_atlas_places_icons_on_a_32_column_grid() {
        let dir = temp_dir("custom_atlas");
        let icons = dir.join(crate::assets::ICONS_DIR);
        std::fs::create_dir_all(&icons).unwrap();
        image::RgbaImage::from_pixel(128, 128, image::Rgba([255, 0, 0, 255]))
            .save(icons.join("0.png"))
            .unwrap();
        image::RgbaImage::from_pixel(128, 128, image::Rgba([0, 255, 0, 255]))
            .save(icons.join("33.png"))
            .unwrap();
        let dest = dir.join("custom_items.png");

        build_custom_atlas(&icons, &dest).unwrap();

        let atlas = image::open(&dest).unwrap().to_rgba8();
        assert_eq!(atlas.dimensions(), (COLS * TILE, 2 * TILE));
        assert_eq!(atlas.get_pixel(0, 0), &image::Rgba([255, 0, 0, 255]));
        assert_eq!(atlas.get_pixel(TILE, TILE), &image::Rgba([0, 255, 0, 255]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_icon_indices_start_after_vanilla_capacity() {
        let mut editor = ImageEditor::default();
        editor.capacity = 1024;
        assert_eq!(editor.global_img(0), 1024);
        assert_eq!(editor.global_img(7), 1031);
    }

    #[test]
    fn an_empty_icon_folder_removes_the_atlas() {
        let dir = temp_dir("empty_atlas");
        let icons = dir.join(crate::assets::ICONS_DIR);
        std::fs::create_dir_all(&icons).unwrap();
        let dest = dir.join("custom_items.png");
        std::fs::write(&dest, b"stale").unwrap();

        build_custom_atlas(&icons, &dest).unwrap();

        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
