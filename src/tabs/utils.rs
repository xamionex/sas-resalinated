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

/// Room the side panels leave for the list between them.
pub(crate) const MIN_LIST_WIDTH: f32 = 200.0;
const MIN_PANEL_WIDTH: f32 = 250.0;

/// The left panel of a tab with a list in the middle. `saved` is the stored width, 0 when there is none.
pub(crate) fn left_panel(id: &'static str, ui: &Ui, saved: f32) -> egui::Panel {
    let max = (ui.available_width() * 0.4).max(MIN_PANEL_WIDTH);
    egui::Panel::left(id)
        .resizable(true)
        .default_size(if saved > 0.0 { saved } else { 320.0 })
        .size_range(MIN_PANEL_WIDTH..=max)
}

/// The right panel of the same tab. Call it after the left one was shown.
pub(crate) fn right_panel(id: &'static str, ui: &Ui, saved: f32) -> egui::Panel {
    let max = (ui.available_width() - MIN_LIST_WIDTH).max(MIN_PANEL_WIDTH);
    egui::Panel::right(id)
        .resizable(true)
        .default_size(if saved > 0.0 { saved } else { ui.available_width() * 0.47 })
        .size_range(MIN_PANEL_WIDTH..=max)
}

/// Store the width of a panel after the user resized it. True when it changed.
pub(crate) fn store_width(panel: &egui::Response, saved: &mut f32) -> bool {
    let width = panel.rect.width();
    let changed = (width - *saved).abs() > 0.1;
    if changed {
        *saved = width;
    }
    changed
}

/// Rows a list in a sidebar shows before it scrolls.
const LIST_ROWS: f32 = 10.0;

/// A list inside a scrolling sidebar, like the fields or flags.
/// Without the minimum height, egui shrinks it to about 3 rows when the sidebar is full.
pub(crate) fn row_list(ui: &Ui) -> egui::ScrollArea {
    let spacing = ui.spacing();
    let text = ui.text_style_height(&egui::TextStyle::Body) + 2.0 * spacing.button_padding.y;
    let height = LIST_ROWS * (text.max(spacing.interact_size.y) + spacing.item_spacing.y);
    egui::ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height)
}

/// Helper to draw a labeled horizontal row with change-tracking color.
pub(crate) fn field_row(ui: &mut Ui, label: &str, changed: bool, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| field_row_content(ui, label, changed, content));
}

/// A `field_row` that continues on the next line when the panel is too narrow.
pub(crate) fn field_row_wrapped(ui: &mut Ui, label: &str, changed: bool, content: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| field_row_content(ui, label, changed, content));
}

fn field_row_content(ui: &mut Ui, label: &str, changed: bool, content: impl FnOnce(&mut Ui)) {
    if changed {
        ui.colored_label(CHANGED_COLOR, label);
    } else {
        ui.label(label);
    }
    content(ui);
}
