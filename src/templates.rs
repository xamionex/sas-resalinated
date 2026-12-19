//! Built-in Salt and Sanctuary preset templates.
//!
//! A template holds rules, not data: the preset content is derived on demand from the player's own loot catalog and skill tree.
//! The only mod content shipped is the Dreamers Vision base, and nothing is ever written to the game folder.
//!
//! The skill tree templates keep every node index, because character saves store unlocks by node index.
//! See [`three_class_ranks`] and [`stats_only`] for what each one changes.

use crate::preset::{PresetManager, PresetMeta, guid_folder_name};
use crate::randomizer::{RANDOMIZER_FILE, RandomizerSettings};
use crate::skilltree::{
    IssueLevel, MAX_SKILL_NODES, SKILLTREE_EXT_FILE, SkillTreeExtFile, validate_skilltree,
};
use sas_parser::sas1::catalog::{LootCatalog, MonsterCatalog};
use sas_parser::sas1::skilltree::{SkillNode, SkillTreeCatalog};
use sas_parser::sas1::skilltree_ext::{SkillNodeExt, extension_key};
use sas_parser::sidecars::{CharacterSheetFile, GlobalsFile, ItemExtFile};
use std::path::Path;

#[path = "templates_dreamers.rs"]
mod dreamers;

/// Highest rank of each stat node in the stats only tree. Six such nodes cover every level of the game.
pub const STATS_ONLY_MAX_RANK: i32 = 99;

/// The game selects this node when the skill tree opens, and it is the only one a character without class skills can start on.
const ROOT_NODE: usize = 16;

/// Node types 17..=22 in order: strength, dexterity, magic, wisdom, endurance, will.
const STAT_TYPES: [i32; 6] = [17, 18, 19, 20, 21, 22];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseTemplate {
    Vanilla,
    DreamersVision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillTreeTemplate {
    Vanilla,
    ThreeRanks,
    StatsOnly,
}

impl BaseTemplate {
    pub const ALL: [Self; 2] = [Self::Vanilla, Self::DreamersVision];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla base",
            Self::DreamersVision => "Dreamers Vision",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Vanilla => "Unchanged game items and monsters.",
            Self::DreamersVision => {
                "The Dreamers Vision (demo mod) from Desalinated. Recommended to use three rank tree and weapon variance."
            }
        }
    }
}

impl SkillTreeTemplate {
    pub const ALL: [Self; 3] = [Self::Vanilla, Self::ThreeRanks, Self::StatsOnly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla skill tree",
            Self::ThreeRanks => "Three class ranks",
            Self::StatsOnly => "Stats only",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Vanilla => "The game's own skill tree.",
            Self::ThreeRanks => {
                "Weapon, armor and magic classes have three ranks. Class 4 and 5 nodes become stat nodes with the same bonus and cost, and item rank requirements 1-5 become 1, 1, 2, 2, 3."
            }
            Self::StatsOnly => {
                "Six stat nodes with 99 ranks and no item class requirements. Heavy weapons stay two handed. There are no flask nodes, so you keep the starting red flasks and get no blue ones. Meant for new characters: points an existing character spent elsewhere do nothing while the preset is enabled, and ranks bought here stay in the save."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateSelection {
    pub base: BaseTemplate,
    pub skill_tree: SkillTreeTemplate,
    pub weapon_variance: bool,
}

impl TemplateSelection {
    /// The options a base template selects by itself. Each can still be changed afterwards.
    pub fn recommended(base: BaseTemplate) -> Self {
        let (skill_tree, weapon_variance) = match base {
            BaseTemplate::Vanilla => (SkillTreeTemplate::Vanilla, false),
            BaseTemplate::DreamersVision => (SkillTreeTemplate::ThreeRanks, true),
        };
        Self {
            base,
            skill_tree,
            weapon_variance,
        }
    }
}

impl Default for TemplateSelection {
    fn default() -> Self {
        Self::recommended(BaseTemplate::Vanilla)
    }
}

/// Everything a template writes into a new preset.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateContent {
    pub loot: LootCatalog,
    pub skill_tree: Option<SkillTreeCatalog>,
    pub skill_tree_ext: SkillTreeExtFile,
    pub globals: Option<GlobalsFile>,
    pub character_sheet: Option<CharacterSheetFile>,
    pub item_ext: ItemExtFile,
}

/// Index of the value holding an item's class rank requirement, per loot category.
fn requirement_slots(category: usize) -> &'static [usize] {
    match category {
        // Weapons: weapon class rank, then magic or prayer rank.
        0 => &[5, 6],
        1 => &[9],
        2 => &[8],
        5 => &[0],
        _ => &[],
    }
}

fn map_requirements(loot: &mut LootCatalog, map: impl Fn(f32) -> f32) {
    for (category, entries) in loot.categories.iter_mut().enumerate() {
        for item in &mut entries.items {
            for &slot in requirement_slots(category) {
                if let Some(value) = item.values.get_mut(slot)
                    && *value > 0.0
                {
                    *value = map(*value);
                }
            }
        }
    }
}

fn is_class_type(node_type: i32) -> bool {
    (0..=16).contains(&node_type) || (25..=28).contains(&node_type)
}

/// Stat node type granting the same stat as a class node, following `PlayerStats.UpdateStats`.
fn class_stat_type(node_type: i32) -> i32 {
    match node_type {
        3 | 4 | 5 | 9 => 22,
        10 | 26 | 27 => 19,
        11..=15 => 18,
        16 | 28 => 21,
        25 => 20,
        _ => 17,
    }
}

/// Rank of a class node from its English title, the same way the game reads it.
fn class_rank(node: &SkillNode) -> Option<u32> {
    node.titles
        .first()?
        .strip_prefix("Class ")?
        .chars()
        .next()?
        .to_digit(10)
}

/// Slot of the first ordinary node of a stat.
fn stat_slot(tree: &SkillTreeCatalog, stat_type: i32) -> Result<usize, String> {
    tree.nodes
        .iter()
        .position(|node| node.node_type == stat_type && node.img >= 0 && node.cost == 1)
        .ok_or_else(|| format!("The skill tree has no stat node of type {stat_type}"))
}

/// Turn the class 4 and 5 nodes into stat nodes and lower item requirements to match.
/// Value, cost, position and parents stay, so stats and spent points of existing characters are unchanged.
/// A requirement never becomes harder to meet than before.
pub fn three_class_ranks(
    tree: &mut SkillTreeCatalog,
    loot: &mut LootCatalog,
) -> Result<(), String> {
    replace_high_class_ranks(tree)?;
    map_requirements(loot, |rank| (rank / 2.0).ceil());
    Ok(())
}

fn replace_high_class_ranks(tree: &mut SkillTreeCatalog) -> Result<(), String> {
    let templates: Vec<SkillNode> = STAT_TYPES
        .iter()
        .map(|&stat_type| stat_slot(tree, stat_type).map(|slot| tree.nodes[slot].clone()))
        .collect::<Result<_, _>>()?;
    let mut converted = 0;
    for node in &mut tree.nodes {
        if node.img < 0 || !is_class_type(node.node_type) {
            continue;
        }
        let rank = class_rank(node).ok_or_else(|| {
            format!(
                "Class node '{}' has no 'Class N' title, so this is not the game's skill tree",
                node.name
            )
        })?;
        // A value of 1 would make a stat node grant one point per unlock instead of its value.
        if rank <= 3 || node.value <= 1 {
            continue;
        }
        let stat_type = class_stat_type(node.node_type);
        let source = &templates[(stat_type - STAT_TYPES[0]) as usize];
        node.node_type = stat_type;
        node.img = source.img;
        node.titles = source.titles.clone();
        node.descriptions = source.descriptions.clone();
        converted += 1;
    }
    if converted == 0 {
        return Err("The skill tree has no class 4 or 5 nodes to replace".into());
    }
    Ok(())
}

/// Disable every node except six stat nodes, one of them in the root slot, and remove item class requirements.
/// Disabled nodes keep their slot and point at the root, which is what lets a character with any starting class skill reach it.
pub fn stats_only(
    tree: &mut SkillTreeCatalog,
    loot: &mut LootCatalog,
) -> Result<SkillTreeExtFile, String> {
    if tree.nodes.len() <= ROOT_NODE {
        return Err("The skill tree is too small for this template".into());
    }
    let strength = tree.nodes[stat_slot(tree, STAT_TYPES[0])?].clone();
    // The other five keep the slot of the first node of their stat, so those unlocks mean the same for existing characters.
    let slots: Vec<usize> = STAT_TYPES[1..]
        .iter()
        .map(|&stat_type| stat_slot(tree, stat_type))
        .collect::<Result<_, _>>()?;
    if slots.contains(&ROOT_NODE) {
        return Err("The skill tree root is already used by another stat".into());
    }

    let root_id = tree.nodes[ROOT_NODE].id;
    tree.nodes[ROOT_NODE] = SkillNode {
        id: root_id,
        value: 1,
        cost: 1,
        ..strength
    };
    for (index, node) in tree.nodes.iter_mut().enumerate() {
        if index == ROOT_NODE {
            node.parents = [-1, -1];
            (node.loc_x, node.loc_y) = (0.0, 0.0);
            continue;
        }
        node.parents = [ROOT_NODE as i32, -1];
        match slots.iter().position(|&slot| slot == index) {
            Some(position) => {
                let angle = std::f32::consts::TAU * position as f32 / slots.len() as f32;
                node.loc_x = 400.0 * angle.sin();
                node.loc_y = -400.0 * angle.cos();
                node.value = 1;
                node.cost = 1;
            }
            None => node.img = -1,
        }
    }

    let mut ext = SkillTreeExtFile::default();
    for index in std::iter::once(ROOT_NODE).chain(slots) {
        let key = extension_key(tree, index).ok_or("Missing stat node")?;
        ext.nodes.insert(
            key,
            SkillNodeExt {
                max_level: Some(STATS_ONLY_MAX_RANK),
                affixes: Vec::new(),
            },
        );
    }
    map_requirements(loot, |_| 0.0);
    Ok(ext)
}

/// Globals that roll player weapon hits inside SaS1Resalter's fixed range of plus or minus 10 percent.
pub fn weapon_variance_globals() -> GlobalsFile {
    let mut file = GlobalsFile::default();
    file.groups.insert(
        "damageRules".into(),
        serde_json::json!({ "UsePlayerWeaponVariance": true }),
    );
    file
}

/// Derive a template from the game's own catalogs. `tree` is only read for the skill tree templates that change it.
pub fn build(
    selection: TemplateSelection,
    mut loot: LootCatalog,
    tree: &SkillTreeCatalog,
) -> Result<TemplateContent, String> {
    let mut ext = SkillTreeExtFile::default();
    let dreamers =
        (selection.base == BaseTemplate::DreamersVision).then(|| dreamers::apply(&mut loot));
    let skill_tree = match selection.skill_tree {
        SkillTreeTemplate::Vanilla => None,
        template => {
            let mut tree = tree.clone();
            if template == SkillTreeTemplate::ThreeRanks {
                if dreamers.is_some() {
                    replace_high_class_ranks(&mut tree)?;
                    dreamers::shrink_loot_tiers(&mut loot);
                } else {
                    three_class_ranks(&mut tree, &mut loot)?;
                }
            } else {
                ext = stats_only(&mut tree, &mut loot)?;
            }
            if tree.nodes.len() > MAX_SKILL_NODES {
                return Err(format!("The skill tree exceeds {MAX_SKILL_NODES} nodes"));
            }
            if let Some(issue) = validate_skilltree(&tree, &ext)
                .into_iter()
                .find(|issue| issue.level == IssueLevel::Error)
            {
                return Err(issue.message);
            }
            Some(tree)
        }
    };
    let mut globals = selection.weapon_variance.then(weapon_variance_globals);
    let mut character_sheet = None;
    let mut item_ext = ItemExtFile::default();
    if let Some(rules) = dreamers {
        let mut merged = rules.globals;
        if let Some(variance) = globals {
            dreamers::merge_globals(&mut merged, variance);
        }
        globals = Some(merged);
        character_sheet = Some(rules.character_sheet);
        item_ext = rules.item_ext;
    }
    Ok(TemplateContent {
        loot,
        skill_tree,
        skill_tree_ext: ext,
        globals,
        character_sheet,
        item_ext,
    })
}

/// Optional custom map and randomizer stored in the same preset as the template.
#[derive(Debug, Clone, Default)]
pub struct WorldOptions {
    /// Contents of a custom `fortress.zax`.
    pub map: Option<Vec<u8>>,
    pub randomizer: RandomizerSettings,
}

/// First preset name of the form `name`, `name 2`, ... that is not installed yet.
pub fn unused_meta(manager: &PresetManager, name: &str, description: &str) -> PresetMeta {
    let mut meta = PresetMeta {
        name: name.to_string(),
        version: "1.0.0".into(),
        author: "Resalinated template".into(),
        description: description.to_string(),
        editor_version: None,
        folder_override: false,
    };
    let mut number = 1;
    while manager.presets_dir().join(guid_folder_name(&meta)).exists() {
        number += 1;
        meta.name = format!("{name} {number}");
    }
    meta
}

/// Write a template into a new preset and return its folder name. The preset is not enabled.
/// `variant` is the data set the catalogs came from, `enhanced` or `classic`.
pub fn create_preset(
    manager: &mut PresetManager,
    meta: PresetMeta,
    content: &TemplateContent,
    monsters: &MonsterCatalog,
    variant: &str,
    world: &WorldOptions,
) -> Result<String, String> {
    let folder = guid_folder_name(&meta);
    let loot = content.loot.to_bytes().map_err(|e| e.to_string())?;
    let mut files = vec![(
        manager.monster_file_name().to_string(),
        monsters.to_bytes().map_err(|e| e.to_string())?,
    )];
    let asset = |relative: &str| {
        Path::new("assets")
            .join(relative)
            .to_string_lossy()
            .into_owned()
    };
    if let Some(tree) = &content.skill_tree {
        files.push((
            asset(&format!("skilltree/data/{variant}/skilltree.zsx")),
            tree.to_bytes().map_err(|e| e.to_string())?,
        ));
    }
    if !content.skill_tree_ext.is_empty() {
        files.push((
            SKILLTREE_EXT_FILE.into(),
            content.skill_tree_ext.to_json_bytes()?,
        ));
    }
    if let Some(globals) = &content.globals {
        files.push((
            crate::sidecars::GLOBALS_FILE.into(),
            serde_json::to_vec_pretty(globals).map_err(|e| e.to_string())?,
        ));
    }
    if let Some(sheet) = &content.character_sheet {
        files.push((
            crate::sidecars::CHARACTER_SHEET_FILE.into(),
            serde_json::to_vec_pretty(sheet).map_err(|e| e.to_string())?,
        ));
    }
    if !content.item_ext.items.is_empty() {
        files.push((
            crate::sidecars::ITEM_EXT_FILE.into(),
            serde_json::to_vec_pretty(&content.item_ext).map_err(|e| e.to_string())?,
        ));
    }
    if let Some(map) = &world.map {
        files.push((
            asset(&format!(
                "map/data/{variant}/{}",
                crate::map_editor::MAP_FILE
            )),
            map.clone(),
        ));
    }
    if world.randomizer.is_enabled() {
        files.push((
            RANDOMIZER_FILE.into(),
            serde_json::to_vec_pretty(&world.randomizer).map_err(|e| e.to_string())?,
        ));
    }

    manager.create_preset(&folder, meta, &loot)?;
    for (name, bytes) in files {
        manager.save_preset_file(&folder, &name, &bytes)?;
    }
    manager.refresh();
    Ok(folder)
}

#[cfg(test)]
#[path = "templates_tests.rs"]
mod tests;
