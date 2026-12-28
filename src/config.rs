use sas_parser::{Edition, Game};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeEditorTheme {
    #[default]
    FollowUi,
    Dark,
    Light,
}

pub fn default_spell_editor_history_limit() -> usize {
    100
}

#[derive(Serialize, Deserialize)]
pub struct ResalinatedConfig {
    /// Salt and Sanctuary game folder selected with Set Game Folder.
    #[serde(default)]
    pub sas1_game_path: Option<PathBuf>,

    /// Salt and Sacrifice game folder selected with Set Game Folder.
    #[serde(default)]
    pub sas2_game_path: Option<PathBuf>,

    /// Left panel width in the Items tab (name, type, cost and icon).
    #[serde(default)]
    pub items_general_panel_width: f32,

    /// Right panel width in the Items tab (stats, fields and other dropdowns).
    #[serde(default)]
    pub items_details_panel_width: f32,

    /// The same for the Monsters tab.
    #[serde(default)]
    pub monsters_general_panel_width: f32,

    #[serde(default)]
    pub monsters_details_panel_width: f32,

    /// Manager tab: left panel (available presets) width.
    #[serde(default)]
    pub manager_left_panel_width: f32,

    /// How the tiles of items and monsters look (Settings -> Style).
    #[serde(default)]
    pub style: sas_ui::TileStyles,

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

    /// Most sprites the map canvas draws at once. 0 draws all of them.
    #[serde(default = "default_map_max_sprites")]
    pub map_max_sprites: usize,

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

    /// Node Editor theme from older configs. Moved into `node_editor_theme` on load.
    #[serde(default, skip_serializing)]
    pub spell_editor_theme: NodeEditorTheme,

    /// Node Editor theme. None follows the UI theme.
    #[serde(default)]
    pub node_editor_theme: Option<crate::theme::Theme>,

    /// Ask which game to edit at startup.
    #[serde(default)]
    pub pick_game_on_startup: bool,

    /// Game remembered by the startup picker, "sas1" or "sas2".
    #[serde(default)]
    pub startup_game: Option<String>,

    /// Whether to ask GitHub for a newer version at every start. None until the user has answered.
    #[serde(default)]
    pub check_updates: Option<bool>,

    /// Whether to install a newer version without asking again. None until the user has answered.
    #[serde(default)]
    pub install_updates: Option<bool>,

    /// The version whose changelog the user has seen. "0" for users who come from a version without a changelog.
    #[serde(default)]
    pub last_version: Option<String>,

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
            sas1_game_path: None,
            sas2_game_path: None,
            items_general_panel_width: 0.0,
            items_details_panel_width: 0.0,
            manager_left_panel_width: 0.0,
            monsters_general_panel_width: 0.0,
            monsters_details_panel_width: 0.0,
            style: Default::default(),
            sidebar_font_size: default_sidebar_font_size(),
            tabs_font_size: default_tabs_font_size(),
            use_dropdown_tabs: true,
            map_max_sprites: default_map_max_sprites(),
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
            node_editor_theme: None,
            pick_game_on_startup: false,
            startup_game: None,
            check_updates: None,
            install_updates: None,
            last_version: None,
            spell_editor_history_limit: default_spell_editor_history_limit(),
        }
    }
}

pub fn default_sidebar_font_size() -> f32 {
    14.0
}
pub fn default_tabs_font_size() -> f32 {
    14.0
}
pub fn default_map_max_sprites() -> usize {
    25_000
}
pub fn default_drag_sensitivity() -> f32 {
    0.025
}

impl ResalinatedConfig {
    /// Shared config root for both editions: ~/.config/sas-resalinated.
    pub fn root_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("sas-resalinated")
    }

    /// Shared config file for both editions: ~/.config/sas-resalinated/config.json.
    pub fn config_path() -> PathBuf {
        Self::root_dir().join("config.json")
    }

    pub fn game_folder(game: Game) -> &'static str {
        match game {
            Game::Sas1 => "sas1",
            Game::Sas2 => "sas2",
        }
    }

    /// Per-game preset directory: ~/.config/sas-resalinated/{sas1,sas2}/presets.
    pub fn presets_dir(game: Game) -> PathBuf {
        Self::root_dir().join(Self::game_folder(game)).join("presets")
    }

    /// Per-game working assets directory: ~/.config/sas-resalinated/{sas1,sas2}/working_assets.
    pub fn working_assets_dir(game: Game) -> PathBuf {
        Self::root_dir()
            .join(Self::game_folder(game))
            .join("working_assets")
    }

    pub fn game_path(&self, game: Game) -> Option<&PathBuf> {
        match game {
            Game::Sas1 => self.sas1_game_path.as_ref(),
            Game::Sas2 => self.sas2_game_path.as_ref(),
        }
    }

    pub fn set_game_path(&mut self, game: Game, path: PathBuf) {
        match game {
            Game::Sas1 => self.sas1_game_path = Some(path),
            Game::Sas2 => self.sas2_game_path = Some(path),
        }
    }

    pub fn load(edition: Edition) -> Self {
        let root = Self::root_dir();
        let config_root = root.parent().unwrap_or_else(|| Path::new("."));
        let used_before = Self::config_path().is_file()
            || legacy_config_sources(config_root).iter().any(|(path, _)| path.is_file());
        let mut cfg = Self::load_from_root(&root);
        if cfg.last_version.is_none() {
            let version = if used_before { "0" } else { env!("CARGO_PKG_VERSION") };
            cfg.last_version = Some(version.to_string());
        }
        cfg.save(edition);
        Self::cleanup_legacy_configs(&root);
        cfg
    }

    pub(crate) fn load_from_root(root: &Path) -> Self {
        let config_root = root.parent().unwrap_or_else(|| Path::new("."));
        Self::migrate_legacy_directories(root, config_root);

        let config_path = root.join("config.json");
        let existing = read_json_object(&config_path);
        let has_new_keys = existing
            .as_ref()
            .map(|obj| obj.contains_key("sas1_game_path") || obj.contains_key("sas2_game_path"))
            .unwrap_or(false);
        let mut cfg = if has_new_keys {
            existing
                .clone()
                .and_then(|mut obj| {
                    sas_ui::TileStyles::move_old_sizes(&mut obj);
                    serde_json::from_value::<Self>(serde_json::Value::Object(obj)).ok()
                })
                .unwrap_or_default()
        } else {
            Self::merge_legacy_configs(root, config_root, existing.as_ref())
        };
        Self::fill_missing_game_paths(&mut cfg, config_root);
        cfg.migrate_node_editor_theme();
        cfg
    }

    fn migrate_node_editor_theme(&mut self) {
        let legacy = std::mem::take(&mut self.spell_editor_theme);
        if self.node_editor_theme.is_none() {
            self.node_editor_theme = match legacy {
                NodeEditorTheme::FollowUi => None,
                NodeEditorTheme::Dark => Some(crate::theme::Theme::dark()),
                NodeEditorTheme::Light => Some(crate::theme::Theme::light()),
            };
        }
    }

    pub fn startup_game(&self) -> Option<Game> {
        let saved = self.startup_game.as_deref()?;
        [Game::Sas1, Game::Sas2]
            .into_iter()
            .find(|game| Self::game_folder(*game) == saved)
    }

    fn fill_missing_game_paths(&mut self, config_root: &Path) {
        if self.sas1_game_path.is_none() {
            if let Some(obj) =
                read_json_object(&config_root.join("sas1-resalinated").join("config.json"))
            {
                if let Some(path) = obj.get("sas1_game_path").or_else(|| obj.get("game_path")) {
                    self.sas1_game_path = path.as_str().map(PathBuf::from);
                }
            }
        }
        if self.sas2_game_path.is_none() {
            if let Some(obj) =
                read_json_object(&config_root.join("sas2-resalinated").join("config.json"))
            {
                if let Some(path) = obj.get("sas2_game_path").or_else(|| obj.get("game_path")) {
                    self.sas2_game_path = path.as_str().map(PathBuf::from);
                }
            }
        }
    }

    fn merge_legacy_configs(
        root: &Path,
        config_root: &Path,
        root_object: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Self {
        // Oldest to newest so newer layouts override older migrations.
        let mut sources = Vec::new();
        if root_object.is_some() {
            sources.push((root.join("config.json"), None));
        }
        sources.extend(legacy_config_sources(config_root));
        let mut merged = serde_json::Map::new();
        for (path, game) in sources {
            let Some(mut obj) = read_json_object(&path) else {
                continue;
            };
            if let Some(value) = obj.remove("game_path") {
                let target_game = game.or_else(|| classify_game_path(&value));
                if let Some(target_game) = target_game {
                    let key = match target_game {
                        Game::Sas1 => "sas1_game_path",
                        Game::Sas2 => "sas2_game_path",
                    };
                    if let Some(path_value) = value.as_str() {
                        obj.insert(
                            key.to_string(),
                            serde_json::Value::String(path_value.to_string()),
                        );
                    }
                }
            }
            for (key, value) in obj {
                merged.insert(key, value);
            }
        }
        sas_ui::TileStyles::move_old_sizes(&mut merged);
        serde_json::from_value::<Self>(serde_json::Value::Object(merged)).unwrap_or_default()
    }

    fn migrate_legacy_directories(root: &Path, config_root: &Path) {
        let sas1_presets = root.join("sas1").join("presets");
        let sas2_presets = root.join("sas2").join("presets");
        let sas1_assets = root.join("sas1").join("working_assets");
        let sas2_assets = root.join("sas2").join("working_assets");
        for dir in [&sas1_presets, &sas2_presets, &sas1_assets, &sas2_assets] {
            let _ = fs::create_dir_all(dir);
        }
        merge_legacy_dirs(
            &[
                root.join("sas1-presets"),
                config_root
                    .join("sas1-resalinated")
                    .join("sas1-presets"),
            ],
            &sas1_presets,
        );
        merge_legacy_dirs(
            &[
                root.join("presets"),
                config_root.join("sas2-resalinated").join("presets"),
            ],
            &sas2_presets,
        );
        merge_legacy_dirs(
            &[
                root.join("sas1-working_assets"),
                config_root
                    .join("sas1-resalinated")
                    .join("working_assets"),
            ],
            &sas1_assets,
        );
        merge_legacy_dirs(
            &[
                root.join("working_assets"),
                config_root
                    .join("sas2-resalinated")
                    .join("working_assets"),
            ],
            &sas2_assets,
        );
    }

    fn cleanup_legacy_configs(root: &Path) {
        let config_root = root.parent().unwrap_or_else(|| Path::new("."));
        for dir_name in ["sas1-resalinated", "sas2-resalinated"] {
            let dir = config_root.join(dir_name);
            let _ = fs::remove_file(dir.join("config.json"));
            let _ = fs::remove_dir(&dir);
        }
    }

    pub fn save(&self, _edition: Edition) {
        let config_path = Self::config_path();
        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(config_path, json);
        }
    }
}

fn read_json_object(path: &Path) -> Option<serde_json::Map<String, serde_json::Value>> {
    let data = fs::read_to_string(path).ok()?;
    serde_json::from_str::<serde_json::Value>(&data)
        .ok()?
        .as_object()
        .cloned()
}

fn legacy_config_sources(config_root: &Path) -> Vec<(PathBuf, Option<Game>)> {
    vec![
        (
            config_root.join("sas1-resalinated").join("config.json"),
            Some(Game::Sas1),
        ),
        (
            config_root.join("sas2-resalinated").join("config.json"),
            Some(Game::Sas2),
        ),
    ]
}

fn classify_game_path(value: &serde_json::Value) -> Option<Game> {
    let path = PathBuf::from(value.as_str()?);
    if let Some(game) = sas_parser::detect_game_folder(&path) {
        return Some(game);
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.contains("salt and sanctuary")
        || lower.contains("saltandsanctuary")
        || lower.contains("sas1")
    {
        Some(Game::Sas1)
    } else {
        Some(Game::Sas2)
    }
}

fn merge_legacy_dirs(sources: &[PathBuf], target: &Path) {
    // Sources are ordered oldest to newest; later copies overwrite earlier ones.
    let mut copy_ok = true;
    for source in sources {
        if !source.is_dir() {
            continue;
        }
        let mut current = Vec::new();
        collect_legacy_files(source, source, &mut current);
        current.sort();
        for (src, rel) in &current {
            let dest = target.join(rel);
            if let Some(parent) = dest.parent() {
                if fs::create_dir_all(parent).is_err() {
                    copy_ok = false;
                    continue;
                }
            }
            if fs::copy(src, &dest).is_err() {
                copy_ok = false;
            }
        }
    }
    if copy_ok {
        for source in sources {
            if source.exists() {
                let _ = fs::remove_dir_all(source);
            }
        }
    }
}

fn collect_legacy_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_legacy_files(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push((path.clone(), rel.to_path_buf()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_node_editor_theme_becomes_a_full_theme() {
        let mut config: ResalinatedConfig =
            serde_json::from_str(r#"{"spell_editor_theme":"light"}"#).unwrap();
        config.migrate_node_editor_theme();
        assert_eq!(config.node_editor_theme, Some(crate::theme::Theme::light()));
        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.contains("spell_editor_theme"));
        let mut again: ResalinatedConfig = serde_json::from_str(&json).unwrap();
        again.migrate_node_editor_theme();
        assert_eq!(again.node_editor_theme, config.node_editor_theme);
    }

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

    #[test]
    fn map_max_sprites_defaults_for_old_configs() {
        let config: ResalinatedConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config.map_max_sprites, 25_000);
        assert_eq!(ResalinatedConfig::default().map_max_sprites, 25_000);
    }

    #[test]
    fn tile_sizes_of_older_versions_become_the_style() {
        let dir = std::env::temp_dir().join(format!("sas-resalinated-config-style-{}", std::process::id()));
        let root = dir.join("sas-resalinated");
        fs::create_dir_all(&root).unwrap();
        let old = r#"{"sas2_game_path":"/sas2","item_icon_size":80.0,"category_font_size":15.0,"tabs_font_size":16.0}"#;
        fs::write(root.join("config.json"), old).unwrap();
        let cfg = ResalinatedConfig::load_from_root(&root);
        let _ = fs::remove_dir_all(&dir);
        let items = sas_ui::TileStyle { picture_size: 80.0, category_size: 15.0, ..Default::default() };
        assert_eq!(cfg.style, sas_ui::TileStyles { items, monsters: None });
        assert_eq!(cfg.tabs_font_size, 16.0);
    }

    #[test]
    fn migrates_legacy_dirs_and_configs_oldest_to_newest() {
        let dir = std::env::temp_dir().join(format!(
            "sas-resalinated-config-migration-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("sas-resalinated");
        fs::create_dir_all(root.join("presets/Vanilla (Base)")).unwrap();
        fs::write(root.join("presets/Vanilla (Base)/preset.json"), "old").unwrap();
        fs::create_dir_all(root.join("sas1-presets/Vanilla (Base)")).unwrap();
        fs::write(root.join("sas1-presets/Vanilla (Base)/preset.json"), "{}").unwrap();
        fs::create_dir_all(root.join("sas1-working_assets/skilltree")).unwrap();
        fs::write(root.join("sas1-working_assets/skilltree/x"), "x").unwrap();

        let config_root = &dir;
        let old_sas1 = config_root.join("sas1-resalinated");
        let old_sas2 = config_root.join("sas2-resalinated");
        fs::create_dir_all(old_sas1.join("presets")).unwrap();
        fs::create_dir_all(old_sas2.join("presets/Test")).unwrap();
        fs::write(old_sas2.join("presets/Test/preset.json"), "{}").unwrap();
        fs::create_dir_all(old_sas2.join("presets/Vanilla (Base)")).unwrap();
        fs::write(old_sas2.join("presets/Vanilla (Base)/preset.json"), "new").unwrap();
        fs::create_dir_all(old_sas2.join("working_assets")).unwrap();
        fs::write(old_sas2.join("working_assets/x"), "x").unwrap();
        fs::write(
            root.join("config.json"),
            r#"{"game_path":"/mnt/Salt and Sanctuary","window_size":[800.0,600.0]}"#,
        )
        .unwrap();
        fs::write(
            old_sas1.join("config.json"),
            r#"{"game_path":"/tmp/sas1-game","window_pos":[1.0,2.0]}"#,
        )
        .unwrap();
        fs::write(
            old_sas2.join("config.json"),
            r#"{"game_path":"/tmp/sas2-game","window_size":[1920.0,1058.0]}"#,
        )
        .unwrap();
        let cfg = ResalinatedConfig::load_from_root(&root);
        assert_eq!(cfg.sas1_game_path, Some(PathBuf::from("/tmp/sas1-game")));
        assert_eq!(cfg.sas2_game_path, Some(PathBuf::from("/tmp/sas2-game")));
        assert_eq!(cfg.window_size, Some([1920.0, 1058.0]));
        assert_eq!(cfg.window_pos, Some([1.0, 2.0]));
        assert!(root.join("sas1/presets/Vanilla (Base)/preset.json").exists());
        assert_eq!(
            fs::read_to_string(root.join("sas2/presets/Vanilla (Base)/preset.json")).unwrap(),
            "new"
        );
        assert!(root.join("sas2/presets/Test/preset.json").exists());
        assert!(root.join("sas1/working_assets/skilltree/x").exists());
        assert!(root.join("sas2/working_assets/x").exists());
        assert!(!root.join("presets").exists());
        assert!(!root.join("sas1-presets").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn classifies_windows_and_posix_legacy_game_paths() {
        let windows_sas1 = serde_json::json!(r"C:\Program Files (x86)\Steam\steamapps\common\Salt and Sanctuary");
        assert_eq!(classify_game_path(&windows_sas1), Some(Game::Sas1));
        let windows_sas2 = serde_json::json!(r"D:\Games\steamapps\common\Project Mage");
        assert_eq!(classify_game_path(&windows_sas2), Some(Game::Sas2));
        let posix_sas1 = serde_json::json!("/mnt/Skyabridged/steamapps/common/Salt and Sanctuary");
        assert_eq!(classify_game_path(&posix_sas1), Some(Game::Sas1));
    }
}
