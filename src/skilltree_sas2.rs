//! Salt and Sacrifice skill tree editor state and edit helpers.

use crate::anim_history::{AnimHistory, HistorySignature};
use crate::skilltree::{
    IssueLevel, MAX_SKILL_NODES, SKILLTREE_LANGUAGE_NAMES, SkillTreeDrag, SkillTreeIssue,
    export_nodes_localization, import_nodes_localization,
};
use crate::tabs::transform::{Handles, Placement};
use eframe::egui::{Pos2, TextureHandle, Vec2};
use sas_parser::sas1::skilltree_ext::SkillTreeExtFile;
use sas_parser::skilltree::{SkillImg, SkillNode, SkillTreeCatalog};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const SAS2_SKILLTREE_REL: &str = "SkillTree/data/skilltree.zsx";
pub const SAS2_SKILLTREE_WORKING_REL: &str = "SkillTree/data/skilltree.zsx";

#[derive(Clone, Debug)]
pub struct LogosCell {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub origin_x: f32,
    pub origin_y: f32,
}

/// Where the SaS2 working skill tree lives in the shared preset working folder.
pub fn skilltree_working_path() -> PathBuf {
    crate::assets::working_root_for(sas_parser::Game::Sas2).join(SAS2_SKILLTREE_WORKING_REL)
}

/// Where the game's own SaS2 skill tree lives.
pub fn skilltree_game_path(root: &Path) -> PathBuf {
    root.join(SAS2_SKILLTREE_REL)
}

/// Load path: working override first, then the game file.
pub fn skilltree_load_path(root: &Path) -> PathBuf {
    let working = skilltree_working_path();
    if working.exists() {
        return working;
    }
    let game = skilltree_game_path(root);
    if game.exists() {
        return game;
    }
    root.join("Skilltree/data/skilltree.zsx")
}

/// Effective tree used by the game and save editor: loader override first.
pub fn skilltree_override_path(game_root: &Path) -> PathBuf {
    game_root
        .join("BepInEx/config/amione.SaS2Resalter")
        .join(SAS2_SKILLTREE_REL)
}

fn unique_node_name(catalog: &SkillTreeCatalog, base: &str) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "new_node" } else { base };
    let stem = match base.rsplit_once('_') {
        Some((head, tail))
            if !head.is_empty() && !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) =>
        {
            head.to_string()
        }
        _ => base.to_string(),
    };
    let mut suffix = catalog.nodes.len();
    loop {
        let candidate = format!("{}_{}", stem, suffix);
        if !catalog.nodes.iter().any(|node| node.name == candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

fn blank_languages(value: &str) -> Vec<String> {
    let mut out = vec![String::new(); SKILLTREE_LANGUAGE_NAMES.len()];
    if let Some(first) = out.first_mut() {
        *first = value.to_string();
    }
    out
}

pub fn add_node(catalog: &mut SkillTreeCatalog, loc: (f32, f32)) -> Option<usize> {
    if catalog.nodes.len() >= MAX_SKILL_NODES {
        return None;
    }
    let id = catalog.nodes.len();
    let name = unique_node_name(catalog, "new_node");
    catalog.nodes.push(SkillNode {
        id,
        name,
        titles: blank_languages("New Skill"),
        descriptions: blank_languages("New Description"),
        base_descriptions: blank_languages(""),
        node_type: 0,
        value: 1,
        cost: 1,
        parents: [-1, -1],
        loc_x: loc.0,
        loc_y: loc.1,
    });
    Some(id)
}

pub fn duplicate_node(
    catalog: &mut SkillTreeCatalog,
    source: usize,
) -> Result<Option<usize>, String> {
    let Some(original) = catalog.nodes.get(source).cloned() else {
        return Err("No node selected.".to_string());
    };
    let new_name = unique_node_name(catalog, &original.name);
    let mut copy = original;
    copy.name = new_name;
    copy.loc_x += 80.0;
    copy.loc_y += 80.0;
    if let Some(slot) = catalog.nodes.iter().position(|node| node.node_type < 0) {
        copy.id = slot;
        catalog.nodes[slot] = copy;
        return Ok(Some(slot));
    }
    if catalog.nodes.len() >= MAX_SKILL_NODES {
        return Err(format!(
            "The game saves only {} tree unlock slots.",
            MAX_SKILL_NODES
        ));
    }
    copy.id = catalog.nodes.len();
    catalog.nodes.push(copy);
    Ok(Some(catalog.nodes.len() - 1))
}

/// Soft delete: type -1 is skipped by the game's SkillTreeDraw and safe once parents are cleared.
pub fn disable_node(catalog: &mut SkillTreeCatalog, index: usize) -> Result<(), String> {
    let Some(node) = catalog.nodes.get_mut(index) else {
        return Err("No node selected.".to_string());
    };
    node.node_type = -1;
    node.parents = [-1, -1];
    for other in &mut catalog.nodes {
        for parent in &mut other.parents {
            if *parent == index as i32 {
                *parent = -1;
            }
        }
    }
    Ok(())
}

pub fn enable_node(catalog: &mut SkillTreeCatalog, index: usize) -> Result<(), String> {
    let Some(node) = catalog.nodes.get_mut(index) else {
        return Err("No node selected.".to_string());
    };
    if node.node_type < 0 {
        node.node_type = 0;
    }
    Ok(())
}

pub fn set_node_parent(
    catalog: &mut SkillTreeCatalog,
    child: usize,
    slot: usize,
    parent: i32,
) -> Result<(), String> {
    if slot >= 2 {
        return Err("Parent slot must be 0 or 1.".to_string());
    }
    if catalog.nodes.get(child).is_none() {
        return Err("No node selected.".to_string());
    }
    if parent < 0 {
        catalog.nodes[child].parents[slot] = -1;
        return Ok(());
    }
    let parent_index = parent as usize;
    let Some(parent_node) = catalog.nodes.get(parent_index) else {
        return Err(format!("Parent node {} does not exist.", parent));
    };
    if parent_index == child {
        return Err("A node cannot be its own parent.".to_string());
    }
    if parent_node.node_type < 0 {
        return Err("Disabled nodes cannot be parents.".to_string());
    }
    let mut stack = vec![parent_index];
    let mut seen = HashSet::new();
    while let Some(index) = stack.pop() {
        if index == child {
            return Err("That parent would create a parent cycle.".to_string());
        }
        if !seen.insert(index) {
            continue;
        }
        if let Some(node) = catalog.nodes.get(index) {
            for parent in node.parents {
                if parent >= 0 && (parent as usize) < catalog.nodes.len() {
                    stack.push(parent as usize);
                }
            }
        }
    }
    catalog.nodes[child].parents[slot] = parent;
    Ok(())
}

pub fn toggle_node_parent(
    catalog: &mut SkillTreeCatalog,
    child: usize,
    hovered: usize,
) -> Result<bool, String> {
    if child == hovered {
        catalog.nodes[child].parents = [-1, -1];
        return Ok(true);
    }
    if let Some(slot) = catalog.nodes[child]
        .parents
        .iter()
        .position(|parent| *parent < 0)
    {
        set_node_parent(catalog, child, slot, hovered as i32)?;
        return Ok(true);
    }
    if catalog.nodes[child]
        .parents
        .iter()
        .any(|parent| *parent == hovered as i32)
    {
        return Ok(false);
    }
    Err("Both parent slots are already used.".to_string())
}

pub fn add_image(catalog: &mut SkillTreeCatalog, cell: i32, loc: (f32, f32)) -> usize {
    catalog.imgs.push(SkillImg {
        img: cell,
        loc_x: loc.0,
        loc_y: loc.1,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    });
    catalog.imgs.len() - 1
}

pub fn move_image(catalog: &mut SkillTreeCatalog, from: usize, to: usize) -> Option<usize> {
    if from >= catalog.imgs.len() || to >= catalog.imgs.len() || from == to {
        return None;
    }
    let image = catalog.imgs.remove(from);
    catalog.imgs.insert(to, image);
    Some(to)
}

pub fn delete_image(catalog: &mut SkillTreeCatalog, index: usize) -> bool {
    if index >= catalog.imgs.len() {
        return false;
    }
    catalog.imgs.remove(index);
    true
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkillTreeSas2Snapshot {
    pub catalog: SkillTreeCatalog,
    pub ext: SkillTreeExtFile,
}

/// Node types 0 to 8 give stats and can have more than one rank.
pub fn is_stat_node(node: &SkillNode) -> bool {
    (0..=8).contains(&node.node_type)
}

/// Extension key like the SaS1 editor: the name, or `name@index` for shared names.
pub fn extension_key(catalog: &SkillTreeCatalog, index: usize) -> Option<String> {
    let node = catalog.nodes.get(index)?;
    let shared = catalog.nodes.iter().filter(|other| other.name == node.name).count() > 1;
    Some(if shared {
        format!("{}@{}", node.name, index)
    } else {
        node.name.clone()
    })
}

/// The max rank set for a node, looked up the way the loader does.
pub fn max_rank_override(ext: &SkillTreeExtFile, node: &SkillNode) -> Option<i32> {
    ext.nodes
        .get(&format!("{}@{}", node.name, node.id))
        .or_else(|| ext.nodes.get(&node.name))
        .and_then(|entry| entry.max_level)
}

fn history_hash(catalog: &SkillTreeCatalog, ext: &SkillTreeExtFile) -> u64 {
    let mut hasher = DefaultHasher::new();
    catalog_hash(catalog).hash(&mut hasher);
    for (key, entry) in &ext.nodes {
        key.hash(&mut hasher);
        entry.max_level.hash(&mut hasher);
        for affix in &entry.affixes {
            (affix.rank, &affix.eid, &affix.value, &affix.duration, &affix.property).hash(&mut hasher);
        }
    }
    hasher.finish()
}

pub fn catalog_hash(catalog: &SkillTreeCatalog) -> u64 {
    let mut hasher = DefaultHasher::new();
    catalog.nodes.len().hash(&mut hasher);
    for node in &catalog.nodes {
        node.name.hash(&mut hasher);
        node.titles.hash(&mut hasher);
        node.descriptions.hash(&mut hasher);
        node.base_descriptions.hash(&mut hasher);
        node.node_type.hash(&mut hasher);
        node.value.hash(&mut hasher);
        node.cost.hash(&mut hasher);
        node.parents.hash(&mut hasher);
        node.loc_x.to_bits().hash(&mut hasher);
        node.loc_y.to_bits().hash(&mut hasher);
    }
    catalog.imgs.len().hash(&mut hasher);
    for image in &catalog.imgs {
        image.img.hash(&mut hasher);
        image.loc_x.to_bits().hash(&mut hasher);
        image.loc_y.to_bits().hash(&mut hasher);
        image.rotation.to_bits().hash(&mut hasher);
        image.scale_x.to_bits().hash(&mut hasher);
        image.scale_y.to_bits().hash(&mut hasher);
    }
    catalog.trailing.len().hash(&mut hasher);
    hasher.finish()
}

fn node_in_parent_cycle(catalog: &SkillTreeCatalog, start: usize) -> bool {
    let Some(node) = catalog.nodes.get(start) else {
        return false;
    };
    for parent in node.parents {
        if parent < 0 {
            continue;
        }
        let parent = parent as usize;
        if parent == start || parent_reaches(catalog, parent, start) {
            return true;
        }
    }
    false
}

fn parent_reaches(catalog: &SkillTreeCatalog, from: usize, target: usize) -> bool {
    let mut stack = vec![from];
    let mut seen = HashSet::new();
    while let Some(index) = stack.pop() {
        if index == target {
            return true;
        }
        if !seen.insert(index) {
            continue;
        }
        let Some(node) = catalog.nodes.get(index) else {
            continue;
        };
        for parent in node.parents {
            if parent >= 0 && (parent as usize) < catalog.nodes.len() {
                stack.push(parent as usize);
            }
        }
    }
    false
}

pub fn validate_catalog(catalog: &SkillTreeCatalog) -> Vec<SkillTreeIssue> {
    let mut issues = Vec::new();
    let count = catalog.nodes.len();
    if count > MAX_SKILL_NODES {
        issues.push(SkillTreeIssue::error(
            None,
            format!(
                "The game saves only {} tree unlock slots, but this tree has {} nodes.",
                MAX_SKILL_NODES, count
            ),
        ));
    }
    let mut names: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, node) in catalog.nodes.iter().enumerate() {
        names.entry(node.name.as_str()).or_default().push(index);
    }
    let duplicate_names: Vec<&str> = names
        .iter()
        .filter(|(_, indices)| indices.len() > 1)
        .map(|(name, _)| *name)
        .collect();
    if !duplicate_names.is_empty() {
        let mut sorted = duplicate_names.clone();
        sorted.sort_unstable();
        issues.push(SkillTreeIssue::warning(
            None,
            format!(
                "{} duplicate node-name group(s) exist ({}).",
                sorted.len(),
                sorted.join(", ")
            ),
        ));
    }
    for (index, node) in catalog.nodes.iter().enumerate() {
        if node.node_type < -1 || node.node_type >= 32 {
            issues.push(SkillTreeIssue::error(
                Some(index),
                format!(
                    "Node {} type {} is outside 0-31 and not the disabled -1 value.",
                    index, node.node_type
                ),
            ));
        }
        for (slot, parent) in node.parents.iter().enumerate() {
            let parent = *parent;
            if parent < 0 {
                continue;
            }
            if parent as usize >= count {
                issues.push(SkillTreeIssue::error(
                    Some(index),
                    format!(
                        "Node {} parent slot {} points to missing node {}.",
                        index, slot, parent
                    ),
                ));
            } else if parent as usize == index {
                issues.push(SkillTreeIssue::error(
                    Some(index),
                    format!("Node {} is its own parent.", index),
                ));
            }
        }
        if node_in_parent_cycle(catalog, index) {
            issues.push(SkillTreeIssue::warning(
                Some(index),
                format!(
                    "Node {} is part of a parent cycle. The game tolerates existing cycles, but new links should stay acyclic.",
                    index
                ),
            ));
        }
        if node.node_type < 0 {
            continue;
        }
        if node.titles.first().is_none_or(String::is_empty) {
            issues.push(SkillTreeIssue::warning(
                Some(index),
                format!("Node {} has no English title.", index),
            ));
        }
        if node.descriptions.first().is_none_or(String::is_empty) {
            issues.push(SkillTreeIssue::warning(
                Some(index),
                format!("Node {} has no English description.", index),
            ));
        }
    }
    for (index, image) in catalog.imgs.iter().enumerate() {
        if image.img < 0 {
            issues.push(SkillTreeIssue::error(
                None,
                format!("Background image {} has an invalid cell index {}.", index, image.img),
            ));
        }
    }
    issues
}

pub struct SkillTreeSas2Editor {
    pub root: Option<PathBuf>,
    pub catalog: Option<SkillTreeCatalog>,
    pub vanilla: Option<SkillTreeCatalog>,
    pub dirty: bool,
    pub status: String,
    pub selected_node: Option<usize>,
    pub selected_nodes: BTreeSet<usize>,
    pub language: usize,
    pub scroll: Vec2,
    pub zoom: f32,
    pub image_mode: bool,
    pub selected_image: Option<usize>,
    pub palette_search: String,
    pub palette_selected: Option<usize>,
    pub node_search: String,
    pub show_incomplete: bool,
    pub history: AnimHistory<SkillTreeSas2Snapshot>,
    pub pending_undo: bool,
    pub pending_redo: bool,
    pub interface_tex: Option<TextureHandle>,
    pub interface_size: [usize; 2],
    pub logos_tex: Option<TextureHandle>,
    pub logos_size: [usize; 2],
    pub logos_cells: Vec<Option<LogosCell>>,
    pub texture_root: Option<PathBuf>,
    pub box_select: Option<(Pos2, Pos2)>,
    pub drag_mode: SkillTreeDrag,
    /// Move, resize or rotate drag of a background image.
    pub image_handles: Handles<(usize, Placement)>,
    pub frame_all_requested: bool,
    pub choice_picker: crate::tabs::picker::ChoicePicker,
    pub localization: LocalizationUi,
    /// Max ranks and rank bonuses of the preset, saved as skilltree_ext.json.
    pub ext: SkillTreeExtFile,
}

/// Windows for the language table and the JSON exchange.
#[derive(Clone, Debug, Default)]
pub struct LocalizationUi {
    pub table_open: bool,
    pub json_open: bool,
    pub text: String,
    pub path: String,
}

impl Default for SkillTreeSas2Editor {
    fn default() -> Self {
        Self {
            root: None,
            catalog: None,
            vanilla: None,
            dirty: false,
            status: String::new(),
            selected_node: None,
            selected_nodes: BTreeSet::new(),
            language: 0,
            scroll: Vec2::ZERO,
            zoom: 0.3,
            image_mode: false,
            selected_image: None,
            palette_search: String::new(),
            palette_selected: None,
            node_search: String::new(),
            show_incomplete: false,
            history: AnimHistory::default(),
            pending_undo: false,
            pending_redo: false,
            interface_tex: None,
            interface_size: [0, 0],
            logos_tex: None,
            logos_size: [0, 0],
            logos_cells: Vec::new(),
            texture_root: None,
            box_select: None,
            drag_mode: SkillTreeDrag::None,
            image_handles: Handles::default(),
            frame_all_requested: false,
            choice_picker: Default::default(),
            localization: Default::default(),
            ext: Default::default(),
        }
    }
}

impl SkillTreeSas2Editor {
    pub fn export_localization(&self) -> Result<String, String> {
        self.catalog
            .as_ref()
            .map(|catalog| export_nodes_localization(&catalog.nodes))
            .ok_or_else(|| "No skill tree loaded.".to_string())
    }

    /// Apply a localization exchange file, matched like the SaS1 editor.
    pub fn import_localization(&mut self, text: &str) {
        let result = self
            .catalog
            .as_mut()
            .ok_or_else(|| "No skill tree loaded.".to_string())
            .and_then(|catalog| import_nodes_localization(&mut catalog.nodes, text));
        match result {
            Ok(summary) => {
                self.dirty |= summary.updated > 0;
                let mut message = format!(
                    "Applied localization: {} updated, {} unchanged",
                    summary.updated, summary.unchanged
                );
                if !summary.skipped.is_empty() {
                    message.push_str(&format!(
                        ", {} skipped ({})",
                        summary.skipped.len(),
                        summary.skipped.join(", ")
                    ));
                }
                message.push('.');
                self.status = message;
            }
            Err(error) => self.status = error,
        }
    }

    pub fn reload(&mut self, root: &Path) {
        *self = Self {
            root: Some(root.to_path_buf()),
            ext: std::mem::take(&mut self.ext),
            ..Default::default()
        };
        let game_path = skilltree_game_path(root);
        let vanilla = match SkillTreeCatalog::load(&game_path) {
            Ok(catalog) => catalog,
            Err(error) => {
                self.status = format!("Failed to load {}: {error}", game_path.display());
                return;
            }
        };
        let load_path = skilltree_load_path(root);
        let (catalog, status) = if load_path.exists() && load_path != game_path {
            match SkillTreeCatalog::load(&load_path) {
                Ok(catalog) => (
                    catalog,
                    format!("Loaded working override {}", load_path.display()),
                ),
                Err(error) => (
                    vanilla.clone(),
                    format!(
                        "Failed to load working skill tree {}: {error}; using the game file.",
                        load_path.display()
                    ),
                ),
            }
        } else {
            (vanilla.clone(), format!("Loaded {}", game_path.display()))
        };
        self.vanilla = Some(vanilla);
        self.catalog = Some(catalog);
        self.status = status;
        self.reset_history();
    }

    pub fn reset_history(&mut self) {
        if let Some(catalog) = self.catalog.as_ref() {
            let hash = history_hash(catalog, &self.ext);
            self.history.reset(
                SkillTreeSas2Snapshot {
                    catalog: catalog.clone(),
                    ext: self.ext.clone(),
                },
                hash,
            );
        }
        self.pending_undo = false;
        self.pending_redo = false;
    }

    pub fn observe_history(&mut self, signature: HistorySignature, time: f64) -> bool {
        let Self {
            catalog,
            history,
            ext,
            ..
        } = self;
        let Some(catalog) = catalog.as_ref() else {
            return false;
        };
        let hash = history_hash(catalog, ext);
        history.observe_lazy(
            hash,
            || SkillTreeSas2Snapshot {
                catalog: catalog.clone(),
                ext: ext.clone(),
            },
            signature,
            time,
        )
    }

    pub fn undo_history(&mut self) -> bool {
        let Some(catalog) = self.catalog.as_ref() else {
            return false;
        };
        let current = SkillTreeSas2Snapshot {
            catalog: catalog.clone(),
            ext: self.ext.clone(),
        };
        let hash = history_hash(&current.catalog, &current.ext);
        let Some(previous) = self.history.undo(&current, hash) else {
            return false;
        };
        self.apply_history_snapshot(previous, "Undid skill tree edit");
        true
    }

    pub fn redo_history(&mut self) -> bool {
        let Some(catalog) = self.catalog.as_ref() else {
            return false;
        };
        let current = SkillTreeSas2Snapshot {
            catalog: catalog.clone(),
            ext: self.ext.clone(),
        };
        let hash = history_hash(&current.catalog, &current.ext);
        let Some(next) = self.history.redo(&current, hash) else {
            return false;
        };
        self.apply_history_snapshot(next, "Redid skill tree edit");
        true
    }

    fn apply_history_snapshot(&mut self, snapshot: SkillTreeSas2Snapshot, message: &str) {
        self.catalog = Some(snapshot.catalog);
        self.ext = snapshot.ext;
        self.dirty = true;
        self.box_select = None;
        self.drag_mode = SkillTreeDrag::None;
        self.image_handles.clear();
        self.clamp_selection();
        self.status = message.to_string();
    }

    pub fn clamp_selection(&mut self) {
        let Some(catalog) = self.catalog.as_ref() else {
            self.selected_node = None;
            self.selected_nodes.clear();
            self.selected_image = None;
            return;
        };
        if self
            .selected_node
            .is_some_and(|index| index >= catalog.nodes.len())
        {
            self.selected_node = None;
            self.selected_nodes.clear();
        }
        let node_count = catalog.nodes.len();
        self.selected_nodes.retain(|index| *index < node_count);
        if self
            .selected_image
            .is_some_and(|index| index >= catalog.imgs.len())
        {
            self.selected_image = None;
        }
    }

    pub fn select_node(&mut self, index: usize) {
        if self
            .catalog
            .as_ref()
            .is_some_and(|catalog| index < catalog.nodes.len())
        {
            self.selected_node = Some(index);
            self.selected_nodes.clear();
            self.selected_nodes.insert(index);
            self.image_mode = false;
        }
    }

    pub fn flush_to_working(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        let Some(catalog) = self.catalog.as_ref() else {
            return Err("No skill tree loaded.".to_string());
        };
        let errors: Vec<String> = validate_catalog(catalog)
            .into_iter()
            .filter(|issue| issue.level == IssueLevel::Error)
            .map(|issue| issue.message)
            .collect();
        if !errors.is_empty() {
            return Err(format!(
                "Fix the skill tree errors before saving: {}",
                errors.join(" ")
            ));
        }
        let path = skilltree_working_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let bytes = catalog.to_bytes()?;
        fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        self.dirty = false;
        self.status = format!("Saved working override {}", path.display());
        Ok(())
    }

    pub fn revert_to_vanilla(&mut self) {
        let Some(vanilla) = self.vanilla.clone() else {
            self.status = "No vanilla skill tree available.".to_string();
            return;
        };
        self.catalog = Some(vanilla);
        self.dirty = true;
        self.box_select = None;
        self.drag_mode = SkillTreeDrag::None;
        self.image_handles.clear();
        self.clamp_selection();
        self.reset_history();
        self.status = "Reverted skill tree to the game file.".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: usize, name: &str, node_type: i32) -> SkillNode {
        SkillNode {
            id,
            name: name.to_string(),
            titles: vec![name.to_string(); 13],
            descriptions: vec!["desc".to_string(); 13],
            base_descriptions: vec![String::new(); 13],
            node_type,
            value: 1,
            cost: 1,
            parents: [-1, -1],
            loc_x: 0.0,
            loc_y: 0.0,
        }
    }

    fn catalog() -> SkillTreeCatalog {
        SkillTreeCatalog {
            nodes: vec![node(0, "a", 0), node(1, "b", 9)],
            imgs: Vec::new(),
            trailing: Vec::new(),
        }
    }

    #[test]
    fn max_rank_keys_follow_shared_names_and_history() {
        let mut catalog = catalog();
        let first = catalog.nodes[0].name.clone();
        assert_eq!(extension_key(&catalog, 0), Some(first.clone()));
        catalog.nodes[1].name = first.clone();
        assert_eq!(extension_key(&catalog, 0), Some(format!("{first}@0")));
        let mut ext = SkillTreeExtFile::default();
        let before = history_hash(&catalog, &ext);
        ext.nodes.entry(format!("{first}@1")).or_default().max_level = Some(8);
        assert_eq!(max_rank_override(&ext, &catalog.nodes[1]), Some(8));
        assert_eq!(max_rank_override(&ext, &catalog.nodes[0]), None);
        assert_ne!(history_hash(&catalog, &ext), before);
    }

    #[test]
    fn localization_round_trips_and_skips_unknown_nodes() {
        let mut editor = SkillTreeSas2Editor {
            catalog: Some(catalog()),
            ..Default::default()
        };
        let exported = editor.export_localization().unwrap();
        let mut file: crate::skilltree::SkillTreeLocalization =
            serde_json::from_str(&exported).unwrap();
        file.nodes[0].titles[1] = "Translated".into();
        file.nodes[0].descriptions.clear();
        let mut unknown = file.nodes[0].clone();
        unknown.name = "missing".into();
        file.nodes.push(unknown);

        editor.import_localization(&serde_json::to_string(&file).unwrap());

        let node = &editor.catalog.as_ref().unwrap().nodes[0];
        assert_eq!(node.titles[1], "Translated");
        assert!(editor.dirty);
        assert!(editor.status.contains("1 updated"), "{}", editor.status);
        assert!(editor.status.contains("missing"), "{}", editor.status);
    }

    #[test]
    fn node_ops_handle_duplicates_disable_and_cycles() {
        let mut catalog = catalog();
        let added = add_node(&mut catalog, (10.0, 20.0)).unwrap();
        assert_eq!(added, 2);
        assert!(duplicate_node(&mut catalog, 0).unwrap().is_some());
        disable_node(&mut catalog, 0).unwrap();
        assert_eq!(catalog.nodes[0].node_type, -1);
        assert_eq!(catalog.nodes[0].parents, [-1, -1]);
        let reused = duplicate_node(&mut catalog, 1).unwrap().unwrap();
        assert_eq!(reused, 0);
        assert_eq!(catalog.nodes[0].node_type, 9);
        assert!(set_node_parent(&mut catalog, 1, 0, 2).is_ok());
        assert!(set_node_parent(&mut catalog, 2, 0, 1).is_err());
        disable_node(&mut catalog, 2).unwrap();
        assert!(enable_node(&mut catalog, 2).is_ok());
        assert_eq!(catalog.nodes[2].node_type, 0);
    }

    #[test]
    fn validation_skips_disabled_nodes_and_groups_duplicate_names() {
        let mut catalog = catalog();
        catalog.nodes.push(node(2, "a", -1));
        catalog.nodes[2].titles.clear();
        catalog.nodes[2].descriptions.clear();
        let issues = validate_catalog(&catalog);
        assert!(issues.iter().any(|issue| issue.message.contains("duplicate node-name")));
        assert!(!issues.iter().any(|issue| issue.message.contains("no English title")));
    }

    #[test]
    fn parent_cycles_are_warnings_not_save_blockers() {
        let mut catalog = catalog();
        catalog.nodes[0].parents = [1, -1];
        catalog.nodes[1].parents = [0, -1];
        let issues = validate_catalog(&catalog);
        assert!(issues.iter().any(|issue| issue.message.contains("parent cycle")));
        assert!(issues.iter().all(|issue| issue.level != IssueLevel::Error));
    }

    #[test]
    fn history_tracks_edits_and_image_ops_work() {
        let mut editor = SkillTreeSas2Editor::default();
        editor.catalog = Some(catalog());
        editor.reset_history();
        editor.catalog.as_mut().unwrap().nodes[0].loc_x = 42.0;
        let signature = HistorySignature {
            continuous: false,
            pointer_down: false,
            pointer_released: false,
            focused: 0,
        };
        assert!(editor.observe_history(signature, 0.0));
        assert!(editor.undo_history());
        assert_eq!(editor.catalog.as_ref().unwrap().nodes[0].loc_x, 0.0);
        assert!(editor.redo_history());
        assert_eq!(editor.catalog.as_ref().unwrap().nodes[0].loc_x, 42.0);

        let mut catalog = catalog();
        let a = add_image(&mut catalog, 1, (0.0, 0.0));
        let b = add_image(&mut catalog, 2, (1.0, 1.0));
        assert_eq!(move_image(&mut catalog, b, a), Some(0));
        assert!(delete_image(&mut catalog, 0));
        assert_eq!(catalog.imgs.len(), 1);
    }
}
