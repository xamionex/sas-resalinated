use crate::app::ResalinatedApp;
use eframe::egui;
use egui::Ui;
use std::time::Instant;

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let full_width = ui.available_width();
    let min_size = 200.0;
    let left_width = if app.config.manager_left_panel_width > 0.0 {
        app.config.manager_left_panel_width.max(min_size)
    } else {
        full_width * 0.4
    };

    // Left panel: available presets
    let left_panel = egui::Panel::left("available_presets")
        .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .resizable(true)
        .default_size(left_width)
        .min_size(min_size)
        .max_size(full_width * 0.6)
        .show(ui, |ui| {
            ui.heading("Available Presets");
            let available: Vec<(String, String)> = app
                .preset_manager
                .installed_presets()
                .iter()
                .filter(|p| {
                    !app.preset_manager
                        .enabled_presets()
                        .contains(&p.folder_name)
                })
                .map(|p| (p.folder_name.clone(), p.display_name()))
                .collect();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, (_, display)) in available.iter().enumerate() {
                    if ui
                        .selectable_label(app.manager_selected_available == Some(i), display)
                        .clicked()
                    {
                        app.manager_selected_available = Some(i);
                    }
                }
            });

            if !available.is_empty() {
                ui.horizontal(|ui| {
                    if ui.button("Enable").clicked() {
                        if let Some(idx) = app.manager_selected_available {
                            let name = available[idx].0.clone();
                            app.preset_manager.enable_preset(&name);
                            app.manager_selected_available = None;
                            app.manager_selected_enabled = None;
                        }
                    }
                    if ui.button("Edit").clicked() {
                        if let Some(idx) = app.manager_selected_available {
                            let name = available[idx].0.clone();
                            app.load_preset(&name);
                        }
                    }
                    if ui.button("Delete").clicked() {
                        if let Some(idx) = app.manager_selected_available {
                            let name = available[idx].0.clone();
                            if let Err(e) = app.preset_manager.delete_preset(&name) {
                                app.error_message = Some(e);
                            } else {
                                app.error_message = None;
                                app.manager_selected_available = None;
                            }
                        }
                    }
                    if app.manager_selected_available.is_some() {
                        if ui.button("Export").clicked() {
                            let name = available[app.manager_selected_available.unwrap()].0.clone();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name(&format!("{}.zip", name))
                                .save_file()
                            {
                                if let Err(e) = app.preset_manager.export_preset(&name, &path) {
                                    app.error_message = Some(e);
                                } else {
                                    app.error_message = None;
                                }
                            }
                        }
                    }
                });
            }

            let sas1 = app.active_game == Some(sas_parser::Game::Sas1);
            let preset = ui.button("Import Preset").on_hover_text(if sas1 {
                "Import a preset zip, or the zip of a Desalinated or Resalted style mod"
            } else {
                "Import a preset zip"
            });
            let mut chosen = None;
            if preset.clicked() {
                chosen = rfd::FileDialog::new()
                    .add_filter("Zip archive", &["zip"])
                    .pick_file();
            }
            if sas1
                && ui
                    .button("Import Mod Folder")
                    .on_hover_text(
                        "Make a preset from an unpacked mod: Desalinated mods, weapon packs for Desalinated, mods with the game's data files, or .xnb textures.",
                    )
                    .clicked()
            {
                chosen = rfd::FileDialog::new().pick_folder();
            }
            if let Some(path) = chosen {
                let result = if sas1 {
                    crate::import_startup_path(app, &path).map(|_| ())
                } else {
                    app.preset_manager.import_preset(&path)
                };
                app.error_message = result.err();
                if app.error_message.is_none() {
                    app.manager_selected_available = None;
                    app.manager_selected_enabled = None;
                }
            }
        });

    // Save left panel width
    let actual_left = left_panel.response.rect.width();
    if (actual_left - app.config.manager_left_panel_width).abs() > 0.1 {
        app.config.manager_left_panel_width = actual_left;
        app.config_save_timer = 0.25;
    }

    // Right panel: enabled presets
    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ui.style())
                .inner_margin(egui::Margin::same(2)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("manager_right_panel_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.heading("Enabled Presets (ordered)");
                    ui.horizontal(|ui| {
                        if ui.button("Apply Now").clicked() {
                            app.apply_enabled_presets();
                            app.apply_feedback_time = Some(Instant::now());
                        }

                        if let Some(click_time) = app.apply_feedback_time {
                            if click_time.elapsed().as_secs_f32() < 2.0 {
                                ui.colored_label(egui::Color32::GREEN, "Applied");
                            } else {
                                app.apply_feedback_time = None;
                                ui.label("Write merged data to the loader config");
                            }
                        } else {
                            ui.label("Write merged data to the loader config");
                        }
                    });
                    if app.active_game == Some(sas_parser::Game::Sas1) {
                        let installed = app.sas1.loader_installed_cached();
                        if !installed {
                            ui.colored_label(
                                egui::Color32::YELLOW,
                                "SaS1Resalter is not installed in BepInEx/plugins, so the game will not read these overrides.",
                            );
                        }
                    }

                    for line in &app.shared_sheets {
                        ui.colored_label(egui::Color32::YELLOW, line);
                    }

                    let enabled: Vec<(String, String)> = enabled_list(app);
                    // Guard against a stale selection index (e.g. after a reorder) pointing past the list.
                    if let Some(idx) = app.manager_selected_enabled {
                        if idx >= enabled.len() {
                            app.manager_selected_enabled = None;
                        }
                    }
                    for (i, (_, display)) in enabled.iter().enumerate() {
                        if ui
                            .selectable_label(app.manager_selected_enabled == Some(i), display)
                            .clicked()
                        {
                            app.manager_selected_enabled = Some(i);
                        }
                    }
                    if let Some(error) = app.preset_manager.enabled_save_error() {
                        ui.colored_label(
                            egui::Color32::RED,
                            format!("Could not save the preset order: {}", error),
                        );
                    }

                    if !enabled.is_empty() {
                        ui.horizontal(|ui| {
                            if ui.button("< Disable").clicked() {
                                if let Some(idx) = app.manager_selected_enabled {
                                    let name = enabled[idx].0.clone();
                                    if let Err(e) = app.preset_manager.disable_preset(&name) {
                                        app.error_message = Some(e);
                                    } else {
                                        app.error_message = None;
                                    }
                                    app.manager_selected_enabled = None;
                                }
                            }
                            if ui.button("Edit").clicked() {
                                if let Some(idx) = app.manager_selected_enabled {
                                    let name = enabled[idx].0.clone();
                                    app.load_preset(&name);
                                }
                            }
                            if app.manager_selected_enabled.is_some() {
                                if ui.button("Export").clicked() {
                                    let name = enabled[app.manager_selected_enabled.unwrap()].0.clone();
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_file_name(&format!("{}.zip", name))
                                        .save_file()
                                    {
                                        if let Err(e) = app.preset_manager.export_preset(&name, &path) {
                                            app.error_message = Some(e);
                                        } else {
                                            app.error_message = None;
                                        }
                                    }
                                }
                            }
                            if ui.button("Up").clicked() {
                                if let Some(idx) = app.manager_selected_enabled {
                                    if idx > 0 {
                                        let name = enabled[idx].0.clone();
                                        let prev_name = enabled[idx - 1].0.clone();
                                        if let (Some(real), Some(prev_real)) = (
                                            app.preset_manager
                                                .enabled_presets()
                                                .iter()
                                                .position(|n| *n == name),
                                            app.preset_manager
                                                .enabled_presets()
                                                .iter()
                                                .position(|n| *n == prev_name),
                                        ) {
                                            // Swap with the adjacent visible preset (skipping any enabled presets that are not installed and therefore not shown).
                                            app.preset_manager.move_preset(real, prev_real);
                                            app.manager_selected_enabled = Some(idx - 1);
                                        }
                                    }
                                }
                            }
                            if ui.button("Down").clicked() {
                                if let Some(idx) = app.manager_selected_enabled {
                                    if idx + 1 < enabled.len() {
                                        let name = enabled[idx].0.clone();
                                        let next_name = enabled[idx + 1].0.clone();
                                        if let (Some(real), Some(next_real)) = (
                                            app.preset_manager
                                                .enabled_presets()
                                                .iter()
                                                .position(|n| *n == name),
                                            app.preset_manager
                                                .enabled_presets()
                                                .iter()
                                                .position(|n| *n == next_name),
                                        ) {
                                            // Swap with the adjacent visible preset.
                                            app.preset_manager.move_preset(real, next_real);
                                            app.manager_selected_enabled = Some(idx + 1);
                                        }
                                    }
                                }
                            }
                        });
                        // Add Delete button (only for non-vanilla)
                        let is_vanilla = if let Some(idx) = app.manager_selected_enabled {
                            &enabled[idx].0 == "Vanilla (Base)"
                        } else {
                            false
                        };
                        if !is_vanilla {
                            if ui.button("Delete").clicked() {
                                if let Some(idx) = app.manager_selected_enabled {
                                    let name = enabled[idx].0.clone();
                                    if let Err(e) = app.preset_manager.delete_preset(&name) {
                                        app.error_message = Some(e);
                                    } else {
                                        app.error_message = None;
                                        app.manager_selected_enabled = None;
                                    }
                                }
                            }
                        }
                    }
                    if app.active_game == Some(sas_parser::Game::Sas1) {
                        crate::tabs::templates::show_manager(app, ui);
                    }
                    show_import_report(app, ui);
                });
        });
}

fn show_import_report(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(report) = app.desalinated_import_report.clone() else {
        return;
    };
    ui.separator();
    egui::CollapsingHeader::new("Import report")
        .default_open(true)
        .show(ui, |ui| {
            egui::ScrollArea::both()
                .id_salt("desalinated_import_report_scroll")
                .max_height(220.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(report).monospace())
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
            if ui.button("Close report").clicked() {
                app.desalinated_import_report = None;
            }
        });
}

/// Enabled presets in priority order, as (folder_name, display_name) pairs.
/// Only presets that are actually installed are shown.
fn enabled_list(app: &ResalinatedApp) -> Vec<(String, String)> {
    app.preset_manager
        .enabled_presets()
        .iter()
        .filter_map(|name| {
            app.preset_manager
                .installed_presets()
                .iter()
                .find(|p| p.folder_name == *name)
                .map(|p| (p.folder_name.clone(), p.display_name()))
        })
        .collect()
}
