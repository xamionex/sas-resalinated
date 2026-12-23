//! Salt and Sanctuary backend for Resalinated.
use crate::anim_history::{AnimHistory, HistorySignature, sas1_char_def_hash};
use crate::atlas::{HitboxPreview, PartBox, PartPreview};
use crate::tabs::multisel::GridSel;
use eframe::egui;
use egui::{ColorImage, TextureHandle, TextureOptions, Vec2, vec2};
use sas_parser::sas1::catalog::{LOOT_CATEGORIES, LOOT_LANGUAGES, upgrade_path_count, value_count};
use sas_parser::sas1::char_def::Sas1CharDef;
use sas_parser::sas1::sprite::{self, SpriteRenderer};
use sas_parser::sas1::{LootCatalog, MonsterCatalog, TextureSheetCatalog};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Pick the data folder to use. Enhanced is the current game mode and the default; Classic is only
/// used when the user turns on the opt-in Classic switch (or when an old install has no Enhanced file).
fn data_variant(root: &Path, rel_dir: &str, file: &str, prefer_classic: bool) -> &'static str {
    let dir = root.join(rel_dir).join("data");
    let classic_exists = dir.join("classic").join(file).exists();
    let enhanced_exists = dir.join("enhanced").join(file).exists();
    if prefer_classic && classic_exists {
        "classic"
    } else if enhanced_exists {
        "enhanced"
    } else {
        "classic"
    }
}

/// Which global shop view is open in the Shop tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShopAllView {
    #[default]
    Shops,
    Transmutes,
    Upgrades,
}

/// Which slot of the selected transmute recipe the item picker fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransmutePicker {
    Material,
    Catalyst,
}

/// The recipe owner and slot an open transmute item picker writes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransmutePick {
    pub slot: TransmutePicker,
    pub item: String,
}

/// The upgrade level an open material picker fills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeMaterialPick {
    pub item: String,
    pub level: usize,
    /// Category 7 material type shared by every level of this item.
    pub material_type: i32,
}

/// One custom upgrade step. The plugin reads these values through the rules file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UpgradeLevelRule {
    pub material: String,
    pub count: i32,
    pub salt: i32,
}

/// Per-item upgrade overrides. An item without a rule uses the game's hardcoded defaults.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UpgradeRule {
    pub levels: Vec<UpgradeLevelRule>,
}

/// New custom category 7 material dialog state.
#[derive(Clone, Debug, Default)]
pub struct NewUpgradeMaterialState {
    pub item: String,
    pub level: usize,
    pub material_type: i32,
    pub name: String,
    pub title: String,
    pub img: i32,
    pub picking_icon: bool,
    pub error: Option<String>,
}

pub struct Sas1State {
    pub root: Option<PathBuf>,
    /// True when the loader plugin DLL was found in the game's BepInEx plugins folder.
    pub loader_installed: bool,
    /// Last time the loader plugin presence was checked, used to refresh the cached value.
    pub loader_checked: Option<std::time::Instant>,
    /// True when editing the legacy Classic data set. Enhanced is the default.
    pub classic: bool,
    /// Data folder of the loaded loot catalog.
    pub loot_variant: &'static str,
    /// Data folder of the loaded monster catalog.
    pub monster_variant: &'static str,
    pub loot: Option<LootCatalog>,
    pub monsters: Option<MonsterCatalog>,
    /// Catalog as it exists in the game install, before any preset is applied.
    pub vanilla_loot: Option<LootCatalog>,
    pub vanilla_monsters: Option<MonsterCatalog>,
    /// Name lookup tables for the vanilla catalogs, used by the "show modified" filters.
    pub vanilla_loot_index: HashMap<String, (usize, usize)>,
    pub vanilla_monster_index: HashMap<String, usize>,
    pub sheets: Option<TextureSheetCatalog>,
    /// Texture sheets as they exist in the game install, used by the per-texture reset.
    pub vanilla_sheets: Option<TextureSheetCatalog>,
    pub renderer: Option<SpriteRenderer>,
    /// Working dialog catalog (merchant store scripts).
    pub dialog: Option<sas_parser::sas1::DialogCatalog>,
    /// Dialog catalog as it exists in the game install.
    pub vanilla_dialog: Option<sas_parser::sas1::DialogCatalog>,
    pub item_atlas: Option<crate::atlas::ItemAtlas>,
    /// Custom icon editor (Item Icons tab, custom icon picker and item grid).
    pub image_editor: crate::image_editor::ImageEditor,
    pub sheet_textures: HashMap<String, TextureHandle>,
    pub monster_textures: HashMap<String, TextureHandle>,
    pub animation_textures: HashMap<String, TextureHandle>,
    pub status: String,

    pub item_search: String,
    pub item_selected: Option<usize>,
    pub item_language: usize,
    /// Selection state of the item tile grid. `item_selected` and `item_selected_many` are flat
    /// loot ids that count every category in order.
    pub item_selected_many: HashSet<usize>,
    pub item_grid_sel: GridSel<usize>,
    /// Show only items that differ from the vanilla catalog.
    pub item_show_modified: bool,
    /// Items excluded from Apply but kept in the preset so they can be re-enabled.
    pub item_disabled: HashSet<String>,
    pub items_remove_all_open: bool,
    pub items_remove_all_types: HashSet<String>,
    /// Shared item icon picker.
    pub icon_picker: crate::tabs::icon_picker::IconPickerState,

    pub monster_search: String,
    pub monster_selected: Option<usize>,
    pub monster_selected_many: HashSet<usize>,
    pub monster_grid_sel: GridSel<usize>,
    /// Monsters whose sprite could not be built, so the grid does not retry them every frame.
    pub monster_texture_failed: HashSet<String>,
    pub monster_language: usize,
    /// Show only monsters that differ from the vanilla catalog.
    pub monster_show_modified: bool,
    pub monsters_remove_all_open: bool,
    pub monsters_remove_all_types: HashSet<String>,
    /// Drop slot whose "Pick item" window is open.
    pub drop_picker_target: Option<usize>,
    pub drop_picker_search: String,
    pub drop_picker_focus: bool,
    /// Equipment slot (0..6) whose item picker is open.
    pub monster_equipment_picker: Option<usize>,
    pub monster_equipment_search: String,
    /// Animation slot (0..13) whose name picker is open.
    pub monster_anim_picker: Option<usize>,
    pub monster_anim_search: String,
    /// Sound slot (0..8) whose name picker is open.
    pub monster_sound_picker: Option<usize>,
    pub monster_sound_search: String,
    pub monster_picker_focus: bool,

    // Shop tab
    pub shop_search: String,
    pub shop_npc_selected: Option<usize>,
    pub shop_node_selected: Option<usize>,
    pub shop_entry_selected: Option<usize>,
    pub shop_show_modified: bool,
    pub shop_item_picker_open: bool,
    pub shop_item_picker_search: String,
    pub shop_item_picker_focus: bool,
    pub shop_all_shops: bool,
    pub shop_all_view: ShopAllView,
    pub shop_all_search: String,
    pub shop_all_selected: Option<String>,
    pub shop_shelf_grid_sel: GridSel<usize>,
    pub shop_all_grid_sel: GridSel<usize>,
    pub shop_item_picker_target: Option<(usize, usize)>,
    /// When true, the add-item picker appends the chosen item to every shop.
    pub shop_add_all: bool,
    /// Open transmute slot picker, filled by the shared item picker window.
    pub shop_transmute_picker: Option<TransmutePick>,
    /// Open upgrade material picker.
    pub shop_upgrade_material_pick: Option<UpgradeMaterialPick>,
    pub shop_upgrade_material_search: String,
    /// Open new custom material dialog.
    pub shop_new_upgrade_material: Option<NewUpgradeMaterialState>,
    /// Per-item upgrade overrides, keyed by item name.
    pub upgrade_rules: BTreeMap<String, UpgradeRule>,

    pub sheet_search: String,
    pub sheet_selected: Option<usize>,
    pub cell_selected: Option<usize>,
    pub sheet_canvas: crate::tabs::sheet_widgets::SheetCanvas,
    pub cell_history: crate::sheet_edit::CellHistory<sas_parser::sas1::texture_sheet::SpriteCell>,
    /// Single cells open in the external editor.
    pub cell_edits: crate::sheet_edit::CellEdits,
    pub sheet_rename_buffer: String,
    pub sheet_rename_for: Option<usize>,
    /// Cell metadata edits waiting for the next preset save.
    pub sheets_dirty: bool,
    /// Override PNG the external editor is working on, watched for auto-reload.
    pub texture_watch: Option<(PathBuf, std::time::SystemTime)>,

    pub char_defs: Vec<String>,
    pub char_def_search: String,
    pub char_def_selected: Option<usize>,
    pub char_def: Option<Sas1CharDef>,
    /// Copy of the char def as it was loaded, used by the editor's revert action.
    pub vanilla_char_def: Option<Sas1CharDef>,
    pub char_def_path: Option<PathBuf>,
    pub animation_selected: Option<usize>,
    pub keyframe_selected: Option<usize>,
    pub anim_selected_frame: Option<usize>,
    pub animation_language: usize,
    pub anim_selected_part: Option<usize>,
    pub anim_gizmo_mode: crate::anim_editor::AnimGizmoMode,
    pub anim_part_picker_open: bool,
    pub anim_part_picker_search: String,
    pub anim_part_picker_zoom: f32,
    pub anim_part_picker_fit: bool,
    pub anim_part_picker_actor: String,
    pub anim_part_picker_actor_cache: Option<(String, Vec<(i32, String)>)>,
    pub anim_history: AnimHistory<Sas1CharDef>,
    pub anim_pending_undo: bool,
    pub anim_pending_redo: bool,
    pub anim_playing: bool,
    pub anim_play_ticks: f32,
    pub anim_dirty: bool,
    pub anim_preview_frame: Option<usize>,
    pub anim_preview: Option<PartPreview>,
    pub anim_part_canvas: crate::tabs::part_canvas::PartCanvas,
    pub hitbox_editor: crate::tabs::hitbox::HitboxEditor,
    /// Idle sprite of the last shown monster (def, texture) at world scale. None inside when it cannot be drawn.
    pub hitbox_preview: Option<((String, String), Option<HitboxPreview>)>,
    pub skilltree: crate::skilltree::SkillTreeEditor,
    pub map_editor: crate::map_editor::MapEditor,
    pub choice_picker: crate::tabs::picker::ChoicePicker,
    pub icon_tile_picker: crate::tabs::picker::IconTilePicker,
}

impl Default for Sas1State {
    fn default() -> Self {
        Sas1State {
            root: None,
            loader_installed: false,
            loader_checked: None,
            classic: false,
            loot_variant: "enhanced",
            monster_variant: "enhanced",
            loot: None,
            monsters: None,
            vanilla_loot: None,
            vanilla_monsters: None,
            vanilla_loot_index: HashMap::new(),
            vanilla_monster_index: HashMap::new(),
            sheets: None,
            vanilla_sheets: None,
            renderer: None,
            dialog: None,
            vanilla_dialog: None,
            item_atlas: None,
            image_editor: Default::default(),
            sheet_textures: HashMap::new(),
            monster_textures: HashMap::new(),
            animation_textures: HashMap::new(),
            status: "Set the Salt and Sanctuary game folder to begin.".into(),
            item_search: String::new(),
            item_selected: None,
            item_language: 0,
            item_selected_many: HashSet::new(),
            item_grid_sel: GridSel::default(),
            item_show_modified: false,
            item_disabled: HashSet::new(),
            items_remove_all_open: false,
            items_remove_all_types: HashSet::new(),
            icon_picker: Default::default(),
            monster_search: String::new(),
            monster_selected_many: HashSet::new(),
            monster_grid_sel: GridSel::default(),
            monster_texture_failed: HashSet::new(),
            monster_selected: None,
            monster_language: 0,
            monster_show_modified: false,
            monsters_remove_all_open: false,
            monsters_remove_all_types: HashSet::new(),
            drop_picker_target: None,
            drop_picker_search: String::new(),
            drop_picker_focus: false,
            monster_equipment_picker: None,
            monster_equipment_search: String::new(),
            monster_anim_picker: None,
            monster_anim_search: String::new(),
            monster_sound_picker: None,
            monster_sound_search: String::new(),
            monster_picker_focus: false,
            shop_search: String::new(),
            shop_npc_selected: None,
            shop_node_selected: None,
            shop_entry_selected: None,
            shop_show_modified: false,
            shop_item_picker_open: false,
            shop_item_picker_search: String::new(),
            shop_item_picker_focus: false,
            shop_all_shops: false,
            shop_all_view: ShopAllView::default(),
            shop_all_search: String::new(),
            shop_all_selected: None,
            shop_shelf_grid_sel: GridSel::default(),
            shop_all_grid_sel: GridSel::default(),
            shop_item_picker_target: None,
            shop_add_all: false,
            shop_transmute_picker: None,
            shop_upgrade_material_pick: None,
            shop_upgrade_material_search: String::new(),
            shop_new_upgrade_material: None,
            upgrade_rules: BTreeMap::new(),
            sheet_search: String::new(),
            sheet_selected: None,
            cell_selected: None,
            sheet_canvas: Default::default(),
            cell_history: Default::default(),
            cell_edits: Default::default(),
            sheet_rename_buffer: String::new(),
            sheet_rename_for: None,
            sheets_dirty: false,
            texture_watch: None,
            char_defs: Vec::new(),
            char_def_search: String::new(),
            char_def_selected: None,
            char_def: None,
            vanilla_char_def: None,
            char_def_path: None,
            animation_selected: None,
            keyframe_selected: None,
            anim_selected_frame: None,
            animation_language: 0,
            anim_selected_part: None,
            anim_gizmo_mode: crate::anim_editor::AnimGizmoMode::Move,
            anim_part_picker_open: false,
            anim_part_picker_search: String::new(),
            anim_part_picker_zoom: 0.0,
            anim_part_picker_fit: true,
            anim_part_picker_actor: String::new(),
            anim_part_picker_actor_cache: None,
            anim_history: AnimHistory::default(),
            anim_pending_undo: false,
            anim_pending_redo: false,
            anim_playing: false,
            anim_play_ticks: 0.0,
            anim_dirty: false,
            anim_preview_frame: None,
            anim_preview: None,
            anim_part_canvas: Default::default(),
            hitbox_editor: Default::default(),
            hitbox_preview: None,
            skilltree: crate::skilltree::SkillTreeEditor::default(),
            map_editor: crate::map_editor::MapEditor::default(),
            choice_picker: Default::default(),
            icon_tile_picker: Default::default(),
        }
    }
}

/// The SaS1 loader's override folder, mirrored under the game's BepInEx config directory.
pub fn loader_root(game_root: &Path) -> PathBuf {
    game_root.join("BepInEx/config/amione.SaS1Resalter")
}

/// True when the loader plugin is installed in the game's BepInEx plugins folder.
/// BepInEx scans plugin subfolders, so an install inside e.g. BepInEx/plugins/SaS1Resalter counts.
pub fn loader_installed(game_root: &Path) -> bool {
    fn contains_loader(dir: &Path) -> bool {
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() && contains_loader(&entry.path()) {
                return true;
            } else if file_type.is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("amione.SaS1Resalter.dll")
            {
                return true;
            }
        }
        false
    }
    contains_loader(&game_root.join("BepInEx/plugins"))
}
pub(crate) fn variant_name(classic: bool) -> &'static str {
    if classic { "classic" } else { "enhanced" }
}

/// Where the texture cell metadata override lives in the shared preset working folder.
pub fn texture_sheet_working_path() -> PathBuf {
    crate::assets::working_root_for(sas_parser::Game::Sas1).join("texturesheet/data/master.zcm")
}

/// Where a texture pixel override lives in the shared preset working folder.
/// Image of a texture sheet, from the edited preset when it replaces the game's.
pub(crate) fn sheet_image(root: &Path, name: &str) -> Option<image::RgbaImage> {
    let override_png = texture_override_path(name);
    if override_png.exists() {
        return Some(image::open(&override_png).ok()?.to_rgba8());
    }
    let path = root.join("Content").join("gfx").join(format!("{name}.xnb"));
    sas_parser::xnb_loader::load_texture_from_path(&path.display().to_string()).ok()
}

pub(crate) fn upload_sheet(ctx: &egui::Context, name: &str, image: image::RgbaImage) -> TextureHandle {
    let size = [image.width() as usize, image.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(format!("map_sheet_{name}"), color, TextureOptions::LINEAR)
}

pub fn texture_override_path(name: &str) -> PathBuf {
    crate::assets::working_root_for(sas_parser::Game::Sas1)
        .join("textures")
        .join(format!("{name}.png"))
}

/// Where a character definition override lives in the shared preset working folder.
pub fn char_def_working_path(name: &str, classic: bool) -> PathBuf {
    crate::assets::working_root_for(sas_parser::Game::Sas1)
        .join("character/data")
        .join(variant_name(classic))
        .join(format!("{name}.zsx"))
}

/// The game's own character definition, preferring the selected data variant.
pub fn char_def_game_path(root: &Path, name: &str, classic: bool) -> PathBuf {
    let direct = root
        .join("character/data")
        .join(variant_name(classic))
        .join(format!("{name}.zsx"));
    if direct.exists() {
        return direct;
    }
    root.join("character/data")
        .join(variant_name(!classic))
        .join(format!("{name}.zsx"))
}

/// Serialize a character definition to a working or preset path.
pub(crate) fn write_char_def_file(char_def: &Sas1CharDef, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = char_def.to_bytes().map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Load path for a character definition: preset working override first, then the game file.
pub fn char_def_load_path(root: &Path, name: &str, classic: bool) -> PathBuf {
    let working = char_def_working_path(name, classic);
    if working.exists() {
        return working;
    }
    let fallback = crate::assets::working_root_for(sas_parser::Game::Sas1)
        .join("character/data")
        .join(variant_name(!classic))
        .join(format!("{name}.zsx"));
    if fallback.exists() {
        return fallback;
    }
    char_def_game_path(root, name, classic)
}

/// Category 7 flags at or above this value belong to custom upgrade materials.
pub const CUSTOM_MATERIAL_FLAG_BASE: i32 = 1000;

/// Material family type selected by an item's `upgrade` field. Mirrors LootDef.GetUpgradeMaterial.
pub fn upgrade_material_type(upgrade: i32) -> i32 {
    match upgrade {
        0 => 2,
        1 => 4,
        2 => 0,
        4 => 1,
        5 => 6,
        _ => 2,
    }
}

/// Material tier used by an upgrade level. Mirrors LootDef.GetUpgradeMaterialLevel.
pub fn upgrade_material_level(level: i32) -> i32 {
    match level {
        0 | 1 => 0,
        2 | 3 => 1,
        4 | 5 => 2,
        6 => 3,
        _ => 0,
    }
}

/// Default material count for an upgrade level. Mirrors LootDef.GetUpgradeMaterialCount.
pub fn upgrade_material_count(level: i32) -> i32 {
    match level {
        0 | 2 | 4 | 6 => 1,
        1 | 3 | 5 => 2,
        _ => 1,
    }
}

/// Default salt cost for an upgrade level. Mirrors LootDef.GetUpgradeSaltCost.
pub fn upgrade_salt_cost(level: i32) -> i32 {
    match level {
        0 => 250,
        1 => 500,
        2 => 1000,
        3 => 1500,
        4 => 2500,
        5 => 5000,
        6 => 10000,
        _ => 500,
    }
}

pub fn upgrade_material_for_tier(
    loot: &LootCatalog,
    material_type: i32,
    tier: i32,
) -> Option<&sas_parser::sas1::LootDef> {
    loot.categories
        .get(7)?
        .items
        .iter()
        .find(|def| def.loot_type == material_type && def.flags == tier)
}

/// Vanilla upgrade material definitions use flags 0 to 3. Custom materials use the high range.
pub fn is_upgrade_material(def: &sas_parser::sas1::LootDef) -> bool {
    def.flags <= 3 || def.flags >= CUSTOM_MATERIAL_FLAG_BASE
}

/// Human-readable material family label for the upgrade group editor.
pub fn material_type_name(material_type: i32) -> &'static str {
    match material_type {
        0 => "Charred (red)",
        1 => "Frozen (blue)",
        2 => "Soldier (white)",
        4 => "Drowned (drowning)",
        6 => "Beastly (beast)",
        _ => "Unknown family",
    }
}

fn canonical_group_family(name: &str) -> Option<i32> {
    match name.trim().to_ascii_lowercase().as_str() {
        "soldier" => Some(2),
        "drowned" => Some(4),
        "charred" => Some(0),
        "frozen" => Some(1),
        "beast" => Some(6),
        _ => None,
    }
}

/// Expand named Loot Upgrades groups into per-item rules. Explicit per-item rules win.
/// Returns warnings for groups or materials that cannot be resolved.
pub fn expand_loot_upgrade_groups(
    loot: &LootCatalog,
    upgrades: &sas_parser::sidecars::LootUpgradesFile,
    rules: &mut BTreeMap<String, UpgradeRule>,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let Some(materials) = loot.categories.get(7) else {
        if !upgrades.groups.is_empty() {
            warnings.push("The loot catalog has no category 7 materials.".to_string());
        }
        return warnings;
    };
    let canonical = ["soldier", "drowned", "charred", "frozen", "beast"];
    let mut ordered: Vec<(&String, &sas_parser::sidecars::LootUpgradeGroup)> =
        upgrades.groups.iter().collect();
    ordered.sort_by_key(|(name, _)| {
        let lower = name.to_ascii_lowercase();
        canonical
            .iter()
            .position(|candidate| *candidate == lower)
            .unwrap_or(canonical.len())
    });
    for (group_name, group) in ordered {
        if group.materials.is_empty() {
            continue;
        }
        let mut family: Option<i32> = None;
        let mut levels = Vec::with_capacity(group.materials.len());
        let mut invalid = false;
        for (level, entry) in group.materials.iter().enumerate() {
            let Some(material) = materials.items.iter().find(|def| def.name == entry.name) else {
                warnings.push(format!(
                    "group '{group_name}' level {level}: material '{}' not found",
                    entry.name
                ));
                invalid = true;
                break;
            };
            if material.name.chars().any(char::is_whitespace) {
                warnings.push(format!(
                    "group '{group_name}' level {level}: material name cannot contain spaces"
                ));
                invalid = true;
                break;
            }
            match family {
                None => family = Some(material.loot_type),
                Some(expected) if expected != material.loot_type => {
                    warnings.push(format!(
                        "group '{group_name}' level {level}: material '{}' uses type {}, expected {}",
                        material.name, material.loot_type, expected
                    ));
                    invalid = true;
                    break;
                }
                _ => {}
            }
            levels.push(UpgradeLevelRule {
                material: material.name.clone(),
                count: entry.req_count.max(0),
                salt: entry.salt_cost.max(0),
            });
        }
        if invalid {
            continue;
        }
        let Some(family) = family else {
            continue;
        };
        if let Some(expected) = canonical_group_family(group_name)
            && expected != family
        {
            warnings.push(format!(
                "group '{group_name}' materials use type {family}, expected {expected} for that group name"
            ));
            continue;
        }
        let explicit_targets: Vec<String> = group
            .items
            .iter()
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect();
        let targets: Vec<String> = if !explicit_targets.is_empty() {
            explicit_targets
        } else {
            loot.categories
                .iter()
                .take(3)
                .flat_map(|category| category.items.iter())
                .filter(|def| upgrade_material_type(def.upgrade) == family)
                .map(|def| def.name.clone())
                .collect()
        };
        for target in targets {
            if rules.contains_key(&target) {
                continue;
            }
            rules.insert(
                target,
                UpgradeRule {
                    levels: levels.clone(),
                },
            );
        }
    }
    warnings
}

/// Build the default seven-level rule for an item from the current loot catalog.
/// Returns None when the item is missing or a family material is missing.
pub fn default_upgrade_rule(loot: &LootCatalog, item_name: &str) -> Option<UpgradeRule> {
    let def = loot.find(item_name)?;
    if !(0..=2).contains(&def.category) {
        return None;
    }
    let material_type = upgrade_material_type(def.upgrade);
    let mut levels = Vec::with_capacity(7);
    for level in 0..7 {
        let material =
            upgrade_material_for_tier(loot, material_type, upgrade_material_level(level))?;
        levels.push(UpgradeLevelRule {
            material: material.name.clone(),
            count: upgrade_material_count(level),
            salt: upgrade_salt_cost(level),
        });
    }
    Some(UpgradeRule { levels })
}

/// Custom rule when one exists, otherwise the current defaults.
pub fn upgrade_rule_for(
    loot: &LootCatalog,
    rules: &BTreeMap<String, UpgradeRule>,
    item_name: &str,
) -> Option<UpgradeRule> {
    rules
        .get(item_name)
        .cloned()
        .or_else(|| default_upgrade_rule(loot, item_name))
}

/// Smallest custom flags value at or above the base that no category 7 item uses.
pub fn next_custom_material_flags(loot: &LootCatalog) -> i32 {
    let used: HashSet<i32> = loot
        .categories
        .get(7)
        .map(|category| category.items.iter().map(|def| def.flags).collect())
        .unwrap_or_default();
    let mut flags = CUSTOM_MATERIAL_FLAG_BASE;
    while used.contains(&flags) {
        flags += 1;
    }
    flags
}

/// Append a custom category 7 material and return its flags value.
pub fn add_custom_upgrade_material(
    loot: &mut LootCatalog,
    material_type: i32,
    name: &str,
    title: &str,
    img: i32,
    source: Option<&sas_parser::sas1::LootDef>,
) -> Result<i32, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Material name cannot be empty.".into());
    }
    if name.chars().any(char::is_whitespace) {
        return Err("Material name cannot contain spaces.".into());
    }
    if loot.flat_iter().any(|def| def.name == name) {
        return Err(format!("An item named '{name}' already exists."));
    }
    let title = title.trim();
    let title = if title.is_empty() { name } else { title };
    let flags = next_custom_material_flags(loot);
    let Some(category) = loot.categories.get_mut(7) else {
        return Err("The loot catalog has no category 7.".into());
    };
    category.items.push(sas_parser::sas1::LootDef {
        name: name.to_string(),
        title: vec![title.to_string(); LOOT_LANGUAGES],
        texture: source.map(|def| def.texture.clone()).unwrap_or_default(),
        category: 7,
        loot_type: material_type,
        upgrade_fac: source.map(|def| def.upgrade_fac).unwrap_or(1.0),
        flags,
        weight: source.map(|def| def.weight).unwrap_or(0.0),
        special: source.map(|def| def.special).unwrap_or(0),
        img,
        value: source.map(|def| def.value).unwrap_or(0.0),
        durability: source.map(|def| def.durability).unwrap_or(0.0),
        ..Default::default()
    });
    Ok(flags)
}

/// Render the plugin's line-based upgrade rules file. Returns warnings for skipped rules.
pub fn upgrade_rules_text(
    loot: &LootCatalog,
    rules: &BTreeMap<String, UpgradeRule>,
) -> (String, Vec<String>) {
    let mut text = String::from("# SaS1Resalter upgrade rules v1\n");
    let mut warnings = Vec::new();
    for (item_name, rule) in rules {
        if item_name.chars().any(char::is_whitespace) {
            warnings.push(format!("{item_name}: item names cannot contain spaces"));
            continue;
        }
        let Some(def) = loot.find(item_name) else {
            warnings.push(format!("{item_name}: item not found"));
            continue;
        };
        if !(0..=2).contains(&def.category) {
            warnings.push(format!(
                "{item_name}: only weapons, shields and armor can upgrade"
            ));
            continue;
        }
        if rule.levels.is_empty() {
            warnings.push(format!("{item_name}: upgrade rule has no levels"));
            continue;
        }
        let family_type = upgrade_material_type(def.upgrade);
        let mut material_type: Option<i32> = None;
        let mut level_lines = Vec::new();
        let mut invalid = false;
        for (level, entry) in rule.levels.iter().enumerate() {
            let Some(material) = loot
                .categories
                .get(7)
                .and_then(|category| category.items.iter().find(|def| def.name == entry.material))
            else {
                warnings.push(format!(
                    "{item_name}: level {level} material '{}' not found",
                    entry.material
                ));
                invalid = true;
                break;
            };
            if material.name.chars().any(char::is_whitespace) {
                warnings.push(format!(
                    "{item_name}: level {level} material name cannot contain spaces"
                ));
                invalid = true;
                break;
            }
            let first_match = loot.categories.get(7).and_then(|category| {
                category
                    .items
                    .iter()
                    .find(|def| def.loot_type == material.loot_type && def.flags == material.flags)
            });
            if first_match.map(|def| def.name.as_str()) != Some(material.name.as_str()) {
                warnings.push(format!(
                    "{item_name}: level {level} material '{}' is shadowed by another category 7 item with the same type and flags",
                    material.name
                ));
                invalid = true;
                break;
            }
            match material_type {
                None => material_type = Some(material.loot_type),
                Some(expected) if expected != material.loot_type => {
                    warnings.push(format!(
                        "{item_name}: level {level} material '{}' uses type {}, expected {}",
                        material.name, material.loot_type, expected
                    ));
                    invalid = true;
                    break;
                }
                _ => {}
            }
            level_lines.push(format!(
                "L {} {} {} {}\n",
                level,
                material.flags,
                entry.count.max(0),
                entry.salt.max(0)
            ));
        }
        let Some(material_type) = material_type else {
            continue;
        };
        if invalid {
            continue;
        }
        if material_type != family_type {
            warnings.push(format!(
                "{item_name}: materials use type {} but the item's upgrade family uses type {}",
                material_type, family_type
            ));
            continue;
        }
        text.push_str(&format!("I {} {}\n", item_name, material_type));
        for line in level_lines {
            text.push_str(&line);
        }
    }
    (text, warnings)
}

/// Write the plugin's upgrade rules file into the loader config folder.
pub fn write_upgrade_rules_file(
    game_root: &Path,
    loot: &LootCatalog,
    rules: &BTreeMap<String, UpgradeRule>,
) -> Result<Vec<String>, String> {
    let (text, warnings) = upgrade_rules_text(loot, rules);
    let path = loader_root(game_root).join("upgrade_rules.txt");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let temp = path.with_extension("txt.tmp");
    fs::write(&temp, text).map_err(|e| format!("{}: {e}", temp.display()))?;
    if fs::rename(&temp, &path).is_err() {
        let _ = fs::remove_file(&path);
        fs::rename(&temp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(warnings)
}

fn write_override(game_root: &Path, relative: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let path = loader_root(game_root).join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

impl Sas1State {
    pub fn load(&mut self, root: &Path, classic: bool) -> Result<(), String> {
        let loot_variant = data_variant(root, "loot", "loot.zlx", classic);
        let monster_variant = data_variant(root, "monsters", "monsters.zox", classic);
        let loot_path = root.join("loot/data").join(loot_variant).join("loot.zlx");
        let monster_path = root
            .join("monsters/data")
            .join(monster_variant)
            .join("monsters.zox");
        let loot =
            LootCatalog::load(&loot_path).map_err(|e| format!("{}: {e}", loot_path.display()))?;
        let monsters = MonsterCatalog::load(&monster_path)
            .map_err(|e| format!("{}: {e}", monster_path.display()))?;
        let vanilla_sheets = sprite::load_sheets(root)?;
        let working_master = texture_sheet_working_path();
        let sheets = if working_master.exists() {
            TextureSheetCatalog::load(&working_master)
                .map_err(|e| format!("{}: {e}", working_master.display()))?
        } else {
            vanilla_sheets.clone()
        };
        let dialog_variant = data_variant(root, "dialog", "dialog.zdx", classic);
        let dialog_path = root
            .join("dialog/data")
            .join(dialog_variant)
            .join("dialog.zdx");
        let (dialog, dialog_error) = match sas_parser::sas1::DialogCatalog::load(&dialog_path) {
            Ok(dialog) => (Some(dialog), None),
            Err(error) => (None, Some(format!("{}: {error}", dialog_path.display()))),
        };
        self.vanilla_loot_index = loot.name_index();
        self.vanilla_monster_index = monsters
            .monsters
            .iter()
            .enumerate()
            .map(|(index, def)| (def.name.clone(), index))
            .collect();
        self.vanilla_loot = Some(loot.clone());
        self.vanilla_monsters = Some(monsters.clone());
        self.loot = Some(loot);
        self.monsters = Some(monsters);
        self.sheets = Some(sheets.clone());
        self.vanilla_sheets = Some(vanilla_sheets);
        self.dialog = dialog.clone();
        self.vanilla_dialog = dialog;
        self.renderer = Some(SpriteRenderer::new(root, sheets));
        self.root = Some(root.to_path_buf());
        self.loader_installed = loader_installed(root);
        self.loader_checked = Some(std::time::Instant::now());
        self.classic = classic;
        self.loot_variant = loot_variant;
        self.monster_variant = monster_variant;
        self.item_atlas = None;
        self.image_editor = Default::default();
        self.icon_picker = Default::default();
        self.sheet_textures.clear();
        self.monster_textures.clear();
        self.hitbox_preview = None;
        self.monster_texture_failed.clear();
        self.animation_textures.clear();
        self.char_defs.clear();
        self.char_def_selected = None;
        self.char_def = None;
        self.vanilla_char_def = None;
        self.sheet_selected = None;
        self.cell_selected = None;
        self.item_selected = None;
        self.item_selected_many.clear();
        self.monster_selected = None;
        self.monster_selected_many.clear();
        self.shop_npc_selected = None;
        self.shop_node_selected = None;
        self.shop_entry_selected = None;
        self.shop_all_selected = None;
        self.shop_shelf_grid_sel.reset_gesture();
        self.shop_transmute_picker = None;
        self.shop_upgrade_material_pick = None;
        self.shop_upgrade_material_search.clear();
        self.shop_new_upgrade_material = None;
        self.upgrade_rules.clear();
        self.sheets_dirty = false;
        self.texture_watch = None;
        self.sheet_canvas = Default::default();
        self.cell_history = Default::default();
        self.cell_edits = Default::default();
        self.scan_char_defs();
        self.reload_skilltree(None);
        self.map_editor = crate::map_editor::MapEditor::default();
        self.status.clear();
        if let Some(error) = dialog_error {
            self.status = format!("Dialog: {error}");
        }
        Ok(())
    }

    fn scan_char_defs(&mut self) {
        let Some(root) = &self.root else {
            return;
        };
        let mut names = Vec::new();
        let bases = [
            root.join("character/data"),
            crate::assets::working_root_for(sas_parser::Game::Sas1).join("character/data"),
        ];
        for base in bases {
            for folder in ["enhanced", "classic"] {
                let dir = base.join(folder);
                if let Ok(entries) = fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|e| e.to_str()) == Some("zsx")
                            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                        {
                            if !names.iter().any(|name| name == stem) {
                                names.push(stem.to_string());
                            }
                        }
                    }
                }
            }
        }
        names.sort();
        self.char_defs = names;
    }

    pub(crate) fn ensure_atlas(&mut self, ctx: &egui::Context) {
        if self.item_atlas.is_some() {
            return;
        }
        let Some(root) = &self.root else {
            return;
        };
        match crate::atlas::ItemAtlas::load_with_layout(root, ctx, crate::atlas::AtlasLayout::Sas1)
        {
            Ok(atlas) => self.item_atlas = Some(atlas),
            Err(error) => self.status = format!("Item atlas: {error}"),
        }
    }

    /// Cached loader presence. Rechecks a few seconds after the last check so installing the
    /// plugin while the editor is open clears the warning without a restart.
    pub fn loader_installed_cached(&mut self) -> bool {
        let Some(root) = self.root.clone() else {
            return false;
        };
        if self
            .loader_checked
            .is_none_or(|checked| checked.elapsed().as_secs() >= 2)
        {
            self.loader_installed = loader_installed(&root);
            self.loader_checked = Some(std::time::Instant::now());
        }
        self.loader_installed
    }

    fn finish_override(&mut self, root: &Path) {
        let root_path = loader_root(root);
        if loader_installed(root) {
            self.status = format!("Saved loader overrides at {}", root_path.display());
        } else {
            self.status = format!(
                "Saved loader overrides at {}. SaS1Resalter is not installed, so the game will not read them.",
                root_path.display()
            );
        }
    }

    pub fn save_loot(&mut self) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err("No game folder".into());
        };
        let Some(loot) = &self.loot else {
            return Err("No loot catalog".into());
        };
        let relative = Path::new("loot/data")
            .join(self.loot_variant)
            .join("loot.zlx");
        let bytes = loot.to_bytes().map_err(|e| e.to_string())?;
        write_override(&root, &relative, &bytes)?;
        self.finish_override(&root);
        Ok(())
    }

    pub fn save_monsters(&mut self) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err("No game folder".into());
        };
        let Some(monsters) = &self.monsters else {
            return Err("No monster catalog".into());
        };
        let relative = Path::new("monsters/data")
            .join(self.monster_variant)
            .join("monsters.zox");
        let bytes = monsters.to_bytes().map_err(|e| e.to_string())?;
        write_override(&root, &relative, &bytes)?;
        self.finish_override(&root);
        Ok(())
    }

    /// Write edited texture cell metadata into the preset working folder.
    /// Preset save calls this, then snapshots the folder into the preset.
    pub(crate) fn flush_sheets_to_working(&mut self) -> Result<(), String> {
        if !self.sheets_dirty {
            return Ok(());
        }
        let Some(sheets) = &self.sheets else {
            return Err("No texture sheet catalog".into());
        };
        let bytes = sheets.to_bytes().map_err(|e| e.to_string())?;
        let path = texture_sheet_working_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        self.sheets_dirty = false;
        Ok(())
    }

    /// Reload the sheet catalog from the preset working folder, falling back to the game file.
    pub(crate) fn reload_sheets_from_working(&mut self) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err("No game folder".into());
        };
        let vanilla = sprite::load_sheets(&root)?;
        let path = texture_sheet_working_path();
        let sheets = if path.exists() {
            TextureSheetCatalog::load(&path).map_err(|e| format!("{}: {e}", path.display()))?
        } else {
            vanilla.clone()
        };
        self.sheets = Some(sheets.clone());
        self.vanilla_sheets = Some(vanilla);
        self.sheet_selected = None;
        self.cell_selected = None;
        self.sheet_textures.clear();
        self.sheet_rename_for = None;
        self.sheets_dirty = false;
        self.texture_watch = None;
        self.sheet_canvas = Default::default();
        self.cell_history = Default::default();
        self.cell_edits = Default::default();
        self.renderer = Some(SpriteRenderer::new(&root, sheets));
        Ok(())
    }

    /// Write the in-memory character definition into the preset working folder.
    /// Preset save calls this, then snapshots the folder into the preset.
    pub(crate) fn flush_char_def_to_working(&mut self) -> Result<(), String> {
        if !self.anim_dirty {
            return Ok(());
        }
        let Some(char_def) = self.char_def.as_ref() else {
            return Ok(());
        };
        let name = if char_def.name.trim().is_empty() {
            self.char_def_selected
                .and_then(|index| self.char_defs.get(index))
                .cloned()
                .ok_or("No char def name")?
        } else {
            char_def.name.clone()
        };
        let path = char_def_working_path(&name, self.classic);
        write_char_def_file(char_def, &path)?;
        self.anim_dirty = false;
        Ok(())
    }

    /// Drop the open character definition and rescan the game and working folders.
    pub(crate) fn reload_char_defs(&mut self) {
        self.char_def = None;
        self.vanilla_char_def = None;
        self.char_def_path = None;
        self.char_def_selected = None;
        self.animation_selected = None;
        self.keyframe_selected = None;
        self.anim_selected_frame = None;
        self.anim_selected_part = None;
        self.anim_part_picker_open = false;
        self.anim_part_picker_search.clear();
        self.anim_part_picker_fit = true;
        self.anim_part_picker_zoom = 0.0;
        self.anim_part_picker_actor.clear();
        self.anim_part_picker_actor_cache = None;
        self.anim_playing = false;
        self.anim_dirty = false;
        self.anim_preview_frame = None;
        self.anim_preview = None;
        self.scan_char_defs();
    }

    /// Write the working dialog catalog (merchant shop scripts) to the loader override.
    pub fn save_dialog(&mut self) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err("No game folder".into());
        };
        let Some(dialog) = &self.dialog else {
            return Err("No dialog catalog".into());
        };
        let bytes = dialog.to_bytes().map_err(|e| e.to_string())?;
        self.write_dialog_bytes(&root, &bytes)?;
        self.finish_override(&root);
        Ok(())
    }

    fn write_dialog_bytes(&self, root: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
        let variant = data_variant(root, "dialog", "dialog.zdx", self.classic);
        write_override(
            root,
            &Path::new("dialog/data").join(variant).join("dialog.zdx"),
            bytes,
        )
    }

    /// Write a merged dialog catalog to the loader override.
    pub fn write_dialog(&mut self, dialog: &sas_parser::sas1::DialogCatalog) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err("No game folder".into());
        };
        let bytes = dialog.to_bytes().map_err(|e| e.to_string())?;
        self.write_dialog_bytes(&root, &bytes)?;
        self.dialog = Some(dialog.clone());
        self.finish_override(&root);
        Ok(())
    }

    /// Write merged catalogs to the loader override folder. Game files are never replaced.
    pub fn write_catalogs(
        &mut self,
        loot: &LootCatalog,
        monsters: &MonsterCatalog,
    ) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err("No game folder".into());
        };
        let loot_bytes = loot.to_bytes().map_err(|e| e.to_string())?;
        let monster_bytes = monsters.to_bytes().map_err(|e| e.to_string())?;
        write_override(
            &root,
            &Path::new("loot/data")
                .join(self.loot_variant)
                .join("loot.zlx"),
            &loot_bytes,
        )?;
        write_override(
            &root,
            &Path::new("monsters/data")
                .join(self.monster_variant)
                .join("monsters.zox"),
            &monster_bytes,
        )?;
        self.finish_override(&root);
        Ok(())
    }

    pub(crate) fn sheet_texture(
        &mut self,
        ctx: &egui::Context,
        name: &str,
    ) -> Option<TextureHandle> {
        if let Some(handle) = self.sheet_textures.get(name) {
            return Some(handle.clone());
        }
        let image = sheet_image(self.root.as_ref()?, name)?;
        let handle = upload_sheet(ctx, name, image);
        self.sheet_textures.insert(name.to_string(), handle.clone());
        Some(handle)
    }

    pub(crate) fn add_override_dir(_root: &Path) -> Result<PathBuf, String> {
        let dir = crate::assets::working_root_for(sas_parser::Game::Sas1).join("textures");
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create textures dir: {e}"))?;
        Ok(dir)
    }

    pub(crate) fn import_texture_override(&mut self, name: &str, src: &Path) -> Result<(), String> {
        let root = self.root.clone().ok_or("No game folder loaded")?;
        let dir = Self::add_override_dir(&root)?;
        let image = image::open(src).map_err(|e| format!("Failed to read image: {e}"))?;
        image
            .to_rgba8()
            .save(dir.join(format!("{name}.png")))
            .map_err(|e| format!("Failed to write PNG override: {e}"))?;
        self.sheet_textures.remove(name);
        self.texture_watch = None;
        Ok(())
    }

    pub(crate) fn open_texture_override_external(
        &mut self,
        name: &str,
        editor: &str,
    ) -> Result<PathBuf, String> {
        let root = self.root.clone().ok_or("No game folder loaded")?;
        let dir = Self::add_override_dir(&root)?;
        let dest = dir.join(format!("{name}.png"));
        if !dest.exists() {
            let xnb = root.join("Content").join("gfx").join(format!("{name}.xnb"));
            let image = sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())?;
            image
                .save(&dest)
                .map_err(|e| format!("Failed to seed PNG override: {e}"))?;
        }
        crate::sheet_edit::launch_editor(&dest, editor)?;
        let modified = fs::metadata(&dest).and_then(|m| m.modified()).ok();
        if let Some(modified) = modified {
            self.texture_watch = Some((dest.clone(), modified));
        }
        Ok(dest)
    }

    /// Reload a sheet whose image was saved in an external editor. Runs on every tab.
    pub(crate) fn poll_texture_override(&mut self) {
        let Some((path, last)) = self.texture_watch.clone() else {
            return;
        };
        let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
        if let Some(modified) = modified
            && modified != last
        {
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default()
                .to_string();
            self.sheet_textures.remove(&name);
            self.map_editor.missing_textures.remove(&name);
            self.texture_watch = Some((path, modified));
        }
    }

    /// Add a blank cell to the sheet at `index`: reuse the first empty slot, otherwise append a new cell at the end. Returns the new cell index.
    /// Map sheets always get a new cell, since a map may still hold the index of an empty slot.
    pub(crate) fn add_sheet_cell(&mut self, index: usize) -> Option<usize> {
        let sheet = self.sheets.as_mut()?.sheets.get_mut(index)?;
        let empty = sheet.cells.iter().position(|cell| cell.is_none());
        let cell_index = if let Some(slot) = empty.filter(|_| !crate::map_sprites::is_map_sheet(sheet.kind)) {
            sheet.cells[slot] = Some(sas_parser::sas1::texture_sheet::SpriteCell::default());
            slot
        } else {
            sheet
                .cells
                .push(Some(sas_parser::sas1::texture_sheet::SpriteCell::default()));
            sheet.cells.len() - 1
        };
        self.sheets_dirty = true;
        Some(cell_index)
    }

    /// Name and cells of the selected sheet.
    pub(crate) fn selected_cells(
        &self,
    ) -> Option<(
        String,
        Vec<Option<sas_parser::sas1::texture_sheet::SpriteCell>>,
    )> {
        let sheet = self.sheets.as_ref()?.sheets.get(self.sheet_selected?)?;
        Some((sheet.name.clone(), sheet.cells.clone()))
    }

    /// Note this frame's cell edits for undo. `before` is what `selected_cells` gave at its start.
    pub(crate) fn record_cells(
        &mut self,
        before: Option<(
            String,
            Vec<Option<sas_parser::sas1::texture_sheet::SpriteCell>>,
        )>,
        busy: bool,
    ) {
        if let (Some((name, before)), Some((now, after))) = (before, self.selected_cells())
            && name == now
        {
            self.cell_history.record(&name, before, &after, busy);
        }
    }

    pub(crate) fn undo_cells(&mut self) {
        let Some(index) = self.sheet_selected else {
            return;
        };
        if let Some(sheet) = self
            .sheets
            .as_mut()
            .and_then(|catalog| catalog.sheets.get_mut(index))
            && let Some(mut cells) = self.cell_history.undo(&sheet.name)
        {
            // A map may already use the added cells, and it can't be read when their indexes are gone.
            if crate::map_sprites::is_map_sheet(sheet.kind) && cells.len() < sheet.cells.len() {
                cells.resize(sheet.cells.len(), None);
            }
            sheet.cells = cells;
            self.sheets_dirty = true;
            self.cell_selected = self
                .cell_selected
                .filter(|&cell| sheet.cells.get(cell).is_some_and(Option::is_some));
        }
    }

    /// Add a cell sized like the selected one in free space, with a centered origin, and select it.
    pub(crate) fn add_placed_cell(&mut self, index: usize) -> Result<usize, String> {
        let root = self.root.clone().ok_or("No game folder loaded")?;
        let sheet = self
            .sheets
            .as_ref()
            .and_then(|catalog| catalog.sheets.get(index))
            .ok_or("Texture no longer exists")?;
        let name = sheet.name.clone();
        let selected = self
            .cell_selected
            .and_then(|cell| sheet.cells.get(cell)?.as_ref())
            .map(|c| (c.x, c.y, c.width, c.height));
        let (w, h) = crate::sheet_edit::new_cell_size(selected);
        let used: Vec<_> = sheet
            .cells
            .iter()
            .flatten()
            .map(|c| (c.x, c.y, c.width, c.height))
            .collect();
        let placed = crate::sheet_edit::place_new_cell(
            &texture_override_path(&name),
            &root.join("Content").join("gfx").join(format!("{name}.xnb")),
            &used,
            w,
            h,
        )?;
        let new_index = self
            .add_sheet_cell(index)
            .ok_or("Texture no longer exists")?;
        if let Some(cell) = self
            .sheets
            .as_mut()
            .and_then(|catalog| catalog.sheets.get_mut(index))
            .and_then(|sheet| sheet.cells[new_index].as_mut())
        {
            (cell.x, cell.y, cell.width, cell.height) = (placed.x, placed.y, w, h);
            cell.origin_x = placed.x as f32 + w as f32 / 2.0;
            cell.origin_y = placed.y as f32 + h as f32 / 2.0;
        }
        self.cell_selected = Some(new_index);
        self.status = match placed.grown {
            Some((width, height)) => {
                self.sheet_textures.remove(&name);
                format!("Added cell {new_index}, the sheet grew to {width}x{height}")
            }
            None => format!("Added cell {new_index} to '{name}'"),
        };
        Ok(new_index)
    }

    /// Open one cell of the sheet in the external editor.
    pub(crate) fn edit_cell(
        &mut self,
        index: usize,
        cell: usize,
        editor: &str,
    ) -> Result<PathBuf, String> {
        let root = self.root.clone().ok_or("No game folder loaded")?;
        let sheet = self
            .sheets
            .as_ref()
            .and_then(|catalog| catalog.sheets.get(index))
            .ok_or("Texture no longer exists")?;
        let c = sheet
            .cells
            .get(cell)
            .and_then(Option::as_ref)
            .ok_or("Select a cell first")?;
        let name = sheet.name.clone();
        let temp = self.cell_edits.export(
            &crate::sheet_edit::cell_temp_dir().join("sas1"),
            &name,
            cell,
            (c.x, c.y, c.width, c.height),
            texture_override_path(&name),
            root.join("Content").join("gfx").join(format!("{name}.xnb")),
        )?;
        crate::sheet_edit::launch_editor(&temp, editor)?;
        Ok(temp)
    }

    /// Pick up external cell saves. Runs on every tab.
    pub(crate) fn poll_cell_edits(&mut self) {
        let sheets = self.sheets.as_ref();
        let events = self.cell_edits.poll(|name, cell| {
            let cell = sheets?.get(name)?.cells.get(cell)?.as_ref()?;
            Some((cell.x, cell.y, cell.width, cell.height))
        });
        for event in events {
            if let Some(name) = event.changed {
                self.sheet_textures.remove(&name);
                self.map_editor.missing_textures.remove(&name);
            }
            self.status = event.message;
        }
    }

    pub(crate) fn rename_sheet(&mut self, index: usize, new_name: &str) -> Result<(), String> {
        let new_name = new_name.trim();
        if new_name.is_empty() {
            return Err("Texture name cannot be empty".to_string());
        }
        let root = self.root.clone().ok_or("No game folder loaded")?;
        let old_name = self
            .sheets
            .as_ref()
            .and_then(|catalog| catalog.sheets.get(index))
            .map(|sheet| sheet.name.clone())
            .ok_or("Texture no longer exists")?;
        if old_name == new_name {
            return Ok(());
        }
        if self.sheets.as_ref().is_some_and(|catalog| {
            catalog
                .sheets
                .iter()
                .enumerate()
                .any(|(i, sheet)| i != index && sheet.name == new_name)
        }) {
            return Err(format!("A texture named '{new_name}' already exists"));
        }

        // The sheet name is also the texture asset name. Seed a PNG override under the new name
        // so the renamed texture still has pixels.
        let dir = Self::add_override_dir(&root)?;
        let new_png = dir.join(format!("{new_name}.png"));
        if !new_png.exists() {
            let old_png = dir.join(format!("{old_name}.png"));
            if old_png.exists() {
                fs::copy(&old_png, &new_png)
                    .map_err(|e| format!("Failed to copy PNG override: {e}"))?;
            } else {
                let xnb = root
                    .join("Content")
                    .join("gfx")
                    .join(format!("{old_name}.xnb"));
                if let Ok(image) =
                    sas_parser::xnb_loader::load_texture_from_path(&xnb.display().to_string())
                {
                    image
                        .save(&new_png)
                        .map_err(|e| format!("Failed to seed renamed PNG: {e}"))?;
                }
            }
        }

        self.cell_edits.rename(&old_name, new_name, new_png);
        if let Some(catalog) = self.sheets.as_mut()
            && let Some(sheet) = catalog.sheets.get_mut(index)
        {
            sheet.name = new_name.to_string();
            catalog.by_name.clear();
            for (i, sheet) in catalog.sheets.iter().enumerate() {
                catalog.by_name.insert(sheet.name.clone(), i);
            }
        }
        self.sheet_textures.clear();
        self.sheet_rename_for = None;
        self.sheets_dirty = true;
        Ok(())
    }

    pub(crate) fn reset_texture_to_vanilla(&mut self, index: usize) -> Result<(), String> {
        let name = self
            .sheets
            .as_ref()
            .and_then(|catalog| catalog.sheets.get(index))
            .map(|sheet| sheet.name.clone())
            .ok_or("Texture no longer exists")?;
        let vanilla = self
            .vanilla_sheets
            .as_ref()
            .and_then(|catalog| catalog.get(&name))
            .cloned()
            .ok_or_else(|| format!("'{name}' is not a vanilla texture"))?;
        if let Some(catalog) = self.sheets.as_mut()
            && let Some(sheet) = catalog.sheets.get_mut(index)
        {
            sheet.cells = vanilla.cells;
        }
        self.cell_edits.forget(&name);
        let png = texture_override_path(&name);
        let _ = fs::remove_file(png);
        self.sheet_textures.remove(&name);
        self.texture_watch = None;
        self.sheets_dirty = true;
        Ok(())
    }

    pub(crate) fn monster_texture(
        &mut self,
        ctx: &egui::Context,
        def: &str,
        texture: &str,
    ) -> Option<TextureHandle> {
        let key = if def.is_empty() {
            texture.to_string()
        } else {
            def.to_string()
        };
        if let Some(handle) = self.monster_textures.get(&key) {
            return Some(handle.clone());
        }
        let root = self.root.clone()?;
        let renderer = self.renderer.as_mut()?;
        // Prefer the rendered char-def frame. Props with no idle animation use their first
        // animation; if the char def cannot render at all, show the first sheet cell instead.
        let image = if def.is_empty() {
            None
        } else {
            sprite::load_char_def(&root, def, !self.classic)
                .ok()
                .and_then(|char_def| {
                    renderer.monster_preview(
                        &char_def,
                        if texture.is_empty() {
                            None
                        } else {
                            Some(texture)
                        },
                        1.0,
                    )
                })
        }
        .or_else(|| {
            if texture.is_empty() {
                None
            } else {
                renderer.sheet_cell_preview(texture, 1.0)
            }
        })?;
        let width = image.width();
        let height = image.height();
        let color = ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            &image.into_vec(),
        );
        let handle = ctx.load_texture(format!("sas1_monster_{key}"), color, TextureOptions::LINEAR);
        self.monster_textures.insert(key, handle.clone());
        Some(handle)
    }
}

/// Overlay one Salt and Sanctuary loot catalog on another by item name.
/// A def keeps its category, resizes its value and upgrade-path arrays to that category, and
/// replaces the item in place when the category did not change.
pub fn merge_loot(base: &mut LootCatalog, overlay: &LootCatalog) {
    while base.categories.len() < LOOT_CATEGORIES {
        base.categories.push(Default::default());
    }
    for category in &overlay.categories {
        for def in &category.items {
            let mut def = def.clone();
            let target = def.category.max(0) as usize;
            if target >= base.categories.len() {
                continue;
            }
            def.category = target as i32;
            def.values.resize(value_count(def.category), 0.0);
            def.upgrade_path
                .resize_with(upgrade_path_count(def.category), Default::default);

            let existing = base
                .categories
                .iter()
                .enumerate()
                .find_map(|(index, category)| {
                    category
                        .items
                        .iter()
                        .position(|item| item.name == def.name)
                        .map(|position| (index, position))
                });
            match existing {
                Some((index, position)) if index == target => {
                    base.categories[index].items[position] = def;
                }
                Some((index, position)) => {
                    base.categories[index].items.remove(position);
                    base.categories[target].items.push(def);
                }
                None => base.categories[target].items.push(def),
            }
        }
    }
}

/// Overlay one Salt and Sanctuary monster catalog on another by def name.
pub fn merge_monsters(base: &mut MonsterCatalog, overlay: &MonsterCatalog) {
    for def in &overlay.monsters {
        if let Some(existing) = base.monsters.iter_mut().find(|item| item.name == def.name) {
            *existing = def.clone();
        } else {
            base.monsters.push(def.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::sas1::catalog::{LootCategory, LootDef, MonsterDef};

    fn catalog_with(items: Vec<(usize, &str)>) -> LootCatalog {
        let mut categories = vec![LootCategory::default(); LOOT_CATEGORIES];
        for (category, name) in items {
            categories[category].items.push(LootDef {
                name: name.to_string(),
                category: category as i32,
                ..Default::default()
            });
        }
        LootCatalog { categories }
    }

    #[test]
    fn merge_replaces_in_place_and_moves_between_categories() {
        let mut base = catalog_with(vec![(0, "stay"), (7, "move")]);
        let overlay = catalog_with(vec![(0, "stay"), (1, "move"), (1, "new")]);

        merge_loot(&mut base, &overlay);

        assert_eq!(base.categories[0].items.len(), 1);
        assert_eq!(base.categories[0].items[0].name, "stay");
        assert_eq!(base.categories[1].items.len(), 2);
        assert_eq!(base.categories[1].items[0].name, "move");
        assert_eq!(base.categories[1].items[1].name, "new");
        assert!(base.categories[7].items.is_empty());
        // A shield has 13 values and 2 upgrade paths.
        assert_eq!(base.categories[1].items[0].values.len(), value_count(1));
        assert_eq!(
            base.categories[1].items[0].upgrade_path.len(),
            upgrade_path_count(1)
        );
    }

    #[test]
    fn merge_monsters_replaces_by_name_and_appends_new_ones() {
        let mut base = MonsterCatalog {
            monsters: vec![MonsterDef {
                name: "a".into(),
                hp: 1.0,
                ..Default::default()
            }],
        };
        let overlay = MonsterCatalog {
            monsters: vec![
                MonsterDef {
                    name: "a".into(),
                    hp: 2.0,
                    ..Default::default()
                },
                MonsterDef {
                    name: "b".into(),
                    hp: 3.0,
                    ..Default::default()
                },
            ],
        };
        merge_monsters(&mut base, &overlay);
        assert_eq!(base.monsters.len(), 2);
        assert_eq!(base.monsters[0].hp, 2.0);
        assert_eq!(base.monsters[1].name, "b");
    }

    #[test]
    fn data_variant_prefers_enhanced_and_honours_classic() {
        let dir = std::env::temp_dir().join(format!("sas1-variant-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let enhanced = dir.join("loot/data/enhanced/loot.zlx");
        let classic = dir.join("loot/data/classic/loot.zlx");
        fs::create_dir_all(enhanced.parent().unwrap()).unwrap();
        fs::create_dir_all(classic.parent().unwrap()).unwrap();
        fs::write(&enhanced, b"enhanced").unwrap();
        fs::write(&classic, b"classic").unwrap();

        assert_eq!(data_variant(&dir, "loot", "loot.zlx", false), "enhanced");
        assert_eq!(data_variant(&dir, "loot", "loot.zlx", true), "classic");

        fs::remove_file(&enhanced).unwrap();
        assert_eq!(data_variant(&dir, "loot", "loot.zlx", false), "classic");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_catalogs_writes_loader_overrides_without_touching_game_files() {
        let dir = std::env::temp_dir().join(format!("sas1-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let loot_dir = dir.join("loot/data/enhanced");
        let monster_dir = dir.join("monsters/data/enhanced");
        fs::create_dir_all(&loot_dir).unwrap();
        fs::create_dir_all(&monster_dir).unwrap();

        let game_loot_path = loot_dir.join("loot.zlx");
        let game_monster_path = monster_dir.join("monsters.zox");
        let original_loot = LootCatalog {
            categories: vec![Default::default(); LOOT_CATEGORIES],
        };
        let original_monsters = MonsterCatalog::default();
        let original_loot_bytes = original_loot.to_bytes().unwrap();
        let original_monster_bytes = original_monsters.to_bytes().unwrap();
        fs::write(&game_loot_path, &original_loot_bytes).unwrap();
        fs::write(&game_monster_path, &original_monster_bytes).unwrap();

        let mut state = Sas1State {
            root: Some(dir.clone()),
            loot_variant: "enhanced",
            monster_variant: "enhanced",
            ..Default::default()
        };
        let mut loot = original_loot.clone();
        loot.categories[0].items.push(LootDef {
            name: "added".into(),
            category: 0,
            ..Default::default()
        });
        let mut monsters = original_monsters.clone();
        monsters.monsters.push(MonsterDef {
            name: "added".into(),
            ..Default::default()
        });

        state.write_catalogs(&loot, &monsters).unwrap();
        assert_eq!(
            state.status,
            format!(
                "Saved loader overrides at {}. SaS1Resalter is not installed, so the game will not read them.",
                loader_root(&dir).display()
            )
        );

        let override_loot = loader_root(&dir).join("loot/data/enhanced/loot.zlx");
        let override_monsters = loader_root(&dir).join("monsters/data/enhanced/monsters.zox");
        assert!(override_loot.exists());
        assert!(override_monsters.exists());
        let written_loot = LootCatalog::load(&override_loot).unwrap();
        assert_eq!(written_loot.categories[0].items[0].name, "added");
        let written_monsters = MonsterCatalog::load(&override_monsters).unwrap();
        assert_eq!(written_monsters.monsters[0].name, "added");

        // The game files must be untouched.
        assert_eq!(fs::read(&game_loot_path).unwrap(), original_loot_bytes);
        assert_eq!(
            fs::read(&game_monster_path).unwrap(),
            original_monster_bytes
        );
        assert!(!game_loot_path.with_extension("bak").exists());
        assert!(!game_monster_path.with_extension("bak").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    fn category7_material(loot: &mut LootCatalog, name: &str, loot_type: i32, flags: i32) {
        loot.categories[7].items.push(LootDef {
            name: name.into(),
            title: vec![name.into(); LOOT_LANGUAGES],
            category: 7,
            loot_type,
            flags,
            ..Default::default()
        });
    }

    #[test]
    fn writing_a_char_def_to_the_working_folder_round_trips() {
        let dir = std::env::temp_dir().join(format!("sas1-chardef-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("character/data/enhanced/hero.zsx");
        let char_def = Sas1CharDef {
            name: "hero".into(),
            path: "hero".into(),
            tex_name: "hero".into(),
            ..Default::default()
        };

        write_char_def_file(&char_def, &path).unwrap();
        let loaded = Sas1CharDef::load(&path).unwrap();
        assert_eq!(loaded.name, "hero");
        assert_eq!(loaded.tex_name, "hero");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn texture_working_paths_match_the_loader_layout() {
        assert!(texture_sheet_working_path().ends_with("texturesheet/data/master.zcm"));
        assert!(texture_override_path("hero").ends_with("textures/hero.png"));
    }

    #[test]
    fn char_def_working_path_uses_the_lowercase_loader_folder() {
        let path = char_def_working_path("hero", false);
        assert!(path.ends_with("character/data/enhanced/hero.zsx"));
        let classic = char_def_working_path("hero", true);
        assert!(classic.ends_with("character/data/classic/hero.zsx"));
    }

    #[test]
    fn custom_upgrade_materials_get_family_type_and_unique_flags() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);

        let flags =
            add_custom_upgrade_material(&mut loot, 2, "custom_upgrade_1", "Custom", 12, None)
                .unwrap();
        assert_eq!(flags, CUSTOM_MATERIAL_FLAG_BASE);
        let def = loot.categories[7].items.last().unwrap();
        assert_eq!(def.name, "custom_upgrade_1");
        assert_eq!(def.loot_type, 2);
        assert_eq!(def.flags, flags);
        assert_eq!(def.title.first().map(String::as_str), Some("Custom"));
        assert_eq!(def.category, 7);

        let second =
            add_custom_upgrade_material(&mut loot, 2, "custom_upgrade_2", "Custom 2", 13, None)
                .unwrap();
        assert!(second > flags);
        assert!(
            add_custom_upgrade_material(&mut loot, 2, "custom_upgrade_1", "Dup", 0, None).is_err()
        );
        assert!(add_custom_upgrade_material(&mut loot, 2, "bad name", "Bad", 0, None).is_err());
    }

    #[test]
    fn default_upgrade_rule_uses_game_level_tables() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "white_flame", 2, 1);
        category7_material(&mut loot, "white_blaze", 2, 2);
        category7_material(&mut loot, "white_nova", 2, 3);

        let rule = default_upgrade_rule(&loot, "sword_a").unwrap();
        assert_eq!(rule.levels.len(), 7);
        assert_eq!(rule.levels[0].material, "white_spark");
        assert_eq!(rule.levels[0].count, 1);
        assert_eq!(rule.levels[0].salt, 250);
        assert_eq!(rule.levels[1].material, "white_spark");
        assert_eq!(rule.levels[1].count, 2);
        assert_eq!(rule.levels[1].salt, 500);
        assert_eq!(rule.levels[2].material, "white_flame");
        assert_eq!(rule.levels[4].material, "white_blaze");
        assert_eq!(rule.levels[6].material, "white_nova");
        assert_eq!(rule.levels[6].salt, 10000);
    }

    #[test]
    fn upgrade_rules_text_writes_per_level_materials_counts_and_salt() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "white_flame", 2, 1);
        let levels = (0..7)
            .map(|level| UpgradeLevelRule {
                material: if level % 2 == 0 {
                    "white_spark"
                } else {
                    "white_flame"
                }
                .into(),
                count: level + 1,
                salt: 100 * (level + 1),
            })
            .collect();
        let mut rules = BTreeMap::new();
        rules.insert("sword_a".into(), UpgradeRule { levels });

        let (text, warnings) = upgrade_rules_text(&loot, &rules);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(text.contains("I sword_a 2\n"));
        assert!(text.contains("L 0 0 1 100\n"));
        assert!(text.contains("L 1 1 2 200\n"));
        assert!(text.contains("L 6 0 7 700\n"));
    }

    #[test]
    fn upgrade_rules_text_skips_rules_with_mixed_material_types() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "red_spark", 0, 0);
        let default_level = UpgradeLevelRule {
            material: "white_spark".into(),
            count: 1,
            salt: 250,
        };
        let mut levels = vec![default_level; 7];
        levels[3].material = "red_spark".into();
        let mut rules = BTreeMap::new();
        rules.insert("sword_a".into(), UpgradeRule { levels });

        let (text, warnings) = upgrade_rules_text(&loot, &rules);
        assert!(!text.contains("I sword_a"));
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("uses type 0, expected 2")),
            "{warnings:?}"
        );
    }

    #[test]
    fn upgrade_rules_text_skips_missing_materials() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        let default_level = UpgradeLevelRule {
            material: "white_spark".into(),
            count: 1,
            salt: 250,
        };
        let mut levels = vec![default_level; 7];
        levels[5].material = "deleted_material".into();
        let mut rules = BTreeMap::new();
        rules.insert("sword_a".into(), UpgradeRule { levels });

        let (text, warnings) = upgrade_rules_text(&loot, &rules);
        assert!(!text.contains("I sword_a"));
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("deleted_material")),
            "{warnings:?}"
        );
    }

    #[test]
    fn upgrade_rules_text_rejects_materials_from_another_family() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "red_spark", 0, 0);
        let mut rules = BTreeMap::new();
        rules.insert(
            "sword_a".into(),
            UpgradeRule {
                levels: vec![
                    UpgradeLevelRule {
                        material: "red_spark".into(),
                        count: 1,
                        salt: 250,
                    };
                    7
                ],
            },
        );

        let (text, warnings) = upgrade_rules_text(&loot, &rules);
        assert!(!text.contains("I sword_a"));
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("materials use type 0")
                    && warning.contains("upgrade family uses type 2")),
            "{warnings:?}"
        );
    }

    #[test]
    fn upgrade_rules_text_rejects_shadowed_materials() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "white_spark_duplicate", 2, 0);
        let mut rules = BTreeMap::new();
        rules.insert(
            "sword_a".into(),
            UpgradeRule {
                levels: vec![
                    UpgradeLevelRule {
                        material: "white_spark_duplicate".into(),
                        count: 1,
                        salt: 250,
                    };
                    7
                ],
            },
        );

        let (text, warnings) = upgrade_rules_text(&loot, &rules);
        assert!(!text.contains("I sword_a"));
        assert!(
            warnings.iter().any(|warning| warning.contains("shadowed")),
            "{warnings:?}"
        );
    }

    #[test]
    fn upgrade_rule_for_prefers_custom_rules() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "white_flame", 2, 1);
        category7_material(&mut loot, "white_blaze", 2, 2);
        category7_material(&mut loot, "white_nova", 2, 3);
        let mut rules = BTreeMap::new();
        rules.insert(
            "sword_a".into(),
            UpgradeRule {
                levels: vec![
                    UpgradeLevelRule {
                        material: "white_nova".into(),
                        count: 9,
                        salt: 9,
                    };
                    7
                ],
            },
        );

        let rule = upgrade_rule_for(&loot, &rules, "sword_a").unwrap();
        assert_eq!(rule.levels[0].material, "white_nova");
        assert_eq!(rule.levels[0].count, 9);
        assert_eq!(rule.levels[0].salt, 9);
    }

    #[test]
    fn upgrade_rules_text_writes_arbitrary_level_counts() {
        let mut loot = catalog_with(vec![(0, "sword_a")]);
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "white_flame", 2, 1);
        let levels = (0..9)
            .map(|level| UpgradeLevelRule {
                material: if level % 2 == 0 {
                    "white_spark"
                } else {
                    "white_flame"
                }
                .into(),
                count: level + 1,
                salt: 100 * (level + 1),
            })
            .collect();
        let mut rules = BTreeMap::new();
        rules.insert("sword_a".into(), UpgradeRule { levels });
        let (text, warnings) = upgrade_rules_text(&loot, &rules);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(text.contains("L 8 0 9 900\n"), "{text}");
    }

    #[test]
    fn loot_upgrade_groups_expand_to_family_items_with_explicit_rules_winning() {
        let mut loot = catalog_with(vec![(0, "sword_a"), (0, "sword_b"), (1, "shield_a")]);
        loot.categories[0].items[0].upgrade = 0;
        loot.categories[0].items[1].upgrade = 0;
        loot.categories[1].items[0].upgrade = 4;
        category7_material(&mut loot, "white_spark", 2, 0);
        category7_material(&mut loot, "white_nova", 2, 3);
        category7_material(&mut loot, "blue_spark", 1, 0);
        let mut upgrades = sas_parser::sidecars::LootUpgradesFile::default();
        upgrades.groups.insert(
            "soldier".into(),
            sas_parser::sidecars::LootUpgradeGroup {
                materials: vec![
                    sas_parser::sidecars::LootUpgradeMaterial {
                        name: "white_spark".into(),
                        req_count: 1,
                        salt_cost: 250,
                    },
                    sas_parser::sidecars::LootUpgradeMaterial {
                        name: "white_nova".into(),
                        req_count: 3,
                        salt_cost: 9000,
                    },
                ],
                items: Vec::new(),
            },
        );
        let mut rules = BTreeMap::new();
        let mut explicit = UpgradeRule {
            levels: vec![UpgradeLevelRule {
                material: "white_nova".into(),
                count: 1,
                salt: 1,
            }],
        };
        explicit.levels.push(UpgradeLevelRule {
            material: "white_nova".into(),
            count: 2,
            salt: 2,
        });
        rules.insert("sword_a".into(), explicit);
        let warnings = expand_loot_upgrade_groups(&loot, &upgrades, &mut rules);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(rules["sword_a"].levels.len(), 2);
        assert_eq!(rules["sword_a"].levels[0].count, 1);
        let generated = &rules["sword_b"];
        assert_eq!(generated.levels.len(), 2);
        assert_eq!(generated.levels[1].material, "white_nova");
        assert_eq!(generated.levels[1].count, 3);
        assert_eq!(generated.levels[1].salt, 9000);
        assert!(!rules.contains_key("shield_a"));
    }

    #[test]
    fn loader_installed_finds_the_plugin_anywhere_under_plugins() {
        let dir = std::env::temp_dir().join(format!("sas1-loader-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let nested = dir.join("BepInEx/plugins/SaS1Resalter");
        fs::create_dir_all(&nested).unwrap();

        assert!(!loader_installed(&dir));

        // BepInEx scans plugin subfolders, and Windows file names are case-insensitive.
        fs::write(nested.join("AMIONE.SaS1RESALTER.DLL"), b"dll").unwrap();
        assert!(loader_installed(&dir));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn add_sheet_cell_reuses_empty_slots_then_appends() {
        let mut state = Sas1State::default();
        let mut catalog = sas_parser::sas1::TextureSheetCatalog::default();
        catalog.sheets.push(sas_parser::sas1::texture_sheet::TextureSheet {
            name: "test_sheet".to_string(),
            kind: 1,
            cells: vec![None, Some(sas_parser::sas1::texture_sheet::SpriteCell::default()), None],
        });
        catalog.by_name.insert("test_sheet".to_string(), 0);
        state.sheets = Some(catalog);
        assert_eq!(state.add_sheet_cell(0), Some(0));
        assert!(state.sheets_dirty);
        assert_eq!(state.add_sheet_cell(0), Some(2));
        assert_eq!(state.add_sheet_cell(0), Some(3));
        let sheet = state.sheets.as_ref().unwrap().sheets.first().unwrap();
        assert_eq!(sheet.cells.len(), 4);
        assert!(sheet.cells.iter().all(|cell| cell.is_some()));
        assert!(state.add_sheet_cell(9).is_none());
        // Maps may still hold the index of an empty slot.
        let sheet = &mut state.sheets.as_mut().unwrap().sheets[0];
        (sheet.kind, sheet.cells[0]) = (crate::map_sprites::MAP_SHEET, None);
        assert_eq!(state.add_sheet_cell(0), Some(4));
    }
}

impl Sas1State {
    fn anim_slot(&self, index: usize) -> Option<&sas_parser::char_def::Animation> {
        self.char_def.as_ref()?.animations.get(index)?.as_ref()
    }

    pub(crate) fn anim_unique_name(&self, base: &str) -> String {
        let Some(char_def) = self.char_def.as_ref() else {
            return base.to_string();
        };
        let used = |name: &str| {
            char_def
                .animations
                .iter()
                .filter_map(|animation| animation.as_ref())
                .any(|animation| animation.name == name)
        };
        if !used(base) {
            return base.to_string();
        }
        let mut index = 1;
        loop {
            let candidate = format!("{base}_{index}");
            if !used(&candidate) {
                return candidate;
            }
            index += 1;
        }
    }

    pub(crate) fn anim_add_blank(&mut self) -> Option<usize> {
        let name = self.anim_unique_name("new_anim");
        let animation = sas_parser::char_def::Animation {
            name,
            key_frames: Vec::new(),
        };
        let char_def = self.char_def.as_mut()?;
        if let Some((index, slot)) = char_def
            .animations
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.is_none())
        {
            *slot = Some(animation);
            Some(index)
        } else {
            char_def.animations.push(Some(animation));
            Some(char_def.animations.len() - 1)
        }
    }

    pub(crate) fn anim_clone(&mut self, index: usize) -> Option<usize> {
        let mut clone = self.anim_slot(index)?.clone();
        clone.name = self.anim_unique_name(&format!("{}_copy", clone.name));
        let char_def = self.char_def.as_mut()?;
        if let Some((slot_index, slot)) = char_def
            .animations
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.is_none())
        {
            *slot = Some(clone);
            Some(slot_index)
        } else {
            char_def.animations.push(Some(clone));
            Some(char_def.animations.len() - 1)
        }
    }

    pub(crate) fn anim_add_loop_preset(&mut self) -> Option<usize> {
        let name = self.anim_unique_name("new_loop");
        let frame_count = self.char_def.as_ref()?.frames.len();
        let key_frames = (0..frame_count.min(4))
            .map(|index| sas_parser::char_def::KeyFrame {
                frame_ref: index as i32,
                duration: 6,
                lerp: true,
                scripts: Vec::new(),
            })
            .collect();
        let animation = sas_parser::char_def::Animation { name, key_frames };
        let char_def = self.char_def.as_mut()?;
        if let Some((index, slot)) = char_def
            .animations
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| slot.is_none())
        {
            *slot = Some(animation);
            Some(index)
        } else {
            char_def.animations.push(Some(animation));
            Some(char_def.animations.len() - 1)
        }
    }

    pub(crate) fn anim_delete(&mut self, index: usize) {
        let is_vanilla = self.anim_is_vanilla(index);
        let Some(char_def) = self.char_def.as_mut() else {
            return;
        };
        if index >= char_def.animations.len() {
            return;
        }
        if is_vanilla {
            // Keep the slot so the remaining vanilla indices do not move.
            char_def.animations[index] = None;
        } else {
            // Custom animations can be removed outright.
            char_def.animations.remove(index);
        }
        while char_def
            .animations
            .last()
            .is_some_and(|animation| animation.is_none())
        {
            char_def.animations.pop();
        }
        self.anim_dirty = true;
        self.animation_selected = None;
        self.keyframe_selected = None;
        self.anim_selected_frame = None;
        self.anim_selected_part = None;
        self.anim_invalidate_preview();
    }

    pub(crate) fn anim_is_vanilla(&self, index: usize) -> bool {
        let Some(name) = self
            .anim_slot(index)
            .map(|animation| animation.name.as_str())
        else {
            return false;
        };
        self.vanilla_char_def.as_ref().is_some_and(|char_def| {
            char_def
                .animations
                .iter()
                .filter_map(|animation| animation.as_ref())
                .any(|animation| animation.name == name)
        })
    }

    pub(crate) fn anim_reset_to_vanilla(&mut self, index: usize) -> Result<(), String> {
        let name = self
            .anim_slot(index)
            .map(|animation| animation.name.clone())
            .ok_or("No animation selected")?;
        let vanilla = self
            .vanilla_char_def
            .as_ref()
            .and_then(|char_def| {
                char_def
                    .animations
                    .iter()
                    .filter_map(|animation| animation.as_ref())
                    .find(|animation| animation.name == name)
                    .cloned()
            })
            .ok_or("This animation has no vanilla version to reset to")?;
        if let Some(slot) = self
            .char_def
            .as_mut()
            .and_then(|char_def| char_def.animations.get_mut(index))
        {
            *slot = Some(vanilla);
        }
        self.anim_dirty = true;
        self.keyframe_selected = None;
        self.anim_selected_part = None;
        self.anim_invalidate_preview();
        Ok(())
    }

    pub(crate) fn anim_vanilla_part_clone(
        &self,
        frame_index: usize,
        part_index: usize,
    ) -> Option<sas_parser::char_def::Part> {
        self.vanilla_char_def
            .as_ref()?
            .frames
            .get(frame_index)?
            .as_ref()?
            .parts
            .get(part_index)
            .cloned()
    }

    pub(crate) fn anim_current_frame_index(&self) -> Option<usize> {
        let char_def = self.char_def.as_ref()?;
        if let Some(frame) = self.anim_selected_frame
            && frame < char_def.frames.len()
        {
            return Some(frame);
        }
        let animation = self.anim_slot(self.animation_selected?)?;
        let key = animation.key_frames.get(self.keyframe_selected?)?;
        let index = key.frame_ref;
        if index >= 0 && (index as usize) < char_def.frames.len() {
            Some(index as usize)
        } else {
            None
        }
    }

    pub(crate) fn anim_invalidate_preview(&mut self) {
        self.anim_preview_frame = None;
        self.anim_preview = None;
        self.animation_textures.clear();
    }

    pub(crate) fn anim_reset_history(&mut self) {
        if let Some(char_def) = self.char_def.as_ref() {
            self.anim_history
                .reset(char_def.clone(), sas1_char_def_hash(char_def));
        }
        self.anim_pending_undo = false;
        self.anim_pending_redo = false;
    }

    pub(crate) fn anim_observe_history(
        &mut self,
        signature: HistorySignature,
        time: f64,
    ) {
        if let Some(char_def) = self.char_def.as_ref() {
            let hash = sas1_char_def_hash(char_def);
            self.anim_history
                .observe(char_def, hash, signature, time);
        }
    }

    pub(crate) fn anim_undo_history(&mut self) -> bool {
        let Some(char_def) = self.char_def.as_ref() else {
            return false;
        };
        let hash = sas1_char_def_hash(char_def);
        let Some(previous) = self.anim_history.undo(char_def, hash) else {
            return false;
        };
        self.anim_apply_history_snapshot(previous, "Undid animation edit");
        true
    }

    pub(crate) fn anim_redo_history(&mut self) -> bool {
        let Some(char_def) = self.char_def.as_ref() else {
            return false;
        };
        let hash = sas1_char_def_hash(char_def);
        let Some(next) = self.anim_history.redo(char_def, hash) else {
            return false;
        };
        self.anim_apply_history_snapshot(next, "Redid animation edit");
        true
    }

    fn anim_apply_history_snapshot(&mut self, char_def: Sas1CharDef, message: &str) {
        self.char_def = Some(char_def);
        self.anim_dirty = true;
        self.anim_playing = false;
        self.anim_invalidate_preview();
        self.anim_clamp_selection();
        self.status = message.to_string();
    }

    fn anim_clamp_selection(&mut self) {
        let Some(char_def) = self.char_def.as_ref() else {
            self.animation_selected = None;
            self.keyframe_selected = None;
            self.anim_selected_frame = None;
            self.anim_selected_part = None;
            return;
        };
        if self
            .animation_selected
            .is_none_or(|index| index >= char_def.animations.len())
        {
            self.animation_selected = char_def
                .animations
                .iter()
                .position(|animation| animation.is_some());
            self.keyframe_selected = None;
        }
        if self.selected_animation().is_some_and(|animation| {
            self.keyframe_selected
                .is_none_or(|index| index >= animation.key_frames.len())
        }) {
            self.keyframe_selected = None;
        }
        if self
            .anim_selected_frame
            .is_none_or(|index| index >= char_def.frames.len())
        {
            self.anim_selected_frame = None;
        }
        if self.anim_selected_part.is_some_and(|index| {
            self.anim_current_frame_index()
                .and_then(|frame| char_def.frames.get(frame))
                .and_then(|frame| frame.as_ref())
                .is_none_or(|frame| index >= frame.parts.len())
        }) {
            self.anim_selected_part = None;
        }
    }

    fn selected_animation(&self) -> Option<&sas_parser::char_def::Animation> {
        self.anim_slot(self.animation_selected?)
    }

    pub(crate) fn anim_ensure_preview(
        &mut self,
        ctx: &egui::Context,
        frame_index: usize,
    ) -> Option<PartPreview> {
        if self.anim_preview_frame == Some(frame_index) && self.anim_preview.is_some() {
            return self.anim_preview.clone();
        }
        self.anim_preview_frame = Some(frame_index);
        let char_def = self.char_def.as_ref()?;
        let renderer = self.renderer.as_mut()?;
        self.anim_preview =
            render_part_preview(ctx, renderer, char_def, None, frame_index, "sas1_anim_preview");
        self.anim_preview.clone()
    }

    /// The monster's idle sprite in world units with its ground origin, for the hitbox drawing.
    pub(crate) fn monster_hitbox_preview(
        &mut self,
        ctx: &egui::Context,
        def: &str,
        texture: &str,
    ) -> Option<HitboxPreview> {
        if let Some(((cached_def, cached_texture), preview)) = &self.hitbox_preview
            && cached_def == def
            && cached_texture == texture
        {
            return preview.clone();
        }
        let root = self.root.clone()?;
        let renderer = self.renderer.as_mut()?;
        let preview = sprite::load_char_def(&root, def, !self.classic)
            .ok()
            .and_then(|char_def| {
                let frame = preview_frame(&char_def)?;
                let texture = Some(texture).filter(|texture| !texture.is_empty());
                render_part_preview(ctx, renderer, &char_def, texture, frame, "sas1_hitbox_preview")
            })
            .map(|preview| HitboxPreview {
                size: (preview.handle.size()[0] as u32, preview.handle.size()[1] as u32),
                origin: preview.origin.into(),
                handle: preview.handle,
            });
        self.hitbox_preview = Some(((def.to_string(), texture.to_string()), preview.clone()));
        preview
    }

    pub(crate) fn anim_advance_playback(&mut self, dt: f32) {
        if !self.anim_playing {
            return;
        }
        let durations: Vec<i64> = self
            .anim_slot(self.animation_selected.unwrap_or(0))
            .map(|animation| {
                animation
                    .key_frames
                    .iter()
                    .map(|key| key.duration.max(1) as i64)
                    .collect()
            })
            .unwrap_or_default();
        let total: i64 = durations.iter().sum();
        if total <= 0 {
            return;
        }
        self.anim_play_ticks += dt * 60.0;
        let mut time = (self.anim_play_ticks as i64) % total;
        let mut index = 0;
        for (i, duration) in durations.iter().enumerate() {
            if time < *duration {
                index = i;
                break;
            }
            time -= *duration;
        }
        self.keyframe_selected = Some(index);
    }

}

/// The frame the monster grid shows: the idle animation, else the first animation, else the first frame.
fn preview_frame(char_def: &Sas1CharDef) -> Option<usize> {
    char_def
        .animation("idle")
        .into_iter()
        .chain(char_def.animations.iter().flatten())
        .flat_map(|animation| &animation.key_frames)
        .find_map(|key| usize::try_from(key.frame_ref).ok())
        .or_else(|| char_def.frames.iter().position(Option::is_some))
}

/// Render a frame at one pixel per world unit, with the box of every drawn part.
fn render_part_preview(
    ctx: &egui::Context,
    renderer: &mut SpriteRenderer,
    char_def: &Sas1CharDef,
    texture: Option<&str>,
    frame_index: usize,
    name: &str,
) -> Option<PartPreview> {
    let (image, bounds) = renderer.render_frame_with_parts(char_def, texture, frame_index, 1.0)?;
    let frame = char_def.frames.get(frame_index)?.as_ref()?;
    let transforms = crate::anim_tools::resolved_transforms(frame);
    let sheets = renderer.sheets();
    let sheet = texture
        .and_then(|name| sheets.get(name))
        .or_else(|| sheets.get(&char_def.tex_name))?;
    let mut origin = Vec2::ZERO;
    let mut parts = Vec::with_capacity(bounds.len());
    for bound in &bounds {
        let index = bound.part_index;
        let (Some(part), Some(&(x, y, rotation))) = (frame.parts.get(index), transforms.get(index)) else {
            continue;
        };
        let Some(Some(cell)) = sheet.cells.get(part.idx.max(0) as usize) else {
            continue;
        };
        // The renderer reports where the part's own origin landed on the canvas.
        let pivot = vec2(bound.center_x, bound.center_y);
        origin = pivot - vec2(x, y);
        // The game draws part sprites at half of the authored part scale.
        let scale = vec2(part.scaling.0, part.scaling.1).abs() * 0.5;
        let min = vec2(cell.x as f32 - cell.origin_x, cell.y as f32 - cell.origin_y);
        parts.push(PartBox {
            index,
            pivot,
            rotation,
            min: min * scale,
            max: (min + vec2(cell.width as f32, cell.height as f32)) * scale,
        });
    }
    let size = [image.width() as usize, image.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, &image.into_vec());
    Some(PartPreview {
        handle: ctx.load_texture(name, color, TextureOptions::LINEAR),
        origin,
        parts,
    })
}
