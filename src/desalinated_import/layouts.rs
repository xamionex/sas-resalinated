//! Finds out how a mod folder is laid out. One download can mix several layouts.

use super::world::files_below;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Row files of a weapon pack and the loot category they belong to.
pub const PACK_FILES: [(&str, usize); 8] = [
    ("weapons.txt", 0),
    ("shields.txt", 1),
    ("armors.txt", 2),
    ("rings.txt", 3),
    ("consumables.txt", 4),
    ("magics.txt", 5),
    ("keys.txt", 6),
    ("materials.txt", 7),
];

/// Data files the game reads, by folder and extension.
const GAME_FILES: [(&str, &str); 7] = [
    ("loot/data", "zlx"),
    ("monsters/data", "zox"),
    ("dialog/data", "zdx"),
    ("map/data", "zax"),
    ("skilltree/data", "zsx"),
    ("character/data", "zsx"),
    ("texturesheet/data", "zcm"),
];

#[derive(Debug, Default)]
pub struct Layout {
    /// Folder of Desalinated rows and whether it is the 2.1 format.
    pub gamedata: Option<(PathBuf, bool)>,
    /// Folders with rows to paste into Desalinated.
    pub packs: Vec<PathBuf>,
    /// Game data files and their path inside the game folder.
    pub game_files: Vec<(PathBuf, String)>,
    pub maps: Vec<PathBuf>,
    pub has_textures: bool,
}

impl Layout {
    pub fn is_empty(&self) -> bool {
        self.gamedata.is_none()
            && self.packs.is_empty()
            && self.game_files.is_empty()
            && self.maps.is_empty()
            && !self.has_textures
    }
}

/// Path of a data file inside the game folder, or None when the file is not one the game reads.
pub fn game_relative(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let lower = path.to_ascii_lowercase();
    GAME_FILES.iter().find_map(|(folder, extension)| {
        let start = lower.rfind(&format!("{folder}/"))?;
        let bounded = start == 0 || lower.as_bytes()[start - 1] == b'/';
        (bounded && lower.ends_with(&format!(".{extension}"))).then(|| lower[start..].to_string())
    })
}

/// True for a file name inside a download that this importer can use.
pub fn recognizes(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let file = path.rsplit('/').next().unwrap_or("");
    path.contains("gamedata/")
        || PACK_FILES.iter().any(|(name, _)| *name == file)
        || file.ends_with(".xnb")
        || file.ends_with(".zax")
        || game_relative(&path).is_some()
}

fn is_data_root(dir: &Path) -> bool {
    [
        "loot/weapons.sjson",
        "loot/armors.sjson",
        "loot/consumables.sjson",
        "loot/magics.sjson",
    ]
    .iter()
    .chain(&[
        "characters",
        "hits",
        "monsters/monsters.sjson",
        "dialog/dialog.sjson",
        "rules",
        "loot",
    ])
    .any(|name| dir.join(name).exists())
}

fn data_root(source: &Path) -> Option<(PathBuf, bool)> {
    // Several versions or mods can sit in one download. The newest format wins, then the shortest path.
    let mut roots: BTreeSet<(bool, usize, PathBuf)> = BTreeSet::new();
    let mut add = |dir: PathBuf| {
        if is_data_root(&dir) {
            let legacy = dir.file_name().is_some_and(|name| name == "2.1")
                || dir.join("rules/rules.sjson").exists();
            roots.insert((legacy, dir.components().count(), dir));
        }
    };
    for file in files_below(source, "sjson") {
        let versioned = file.ancestors().find(|dir| {
            dir.parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name.eq_ignore_ascii_case("gamedata"))
        });
        if let Some(dir) = versioned {
            add(dir.to_path_buf());
        }
    }
    add(source.to_path_buf());
    roots
        .into_iter()
        .next()
        .map(|(legacy, _, dir)| (dir, legacy))
}

pub fn detect(source: &Path) -> Layout {
    let mut packs = BTreeSet::new();
    for path in files_below(source, "txt") {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if PACK_FILES.iter().any(|(file, _)| *file == name)
            && let Some(dir) = path.parent()
        {
            packs.insert(dir.to_path_buf());
        }
    }
    let mut game_files = Vec::new();
    for extension in ["zlx", "zox", "zdx", "zax", "zsx", "zcm"] {
        for path in files_below(source, extension) {
            let inside = path
                .strip_prefix(source)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            if let Some(relative) = game_relative(&inside) {
                game_files.push((path, relative));
            }
        }
    }
    let maps = files_below(source, "zax")
        .into_iter()
        .filter(|path| !game_files.iter().any(|(known, _)| known == path))
        .collect();
    Layout {
        gamedata: data_root(source),
        packs: packs.into_iter().collect(),
        game_files,
        maps,
        has_textures: !files_below(source, "xnb").is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_game_files_below_any_folder() {
        assert_eq!(
            game_relative("Some Mod/Loot/data/Enhanced/loot.zlx").as_deref(),
            Some("loot/data/enhanced/loot.zlx")
        );
        assert_eq!(game_relative("mod/myloot/data/loot.zlx"), None);
        assert!(recognizes("Pack/weapons.txt"));
        assert!(!recognizes("Pack/readme.txt"));
    }
}
