pub mod affix_names;
pub mod affix_names_sas2;
pub mod anim_editor;
pub mod anim_history;
pub mod anim_scripts;
pub mod anim_tools;
pub mod anim_triggers;
pub mod app;
pub mod artifact_boost;
pub mod assets;
pub mod atlas;
pub mod boost_expression;
pub mod catalog;
pub mod charclass;
pub mod character_sheet;
pub mod charm_boost;
pub mod config;
pub mod custom_map;
pub mod custom_map_sas2;
pub mod desalinated_import;
pub mod globals;
pub mod hit_table_defaults;
pub mod image_editor;
pub mod item_ext;
pub mod magic_slot;
pub mod map_editor;
pub mod map_editor_sas2;
pub mod map_sprites;
pub mod map_sprites_store;
pub mod preset;
pub mod projectile_icons;
pub mod projectile_members;
pub mod projectile_rules;
pub mod projectile_rules_sas2;
pub mod randomizer;
pub mod randomizer_sas2;
pub mod sas1_resalinated;
mod sas2_rules;
pub mod script;
pub mod sheet_edit;
pub mod sheet_merge;
pub mod sidecars;
pub mod skilltree;
pub mod skilltree_sas2;
pub mod spell_weapons;
pub mod steam;
pub mod spell_assets;
pub mod spells;
pub mod tabs;
pub mod templates;
pub mod templates_sas2;
pub mod texture_editor;
pub mod theme;
pub mod weapon_classes;
pub mod mage_spawns;

use crate::app::{ResalinatedApp, edition_for, window_title};
use crate::config::ResalinatedConfig;
use sas_parser::{Edition, detect_game_folder};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Parsed command line options for the editor startup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartupOptions {
    pub import: Option<PathBuf>,
    pub game_folder: Option<PathBuf>,
    pub hide_lootdef_logging: bool,
    pub hide_monster_logging: bool,
    pub help: bool,
}

fn set_import_path(options: &mut StartupOptions, value: &str) -> Result<(), String> {
    if options.import.is_some() {
        return Err("Import path was specified more than once.".into());
    }
    if value.is_empty() {
        return Err("Import path cannot be empty.".into());
    }
    options.import = Some(PathBuf::from(value));
    Ok(())
}

fn set_game_folder(options: &mut StartupOptions, value: &str) -> Result<(), String> {
    if options.game_folder.is_some() {
        return Err("Game folder was specified more than once.".into());
    }
    if value.is_empty() {
        return Err("Game folder cannot be empty.".into());
    }
    options.game_folder = Some(PathBuf::from(value));
    Ok(())
}

/// Parse arguments excluding argv[0].
pub fn parse_startup_args(args: &[String]) -> Result<StartupOptions, String> {
    let mut options = StartupOptions::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if let Some(value) = arg.strip_prefix("--import=") {
            set_import_path(&mut options, value)?;
        } else if let Some(value) = arg.strip_prefix("--game-folder=") {
            set_game_folder(&mut options, value)?;
        } else if arg == "--import" {
            i += 1;
            let value = args
                .get(i)
                .ok_or_else(|| "--import requires a path.".to_string())?;
            set_import_path(&mut options, value)?;
        } else if arg == "--game-folder" {
            i += 1;
            let value = args
                .get(i)
                .ok_or_else(|| "--game-folder requires a folder path.".to_string())?;
            set_game_folder(&mut options, value)?;
        } else if arg == "--hide-lootdef-logging" {
            options.hide_lootdef_logging = true;
        } else if arg == "--hide-monster-logging" {
            options.hide_monster_logging = true;
        } else if arg == "--help" || arg == "-h" {
            options.help = true;
        } else {
            return Err(format!("Unknown argument: {arg}"));
        }
        i += 1;
    }
    Ok(options)
}

fn print_help(prog: &str) {
    eprintln!("Usage: {prog} [options]");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --import <path>       Import a preset zip, a mod folder or a mod zip at startup.");
    eprintln!(
        "  --game-folder <path>  Use this game folder for this run without saving the config."
    );
    eprintln!("  --hide-lootdef-logging  Silence loot definition parsing logs.");
    eprintln!("  --hide-monster-logging  Silence monster catalog parsing logs.");
    eprintln!("  -h, --help            Show this help.");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ZipImportKind {
    Preset,
    Mod,
}

fn classify_import_zip(path: &Path) -> Result<ZipImportKind, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut has_preset = false;
    let mut has_mod = false;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|error| error.to_string())?;
        let name = entry
            .name()
            .map_err(|error| error.to_string())?
            .replace('\\', "/")
            .to_ascii_lowercase();
        if name == "preset.json" || name.ends_with("/preset.json") {
            has_preset = true;
        }
        if crate::desalinated_import::recognizes(&name) {
            has_mod = true;
        }
    }
    if has_mod && !has_preset {
        Ok(ZipImportKind::Mod)
    } else if has_preset {
        Ok(ZipImportKind::Preset)
    } else {
        Err(format!(
            "{} has neither a preset nor a mod that can be imported.",
            path.display()
        ))
    }
}

fn extract_import_zip(path: &Path) -> Result<PathBuf, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sas-resalinated-import-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let result = (|| -> Result<(), String> {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|error| error.to_string())?;
            let name = entry
                .name()
                .map_err(|error| error.to_string())?
                .replace('\\', "/");
            if name.is_empty() {
                continue;
            }
            if Path::new(&name).is_absolute()
                || name
                    .split('/')
                    .any(|part| part == ".." || part.contains('\0'))
            {
                return Err(format!("Zip entry '{}' has an unsafe path.", name));
            }
            let out_path = dir.join(&name);
            if entry.is_dir() {
                fs::create_dir_all(&out_path).map_err(|error| error.to_string())?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                }
                let mut out_file = File::create(&out_path).map_err(|error| error.to_string())?;
                std::io::copy(&mut entry, &mut out_file).map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&dir);
        return Err(error);
    }
    Ok(dir)
}

/// Import a mod folder, a mod zip or a preset zip. Used by `--import` and the Manager.
pub fn import_startup_path(app: &mut ResalinatedApp, path: &Path) -> Result<String, String> {
    let metadata = fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let name = |stem: Option<&std::ffi::OsStr>| {
        stem.map(|stem| stem.to_string_lossy().trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Imported mod".into())
    };
    if metadata.is_dir() {
        let name = name(path.file_name());
        crate::desalinated_import::import_folder_into_preset(app, path, &name)?;
        return Ok(format!("Imported the mod as the preset {name}."));
    }
    let is_zip = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    if !is_zip {
        return Err(format!(
            "{} is not a zip file or folder. Unpack other archives first and import the folder.",
            path.display()
        ));
    }
    match classify_import_zip(path)? {
        ZipImportKind::Preset => {
            app.preset_manager.import_preset(path)?;
            Ok(format!("Imported preset zip {}.", path.display()))
        }
        ZipImportKind::Mod => {
            let name = name(path.file_stem());
            let temp = extract_import_zip(path)?;
            let result = crate::desalinated_import::import_folder_into_preset(app, &temp, &name);
            let _ = fs::remove_dir_all(&temp);
            result.map(|_| format!("Imported the mod as the preset {name}."))
        }
    }
}

/// Detects if the hardware is a Steam Deck (LCD or OLED) and forces winit to ignore X11 physical dimensions to prevent massive DPI scaling.
fn apply_steam_deck_dpi_workaround() {
    #[cfg(target_os = "linux")]
    unsafe {
        use std::fs;
        if let Ok(vendor) = fs::read_to_string("/sys/devices/virtual/dmi/id/board_vendor") {
            if vendor.trim() == "Valve" {
                if let Ok(board) = fs::read_to_string("/sys/devices/virtual/dmi/id/board_name") {
                    let board_name = board.trim();
                    // "Jupiter" = LCD Deck, "Galileo" = OLED Deck
                    if board_name == "Jupiter" || board_name == "Galileo" {
                        std::env::set_var("WINIT_X11_SCALE_FACTOR", "1");
                    }
                }
            }
        }
    }
}

/// Run a Resalinated edition. The edition decides the default supported game and config folder.
pub fn run(edition: Edition) -> eframe::Result<()> {
    start(edition, false)
}

/// Run without a fixed game: open the installed one, and ask on first open when both are installed.
pub fn run_any_game() -> eframe::Result<()> {
    start(Edition::Sas2, true)
}

fn start(edition: Edition, any_game: bool) -> eframe::Result<()> {
    sas_ui::attach_parent_console();
    sas_ui::install_crash_log(
        log_dir(),
        format!("{} Resalinated {}", edition.short_label(), env!("CARGO_PKG_VERSION")),
    );

    unsafe {
        std::env::set_var("SAS_EDITION", edition.short_label());
    }
    apply_steam_deck_dpi_workaround();

    let args: Vec<String> = std::env::args().collect();
    let startup = match parse_startup_args(args.get(1..).unwrap_or(&[])) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("Argument error: {error}");
            print_help(
                args.first()
                    .map(String::as_str)
                    .unwrap_or("sas-resalinated"),
            );
            return Ok(());
        }
    };
    if startup.help {
        print_help(
            args.first()
                .map(String::as_str)
                .unwrap_or("sas-resalinated"),
        );
        return Ok(());
    }
    if startup.hide_lootdef_logging {
        sas_parser::set_loot_logging_enabled(false);
    }
    if startup.hide_monster_logging {
        sas_parser::set_monster_logging_enabled(false);
    }

    let mut config = ResalinatedConfig::load(edition);
    let first_open = config.sas1_game_path.is_none() && config.sas2_game_path.is_none();
    if steam::games_missing(&config)
        && !steam::fill_missing(&mut config, steam::find_games()).is_empty()
    {
        config.save(edition);
    }
    let mut startup_error = None;
    let mut folder_game = None;
    if let Some(folder) = startup.game_folder.clone() {
        if let Some(game) = detect_game_folder(&folder) {
            config.set_game_path(game, folder);
            folder_game = Some(game);
        } else {
            startup_error = Some(format!(
                "Not a Salt and Sanctuary or Salt and Sacrifice game folder: {}",
                folder.display()
            ));
        }
    }
    // A game folder on the command line names the game, so it skips the picker and the remembered game.
    let mut pick_game = config.pick_game_on_startup && folder_game.is_none();
    let remembered = if pick_game { None } else { config.startup_game() };
    let mut start_edition = folder_game.or(remembered).map(edition_for).unwrap_or(edition);
    let mut ask_first = false;
    if any_game && !pick_game && folder_game.is_none() && remembered.is_none() {
        match steam::first_game(&config, first_open) {
            steam::FirstGame::Open(found) => start_edition = found,
            steam::FirstGame::Ask => ask_first = true,
        }
    }
    pick_game |= ask_first;

    let mut builder = egui::ViewportBuilder::default().with_title(window_title(start_edition));
    if config.save_window_position {
        if let Some([x, y]) = config.window_pos {
            builder = builder.with_position(egui::pos2(x, y));
        }
        if let Some([w, h]) = config.window_size {
            builder = builder.with_inner_size(egui::vec2(w, h));
        }
    }
    if config.save_window_state && config.window_maximized {
        builder = builder.with_maximized(true);
    }

    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport: builder,
        renderer: if std::env::var("SAS_GL").is_ok() {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        ..Default::default()
    };

    // Native Wayland cannot query the window position in the current winit version. When position
    // saving is on, force_x11 is on and XWayland is available, use X11 so position can be saved.
    #[cfg(target_os = "linux")]
    if config.save_window_position
        && config.force_x11
        && std::env::var("WAYLAND_DISPLAY").is_ok()
        && std::env::var("DISPLAY").is_ok()
    {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }

    let app_name = match edition {
        Edition::Sas1 => "SaS1 Resalinated",
        Edition::Sas2 => "SaS2 Resalinated",
    };
    let import_path = startup.import;
    let result = eframe::run_native(
        app_name,
        options,
        Box::new(move |_cc| {
            let mut app = ResalinatedApp::with_config(config, start_edition);
            if let Some(error) = startup_error {
                app.error_message = Some(error);
            }
            if pick_game {
                // The first answer is remembered unless the user unticks it.
                app.startup_picker = Some(ask_first);
                app.pending_import = import_path;
            } else if let Some(path) = import_path {
                run_startup_import(&mut app, &path);
            }
            Ok(Box::new(app))
        }),
    );
    // Release builds on Windows have no console, so keep a record of why the window never opened.
    if let Err(error) = &result {
        let _ = sas_ui::write_crash_log(&log_dir(), &format!("{app_name}\n{error}\n"));
    }
    result
}

fn log_dir() -> PathBuf {
    ResalinatedConfig::root_dir().join("logs")
}

fn run_startup_import(app: &mut ResalinatedApp, path: &std::path::Path) {
    match import_startup_path(app, path) {
        Ok(message) => {
            app.active_tab = crate::tabs::Tab::Manager;
            app.error_message = None;
            eprintln!("{message}");
        }
        Err(error) => {
            eprintln!("Import failed: {error}");
            app.error_message = Some(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn parses_import_and_game_folder_flags() {
        let options = parse_startup_args(&args(&[
            "--import",
            "/tmp/pack.zip",
            "--game-folder",
            "/tmp/game",
        ]))
        .unwrap();
        assert_eq!(options.import, Some(PathBuf::from("/tmp/pack.zip")));
        assert_eq!(options.game_folder, Some(PathBuf::from("/tmp/game")));

        let joined = parse_startup_args(&args(&[
            "--import=/tmp/folder",
            "--game-folder=/tmp/other",
            "--hide-lootdef-logging",
        ]))
        .unwrap();
        assert_eq!(joined.import, Some(PathBuf::from("/tmp/folder")));
        assert_eq!(joined.game_folder, Some(PathBuf::from("/tmp/other")));
        assert!(joined.hide_lootdef_logging);
        assert!(parse_startup_args(&args(&["--import"])).is_err());
        assert!(parse_startup_args(&args(&["--import", "a", "--import", "b"])).is_err());
        assert!(parse_startup_args(&args(&["--unknown"])).is_err());
        assert!(parse_startup_args(&args(&["--help"])).unwrap().help);
    }

    #[test]
    fn classifies_preset_and_desalinated_zips() {
        let dir = std::env::temp_dir().join(format!("sas-import-cli-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let write_zip = |name: &str, entries: &[(&str, &str)]| -> PathBuf {
            let path = dir.join(name);
            let file = File::create(&path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            for (entry_name, contents) in entries {
                writer.start_file(*entry_name, options).unwrap();
                use std::io::Write;
                writer.write_all(contents.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
            path
        };
        let preset = write_zip(
            "preset.zip",
            &[("MyPreset/preset.json", "{}"), ("MyPreset/loot.zlx", "x")],
        );
        assert_eq!(classify_import_zip(&preset).unwrap(), ZipImportKind::Preset);
        let desalinated = write_zip(
            "desalinated.zip",
            &[("desalinated/mods/Vanilla/gamedata/3.0/loot/a.sjson", "[]")],
        );
        assert_eq!(
            classify_import_zip(&desalinated).unwrap(),
            ZipImportKind::Mod
        );
        let other = write_zip("other.zip", &[("notes/readme.txt", "hi")]);
        assert!(classify_import_zip(&other).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
