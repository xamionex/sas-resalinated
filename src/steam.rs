//! Finds installed games through Steam's own library files.

use crate::config::ResalinatedConfig;
use sas_parser::{Edition, Game, detect_game_folder};
use std::path::{Path, PathBuf};

/// App id and usual folder name of each game.
const GAMES: [(Game, u32, &str); 2] = [
    (Game::Sas1, 283640, "Salt and Sanctuary"),
    (Game::Sas2, 1437400, "Project Mage"),
];

/// Key and value of a `"key" "value"` line in Steam's text files.
fn pair(line: &str) -> Option<(&str, String)> {
    let mut parts = line.split('"');
    let key = parts.nth(1)?;
    let value = parts.nth(1)?;
    Some((key, value.replace("\\\\", "\\")))
}

/// Library folders listed in libraryfolders.vdf. Old files use a number instead of "path" as the key.
fn library_paths(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(pair)
        .filter(|(key, value)| {
            *key == "path" || (key.parse::<u32>().is_ok() && value.contains(['/', '\\']))
        })
        .map(|(_, value)| PathBuf::from(value))
        .collect()
}

fn game_in_library(library: &Path, game: Game, app_id: u32, usual_name: &str) -> Option<PathBuf> {
    let apps = library.join("steamapps");
    let installed = std::fs::read_to_string(apps.join(format!("appmanifest_{app_id}.acf")))
        .ok()
        .and_then(|text| {
            text.lines()
                .filter_map(pair)
                .find(|(key, _)| *key == "installdir")
                .map(|(_, value)| value)
        });
    [installed.as_deref(), Some(usual_name)]
        .into_iter()
        .flatten()
        .map(|name| apps.join("common").join(name))
        .find(|folder| detect_game_folder(folder) == Some(game))
}

/// Games installed in any library of the given Steam folders.
pub fn find_games_in(steam_folders: &[PathBuf]) -> Vec<(Game, PathBuf)> {
    let mut libraries: Vec<PathBuf> = Vec::new();
    for steam in steam_folders {
        libraries.push(steam.clone());
        for file in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
            if let Ok(text) = std::fs::read_to_string(steam.join(file)) {
                libraries.extend(library_paths(&text));
            }
        }
    }
    GAMES
        .into_iter()
        .filter_map(|(game, app_id, name)| {
            libraries
                .iter()
                .find_map(|library| game_in_library(library, game, app_id, name))
                .map(|folder| (game, folder))
        })
        .collect()
}

#[cfg(not(windows))]
fn steam_folders() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/root",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        "snap/steam/common/.local/share/Steam",
    ]
    .iter()
    .map(|folder| home.join(folder))
    .collect()
}

#[cfg(windows)]
fn steam_folders() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let registry = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .and_then(|output| registry_value(&String::from_utf8_lossy(&output.stdout)));
    let programs = ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|folder| PathBuf::from(folder).join("Steam"));
    registry.into_iter().chain(programs).collect()
}

/// The path in the output of `reg query`.
#[cfg(any(windows, test))]
fn registry_value(output: &str) -> Option<PathBuf> {
    let value = output.lines().find_map(|line| line.split_once("REG_SZ"))?.1.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

pub fn find_games() -> Vec<(Game, PathBuf)> {
    find_games_in(&steam_folders())
}

/// True when the stored folder of `game` still holds that game.
pub fn has_game(config: &ResalinatedConfig, game: Game) -> bool {
    config
        .game_path(game)
        .is_some_and(|path| detect_game_folder(path) == Some(game))
}

pub fn games_missing(config: &ResalinatedConfig) -> bool {
    GAMES.iter().any(|(game, ..)| !has_game(config, *game))
}

/// Store the found folders for games without a working one. Returns the games that were filled in.
pub fn fill_missing(config: &mut ResalinatedConfig, found: Vec<(Game, PathBuf)>) -> Vec<Game> {
    let mut filled = Vec::new();
    for (game, folder) in found {
        if !has_game(config, game) {
            config.set_game_path(game, folder);
            filled.push(game);
        }
    }
    filled
}

/// What the program that is not tied to one game opens when no game is remembered.
#[derive(Debug, PartialEq, Eq)]
pub enum FirstGame {
    Open(Edition),
    Ask,
}

/// `first_open` means no game folder was stored before detection.
pub fn first_game(config: &ResalinatedConfig, first_open: bool) -> FirstGame {
    match (has_game(config, Game::Sas1), has_game(config, Game::Sas2)) {
        (true, false) => FirstGame::Open(Edition::Sas1),
        (true, true) if first_open => FirstGame::Ask,
        _ => FirstGame::Open(Edition::Sas2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn install(library: &Path, folder: &str, game: Game) -> PathBuf {
        let root = library.join("steamapps/common").join(folder);
        let file = match game {
            Game::Sas1 => "loot/data/enhanced/loot.zlx",
            Game::Sas2 => "Loot/data/loot.zls",
        };
        fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        fs::write(root.join(file), []).unwrap();
        root
    }

    #[test]
    fn finds_games_across_libraries_and_keeps_working_paths() {
        let root = std::env::temp_dir().join(format!("resalinated-steam-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (steam, other) = (root.join("Steam"), root.join("other"));
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        let folders = [root.join("missing"), steam.clone()];
        assert!(find_games_in(&folders).is_empty());

        let mut config = ResalinatedConfig::default();
        assert_eq!(first_game(&config, true), FirstGame::Open(Edition::Sas2));

        // Sanctuary is in a second library under a renamed folder.
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                other.display()
            ),
        )
        .unwrap();
        let sas1 = install(&other, "Renamed", Game::Sas1);
        assert!(find_games_in(&folders).is_empty());
        fs::write(
            other.join("steamapps/appmanifest_283640.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"283640\"\n\t\"installdir\"\t\t\"Renamed\"\n}\n",
        )
        .unwrap();
        assert_eq!(find_games_in(&folders), [(Game::Sas1, sas1.clone())]);
        assert_eq!(fill_missing(&mut config, find_games_in(&folders)), [Game::Sas1]);
        assert_eq!(first_game(&config, true), FirstGame::Open(Edition::Sas1));
        assert!(games_missing(&config));

        // An outdated path is replaced and a working one stays.
        let sas2 = install(&steam, "Project Mage", Game::Sas2);
        let own = install(&root.join("own"), "Copy", Game::Sas1);
        config.set_game_path(Game::Sas1, own.clone());
        config.set_game_path(Game::Sas2, root.join("gone"));
        assert_eq!(fill_missing(&mut config, find_games_in(&folders)), [Game::Sas2]);
        assert_eq!(config.sas1_game_path, Some(own));
        assert_eq!(config.sas2_game_path, Some(sas2));
        assert!(!games_missing(&config));
        assert_eq!(first_game(&config, true), FirstGame::Ask);
        assert_eq!(first_game(&config, false), FirstGame::Open(Edition::Sas2));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_windows_paths() {
        let new = "\t\t\"path\"\t\t\"D:\\\\Steam Library\"\n\t\t\t\"283640\"\t\t\"123456\"\n";
        assert_eq!(library_paths(new), [PathBuf::from("D:\\Steam Library")]);
        assert_eq!(library_paths("\t\"1\"\t\t\"E:\\\\Games\"\n"), [PathBuf::from("E:\\Games")]);
        let output = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n\r\n";
        assert_eq!(registry_value(output), Some(PathBuf::from("c:/program files (x86)/steam")));
        assert_eq!(registry_value("ERROR: not found"), None);
    }
}
