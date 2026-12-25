//! The Game Paths menu, switching games and the startup game picker.

use super::ResalinatedApp;
use eframe::egui;
use rfd::FileDialog;
use sas_parser::{Edition, Game, detect_game_folder};
use std::path::PathBuf;

/// The edition that starts on `game`.
pub fn edition_for(game: Game) -> Edition {
    match game {
        Game::Sas1 => Edition::Sas1,
        Game::Sas2 => Edition::Sas2,
    }
}

pub fn window_title(edition: Edition) -> String {
    format!(
        "{} Resalinated (v{})",
        edition.short_label(),
        env!("CARGO_PKG_VERSION")
    )
}

fn other_game(game: Game) -> Game {
    match game {
        Game::Sas1 => Game::Sas2,
        Game::Sas2 => Game::Sas1,
    }
}

impl ResalinatedApp {
    fn current_game(&self) -> Game {
        self.active_game.unwrap_or(self.edition.default_game())
    }

    pub(super) fn game_paths_menu(&mut self, ui: &mut egui::Ui) {
        for (game, label) in [
            (Game::Sas2, "Set Salt and Sacrifice Path"),
            (Game::Sas1, "Set Salt and Sanctuary Path"),
        ] {
            let path = self.config.game_path(game).map(PathBuf::as_path);
            if sas_ui::path_menu_entry(ui, label, path) {
                ui.close();
                if let Some(folder) = FileDialog::new().pick_folder() {
                    self.set_path_for(game, folder);
                }
            }
        }
        if ui
            .add_enabled(
                crate::steam::games_missing(&self.config),
                egui::Button::new("Find Games"),
            )
            .on_hover_text("Look for the games in your Steam libraries.\nFolders that already work are kept.")
            .on_disabled_hover_text("Both games are already set.")
            .clicked()
        {
            self.find_games(crate::steam::find_games());
            ui.close();
        }
        ui.separator();
        let target = other_game(self.current_game());
        let name = match target {
            Game::Sas1 => "Sanctuary",
            Game::Sas2 => "Sacrifice",
        };
        if ui.button(format!("Switch to {name}")).clicked() {
            self.pending_game_switch = Some(target);
            ui.close();
        }
        if ui
            .checkbox(
                &mut self.config.pick_game_on_startup,
                "Pick game on startup",
            )
            .changed()
        {
            if self.config.pick_game_on_startup {
                self.config.startup_game = None;
            }
            self.config_save_timer = 0.1;
        }
    }

    /// Use the found folders for games without a working one and load the open game if it was one of them.
    pub fn find_games(&mut self, found: Vec<(Game, PathBuf)>) {
        let game = self.current_game();
        let filled = crate::steam::fill_missing(&mut self.config, found);
        self.error_message = None;
        if filled.contains(&game) {
            if let Some(folder) = self.config.game_path(game).cloned() {
                self.set_game_path(folder);
            }
        } else if !filled.is_empty() {
            self.config_save_timer = 0.1;
        }
        if !crate::steam::has_game(&self.config, game) {
            self.error_message = Some(format!(
                "{} was not found in your Steam libraries. Choose its folder with Set Game Folder.",
                game.label()
            ));
        }
    }

    /// Store a game folder. Only the open game is reloaded, so the other one can be set without switching.
    pub fn set_path_for(&mut self, game: Game, folder: PathBuf) {
        if detect_game_folder(&folder) != Some(game) {
            self.error_message = Some(format!(
                "This folder is not a {} game folder.",
                game.label()
            ));
            return;
        }
        self.error_message = None;
        if self.current_game() == game {
            self.set_game_path(folder);
        } else {
            self.config.set_game_path(game, folder);
            self.config_save_timer = 0.1;
        }
    }

    /// Rebuild the app for `game`, so no catalog, preset or editor state carries over.
    pub fn switch_game(&mut self, ctx: &egui::Context, game: Game) {
        let config = std::mem::take(&mut self.config);
        config.save(self.edition);
        let error = self.error_message.take();
        let import = self.pending_import.take();
        let edition = edition_for(game);
        // GitHub is only asked once per start, so the answer is kept.
        let old = std::mem::replace(self, Self::with_config(config, edition));
        self.updates = old.updates;
        self.pending_import = import;
        if self.error_message.is_none() {
            self.error_message = error;
        }
        ctx.memory_mut(|memory| memory.data.clear());
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title(edition)));
    }

    /// Answer the startup picker.
    pub fn pick_startup_game(&mut self, ctx: &egui::Context, game: Game, remember: bool) {
        self.startup_picker = None;
        if remember {
            self.config.startup_game =
                Some(crate::config::ResalinatedConfig::game_folder(game).into());
            self.config.pick_game_on_startup = false;
            self.config.save(self.edition);
        }
        if game != self.current_game() {
            self.switch_game(ctx, game);
        }
        if let Some(path) = self.pending_import.take() {
            crate::run_startup_import(self, &path);
        }
    }

    pub(super) fn show_game_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(mut remember) = self.startup_picker {
            let mut picked = None;
            egui::Modal::new(egui::Id::new("startup_game_picker")).show(ctx, |ui| {
                ui.heading("Which game do you want to edit?");
                ui.checkbox(&mut remember, "Remember");
                ui.horizontal_wrapped(|ui| {
                    for game in [Game::Sas2, Game::Sas1] {
                        if ui.button(game.label()).clicked() {
                            picked = Some(game);
                        }
                    }
                });
            });
            self.startup_picker = Some(remember);
            if let Some(game) = picked {
                self.pick_startup_game(ctx, game, remember);
            }
        }

        let Some(target) = self.pending_game_switch else {
            return;
        };
        let mut answer = None;
        egui::Modal::new(egui::Id::new("switch_game_modal")).show(ctx, |ui| {
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                answer = Some(false);
            }
            ui.heading(format!("Switch to {}?", target.label()));
            ui.label("Unsaved changes will be lost.");
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
                if ui.button("Switch").clicked() {
                    answer = Some(true);
                }
            });
        });
        match answer {
            Some(true) => self.switch_game(ctx, target),
            Some(false) => self.pending_game_switch = None,
            None => {}
        }
    }
}
