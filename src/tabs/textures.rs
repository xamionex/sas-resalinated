use crate::app::ResalinatedApp;
use eframe::egui;
use egui::{Color32, Ui};
use sas_parser::xtexture::XSpriteRaw;

/// Phase 3: texture / cell metadata editor.
///
/// Left:   searchable list of textures from master.zcm.
/// Center: the sprite sheet with a cell-grid overlay; click a cell to select it.
/// Right:  numeric editor for the selected cell plus pixel actions (import / open externally).
pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(game_path) = app.game_path.clone() else {
        ui.label("Game folder not set. Set it in Settings to edit textures.");
        return;
    };

    app.texture_editor.ensure_loaded(&game_path);
    if app.texture_editor.master.is_none() {
        if let Some(s) = &app.texture_editor.status {
            ui.colored_label(Color32::RED, s);
        } else {
            ui.label("master.zcm not loaded.");
        }
        return;
    }

    // Keep the preview in sync with the selection and with external edits.
    app.texture_editor.ensure_sheet(ui.ctx(), &game_path);
    app.texture_editor.poll_external_edit(ui.ctx(), &game_path);

    let full_width = ui.available_width();

    // Right panel: cell editor + actions.
    egui::Panel::right("texture_cell_editor")
        .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .resizable(true)
        .default_size((full_width * 0.32).max(280.0))
        .min_size(260.0)
        .show(ui, |ui| {
            show_cell_editor(app, ui, &game_path);
        });

    // Left panel: texture list.
    egui::Panel::left("texture_list")
        .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .resizable(true)
        .default_size(220.0)
        .min_size(160.0)
        .show(ui, |ui| {
            show_texture_list(app, ui, &game_path);
        });

    // Center: sheet + overlay.
    egui::CentralPanel::default()
        .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .show(ui, |ui| {
            show_sheet_viewer(app, ui);
        });

    // Keep polling for external edits while this tab is open.
    if app.texture_editor.selected_texture.is_some() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
}

fn show_texture_list(app: &mut ResalinatedApp, ui: &mut Ui, game_path: &std::path::Path) {
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.text_edit_singleline(&mut app.texture_editor.search);
    });
    ui.horizontal(|ui| {
        if ui.button("New Texture").clicked() {
            app.texture_editor.create_blank_texture();
            app.texture_editor.search.clear();
        }
        let has_sel = app.texture_editor.selected_texture.is_some();
        if ui
            .add_enabled(has_sel, egui::Button::new("Clone Selected"))
            .on_hover_text("Duplicate the selected texture (cells + sheet) under a new name")
            .clicked()
        {
            if let Some(idx) = app.texture_editor.selected_texture {
                app.texture_editor.clone_texture(game_path, idx);
                app.texture_editor.search.clear();
            }
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Delete"))
            .on_hover_text("Remove the selected texture's cells and PNG override (save to apply)")
            .clicked()
        {
            if let Some(idx) = app.texture_editor.selected_texture {
                app.texture_editor.delete_texture(game_path, idx);
            }
        }
    });
    ui.separator();

    let indices = app.texture_editor.filtered_indices();
    let selected = app.texture_editor.selected_texture;
    let rows: Vec<(usize, String)> = indices
        .iter()
        .map(|&idx| {
            let name = app.texture_editor.texture_name(idx);
            let cells = app
                .texture_editor
                .master
                .as_ref()
                .and_then(|m| m.entries.get(idx))
                .map(|(_, t)| t.cells.iter().filter(|c| c.is_some()).count())
                .unwrap_or(0);
            (idx, format!("{}  ({} cells)", name, cells))
        })
        .collect();
    if let Some(idx) = crate::tabs::sheet_widgets::name_list(ui, &rows, selected) {
        app.texture_editor.selected_texture = Some(idx);
        app.texture_editor.selected_cell = None;
    }
}

fn show_sheet_viewer(app: &mut ResalinatedApp, ui: &mut Ui) {
    let te = &mut app.texture_editor;
    let Some(tex_idx) = te.selected_texture else {
        ui.label("Select a texture from the list.");
        return;
    };

    let cells: Vec<crate::tabs::sheet_widgets::ViewCell> = te
        .master
        .as_ref()
        .and_then(|m| m.entries.get(tex_idx))
        .map(|(_, t)| {
            t.cells
                .iter()
                .enumerate()
                .filter_map(|(index, cell)| {
                    cell.as_ref()
                        .map(|sprite| crate::tabs::sheet_widgets::ViewCell {
                            index,
                            rect: sprite.src_rect,
                            origin: sprite.origin,
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    let handle = te.sheet_handle.clone();
    crate::tabs::sheet_widgets::sheet_viewer(
        ui,
        handle.as_ref(),
        te.sheet_size,
        &cells,
        &mut te.zoom,
        &mut te.selected_cell,
        "No sprite sheet found for this texture (gfx/<n>.xnb missing). Cell rects can still be edited.",
    );
}

fn show_cell_editor(app: &mut ResalinatedApp, ui: &mut Ui, game_path: &std::path::Path) {
    let Some(tex_idx) = app.texture_editor.selected_texture else {
        ui.label("No texture selected.");
        return;
    };
    let name = app.texture_editor.texture_name(tex_idx);

    ui.heading("Texture");

    // Rename. Keep the buffer synced to the selection.
    if app.texture_editor.rename_for != Some(tex_idx) {
        app.texture_editor.rename_buffer = name.clone();
        app.texture_editor.rename_for = Some(tex_idx);
    }
    ui.horizontal(|ui| {
        ui.label("Name:");
        ui.text_edit_singleline(&mut app.texture_editor.rename_buffer);
        if ui.button("Rename").clicked() {
            let new_name = app.texture_editor.rename_buffer.clone();
            match app
                .texture_editor
                .rename_texture(game_path, tex_idx, &new_name)
            {
                Ok(()) => {
                    app.texture_editor
                        .reload_sheet(ui.ctx(), game_path, tex_idx);
                    app.texture_editor.status = Some(format!("Renamed to '{}'", new_name));
                }
                Err(e) => app.texture_editor.status = Some(e),
            }
        }
    });
    if let Some(orig) = app.texture_editor.revert_name_target(tex_idx) {
        if ui
            .button(format!("Revert name to vanilla ('{}')", orig))
            .clicked()
        {
            match app.texture_editor.revert_name(game_path, tex_idx) {
                Ok(()) => {
                    app.texture_editor
                        .reload_sheet(ui.ctx(), game_path, tex_idx);
                    app.texture_editor.status = Some(format!("Reverted name to '{}'", orig));
                }
                Err(e) => app.texture_editor.status = Some(e),
            }
        }
    }
    ui.add_space(4.0);

    // Pixel actions.
    ui.label("Pixels (PNG override):");
    ui.horizontal(|ui| {
        if ui
            .button("Import / Replace")
            .on_hover_text("Pick an image; it is copied to the config override as textures/<name>.png")
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "gif", "tga"])
                .pick_file()
            {
                match app.texture_editor.import_png(game_path, tex_idx, &path) {
                    Ok(()) => {
                        app.texture_editor.reload_sheet(ui.ctx(), game_path, tex_idx);
                        app.texture_editor.status = Some(format!("Imported override for '{}'", name));
                    }
                    Err(e) => app.texture_editor.status = Some(e),
                }
            }
        }
        if ui
            .button("Open in editor")
            .on_hover_text("Seed the override PNG from vanilla (if needed) and open it externally; changes auto-reload here. Configure the editor in Settings.")
            .clicked()
        {
            let editor = app.config.external_image_editor.clone();
            match app.texture_editor.open_external(game_path, tex_idx, &editor) {
                Ok(p) => app.texture_editor.status = Some(format!("Opened {}", p.display())),
                Err(e) => app.texture_editor.status = Some(e),
            }
        }
        if ui
            .button("Export")
            .on_hover_text("Export the current texture image to a PNG file")
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .set_file_name(format!("{}.png", name))
                .save_file()
            {
                let xnb = game_path
                    .join("Content")
                    .join("gfx")
                    .join(format!("{}.xnb", name));
                match sas_parser::xnb_loader::load_asset_from_xnb(&xnb.display().to_string()) {
                    Ok(asset) => {
                        match sas_parser::xnb_loader::export_asset_to_file(asset, &path) {
                            Ok(()) => {
                                app.texture_editor.status =
                                    Some(format!("Exported {}", path.display()));
                            }
                            Err(error) => app.texture_editor.status = Some(error),
                        }
                    }
                    Err(error) => app.texture_editor.status = Some(error),
                }
            }
        }
        if ui.button("Reload").clicked() {
            app.texture_editor.reload_sheet(ui.ctx(), game_path, tex_idx);
        }
    });

    // Reset is only meaningful for textures that exist in vanilla (not cloned/created ones).
    if app.texture_editor.is_vanilla_texture(tex_idx) {
        if ui
            .button("Reset to Vanilla")
            .on_hover_text(
                "Restore vanilla cell metadata and delete the PNG override for this texture",
            )
            .clicked()
        {
            match app
                .texture_editor
                .reset_texture_to_vanilla(game_path, tex_idx)
            {
                Ok(()) => {
                    app.texture_editor
                        .reload_sheet(ui.ctx(), game_path, tex_idx);
                    app.texture_editor.status = Some(format!("Reset '{}' to vanilla", name));
                }
                Err(e) => app.texture_editor.status = Some(e),
            }
        }
    }

    ui.separator();

    // Cell list actions.
    ui.heading("Cells");
    if ui
        .button("Add Cell")
        .on_hover_text("Reuse the first empty slot, or append a new blank cell at the end")
        .clicked()
        && let Some(new_index) = app.texture_editor.add_cell(tex_idx)
    {
        app.texture_editor.status = Some(format!("Added cell {} to '{}'", new_index, name));
    }
    ui.separator();

    // Cell editor.
    ui.heading("Cell");
    let Some(cell_idx) = app.texture_editor.selected_cell else {
        ui.label("Click a cell in the sheet to edit it.");
        show_status(app, ui);
        return;
    };

    ui.label(format!("Index: {}", cell_idx));

    let mut dirty = false;
    let mut remove = false;
    let mut add = false;

    if let Some(master) = app.texture_editor.master.as_mut() {
        if let Some((_, tex)) = master.entries.get_mut(tex_idx) {
            match tex.cells.get_mut(cell_idx) {
                Some(Some(cell)) => {
                    dirty |= cell_fields(ui, cell);
                    ui.add_space(4.0);
                    if ui.button("Remove sprite (set cell empty)").clicked() {
                        remove = true;
                    }
                }
                Some(None) => {
                    ui.label("This cell is empty.");
                    if ui.button("Add sprite here").clicked() {
                        add = true;
                    }
                }
                None => {
                    ui.colored_label(Color32::RED, "Cell index out of range.");
                }
            }
            if remove {
                tex.cells[cell_idx] = None;
                dirty = true;
            } else if add {
                tex.cells[cell_idx] = Some(XSpriteRaw::default());
                dirty = true;
            }
        }
    }

    if dirty {
        app.texture_editor.dirty = true;
    }

    show_status(app, ui);
}

/// Numeric editors for one sprite cell. Returns true if any value changed.
fn cell_fields(ui: &mut Ui, cell: &mut XSpriteRaw) -> bool {
    let mut changed = false;
    egui::Grid::new("cell_fields")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("src x");
            changed |= ui.add(egui::DragValue::new(&mut cell.src_rect.0)).changed();
            ui.end_row();
            ui.label("src y");
            changed |= ui.add(egui::DragValue::new(&mut cell.src_rect.1)).changed();
            ui.end_row();
            ui.label("width");
            changed |= ui.add(egui::DragValue::new(&mut cell.src_rect.2)).changed();
            ui.end_row();
            ui.label("height");
            changed |= ui.add(egui::DragValue::new(&mut cell.src_rect.3)).changed();
            ui.end_row();
            ui.label("origin x");
            changed |= ui
                .add(egui::DragValue::new(&mut cell.origin.0).speed(0.5))
                .changed();
            ui.end_row();
            ui.label("origin y");
            changed |= ui
                .add(egui::DragValue::new(&mut cell.origin.1).speed(0.5))
                .changed();
            ui.end_row();
        });
    changed
}

fn show_status(app: &ResalinatedApp, ui: &mut Ui) {
    if let Some(s) = &app.texture_editor.status {
        ui.add_space(2.0);
        ui.colored_label(Color32::LIGHT_BLUE, s);
    }
}

pub mod sas1 {
    use crate::sas1_resalinated::Sas1State;
    use crate::tabs::sheet_widgets::{ViewCell, sheet_viewer};
    use eframe::egui;
    use egui::Ui;
    use sas_parser::sas1::texture_sheet::SpriteCell;

    impl Sas1State {
        pub fn show_textures(&mut self, ui: &mut Ui, ctx: &egui::Context, external_editor: &str) {
            if self.sheets.is_none() {
                ui.label("Load the game folder first.");
                return;
            }
            self.poll_texture_override();

            egui::Panel::right("sas1_res_cell_editor")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(320.0)
                .show(ui, |ui| {
                    self.show_cell_editor(ui, external_editor);
                });
            egui::Panel::left("sas1_res_sheet_list")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(250.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Search:");
                        ui.text_edit_singleline(&mut self.sheet_search);
                    });
                    ui.horizontal(|ui| {
                        if ui.button("New Texture").clicked()
                            && let Some(index) = self.new_sheet()
                        {
                            self.sheet_selected = Some(index);
                            self.cell_selected = None;
                        }
                        let has_selection = self.sheet_selected.is_some();
                        if ui
                            .add_enabled(has_selection, egui::Button::new("Clone Selected"))
                            .clicked()
                            && let Some(index) = self.sheet_selected
                            && let Some(new_index) = self.clone_sheet(index)
                        {
                            self.sheet_selected = Some(new_index);
                            self.cell_selected = None;
                        }
                        if ui
                            .add_enabled(has_selection, egui::Button::new("Delete"))
                            .clicked()
                            && let Some(index) = self.sheet_selected
                        {
                            self.delete_sheet(index);
                            self.sheet_selected = None;
                            self.cell_selected = None;
                        }
                    });
                    ui.separator();
                    let needle = self.sheet_search.trim().to_lowercase();
                    let rows: Vec<(usize, String)> = self
                        .sheets
                        .as_ref()
                        .map(|catalog| {
                            catalog
                                .sheets
                                .iter()
                                .enumerate()
                                .filter(|(_, sheet)| {
                                    needle.is_empty() || sheet.name.to_lowercase().contains(&needle)
                                })
                                .map(|(index, sheet)| {
                                    let cells =
                                        sheet.cells.iter().filter(|cell| cell.is_some()).count();
                                    (index, format!("{}  ({} cells)", sheet.name, cells))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(index) =
                        crate::tabs::sheet_widgets::name_list(ui, &rows, self.sheet_selected)
                    {
                        self.sheet_selected = Some(index);
                        self.cell_selected = None;
                    }
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    self.show_sheet_view(ui, ctx);
                });
        }
        fn show_sheet_view(&mut self, ui: &mut Ui, ctx: &egui::Context) {
            let Some(index) = self.sheet_selected else {
                ui.label("No texture selected.");
                return;
            };
            let Some(sheet) = self
                .sheets
                .as_ref()
                .and_then(|catalog| catalog.sheets.get(index))
            else {
                ui.label("Texture no longer exists.");
                return;
            };
            let name = sheet.name.clone();
            let cells: Vec<ViewCell> = sheet
                .cells
                .iter()
                .enumerate()
                .filter_map(|(index, cell)| {
                    let cell = cell.as_ref()?;
                    Some(ViewCell {
                        index,
                        rect: (cell.x, cell.y, cell.width, cell.height),
                        origin: (cell.origin_x, cell.origin_y),
                    })
                })
                .collect();
            let handle = self.sheet_texture(ctx, &name);
            let (width, height) = handle
                .as_ref()
                .map(|handle| {
                    let size = handle.size_vec2();
                    (size.x as u32, size.y as u32)
                })
                .unwrap_or((0, 0));
            sheet_viewer(
                ui,
                handle.as_ref(),
                (width, height),
                &cells,
                &mut self.sheet_zoom,
                &mut self.cell_selected,
                "Texture image missing. Import a PNG override or check the game folder.",
            );
        }

        fn show_cell_editor(&mut self, ui: &mut Ui, external_editor: &str) {
            let Some(index) = self.sheet_selected else {
                ui.label("No texture selected.");
                return;
            };
            let Some(name) = self
                .sheets
                .as_ref()
                .and_then(|catalog| catalog.sheets.get(index))
                .map(|sheet| sheet.name.clone())
            else {
                ui.label("Texture no longer exists.");
                return;
            };
            ui.heading("Texture");

            // Rename. Keep the buffer synced to the selection.
            if self.sheet_rename_for != Some(index) {
                self.sheet_rename_buffer = name.clone();
                self.sheet_rename_for = Some(index);
            }
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut self.sheet_rename_buffer);
                if ui.button("Rename").clicked() {
                    let new_name = self.sheet_rename_buffer.clone();
                    match self.rename_sheet(index, &new_name) {
                        Ok(()) => {
                            self.status = format!("Renamed to '{new_name}'");
                        }
                        Err(error) => self.status = error,
                    }
                }
            });
            ui.add_space(4.0);

            // Pixel actions.
            ui.label("Pixels (PNG override):");
            ui.horizontal(|ui| {
                if ui
                    .button("Import / Replace")
                    .on_hover_text("Pick an image; it is copied to the config override as textures/<name>.png")
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "gif", "tga"])
                        .pick_file()
                    {
                        match self.import_texture_override(&name, &path) {
                            Ok(()) => self.status = format!("Imported override for '{name}'"),
                            Err(error) => self.status = error,
                        }
                    }
                }
                if ui
                    .button("Open in editor")
                    .on_hover_text("Seed the override PNG from vanilla (if needed) and open it externally; changes auto-reload here. Configure the editor in Settings.")
                    .clicked()
                {
                    match self.open_texture_override_external(&name, external_editor) {
                        Ok(path) => self.status = format!("Opened {}", path.display()),
                        Err(error) => self.status = error,
                    }
                }
                if ui
                    .button("Export")
                    .on_hover_text("Export the current texture image to a PNG file")
                    .clicked()
                {
                    self.export_sheet(&name);
                }
                if ui.button("Reload").clicked() {
                    self.sheet_textures.remove(&name);
                }
            });

            // Reset is only meaningful for vanilla textures.
            if self
                .vanilla_sheets
                .as_ref()
                .is_some_and(|catalog| catalog.by_name.contains_key(&name))
            {
                if ui
                    .button("Reset to Vanilla")
                    .on_hover_text("Restore vanilla cell metadata and delete the PNG override for this texture")
                    .clicked()
                {
                    match self.reset_texture_to_vanilla(index) {
                        Ok(()) => self.status = format!("Reset '{name}' to vanilla"),
                        Err(error) => self.status = error,
                    }
                }
            }

            ui.separator();

            // Cell list actions.
            ui.heading("Cells");
            if ui
                .button("Add Cell")
                .on_hover_text("Reuse the first empty slot, or append a new blank cell at the end")
                .clicked()
                && let Some(new_index) = self.add_sheet_cell(index)
            {
                self.cell_selected = Some(new_index);
                self.status = format!("Added cell {new_index} to '{name}'");
            }
            ui.separator();

            // Cell editor.
            ui.heading("Cell");
            let Some(cell_idx) = self.cell_selected else {
                ui.label("Click a cell in the sheet to edit it.");
                return;
            };
            ui.label(format!("Index: {cell_idx}"));

            let mut dirty = false;
            if let Some(catalog) = self.sheets.as_mut()
                && let Some(sheet) = catalog.sheets.get_mut(index)
            {
                match sheet.cells.get_mut(cell_idx) {
                    Some(Some(cell)) => {
                        dirty |= sprite_cell_fields(ui, cell);
                        ui.add_space(4.0);
                        if ui.button("Remove sprite (set cell empty)").clicked() {
                            sheet.cells[cell_idx] = None;
                            dirty = true;
                        }
                    }
                    Some(None) => {
                        ui.label("This cell is empty.");
                        if ui.button("Add sprite here").clicked() {
                            sheet.cells[cell_idx] = Some(SpriteCell::default());
                            dirty = true;
                        }
                    }
                    None => {
                        ui.colored_label(egui::Color32::RED, "Cell index out of range.");
                    }
                }
            }

            if dirty {
                self.sheets_dirty = true;
            }
        }

        fn export_sheet(&mut self, name: &str) {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .set_file_name(format!("{name}.png"))
                .save_file()
            else {
                return;
            };
            let result = (|| {
                let root = self.root.clone().ok_or("No game folder loaded")?;
                let override_png = crate::sas1_resalinated::texture_override_path(name);
                let image = if override_png.exists() {
                    image::open(&override_png)
                        .map(|loaded| loaded.to_rgba8())
                        .map_err(|e| format!("Failed to read override: {e}"))?
                } else {
                    let xnb = root.join("Content").join("gfx").join(format!("{name}.xnb"));
                    sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())?
                };
                image
                    .save(&path)
                    .map_err(|e| format!("Failed to export: {e}"))?;
                Ok(())
            })();
            match result {
                Ok(()) => self.status = format!("Exported {}", path.display()),
                Err(error) => self.status = error,
            }
        }

        fn unique_sheet_name(&self, base: &str) -> String {
            let exists = |name: &str| {
                self.sheets
                    .as_ref()
                    .is_some_and(|catalog| catalog.sheets.iter().any(|sheet| sheet.name == name))
            };
            if !exists(base) {
                return base.to_string();
            }
            let mut index = 1;
            loop {
                let candidate = format!("{base}_{index}");
                if !exists(&candidate) {
                    return candidate;
                }
                index += 1;
            }
        }

        fn new_sheet(&mut self) -> Option<usize> {
            let root = self.root.clone()?;
            let name = self.unique_sheet_name("new_texture");
            let sheet = sas_parser::sas1::texture_sheet::TextureSheet {
                name: name.clone(),
                kind: 1,
                cells: vec![None; 16],
            };
            let dir = Self::add_override_dir(&root).ok()?;
            let png = dir.join(format!("{name}.png"));
            if !png.exists() {
                let _ = image::RgbaImage::new(128, 128).save(&png);
            }
            let catalog = self.sheets.as_mut()?;
            catalog.sheets.push(sheet);
            let index = catalog.sheets.len() - 1;
            catalog.by_name.insert(name.clone(), index);
            self.sheet_textures.remove(&name);
            self.sheets_dirty = true;
            self.status = format!("Created texture '{name}'");
            Some(index)
        }

        fn clone_sheet(&mut self, index: usize) -> Option<usize> {
            let root = self.root.clone()?;
            let source = self.sheets.as_ref()?.sheets.get(index)?.clone();
            let name = self.unique_sheet_name(&format!("{}_copy", source.name));
            let dir = Self::add_override_dir(&root).ok()?;
            let source_png = dir.join(format!("{}.png", source.name));
            let target_png = dir.join(format!("{name}.png"));
            if source_png.exists() {
                let _ = std::fs::copy(&source_png, &target_png);
            } else {
                let xnb = root
                    .join("Content")
                    .join("gfx")
                    .join(format!("{}.xnb", source.name));
                if let Ok(image) =
                    sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())
                {
                    let _ = image.save(&target_png);
                }
            }
            let mut clone = source;
            clone.name = name.clone();
            let catalog = self.sheets.as_mut()?;
            catalog.sheets.push(clone);
            let new_index = catalog.sheets.len() - 1;
            catalog.by_name.insert(name.clone(), new_index);
            self.sheet_textures.remove(&name);
            self.sheets_dirty = true;
            self.status = format!("Cloned texture '{name}'");
            Some(new_index)
        }

        fn delete_sheet(&mut self, index: usize) {
            let Some(root) = self.root.clone() else {
                return;
            };
            let Some(catalog) = self.sheets.as_mut() else {
                return;
            };
            if index >= catalog.sheets.len() {
                return;
            }
            let removed = catalog.sheets.remove(index);
            catalog.by_name.clear();
            for (position, sheet) in catalog.sheets.iter().enumerate() {
                catalog.by_name.insert(sheet.name.clone(), position);
            }
            if let Ok(dir) = Self::add_override_dir(&root) {
                let _ = std::fs::remove_file(dir.join(format!("{}.png", removed.name)));
            }
            self.sheet_textures.remove(&removed.name);
            self.sheets_dirty = true;
            self.status = format!("Deleted texture '{}'", removed.name);
        }
    }

    fn sprite_cell_fields(ui: &mut Ui, cell: &mut SpriteCell) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Name:");
            changed |= ui.text_edit_singleline(&mut cell.name).changed();
        });
        egui::Grid::new("sas1_sprite_cell_fields")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("x");
                changed |= ui.add(egui::DragValue::new(&mut cell.x)).changed();
                ui.end_row();
                ui.label("y");
                changed |= ui.add(egui::DragValue::new(&mut cell.y)).changed();
                ui.end_row();
                ui.label("width");
                changed |= ui.add(egui::DragValue::new(&mut cell.width)).changed();
                ui.end_row();
                ui.label("height");
                changed |= ui.add(egui::DragValue::new(&mut cell.height)).changed();
                ui.end_row();
                ui.label("origin x");
                changed |= ui
                    .add(egui::DragValue::new(&mut cell.origin_x).speed(0.5))
                    .changed();
                ui.end_row();
                ui.label("origin y");
                changed |= ui
                    .add(egui::DragValue::new(&mut cell.origin_y).speed(0.5))
                    .changed();
                ui.end_row();
                ui.label("char ref");
                changed |= ui.add(egui::DragValue::new(&mut cell.char_ref)).changed();
                ui.end_row();
                ui.label("flags");
                changed |= ui.add(egui::DragValue::new(&mut cell.flags)).changed();
                ui.end_row();
            });
        changed
    }
}
