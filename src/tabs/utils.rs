use eframe::epaint::Color32;
use egui::Ui;
use sas_parser::Game;

pub(crate) const CHANGED_COLOR: Color32 = Color32::from_rgb(200, 160, 0);

fn manager_request() -> egui::Id {
    egui::Id::new("go_to_manager")
}

/// Say why a tab is empty, with a button that opens Manager.
pub fn not_loaded(ui: &mut Ui, reason: &str) {
    ui.label(reason);
    if ui.button("Go to Manager").clicked() {
        ui.data_mut(|data| data.insert_temp(manager_request(), true));
    }
}

/// True once after the button of `not_loaded` was clicked.
pub fn take_manager_request(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| data.remove_temp::<bool>(manager_request()))
        .unwrap_or(false)
}

/// Full name of a data language slot. SaS1 has Turkish at slot 12; SaS2 leaves 12 and later unused.
pub fn language_name(game: Game, index: usize) -> String {
    const NAMES: [&str; 12] = [
        "English",
        "French",
        "Italian",
        "German",
        "Spanish",
        "Portuguese",
        "Japanese",
        "Chinese (Simplified)",
        "Korean",
        "Russian",
        "Polish",
        "Chinese (Traditional)",
    ];
    if let Some(name) = NAMES.get(index) {
        return (*name).to_string();
    }
    match (game, index) {
        (Game::Sas1, 12) => "Turkish".to_string(),
        _ => format!("Unused {index}"),
    }
}

/// Short label used in the compact language selector.
pub fn language_short(game: Game, index: usize) -> String {
    const SHORT: [&str; 12] = [
        "EN", "FR", "IT", "DE", "ES", "PT", "JP", "ZH-CN", "KO", "RU", "PL", "ZH-TW",
    ];
    if let Some(label) = SHORT.get(index) {
        return (*label).to_string();
    }
    match (game, index) {
        (Game::Sas1, 12) => "TR".to_string(),
        _ => format!("U{index}"),
    }
}

/// Language slots to show in the selector. Unused SaS2 slots are hidden unless requested.
pub fn language_indices(game: Game, show_unused: bool, total_slots: usize) -> Vec<usize> {
    let named = match game {
        Game::Sas1 => 13,
        Game::Sas2 => 12,
    };
    if show_unused {
        (0..total_slots).collect()
    } else {
        (0..named.min(total_slots)).collect()
    }
}

/// Helper to draw a labeled horizontal row with change-tracking color.
pub(crate) fn field_row(ui: &mut Ui, label: &str, changed: bool, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        if changed {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        content(ui);
    });
}
