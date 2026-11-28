use eframe::egui;
use egui::{Rect, Ui};
use std::collections::HashSet;

pub use sas_ui::grid::{CLICK_DIST, GridSel, MIN_BOX_SIZE, grid_scroll_source, paint_sel_outline};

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

/// Paint a small badge with `text` in a corner of `rect`.
/// `corner`: 0 = bottom-right, 1 = bottom-left, 2 = top-right, 3 = top-left.
/// `icon` draws an atlas cell (texture id and uv rect) at the left of the text.
pub fn paint_badge(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    corner: u8,
    text_color: egui::Color32,
    icon: Option<(egui::TextureId, Rect)>,
) -> Rect {
    if text.is_empty() && icon.is_none() {
        return rect;
    }
    let font_size = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| f.size)
        .unwrap_or(13.0)
        * 0.8;
    let font = egui::FontId::proportional(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, text_color);
    let pad = 2.0;
    let icon_h = galley.size().y.max(8.0);
    let icon_w = if icon.is_some() { icon_h + 2.0 } else { 0.0 };
    let badge_size = galley.size() + egui::vec2(pad * 2.0 + icon_w, pad);
    let badge_rect = match corner {
        0 => Rect::from_min_max(
            egui::pos2(rect.max.x - badge_size.x, rect.max.y - badge_size.y),
            rect.max,
        ),
        1 => Rect::from_min_max(
            egui::pos2(rect.min.x, rect.max.y - badge_size.y),
            egui::pos2(rect.min.x + badge_size.x, rect.max.y),
        ),
        2 => Rect::from_min_max(
            egui::pos2(rect.max.x - badge_size.x, rect.min.y),
            egui::pos2(rect.max.x, rect.min.y + badge_size.y),
        ),
        _ => Rect::from_min_size(rect.min, badge_size),
    };
    let painter = ui.painter();
    painter.rect_filled(badge_rect, 3.0, egui::Color32::from_black_alpha(180));
    painter.rect_stroke(
        badge_rect,
        3.0,
        egui::Stroke::new(1.0_f32, egui::Color32::from_gray(120)),
        egui::StrokeKind::Inside,
    );
    if let Some((texture_id, uv)) = icon {
        let icon_rect = Rect::from_min_size(
            egui::pos2(badge_rect.min.x + pad, badge_rect.center().y - icon_h * 0.5),
            egui::vec2(icon_h, icon_h),
        );
        painter.image(texture_id, icon_rect, uv, egui::Color32::WHITE);
    }
    painter.galley(
        egui::pos2(
            badge_rect.min.x + pad + icon_w,
            badge_rect.min.y + pad * 0.5,
        ),
        galley,
        text_color,
    );
    badge_rect
}

/// Paint the upgrade level badge in the bottom-right corner of the icon rect.
pub fn paint_upgrade_badge(ui: &egui::Ui, rect: Rect, style: UpgradeStyle, level: i32) {
    if style == UpgradeStyle::Off || level <= 0 {
        return;
    }
    paint_badge(
        ui,
        rect,
        &upgrade_label(style, level),
        0,
        egui::Color32::WHITE,
        None,
    );
}

/// Paint the artifact seed badge in the bottom-left corner of the icon rect.
pub fn paint_seed_badge(ui: &egui::Ui, rect: Rect, style: UpgradeStyle, seed: i32) {
    if style == UpgradeStyle::Off {
        return;
    }
    paint_badge(ui, rect, &seed.to_string(), 1, egui::Color32::WHITE, None);
}

/// Same as `paint_sel_outline` with an explicit color, so a tile can show two states at once
/// (e.g. enabled in the game plus selected in the UI).
pub fn paint_outline_colored(ui: &egui::Ui, rect: Rect, color: Option<egui::Color32>) {
    if let Some(color) = color {
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(2.0_f32, color),
            egui::StrokeKind::Inside,
        );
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
