//! Language table and JSON exchange windows of the SaS2 skill tree tab.

use crate::skilltree::SKILLTREE_LANGUAGE_NAMES;
use crate::skilltree_sas2::SkillTreeSas2Editor;
use crate::tabs::skilltree_sas2::ensure_language_vectors;
use eframe::egui;
use egui::Ui;

impl SkillTreeSas2Editor {
    pub(crate) fn show_localization_windows(&mut self, ctx: &egui::Context) {
        let mut open = self.localization.json_open;
        egui::Window::new("Skill tree localization JSON (SaS2)")
            .open(&mut open)
            .default_width(560.0)
            .default_height(460.0)
            .show(ctx, |ui| self.show_localization_json(ui));
        self.localization.json_open = open;

        let mut open = self.localization.table_open;
        egui::Window::new("Skill tree localization table (SaS2)")
            .open(&mut open)
            .default_width(980.0)
            .default_height(520.0)
            .resizable(true)
            .show(ctx, |ui| self.show_localization_table(ui));
        self.localization.table_open = open;
    }

    fn show_localization_json(&mut self, ui: &mut Ui) {
        ui.small(
            "Every node has index, name, titles, descriptions and base_descriptions for all 13 languages.\nImport matches by unique node name, or by index and name for duplicate names.\nEmpty text vectors keep the existing text.",
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Export current tree").clicked() {
                match self.export_localization() {
                    Ok(text) => {
                        self.localization.text = text;
                        self.status = "Exported localization to the text box.".to_string();
                    }
                    Err(error) => self.status = error,
                }
            }
            let filled = !self.localization.text.trim().is_empty();
            if ui.add_enabled(filled, egui::Button::new("Copy")).clicked() {
                ui.ctx().copy_text(self.localization.text.clone());
                self.status = "Copied localization JSON.".to_string();
            }
            if ui
                .add_enabled(filled, egui::Button::new("Apply to tree"))
                .clicked()
            {
                let text = self.localization.text.clone();
                self.import_localization(&text);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("File:");
            ui.add(
                egui::TextEdit::singleline(&mut self.localization.path)
                    .desired_width(260.0)
                    .hint_text("path to a localization .json file"),
            );
            let path = self.localization.path.trim().to_string();
            let filled = !self.localization.text.trim().is_empty();
            if ui
                .add_enabled(!path.is_empty() && filled, egui::Button::new("Save file"))
                .clicked()
            {
                self.status = match std::fs::write(&path, &self.localization.text) {
                    Ok(()) => format!("Saved localization JSON to {path}."),
                    Err(error) => format!("Failed to save localization JSON: {error}"),
                };
            }
            if ui
                .add_enabled(!path.is_empty(), egui::Button::new("Load file"))
                .clicked()
            {
                match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        self.localization.text = text;
                        self.status = format!(
                            "Loaded localization JSON from {path}; press Apply to tree."
                        );
                    }
                    Err(error) => {
                        self.status = format!("Failed to load localization JSON: {error}");
                    }
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("sas2_skilltree_loc_json_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.localization.text)
                        .code_editor()
                        .desired_rows(16)
                        .desired_width(f32::INFINITY),
                );
            });
    }

    fn show_localization_table(&mut self, ui: &mut Ui) {
        let selected = self.selected_node;
        let Some((index, node)) = selected.and_then(|index| {
            let node = self.catalog.as_mut()?.nodes.get_mut(index)?;
            Some((index, node))
        }) else {
            ui.label("Select a node on the canvas or in the list.");
            return;
        };
        ui.label(format!("Node {index}: {}", node.name));
        ensure_language_vectors(node);
        let mut dirty = false;
        egui::ScrollArea::both()
            .id_salt("sas2_skilltree_loc_table_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("sas2_skilltree_loc_table")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong("language");
                        ui.strong("title");
                        ui.strong("description");
                        ui.strong("base description");
                        ui.end_row();
                        for (lang, name) in SKILLTREE_LANGUAGE_NAMES.iter().enumerate() {
                            ui.label(*name);
                            dirty |= ui
                                .add_sized(
                                    [170.0, 20.0],
                                    egui::TextEdit::singleline(&mut node.titles[lang]),
                                )
                                .changed();
                            dirty |= ui
                                .add_sized(
                                    [300.0, 48.0],
                                    egui::TextEdit::multiline(&mut node.descriptions[lang]),
                                )
                                .changed();
                            dirty |= ui
                                .add_sized(
                                    [220.0, 48.0],
                                    egui::TextEdit::multiline(&mut node.base_descriptions[lang]),
                                )
                                .changed();
                            ui.end_row();
                        }
                    });
            });
        self.dirty |= dirty;
    }
}
