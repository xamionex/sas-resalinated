//! Shows whether the loader mod of the open game is installed, and installs or updates it.

use super::ResalinatedApp;
use crate::mods::{self, ModState};
use eframe::egui;
use sas_parser::Game;
use std::time::{Duration, Instant};

/// How often to look whether BepInEx or the mod changed in the meantime.
const CHECK_EVERY: Duration = Duration::from_secs(2);

impl ResalinatedApp {
    /// Update old mods in both games. A missing mod is only installed when the user asks for it.
    pub fn update_old_mods(&mut self) {
        for game in [Game::Sas1, Game::Sas2] {
            let Some(folder) = self.config.game_path(game).cloned() else {
                continue;
            };
            if mods::state(&folder, game) == ModState::Old {
                self.install_mod(game);
            }
        }
    }

    pub fn install_mod(&mut self, game: Game) {
        let Some(folder) = self.config.game_path(game) else {
            return;
        };
        match mods::install(folder, game) {
            Ok(()) => self.mod_notes.push(format!(
                "Installed {} {}. If the game is running, restart it.",
                mods::mod_name(game),
                mods::VERSION
            )),
            Err(error) => self.error_message = Some(error),
        }
        self.mod_check = None;
    }

    fn mod_state(&mut self, game: Game) -> ModState {
        if let Some((checked, state)) = self.mod_check
            && checked.elapsed() < CHECK_EVERY
        {
            return state;
        }
        let state = self
            .config
            .game_path(game)
            .map(|folder| mods::state(folder, game))
            .unwrap_or_default();
        self.mod_check = Some((Instant::now(), state));
        state
    }

    pub(super) fn show_mod_status(&mut self, ui: &mut egui::Ui, game: Game) {
        let name = mods::mod_name(game);
        let state = self.mod_state(game);
        let text = match state {
            ModState::Ready => None,
            ModState::NoBepInEx => {
                Some(format!("{} needs BepInEx to load your presets.", game.label()))
            }
            ModState::Missing => Some(format!(
                "{name} is not installed, so the game can't load your presets."
            )),
            ModState::Old => Some(format!("{name} is old.")),
            ModState::Newer => Some(format!(
                "{name} is newer than this editor. Update Resalinated."
            )),
        };
        if let Some(text) = text {
            ui.horizontal(|ui| {
                ui.colored_label(egui::Color32::YELLOW, text);
                match state {
                    ModState::NoBepInEx => {
                        let page = mods::bepinex_page(game);
                        if ui
                            .button("Get BepInEx")
                            .on_hover_text(format!("Opens {page}"))
                            .clicked()
                            && let Err(error) = open::that(page)
                        {
                            self.error_message = Some(format!("Could not open {page}: {error}"));
                        }
                    }
                    ModState::Missing if ui.button("Install mod").clicked() => {
                        self.install_mod(game)
                    }
                    ModState::Old if ui.button("Update mod").clicked() => self.install_mod(game),
                    _ => {}
                }
            });
        }
        if !self.mod_notes.is_empty() {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    for note in &self.mod_notes {
                        ui.colored_label(egui::Color32::GREEN, note);
                    }
                });
                if ui.button("OK").clicked() {
                    self.mod_notes.clear();
                }
            });
        }
    }
}
