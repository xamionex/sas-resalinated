use sas_parser::Edition;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeEditorTheme {
    #[default]
    FollowUi,
    Dark,
    Light,
}

impl NodeEditorTheme {
    pub fn label(self) -> &'static str {
        match self {
            Self::FollowUi => "Follow UI Theme",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub fn effective_dark(self, ui_dark: bool) -> bool {
        match self {
            Self::FollowUi => ui_dark,
            Self::Dark => true,
            Self::Light => false,
        }
    }
}

pub fn default_spell_editor_history_limit() -> usize {
    100
}

#[derive(Serialize, Deserialize)]
pub struct ResalinatedConfig {
    #[serde(default)]
    pub game_path: Option<PathBuf>,

    /// Right panel width in the Items tab (editing area).
    #[serde(default)]
    pub items_details_panel_width: f32,

    #[serde(default)]
    pub monsters_details_panel_width: f32,

    /// Manager tab: left panel (available presets) width.
    #[serde(default)]
    pub manager_left_panel_width: f32,

    #[serde(default = "default_item_icon_size")]
    pub item_icon_size: f32,

    /// Font size of item/monster names in the item grids.
    #[serde(default = "default_grid_font_size")]
    pub grid_font_size: f32,

    /// Font size of the editor sidebars (item/monster/shop detail panels).
    #[serde(default = "default_sidebar_font_size")]
    pub sidebar_font_size: f32,

    /// Font size of the top tab bar.
    #[serde(default = "default_tabs_font_size")]
    pub tabs_font_size: f32,

    /// Collapse related tabs (Equipment and Characters) into hover/click dropdowns.
    /// When off, every tab is shown inline in the grouped order.
    #[serde(default = "default_true")]
    pub use_dropdown_tabs: bool,

    /// Font size of the grid category headers (e.g. "Weapon - Greatsword").
    #[serde(default = "default_category_font_size")]
    pub category_font_size: f32,

    #[serde(default = "default_drag_sensitivity")]
    pub drag_value_sensitivity: f32,

    #[serde(default)]
    pub dummy_drag_value: f32,

    /// External image editor command used by the Textures tab's "Open in editor" action.
    /// When empty, the OS default handler for the PNG is used. The PNG path is passed as the final argument (e.g. "/usr/bin/gimp", "C:/Program Files/Aseprite/Aseprite.exe").
    #[serde(default)]
    pub external_image_editor: String,

    /// When true, new items (and items whose type changes) get the field set of their type, copied from a vanilla item of that type.
    /// Preserves values for fields that already exist.
    #[serde(default = "default_true")]
    pub auto_type_fields: bool,

    /// When true, saving a preset over an existing folder skips the overwrite confirmation dialog and always overwrites.
    #[serde(default)]
    pub ignore_overwrite_warning: bool,

    /// Remember and restore the window position on startup.
    #[serde(default = "default_true")]
    pub save_window_position: bool,

    /// Force the app through XWayland on Wayland so window position saving works.
    /// Native Wayland cannot query the window position in the current winit version.
    /// Off by default.
    #[serde(default)]
    pub force_x11: bool,

    /// Remember and restore the window state (maximized) on startup.
    #[serde(default = "default_true")]
    pub save_window_state: bool,

    /// Last window position (outer position of the root viewport).
    #[serde(default)]
    pub window_pos: Option<[f32; 2]>,

    /// Last window inner size.
    #[serde(default)]
    pub window_size: Option<[f32; 2]>,

    /// Last window maximized state.
    #[serde(default)]
    pub window_maximized: bool,

    /// Projectiles tab: clicking a tile toggles pierce instead of only selecting it.
    #[serde(default)]
    pub projectile_toggle_on_click: bool,

    /// Hazeburnt Spawns tab: clicking a monster toggles it in the pool instead of only selecting it.
    #[serde(default)]
    pub hazeburnt_toggle_on_click: bool,

    /// Hazeburnt Spawns tab: list every regular enemy, not only the hazeburnt variants.
    #[serde(default)]
    pub hazeburnt_show_all_monsters: bool,

    /// Salt and Sanctuary: show the Classic/Enhanced switch in the SaS1 tab bar.
    /// Enhanced is the current mode and is always the default; Classic is the legacy pre-patch balance.
    #[serde(default)]
    pub sas1_show_classic_toggle: bool,

    /// Show the unused language slots (13..19 in SaS2, none in SaS1) in the item and monster
    /// localization selectors. Off by default so the selector only shows real language names.
    #[serde(default)]
    pub show_unused_language_slots: bool,

    /// Custom UI theme (Settings -> UI Theme). None = follow the system / egui default theme.
    #[serde(default)]
    pub theme: Option<crate::theme::Theme>,

    /// Script editor theme. FollowUi tracks the Configure UI theme unless overridden.
    #[serde(default)]
    pub spell_editor_theme: NodeEditorTheme,

    /// Maximum number of undo steps kept by the script editor.
    #[serde(default = "default_spell_editor_history_limit")]
    pub spell_editor_history_limit: usize,
}

pub fn default_true() -> bool {
    true
}

impl Default for ResalinatedConfig {
    fn default() -> Self {
        Self {
            game_path: None,
            items_details_panel_width: 0.0,
            manager_left_panel_width: 0.0,
            monsters_details_panel_width: 0.0,
            item_icon_size: default_item_icon_size(),
            grid_font_size: default_grid_font_size(),
            sidebar_font_size: default_sidebar_font_size(),
            tabs_font_size: default_tabs_font_size(),
            use_dropdown_tabs: true,
            category_font_size: default_category_font_size(),
            drag_value_sensitivity: default_drag_sensitivity(),
            dummy_drag_value: 0.0,
            external_image_editor: String::new(),
            auto_type_fields: true,
            ignore_overwrite_warning: false,
            save_window_position: true,
            force_x11: false,
            save_window_state: true,
            window_pos: None,
            window_size: None,
            window_maximized: false,
            projectile_toggle_on_click: false,
            hazeburnt_toggle_on_click: false,
            hazeburnt_show_all_monsters: false,
            sas1_show_classic_toggle: false,
            show_unused_language_slots: false,
            theme: None,
            spell_editor_theme: NodeEditorTheme::FollowUi,
            spell_editor_history_limit: default_spell_editor_history_limit(),
        }
    }
}

pub fn default_item_icon_size() -> f32 {
    52.0
}
pub fn default_grid_font_size() -> f32 {
    12.0
}
pub fn default_sidebar_font_size() -> f32 {
    14.0
}
pub fn default_tabs_font_size() -> f32 {
    14.0
}
pub fn default_category_font_size() -> f32 {
    13.0
}
pub fn default_drag_sensitivity() -> f32 {
    0.025
}

impl ResalinatedConfig {
    pub fn config_path(edition: Edition) -> PathBuf {
        let name = match edition {
            Edition::Sas1 => "sas1-resalinated",
            Edition::Sas2 => "sas2-resalinated",
        };
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(name)
            .join("config.json")
    }

    fn legacy_config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("sas-resalinated")
            .join("config.json")
    }

    pub fn load(edition: Edition) -> Self {
        let config_path = Self::config_path(edition);
        if let Ok(data) = fs::read_to_string(&config_path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&data) {
                return cfg;
            }
        }
        let legacy = Self::legacy_config_path();
        if legacy.exists() {
            if let Ok(data) = fs::read_to_string(&legacy) {
                if let Ok(cfg) = serde_json::from_str::<Self>(&data) {
                    cfg.save(edition);
                    return cfg;
                }
            }
        }
        let cfg = Self::default();
        cfg.save(edition);
        cfg
    }

    pub fn save(&self, edition: Edition) {
        let config_path = Self::config_path(edition);
        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(config_path, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_dropdown_tabs_defaults_on_and_round_trips() {
        let config: ResalinatedConfig = serde_json::from_str("{}").unwrap();
        assert!(config.use_dropdown_tabs);
        assert!(ResalinatedConfig::default().use_dropdown_tabs);

        let mut config = ResalinatedConfig::default();
        config.use_dropdown_tabs = false;
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"use_dropdown_tabs\":false"));
        let parsed: ResalinatedConfig = serde_json::from_str(&json).unwrap();
        assert!(!parsed.use_dropdown_tabs);
    }
}
