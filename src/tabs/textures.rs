use crate::app::ResalinatedApp;
use crate::tabs::sheet_widgets::{
    CellAction, ViewCell, cell_label, cell_list, edit_in_progress, geometry_fields, sheet_canvas,
    undo_pressed,
};
use eframe::egui;
use egui::{Color32, Ui};

/// Phase 3: texture / cell metadata editor.
///
/// Left:   searchable list of textures from master.zcm.
/// Center: the sprite sheet with a cell-grid overlay; click a cell to select it.
/// Right:  numeric editor for the selected cell plus pixel actions (import / open externally).
pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(game_path) = app.game_path.clone() else {
        crate::tabs::utils::not_loaded(ui, "Game folder not set. Set it to edit textures.");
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

    if undo_pressed(ui.ctx()) {
        app.texture_editor.undo_cells();
    }
    let before = app.texture_editor.selected_cells();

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
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| show_cell_editor(app, ui, &game_path));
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
            show_sheet_viewer(app, ui, &game_path);
        });

    app.texture_editor
        .record_cells(before, edit_in_progress(ui.ctx()));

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
        app.texture_editor.canvas.refit();
    }
}

fn show_sheet_viewer(app: &mut ResalinatedApp, ui: &mut Ui, game_path: &std::path::Path) {
    let te = &mut app.texture_editor;
    // The list may have changed the selection this frame, the view must be fitted to that sheet.
    te.ensure_sheet(ui.ctx(), game_path);
    let Some(tex_idx) = te.selected_texture else {
        ui.label("Select a texture from the list.");
        return;
    };

    let cells: Vec<ViewCell> = te
        .master
        .as_ref()
        .and_then(|m| m.entries.get(tex_idx))
        .map(|(_, t)| {
            t.cells
                .iter()
                .enumerate()
                .filter_map(|(index, cell)| {
                    cell.as_ref().map(|sprite| ViewCell {
                        index,
                        rect: sprite.src_rect,
                        origin: sprite.origin,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let name = te.texture_name(tex_idx);
    let handle = te.sheet_handle.clone();
    let change = sheet_canvas(
        ui,
        &mut te.canvas,
        &name,
        handle.as_ref(),
        te.sheet_size,
        &cells,
        &mut te.selected_cell,
        "No sprite sheet found for this texture (gfx/<n>.xnb missing). Cells can still be edited.",
    );
    if let Some(change) = change
        && let Some(cell) = te
            .master
            .as_mut()
            .and_then(|m| m.entries.get_mut(tex_idx))
            .and_then(|(_, t)| t.cells.get_mut(change.index)?.as_mut())
        && (cell.src_rect, cell.origin) != (change.rect, change.origin)
    {
        cell.src_rect = change.rect;
        cell.origin = change.origin;
        te.dirty = true;
    }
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
    ui.horizontal_wrapped(|ui| {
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
            .on_hover_text("Seed the override PNG from vanilla (if needed) and open it externally; changes auto-reload here.\nConfigure the editor in Settings.")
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
    show_cells(app, ui, game_path, tex_idx);
    show_status(app, ui);
}

/// The cell list and the fields of the selected cell.
fn show_cells(app: &mut ResalinatedApp, ui: &mut Ui, game_path: &std::path::Path, tex_idx: usize) {
    let te = &mut app.texture_editor;
    let rows: Vec<(usize, String)> = te
        .selected_cells()
        .map(|(_, cells)| {
            cells
                .iter()
                .enumerate()
                .filter_map(|(index, cell)| {
                    let cell = cell.as_ref()?;
                    let (_, _, w, h) = cell.src_rect;
                    Some((index, cell_label(index, &cell.name(), w, h)))
                })
                .collect()
        })
        .unwrap_or_default();
    let (action, picked) = cell_list(ui, &rows, &mut te.selected_cell);
    if picked {
        te.canvas.reveal_selected();
    }
    match (action, te.selected_cell) {
        (Some(CellAction::Add), _) => match te.add_placed_cell(game_path, tex_idx) {
            Ok(_) => te.canvas.reveal_selected(),
            Err(error) => te.status = Some(error),
        },
        (Some(CellAction::Remove), Some(cell)) => {
            if let Some(slot) = te
                .master
                .as_mut()
                .and_then(|m| m.entries.get_mut(tex_idx))
                .and_then(|(_, t)| t.cells.get_mut(cell))
            {
                *slot = None;
                te.dirty = true;
                te.selected_cell = None;
            }
        }
        (Some(CellAction::EditPixels), Some(cell)) => {
            let editor = app.config.external_image_editor.clone();
            te.status = Some(match te.edit_cell(game_path, tex_idx, cell, &editor) {
                Ok(path) => format!("Opened {}", path.display()),
                Err(error) => error,
            });
        }
        _ => {}
    }

    let Some(cell_idx) = te.selected_cell else {
        ui.label("Click a cell in the sheet or list to edit it.");
        return;
    };
    let Some(cell) = te
        .master
        .as_mut()
        .and_then(|m| m.entries.get_mut(tex_idx))
        .and_then(|(_, t)| t.cells.get_mut(cell_idx)?.as_mut())
    else {
        return;
    };
    ui.separator();
    ui.label(format!("Cell {cell_idx}"));
    let before = (cell.src_rect, cell.origin);
    egui::Grid::new("cell_fields")
        .num_columns(2)
        .show(ui, |ui| {
            let (x, y, w, h) = &mut cell.src_rect;
            let (ox, oy) = &mut cell.origin;
            geometry_fields(ui, [x, y, w, h], [ox, oy]);
        });
    if before != (cell.src_rect, cell.origin) {
        te.dirty = true;
    }
}

fn show_status(app: &ResalinatedApp, ui: &mut Ui) {
    if let Some(s) = &app.texture_editor.status {
        ui.add_space(2.0);
        ui.colored_label(Color32::LIGHT_BLUE, s);
    }
}

pub mod sas1 {
    use crate::sas1_resalinated::Sas1State;
    use crate::tabs::sheet_widgets::{
        CellAction, ViewCell, cell_label, cell_list, edit_in_progress, geometry_fields,
        sheet_canvas, undo_pressed,
    };
    use eframe::egui;
    use egui::Ui;
    use sas_parser::sas1::texture_sheet::SpriteCell;

    impl Sas1State {
        pub fn show_textures(&mut self, ui: &mut Ui, ctx: &egui::Context, external_editor: &str) {
            if self.sheets.is_none() {
                crate::tabs::utils::not_loaded(ui, "Load the game folder first.");
                return;
            }
            self.poll_texture_override();
            if undo_pressed(ui.ctx()) {
                self.undo_cells();
            }
            let before = self.selected_cells();

            egui::Panel::right("sas1_res_cell_editor")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(320.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.show_cell_editor(ui, external_editor));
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
                        self.sheet_canvas.refit();
                    }
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    self.show_sheet_view(ui, ctx);
                });
            self.record_cells(before, edit_in_progress(ui.ctx()));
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
            let change = sheet_canvas(
                ui,
                &mut self.sheet_canvas,
                &name,
                handle.as_ref(),
                (width, height),
                &cells,
                &mut self.cell_selected,
                "Texture image missing. Import a PNG override or check the game folder.",
            );
            if let Some(change) = change
                && let Some(cell) = self
                    .sheets
                    .as_mut()
                    .and_then(|catalog| catalog.sheets.get_mut(index))
                    .and_then(|sheet| sheet.cells.get_mut(change.index)?.as_mut())
            {
                let old = (
                    (cell.x, cell.y, cell.width, cell.height),
                    (cell.origin_x, cell.origin_y),
                );
                if old != (change.rect, change.origin) {
                    (cell.x, cell.y, cell.width, cell.height) = change.rect;
                    (cell.origin_x, cell.origin_y) = change.origin;
                    self.sheets_dirty = true;
                }
            }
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
            ui.horizontal_wrapped(|ui| {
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
                    .on_hover_text("Seed the override PNG from vanilla (if needed) and open it externally; changes auto-reload here.\nConfigure the editor in Settings.")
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
            self.show_cells(ui, index, external_editor);
        }

        /// The cell list and the fields of the selected cell.
        fn show_cells(&mut self, ui: &mut Ui, index: usize, external_editor: &str) {
            let rows: Vec<(usize, String)> = self
                .selected_cells()
                .map(|(_, cells)| {
                    cells
                        .iter()
                        .enumerate()
                        .filter_map(|(index, cell)| {
                            let cell = cell.as_ref()?;
                            Some((
                                index,
                                cell_label(index, &cell.name, cell.width, cell.height),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let (action, picked) = cell_list(ui, &rows, &mut self.cell_selected);
            if picked {
                self.sheet_canvas.reveal_selected();
            }
            match (action, self.cell_selected) {
                (Some(CellAction::Add), _) => match self.add_placed_cell(index) {
                    Ok(_) => self.sheet_canvas.reveal_selected(),
                    Err(error) => self.status = error,
                },
                (Some(CellAction::Remove), Some(cell)) => {
                    if let Some(slot) = self
                        .sheets
                        .as_mut()
                        .and_then(|catalog| catalog.sheets.get_mut(index))
                        .and_then(|sheet| sheet.cells.get_mut(cell))
                    {
                        *slot = None;
                        self.sheets_dirty = true;
                        self.cell_selected = None;
                    }
                }
                (Some(CellAction::EditPixels), Some(cell)) => {
                    self.status = match self.edit_cell(index, cell, external_editor) {
                        Ok(path) => format!("Opened {}", path.display()),
                        Err(error) => error,
                    };
                }
                _ => {}
            }

            let Some(cell_idx) = self.cell_selected else {
                ui.label("Click a cell in the sheet or list to edit it.");
                return;
            };
            let Some(cell) = self
                .sheets
                .as_mut()
                .and_then(|catalog| catalog.sheets.get_mut(index))
                .and_then(|sheet| sheet.cells.get_mut(cell_idx)?.as_mut())
            else {
                return;
            };
            ui.separator();
            ui.label(format!("Cell {cell_idx}"));
            if sprite_cell_fields(ui, cell) {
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
            if !png.exists()
                && let Err(error) = crate::sheet_edit::save_blank_sheet(&png)
            {
                self.status = error;
                return None;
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
            self.cell_edits.forget(&removed.name);
            if let Ok(dir) = Self::add_override_dir(&root) {
                let _ = std::fs::remove_file(dir.join(format!("{}.png", removed.name)));
            }
            self.sheet_textures.remove(&removed.name);
            self.sheets_dirty = true;
            self.status = format!("Deleted texture '{}'", removed.name);
        }
    }

    /// Returns true if any value changed.
    fn sprite_cell_fields(ui: &mut Ui, cell: &mut SpriteCell) -> bool {
        let before = cell.clone();
        ui.horizontal(|ui| {
            ui.label("Name:");
            ui.text_edit_singleline(&mut cell.name);
        });
        egui::Grid::new("sas1_sprite_cell_fields")
            .num_columns(2)
            .show(ui, |ui| {
                geometry_fields(
                    ui,
                    [&mut cell.x, &mut cell.y, &mut cell.width, &mut cell.height],
                    [&mut cell.origin_x, &mut cell.origin_y],
                );
                ui.label("char ref");
                ui.add(egui::DragValue::new(&mut cell.char_ref));
                ui.end_row();
                ui.label("flags");
                ui.add(egui::DragValue::new(&mut cell.flags));
                ui.end_row();
            });
        *cell != before
    }
}
