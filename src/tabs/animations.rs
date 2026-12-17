use crate::anim_editor::AnimGizmoMode;
use crate::anim_history::ui_history_signature;
use crate::anim_scripts;
use crate::anim_tools;
use crate::app::ResalinatedApp;
use crate::tabs::picker::ChoiceEntry;
use eframe::egui;
use egui::{Color32, Pos2, Rect, Stroke, Ui};
use sas_parser::char_def::{Frame, KeyFrame, Part};
use std::path::Path;

const TAG_SAS2_ANIM_FRAME: &str = "anim_sas2_frame";
const TAG_SAS1_ANIM_FRAME: &str = "anim_sas1_frame";

fn sas2_frame_entries(cd: Option<&sas_parser::char_def::CharDef>) -> Vec<ChoiceEntry> {
    cd.map(|cd| {
        cd.frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                let parts = frame.parts.len();
                ChoiceEntry::new(index as i32, format!("Frame {}", index)).with_detail(format!(
                    "{} part{}",
                    parts,
                    if parts == 1 { "" } else { "s" }
                ))
            })
            .collect()
    })
    .unwrap_or_default()
}

fn sas1_frame_entries(cd: Option<&sas_parser::sas1::char_def::Sas1CharDef>) -> Vec<ChoiceEntry> {
    cd.map(|cd| {
        cd.frames
            .iter()
            .enumerate()
            .filter_map(|(index, frame)| {
                frame.as_ref().map(|frame| {
                    let parts = frame.parts.len();
                    ChoiceEntry::new(index as i32, format!("Frame {}", index)).with_detail(
                        format!("{} part{}", parts, if parts == 1 { "" } else { "s" }),
                    )
                })
            })
            .collect()
    })
    .unwrap_or_default()
}

/// Editable keyframe script row with a command picker and typed parameter field.
fn script_command_editor(ui: &mut Ui, script: &mut String) -> bool {
    let (name, param) = anim_scripts::split_script(script);
    let def = anim_scripts::lookup(&name);
    let mut chosen = None;
    let mut changed = false;
    let mut param_text = param.clone();

    ui.horizontal(|ui| {
        let label = if name.is_empty() {
            "- command -".to_string()
        } else {
            name.clone()
        };
        egui::ComboBox::from_id_salt("anim_script_command")
            .selected_text(label)
            .width(135.0)
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("anim_script_command_list")
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for command in anim_scripts::sorted_commands() {
                            if ui
                                .selectable_label(name == command.name, command.name)
                                .clicked()
                            {
                                chosen = Some(command);
                            }
                        }
                    });
            });
        if let Some(def) = def
            && def.param != anim_scripts::ParamType::None
        {
            let width = if def.param == anim_scripts::ParamType::Int {
                90.0
            } else {
                180.0
            };
            if ui
                .add(
                    egui::TextEdit::singleline(&mut param_text)
                        .desired_width(width)
                        .hint_text(match def.param {
                            anim_scripts::ParamType::Int => "integer",
                            anim_scripts::ParamType::String => "text",
                            anim_scripts::ParamType::None => "",
                        }),
                )
                .changed()
            {
                *script = anim_scripts::format_script(&name, &param_text);
                changed = true;
            }
        }
    });

    if let Some(command) = chosen {
        *script = anim_scripts::default_script(command.name);
        return true;
    }

    if !name.is_empty() && def.is_none() {
        ui.horizontal(|ui| {
            ui.colored_label(Color32::YELLOW, "Unknown command:");
            changed |= ui.text_edit_singleline(script).changed();
        });
    } else if name.is_empty() {
        ui.small("Choose a command.");
    }

    if !script.is_empty()
        && let Err(error) = anim_scripts::validate_script(script)
    {
        ui.colored_label(Color32::from_rgb(220, 120, 120), error);
    }
    changed
}

/// Phase 4: animation timeline editor for character defs (.zsx).
pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(game_path) = app.game_path.clone() else {
        ui.label("Game folder not set. Set it in Settings to edit animations.");
        return;
    };

    app.anim_editor.ensure_files(&game_path);

    let ctx = ui.ctx();
    if !ctx.text_edit_focused() {
        let ctrl = ctx.input(|input| input.modifiers.ctrl || input.modifiers.command);
        let shift = ctx.input(|input| input.modifiers.shift);
        if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Z)) {
            if shift {
                app.anim_editor.pending_redo = true;
            } else {
                app.anim_editor.pending_undo = true;
            }
        }
        if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Y)) {
            app.anim_editor.pending_redo = true;
        }
    }

    egui::Panel::left("anim_left")
        .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .resizable(true)
        .default_size(240.0)
        .min_size(170.0)
        .show(ui, |ui| {
            show_left(app, ui, &game_path);
        });

    if app.anim_editor.char_def.is_none() {
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .show(ui, |ui| {
                ui.label("Select a character def to edit its animations.");
                if let Some(s) = &app.anim_editor.status {
                    ui.colored_label(Color32::LIGHT_BLUE, s);
                }
            });
        return;
    }

    egui::Panel::right("anim_inspector")
        .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .resizable(true)
        .default_size(320.0)
        .min_size(260.0)
        .show(ui, |ui| {
            show_inspector(app, ui);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
        .show(ui, |ui| {
            show_preview_and_timeline(app, ui);
        });

    show_part_picker(app, ui.ctx());

    if app.anim_editor.pending_undo {
        app.anim_editor.pending_undo = false;
        app.anim_editor.undo_history();
    } else if app.anim_editor.pending_redo {
        app.anim_editor.pending_redo = false;
        app.anim_editor.redo_history();
    }
    let signature = ui_history_signature(ui.ctx());
    let time = ui.input(|input| input.time);
    app.anim_editor.observe_history(signature, time);

    // Drive playback.
    if app.anim_editor.playing {
        let dt = ui.input(|i| i.stable_dt);
        app.anim_editor.advance_playback(dt);
        ui.ctx().request_repaint();
    }
}

fn show_left(app: &mut ResalinatedApp, ui: &mut Ui, game_path: &Path) {
    ui.heading("Characters");
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.text_edit_singleline(&mut app.anim_editor.file_search);
    });

    let files = app.anim_editor.filtered_files();
    let loaded = app.anim_editor.loaded_stem.clone();
    // Virtualized rows: only the rows visible in the scroll viewport are laid out each frame.
    let row_height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    egui::ScrollArea::vertical()
        .id_salt("anim_files")
        .max_height(220.0)
        .auto_shrink([false, false])
        .show_rows(ui, row_height, files.len(), |ui, row_range| {
            for i in row_range {
                let stem = &files[i];
                let sel = loaded.as_deref() == Some(stem.as_str());
                if ui
                    .add(egui::Button::selectable(sel, stem).truncate())
                    .clicked()
                    && !sel
                {
                    app.anim_editor.load_char(game_path, stem);
                }
            }
        });

    ui.separator();

    // Animation list for the loaded char.
    ui.heading("Animations");
    let selected_anim = app.anim_editor.selected_anim;
    let anim_names: Vec<String> = app
        .anim_editor
        .char_def
        .as_ref()
        .map(|cd| cd.animations.iter().map(|a| a.name.clone()).collect())
        .unwrap_or_default();

    // Virtualized rows: only the rows visible in the scroll viewport are laid out each frame.
    let row_height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    egui::ScrollArea::vertical()
        .id_salt("anim_list")
        .max_height(200.0)
        .auto_shrink([false, false])
        .show_rows(ui, row_height, anim_names.len(), |ui, row_range| {
            for i in row_range {
                let name = &anim_names[i];
                let label = if name.is_empty() {
                    format!("[{}] (unnamed)", i)
                } else {
                    format!("[{}] {}", i, name)
                };
                if ui
                    .add(egui::Button::selectable(selected_anim == Some(i), label).truncate())
                    .clicked()
                {
                    app.anim_editor.selected_anim = Some(i);
                    app.anim_editor.selected_kf = None;
                    app.anim_editor.selected_frame = None;
                    app.anim_editor.selected_part = None;
                    app.anim_editor.playing = false;
                }
            }
        });

    ui.separator();
    let has_sel = selected_anim.is_some();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(has_sel, egui::Button::new("New"))
            .on_hover_text("Add a blank animation")
            .clicked()
        {
            if let Some(i) = app.anim_editor.add_blank_anim() {
                app.anim_editor.selected_anim = Some(i);
                app.anim_editor.selected_kf = None;
                app.anim_editor.selected_frame = None;
            }
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Loop Selected"))
            .on_hover_text("Add a looping animation stepping through the first frames")
            .clicked()
        {
            if let Some(i) = app.anim_editor.add_loop_preset() {
                app.anim_editor.selected_anim = Some(i);
                app.anim_editor.selected_kf = None;
                app.anim_editor.selected_frame = None;
            }
        }
    });
    ui.horizontal(|ui| {
        if ui
            .add_enabled(has_sel, egui::Button::new("Clone"))
            .on_hover_text("Duplicate the selected animation under a new name")
            .clicked()
        {
            if let Some(ai) = selected_anim {
                if let Some(i) = app.anim_editor.clone_anim(ai) {
                    app.anim_editor.selected_anim = Some(i);
                    app.anim_editor.selected_kf = None;
                    app.anim_editor.selected_frame = None;
                }
            }
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Delete"))
            .clicked()
        {
            if let (Some(cd), Some(ai)) = (app.anim_editor.char_def.as_mut(), selected_anim) {
                if ai < cd.animations.len() {
                    cd.animations.remove(ai);
                    app.anim_editor.selected_anim = None;
                    app.anim_editor.selected_kf = None;
                    app.anim_editor.selected_frame = None;
                    app.anim_editor.dirty = true;
                }
            }
        }
        let can_reset = selected_anim.is_some_and(|ai| app.anim_editor.is_vanilla_anim(ai));
        if ui
            .add_enabled(can_reset, egui::Button::new("Reset Current"))
            .on_hover_text("Restore the selected animation from the vanilla file")
            .clicked()
            && let Some(ai) = selected_anim
        {
            if let Err(error) = app.anim_editor.reset_anim_to_vanilla(ai) {
                app.anim_editor.status = Some(error);
            }
        }
    });

    ui.separator();
    ui.heading("Frames");
    let frames: Vec<(usize, usize, usize)> = app
        .anim_editor
        .char_def
        .as_ref()
        .map(|cd| {
            let usage = anim_tools::frame_usage_contiguous(&cd.animations, cd.frames.len());
            cd.frames
                .iter()
                .enumerate()
                .map(|(index, frame)| (index, frame.parts.len(), usage[index]))
                .collect()
        })
        .unwrap_or_default();
    let current_frame = app.anim_editor.current_frame_index();
    egui::ScrollArea::vertical()
        .id_salt("anim_frames")
        .max_height(220.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, parts, uses) in &frames {
                let label = format!("f{}  {} parts  {} use{}", index, parts, uses, if *uses == 1 { "" } else { "s" });
                if ui
                    .add(
                        egui::Button::selectable(current_frame == Some(*index), label)
                            .truncate(),
                    )
                    .clicked()
                {
                    app.anim_editor.selected_frame = Some(*index);
                    app.anim_editor.selected_part = None;
                    app.anim_editor.playing = false;
                }
            }
        });

    let source = app
        .anim_editor
        .selected_frame
        .or(current_frame)
        .filter(|index| *index < frames.len());
    ui.horizontal(|ui| {
        if ui
            .button("New frame")
            .on_hover_text("Append a blank frame")
            .clicked()
            && let Some(cd) = app.anim_editor.char_def.as_mut()
        {
            cd.frames.push(Frame { parts: Vec::new() });
            app.anim_editor.selected_frame = Some(cd.frames.len() - 1);
            app.anim_editor.selected_part = None;
            app.anim_editor.dirty = true;
            app.anim_editor.invalidate_preview();
        }
        if ui
            .add_enabled(source.is_some(), egui::Button::new("Duplicate frame"))
            .on_hover_text("Append a copy of the selected frame")
            .clicked()
            && let (Some(index), Some(cd)) =
                (source, app.anim_editor.char_def.as_mut())
        {
            let clone = anim_tools::duplicate_frame(&cd.frames[index]);
            cd.frames.push(clone);
            app.anim_editor.selected_frame = Some(cd.frames.len() - 1);
            app.anim_editor.dirty = true;
            app.anim_editor.invalidate_preview();
        }
        if ui
            .add_enabled(source.is_some(), egui::Button::new("Insert copy"))
            .on_hover_text("Insert a copy after this frame and remap keyframe references")
            .clicked()
            && let (Some(index), Some(cd)) =
                (source, app.anim_editor.char_def.as_mut())
        {
            match anim_tools::insert_duplicate_frame_contiguous(
                &mut cd.frames,
                &mut cd.animations,
                index,
                index,
            ) {
                Ok(inserted) => {
                    app.anim_editor.selected_frame = Some(inserted);
                    app.anim_editor.dirty = true;
                    app.anim_editor.invalidate_preview();
                }
                Err(error) => app.anim_editor.status = Some(error),
            }
        }
        if ui
            .add_enabled(source.is_some(), egui::Button::new("Delete frame"))
            .on_hover_text("Delete an unused frame. Referenced frames are protected.")
            .clicked()
            && let Some(index) = source
            && let Some(cd) = app.anim_editor.char_def.as_mut()
        {
            match anim_tools::delete_frame_contiguous(&mut cd.frames, &mut cd.animations, index)
            {
                Ok(()) => {
                    app.anim_editor.selected_frame = None;
                    app.anim_editor.selected_part = None;
                    app.anim_editor.dirty = true;
                    app.anim_editor.invalidate_preview();
                }
                Err(error) => app.anim_editor.status = Some(error),
            }
        }
    });
}

#[derive(Clone, Debug)]
struct PartPickerCell {
    index: i32,
    label: String,
    rect: (i32, i32, i32, i32),
}

fn part_picker_cell_at(cells: &[PartPickerCell], sheet_pos: egui::Vec2) -> Option<i32> {
    cells.iter().rev().find_map(|cell| {
        let (x, y, w, h) = cell.rect;
        if w <= 0 || h <= 0 {
            return None;
        }
        let x1 = (x + w) as f32;
        let y1 = (y + h) as f32;
        (sheet_pos.x >= x as f32
            && sheet_pos.y >= y as f32
            && sheet_pos.x < x1
            && sheet_pos.y < y1)
            .then_some(cell.index)
    })
}

/// Zoomable sprite sheet with clickable cell outlines. Returns the picked cell index.
fn show_sheet_preview(
    ui: &mut Ui,
    texture: Option<&egui::TextureHandle>,
    cells: &[PartPickerCell],
    current: Option<i32>,
    zoom: &mut f32,
    fit: &mut bool,
) -> Option<i32> {
    let Some(texture) = texture else {
        ui.small("Sheet image is not available. Use the cell list below.");
        return None;
    };
    let sheet_size = texture.size_vec2();
    if sheet_size.x <= 0.0 || sheet_size.y <= 0.0 {
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong("Sprite sheet");
        if ui.small_button("Fit").clicked() {
            *fit = true;
        }
        if ui.small_button("Zoom -").clicked() {
            *fit = false;
            *zoom = (*zoom / 1.25).clamp(0.05, 4.0);
        }
        if ui.small_button("Zoom +").clicked() {
            *fit = false;
            *zoom = (*zoom * 1.25).clamp(0.05, 4.0);
        }
        ui.small(format!(
            "{:.2}x  {:.0}x{:.0}px",
            *zoom, sheet_size.x, sheet_size.y
        ));
    });
    let avail_width = (ui.available_width() - 12.0).clamp(160.0, 560.0);
    let fit_scale = (avail_width / sheet_size.x)
        .min(240.0 / sheet_size.y)
        .clamp(0.02, 4.0);
    if *fit || *zoom <= 0.0 {
        *zoom = fit_scale;
    }
    let scale = *zoom;
    let scaled = sheet_size * scale;
    let mut clicked = None;
    ui.small(
        "Click a cell on the sheet to pick it. Green marks the selected part's cell, yellow the hovered cell.",
    );
    egui::ScrollArea::both()
        .id_salt("anim_picker_sheet_preview")
        .max_height(250.0)
        .show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(scaled, egui::Sense::click());
            let painter = ui.painter_at(rect);
            painter.image(
                texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            let hovered = if response.hovered() {
                ui.input(|input| input.pointer.hover_pos())
                    .and_then(|pointer| {
                        part_picker_cell_at(cells, (pointer - rect.min) / scale)
                    })
            } else {
                None
            };
            let clip = ui.clip_rect();
            for cell in cells {
                let (x, y, w, h) = cell.rect;
                if w <= 0 || h <= 0 {
                    continue;
                }
                let cell_rect = Rect::from_min_size(
                    rect.min + egui::vec2(x as f32 * scale, y as f32 * scale),
                    egui::vec2(w as f32 * scale, h as f32 * scale),
                );
                if !clip.intersects(cell_rect) {
                    continue;
                }
                let stroke = if current == Some(cell.index) {
                    Stroke::new(2.0, Color32::from_rgb(100, 230, 120))
                } else if hovered == Some(cell.index) {
                    Stroke::new(1.5, Color32::from_rgb(255, 220, 80))
                } else {
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 80))
                };
                painter.rect_stroke(cell_rect, 0.0, stroke, egui::StrokeKind::Inside);
            }
            if let Some(index) = hovered
                && let Some(cell) = cells.iter().find(|cell| cell.index == index)
            {
                let text_pos = rect.left_top() + egui::vec2(4.0, 4.0);
                let galley = painter.layout_no_wrap(
                    cell.label.clone(),
                    egui::FontId::proportional(12.0),
                    Color32::WHITE,
                );
                painter.rect_filled(
                    Rect::from_min_size(text_pos, galley.size() + egui::vec2(6.0, 2.0)),
                    2.0,
                    Color32::from_black_alpha(180),
                );
                painter.galley(
                    text_pos + egui::vec2(3.0, 1.0),
                    galley,
                    Color32::WHITE,
                );
                if response.clicked() {
                    clicked = Some(index);
                }
            }
        });
    clicked
}

fn show_actor_frame_section(
    ui: &mut Ui,
    search_needle: &str,
    current_tile: Option<i32>,
    actor_stem: &str,
    actor_stem_edit: &mut String,
    char_files: &[String],
    actor_frames: &[(i32, String)],
) -> Option<i32> {
    let mut chosen = None;
    egui::CollapsingHeader::new("Actor frames (index 2000+)")
        .id_salt("anim_part_actor_header")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Actor character:");
                egui::ComboBox::from_id_salt("anim_part_actor_char")
                    .selected_text(if actor_stem.is_empty() { "-" } else { actor_stem })
                    .show_ui(ui, |ui| {
                        for name in char_files {
                            ui.selectable_value(actor_stem_edit, name.clone(), name);
                        }
                    });
            });
            if actor_stem.is_empty() {
                ui.small("No character defs available.");
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("anim_part_actor_frames")
                    .max_height(160.0)
                    .show(ui, |ui| {
                        if actor_frames.is_empty() {
                            ui.small("Could not load frames for this character.");
                        }
                        for (value, label) in actor_frames {
                            if !search_needle.is_empty()
                                && !label.to_lowercase().contains(search_needle)
                            {
                                continue;
                            }
                            if ui
                                .add(egui::Button::selectable(
                                    current_tile == Some(*value),
                                    label.clone(),
                                ))
                                .clicked()
                            {
                                chosen = Some(*value);
                            }
                        }
                    });
            }
        });
    chosen
}

fn show_part_picker(app: &mut ResalinatedApp, ctx: &egui::Context) {
    if !app.anim_editor.part_picker_open {
        return;
    }
    let game_path = app.game_path.clone();
    let cells: Vec<PartPickerCell> = app
        .anim_editor
        .texture_cell_rects()
        .into_iter()
        .map(|(index, rect)| PartPickerCell {
            index: index as i32,
            label: format!(
                "cell {}  {}x{} at {},{}",
                index, rect.2, rect.3, rect.0, rect.1
            ),
            rect,
        })
        .collect();
    let frame_index = app.anim_editor.current_frame_index();
    let frame_index = match frame_index {
        Some(index) => index,
        None => {
            app.anim_editor.part_picker_open = false;
            return;
        }
    };
    let sheet_texture = app.anim_editor.sheet_texture(ctx);
    let char_files = app.anim_editor.files.clone();
    let loaded_stem = app.anim_editor.loaded_stem.clone().unwrap_or_default();
    if app.anim_editor.part_picker_actor.is_empty() {
        app.anim_editor.part_picker_actor = loaded_stem;
    }
    let actor_stem = app.anim_editor.part_picker_actor.clone();
    let actor_frames = game_path
        .as_deref()
        .map(|game_path| app.anim_editor.actor_frame_entries(game_path, &actor_stem))
        .unwrap_or_default();
    let current_tile = app
        .anim_editor
        .char_def
        .as_ref()
        .and_then(|cd| cd.frames.get(frame_index))
        .and_then(|frame| {
            app.anim_editor
                .selected_part
                .and_then(|part_index| frame.parts.get(part_index))
        })
        .map(|part| part.idx);
    let mut open = true;
    let mut chosen = None;
    egui::Window::new("Pick animation part")
        .open(&mut open)
        .default_width(580.0)
        .default_height(680.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.text_edit_singleline(&mut app.anim_editor.part_picker_search);
            });
            ui.small(
                "Cells come from this character's texture sheet. Actor frames reference another character def at index 2000 + frame.",
            );
            if let Some(clicked) = show_sheet_preview(
                ui,
                sheet_texture.as_ref(),
                &cells,
                current_tile,
                &mut app.anim_editor.part_picker_zoom,
                &mut app.anim_editor.part_picker_fit,
            ) {
                chosen = Some(clicked);
            }
            ui.separator();
            let needle = app.anim_editor.part_picker_search.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("anim_part_picker_cells")
                .max_height(210.0)
                .show(ui, |ui| {
                    for cell in &cells {
                        if !needle.is_empty()
                            && !cell.label.to_lowercase().contains(&needle)
                        {
                            continue;
                        }
                        if ui
                            .add(egui::Button::selectable(
                                current_tile == Some(cell.index),
                                cell.label.clone(),
                            ))
                            .clicked()
                        {
                            chosen = Some(cell.index);
                        }
                    }
                    for (index, name) in crate::anim_triggers::TRIGGER_NAMES.iter().enumerate() {
                        let trigger = 1000 + index as i32;
                        let label = format!("trigger {}  {}", name, trigger);
                        if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                            continue;
                        }
                        if ui
                            .add(egui::Button::selectable(
                                current_tile == Some(trigger),
                                label,
                            ))
                            .clicked()
                        {
                            chosen = Some(trigger);
                        }
                    }
                });
            ui.separator();
            if let Some(picked) = show_actor_frame_section(
                ui,
                &needle,
                current_tile,
                &actor_stem,
                &mut app.anim_editor.part_picker_actor,
                &char_files,
                &actor_frames,
            ) {
                chosen = Some(picked);
            }
        });
    if let Some(tile) = chosen {
        let selected = app.anim_editor.selected_part;
        if let Some(cd) = app.anim_editor.char_def.as_mut()
            && let Some(frame) = cd.frames.get_mut(frame_index)
        {
            if let Some(part_index) = selected
                && let Some(part) = frame.parts.get_mut(part_index)
            {
                part.idx = tile;
            } else if frame.parts.len() < anim_tools::MAX_PARTS {
                let mut part = default_part();
                part.idx = tile;
                frame.parts.push(part);
                app.anim_editor.selected_part = Some(frame.parts.len() - 1);
            }
            app.anim_editor.dirty = true;
            app.anim_editor.invalidate_preview();
        }
        open = false;
    }
    if !open {
        app.anim_editor.part_picker_open = false;
    }
}

fn show_inspector(app: &mut ResalinatedApp, ui: &mut Ui) {
    // Header: character metadata.
    if let Some(cd) = app.anim_editor.char_def.as_mut() {
        ui.heading("Character");
        egui::Grid::new("char_meta").num_columns(2).show(ui, |ui| {
            ui.label("path");
            if ui.text_edit_singleline(&mut cd.path).changed() {
                app.anim_editor.dirty = true;
            }
            ui.end_row();
            ui.label("texName");
            if ui.text_edit_singleline(&mut cd.tex_name).changed() {
                app.anim_editor.dirty = true;
            }
            ui.end_row();
            ui.label("specTex");
            if ui.add(egui::DragValue::new(&mut cd.spec_tex)).changed() {
                app.anim_editor.dirty = true;
            }
            ui.end_row();
        });
    }

    if let Some(s) = &app.anim_editor.status {
        ui.colored_label(Color32::LIGHT_BLUE, s);
    }
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("anim_inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            show_keyframe_editor(app, ui);
            ui.separator();
            show_part_editor(app, ui);
        });
}

fn show_keyframe_editor(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Animation");
    let Some(ai) = app.anim_editor.selected_anim else {
        ui.label("No animation selected.");
        return;
    };

    // Reset only applies to animations that exist in vanilla (not cloned/created ones).
    if app.anim_editor.is_vanilla_anim(ai) {
        if ui
            .button("Reset Animation to Vanilla")
            .on_hover_text("Restore this animation's keyframes from the vanilla character def")
            .clicked()
        {
            if let Err(e) = app.anim_editor.reset_anim_to_vanilla(ai) {
                app.anim_editor.status = Some(e);
            }
        }
    }

    let frame_count = app
        .anim_editor
        .char_def
        .as_ref()
        .map(|cd| cd.frames.len())
        .unwrap_or(0);

    let mut dirty = false;
    let mut invalidate = false;
    let mut open_frame_picker = false;

    if let Some(cd) = app.anim_editor.char_def.as_mut() {
        if let Some(anim) = cd.animations.get_mut(ai) {
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut anim.name);
            });

            let sel_kf = app.anim_editor.selected_kf;
            if let Some(ki) = sel_kf {
                if let Some(kf) = anim.key_frames.get_mut(ki) {
                    egui::Grid::new("kf_fields").num_columns(2).show(ui, |ui| {
                        ui.label("frame ref");
                        let max_ref = frame_count.saturating_sub(1) as i32;
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::DragValue::new(&mut kf.frame_ref)
                                        .range(0..=max_ref.max(0)),
                                )
                                .changed()
                            {
                                dirty = true;
                                invalidate = true;
                            }
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick a frame")
                                .clicked()
                            {
                                open_frame_picker = true;
                            }
                        });
                        ui.end_row();
                        ui.label("duration");
                        if ui
                            .add(egui::DragValue::new(&mut kf.duration).range(1..=100_000))
                            .changed()
                        {
                            dirty = true;
                        }
                        ui.end_row();
                        ui.label("lerp");
                        if ui.checkbox(&mut kf.lerp, "").changed() {
                            dirty = true;
                        }
                        ui.end_row();
                    });

                    ui.label("Scripts:");
                    let mut remove_script = None;
                    for (si, s) in kf.scripts.iter_mut().enumerate() {
                        ui.push_id(("anim_script", si), |ui| {
                            ui.horizontal(|ui| {
                                if script_command_editor(ui, s) {
                                    dirty = true;
                                }
                                if ui.small_button("x").clicked() {
                                    remove_script = Some(si);
                                }
                            });
                        });
                    }
                    if let Some(si) = remove_script {
                        kf.scripts.remove(si);
                        dirty = true;
                    }
                    if kf.scripts.len() < 255 && ui.button("Add script").clicked() {
                        kf.scripts.push(String::new());
                        dirty = true;
                    }
                } else {
                    ui.label("Select a keyframe in the timeline.");
                }
            } else {
                ui.label("Select a keyframe in the timeline.");
            }
        }
    }

    if open_frame_picker {
        let current = match (app.anim_editor.selected_anim, app.anim_editor.selected_kf) {
            (Some(ai), Some(ki)) => app
                .anim_editor
                .char_def
                .as_ref()
                .and_then(|cd| cd.animations.get(ai))
                .and_then(|anim| anim.key_frames.get(ki))
                .map(|kf| kf.frame_ref),
            _ => None,
        };
        let entries = sas2_frame_entries(app.anim_editor.char_def.as_ref());
        app.choice_picker.open(
            TAG_SAS2_ANIM_FRAME,
            "Pick frame",
            entries,
            current,
            None,
        );
    }
    if let Some(result) = app.choice_picker.show(ui.ctx()) {
        if result.tag == TAG_SAS2_ANIM_FRAME
            && let (Some(ai), Some(ki)) =
                (app.anim_editor.selected_anim, app.anim_editor.selected_kf)
            && let Some(kf) = app
                .anim_editor
                .char_def
                .as_mut()
                .and_then(|cd| cd.animations.get_mut(ai))
                .and_then(|anim| anim.key_frames.get_mut(ki))
        {
            kf.frame_ref = result.value;
            dirty = true;
            invalidate = true;
        }
    }

    if dirty {
        app.anim_editor.dirty = true;
    }
    if invalidate {
        app.anim_editor.invalidate_preview();
    }
}

fn show_part_editor(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.heading("Frame Parts");
    let Some(frame_idx) = app.anim_editor.current_frame_index() else {
        ui.label("Select a frame to edit its parts.");
        return;
    };
    ui.label(format!("Frame index: {}", frame_idx));

    let frame_info: Vec<(usize, i32, i32)> = app
        .anim_editor
        .char_def
        .as_ref()
        .and_then(|cd| cd.frames.get(frame_idx))
        .map(|frame| {
            frame
                .parts
                .iter()
                .enumerate()
                .map(|(index, part)| (index, part.idx, part.parent))
                .collect()
        })
        .unwrap_or_default();
    let selected_part = app.anim_editor.selected_part;
    egui::ScrollArea::vertical()
        .id_salt("anim_part_list")
        .max_height(150.0)
        .show(ui, |ui| {
            if ui
                .selectable_label(selected_part.is_none(), "deselect")
                .clicked()
            {
                app.anim_editor.selected_part = None;
            }
            for (index, tile, parent) in &frame_info {
                let tile_label = if *tile >= 1000 {
                    crate::anim_triggers::trigger_label(*tile)
                        .unwrap_or_else(|| format!("trigger {}", tile))
                } else {
                    format!("tile {}", tile)
                };
                let label = format!(
                    "part {}  {}  parent {}",
                    index,
                    tile_label,
                    if *parent < 0 {
                        "-".to_string()
                    } else {
                        parent.to_string()
                    }
                );
                if ui
                    .selectable_label(selected_part == Some(*index), label)
                    .clicked()
                {
                    app.anim_editor.selected_part = Some(*index);
                }
            }
        });

    let mut dirty = false;
    let mut invalidate = false;
    let mut remove_part = false;
    let mut duplicate_part = false;
    let mut revert_part = false;
    let mut swap_up = false;
    let mut swap_down = false;
    let mut flip_part = false;
    let mut detach_part = false;
    let mut copy_previous = false;
    let mut copy_next = false;
    let mut lerp_neighbors = false;
    let mut parent_choice = None;
    let mut select_part = None;
    let mut add_part = false;
    let mut open_part_picker = false;

    let vanilla_part = selected_part
        .and_then(|part_index| app.anim_editor.vanilla_part_clone(frame_idx, part_index));
    let (_frame_count, previous_frame, next_frame) = app
        .anim_editor
        .char_def
        .as_ref()
        .map(|cd| {
            (
                cd.frames.len(),
                frame_idx
                    .checked_sub(1)
                    .and_then(|index| cd.frames.get(index))
                    .cloned(),
                cd.frames.get(frame_idx + 1).cloned(),
            )
        })
        .unwrap_or((0, None, None));
    if let Some(cd) = app.anim_editor.char_def.as_mut()
        && let Some(frame) = cd.frames.get_mut(frame_idx)
    {
        let parts_len = frame.parts.len();
        if let Some(part_index) = selected_part
            && let Some(part) = frame.parts.get_mut(part_index)
        {
            let (part_changed, pick_clicked) = part_fields(ui, part, vanilla_part.as_ref());
            if part_changed {
                dirty = true;
                invalidate = true;
            }
            if pick_clicked {
                open_part_picker = true;
            }
            parent_choice = Some(part.parent);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Duplicate").clicked() {
                    duplicate_part = true;
                }
                if ui.button("Remove").clicked() {
                    remove_part = true;
                }
                if ui
                    .add_enabled(part_index > 0, egui::Button::new("Up"))
                    .on_hover_text("Move the part earlier in draw order")
                    .clicked()
                {
                    swap_up = true;
                }
                if ui
                    .add_enabled(part_index + 1 < parts_len, egui::Button::new("Down"))
                    .on_hover_text("Move the part later in draw order")
                    .clicked()
                {
                    swap_down = true;
                }
                if ui.button("Flip").clicked() {
                    flip_part = true;
                }
                if ui.button("Detach").clicked() {
                    detach_part = true;
                }
                if ui
                    .add_enabled(vanilla_part.is_some(), egui::Button::new("Revert"))
                    .on_hover_text("Restore this part from the vanilla file")
                    .clicked()
                {
                    revert_part = true;
                }
            });
            let parent_label = if part.parent < 0 {
                "none".to_string()
            } else {
                format!("part {}", part.parent)
            };
            egui::ComboBox::from_id_salt("anim_part_parent")
                .selected_text(format!("Parent: {}", parent_label))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(part.parent < 0, "none").clicked() {
                        parent_choice = Some(-1);
                    }
                    for (index, tile, _) in &frame_info {
                        if *index == part_index {
                            continue;
                        }
                        if ui
                            .selectable_label(part.parent == *index as i32, format!("part {} (tile {})", index, tile))
                            .clicked()
                        {
                            parent_choice = Some(*index as i32);
                        }
                    }
                });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(previous_frame.is_some(), egui::Button::new("Fix prev"))
                    .on_hover_text("Copy this part's transform from the previous frame")
                    .clicked()
                {
                    copy_previous = true;
                }
                if ui
                    .add_enabled(next_frame.is_some(), egui::Button::new("Fix next"))
                    .on_hover_text("Copy this part's transform from the next frame")
                    .clicked()
                {
                    copy_next = true;
                }
                if ui
                    .add_enabled(
                        previous_frame.is_some() && next_frame.is_some(),
                        egui::Button::new("Lerp neighbors"),
                    )
                    .on_hover_text("Average this part's transform from the previous and next frames")
                    .clicked()
                {
                    lerp_neighbors = true;
                }
            });
        } else {
            ui.label("Select a part above or add a new one.");
        }

        if frame.parts.len() < anim_tools::MAX_PARTS && ui.button("Add part").clicked() {
            add_part = true;
        }

        let part_index = app.anim_editor.selected_part;
        if let Some(part_index) = part_index {
            if remove_part {
                if anim_tools::remove_part(frame, part_index).is_ok() {
                    app.anim_editor.selected_part = None;
                    dirty = true;
                    invalidate = true;
                }
            } else if duplicate_part {
                if let Some(index) = anim_tools::duplicate_part(frame, part_index) {
                    select_part = Some(index);
                    dirty = true;
                    invalidate = true;
                }
            } else if swap_up && part_index > 0 {
                if anim_tools::swap_parts(frame, part_index, part_index - 1).is_ok() {
                    select_part = Some(part_index - 1);
                    dirty = true;
                    invalidate = true;
                }
            } else if swap_down && part_index + 1 < frame.parts.len() {
                if anim_tools::swap_parts(frame, part_index, part_index + 1).is_ok() {
                    select_part = Some(part_index + 1);
                    dirty = true;
                    invalidate = true;
                }
            } else if flip_part {
                frame.parts[part_index].flip = 1 - frame.parts[part_index].flip;
                dirty = true;
                invalidate = true;
            } else if detach_part {
                if anim_tools::set_parent(frame, part_index, None).is_ok() {
                    dirty = true;
                    invalidate = true;
                }
            } else if revert_part
                && let Some(vanilla) = vanilla_part.as_ref()
            {
                frame.parts[part_index] = vanilla.clone();
                dirty = true;
                invalidate = true;
            }
            if let Some(parent) = parent_choice {
                let new_parent = if parent < 0 { None } else { Some(parent as usize) };
                let current_parent = (frame.parts[part_index].parent >= 0)
                    .then_some(frame.parts[part_index].parent as usize);
                if new_parent != current_parent
                    && anim_tools::set_parent(frame, part_index, new_parent).is_ok()
                {
                    dirty = true;
                    invalidate = true;
                }
            }
            if copy_previous
                && let Some(source) = previous_frame.as_ref()
                && anim_tools::copy_part_transform(frame, source, part_index)
            {
                dirty = true;
                invalidate = true;
            }
            if copy_next
                && let Some(source) = next_frame.as_ref()
                && anim_tools::copy_part_transform(frame, source, part_index)
            {
                dirty = true;
                invalidate = true;
            }
            if lerp_neighbors
                && let (Some(previous), Some(next)) =
                    (previous_frame.as_ref(), next_frame.as_ref())
                && anim_tools::lerp_part_with_neighbors(
                    previous,
                    frame,
                    next,
                    part_index,
                )
            {
                dirty = true;
                invalidate = true;
            }
        }
        if add_part {
            frame.parts.push(default_part());
            select_part = Some(frame.parts.len() - 1);
            dirty = true;
            invalidate = true;
        }

        if let Some(index) = select_part {
            app.anim_editor.selected_part = Some(index);
        }
    }

    let bottom_pick_clicked = ui.button("Pick part tile...").clicked();
    if open_part_picker || bottom_pick_clicked {
        app.anim_editor.part_picker_open = true;
        app.anim_editor.part_picker_search.clear();
        app.anim_editor.part_picker_fit = true;
    }

    if dirty {
        app.anim_editor.dirty = true;
    }
    if invalidate {
        app.anim_editor.invalidate_preview();
    }
}

/// One editable part field, used by the per-field reset buttons.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PartField {
    Idx,
    LocX,
    LocY,
    Rotation,
    ScaleX,
    ScaleY,
    Flip,
    Parent,
    ParentOffX,
    ParentOffY,
    ParentRotOff,
}

/// Value of one field, for the "differs from vanilla" check.
fn field_matches(part: &Part, vanilla: Option<&Part>, field: PartField) -> bool {
    let Some(v) = vanilla else {
        return true; // nothing to reset to
    };
    match field {
        PartField::Idx => part.idx == v.idx,
        PartField::LocX => part.location.0 == v.location.0,
        PartField::LocY => part.location.1 == v.location.1,
        PartField::Rotation => part.rotation == v.rotation,
        PartField::ScaleX => part.scaling.0 == v.scaling.0,
        PartField::ScaleY => part.scaling.1 == v.scaling.1,
        PartField::Flip => part.flip == v.flip,
        PartField::Parent => part.parent == v.parent,
        PartField::ParentOffX => part.parent_loc_offset.0 == v.parent_loc_offset.0,
        PartField::ParentOffY => part.parent_loc_offset.1 == v.parent_loc_offset.1,
        PartField::ParentRotOff => part.parent_rotation_offset == v.parent_rotation_offset,
    }
}

/// Copy one field from the vanilla part.
fn reset_field(part: &mut Part, vanilla: &Part, field: PartField) {
    match field {
        PartField::Idx => part.idx = vanilla.idx,
        PartField::LocX => part.location.0 = vanilla.location.0,
        PartField::LocY => part.location.1 = vanilla.location.1,
        PartField::Rotation => part.rotation = vanilla.rotation,
        PartField::ScaleX => part.scaling.0 = vanilla.scaling.0,
        PartField::ScaleY => part.scaling.1 = vanilla.scaling.1,
        PartField::Flip => part.flip = vanilla.flip,
        PartField::Parent => part.parent = vanilla.parent,
        PartField::ParentOffX => part.parent_loc_offset.0 = vanilla.parent_loc_offset.0,
        PartField::ParentOffY => part.parent_loc_offset.1 = vanilla.parent_loc_offset.1,
        PartField::ParentRotOff => part.parent_rotation_offset = vanilla.parent_rotation_offset,
    }
}

/// Numeric editors for one part, each with a reset-to-vanilla button.
/// Returns (changed, picker_clicked).
fn part_fields(ui: &mut Ui, part: &mut Part, vanilla: Option<&Part>) -> (bool, bool) {
    let mut changed = false;
    let mut picker_clicked = false;

    // Small reset button for one field: enabled only when it differs from vanilla.
    fn reset_button(ui: &mut Ui, part: &Part, vanilla: Option<&Part>, field: PartField) -> bool {
        let differs = !field_matches(part, vanilla, field);
        let response = ui
            .add_enabled(differs, egui::Button::new("Reset").small())
            .on_hover_text("Restore this field from the vanilla file");
        let clicked = response.clicked();
        ui.end_row();
        clicked
    }

    let mut pending: Option<PartField> = None;
    egui::Grid::new("part_fields")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label("tile idx");
            ui.horizontal(|ui| {
                changed |= ui.add(egui::DragValue::new(&mut part.idx)).changed();
                if ui
                    .small_button("Pick")
                    .on_hover_text("Pick a sprite cell or trigger")
                    .clicked()
                {
                    picker_clicked = true;
                }
            });
            if reset_button(ui, part, vanilla, PartField::Idx) {
                pending = Some(PartField::Idx);
            }
            ui.label("loc x");
            changed |= ui
                .add(egui::DragValue::new(&mut part.location.0).speed(0.5))
                .changed();
            if reset_button(ui, part, vanilla, PartField::LocX) {
                pending = Some(PartField::LocX);
            }
            ui.label("loc y");
            changed |= ui
                .add(egui::DragValue::new(&mut part.location.1).speed(0.5))
                .changed();
            if reset_button(ui, part, vanilla, PartField::LocY) {
                pending = Some(PartField::LocY);
            }
            ui.label("rotation");
            changed |= ui
                .add(egui::DragValue::new(&mut part.rotation).speed(0.01))
                .changed();
            if reset_button(ui, part, vanilla, PartField::Rotation) {
                pending = Some(PartField::Rotation);
            }
            ui.label("scale x");
            changed |= ui
                .add(egui::DragValue::new(&mut part.scaling.0).speed(0.01))
                .changed();
            if reset_button(ui, part, vanilla, PartField::ScaleX) {
                pending = Some(PartField::ScaleX);
            }
            ui.label("scale y");
            changed |= ui
                .add(egui::DragValue::new(&mut part.scaling.1).speed(0.01))
                .changed();
            if reset_button(ui, part, vanilla, PartField::ScaleY) {
                pending = Some(PartField::ScaleY);
            }
            ui.label("flip");
            changed |= ui
                .add(egui::DragValue::new(&mut part.flip).range(0..=1))
                .changed();
            if reset_button(ui, part, vanilla, PartField::Flip) {
                pending = Some(PartField::Flip);
            }
            ui.label("parent");
            ui.label(if part.parent < 0 {
                "-".to_string()
            } else {
                part.parent.to_string()
            });
            if reset_button(ui, part, vanilla, PartField::Parent) {
                pending = Some(PartField::Parent);
            }
            if part.parent > -1 {
                ui.label("parent off x");
                changed |= ui
                    .add(egui::DragValue::new(&mut part.parent_loc_offset.0).speed(0.5))
                    .changed();
                if reset_button(ui, part, vanilla, PartField::ParentOffX) {
                    pending = Some(PartField::ParentOffX);
                }
                ui.label("parent off y");
                changed |= ui
                    .add(egui::DragValue::new(&mut part.parent_loc_offset.1).speed(0.5))
                    .changed();
                if reset_button(ui, part, vanilla, PartField::ParentOffY) {
                    pending = Some(PartField::ParentOffY);
                }
                ui.label("parent rot off");
                changed |= ui
                    .add(egui::DragValue::new(&mut part.parent_rotation_offset).speed(0.01))
                    .changed();
                if reset_button(ui, part, vanilla, PartField::ParentRotOff) {
                    pending = Some(PartField::ParentRotOff);
                }
            }
        });

    if let (Some(field), Some(v)) = (pending, vanilla) {
        reset_field(part, v, field);
        changed = true;
    }
    (changed, picker_clicked)
}

fn show_preview_and_timeline(app: &mut ResalinatedApp, ui: &mut Ui) {
    // Playback controls.
    ui.horizontal(|ui| {
        let playing = app.anim_editor.playing;
        if ui.button(if playing { "Pause" } else { "Play" }).clicked() {
            app.anim_editor.playing = !playing;
        }
        if ui.button("Stop").clicked() {
            app.anim_editor.playing = false;
            app.anim_editor.selected_kf = Some(0);
        }
        ui.separator();
        if ui
            .add_enabled(
                app.anim_editor.history.can_undo(),
                egui::Button::new("Undo"),
            )
            .on_hover_text("Undo animation edit (Ctrl+Z)")
            .clicked()
        {
            app.anim_editor.pending_undo = true;
        }
        if ui
            .add_enabled(
                app.anim_editor.history.can_redo(),
                egui::Button::new("Redo"),
            )
            .on_hover_text("Redo animation edit (Ctrl+Y or Ctrl+Shift+Z)")
            .clicked()
        {
            app.anim_editor.pending_redo = true;
        }
        ui.separator();
        ui.label("Drag part:");
        for mode in [
            AnimGizmoMode::Move,
            AnimGizmoMode::Rotate,
            AnimGizmoMode::Scale,
        ] {
            ui.selectable_value(&mut app.anim_editor.gizmo_mode, mode, mode.label());
        }
    });
    ui.separator();

    // Timeline: keyframes of the selected animation.
    if let Some(ai) = app.anim_editor.selected_anim {
        let kfs: Vec<(i32, i32)> = app
            .anim_editor
            .char_def
            .as_ref()
            .and_then(|cd| cd.animations.get(ai))
            .map(|a| {
                a.key_frames
                    .iter()
                    .map(|k| (k.frame_ref, k.duration))
                    .collect()
            })
            .unwrap_or_default();

        let selected_frame = app.anim_editor.selected_frame;
        ui.horizontal_wrapped(|ui| {
            ui.label("Timeline:");
            let can_add_keyframe = app
                .anim_editor
                .char_def
                .as_ref()
                .is_some_and(|cd| !cd.frames.is_empty());
            if ui
                .add_enabled(can_add_keyframe, egui::Button::new("+ keyframe").small())
                .on_hover_text("Add a keyframe using the selected frame")
                .clicked()
                && let Some(cd) = app.anim_editor.char_def.as_mut()
                && let Some(anim) = cd.animations.get_mut(ai)
            {
                let frame_ref = selected_frame
                    .unwrap_or(0)
                    .min(cd.frames.len() - 1) as i32;
                anim.key_frames.push(KeyFrame {
                    frame_ref,
                    duration: 4,
                    lerp: false,
                    scripts: Vec::new(),
                });
                app.anim_editor.selected_kf = Some(anim.key_frames.len() - 1);
                app.anim_editor.selected_frame = Some(frame_ref as usize);
                app.anim_editor.dirty = true;
            }
            let can_edit = app.anim_editor.selected_kf.is_some();
            if ui
                .add_enabled(can_edit, egui::Button::new("Duplicate").small())
                .on_hover_text("Duplicate the selected keyframe")
                .clicked()
                && let (Some(cd), Some(ki)) =
                    (app.anim_editor.char_def.as_mut(), app.anim_editor.selected_kf)
                && let Some(anim) = cd.animations.get_mut(ai)
                && let Some(new_index) = anim_tools::duplicate_keyframe(anim, ki)
            {
                app.anim_editor.selected_kf = Some(new_index);
                app.anim_editor.dirty = true;
            }
            if ui
                .add_enabled(can_edit, egui::Button::new("Delete").small())
                .on_hover_text("Remove the selected keyframe")
                .clicked()
                && let (Some(cd), Some(ki)) =
                    (app.anim_editor.char_def.as_mut(), app.anim_editor.selected_kf)
                && let Some(anim) = cd.animations.get_mut(ai)
                && ki < anim.key_frames.len()
            {
                anim.key_frames.remove(ki);
                app.anim_editor.selected_kf = None;
                app.anim_editor.dirty = true;
            }
            if ui
                .add_enabled(can_edit, egui::Button::new("Move left").small())
                .clicked()
                && let (Some(cd), Some(ki)) =
                    (app.anim_editor.char_def.as_mut(), app.anim_editor.selected_kf)
                && let Some(anim) = cd.animations.get_mut(ai)
                && anim_tools::move_keyframe(anim, ki, ki.saturating_sub(1))
            {
                app.anim_editor.selected_kf = Some(ki.saturating_sub(1));
                app.anim_editor.dirty = true;
            }
            if ui
                .add_enabled(can_edit, egui::Button::new("Move right").small())
                .clicked()
                && let (Some(cd), Some(ki)) =
                    (app.anim_editor.char_def.as_mut(), app.anim_editor.selected_kf)
                && let Some(anim) = cd.animations.get_mut(ai)
                && anim_tools::move_keyframe(anim, ki, ki + 1)
            {
                app.anim_editor.selected_kf = Some(ki + 1);
                app.anim_editor.dirty = true;
            }
            if ui
                .add_enabled(
                    can_edit && selected_frame.is_some(),
                    egui::Button::new("Use frame").small(),
                )
                .on_hover_text("Point the selected keyframe at the selected frame")
                .clicked()
                && let (Some(cd), Some(ki), Some(frame)) = (
                    app.anim_editor.char_def.as_mut(),
                    app.anim_editor.selected_kf,
                    selected_frame,
                )
                && let Some(anim) = cd.animations.get_mut(ai)
                && frame < cd.frames.len()
                && anim_tools::replace_keyframe_frame(anim, ki, frame as i32)
            {
                app.anim_editor.dirty = true;
            }
        });

        egui::ScrollArea::horizontal()
            .id_salt("timeline")
            .max_height(56.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (ki, (fref, dur)) in kfs.iter().enumerate() {
                        let sel = app.anim_editor.selected_kf == Some(ki);
                        let label = format!("#{}\nf{} d{}", ki, fref, dur);
                        if ui.selectable_label(sel, label).clicked() {
                            app.anim_editor.selected_kf = Some(ki);
                            if *fref >= 0 {
                                app.anim_editor.selected_frame = Some(*fref as usize);
                            }
                            app.anim_editor.selected_part = None;
                            app.anim_editor.playing = false;
                        }
                    }
                });
            });
    }

    ui.separator();

    // Preview.
    match app.anim_editor.current_frame_index() {
        Some(fi) => {
            app.anim_editor.ensure_preview(ui.ctx(), fi);
            if let Some((handle, (w, h))) = app
                .anim_editor
                .preview()
                .map(|(handle, size)| (handle.clone(), size))
            {
                let avail = ui.available_size();
                let scale = (avail.x / w as f32)
                    .min(avail.y / h as f32)
                    .min(4.0)
                    .max(0.1);
                let size = egui::vec2(w as f32 * scale, h as f32 * scale);
                egui::ScrollArea::both().id_salt("preview").show(ui, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                    ui.painter().image(
                        handle.id(),
                        rect,
                        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    if (response.clicked()
                        || response.drag_started_by(egui::PointerButton::Primary))
                        && let Some(pointer) = response.interact_pointer_pos()
                    {
                        let x = (pointer.x - rect.min.x) / scale;
                        let y = (pointer.y - rect.min.y) / scale;
                        let keep_selected = app
                            .anim_editor
                            .selected_part
                            .filter(|part| {
                                app.anim_editor.part_render_info(*part).is_some_and(|bounds| {
                                    x >= bounds.min_x
                                        && x <= bounds.max_x
                                        && y >= bounds.min_y
                                        && y <= bounds.max_y
                                })
                            });
                        app.anim_editor.selected_part =
                            keep_selected.or_else(|| app.anim_editor.part_at_canvas(x, y));
                        app.anim_editor.playing = false;
                    }
                    if response.dragged_by(egui::PointerButton::Primary)
                        && let Some(part_index) = app.anim_editor.selected_part
                    {
                        let delta = ui.input(|input| input.pointer.delta());
                        let dx = delta.x / scale;
                        let dy = delta.y / scale;
                        let shift = ui.input(|input| input.modifiers.shift);
                        if let Some(frame) = app
                            .anim_editor
                            .char_def
                            .as_mut()
                            .and_then(|char_def| char_def.frames.get_mut(fi))
                        {
                            let result = match app.anim_editor.gizmo_mode {
                                AnimGizmoMode::Move => {
                                    anim_tools::move_part(frame, part_index, dx, dy)
                                }
                                AnimGizmoMode::Rotate => anim_tools::rotate_part(
                                    frame,
                                    part_index,
                                    dx * if shift { 0.005 } else { 0.02 },
                                ),
                                AnimGizmoMode::Scale => {
                                    let sx = (1.0 + dx * 0.01).clamp(0.05, 20.0);
                                    let sy = (1.0 + dy * 0.01).clamp(0.05, 20.0);
                                    if shift {
                                        anim_tools::scale_part(frame, part_index, sx, sx)
                                    } else {
                                        anim_tools::scale_part(frame, part_index, sx, sy)
                                    }
                                }
                            };
                            if result.is_ok() {
                                app.anim_editor.dirty = true;
                                app.anim_editor.invalidate_preview();
                            }
                        }
                    }
                    draw_part_overlay(app, ui, rect, scale);
                });
            } else {
                ui.colored_label(
                    Color32::YELLOW,
                    "Preview unavailable (missing sheet or cell data).",
                );
            }
        }
        None => {
            ui.label("Select a keyframe with a valid frame reference to preview.");
        }
    }
}

/// Draw a highlight box and a center gizmo on the selected part of the preview frame.
fn draw_part_overlay(app: &ResalinatedApp, ui: &mut Ui, rect: Rect, scale: f32) {
    let Some(pi) = app.anim_editor.selected_part else {
        return;
    };
    let Some(r) = app.anim_editor.part_render_info(pi) else {
        return;
    };
    let painter = ui.painter();

    let to_screen = |x: f32, y: f32| Pos2::new(rect.min.x + x * scale, rect.min.y + y * scale);

    let box_rect = Rect::from_min_max(to_screen(r.min_x, r.min_y), to_screen(r.max_x, r.max_y));
    painter.rect_filled(
        box_rect,
        0.0,
        Color32::from_rgba_unmultiplied(60, 200, 255, 30),
    );
    painter.rect_stroke(
        box_rect,
        0.0,
        Stroke::new(1.5_f32, Color32::from_rgb(60, 200, 255)),
        egui::StrokeKind::Middle,
    );

    // Gizmo: crosshair at the part's center.
    let c = to_screen(r.center_x, r.center_y);
    let arm = 6.0_f32.max(4.0 * scale);
    let gc = Color32::from_rgb(255, 220, 80);
    painter.line_segment(
        [Pos2::new(c.x - arm, c.y), Pos2::new(c.x + arm, c.y)],
        Stroke::new(1.5_f32, gc),
    );
    painter.line_segment(
        [Pos2::new(c.x, c.y - arm), Pos2::new(c.x, c.y + arm)],
        Stroke::new(1.5_f32, gc),
    );
    painter.circle_stroke(c, 3.0_f32.max(2.0 * scale), Stroke::new(1.5_f32, gc));
}

fn default_part() -> Part {
    Part {
        idx: -1,
        location: (0.0, 0.0),
        rotation: 0.0,
        scaling: (1.0, 1.0),
        flip: 0,
        parent: -1,
        parent_loc_offset: (0.0, 0.0),
        parent_rotation_offset: 0.0,
    }
}

pub mod sas1 {
    use crate::anim_editor::AnimGizmoMode;
    use crate::anim_tools;
    use crate::sas1_resalinated::Sas1State;
    use eframe::egui;
    use egui::{Color32, Pos2, Rect, Stroke, Ui, vec2};
    use sas_parser::char_def::{Frame, KeyFrame};
    use sas_parser::sas1::char_def::Sas1CharDef;
    use super::script_command_editor;
    use super::{TAG_SAS1_ANIM_FRAME, sas1_frame_entries};

    impl Sas1State {
        pub fn show_animations(&mut self, ui: &mut Ui, ctx: &egui::Context) {
            if !ctx.text_edit_focused() {
                let ctrl = ctx.input(|input| input.modifiers.ctrl || input.modifiers.command);
                let shift = ctx.input(|input| input.modifiers.shift);
                if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Z)) {
                    if shift {
                        self.anim_pending_redo = true;
                    } else {
                        self.anim_pending_undo = true;
                    }
                }
                if ctrl && ctx.input(|input| input.key_pressed(egui::Key::Y)) {
                    self.anim_pending_redo = true;
                }
            }

            egui::Panel::left("sas1_res_char_list")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(240.0)
                .min_size(180.0)
                .show(ui, |ui| {
                    self.show_animations_left(ui);
                });

            if self.char_def.is_none() {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)),
                    )
                    .show(ui, |ui| {
                        ui.label("Select a character def to edit its animations.");
                        if !self.status.is_empty() {
                            ui.colored_label(Color32::LIGHT_BLUE, &self.status);
                        }
                    });
                return;
            }

            egui::Panel::right("sas1_res_anim_inspector")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(340.0)
                .min_size(280.0)
                .show(ui, |ui| {
                    self.show_animations_inspector(ui);
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    self.show_animations_preview(ui, ctx);
                });

            self.show_part_picker(ctx);

            if self.anim_pending_undo {
                self.anim_pending_undo = false;
                self.anim_undo_history();
            } else if self.anim_pending_redo {
                self.anim_pending_redo = false;
                self.anim_redo_history();
            }
            let signature = crate::anim_history::ui_history_signature(ctx);
            let time = ctx.input(|input| input.time);
            self.anim_observe_history(signature, time);

            if self.anim_playing {
                let dt = ui.input(|input| input.stable_dt);
                self.anim_advance_playback(dt);
                ui.ctx().request_repaint();
            }
        }

        fn show_part_picker(&mut self, ctx: &egui::Context) {
            if !self.anim_part_picker_open {
                return;
            }
            let Some(frame_index) = self.anim_current_frame_index() else {
                self.anim_part_picker_open = false;
                return;
            };
            let tex_name = self
                .char_def
                .as_ref()
                .map(|char_def| char_def.tex_name.clone())
                .unwrap_or_default();
            let sheet_handle = if tex_name.is_empty() {
                None
            } else {
                self.sheet_texture(ctx, &tex_name)
            };
            let cells: Vec<super::PartPickerCell> = self
                .sheets
                .as_ref()
                .and_then(|sheets| sheets.get(&tex_name))
                .map(|sheet| {
                    sheet
                        .cells
                        .iter()
                        .enumerate()
                        .filter_map(|(index, cell)| {
                            let cell = cell.as_ref()?;
                            let label = if cell.name.is_empty() {
                                format!(
                                    "cell {}  {}x{} at {},{}",
                                    index, cell.width, cell.height, cell.x, cell.y
                                )
                            } else {
                                format!(
                                    "cell {}  {}  {}x{} at {},{}",
                                    index, cell.name, cell.width, cell.height, cell.x, cell.y
                                )
                            };
                            Some(super::PartPickerCell {
                                index: index as i32,
                                label,
                                rect: (cell.x, cell.y, cell.width, cell.height),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let char_files = self.char_defs.clone();
            let loaded_name = self
                .char_def
                .as_ref()
                .map(|char_def| char_def.name.clone())
                .unwrap_or_default();
            if self.anim_part_picker_actor.is_empty() {
                self.anim_part_picker_actor = loaded_name;
            }
            let actor_stem = self.anim_part_picker_actor.clone();
            let actor_frames = self.anim_actor_frame_entries(&actor_stem);
            let current_tile = self
                .char_def
                .as_ref()
                .and_then(|char_def| char_def.frames.get(frame_index))
                .and_then(|frame| frame.as_ref())
                .and_then(|frame| {
                    self.anim_selected_part
                        .and_then(|part_index| frame.parts.get(part_index))
                })
                .map(|part| part.idx);
            let mut open = true;
            let mut chosen = None;
            egui::Window::new("Pick animation part")
                .open(&mut open)
                .default_width(580.0)
                .default_height(680.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Search:");
                        ui.text_edit_singleline(&mut self.anim_part_picker_search);
                    });
                    ui.small(format!(
                        "Sheet: {}. Actor frames reference another character def at index 2000 + frame.",
                        tex_name
                    ));
                    if let Some(clicked) = super::show_sheet_preview(
                        ui,
                        sheet_handle.as_ref(),
                        &cells,
                        current_tile,
                        &mut self.anim_part_picker_zoom,
                        &mut self.anim_part_picker_fit,
                    ) {
                        chosen = Some(clicked);
                    }
                    ui.separator();
                    let needle = self.anim_part_picker_search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("sas1_anim_part_picker_cells")
                        .max_height(210.0)
                        .show(ui, |ui| {
                            for cell in &cells {
                                if !needle.is_empty()
                                    && !cell.label.to_lowercase().contains(&needle)
                                {
                                    continue;
                                }
                                if ui
                                    .add(egui::Button::selectable(
                                        current_tile == Some(cell.index),
                                        cell.label.clone(),
                                    ))
                                    .clicked()
                                {
                                    chosen = Some(cell.index);
                                }
                            }
                            for (index, name) in
                                crate::anim_triggers::TRIGGER_NAMES.iter().enumerate()
                            {
                                let trigger = 1000 + index as i32;
                                let label = format!("trigger {}  {}", name, trigger);
                                if !needle.is_empty()
                                    && !label.to_lowercase().contains(&needle)
                                {
                                    continue;
                                }
                                if ui
                                    .add(egui::Button::selectable(
                                        current_tile == Some(trigger),
                                        label,
                                    ))
                                    .clicked()
                                {
                                    chosen = Some(trigger);
                                }
                            }
                        });
                    ui.separator();
                    if let Some(picked) = super::show_actor_frame_section(
                        ui,
                        &needle,
                        current_tile,
                        &actor_stem,
                        &mut self.anim_part_picker_actor,
                        &char_files,
                        &actor_frames,
                    ) {
                        chosen = Some(picked);
                    }
                });
            if let Some(tile) = chosen {
                let selected = self.anim_selected_part;
                if let Some(char_def) = self.char_def.as_mut()
                    && let Some(Some(frame)) = char_def.frames.get_mut(frame_index)
                {
                    if let Some(part_index) = selected
                        && let Some(part) = frame.parts.get_mut(part_index)
                    {
                        part.idx = tile;
                    } else if frame.parts.len() < anim_tools::MAX_PARTS {
                        let mut part = super::default_part();
                        part.idx = tile;
                        frame.parts.push(part);
                        self.anim_selected_part = Some(frame.parts.len() - 1);
                    }
                    self.anim_dirty = true;
                    self.anim_invalidate_preview();
                }
                open = false;
            }
            if !open {
                self.anim_part_picker_open = false;
            }
        }

        fn anim_actor_frame_entries(&mut self, stem: &str) -> Vec<(i32, String)> {
            if let Some((cached, entries)) = &self.anim_part_picker_actor_cache
                && cached == stem
            {
                return entries.clone();
            }
            let entries = self
                .root
                .as_deref()
                .map(|root| {
                    let path = crate::sas1_resalinated::char_def_load_path(
                        root,
                        stem,
                        self.classic,
                    );
                    Sas1CharDef::load(&path)
                        .map(|char_def| {
                            anim_tools::actor_frame_entries(
                                char_def.animations.iter().flatten(),
                                char_def.frames.iter().enumerate().filter_map(
                                    |(index, frame)| {
                                        frame
                                            .as_ref()
                                            .map(|frame| (index, frame.parts.len()))
                                    },
                                ),
                            )
                        })
                        .unwrap_or_default()
                })
                .unwrap_or_default();
            self.anim_part_picker_actor_cache = Some((stem.to_string(), entries.clone()));
            entries
        }

        fn show_animations_left(&mut self, ui: &mut Ui) {
            ui.heading("Characters");
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.text_edit_singleline(&mut self.char_def_search);
            });
            let needle = self.char_def_search.trim().to_lowercase();
            let rows: Vec<(usize, String)> = self
                .char_defs
                .iter()
                .enumerate()
                .filter(|(_, name)| needle.is_empty() || name.to_lowercase().contains(&needle))
                .map(|(index, name)| (index, name.clone()))
                .collect();
            let mut load = None;
            if let Some(index) = crate::tabs::sheet_widgets::name_list_max_height(
                ui,
                &rows,
                self.char_def_selected,
                220.0,
            ) {
                load = Some(index);
            }
            if let Some(index) = load {
                self.load_char_def(index);
            }

            ui.separator();
            ui.heading("Animations");

            let animation_rows: Vec<(usize, String)> = self
                .char_def
                .as_ref()
                .map(|char_def| {
                    char_def
                        .animations
                        .iter()
                        .enumerate()
                        .filter_map(|(index, animation)| {
                            let animation = animation.as_ref()?;
                            let label = if animation.name.is_empty() {
                                format!("[{}] (unnamed)", index)
                            } else {
                                format!("[{}] {}", index, animation.name)
                            };
                            Some((index, label))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let selected = self.animation_selected;
            egui::ScrollArea::vertical()
                .id_salt("sas1_res_anim_list")
                .max_height(260.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, label) in &animation_rows {
                        if ui
                            .add(egui::Button::selectable(selected == Some(*index), label))
                            .clicked()
                        {
                            self.animation_selected = Some(*index);
                            self.keyframe_selected = None;
                            self.anim_selected_frame = None;
                            self.anim_selected_part = None;
                            self.anim_playing = false;
                        }
                    }
                });

            ui.separator();
            let has_selection = self.animation_selected.is_some();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(has_selection, egui::Button::new("New"))
                    .on_hover_text("Add a blank animation, filling the first empty slot")
                    .clicked()
                    && let Some(index) = self.anim_add_blank()
                {
                    self.animation_selected = Some(index);
                    self.keyframe_selected = None;
                    self.anim_selected_frame = None;
                    self.anim_selected_part = None;
                    self.anim_dirty = true;
                    self.anim_invalidate_preview();
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("Loop Selected"))
                    .on_hover_text("Add a looping animation stepping through the first frames")
                    .clicked()
                    && let Some(index) = self.anim_add_loop_preset()
                {
                    self.animation_selected = Some(index);
                    self.keyframe_selected = None;
                    self.anim_selected_frame = None;
                    self.anim_selected_part = None;
                    self.anim_dirty = true;
                    self.anim_invalidate_preview();
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(has_selection, egui::Button::new("Clone"))
                    .on_hover_text("Duplicate the selected animation under a new name")
                    .clicked()
                    && let Some(index) = self.anim_clone(self.animation_selected.unwrap_or(0))
                {
                    self.animation_selected = Some(index);
                    self.keyframe_selected = None;
                    self.anim_selected_frame = None;
                    self.anim_selected_part = None;
                    self.anim_dirty = true;
                    self.anim_invalidate_preview();
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new("Delete"))
                    .on_hover_text("Delete this animation")
                    .clicked()
                    && let Some(index) = self.animation_selected
                {
                    self.anim_delete(index);
                }
                let can_reset = self
                    .animation_selected
                    .is_some_and(|index| self.anim_is_vanilla(index));
                if ui
                    .add_enabled(can_reset, egui::Button::new("Reset Current"))
                    .on_hover_text("Restore the selected animation from the vanilla file")
                    .clicked()
                    && let Some(index) = self.animation_selected
                {
                    match self.anim_reset_to_vanilla(index) {
                        Ok(()) => {
                            self.anim_dirty = true;
                            self.status = "Reset animation to vanilla.".to_string();
                        }
                        Err(error) => self.status = error,
                    }
                }
            });

            ui.separator();
            ui.heading("Frames");
            let frames: Vec<(usize, usize, usize)> = self
                .char_def
                .as_ref()
                .map(|char_def| {
                    let usage =
                        anim_tools::frame_usage_optional(&char_def.animations, char_def.frames.len());
                    char_def
                        .frames
                        .iter()
                        .enumerate()
                        .filter_map(|(index, frame)| {
                            frame.as_ref().map(|frame| (index, frame.parts.len(), usage[index]))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let current_frame = self.anim_current_frame_index();
            egui::ScrollArea::vertical()
                .id_salt("sas1_res_anim_frames")
                .max_height(220.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, parts, uses) in &frames {
                        let label = format!(
                            "f{}  {} parts  {} use{}",
                            index,
                            parts,
                            uses,
                            if *uses == 1 { "" } else { "s" }
                        );
                        if ui
                            .add(
                                egui::Button::selectable(
                                    current_frame == Some(*index),
                                    label,
                                )
                                .truncate(),
                            )
                            .clicked()
                        {
                            self.anim_selected_frame = Some(*index);
                            self.anim_selected_part = None;
                            self.anim_playing = false;
                        }
                    }
                });

            let source = self
                .anim_selected_frame
                .or(current_frame)
                .filter(|index| frames.iter().any(|(frame, _, _)| frame == index));
            ui.horizontal(|ui| {
                if ui
                    .button("New frame")
                    .on_hover_text("Add a blank frame, filling the first empty slot")
                    .clicked()
                    && let Some(char_def) = self.char_def.as_mut()
                {
                    let frame = Frame { parts: Vec::new() };
                    let index = if let Some(slot) =
                        char_def.frames.iter().position(|frame| frame.is_none())
                    {
                        char_def.frames[slot] = Some(frame);
                        slot
                    } else {
                        char_def.frames.push(Some(frame));
                        char_def.frames.len() - 1
                    };
                    self.anim_selected_frame = Some(index);
                    self.anim_selected_part = None;
                    self.anim_dirty = true;
                    self.anim_invalidate_preview();
                }
                if ui
                    .add_enabled(source.is_some(), egui::Button::new("Duplicate frame"))
                    .on_hover_text("Append a copy of the selected frame")
                    .clicked()
                    && let (Some(index), Some(char_def)) =
                        (source, self.char_def.as_mut())
                    && let Some(Some(frame)) = char_def.frames.get(index)
                {
                    let clone = anim_tools::duplicate_frame(frame);
                    char_def.frames.push(Some(clone));
                    self.anim_selected_frame = Some(char_def.frames.len() - 1);
                    self.anim_dirty = true;
                    self.anim_invalidate_preview();
                }
                if ui
                    .add_enabled(source.is_some(), egui::Button::new("Insert copy"))
                    .on_hover_text(
                        "Insert a copy after this frame and remap keyframe references",
                    )
                    .clicked()
                    && let (Some(index), Some(char_def)) =
                        (source, self.char_def.as_mut())
                {
                    match anim_tools::insert_duplicate_frame_optional(
                        &mut char_def.frames,
                        &mut char_def.animations,
                        index,
                        index,
                    ) {
                        Ok(inserted) => {
                            self.anim_selected_frame = Some(inserted);
                            self.anim_dirty = true;
                            self.anim_invalidate_preview();
                        }
                        Err(error) => self.status = error,
                    }
                }
                if ui
                    .add_enabled(source.is_some(), egui::Button::new("Delete frame"))
                    .on_hover_text(
                        "Delete an unused frame. Referenced frames are protected.",
                    )
                    .clicked()
                    && let Some(index) = source
                    && let Some(char_def) = self.char_def.as_mut()
                {
                    match anim_tools::delete_frame_optional(
                        &mut char_def.frames,
                        &char_def.animations,
                        index,
                    ) {
                        Ok(()) => {
                            self.anim_selected_frame = None;
                            self.anim_selected_part = None;
                            self.anim_dirty = true;
                            self.anim_invalidate_preview();
                        }
                        Err(error) => self.status = error,
                    }
                }
            });
        }

        fn show_animations_inspector(&mut self, ui: &mut Ui) {
            let mut dirty = false;
            let mut invalidate = false;

            if let Some(char_def) = self.char_def.as_mut() {
                ui.heading("Character");
                egui::Grid::new("sas1_res_char_meta")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("path");
                        if ui.text_edit_singleline(&mut char_def.path).changed() {
                            dirty = true;
                        }
                        ui.end_row();
                        ui.label("texName");
                        if ui.text_edit_singleline(&mut char_def.tex_name).changed() {
                            dirty = true;
                            invalidate = true;
                        }
                        ui.end_row();
                        ui.label("specTex");
                        if ui
                            .add(egui::DragValue::new(&mut char_def.spec_tex))
                            .changed()
                        {
                            dirty = true;
                        }
                        ui.end_row();
                    });
            }

            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.vanilla_char_def.is_some(),
                        egui::Button::new("Revert all changes"),
                    )
                    .on_hover_text("Restore this character from the game data")
                    .clicked()
                {
                    self.char_def = self.vanilla_char_def.clone();
                    self.anim_reset_history();
                    // Mark the reverted state for the next preset save, so the working override
                    // is rewritten from the vanilla file instead of keeping the old edits.
                    self.anim_dirty = true;
                    self.anim_selected_part = None;
                    invalidate = true;
                    self.status = "Reverted character changes.".to_string();
                }
                if ui
                    .button("Reload from disk")
                    .on_hover_text("Discard changes and load the file again")
                    .clicked()
                    && let Some(index) = self.char_def_selected
                {
                    self.load_char_def(index);
                }
            });
            if !self.status.is_empty() {
                ui.colored_label(Color32::LIGHT_BLUE, &self.status);
            }

            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("sas1_res_anim_inspector_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    dirty |= self.show_keyframe_editor(ui);
                    ui.separator();
                    dirty |= self.show_part_editor(ui);
                });

            if dirty {
                self.anim_dirty = true;
            }
            if invalidate {
                self.anim_invalidate_preview();
            }
        }

        fn show_keyframe_editor(&mut self, ui: &mut Ui) -> bool {
            ui.heading("Animation");
            let Some(animation_index) = self.animation_selected else {
                ui.label("No animation selected.");
                return false;
            };
            if self
                .char_def
                .as_ref()
                .and_then(|char_def| char_def.animations.get(animation_index))
                .is_none_or(|animation| animation.is_none())
            {
                ui.label("This animation slot is empty.");
                return false;
            }

            let mut dirty = false;
            let mut invalidate = false;
            if self.anim_is_vanilla(animation_index)
                && ui
                    .button("Reset Animation to Vanilla")
                    .on_hover_text(
                        "Restore this animation's keyframes from the vanilla character def",
                    )
                    .clicked()
            {
                match self.anim_reset_to_vanilla(animation_index) {
                    Ok(()) => {
                        dirty = true;
                        invalidate = true;
                        self.status = "Reset animation to vanilla.".to_string();
                    }
                    Err(error) => self.status = error,
                }
            }

            let frame_count = self
                .char_def
                .as_ref()
                .map(|char_def| char_def.frames.len())
                .unwrap_or(0);
            let frame_entries = sas1_frame_entries(self.char_def.as_ref());
            let selected_keyframe = self.keyframe_selected;
            let mut remove_script = None;
            let mut open_frame_picker = false;

            if let Some(char_def) = self.char_def.as_mut()
                && let Some(Some(animation)) = char_def.animations.get_mut(animation_index)
            {
                if ui.text_edit_singleline(&mut animation.name).changed() {
                    dirty = true;
                }
                if let Some(keyframe_index) = selected_keyframe {
                    if let Some(keyframe) = animation.key_frames.get_mut(keyframe_index) {
                        egui::Grid::new("sas1_res_kf_fields")
                            .num_columns(2)
                            .show(ui, |ui| {
                                ui.label("frame ref");
                                let max_ref = frame_count.saturating_sub(1) as i32;
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut keyframe.frame_ref)
                                                .range(0..=max_ref.max(0)),
                                        )
                                        .changed()
                                    {
                                        dirty = true;
                                        invalidate = true;
                                    }
                                    if ui
                                        .small_button("Pick")
                                        .on_hover_text("Pick a frame")
                                        .clicked()
                                    {
                                        open_frame_picker = true;
                                    }
                                });
                                ui.end_row();
                                ui.label("duration");
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut keyframe.duration)
                                            .range(1..=100_000),
                                    )
                                    .changed()
                                {
                                    dirty = true;
                                }
                                ui.end_row();
                                ui.label("lerp");
                                if ui.checkbox(&mut keyframe.lerp, "").changed() {
                                    dirty = true;
                                }
                                ui.end_row();
                            });

                        ui.label("Scripts:");
                        for (script_index, script) in keyframe.scripts.iter_mut().enumerate() {
                            ui.push_id(("sas1_anim_script", script_index), |ui| {
                                ui.horizontal(|ui| {
                                    if script_command_editor(ui, script) {
                                        dirty = true;
                                    }
                                    if ui.small_button("x").clicked() {
                                        remove_script = Some(script_index);
                                    }
                                });
                            });
                        }
                        if remove_script.is_some() {
                            dirty = true;
                        }
                        if keyframe.scripts.len() < 255 && ui.button("Add script").clicked() {
                            keyframe.scripts.push(String::new());
                            dirty = true;
                        }
                    } else {
                        ui.label("Select a keyframe in the timeline.");
                    }
                } else {
                    ui.label("Select a keyframe in the timeline.");
                }
            }

            if let Some(script_index) = remove_script
                && let Some(Some(animation)) = self
                    .char_def
                    .as_mut()
                    .and_then(|char_def| char_def.animations.get_mut(animation_index))
                && let Some(keyframe) = animation.key_frames.get_mut(selected_keyframe.unwrap_or(0))
                && script_index < keyframe.scripts.len()
            {
                keyframe.scripts.remove(script_index);
            }
            if open_frame_picker {
                let current = selected_keyframe.and_then(|key| {
                    self.char_def
                        .as_ref()
                        .and_then(|char_def| char_def.animations.get(animation_index))
                        .and_then(|animation| animation.as_ref())
                        .and_then(|animation| animation.key_frames.get(key))
                        .map(|kf| kf.frame_ref)
                });
                self.choice_picker.open(
                    TAG_SAS1_ANIM_FRAME,
                    "Pick frame",
                    frame_entries,
                    current,
                    None,
                );
            }
            if let Some(result) = self.choice_picker.show(ui.ctx()) {
                if result.tag == TAG_SAS1_ANIM_FRAME
                    && let Some(key) = selected_keyframe
                    && let Some(keyframe) = self
                        .char_def
                        .as_mut()
                        .and_then(|char_def| char_def.animations.get_mut(animation_index))
                        .and_then(|animation| animation.as_mut())
                        .and_then(|animation| animation.key_frames.get_mut(key))
                {
                    keyframe.frame_ref = result.value;
                    dirty = true;
                    invalidate = true;
                }
            }
            if invalidate {
                self.anim_invalidate_preview();
            }
            dirty
        }

        fn show_part_editor(&mut self, ui: &mut Ui) -> bool {
            ui.heading("Frame Parts");
            let Some(frame_index) = self.anim_current_frame_index() else {
                ui.label("Select a frame to edit its parts.");
                return false;
            };
            ui.label(format!("Frame index: {}", frame_index));

            let sheet_name = self
                .char_def
                .as_ref()
                .map(|char_def| char_def.tex_name.clone())
                .unwrap_or_default();
            let cell_names: Vec<Option<String>> = self
                .sheets
                .as_ref()
                .and_then(|sheets| sheets.get(&sheet_name))
                .map(|sheet| {
                    sheet
                        .cells
                        .iter()
                        .map(|cell| cell.as_ref().map(|cell| cell.name.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let frame_info: Vec<(usize, i32, i32)> = self
                .char_def
                .as_ref()
                .and_then(|char_def| char_def.frames.get(frame_index))
                .and_then(|frame| frame.as_ref())
                .map(|frame| {
                    frame
                        .parts
                        .iter()
                        .enumerate()
                        .map(|(index, part)| (index, part.idx, part.parent))
                        .collect()
                })
                .unwrap_or_default();
            let (frame_count, previous_frame, next_frame) = self
                .char_def
                .as_ref()
                .map(|char_def| {
                    (
                        char_def.frames.len(),
                        frame_index
                            .checked_sub(1)
                            .and_then(|index| char_def.frames.get(index))
                            .and_then(|frame| frame.clone()),
                        char_def
                            .frames
                            .get(frame_index + 1)
                            .and_then(|frame| frame.clone()),
                    )
                })
                .unwrap_or((0, None, None));
            let selected_part = self.anim_selected_part;
            egui::ScrollArea::vertical()
                .id_salt("sas1_anim_part_list")
                .max_height(150.0)
                .show(ui, |ui| {
                    if ui
                        .selectable_label(selected_part.is_none(), "deselect")
                        .clicked()
                    {
                        self.anim_selected_part = None;
                    }
                    for (index, tile, parent) in &frame_info {
                        let tile_label = if *tile >= 1000 {
                            crate::anim_triggers::trigger_label(*tile)
                                .unwrap_or_else(|| format!("trigger {}", tile))
                        } else {
                            let cell_name = cell_names
                                .get(*tile as usize)
                                .and_then(|name| name.as_ref())
                                .map(|name| format!(" {}", name))
                                .unwrap_or_default();
                            format!("tile {}{}", tile, cell_name)
                        };
                        let label = format!(
                            "part {}  {}  parent {}",
                            index,
                            tile_label,
                            if *parent < 0 {
                                "-".to_string()
                            } else {
                                parent.to_string()
                            }
                        );
                        if ui
                            .selectable_label(selected_part == Some(*index), label)
                            .clicked()
                        {
                            self.anim_selected_part = Some(*index);
                        }
                    }
                });

            let vanilla_part = selected_part
                .and_then(|part_index| self.anim_vanilla_part_clone(frame_index, part_index));
            let mut dirty = false;
            let mut invalidate = false;
            let mut remove_part = false;
            let mut duplicate_part = false;
            let mut revert_part = false;
            let mut swap_up = false;
            let mut swap_down = false;
            let mut flip_part = false;
            let mut detach_part = false;
            let mut copy_previous = false;
            let mut copy_next = false;
            let mut lerp_neighbors = false;
            let mut parent_choice = None;
            let mut select_part = None;
            let mut add_part = false;
            let mut open_part_picker = false;

            if let Some(char_def) = self.char_def.as_mut()
                && let Some(Some(frame)) = char_def.frames.get_mut(frame_index)
            {
                let parts_len = frame.parts.len();
                if let Some(part_index) = selected_part
                    && let Some(part) = frame.parts.get_mut(part_index)
                {
                    let (part_changed, pick_clicked) =
                        super::part_fields(ui, part, vanilla_part.as_ref());
                    if part_changed {
                        dirty = true;
                        invalidate = true;
                    }
                    if pick_clicked {
                        open_part_picker = true;
                    }
                    parent_choice = Some(part.parent);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Duplicate").clicked() {
                            duplicate_part = true;
                        }
                        if ui.button("Remove").clicked() {
                            remove_part = true;
                        }
                        if ui
                            .add_enabled(part_index > 0, egui::Button::new("Up"))
                            .clicked()
                        {
                            swap_up = true;
                        }
                        if ui
                            .add_enabled(part_index + 1 < parts_len, egui::Button::new("Down"))
                            .clicked()
                        {
                            swap_down = true;
                        }
                        if ui.button("Flip").clicked() {
                            flip_part = true;
                        }
                        if ui.button("Detach").clicked() {
                            detach_part = true;
                        }
                        if ui
                            .add_enabled(vanilla_part.is_some(), egui::Button::new("Revert"))
                            .clicked()
                        {
                            revert_part = true;
                        }
                    });
                    let parent_label = if part.parent < 0 {
                        "none".to_string()
                    } else {
                        format!("part {}", part.parent)
                    };
                    egui::ComboBox::from_id_salt("sas1_anim_part_parent")
                        .selected_text(format!("Parent: {}", parent_label))
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(part.parent < 0, "none").clicked() {
                                parent_choice = Some(-1);
                            }
                            for (index, tile, _) in &frame_info {
                                if *index == part_index {
                                    continue;
                                }
                                if ui
                                    .selectable_label(
                                        part.parent == *index as i32,
                                        format!("part {} (tile {})", index, tile),
                                    )
                                    .clicked()
                                {
                                    parent_choice = Some(*index as i32);
                                }
                            }
                        });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                previous_frame.is_some(),
                                egui::Button::new("Fix prev"),
                            )
                            .on_hover_text(
                                "Copy this part's transform from the previous frame",
                            )
                            .clicked()
                        {
                            copy_previous = true;
                        }
                        if ui
                            .add_enabled(next_frame.is_some(), egui::Button::new("Fix next"))
                            .on_hover_text("Copy this part's transform from the next frame")
                            .clicked()
                        {
                            copy_next = true;
                        }
                        if ui
                            .add_enabled(
                                previous_frame.is_some() && next_frame.is_some(),
                                egui::Button::new("Lerp neighbors"),
                            )
                            .on_hover_text(
                                "Average this part's transform from the previous and next frames",
                            )
                            .clicked()
                        {
                            lerp_neighbors = true;
                        }
                    });
                } else {
                    ui.label("Select a part above or add a new one.");
                }

                if frame.parts.len() < anim_tools::MAX_PARTS && ui.button("Add part").clicked() {
                    add_part = true;
                }

                if let Some(part_index) = selected_part {
                    if remove_part {
                        if anim_tools::remove_part(frame, part_index).is_ok() {
                            self.anim_selected_part = None;
                            dirty = true;
                            invalidate = true;
                        }
                    } else if duplicate_part {
                        if let Some(index) = anim_tools::duplicate_part(frame, part_index) {
                            select_part = Some(index);
                            dirty = true;
                            invalidate = true;
                        }
                    } else if swap_up && part_index > 0 {
                        if anim_tools::swap_parts(frame, part_index, part_index - 1).is_ok() {
                            select_part = Some(part_index - 1);
                            dirty = true;
                            invalidate = true;
                        }
                    } else if swap_down && part_index + 1 < frame.parts.len() {
                        if anim_tools::swap_parts(frame, part_index, part_index + 1).is_ok() {
                            select_part = Some(part_index + 1);
                            dirty = true;
                            invalidate = true;
                        }
                    } else if flip_part {
                        frame.parts[part_index].flip = 1 - frame.parts[part_index].flip;
                        dirty = true;
                        invalidate = true;
                    } else if detach_part {
                        if anim_tools::set_parent(frame, part_index, None).is_ok() {
                            dirty = true;
                            invalidate = true;
                        }
                    } else if revert_part
                        && let Some(vanilla) = vanilla_part.as_ref()
                    {
                        frame.parts[part_index] = vanilla.clone();
                        dirty = true;
                        invalidate = true;
                    }
                    if let Some(parent) = parent_choice {
                        let new_parent =
                            if parent < 0 { None } else { Some(parent as usize) };
                        let current_parent = (frame.parts[part_index].parent >= 0)
                            .then_some(frame.parts[part_index].parent as usize);
                        if new_parent != current_parent
                            && anim_tools::set_parent(frame, part_index, new_parent).is_ok()
                        {
                            dirty = true;
                            invalidate = true;
                        }
                    }
                    if copy_previous
                        && let Some(source) = previous_frame.as_ref()
                        && anim_tools::copy_part_transform(frame, source, part_index)
                    {
                        dirty = true;
                        invalidate = true;
                    }
                    if copy_next
                        && let Some(source) = next_frame.as_ref()
                        && anim_tools::copy_part_transform(frame, source, part_index)
                    {
                        dirty = true;
                        invalidate = true;
                    }
                    if lerp_neighbors
                        && let (Some(previous), Some(next)) =
                            (previous_frame.as_ref(), next_frame.as_ref())
                        && anim_tools::lerp_part_with_neighbors(
                            previous,
                            frame,
                            next,
                            part_index,
                        )
                    {
                        dirty = true;
                        invalidate = true;
                    }
                }
                if add_part {
                    frame.parts.push(super::default_part());
                    select_part = Some(frame.parts.len() - 1);
                    dirty = true;
                    invalidate = true;
                }
                if let Some(index) = select_part {
                    self.anim_selected_part = Some(index);
                }
                if let Some(part_index) = self.anim_selected_part
                    && part_index >= frame.parts.len()
                {
                    self.anim_selected_part = None;
                }
                let _ = frame_count;
            }

            let bottom_pick_clicked = ui.button("Pick part tile...").clicked();
            if open_part_picker || bottom_pick_clicked {
                self.anim_part_picker_open = true;
                self.anim_part_picker_search.clear();
                self.anim_part_picker_fit = true;
            }

            if dirty || invalidate {
                self.anim_invalidate_preview();
            }
            dirty
        }

        fn show_animations_preview(&mut self, ui: &mut Ui, ctx: &egui::Context) {
            ui.horizontal(|ui| {
                if ui
                    .button(if self.anim_playing { "Pause" } else { "Play" })
                    .clicked()
                {
                    self.anim_playing = !self.anim_playing;
                }
                if ui.button("Stop").clicked() {
                    self.anim_playing = false;
                    self.keyframe_selected = Some(0);
                }
                ui.separator();
                if ui
                    .add_enabled(
                        self.anim_history.can_undo(),
                        egui::Button::new("Undo"),
                    )
                    .on_hover_text("Undo animation edit (Ctrl+Z)")
                    .clicked()
                {
                    self.anim_pending_undo = true;
                }
                if ui
                    .add_enabled(
                        self.anim_history.can_redo(),
                        egui::Button::new("Redo"),
                    )
                    .on_hover_text("Redo animation edit (Ctrl+Y or Ctrl+Shift+Z)")
                    .clicked()
                {
                    self.anim_pending_redo = true;
                }
                ui.separator();
                ui.label("Drag part:");
                for mode in [
                    AnimGizmoMode::Move,
                    AnimGizmoMode::Rotate,
                    AnimGizmoMode::Scale,
                ] {
                    ui.selectable_value(&mut self.anim_gizmo_mode, mode, mode.label());
                }
            });
            ui.separator();

            if let Some(animation_index) = self.animation_selected
                && let Some(Some(animation)) = self
                    .char_def
                    .as_ref()
                    .and_then(|char_def| char_def.animations.get(animation_index))
            {
                let keyframes: Vec<(usize, i32, i32)> = animation
                    .key_frames
                    .iter()
                    .enumerate()
                    .map(|(index, key)| (index, key.frame_ref, key.duration))
                    .collect();
                let selected_frame = self.anim_selected_frame;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Timeline:");
                    let can_add_keyframe = self
                        .char_def
                        .as_ref()
                        .is_some_and(|char_def| !char_def.frames.is_empty());
                    if ui
                        .add_enabled(
                            can_add_keyframe,
                            egui::Button::new("+ keyframe").small(),
                        )
                        .on_hover_text("Add a keyframe using the selected frame")
                        .clicked()
                        && let Some(char_def) = self.char_def.as_mut()
                        && let Some(Some(animation)) =
                            char_def.animations.get_mut(animation_index)
                    {
                        let frame_ref =
                            selected_frame.unwrap_or(0).min(char_def.frames.len() - 1)
                                as i32;
                        animation.key_frames.push(KeyFrame {
                            frame_ref,
                            duration: 4,
                            lerp: false,
                            scripts: Vec::new(),
                        });
                        self.keyframe_selected = Some(animation.key_frames.len() - 1);
                        self.anim_selected_frame = Some(frame_ref as usize);
                        self.anim_dirty = true;
                    }
                    let can_edit = self.keyframe_selected.is_some();
                    if ui
                        .add_enabled(can_edit, egui::Button::new("Duplicate").small())
                        .on_hover_text("Duplicate the selected keyframe")
                        .clicked()
                        && let (Some(char_def), Some(keyframe_index)) =
                            (self.char_def.as_mut(), self.keyframe_selected)
                        && let Some(Some(animation)) =
                            char_def.animations.get_mut(animation_index)
                        && let Some(new_index) =
                            anim_tools::duplicate_keyframe(animation, keyframe_index)
                    {
                        self.keyframe_selected = Some(new_index);
                        self.anim_dirty = true;
                    }
                    if ui
                        .add_enabled(can_edit, egui::Button::new("Delete").small())
                        .on_hover_text("Remove the selected keyframe")
                        .clicked()
                        && let (Some(char_def), Some(keyframe_index)) =
                            (self.char_def.as_mut(), self.keyframe_selected)
                        && let Some(Some(animation)) =
                            char_def.animations.get_mut(animation_index)
                        && keyframe_index < animation.key_frames.len()
                    {
                        animation.key_frames.remove(keyframe_index);
                        self.keyframe_selected = None;
                        self.anim_dirty = true;
                    }
                    if ui
                        .add_enabled(can_edit, egui::Button::new("Move left").small())
                        .clicked()
                        && let (Some(char_def), Some(keyframe_index)) =
                            (self.char_def.as_mut(), self.keyframe_selected)
                        && let Some(Some(animation)) =
                            char_def.animations.get_mut(animation_index)
                        && anim_tools::move_keyframe(
                            animation,
                            keyframe_index,
                            keyframe_index.saturating_sub(1),
                        )
                    {
                        self.keyframe_selected = Some(keyframe_index.saturating_sub(1));
                        self.anim_dirty = true;
                    }
                    if ui
                        .add_enabled(can_edit, egui::Button::new("Move right").small())
                        .clicked()
                        && let (Some(char_def), Some(keyframe_index)) =
                            (self.char_def.as_mut(), self.keyframe_selected)
                        && let Some(Some(animation)) =
                            char_def.animations.get_mut(animation_index)
                        && anim_tools::move_keyframe(animation, keyframe_index, keyframe_index + 1)
                    {
                        self.keyframe_selected = Some(keyframe_index + 1);
                        self.anim_dirty = true;
                    }
                    if ui
                        .add_enabled(
                            can_edit && selected_frame.is_some(),
                            egui::Button::new("Use frame").small(),
                        )
                        .on_hover_text("Point the selected keyframe at the selected frame")
                        .clicked()
                        && let (Some(char_def), Some(keyframe_index), Some(frame_index)) = (
                            self.char_def.as_mut(),
                            self.keyframe_selected,
                            selected_frame,
                        )
                        && let Some(Some(animation)) =
                            char_def.animations.get_mut(animation_index)
                        && frame_index < char_def.frames.len()
                        && anim_tools::replace_keyframe_frame(
                            animation,
                            keyframe_index,
                            frame_index as i32,
                        )
                    {
                        self.anim_dirty = true;
                    }
                });
                egui::ScrollArea::horizontal()
                    .id_salt("sas1_res_timeline")
                    .max_height(56.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (keyframe_index, frame_ref, duration) in &keyframes {
                                let selected = self.keyframe_selected == Some(*keyframe_index);
                                let label =
                                    format!("#{}\nf{} d{}", keyframe_index, frame_ref, duration);
                                if ui.selectable_label(selected, label).clicked() {
                                    self.keyframe_selected = Some(*keyframe_index);
                                    if *frame_ref >= 0 {
                                        self.anim_selected_frame = Some(*frame_ref as usize);
                                    }
                                    self.anim_selected_part = None;
                                    self.anim_playing = false;
                                }
                            }
                        });
                    });
            }

            ui.separator();

            match self.anim_current_frame_index() {
                Some(frame_index) => {
                    if let Some(handle) = self.anim_ensure_preview(ctx, frame_index) {
                        let available = ui.available_size();
                        let size = handle.size_vec2();
                        let scale = (available.x / size.x)
                            .min(available.y / size.y)
                            .min(4.0)
                            .max(0.1);
                        let display_size = vec2(size.x * scale, size.y * scale);
                        egui::ScrollArea::both()
                            .id_salt("sas1_res_anim_preview")
                            .show(ui, |ui| {
                                let (rect, response) =
                                    ui.allocate_exact_size(display_size, egui::Sense::click_and_drag());
                                ui.painter().image(
                                    handle.id(),
                                    rect,
                                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                if (response.clicked()
                                    || response.drag_started_by(egui::PointerButton::Primary))
                                    && let Some(pointer) = response.interact_pointer_pos()
                                {
                                    let x = (pointer.x - rect.min.x) / scale;
                                    let y = (pointer.y - rect.min.y) / scale;
                                    let keep_selected = self
                                        .anim_selected_part
                                        .filter(|part| {
                                            self.anim_part_bounds(*part).is_some_and(|bounds| {
                                                x >= bounds.min_x
                                                    && x <= bounds.max_x
                                                    && y >= bounds.min_y
                                                    && y <= bounds.max_y
                                            })
                                        });
                                    self.anim_selected_part =
                                        keep_selected.or_else(|| self.anim_part_at_canvas(x, y));
                                    self.anim_playing = false;
                                }
                                if response.dragged_by(egui::PointerButton::Primary)
                                    && let Some(part_index) = self.anim_selected_part
                                {
                                    let delta = ui.input(|input| input.pointer.delta());
                                    let dx = delta.x / scale;
                                    let dy = delta.y / scale;
                                    let shift = ui.input(|input| input.modifiers.shift);
                                    if let Some(Some(frame)) = self
                                        .char_def
                                        .as_mut()
                                        .and_then(|char_def| char_def.frames.get_mut(frame_index))
                                    {
                                        let result = match self.anim_gizmo_mode {
                                            AnimGizmoMode::Move => anim_tools::move_part(
                                                frame,
                                                part_index,
                                                dx,
                                                dy,
                                            ),
                                            AnimGizmoMode::Rotate => anim_tools::rotate_part(
                                                frame,
                                                part_index,
                                                dx * if shift { 0.005 } else { 0.02 },
                                            ),
                                            AnimGizmoMode::Scale => {
                                                let sx = (1.0 + dx * 0.01).clamp(0.05, 20.0);
                                                let sy = (1.0 + dy * 0.01).clamp(0.05, 20.0);
                                                if shift {
                                                    anim_tools::scale_part(
                                                        frame,
                                                        part_index,
                                                        sx,
                                                        sx,
                                                    )
                                                } else {
                                                    anim_tools::scale_part(
                                                        frame,
                                                        part_index,
                                                        sx,
                                                        sy,
                                                    )
                                                }
                                            }
                                        };
                                        if result.is_ok() {
                                            self.anim_dirty = true;
                                            self.anim_invalidate_preview();
                                        }
                                    }
                                }
                                if let Some(part_index) = self.anim_selected_part
                                    && let Some(bounds) = self.anim_part_bounds(part_index)
                                {
                                    let to_screen = |x: f32, y: f32| {
                                        Pos2::new(rect.min.x + x * scale, rect.min.y + y * scale)
                                    };
                                    let box_rect = Rect::from_min_max(
                                        to_screen(bounds.min_x, bounds.min_y),
                                        to_screen(bounds.max_x, bounds.max_y),
                                    );
                                    ui.painter().rect_filled(
                                        box_rect,
                                        0.0,
                                        Color32::from_rgba_unmultiplied(60, 200, 255, 30),
                                    );
                                    ui.painter().rect_stroke(
                                        box_rect,
                                        0.0,
                                        Stroke::new(1.5_f32, Color32::from_rgb(60, 200, 255)),
                                        egui::StrokeKind::Middle,
                                    );
                                    let center = to_screen(bounds.center_x, bounds.center_y);
                                    let arm = 6.0_f32.max(4.0 * scale);
                                    let color = Color32::from_rgb(255, 220, 80);
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(center.x - arm, center.y),
                                            Pos2::new(center.x + arm, center.y),
                                        ],
                                        Stroke::new(1.5_f32, color),
                                    );
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(center.x, center.y - arm),
                                            Pos2::new(center.x, center.y + arm),
                                        ],
                                        Stroke::new(1.5_f32, color),
                                    );
                                    ui.painter().circle_stroke(
                                        center,
                                        3.0_f32.max(2.0 * scale),
                                        Stroke::new(1.5_f32, color),
                                    );
                                }
                            });
                    } else {
                        ui.colored_label(
                            Color32::YELLOW,
                            "Preview unavailable (missing sheet or cell data).",
                        );
                    }
                }
                None => {
                    ui.label("Select a keyframe with a valid frame reference to preview.");
                }
            }
        }

        fn load_char_def(&mut self, index: usize) {
            if self.anim_dirty
                && let Err(error) = self.flush_char_def_to_working()
            {
                self.status = error;
                return;
            }
            let Some(root) = &self.root else {
                return;
            };
            let Some(name) = self.char_defs.get(index).cloned() else {
                return;
            };
            let path = crate::sas1_resalinated::char_def_load_path(root, &name, self.classic);
            let vanilla_path =
                crate::sas1_resalinated::char_def_game_path(root, &name, self.classic);
            match Sas1CharDef::load(&path) {
                Ok(mut char_def) => {
                    char_def.name = name;
                    self.vanilla_char_def = Sas1CharDef::load(&vanilla_path).ok();
                    self.char_def = Some(char_def);
                    self.anim_reset_history();
                    self.char_def_path = Some(path);
                    self.char_def_selected = Some(index);
                    self.animation_selected = Some(0);
                    self.keyframe_selected = Some(0);
                    self.anim_selected_frame = None;
                    self.anim_selected_part = None;
                    self.anim_playing = false;
                    self.anim_dirty = false;
                    self.anim_invalidate_preview();
                    self.status =
                        format!("Loaded {}", self.char_def_path.as_ref().unwrap().display());
                }
                Err(error) => self.status = error.to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::char_def::{CharDef, Frame};
    use sas_parser::sas1::char_def::Sas1CharDef;

    #[test]
    fn picker_cell_hit_prefers_topmost_and_ignores_empty_cells() {
        let cells = vec![
            PartPickerCell {
                index: 1,
                label: String::new(),
                rect: (0, 0, 10, 10),
            },
            PartPickerCell {
                index: 2,
                label: String::new(),
                rect: (5, 5, 10, 10),
            },
            PartPickerCell {
                index: 3,
                label: String::new(),
                rect: (20, 20, 0, 0),
            },
        ];
        assert_eq!(part_picker_cell_at(&cells, egui::vec2(1.0, 1.0)), Some(1));
        assert_eq!(part_picker_cell_at(&cells, egui::vec2(6.0, 6.0)), Some(2));
        assert_eq!(
            part_picker_cell_at(&cells, egui::vec2(20.0, 20.0)),
            None
        );
        assert_eq!(
            part_picker_cell_at(&cells, egui::vec2(15.0, 15.0)),
            None
        );
    }

    #[test]
    fn frame_choice_entries_show_part_counts_and_skip_absent_sas1_frames() {
        let sas1 = Sas1CharDef {
            frames: vec![
                Some(Frame {
                    parts: vec![Part::default()],
                }),
                None,
                Some(Frame {
                    parts: vec![Part::default(), Part::default()],
                }),
            ],
            ..Default::default()
        };
        let entries = sas1_frame_entries(Some(&sas1));
        assert_eq!(
            entries.iter().map(|entry| entry.value).collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert_eq!(entries[0].detail, "1 part");
        assert_eq!(entries[1].detail, "2 parts");

        let sas2 = CharDef {
            name: String::new(),
            path: String::new(),
            tex_name: String::new(),
            spec_tex: 0,
            animations: Vec::new(),
            frames: vec![Frame { parts: Vec::new() }],
        };
        let entries = sas2_frame_entries(Some(&sas2));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, 0);
        assert_eq!(entries[0].detail, "0 parts");
    }
}
