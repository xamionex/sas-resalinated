use eframe::egui;
use egui::Ui;
use std::collections::HashSet;

pub use sas_ui::grid::{CLICK_DIST, GridSel, MIN_BOX_SIZE, grid_scroll_source};

/// How item upgrade levels are shown on grid icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum UpgradeStyle {
    /// No upgrade indicator.
    #[default]
    Off,
    /// Arabic digits (0-10).
    Digits,
    /// Roman numerals (I, II, ... X).
    Roman,
}

/// Format an upgrade level per the given style ("" when off).
pub fn upgrade_label(style: UpgradeStyle, level: i32) -> String {
    match style {
        UpgradeStyle::Off => String::new(),
        UpgradeStyle::Digits => level.to_string(),
        UpgradeStyle::Roman => {
            const ROMAN: [&str; 11] = [
                "0", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X",
            ];
            ROMAN
                .get(level.clamp(0, 10) as usize)
                .copied()
                .unwrap_or("")
                .to_string()
        }
    }
}

/// Render a set of category checkboxes for the "Remove all by type" pickers.
/// Up to 9 categories render as a vertical list, more than 9 render in a 3-column grid inside a bounded scroll area, so the window never grows past the screen and stays closable.
pub fn category_checkboxes(ui: &mut Ui, cats: &[String], checked: &mut HashSet<String>) {
    if cats.len() > 9 {
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                egui::Grid::new("remove_all_cats")
                    .spacing([16.0, 4.0])
                    .num_columns(3)
                    .show(ui, |ui| {
                        for (i, cat) in cats.iter().enumerate() {
                            let mut c = checked.contains(cat);
                            if ui.checkbox(&mut c, cat).changed() {
                                if c {
                                    checked.insert(cat.clone());
                                } else {
                                    checked.remove(cat);
                                }
                            }
                            if (i + 1) % 3 == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
    } else {
        for cat in cats {
            let mut c = checked.contains(cat);
            if ui.checkbox(&mut c, cat).changed() {
                if c {
                    checked.insert(cat.clone());
                } else {
                    checked.remove(cat);
                }
            }
        }
    }
}

/// Shared multi-selection help text shown by the "Mouse usage help" button.
pub const MULTISEL_HELP: &str = "Multi-select:\n\
    \u{2022} Left click: select an item\n\
    \u{2022} Ctrl + click: toggle an item in/out of the selection\n\
    \u{2022} Shift + click: select the range between the last click and the item (replaces the selection)\n\
    \u{2022} Shift + Ctrl + click: add the range to the selection\n\
    \u{2022} Shift + hold and drag: draw a selection box over the items to select\n\
    \u{2022} Shift + Ctrl + hold and drag: add the boxed items to the selection\n\
    \u{2022} Hold left click and drag: move the view\n\
    \n\
    Selected items are edited together.";

/// Draw a "Mouse usage help" button that opens a popup with the shared help text plus any tab-specific lines.
/// Call it in the tab header row.
pub fn mouse_help_button(ui: &mut Ui, extra_lines: &[&str]) {
    let mut open = false;
    ui.menu_button("Mouse usage help", |ui| {
        open = true;
        ui.label(egui::RichText::new(MULTISEL_HELP).weak());
        for line in extra_lines {
            ui.separator();
            ui.label(egui::RichText::new(*line).weak());
        }
    });
    let _ = open;
}

/// A help button for the shop grid indicator overlays.
pub fn indicators_help_button(ui: &mut Ui) {
    ui.menu_button("Indicators help", |ui| {
        ui.label(
            egui::RichText::new(
                "Top-left: the number of shops that sell this item.\n\
                 Bottom-right: the buy cost. A token icon means the item costs that token instead of silver.",
            )
            .weak(),
        );
    });
}
