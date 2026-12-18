//! The Configure window.

use super::ResalinatedApp;
use crate::config::{
    NodeEditorTheme, default_category_font_size, default_drag_sensitivity, default_grid_font_size,
    default_item_icon_size, default_sidebar_font_size, default_tabs_font_size,
};
use eframe::egui;
use rfd::FileDialog;

const WINDOW_WIDTH: f32 = 420.0;
/// Room left for the title bar, the tab row and the window margins.
const WINDOW_CHROME_HEIGHT: f32 = 110.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Display,
    Editing,
}

impl SettingsTab {
    const ALL: [(SettingsTab, &'static str); 3] = [
        (SettingsTab::General, "General"),
        (SettingsTab::Display, "Display"),
        (SettingsTab::Editing, "Editing"),
    ];
}

impl ResalinatedApp {
    pub fn show_settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let mut is_open = self.settings_open;
        let screen = ctx.content_rect();
        let width = WINDOW_WIDTH.min(screen.width() - 40.0);

        egui::Window::new("Configure")
            .open(&mut is_open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal_wrapped(|ui| {
                    for (tab, label) in SettingsTab::ALL {
                        ui.selectable_value(&mut self.settings_tab, tab, label);
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt(("settings_scroll", self.settings_tab as u8))
                    .max_height((screen.height() - WINDOW_CHROME_HEIGHT).max(100.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| match self.settings_tab {
                        SettingsTab::General => self.general_settings(ui),
                        SettingsTab::Display => self.display_settings(ui),
                        SettingsTab::Editing => self.editing_settings(ui),
                    });
            });

        self.settings_open = is_open;
    }

    fn save_settings_if(&mut self, changed: bool) {
        if changed {
            self.config_save_timer = 0.1;
        }
    }

    fn general_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Game Folder");
        let game = self.active_game.unwrap_or(self.edition.default_game());
        match self.config.game_path(game) {
            Some(path) => {
                ui.label(format!("{}: {}", game.label(), path.display()));
            }
            None => {
                ui.colored_label(egui::Color32::YELLOW, format!("{}: not set", game.label()));
            }
        }
        if ui
            .button("Set Game Folder")
            .on_hover_text("Both games can be edited in either edition. The edition only decides which game starts first.")
            .clicked()
        {
            self.choose_game_folder();
        }

        ui.separator();
        ui.heading("Window");
        let mut changed = ui
            .checkbox(
                &mut self.config.save_window_position,
                "Save window position",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut self.config.save_window_state,
                "Save window state (maximized)",
            )
            .changed();
        changed |= ui
            .checkbox(&mut self.config.force_x11, "Force XWayland on Wayland (window position)")
            .on_hover_text(
                "Native Wayland cannot query the window position in the current UI library. \
                 Enable this to run the app through XWayland so the saved window position can be restored. \
                 May affect fractional scaling.",
            )
            .changed();
        self.save_settings_if(changed);
        #[cfg(target_os = "linux")]
        if self.config.save_window_position
            && self.config.force_x11
            && std::env::var("WAYLAND_DISPLAY").is_ok()
            && std::env::var("DISPLAY").is_err()
        {
            ui.colored_label(
                egui::Color32::YELLOW,
                "XWayland is not available. Disable Force XWayland or install XWayland.",
            );
        }

        ui.separator();
        ui.heading("Salt and Sanctuary Mode");
        let mut show_classic = self.config.sas1_show_classic_toggle;
        if ui
            .checkbox(&mut show_classic, "Show the Classic/Enhanced switch")
            .on_hover_text(
                "Enhanced is the current data set added in patch 1.0.1.0, with the rebalanced stats, new items and later balance changes. \
                 Classic is the legacy pre-patch balance, kept only for old characters. \
                 The editor opens Enhanced by default, and this adds the switch to the Salt and Sanctuary tab bar.",
            )
            .changed()
        {
            self.config.sas1_show_classic_toggle = show_classic;
            self.config_save_timer = 0.1;
            if !show_classic && self.sas1.classic && self.sas1.root.is_some() {
                self.switch_sas1_classic(false);
            }
        }
    }

    fn display_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sizes");
        let speed = self.config.drag_value_sensitivity;
        let mut changed = false;
        egui::Grid::new("settings_sizes")
            .num_columns(3)
            .show(ui, |ui| {
                let config = &mut self.config;
                for (label, value, range, suffix, default) in [
                    (
                        "Item icons",
                        &mut config.item_icon_size,
                        32.0..=128.0,
                        "px",
                        default_item_icon_size(),
                    ),
                    (
                        "Grid font",
                        &mut config.grid_font_size,
                        6.0..=24.0,
                        "pt",
                        default_grid_font_size(),
                    ),
                    (
                        "Sidebar font",
                        &mut config.sidebar_font_size,
                        6.0..=24.0,
                        "pt",
                        default_sidebar_font_size(),
                    ),
                    (
                        "Tabs font",
                        &mut config.tabs_font_size,
                        6.0..=24.0,
                        "pt",
                        default_tabs_font_size(),
                    ),
                    (
                        "Category font",
                        &mut config.category_font_size,
                        6.0..=24.0,
                        "pt",
                        default_category_font_size(),
                    ),
                ] {
                    ui.label(label);
                    changed |= ui
                        .add(
                            egui::DragValue::new(value)
                                .range(range)
                                .speed(speed)
                                .suffix(suffix),
                        )
                        .changed();
                    if ui.button("Reset").clicked() {
                        *value = default;
                        changed = true;
                    }
                    ui.end_row();
                }
            });

        ui.separator();
        ui.heading("Layout");
        changed |= ui
            .checkbox(&mut self.config.use_dropdown_tabs, "Use dropdown tabs")
            .on_hover_text(
                "Groups tabs into Items, Player, Creatures and Combat dropdowns. \
                 Turn off to show every tab inline in the same order.",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut self.config.show_unused_language_slots,
                "Show unused language slots",
            )
            .on_hover_text(
                "Applies to localization selectors. \
                 SaS2 stores 20 title slots but only the first 12 are real languages. \
                 Leave this off to see only the named languages.",
            )
            .changed();

        ui.horizontal_wrapped(|ui| {
            ui.label("Node Editor theme:");
            egui::ComboBox::from_id_salt("config_node_editor_theme")
                .selected_text(self.config.spell_editor_theme.label())
                .width(160.0)
                .show_ui(ui, |ui| {
                    for theme in [
                        NodeEditorTheme::FollowUi,
                        NodeEditorTheme::Dark,
                        NodeEditorTheme::Light,
                    ] {
                        changed |= ui
                            .selectable_value(
                                &mut self.config.spell_editor_theme,
                                theme,
                                theme.label(),
                            )
                            .changed();
                    }
                });
        });
        self.save_settings_if(changed);
    }

    fn editing_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Value Editing");
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Drag sensitivity:");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut self.config.drag_value_sensitivity)
                        .range(0.005..=1.0)
                        .speed(0.025)
                        .suffix("x"),
                )
                .changed();
            if ui.button("Reset").clicked() {
                self.config.drag_value_sensitivity = default_drag_sensitivity();
                changed = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Test drag value:");
            changed |= ui
                .add(
                    egui::DragValue::new(&mut self.config.dummy_drag_value)
                        .range(0.0..=1000.0)
                        .speed(self.config.drag_value_sensitivity)
                        .suffix("x"),
                )
                .changed();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Node Editor undo steps:");
            let mut limit = self.config.spell_editor_history_limit;
            if ui
                .add(egui::DragValue::new(&mut limit).range(1..=1000))
                .changed()
            {
                self.config.spell_editor_history_limit = limit.clamp(1, 1000);
                changed = true;
            }
        });

        ui.separator();
        ui.heading("Items");
        changed |= ui
            .checkbox(&mut self.config.auto_type_fields, "Auto-fill fields by item type")
            .on_hover_text(
                "New items and items whose type changes get that type's field set, copied from a vanilla item of the type. \
                 Existing field values are kept.",
            )
            .changed();

        ui.separator();
        ui.heading("Textures");
        ui.label("External image editor (blank = OS default):");
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut self.config.external_image_editor)
                    .desired_width(f32::INFINITY),
            )
            .changed();
        ui.horizontal(|ui| {
            if ui.button("Browse").clicked() {
                if let Some(path) = FileDialog::new().pick_file() {
                    self.config.external_image_editor = path.to_string_lossy().into_owned();
                    changed = true;
                }
            }
            if ui.button("Clear").clicked() {
                self.config.external_image_editor.clear();
                changed = true;
            }
        });
        self.save_settings_if(changed);
    }
}
