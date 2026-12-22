//! Salt and Sanctuary skill tree editor state, sidecar models and edit helpers.

use crate::anim_history::{AnimHistory, HistorySignature};
use crate::sas1_resalinated::Sas1State;
use crate::tabs::transform::{Handles, Placement};
use eframe::egui::{Pos2, TextureHandle, Vec2};
use sas_parser::sas1::skilltree::{SkillImg, SkillNode, SkillTreeCatalog};
pub use sas_parser::sas1::skilltree_ext::{
    SKILLTREE_EXT_FILE, SKILLTREE_SCHEMA_VERSION, SkillAffixExt, SkillNodeExt, SkillTreeExtFile,
    effective_max_level, extension_for_node, extension_key, has_duplicate_name,
    merge_skilltree_ext, parse_extension_key,
};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const SKILLTREE_LANGUAGE_COUNT: usize = 13;
/// The game saves tree unlocks in a fixed 500 entry array.
pub const MAX_SKILL_NODES: usize = 500;
pub const SKILLTREE_LOCALIZATION_SCHEMA: u32 = 1;

pub const SKILLTREE_LANGUAGE_NAMES: [&str; SKILLTREE_LANGUAGE_COUNT] = [
    "English",
    "French",
    "Italian",
    "German",
    "Spanish",
    "Portuguese",
    "Japanese",
    "Chinese",
    "Korean",
    "Russian",
    "Polish",
    "Chinese (Traditional)",
    "Unused",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueLevel {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillTreeIssue {
    pub level: IssueLevel,
    pub node: Option<usize>,
    pub message: String,
}

impl SkillTreeIssue {
    pub(crate) fn error(node: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            level: IssueLevel::Error,
            node,
            message: message.into(),
        }
    }

    pub(crate) fn warning(node: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            level: IssueLevel::Warning,
            node,
            message: message.into(),
        }
    }
}

/// Structural errors block saving; warnings keep the editor usable.
pub fn validate_skilltree(
    catalog: &SkillTreeCatalog,
    ext: &SkillTreeExtFile,
) -> Vec<SkillTreeIssue> {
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
                "{} duplicate node-name group(s) exist ({}). Use name@index keys to target one duplicate; plain name keys apply to every node with that name.",
                sorted.len(),
                sorted.join(", ")
            ),
        ));
    }

    for (index, node) in catalog.nodes.iter().enumerate() {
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
            issues.push(SkillTreeIssue::error(
                Some(index),
                format!("Node {} is part of a parent cycle.", index),
            ));
        }
        if node.img < 0 {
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
        if node.is_extended_type() {
            issues.push(SkillTreeIssue::warning(
                Some(index),
                format!(
                    "Node {} uses extended type {} ({}). Gameplay effects need loader support; the editor stores it safely.",
                    index,
                    node.node_type,
                    node.type_name()
                ),
            ));
        }
    }

    for (key, entry) in &ext.nodes {
        let (name, index_spec) = parse_extension_key(key);
        let matching: Vec<usize> = if let Some(index) = index_spec {
            match catalog.nodes.get(index) {
                Some(node) if node.name == name => vec![index],
                Some(node) => {
                    issues.push(SkillTreeIssue::error(
                        None,
                        format!(
                            "Extension key '{}' points at node {}, whose name is '{}'.",
                            key, index, node.name
                        ),
                    ));
                    Vec::new()
                }
                None => {
                    issues.push(SkillTreeIssue::error(
                        None,
                        format!(
                            "Extension key '{}' points at missing node index {}.",
                            key, index
                        ),
                    ));
                    Vec::new()
                }
            }
        } else {
            catalog
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| node.name == name)
                .map(|(index, _)| index)
                .collect()
        };
        if matching.is_empty() && index_spec.is_none() {
            issues.push(SkillTreeIssue::warning(
                None,
                format!("skilltree_ext.json entry '{}' has no matching node.", key),
            ));
        }
        let node_index = matching.first().copied();
        let max_level = entry.max_level.filter(|max| *max > 0);
        if let Some(max) = entry.max_level
            && max <= 0
        {
            issues.push(SkillTreeIssue::error(
                node_index,
                format!(
                    "Extension '{}' has max_level {}, must be 1 or more.",
                    key, max
                ),
            ));
        }
        if let Some(max) = entry.max_level
            && max > 99
        {
            issues.push(SkillTreeIssue::warning(
                node_index,
                format!("Extension '{}' has a very high max_level {}.", key, max),
            ));
        }
        for (affix_index, affix) in entry.affixes.iter().enumerate() {
            if affix.eid.trim().is_empty() {
                issues.push(SkillTreeIssue::warning(
                    node_index,
                    format!(
                        "Affix {} on '{}' has no eid and will be ignored.",
                        affix_index, key
                    ),
                ));
            }
            if affix.rank < 1 {
                issues.push(SkillTreeIssue::error(
                    node_index,
                    format!(
                        "Affix {} on '{}' has rank {}, must be 1 or more.",
                        affix_index, key, affix.rank
                    ),
                ));
            } else if let Some(max) = max_level
                && affix.rank > max
            {
                issues.push(SkillTreeIssue::warning(
                    node_index,
                    format!(
                        "Affix {} on '{}' uses rank {} above max_level {}.",
                        affix_index, key, affix.rank, max
                    ),
                ));
            }
        }
    }
    issues
}

/// True when `start` can reach itself by following parent links.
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
    let mut out = vec![String::new(); SKILLTREE_LANGUAGE_COUNT];
    if let Some(first) = out.first_mut() {
        *first = value.to_string();
    }
    out
}

/// Append a blank node at the given world location. Returns None when the 500 node limit is hit.
pub fn add_skill_node(catalog: &mut SkillTreeCatalog, loc: (f32, f32)) -> Option<usize> {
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
        img: 0,
    });
    Some(id)
}

/// Clone a node, reusing the first disabled slot like Salt Tools before appending.
pub fn duplicate_skill_node(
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
    if let Some(slot) = catalog.nodes.iter().position(|node| node.img < 0) {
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

/// Soft delete: hide the node (img -1) and clear parent links pointing at it.
pub fn disable_skill_node(catalog: &mut SkillTreeCatalog, index: usize) -> Result<(), String> {
    let Some(node) = catalog.nodes.get_mut(index) else {
        return Err("No node selected.".to_string());
    };
    node.img = -1;
    for other in &mut catalog.nodes {
        for parent in &mut other.parents {
            if *parent == index as i32 {
                *parent = -1;
            }
        }
    }
    Ok(())
}

pub fn enable_skill_node(catalog: &mut SkillTreeCatalog, index: usize) -> Result<(), String> {
    let Some(node) = catalog.nodes.get_mut(index) else {
        return Err("No node selected.".to_string());
    };
    if node.img < 0 {
        node.img = 0;
    }
    Ok(())
}

/// Link a parent while rejecting missing, disabled and cyclic parents.
pub fn set_skill_node_parent(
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
    if parent_node.img < 0 {
        return Err("Disabled nodes cannot be parents.".to_string());
    }
    // Walk up every parent branch; reaching the child means a cycle.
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

/// Toggle a parent the way Salt Tools' Ctrl-click does.
pub fn toggle_skill_node_parent(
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
        set_skill_node_parent(catalog, child, slot, hovered as i32)?;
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

/// Add a background image layer at a world location using a logosegs cell index.
pub fn add_skill_image(catalog: &mut SkillTreeCatalog, cell: i32, loc: (f32, f32)) -> usize {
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

pub fn move_skill_image(catalog: &mut SkillTreeCatalog, from: usize, to: usize) -> Option<usize> {
    if from >= catalog.imgs.len() || to >= catalog.imgs.len() || from == to {
        return None;
    }
    let image = catalog.imgs.remove(from);
    catalog.imgs.insert(to, image);
    Some(to)
}

pub fn delete_skill_image(catalog: &mut SkillTreeCatalog, index: usize) -> bool {
    if index >= catalog.imgs.len() {
        return false;
    }
    catalog.imgs.remove(index);
    true
}

/// One node's localized text in the exchange file, with all 13 language slots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillNodeLocalization {
    pub index: usize,
    pub name: String,
    #[serde(default)]
    pub titles: Vec<String>,
    #[serde(default)]
    pub descriptions: Vec<String>,
    #[serde(default)]
    pub base_descriptions: Vec<String>,
}

/// Exchange file for skill tree localization, matching every language slot per node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillTreeLocalization {
    pub schema: u32,
    pub nodes: Vec<SkillNodeLocalization>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalizationImportSummary {
    pub updated: usize,
    pub unchanged: usize,
    pub skipped: Vec<String>,
}

fn normalized_languages(values: &[String]) -> Option<Vec<String>> {
    if values.is_empty() {
        return None;
    }
    let mut out = values.to_vec();
    out.resize(SKILLTREE_LANGUAGE_COUNT, String::new());
    Some(out)
}

/// Node types of both games that carry the three localized text tables.
pub(crate) trait LocalizedNode {
    fn name(&self) -> &str;
    /// Titles, descriptions and base descriptions.
    fn texts(&self) -> [&Vec<String>; 3];
    fn texts_mut(&mut self) -> [&mut Vec<String>; 3];
}

macro_rules! localized_node {
    ($node:ty) => {
        impl LocalizedNode for $node {
            fn name(&self) -> &str {
                &self.name
            }

            fn texts(&self) -> [&Vec<String>; 3] {
                [&self.titles, &self.descriptions, &self.base_descriptions]
            }

            fn texts_mut(&mut self) -> [&mut Vec<String>; 3] {
                [
                    &mut self.titles,
                    &mut self.descriptions,
                    &mut self.base_descriptions,
                ]
            }
        }
    };
}

localized_node!(SkillNode);
localized_node!(sas_parser::skilltree::SkillNode);

/// Serialize every node's title, description and base description for all language slots.
pub fn export_localization_json(catalog: &SkillTreeCatalog) -> String {
    export_nodes_localization(&catalog.nodes)
}

pub(crate) fn export_nodes_localization<N: LocalizedNode>(nodes: &[N]) -> String {
    let nodes = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            let [titles, descriptions, base_descriptions] = node
                .texts()
                .map(|text| normalized_languages(text).unwrap_or_default());
            SkillNodeLocalization {
                index,
                name: node.name().to_string(),
                titles,
                descriptions,
                base_descriptions,
            }
        })
        .collect();
    let file = SkillTreeLocalization {
        schema: SKILLTREE_LOCALIZATION_SCHEMA,
        nodes,
    };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// Apply a localization exchange file. Nodes match by unique name, or by index and name when
/// duplicate names exist. Missing or empty text vectors leave the existing text alone.
pub fn import_localization_json(
    catalog: &mut SkillTreeCatalog,
    text: &str,
) -> Result<LocalizationImportSummary, String> {
    import_nodes_localization(&mut catalog.nodes, text)
}

pub(crate) fn import_nodes_localization<N: LocalizedNode>(
    nodes: &mut [N],
    text: &str,
) -> Result<LocalizationImportSummary, String> {
    let file: SkillTreeLocalization = serde_json::from_str(text)
        .map_err(|error| format!("Invalid localization JSON: {error}"))?;
    if file.schema != SKILLTREE_LOCALIZATION_SCHEMA {
        return Err(format!(
            "Unsupported localization schema {} (expected {}).",
            file.schema, SKILLTREE_LOCALIZATION_SCHEMA
        ));
    }
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for node in nodes.iter() {
        *name_counts.entry(node.name().to_string()).or_default() += 1;
    }
    let mut summary = LocalizationImportSummary::default();
    for entry in &file.nodes {
        let target = if name_counts.get(&entry.name) == Some(&1) {
            nodes.iter().position(|node| node.name() == entry.name)
        } else if nodes
            .get(entry.index)
            .is_some_and(|node| node.name() == entry.name)
        {
            Some(entry.index)
        } else {
            None
        };
        let Some(index) = target else {
            summary
                .skipped
                .push(format!("{} ({})", entry.name, entry.index));
            continue;
        };
        let incoming = [
            &entry.titles,
            &entry.descriptions,
            &entry.base_descriptions,
        ];
        let mut changed = false;
        for (current, incoming) in nodes[index].texts_mut().into_iter().zip(incoming) {
            if let Some(text) = normalized_languages(incoming)
                && *current != text
            {
                *current = text;
                changed = true;
            }
        }
        if changed {
            summary.updated += 1;
        } else {
            summary.unchanged += 1;
        }
    }
    Ok(summary)
}

/// Rename an extension key when a node is renamed.
pub fn move_ext_key(ext: &mut SkillTreeExtFile, old_name: &str, new_name: &str) {
    if old_name == new_name {
        return;
    }
    if let Some(entry) = ext.nodes.remove(old_name) {
        ext.nodes.insert(new_name.to_string(), entry);
    }
}

/// Full snapshot used by the editor undo/redo history.
#[derive(Clone, Debug, PartialEq)]
pub struct SkillTreeSnapshot {
    pub catalog: SkillTreeCatalog,
    pub ext: SkillTreeExtFile,
}

pub fn skilltree_hash(catalog: &SkillTreeCatalog, ext: &SkillTreeExtFile) -> u64 {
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
        node.img.hash(&mut hasher);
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
    ext.nodes.len().hash(&mut hasher);
    for (name, entry) in &ext.nodes {
        name.hash(&mut hasher);
        entry.max_level.hash(&mut hasher);
        entry.affixes.len().hash(&mut hasher);
        for affix in &entry.affixes {
            affix.rank.hash(&mut hasher);
            affix.eid.hash(&mut hasher);
            affix.value.hash(&mut hasher);
            affix.duration.hash(&mut hasher);
            affix.property.hash(&mut hasher);
        }
    }
    hasher.finish()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkillTreeDrag {
    #[default]
    None,
    Nodes,
    Box,
}

pub struct SkillTreeEditor {
    pub catalog: Option<SkillTreeCatalog>,
    pub vanilla: Option<SkillTreeCatalog>,
    pub ext: SkillTreeExtFile,
    pub dirty: bool,
    pub status: String,
    pub selected_node: Option<usize>,
    pub selected_nodes: BTreeSet<usize>,
    pub language: usize,
    /// World point at the center of the canvas.
    pub scroll: Vec2,
    pub zoom: f32,
    pub image_mode: bool,
    pub selected_image: Option<usize>,
    pub palette_search: String,
    pub palette_selected: Option<usize>,
    pub node_search: String,
    pub show_incomplete: bool,
    pub history: AnimHistory<SkillTreeSnapshot>,
    pub pending_undo: bool,
    pub pending_redo: bool,
    pub interface_tex: Option<TextureHandle>,
    pub logosegs_tex: Option<TextureHandle>,
    pub interface_size: [usize; 2],
    pub logosegs_size: [usize; 2],
    pub texture_root: Option<PathBuf>,
    pub box_select: Option<(Pos2, Pos2)>,
    pub drag_mode: SkillTreeDrag,
    /// Move, resize or rotate drag of a background image.
    pub image_handles: Handles<(usize, Placement)>,
    pub frame_all_requested: bool,
    pub localization_open: bool,
    pub localization_table_open: bool,
    pub localization_text: String,
    pub localization_path: String,
}

impl Default for SkillTreeEditor {
    fn default() -> Self {
        Self {
            catalog: None,
            vanilla: None,
            ext: SkillTreeExtFile::default(),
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
            logosegs_tex: None,
            interface_size: [0, 0],
            logosegs_size: [0, 0],
            texture_root: None,
            box_select: None,
            drag_mode: SkillTreeDrag::None,
            image_handles: Handles::default(),
            frame_all_requested: false,
            localization_open: false,
            localization_table_open: false,
            localization_text: String::new(),
            localization_path: String::new(),
        }
    }
}

impl SkillTreeEditor {
    pub fn reset_history(&mut self) {
        if let Some(catalog) = self.catalog.as_ref() {
            let hash = skilltree_hash(catalog, &self.ext);
            self.history.reset(
                SkillTreeSnapshot {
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
            ext,
            history,
            ..
        } = self;
        let Some(catalog) = catalog.as_ref() else {
            return false;
        };
        let hash = skilltree_hash(catalog, ext);
        history.observe_lazy(
            hash,
            || SkillTreeSnapshot {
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
        let current = SkillTreeSnapshot {
            catalog: catalog.clone(),
            ext: self.ext.clone(),
        };
        let hash = skilltree_hash(&current.catalog, &current.ext);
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
        let current = SkillTreeSnapshot {
            catalog: catalog.clone(),
            ext: self.ext.clone(),
        };
        let hash = skilltree_hash(&current.catalog, &current.ext);
        let Some(next) = self.history.redo(&current, hash) else {
            return false;
        };
        self.apply_history_snapshot(next, "Redid skill tree edit");
        true
    }

    fn apply_history_snapshot(&mut self, snapshot: SkillTreeSnapshot, message: &str) {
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

    /// Select one node and switch the canvas back to node editing mode.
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
}

/// Serialize and write a skill tree file, creating parent folders.
pub(crate) fn write_skilltree_file(catalog: &SkillTreeCatalog, path: &Path) -> Result<(), String> {
    let bytes = catalog.to_bytes().map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// Where the skill tree working override lives in the shared SaS1 preset working folder.
pub fn skilltree_working_path(classic: bool) -> PathBuf {
    crate::assets::working_root_for(sas_parser::Game::Sas1)
        .join("skilltree")
        .join("data")
        .join(crate::sas1_resalinated::variant_name(classic))
        .join("skilltree.zsx")
}

/// Where the game's own skill tree lives.
pub fn skilltree_game_path(root: &Path, classic: bool) -> PathBuf {
    root.join("skilltree")
        .join("data")
        .join(crate::sas1_resalinated::variant_name(classic))
        .join("skilltree.zsx")
}

impl Sas1State {
    /// Load the skill tree for the active variant: working override first, then the game file.
    pub(crate) fn reload_skilltree(&mut self, ext: Option<SkillTreeExtFile>) {
        self.skilltree = SkillTreeEditor::default();
        let Some(root) = self.root.clone() else {
            self.skilltree.status =
                "Set the Salt and Sanctuary game folder to edit skill trees.".to_string();
            return;
        };
        let game_path = skilltree_game_path(&root, self.classic);
        let vanilla = match SkillTreeCatalog::load(&game_path) {
            Ok(catalog) => catalog,
            Err(error) => {
                self.skilltree.status = format!("Failed to load {}: {error}", game_path.display());
                return;
            }
        };
        let working_path = skilltree_working_path(self.classic);
        let (catalog, status) = if working_path.exists() {
            match SkillTreeCatalog::load(&working_path) {
                Ok(catalog) => (
                    catalog,
                    format!("Loaded working override {}", working_path.display()),
                ),
                Err(error) => (
                    vanilla.clone(),
                    format!(
                        "Failed to load working skill tree {}: {error}; using the game file.",
                        working_path.display()
                    ),
                ),
            }
        } else {
            (vanilla.clone(), format!("Loaded {}", game_path.display()))
        };
        self.skilltree.vanilla = Some(vanilla);
        self.skilltree.catalog = Some(catalog);
        self.skilltree.ext = ext.unwrap_or_default();
        self.skilltree.dirty = false;
        self.skilltree.status = status;
        self.skilltree.reset_history();
    }

    /// Write edited skill tree bytes into the preset working folder before a preset snapshot.
    pub(crate) fn flush_skilltree_to_working(&mut self) -> Result<(), String> {
        if !self.skilltree.dirty {
            return Ok(());
        }
        let Some(catalog) = self.skilltree.catalog.as_ref() else {
            return Err("No skill tree loaded.".to_string());
        };
        let issues = validate_skilltree(catalog, &self.skilltree.ext);
        let errors: Vec<String> = issues
            .iter()
            .filter(|issue| issue.level == IssueLevel::Error)
            .map(|issue| issue.message.clone())
            .collect();
        if !errors.is_empty() {
            return Err(format!(
                "Fix the skill tree errors before saving: {}",
                errors.join(" ")
            ));
        }
        let path = skilltree_working_path(self.classic);
        write_skilltree_file(catalog, &path)?;
        self.skilltree.dirty = false;
        self.skilltree.status = format!("Saved working override {}", path.display());
        Ok(())
    }

    /// Restore the in-memory tree from the game file; the next preset save stores the reverted tree.
    pub(crate) fn revert_skilltree_to_vanilla(&mut self) {
        let Some(vanilla) = self.skilltree.vanilla.clone() else {
            self.skilltree.status = "No vanilla skill tree available.".to_string();
            return;
        };
        self.skilltree.catalog = Some(vanilla);
        self.skilltree.dirty = true;
        self.skilltree.box_select = None;
        self.skilltree.drag_mode = SkillTreeDrag::None;
        self.skilltree.image_handles.clear();
        self.skilltree.clamp_selection();
        self.skilltree.reset_history();
        self.skilltree.status = "Reverted skill tree to the game file.".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::sas1::skilltree::{NODE_TYPE_LUCK, NODE_TYPE_VIT};

    fn sample_catalog() -> SkillTreeCatalog {
        let texts = |value: &str| vec![value.to_string(); SKILLTREE_LANGUAGE_COUNT];
        SkillTreeCatalog {
            nodes: vec![
                SkillNode {
                    id: 0,
                    name: "sword_1".to_string(),
                    titles: texts("Class 1 Swordfighter"),
                    descriptions: texts("Wield Swords."),
                    base_descriptions: texts(""),
                    node_type: 0,
                    value: 1,
                    cost: 1,
                    parents: [-1, -1],
                    loc_x: 0.0,
                    loc_y: 0.0,
                    img: 6,
                },
                SkillNode {
                    id: 1,
                    name: "sword_2".to_string(),
                    titles: texts("Class 2 Swordfighter"),
                    descriptions: texts("Wield Class 2 Swords."),
                    base_descriptions: texts(""),
                    node_type: 0,
                    value: 2,
                    cost: 1,
                    parents: [0, -1],
                    loc_x: 100.0,
                    loc_y: 0.0,
                    img: 6,
                },
            ],
            imgs: Vec::new(),
        }
    }

    #[test]
    fn ext_round_trip_and_merge_later_preset_wins() {
        let mut file = SkillTreeExtFile::default();
        file.nodes.insert(
            "sword_1".to_string(),
            SkillNodeExt {
                max_level: Some(3),
                affixes: vec![SkillAffixExt {
                    rank: 2,
                    eid: "ADD_MAX_HP".to_string(),
                    value: "25".to_string(),
                    duration: "0".to_string(),
                    property: "0".to_string(),
                }],
            },
        );
        let bytes = file.to_json_bytes().unwrap();
        let parsed = SkillTreeExtFile::parse(&bytes).unwrap();
        assert_eq!(parsed, file);

        let mut base = SkillTreeExtFile::default();
        base.nodes.insert(
            "sword_1".to_string(),
            SkillNodeExt {
                max_level: Some(1),
                affixes: Vec::new(),
            },
        );
        base.nodes.insert(
            "sword_2".to_string(),
            SkillNodeExt {
                max_level: Some(2),
                affixes: Vec::new(),
            },
        );
        let mut overlay = SkillTreeExtFile::default();
        overlay.nodes.insert(
            "sword_1".to_string(),
            SkillNodeExt {
                max_level: Some(4),
                affixes: Vec::new(),
            },
        );
        overlay
            .nodes
            .insert("sword_2".to_string(), SkillNodeExt::default());
        merge_skilltree_ext(&mut base, &overlay);
        assert_eq!(base.nodes["sword_1"].max_level, Some(4));
        assert!(!base.nodes.contains_key("sword_2"));
    }

    #[test]
    fn validation_reports_cycles_missing_parents_and_ext_issues() {
        let mut catalog = sample_catalog();
        catalog.nodes[0].parents = [1, 99];
        catalog.nodes[1].parents[0] = 0;
        let mut ext = SkillTreeExtFile::default();
        ext.nodes.insert(
            "missing".to_string(),
            SkillNodeExt {
                max_level: Some(0),
                affixes: vec![SkillAffixExt {
                    rank: 0,
                    eid: String::new(),
                    value: String::new(),
                    duration: String::new(),
                    property: String::new(),
                }],
            },
        );
        let issues = validate_skilltree(&catalog, &ext);
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("missing node 99"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("parent cycle"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("no matching node"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("must be 1 or more"))
        );
        assert!(issues.iter().any(|issue| issue.message.contains("no eid")));
    }

    #[test]
    fn validation_skips_disabled_nodes_and_collapses_duplicate_names() {
        let mut catalog = sample_catalog();
        catalog.nodes[1].name = "sword_1".to_string();
        let mut disabled = catalog.nodes[0].clone();
        disabled.id = 2;
        disabled.name = "old_3".to_string();
        disabled.img = -1;
        disabled.titles = Vec::new();
        disabled.descriptions = Vec::new();
        catalog.nodes.push(disabled);
        let issues = validate_skilltree(&catalog, &SkillTreeExtFile::default());
        let duplicate: Vec<&SkillTreeIssue> = issues
            .iter()
            .filter(|issue| issue.message.contains("duplicate node-name"))
            .collect();
        assert_eq!(duplicate.len(), 1);
        assert!(duplicate[0].message.contains("sword_1"));
        assert!(!issues.iter().any(|issue| issue.message.contains("no English")));
    }

    #[test]
    fn validation_checks_indexed_extension_keys() {
        let catalog = sample_catalog();
        let mut ext = SkillTreeExtFile::default();
        ext.nodes.insert(
            "sword_2@1".to_string(),
            SkillNodeExt {
                max_level: Some(2),
                affixes: Vec::new(),
            },
        );
        ext.nodes.insert(
            "sword_1@9".to_string(),
            SkillNodeExt {
                max_level: Some(2),
                affixes: Vec::new(),
            },
        );
        ext.nodes.insert(
            "sword_2@0".to_string(),
            SkillNodeExt {
                max_level: Some(2),
                affixes: Vec::new(),
            },
        );
        let issues = validate_skilltree(&catalog, &ext);
        assert!(!issues.iter().any(|issue| issue.message.contains("'sword_2@1'")));
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("'sword_1@9'") && issue.message.contains("missing node index 9"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("'sword_2@0'") && issue.message.contains("whose name is 'sword_1'"))
        );
    }

    #[test]
    fn node_operations_keep_indices_and_clear_links() {
        let mut catalog = sample_catalog();
        let duplicate = duplicate_skill_node(&mut catalog, 1).unwrap().unwrap();
        assert_eq!(duplicate, 2);
        assert_ne!(catalog.nodes[2].name, catalog.nodes[1].name);
        disable_skill_node(&mut catalog, 0).unwrap();
        assert_eq!(catalog.nodes[0].img, -1);
        assert_eq!(catalog.nodes[1].parents[0], -1);
        let reused = duplicate_skill_node(&mut catalog, 1).unwrap().unwrap();
        assert_eq!(reused, 0);
        assert!(catalog.nodes[0].img >= 0);

        // Cycle rejection
        let mut catalog = sample_catalog();
        assert!(set_skill_node_parent(&mut catalog, 0, 0, 1).is_err());
        assert!(set_skill_node_parent(&mut catalog, 1, 0, 0).is_ok());
        assert!(set_skill_node_parent(&mut catalog, 0, 0, 0).is_err());
    }

    #[test]
    fn image_ops_and_deleted_selection_clamp() {
        let mut catalog = sample_catalog();
        let first = add_skill_image(&mut catalog, 10, (5.0, 6.0));
        let second = add_skill_image(&mut catalog, 11, (7.0, 8.0));
        assert_eq!(move_skill_image(&mut catalog, second, first), Some(0));
        assert_eq!(catalog.imgs[0].img, 11);
        assert!(delete_skill_image(&mut catalog, 0));
        assert_eq!(catalog.imgs.len(), 1);
    }

    #[test]
    fn hash_changes_for_node_and_ext_edits() {
        let catalog = sample_catalog();
        let ext = SkillTreeExtFile::default();
        let base = skilltree_hash(&catalog, &ext);
        let mut edited = catalog.clone();
        edited.nodes[0].loc_x = 12.0;
        assert_ne!(base, skilltree_hash(&edited, &ext));
        let mut edited = catalog.clone();
        edited.nodes[0].titles[1] = "Traduction".to_string();
        assert_ne!(base, skilltree_hash(&edited, &ext));
        let mut edited_ext = SkillTreeExtFile::default();
        edited_ext.nodes.insert(
            "sword_1".to_string(),
            SkillNodeExt {
                max_level: Some(2),
                affixes: Vec::new(),
            },
        );
        assert_ne!(base, skilltree_hash(&catalog, &edited_ext));
    }

    #[test]
    fn localization_export_and_import_round_trip() {
        let mut catalog = sample_catalog();
        catalog.nodes[0].titles[1] = "Combattant".to_string();
        catalog.nodes[0].descriptions[6] = "剣を扱う".to_string();
        catalog.nodes[1].base_descriptions[0] = "Base text".to_string();
        let text = export_localization_json(&catalog);
        let parsed: SkillTreeLocalization = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.schema, SKILLTREE_LOCALIZATION_SCHEMA);
        assert_eq!(parsed.nodes.len(), 2);
        assert_eq!(parsed.nodes[0].index, 0);
        assert_eq!(parsed.nodes[0].titles.len(), SKILLTREE_LANGUAGE_COUNT);
        assert_eq!(parsed.nodes[0].titles[1], "Combattant");

        let mut edited = sample_catalog();
        edited.nodes[0].titles = vec!["Old".to_string()];
        edited.nodes[1].descriptions = vec!["Old".to_string()];
        let summary = import_localization_json(&mut edited, &text).unwrap();
        assert_eq!(summary.updated, 2);
        assert_eq!(summary.unchanged, 0);
        assert!(summary.skipped.is_empty());
        assert_eq!(edited.nodes[0].titles, catalog.nodes[0].titles);
        assert_eq!(edited.nodes[0].descriptions[6], "剣を扱う");
        assert_eq!(edited.nodes[1].base_descriptions[0], "Base text");
        assert_eq!(edited.nodes.len(), 2);

        let summary = import_localization_json(&mut edited, &text).unwrap();
        assert_eq!(summary.updated, 0);
        assert_eq!(summary.unchanged, 2);
    }

    #[test]
    fn localization_import_matches_duplicates_by_index_and_skips_unknowns() {
        let mut catalog = sample_catalog();
        catalog.nodes[1].name = "sword_1".to_string();
        let file = SkillTreeLocalization {
            schema: SKILLTREE_LOCALIZATION_SCHEMA,
            nodes: vec![
                SkillNodeLocalization {
                    index: 1,
                    name: "sword_1".to_string(),
                    titles: vec!["Second".to_string()],
                    descriptions: Vec::new(),
                    base_descriptions: Vec::new(),
                },
                SkillNodeLocalization {
                    index: 0,
                    name: "missing".to_string(),
                    titles: vec!["Ghost".to_string()],
                    descriptions: Vec::new(),
                    base_descriptions: Vec::new(),
                },
            ],
        };
        let text = serde_json::to_string(&file).unwrap();
        let original_description = catalog.nodes[1].descriptions.clone();
        let summary = import_localization_json(&mut catalog, &text).unwrap();
        assert_eq!(summary.updated, 1);
        assert_eq!(summary.skipped, vec!["missing (0)".to_string()]);
        assert_eq!(catalog.nodes[1].titles.len(), SKILLTREE_LANGUAGE_COUNT);
        assert_eq!(catalog.nodes[1].titles[0], "Second");
        assert_eq!(catalog.nodes[1].descriptions, original_description);
        assert_eq!(catalog.nodes[0].titles[0], "Class 1 Swordfighter");

        let bad_schema = r#"{"schema":99,"nodes":[]}"#;
        assert!(import_localization_json(&mut catalog, bad_schema).is_err());
        assert!(import_localization_json(&mut catalog, "not json").is_err());
    }

    #[test]
    fn history_detects_catalog_and_ext_edits() {
        let mut editor = SkillTreeEditor::default();
        editor.catalog = Some(sample_catalog());
        editor.reset_history();
        editor.catalog.as_mut().unwrap().nodes[0].loc_x = 50.0;
        let signature = HistorySignature {
            continuous: false,
            pointer_down: false,
            pointer_released: false,
            focused: 0,
        };
        assert!(editor.observe_history(signature, 0.0));
        editor.ext.nodes.insert(
            "sword_1".to_string(),
            SkillNodeExt {
                max_level: Some(2),
                affixes: Vec::new(),
            },
        );
        assert!(editor.observe_history(signature, 1.0));
        assert!(editor.undo_history());
        assert!(editor.ext.nodes.is_empty());
        assert_eq!(editor.catalog.as_ref().unwrap().nodes[0].loc_x, 50.0);
        assert!(editor.undo_history());
        assert_eq!(editor.catalog.as_ref().unwrap().nodes[0].loc_x, 0.0);
        assert!(editor.redo_history());
        assert_eq!(editor.catalog.as_ref().unwrap().nodes[0].loc_x, 50.0);
    }

    #[test]
    fn effective_max_level_uses_override_and_extended_stat_defaults() {
        let mut node = sample_catalog().nodes[0].clone();
        let ext = SkillTreeExtFile::default();
        assert_eq!(effective_max_level(&node, &ext), 1);
        node.node_type = NODE_TYPE_VIT;
        assert_eq!(effective_max_level(&node, &ext), 5);
        node.node_type = NODE_TYPE_LUCK;
        assert_eq!(effective_max_level(&node, &ext), 5);
        node.cost = 2;
        assert_eq!(effective_max_level(&node, &ext), 1);
        let mut ext = SkillTreeExtFile::default();
        ext.nodes.insert(
            "sword_1".to_string(),
            SkillNodeExt {
                max_level: Some(3),
                affixes: Vec::new(),
            },
        );
        assert_eq!(effective_max_level(&node, &ext), 3);
    }

    #[test]
    fn write_skilltree_file_round_trips_on_disk() {
        let dir = std::env::temp_dir().join(format!("skilltree-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("skilltree/data/enhanced/skilltree.zsx");
        let catalog = sample_catalog();
        write_skilltree_file(&catalog, &path).unwrap();
        let loaded = SkillTreeCatalog::load(&path).unwrap();
        assert_eq!(loaded, catalog);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn working_and_game_paths_use_the_variant_folder() {
        let game = skilltree_game_path(Path::new("game"), false);
        assert!(game.ends_with("skilltree/data/enhanced/skilltree.zsx"));
        let classic = skilltree_game_path(Path::new("game"), true);
        assert!(classic.ends_with("skilltree/data/classic/skilltree.zsx"));
        let working = skilltree_working_path(false);
        assert!(working.ends_with("skilltree/data/enhanced/skilltree.zsx"));
    }

    #[test]
    fn enhanced_and_classic_background_layers_stay_separate() {
        let dir = std::env::temp_dir().join(format!(
            "skilltree-backgrounds-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let game = dir.join("game");
        let mut enhanced = sample_catalog();
        enhanced.imgs = vec![SkillImg {
            img: 10,
            ..Default::default()
        }];
        let mut classic = sample_catalog();
        classic.imgs = vec![SkillImg {
            img: 11,
            ..Default::default()
        }];
        write_skilltree_file(&enhanced, &skilltree_game_path(&game, false)).unwrap();
        write_skilltree_file(&classic, &skilltree_game_path(&game, true)).unwrap();
        let working = dir.join("sas-resalinated");
        crate::assets::set_test_working_root_override(Some(working));

        let mut state = Sas1State {
            root: Some(game.clone()),
            classic: false,
            ..Default::default()
        };
        state.reload_skilltree(None);
        assert_eq!(state.skilltree.catalog.as_ref().unwrap().imgs[0].img, 10);
        state.skilltree.catalog.as_mut().unwrap().imgs[0].img = 20;
        state.skilltree.dirty = true;
        state.flush_skilltree_to_working().unwrap();
        let enhanced_working = skilltree_working_path(false);
        let classic_working = skilltree_working_path(true);
        assert_eq!(SkillTreeCatalog::load(&enhanced_working).unwrap().imgs[0].img, 20);
        assert!(!classic_working.exists());

        state.classic = true;
        state.reload_skilltree(None);
        assert_eq!(state.skilltree.catalog.as_ref().unwrap().imgs[0].img, 11);
        state.skilltree.catalog.as_mut().unwrap().imgs[0].img = 21;
        state.skilltree.dirty = true;
        state.flush_skilltree_to_working().unwrap();
        assert_eq!(SkillTreeCatalog::load(&enhanced_working).unwrap().imgs[0].img, 20);
        assert_eq!(SkillTreeCatalog::load(&classic_working).unwrap().imgs[0].img, 21);
        assert_eq!(SkillTreeCatalog::load(&skilltree_game_path(&game, false)).unwrap().imgs[0].img, 10);
        assert_eq!(SkillTreeCatalog::load(&skilltree_game_path(&game, true)).unwrap().imgs[0].img, 11);

        crate::assets::set_test_working_root_override(None);
        let _ = fs::remove_dir_all(&dir);
    }
}
