//! Tells the user about a newer Resalinated. GitHub is only asked when the user allowed it.

use super::ResalinatedApp;
use crate::update;
use eframe::egui;
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub struct Updates {
    /// Set once the check was started, so GitHub is asked at most once per start.
    answer: Option<Receiver<String>>,
    /// A newer version that can be downloaded.
    newer: Option<String>,
}

impl ResalinatedApp {
    pub(super) fn check_for_updates(&mut self, ctx: &egui::Context) {
        // One question at a time, the game picker comes first.
        if self.config.check_updates.is_none() && self.startup_picker.is_none() {
            self.ask_about_updates(ctx);
        }
        if self.config.check_updates == Some(true) && self.updates.answer.is_none() {
            self.updates.answer = Some(update::check(ctx.clone()));
        }
        if let Some(version) = self.updates.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
            self.updates.newer = Some(version);
        }
    }

    /// Asked when the editor opens, until there is an answer.
    fn ask_about_updates(&mut self, ctx: &egui::Context) {
        let mut answer = None;
        egui::Modal::new(egui::Id::new("ask_about_updates")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Check for updates?");
            ui.label("Resalinated can check for a newer version every time it starts. This makes 1 call to GitHub per start.");
            ui.label("You can change this in Settings -> Configure.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Check on start").clicked() {
                    answer = Some(true);
                }
                if ui.button("Don't check").clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_some() {
            self.config.check_updates = answer;
            self.config.save(self.edition);
        }
    }

    pub(super) fn update_setting(&mut self, ui: &mut egui::Ui) {
        ui.heading("Updates");
        let mut allowed = self.config.check_updates == Some(true);
        if ui
            .checkbox(&mut allowed, "Check for updates on start")
            .on_hover_text("Makes 1 call to GitHub per start")
            .changed()
        {
            self.config.check_updates = Some(allowed);
            self.config_save_timer = 0.1;
        }
    }

    pub(super) fn update_button(&mut self, ui: &mut egui::Ui) {
        if let Some(version) = &self.updates.newer
            && ui
                .button(
                    egui::RichText::new(format!("Get Resalinated {version}"))
                        .color(ui.visuals().hyperlink_color),
                )
                .on_hover_text("There is a new version. It brings its own mods and updates them in your games.")
                .clicked()
            && let Err(error) = open::that(update::PAGE)
        {
            self.error_message = Some(format!("Could not open {}: {error}", update::PAGE));
        }
    }
}
