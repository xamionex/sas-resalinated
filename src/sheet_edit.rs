//! Sheet editing shared by the texture tabs of both games: pixels, new cell placement, single cell editing in an external program and cell undo.

use image::{RgbaImage, imageops};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Cell rectangle in sheet pixels: x, y, width, height.
pub type CellRect = (i32, i32, i32, i32);

/// Side of the transparent image a new texture starts with.
pub const BLANK_SHEET: u32 = 256;
/// Side of a new cell when no cell is selected.
pub const DEFAULT_CELL: i32 = 64;
/// Largest sheet side the editor will create.
const MAX_SHEET: u32 = 8192;
const UNDO_LIMIT: usize = 100;

/// The override PNG if there is one, otherwise the game's own xnb.
pub fn load_sheet_image(png: &Path, xnb: &Path) -> Result<RgbaImage, String> {
    if png.exists() {
        image::open(png)
            .map(|image| image.to_rgba8())
            .map_err(|e| format!("Failed to read {}: {e}", png.display()))
    } else {
        sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())
    }
}

pub fn save_png(image: &RgbaImage, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    image
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

pub fn save_blank_sheet(png: &Path) -> Result<(), String> {
    save_blank(png, BLANK_SHEET)
}

/// Write a transparent image with sides of `size` pixels.
pub fn save_blank(png: &Path, size: u32) -> Result<(), String> {
    save_png(&RgbaImage::new(size, size), png)
}

/// Open a file in the configured editor, or with the OS handler when none is set.
pub fn launch_editor(path: &Path, editor: &str) -> Result<(), String> {
    let editor = editor.trim();
    if editor.is_empty() {
        open::that(path).map_err(|e| format!("Failed to open editor: {e}"))
    } else {
        std::process::Command::new(editor)
            .arg(path)
            .spawn()
            .map(drop)
            .map_err(|e| format!("Failed to launch '{editor}': {e}"))
    }
}

/// A new cell copies the size of the selected one.
pub fn new_cell_size(selected: Option<CellRect>) -> (i32, i32) {
    match selected {
        Some((_, _, w, h)) if w > 0 && h > 0 => (w, h),
        _ => (DEFAULT_CELL, DEFAULT_CELL),
    }
}

/// First spot, row by row, where a w by h cell touches no cell and no visible pixel, keeping a 1px gap.
pub fn find_free_spot(
    size: (u32, u32),
    cells: &[CellRect],
    image: Option<&RgbaImage>,
    w: i32,
    h: i32,
) -> Option<(i32, i32)> {
    let (sw, sh) = (size.0 as usize, size.1 as usize);
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    if w > sw || h > sh {
        return None;
    }
    // Summed area table of used pixels, so every candidate spot is a constant time test.
    let stride = sw + 1;
    let mut used = vec![0u32; stride * (sh + 1)];
    if let Some(image) = image {
        for (x, y, pixel) in image.enumerate_pixels() {
            if pixel[3] != 0 && (x as usize) < sw && (y as usize) < sh {
                used[(y as usize + 1) * stride + x as usize + 1] = 1;
            }
        }
    }
    for &(cx, cy, cw, ch) in cells {
        let x1 = (cx.saturating_add(cw.max(0))).clamp(0, sw as i32) as usize;
        let y1 = (cy.saturating_add(ch.max(0))).clamp(0, sh as i32) as usize;
        for y in cy.clamp(0, sh as i32) as usize..y1 {
            for x in cx.clamp(0, sw as i32) as usize..x1 {
                used[(y + 1) * stride + x + 1] = 1;
            }
        }
    }
    for y in 1..=sh {
        for x in 1..=sw {
            let i = y * stride + x;
            used[i] = used[i] + used[i - 1] + used[i - stride] - used[i - stride - 1];
        }
    }
    for y in 0..=sh - h {
        for x in 0..=sw - w {
            let (x0, y0) = (x.saturating_sub(1), y.saturating_sub(1));
            let (x1, y1) = ((x + w + 1).min(sw), (y + h + 1).min(sh));
            let count = (used[y1 * stride + x1] + used[y0 * stride + x0])
                - (used[y0 * stride + x1] + used[y1 * stride + x0]);
            if count == 0 {
                return Some((x as i32, y as i32));
            }
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    /// New sheet size when the image had to grow.
    pub grown: Option<(u32, u32)>,
}

/// Find room for a new cell. When the sheet is full, the override PNG gains transparent rows so existing cells stay put.
pub fn place_new_cell(
    png: &Path,
    xnb: &Path,
    cells: &[CellRect],
    w: i32,
    h: i32,
) -> Result<Placement, String> {
    let image = match load_sheet_image(png, xnb) {
        Ok(image) => Some(image),
        Err(error) if png.exists() => return Err(error),
        Err(_) => None,
    };
    let right = cells.iter().map(|c| c.0.saturating_add(c.2.max(0))).max();
    let bottom = cells.iter().map(|c| c.1.saturating_add(c.3.max(0))).max();
    let bottom = bottom.unwrap_or(0).max(0) as u32;
    let size = image.as_ref().map(RgbaImage::dimensions).unwrap_or_else(|| {
        (
            (right.unwrap_or(0).max(0) as u32).max(BLANK_SHEET),
            bottom.max(BLANK_SHEET),
        )
    });
    if let Some((x, y)) = find_free_spot(size, cells, image.as_ref(), w, h) {
        return Ok(Placement { x, y, grown: None });
    }
    let lowest_pixel = image
        .as_ref()
        .and_then(|image| {
            image
                .enumerate_pixels()
                .filter(|(_, _, pixel)| pixel[3] != 0)
                .map(|(_, y, _)| y + 1)
                .max()
        })
        .unwrap_or(0);
    let used = bottom.max(lowest_pixel);
    let y = if used == 0 { 0 } else { used.saturating_add(1) };
    let new_w = size.0.max(w.max(1) as u32);
    let new_h = size.1.max(y.saturating_add(h.max(1) as u32));
    if new_w > MAX_SHEET || new_h > MAX_SHEET {
        return Err(format!(
            "No free space and the sheet cannot grow past {MAX_SHEET} pixels"
        ));
    }
    let mut grown = None;
    if let Some(image) = image
        && (new_w, new_h) != size
    {
        let mut taller = RgbaImage::new(new_w, new_h);
        imageops::replace(&mut taller, &image, 0, 0);
        save_png(&taller, png)?;
        grown = Some((new_w, new_h));
    }
    Ok(Placement {
        x: 0,
        y: y as i32,
        grown,
    })
}

/// Copy one cell out of the sheet. Parts outside the sheet stay transparent.
pub fn crop_cell(sheet: &RgbaImage, rect: CellRect) -> Result<RgbaImage, String> {
    let (x, y, w, h) = rect;
    if w <= 0 || h <= 0 || w as u32 > MAX_SHEET || h as u32 > MAX_SHEET {
        return Err("Give the cell a usable width and height first".into());
    }
    let mut cell = RgbaImage::new(w as u32, h as u32);
    imageops::replace(&mut cell, sheet, -(x as i64), -(y as i64));
    Ok(cell)
}

/// Put an edited cell back, replacing its pixels. The size has to match the cell.
pub fn paste_cell(sheet: &mut RgbaImage, rect: CellRect, cell: &RgbaImage) -> Result<(), String> {
    let (x, y, w, h) = rect;
    if cell.width() as i64 != w as i64 || cell.height() as i64 != h as i64 {
        return Err(format!(
            "Saved image is {}x{} but the cell is {w}x{h}. Save it again at the original size.",
            cell.width(),
            cell.height()
        ));
    }
    let need_w = (x as i64 + w as i64).max(sheet.width() as i64);
    let need_h = (y as i64 + h as i64).max(sheet.height() as i64);
    if need_w > MAX_SHEET as i64 || need_h > MAX_SHEET as i64 {
        return Err("The cell lies too far outside the sheet".into());
    }
    if (need_w as u32, need_h as u32) != sheet.dimensions() {
        let mut bigger = RgbaImage::new(need_w as u32, need_h as u32);
        imageops::replace(&mut bigger, sheet, 0, 0);
        *sheet = bigger;
    }
    imageops::replace(sheet, cell, x as i64, y as i64);
    Ok(())
}

pub fn overlaps(a: CellRect, b: CellRect) -> bool {
    a.0 < b.0.saturating_add(b.2)
        && b.0 < a.0.saturating_add(a.2)
        && a.1 < b.1.saturating_add(b.3)
        && b.1 < a.1.saturating_add(a.3)
}

pub fn check_size(image: &RgbaImage) -> Result<(), String> {
    let usable = 1..=MAX_SHEET;
    if usable.contains(&image.width()) && usable.contains(&image.height()) {
        Ok(())
    } else {
        Err(format!("The image has to be between 1 and {MAX_SHEET} pixels on each side"))
    }
}

/// Give one cell a new image and return where it now lies on the sheet.
/// It stays in place when the size matches and no other cell shares its pixels. Otherwise it moves to free space, so the other cells keep their look.
/// `others` are the other cells of the sheet, and `occupied` is what a moved cell has to stay clear of. A new cell has no size yet.
pub fn replace_cell_image(
    png: &Path,
    xnb: &Path,
    current: CellRect,
    others: &[CellRect],
    occupied: &[CellRect],
    image: &RgbaImage,
) -> Result<CellRect, String> {
    check_size(image)?;
    let (w, h) = (image.width() as i32, image.height() as i32);
    let stays = (current.2, current.3) == (w, h) && !others.iter().any(|other| overlaps(current, *other));
    let rect = if stays {
        current
    } else {
        let placed = place_new_cell(png, xnb, occupied, w, h)?;
        (placed.x, placed.y, w, h)
    };
    let mut sheet = load_sheet_image(png, xnb)?;
    paste_cell(&mut sheet, rect, image)?;
    save_png(&sheet, png)?;
    Ok(rect)
}

/// Make a rectangle of the sheet transparent.
pub fn clear_cell(png: &Path, rect: CellRect) -> Result<(), String> {
    let mut sheet = load_sheet_image(png, Path::new(""))?;
    let blank = RgbaImage::new(rect.2.max(0) as u32, rect.3.max(0) as u32);
    imageops::replace(&mut sheet, &blank, rect.0 as i64, rect.1 as i64);
    save_png(&sheet, png)
}

/// Folder for single cell PNGs. It is outside the preset working folder so they never reach a preset.
pub fn cell_temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("sas-resalinated-cells-{}", std::process::id()))
}

type Stamp = Option<(SystemTime, u64)>;

pub fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

struct CellEdit {
    texture: String,
    index: usize,
    temp: PathBuf,
    png: PathBuf,
    xnb: PathBuf,
    seen: Stamp,
}

/// Outcome of one external save.
pub struct CellEditEvent {
    /// Set when the sheet override of this texture changed.
    pub changed: Option<String>,
    pub message: String,
}

/// Cells currently open in the external editor.
#[derive(Default)]
pub struct CellEdits(Vec<CellEdit>);

impl CellEdits {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Write the cell to its own PNG and watch it. Returns the file to open.
    pub fn export(
        &mut self,
        dir: &Path,
        texture: &str,
        index: usize,
        rect: CellRect,
        png: PathBuf,
        xnb: PathBuf,
    ) -> Result<PathBuf, String> {
        let cell = crop_cell(&load_sheet_image(&png, &xnb)?, rect)?;
        let safe: String = texture
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' })
            .collect();
        let temp = dir.join(format!("{safe}_cell{index}.png"));
        save_png(&cell, &temp)?;
        self.0.retain(|edit| edit.temp != temp);
        self.0.push(CellEdit {
            texture: texture.to_string(),
            index,
            seen: stamp(&temp),
            temp: temp.clone(),
            png,
            xnb,
        });
        Ok(temp)
    }

    /// Paste every cell PNG saved since the last poll back into its sheet override.
    /// `rect_of` gives the place a cell has now, since it may have moved after it was opened.
    pub fn poll(&mut self, rect_of: impl Fn(&str, usize) -> Option<CellRect>) -> Vec<CellEditEvent> {
        let mut events = Vec::new();
        for edit in &mut self.0 {
            let now = stamp(&edit.temp);
            if now.is_none() || now == edit.seen {
                continue;
            }
            // A save that is still being written fails to decode and is retried on the next poll.
            let Ok(cell) = image::open(&edit.temp).map(|image| image.to_rgba8()) else {
                continue;
            };
            edit.seen = now;
            let result = rect_of(&edit.texture, edit.index)
                .ok_or_else(|| "The cell no longer exists".to_string())
                .and_then(|rect| {
                    let mut sheet = load_sheet_image(&edit.png, &edit.xnb)?;
                    paste_cell(&mut sheet, rect, &cell)?;
                    save_png(&sheet, &edit.png)
                });
            events.push(match result {
                Ok(()) => CellEditEvent {
                    changed: Some(edit.texture.clone()),
                    message: format!("Updated cell {} of '{}'", edit.index, edit.texture),
                },
                Err(error) => CellEditEvent {
                    changed: None,
                    message: format!("Cell {} edit rejected: {error}", edit.index),
                },
            });
        }
        events
    }

    /// Follow a texture rename.
    pub fn rename(&mut self, old: &str, new: &str, png: PathBuf) {
        for edit in self.0.iter_mut().filter(|edit| edit.texture == old) {
            edit.texture = new.to_string();
            edit.png = png.clone();
        }
    }

    /// Stop watching a texture that was deleted or reset.
    pub fn forget(&mut self, texture: &str) {
        self.0.retain(|edit| edit.texture != texture);
    }
}

/// Undo stack for the cells of one texture. Changes made during one gesture are one step.
#[derive(Default)]
pub struct CellHistory<T> {
    texture: String,
    undo: Vec<Vec<Option<T>>>,
    open: bool,
}

impl<T: Clone + PartialEq> CellHistory<T> {
    /// Call every frame with the cells from before and after the frame's edits.
    pub fn record(&mut self, texture: &str, before: Vec<Option<T>>, after: &[Option<T>], busy: bool) {
        if before != after {
            if self.texture != texture {
                self.texture = texture.to_string();
                self.undo.clear();
                self.open = false;
            }
            if !self.open {
                self.undo.push(before);
                if self.undo.len() > UNDO_LIMIT {
                    self.undo.remove(0);
                }
                self.open = true;
            }
        }
        if !busy {
            // A canceled gesture ends where it began, so it is not a step.
            if self.open && self.undo.last().is_some_and(|before| before == after) {
                self.undo.pop();
            }
            self.open = false;
        }
    }

    pub fn undo(&mut self, texture: &str) -> Option<Vec<Option<T>>> {
        if self.texture != texture {
            return None;
        }
        self.open = false;
        self.undo.pop()
    }

    /// Drop the steps of a texture whose cells were changed outside of this history.
    pub fn forget(&mut self, texture: &str) {
        if self.texture == texture {
            self.undo.clear();
            self.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sas-sheet-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn free_spot_avoids_cells_and_visible_pixels() {
        assert_eq!(find_free_spot((100, 100), &[], None, 10, 10), Some((0, 0)));
        assert_eq!(
            find_free_spot((100, 100), &[(0, 0, 40, 40)], None, 10, 10),
            Some((41, 0))
        );
        let mut image = RgbaImage::new(100, 100);
        image.put_pixel(45, 0, Rgba([1, 1, 1, 255]));
        assert_eq!(
            find_free_spot((100, 100), &[(0, 0, 40, 40)], Some(&image), 10, 10),
            Some((47, 0))
        );
        assert_eq!(find_free_spot((100, 100), &[(0, 0, 100, 100)], None, 1, 1), None);
        assert_eq!(find_free_spot((100, 100), &[], None, 101, 1), None);
    }

    #[test]
    fn a_new_cell_image_stays_in_place_only_when_nothing_else_uses_the_pixels() {
        let dir = temp_dir("replace");
        let (png, xnb) = (dir.join("sheet.png"), dir.join("no.xnb"));
        let old = Rgba([9, 8, 7, 255]);
        let new = Rgba([1, 2, 3, 255]);
        RgbaImage::from_pixel(64, 64, old).save(&png).unwrap();
        let cell = (0, 0, 32, 32);
        let other = (32, 0, 32, 32);
        let same_size = RgbaImage::from_pixel(32, 32, new);
        assert_eq!(replace_cell_image(&png, &xnb, cell, &[other], &[cell, other], &same_size).unwrap(), cell);
        let bigger = RgbaImage::from_pixel(40, 40, new);
        let moved = replace_cell_image(&png, &xnb, cell, &[other], &[cell, other], &bigger).unwrap();
        assert_eq!(moved, (0, 65, 40, 40));
        let shared = (10, 10, 32, 32);
        let moved = replace_cell_image(&png, &xnb, cell, &[shared], &[cell, shared], &same_size).unwrap();
        assert_ne!(moved, cell);
        let sheet = load_sheet_image(&png, &xnb).unwrap();
        assert_eq!(*sheet.get_pixel(32, 0), old);
        assert_eq!(*sheet.get_pixel(39, 104), new);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_sheet_grows_downward_and_keeps_pixels() {
        let dir = temp_dir("grow");
        let png = dir.join("sheet.png");
        RgbaImage::from_pixel(64, 64, Rgba([9, 8, 7, 255]))
            .save(&png)
            .unwrap();
        let placed =
            place_new_cell(&png, &dir.join("no.xnb"), &[(0, 0, 64, 64)], 64, 64).unwrap();
        assert_eq!(
            placed,
            Placement {
                x: 0,
                y: 65,
                grown: Some((64, 129))
            }
        );
        let grown = image::open(&png).unwrap().to_rgba8();
        assert_eq!(grown.dimensions(), (64, 129));
        assert_eq!(grown.get_pixel(63, 63), &Rgba([9, 8, 7, 255]));
        assert_eq!(grown.get_pixel(0, 100)[3], 0);

        // Free room needs no new image.
        let placed =
            place_new_cell(&png, &dir.join("no.xnb"), &[(0, 0, 64, 64)], 32, 32).unwrap();
        assert_eq!(placed.grown, None);
        assert_eq!((placed.x, placed.y), (0, 65));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pasting_a_cell_replaces_only_its_rect() {
        let mut sheet = RgbaImage::from_pixel(8, 8, Rgba([1, 1, 1, 255]));
        let cell = RgbaImage::new(2, 3);
        paste_cell(&mut sheet, (2, 2, 2, 3), &cell).unwrap();
        assert_eq!(sheet.get_pixel(2, 2)[3], 0);
        assert_eq!(sheet.get_pixel(3, 4)[3], 0);
        assert_eq!(sheet.get_pixel(4, 2)[3], 255);
        assert_eq!(sheet.get_pixel(2, 5)[3], 255);
        let error = paste_cell(&mut sheet, (0, 0, 4, 4), &cell).unwrap_err();
        assert!(error.contains("2x3") && error.contains("4x4"), "{error}");
        assert_eq!(sheet.get_pixel(0, 0)[3], 255);
    }

    #[test]
    fn saved_cell_is_pasted_and_wrong_sizes_are_rejected() {
        let dir = temp_dir("edit");
        let png = dir.join("sheet.png");
        RgbaImage::from_pixel(16, 16, Rgba([1, 2, 3, 255]))
            .save(&png)
            .unwrap();
        let mut edits = CellEdits::default();
        let temp = edits
            .export(&dir, "a/b", 0, (4, 4, 8, 8), png.clone(), dir.join("no.xnb"))
            .unwrap();
        assert_eq!(temp, dir.join("a_b_cell0.png"));
        assert_eq!(image::open(&temp).unwrap().to_rgba8().dimensions(), (8, 8));
        let place = |_: &str, _: usize| Some((4, 4, 8, 8));
        assert!(edits.poll(place).is_empty());

        // The stamp is cleared so the test does not depend on filesystem time resolution.
        RgbaImage::from_pixel(8, 8, Rgba([200, 0, 0, 255]))
            .save(&temp)
            .unwrap();
        edits.0[0].seen = None;
        let events = edits.poll(place);
        assert_eq!(events[0].changed.as_deref(), Some("a/b"));
        let sheet = image::open(&png).unwrap().to_rgba8();
        assert_eq!(sheet.get_pixel(4, 4), &Rgba([200, 0, 0, 255]));
        assert_eq!(sheet.get_pixel(3, 4), &Rgba([1, 2, 3, 255]));

        RgbaImage::new(9, 8).save(&temp).unwrap();
        edits.0[0].seen = None;
        let events = edits.poll(place);
        assert!(events[0].changed.is_none());
        assert!(events[0].message.contains("rejected"));
        // A cell that is gone or has another size now takes nothing over.
        RgbaImage::new(8, 8).save(&temp).unwrap();
        for now in [None, Some((0, 0, 4, 4))] {
            edits.0[0].seen = None;
            assert!(edits.poll(|_, _| now)[0].changed.is_none());
        }
        assert_eq!(image::open(&png).unwrap().to_rgba8(), sheet);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_gesture_is_one_undo_step() {
        let mut history = CellHistory::default();
        let (a, b, c) = (vec![Some(1)], vec![Some(2)], vec![Some(3)]);
        history.record("t", a.clone(), &b, true);
        history.record("t", b.clone(), &c, true);
        history.record("t", c.clone(), &c, false);
        history.record("t", c.clone(), &a, false);
        assert_eq!(history.undo("other"), None);
        assert_eq!(history.undo("t"), Some(c));
        assert_eq!(history.undo("t"), Some(a));
        assert_eq!(history.undo("t"), None);
    }
}
