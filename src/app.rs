use crate::atlas::{ItemAtlas, MonsterTextureCache};
use crate::catalog::{
    load_dialog_catalog, load_loc_strings, load_loot_catalog, load_missions, load_monster_catalog,
    load_texture_catalog,
};
use crate::charm_boost::CharmBoostRange;
use crate::config::ResalinatedConfig;
use crate::magic_slot::MagicSlotOverrides;
use crate::preset::{PresetManager, PresetMeta, guid_folder_name};
use crate::tabs::{
    Tab, animations, artifacts, character_sheet, creed_items, globals, hazeburnt_spawns, helpers,
    hit_table, images, items, manager, monsters, preset_info, projectiles, shop, talismans,
    textures,
};
use eframe::egui;
use rfd::FileDialog;
use sas_parser::loot_catalog::LootCatalog;
use sas_parser::monster_catalog::MonsterCatalog;
use sas_parser::sas1::catalog::{
    LootCatalog as Sas1LootCatalog, MonsterCatalog as Sas1MonsterCatalog,
};
use sas_parser::xtexture::MasterTextures;
use sas_parser::{Edition, Game, detect_game_folder};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

mod game_menu;
mod mod_status;
mod settings;
pub use game_menu::{edition_for, window_title};
pub use settings::SettingsTab;

/// Serialize a loot catalog with the named (disabled) items hidden.
/// Saves store items by position, so each disabled item keeps its slot under a name that no shop, drop or recipe refers to.
fn loot_bytes_excluding(cat: &LootCatalog, disabled: &HashSet<String>) -> Result<Vec<u8>, String> {
    if disabled.is_empty() {
        return cat
            .to_bytes()
            .map_err(|e| format!("Serialization error: {}", e));
    }
    let mut c = cat.clone();
    for d in c.loot_defs.iter_mut().filter(|d| disabled.contains(&d.name)) {
        d.name = format!("disabled_{}", d.name);
    }
    c.to_bytes()
        .map_err(|e| format!("Serialization error: {}", e))
}

/// Serialize a monster catalog excluding the named (disabled) monsters, reindexing afterwards.
fn monster_bytes_excluding(
    cat: &MonsterCatalog,
    disabled: &HashSet<String>,
) -> Result<Vec<u8>, String> {
    if disabled.is_empty() {
        return cat
            .to_bytes()
            .map_err(|e| format!("Serialization error: {}", e));
    }
    let mut c = cat.clone();
    c.monsters.retain(|d| !disabled.contains(&d.name));
    c.by_name.clear();
    for (i, d) in c.monsters.iter().enumerate() {
        c.by_name.insert(d.name.clone(), i as i32);
    }
    c.to_bytes()
        .map_err(|e| format!("Serialization error: {}", e))
}

/// Build a dialog delta: only NPCs whose store scripts differ from vanilla.
/// Used to persist shop edits inside a preset (shop_edits.zdx).
fn dialog_delta(
    vanilla: &sas_parser::dialog::DialogCatalog,
    working: &sas_parser::dialog::DialogCatalog,
) -> sas_parser::dialog::DialogCatalog {
    let mut delta = sas_parser::dialog::DialogCatalog::default();
    for npc in &working.npcs {
        let vanilla_npc = vanilla.find_npc(&npc.name);
        let changed = match vanilla_npc {
            Some(v) => {
                // Compare only the store scripts (the shop-relevant part).
                let v_scripts: Vec<&str> =
                    v.nodes.iter().map(|n| n.store_script.as_str()).collect();
                let w_scripts: Vec<&str> =
                    npc.nodes.iter().map(|n| n.store_script.as_str()).collect();
                v_scripts != w_scripts
            }
            None => true,
        };
        if changed {
            delta.npcs.push(npc.clone());
        }
    }
    delta
}

/// Merge shop edits from all enabled presets onto the vanilla dialog catalog.
fn merge_dialog_edits(app: &ResalinatedApp) -> Result<sas_parser::dialog::DialogCatalog, String> {
    let vanilla = app
        .vanilla_dialog
        .as_ref()
        .ok_or("No vanilla dialog catalog loaded")?;
    let mut merged = vanilla.clone();
    for folder_name in app.preset_manager.enabled_presets() {
        if folder_name == "Vanilla (Base)" {
            continue;
        }
        if let Some(data) = app
            .preset_manager
            .get_preset_file(folder_name, "shop_edits.zdx")
        {
            if data.is_empty() {
                continue;
            }
            let delta = sas_parser::dialog::DialogCatalog::load_from_bytes(&data)
                .map_err(|e| format!("Failed to parse shop edits in '{}': {}", folder_name, e))?;
            for npc in delta.npcs {
                if let Some(existing) = merged.find_npc_mut(&npc.name) {
                    *existing = npc;
                } else {
                    merged.npcs.push(npc);
                }
            }
        }
    }
    Ok(merged)
}

/// One entry of magic_pierce.json:
/// a key string ("item:firebomb", "type:67") or a bare particle type number from configs written before item keys existed.
fn pierce_key(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        serde_json::Value::Number(n) => n.as_i64().map(|id| format!("type:{}", id)),
        _ => None,
    }
}

/// Which string picker is open for a SaS2 monster field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MonsterTextPickerKind {
    Animation,
    Sound,
}

pub struct ResalinatedApp {
    pub edition: Edition,
    pub active_game: Option<Game>,
    pub sas1: crate::sas1_resalinated::Sas1State,
    pub config: ResalinatedConfig,
    pub vanilla_data: Option<Vec<u8>>,
    pub vanilla_catalog: Option<LootCatalog>,
    pub working_catalog: Option<LootCatalog>,
    /// Vanilla dialog catalog (merchant shop scripts). Loaded from Dialog/data/dialog.zdx.
    pub vanilla_dialog: Option<sas_parser::dialog::DialogCatalog>,
    /// Working dialog catalog: vanilla plus any shop edits from the loaded preset.
    pub working_dialog: Option<sas_parser::dialog::DialogCatalog>,
    /// Merchant placements: dialog NPC name -> (map, x, y) from the .zax map files.
    pub merchant_locations: HashMap<String, (String, f32, f32)>,
    pub game_path: Option<PathBuf>,
    pub preset_manager: PresetManager,
    pub active_tab: Tab,
    tab_history: sas_ui::TabHistory<Tab>,
    tab_history_game: Option<Game>,
    /// Talisman boost ranges: flag id -> {min, max, static, static_boost}.
    /// Written to charm_boosts.json on apply; read by the loader's CharmBoostsPatch.
    pub charm_boosts: HashMap<i32, CharmBoostRange>,
    /// Artifact boost ranges: artifact field id -> {min, max, static, static_boost}.
    /// Written to artifact_boosts.json on apply; read by the loader's ArtifactBoostsPatch.
    pub artifact_boosts: HashMap<i32, crate::artifact_boost::ArtifactBoostRange>,
    /// Magic projectile particle types that pierce, split by the side that fired them.
    /// Saved per preset as magic_pierce.json (same flow as the magic damage overrides) and merged on apply; read by the loader's MagicPiercePatch.
    /// Pierce keys for the player side: "item:<loot name>" per rune/ranged weapon/throwable.
    pub pierce_player: HashSet<String>,
    /// Pierce keys for the enemy side: "type:<particle id>" per projectile particle type.
    pub pierce_enemy: HashSet<String>,
    /// Search filter of the Projectiles tab's item lists.
    pub pierce_item_search: String,
    /// Hazeburnt spawn pools: area number (1..8) -> monster def names.
    /// Written to hazeburnt_spawns.json on apply; read by the loader's HazeburntSpawnPatch.
    pub hazeburnt_spawns: HashMap<i32, HashSet<String>>,
    /// Set once the tab has seeded the pools from the vanilla monster catalog.
    pub hazeburnt_spawns_initialized: bool,
    pub hazeburnt_selected_area: i32,
    pub hazeburnt_search: String,
    /// How the Hazeburnt Spawns grid groups its monsters.
    pub hazeburnt_group_by: hazeburnt_spawns::GroupBy,
    /// Right-button gesture state and multi-selection of the Hazeburnt Spawns grid.
    pub hazeburnt_grid_sel: crate::tabs::multisel::GridSel<usize>,
    pub hazeburnt_selected_multi: HashSet<usize>,
    pub hazeburnt_selected_single: Option<usize>,
    /// Right-button gesture state and multi-selection of the Projectiles tab grids.
    pub projectile_grid_sel: crate::tabs::multisel::GridSel<usize>,
    pub projectile_selected_multi: HashSet<usize>,
    pub projectile_selected_single: Option<usize>,
    /// Search filter of the Projectiles tab's enemy list.
    pub pierce_enemy_search: String,
    // Items tab
    pub selected_item_idx: Option<usize>,
    /// Selected item title/description language slot (0 = English). Shared by the sidebar.
    pub item_language: usize,
    /// Selected monster title/description language slot.
    pub monster_language: usize,
    /// Multi-selected item indices (right-click toggles).
    pub selected_item_idxs: HashSet<usize>,
    /// Right-button gesture state for the items grid.
    pub items_grid_sel: crate::tabs::multisel::GridSel<usize>,
    /// When true, the "Remove all by type" picker window is open.
    pub items_remove_all_open: bool,
    /// Item type-subtype categories checked in the remove-all picker.
    pub items_remove_all_types: HashSet<String>,
    pub search_filter: String,
    pub magic_slot_overrides: HashMap<String, HashMap<i32, MagicSlotOverrides>>,
    /// Items the user marked as sold in shops: item name -> optional flag requirement
    /// (empty string = always for sale). Written to shop_additions.txt on apply.
    pub shop_additions: HashMap<String, String>,
    /// Items the user marked as sold in the craft/equipment menu (item name -> optional flag).
    /// Independent of shop_additions. Written to craft_additions.txt on apply.
    pub craft_additions: HashMap<String, String>,
    /// Disabled loot/monster names. Disabled entries stay in the working catalog (so they can be re-enabled) but are excluded from the exported catalog the game loads.
    pub loot_disabled: HashSet<String>,
    pub monster_disabled: HashSet<String>,
    // Preset Info tab
    pub edit_folder_name: String,
    pub edit_meta: PresetMeta,
    /// When true the folder name field is editable (manual override, not recommended).
    pub folder_override_enabled: bool,
    // Manager tab
    pub manager_selected_available: Option<usize>,
    pub manager_selected_enabled: Option<usize>,
    pub error_message: Option<String>,
    /// What was installed or updated, shown until dismissed.
    pub mod_notes: Vec<String>,
    updates: sas_ui::Updates,
    /// Last look at the loader mod of the open game.
    mod_check: Option<(std::time::Instant, crate::mods::ModState)>,
    pub confirm_overwrite_folder: Option<String>,
    /// Pending Classic/Enhanced switch waiting for confirmation: Some(true) to Classic, Some(false) to Enhanced.
    pub pending_sas1_classic: Option<bool>,
    /// Tab clicked while the preset tab guard is active.
    pub pending_preset_tab: Option<Tab>,
    /// Suppress the preset tab warning for the rest of this app session.
    pub preset_tab_warning_ignored: bool,
    /// Focus the Preset Info Name field on the next frame.
    pub focus_preset_name: bool,
    /// Shared simple choice picker used by tabs that edit enum-like IDs.
    pub choice_picker: crate::tabs::picker::ChoicePicker,
    /// Monster and whether its Alt Icon field is targeted by the shared icon picker.
    pub monster_icon_picker: Option<(usize, bool)>,
    /// When set, the Preset Info tab shows a green "Saved" feedback for 2 seconds.
    pub save_feedback_time: Option<std::time::Instant>,
    pub show_only_changed_items: bool,
    pub apply_feedback_time: Option<std::time::Instant>,
    // Monsters tab
    pub vanilla_monster_catalog: Option<MonsterCatalog>,
    pub working_monster_catalog: Option<MonsterCatalog>,
    pub selected_monster_idx: Option<usize>,
    /// Multi-selected monster indices (right-click toggles).
    pub selected_monster_idxs: HashSet<usize>,
    /// Right-button gesture state for the monsters grid.
    pub monsters_grid_sel: crate::tabs::multisel::GridSel<usize>,
    /// When true, the "Remove all by type" picker window is open.
    pub monsters_remove_all_open: bool,
    /// Monster type-subtype categories checked in the remove-all picker.
    pub monsters_remove_all_types: HashSet<String>,
    pub monster_search_filter: String,
    pub show_only_changed_monsters: bool,
    /// Per-monster, per-field multipliers (monster name -> field id -> multiplier).
    /// Applied by the loader when the game reads the field; 1.0 = unchanged.
    pub monster_field_mults: HashMap<String, HashMap<i32, f32>>,
    pub item_atlas: Option<ItemAtlas>,
    /// Compiled loc strings from Dialog/data/strings.ztx (English), used for area names.
    pub loc_strings: Vec<String>,
    /// Icons for the Projectiles tab, built from the game's particle and loot sheets.
    pub projectile_icons: Option<crate::projectile_icons::ProjectileIcons>,
    pub monster_texture_cache: MonsterTextureCache,
    pub hitbox_editor: crate::tabs::hitbox::HitboxEditor,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    /// Game waiting for the switch confirmation.
    pub pending_game_switch: Option<Game>,
    /// State of the Remember checkbox while the startup game picker is open.
    pub startup_picker: Option<bool>,
    /// `--import` path that waits for the startup game picker.
    pub pending_import: Option<PathBuf>,
    pub node_theme_editor: crate::theme::ThemeEditorState,

    // UI theme (Settings -> UI Theme)
    pub theme: crate::theme::Theme,
    /// True once the user customized the theme; then it is applied and stored in the config.
    pub theme_customized: bool,
    pub theme_window_open: bool,
    pub theme_editor: crate::theme::ThemeEditorState,

    /// How tiles look (Settings -> Style).
    style_window: sas_ui::StyleWindow,
    pub catalog_error: Option<String>,
    pub monster_catalog_error: Option<String>,
    pub config_save_timer: f32,
    pub magic_item_picker_open: bool,
    pub magic_item_search: String,
    pub magic_item_picker_target_slot_id: Option<i32>,
    /// Focus the search field on the first frame a picker window opens.
    pub magic_item_picker_focus: bool,
    /// Copied magic state for the Paste magic button.
    pub magic_clipboard: crate::magic_slot::MagicClipboard,
    /// When true, the "Copy magic" picker copies magic instead of full logic.
    pub magic_copy_picker_open: bool,
    /// Copied flags for the Paste flags button.
    pub flags_clipboard: Option<crate::magic_slot::FlagsClipboard>,
    /// When true, the "Copy flags" picker copies flags instead of full logic.
    pub flags_copy_picker_open: bool,
    /// Copied monster drops (fields 45-59 for monsters, 0-14 for harvest) for the Paste drops button.
    pub drops_clipboard: Option<crate::magic_slot::DropsClipboard>,
    /// When true, the "Copy drops (pick)" picker copies drops instead of full logic.
    pub drops_copy_picker_open: bool,
    /// Item picker for a drop type field: (target field id) when open.
    pub drop_item_picker_target: Option<i32>,
    /// Search text for the drop item picker.
    pub drop_item_picker_search: String,
    /// Focus the drop item picker search on open.
    pub drop_item_picker_focus: bool,
    /// When true, the drop item picker only shows materials (type 4).
    pub drop_item_picker_materials_only: bool,
    /// (field id, kind) for the SaS2 monster animation/sound picker.
    pub monster_text_picker: Option<(i32, MonsterTextPickerKind)>,
    pub monster_text_search: String,
    pub monster_text_focus: bool,
    // Shop tab
    pub shop_picker_open: bool,
    pub shop_picker_search: String,
    pub shop_picker_focus: bool,
    pub shop_list_search: String,
    /// Selected merchant (index into the working dialog's NPC list).
    pub shop_selected_npc: Option<usize>,
    /// When true, the "All Shops" pseudo-tab is selected (sell-in-all-shops grid).
    pub shop_all_shops: bool,
    pub shop_merchant_search: String,
    /// Target (npc_idx, node_idx) for the "add item" picker.
    pub shop_picker_target: Option<(usize, usize)>,
    /// Search for the All Shops item grid.
    pub shop_all_search: String,
    /// When true, shop grids only show items modified from vanilla.
    pub shop_show_only_modified: bool,
    /// Selected item name in the All Shops grid (edited in the sidebar).
    pub shop_all_selected: Option<String>,
    /// Multi-selected item names in the All Shops grid (right-click toggles).
    pub shop_all_selected_multi: HashSet<String>,
    /// Right-button gesture state for the All Shops grid.
    pub shop_all_grid_sel: crate::tabs::multisel::GridSel<String>,
    /// Selected shelf entry (node_idx, entry_idx) for the edit panel.
    pub shop_selected_entry: Option<(usize, usize)>,
    /// Multi-selected shelf entries per merchant: npc index -> set of (node_idx, entry_idx).
    /// Keyed by npc so switching merchants does not carry the selection over.
    pub shop_selected_entries_multi: HashMap<usize, HashSet<(usize, usize)>>,
    /// Right-button gesture state for the merchant shelf grid.
    pub shop_shelf_grid_sel: crate::tabs::multisel::GridSel<(usize, usize)>,
    /// Last viewed merchant in the shop tab (to reset per-merchant gesture state).
    pub shop_last_npc: Option<usize>,
    /// "Copy logic from" picker (shared by the Items and Monsters tabs; only the active tab renders it).
    pub copy_picker_open: bool,
    pub copy_picker_search: String,
    pub copy_picker_focus: bool,
    /// Shared item icon picker (game icons and custom icons in one grid).
    pub icon_picker: crate::tabs::icon_picker::IconPickerState,
    /// True when the open icon picker should write to the item's Alt Icon instead of Icon.
    pub item_icon_picker_alt: bool,
    pub texture_editor: crate::texture_editor::TextureEditor,
    pub anim_editor: crate::anim_editor::AnimEditor,
    pub image_editor: crate::image_editor::ImageEditor,
    /// Working spell sidecar state for the active game (loaded from the open preset or merged on Apply).
    pub spell_defs: crate::spells::SpellDefsFile,
    pub spell_scripts: crate::spells::SpellScriptsFile,
    pub spell_assets: crate::spell_assets::SpellAssetsFile,
    pub texture_list: crate::spell_assets::TextureListFile,
    pub spells_ui: crate::tabs::spells::SpellUiState,
    pub spell_editor: crate::tabs::spell_nodes::SpellEditorState,
    /// Salt and Sanctuary projectile rules of the edited preset.
    pub projectile_rules: crate::tabs::projectile_rules::State,
    pub charclasses: crate::charclass::CharacterClassesFile,
    pub charclasses_sas2: sas_parser::charclass_sas2::Sas2CharacterClassesFile,
    pub charclasses_ui: crate::tabs::charclasses::CharclassesUi,
    pub creed_ui: crate::tabs::creed_items::CreedUi,
    /// Seed and toggles of the SaS1 randomizer for the edited preset.
    pub randomizer: crate::randomizer::RandomizerSettings,
    pub custom_maps_ui: crate::tabs::custom_maps_sas2::CustomMapsUi,
    pub map_sas2: crate::tabs::map_sas2::MapTabSas2,
    pub map_sprites: crate::tabs::map_sprites::MapSpritesTab,
    /// Texture sheets that several enabled presets change, noted by the last Apply.
    pub shared_sheets: Vec<String>,
    pub templates_ui: crate::tabs::templates::TemplatesUi,
    pub skilltree_sas2: crate::skilltree_sas2::SkillTreeSas2Editor,
    pub creed_items: sas_parser::sidecars::CreedItemsFile,
    pub letter_scaling: sas_parser::sidecars::LetterScalingFile,
    pub loot_upgrades: sas_parser::sidecars::LootUpgradesFile,
    /// SaS2 stamina and poise per weapon class.
    pub weapon_classes: sas_parser::sidecars::WeaponClassesFile,
    /// SaS2 mage replacements per mission slot.
    pub mage_spawns: sas_parser::sidecars::MageSpawnsFile,
    pub mage_spawns_ui: crate::tabs::mage_spawns::MageSpawnsUi,
    /// Vanilla SaS2 missions, only read to list the mage slots.
    pub missions_sas2: sas_parser::missions::MissionCatalog,
    pub helpers_ui: crate::tabs::helpers::HelpersUi,
    pub globals: sas_parser::sidecars::GlobalsFile,
    pub hit_table: sas_parser::sidecars::HitTableFile,
    pub hit_table_ui: crate::tabs::hit_table::HitTableUi,
    pub character_sheet: sas_parser::sidecars::CharacterSheetFile,
    pub character_sheet_ui: crate::tabs::character_sheet::CharacterSheetUi,
    pub item_ext: sas_parser::sidecars::ItemExtFile,
    pub desalinated_import_report: Option<String>,
}

impl ResalinatedApp {
    /// Construct the app with a pre-loaded config (used by main.rs so window position/state can be applied before the window opens).
    pub fn with_config(config: ResalinatedConfig, edition: Edition) -> Self {
        let default_game = edition.default_game();
        let game_path = config.game_path(default_game).cloned();
        let theme_customized = config.theme.is_some();
        let theme = config.theme.clone().unwrap_or_default();
        // The preset store must match the edition even before a game folder is chosen, so a
        // preset saved from the Preset Info tab can never land in the other game's store.
        let mut preset_manager = PresetManager::new();
        preset_manager.set_game_paths(default_game);
        let updates = sas_ui::Updates::new(crate::update::APP, config.last_version.as_deref());
        let mut app = Self {
            edition,
            active_game: Some(default_game),
            sas1: crate::sas1_resalinated::Sas1State::default(),
            config,
            vanilla_data: None,
            vanilla_catalog: None,
            working_catalog: None,
            vanilla_dialog: None,
            working_dialog: None,
            merchant_locations: HashMap::new(),
            game_path,
            preset_manager,
            active_tab: Tab::Manager,
            tab_history: Default::default(),
            tab_history_game: None,
            charm_boosts: HashMap::new(),
            artifact_boosts: HashMap::new(),
            pierce_player: HashSet::new(),
            pierce_enemy: HashSet::new(),
            pierce_item_search: String::new(),
            hazeburnt_spawns: HashMap::new(),
            hazeburnt_spawns_initialized: false,
            hazeburnt_selected_area: 1,
            hazeburnt_search: String::new(),
            hazeburnt_group_by: hazeburnt_spawns::GroupBy::Role,
            hazeburnt_grid_sel: crate::tabs::multisel::GridSel::default(),
            hazeburnt_selected_multi: HashSet::new(),
            hazeburnt_selected_single: None,
            projectile_grid_sel: crate::tabs::multisel::GridSel::default(),
            projectile_selected_multi: HashSet::new(),
            projectile_selected_single: None,
            pierce_enemy_search: String::new(),
            selected_item_idx: None,
            item_language: 0,
            monster_language: 0,
            selected_item_idxs: HashSet::new(),
            items_grid_sel: crate::tabs::multisel::GridSel::default(),
            items_remove_all_open: false,
            items_remove_all_types: HashSet::new(),
            search_filter: String::new(),
            magic_slot_overrides: HashMap::new(),
            shop_additions: HashMap::new(),
            craft_additions: HashMap::new(),
            loot_disabled: HashSet::new(),
            monster_disabled: HashSet::new(),
            edit_folder_name: String::new(),
            edit_meta: PresetMeta {
                name: String::new(),
                version: "1.0.0".to_string(),
                author: String::new(),
                description: String::new(),
                editor_version: None,
                folder_override: false,
            },
            folder_override_enabled: false,
            manager_selected_available: None,
            manager_selected_enabled: None,
            error_message: None,
            mod_notes: Vec::new(),
            mod_check: None,
            updates,
            confirm_overwrite_folder: None,
            pending_sas1_classic: None,
            pending_preset_tab: None,
            preset_tab_warning_ignored: false,
            focus_preset_name: false,
            choice_picker: Default::default(),
            monster_icon_picker: None,
            save_feedback_time: None,
            show_only_changed_items: false,
            apply_feedback_time: None,
            vanilla_monster_catalog: None,
            working_monster_catalog: None,
            selected_monster_idx: None,
            selected_monster_idxs: HashSet::new(),
            monsters_grid_sel: crate::tabs::multisel::GridSel::default(),
            monsters_remove_all_open: false,
            monsters_remove_all_types: HashSet::new(),
            monster_search_filter: String::new(),
            show_only_changed_monsters: false,
            monster_field_mults: HashMap::new(),
            item_atlas: None,
            loc_strings: Vec::new(),
            projectile_icons: None,
            monster_texture_cache: MonsterTextureCache::new(),
            hitbox_editor: Default::default(),
            settings_open: false,
            settings_tab: SettingsTab::default(),
            pending_game_switch: None,
            startup_picker: None,
            pending_import: None,
            node_theme_editor: Default::default(),

            theme,
            theme_customized,
            theme_window_open: false,
            theme_editor: Default::default(),
            style_window: Default::default(),

            catalog_error: None,
            monster_catalog_error: None,
            config_save_timer: 0.0,
            magic_item_picker_open: false,
            magic_item_search: String::new(),
            magic_item_picker_target_slot_id: None,
            magic_item_picker_focus: false,
            magic_clipboard: crate::magic_slot::MagicClipboard::default(),
            magic_copy_picker_open: false,
            flags_clipboard: None,
            flags_copy_picker_open: false,
            drops_clipboard: None,
            drops_copy_picker_open: false,
            drop_item_picker_target: None,
            drop_item_picker_search: String::new(),
            drop_item_picker_focus: false,
            drop_item_picker_materials_only: false,
            monster_text_picker: None,
            monster_text_search: String::new(),
            monster_text_focus: false,
            shop_picker_open: false,
            shop_picker_search: String::new(),
            shop_picker_focus: false,
            shop_list_search: String::new(),
            shop_selected_npc: None,
            shop_all_shops: false,
            shop_merchant_search: String::new(),
            shop_all_search: String::new(),
            shop_show_only_modified: false,
            shop_all_selected: None,
            shop_all_selected_multi: HashSet::new(),
            shop_all_grid_sel: crate::tabs::multisel::GridSel::default(),
            shop_selected_entry: None,
            shop_selected_entries_multi: HashMap::new(),
            shop_shelf_grid_sel: crate::tabs::multisel::GridSel::default(),
            shop_last_npc: None,
            shop_picker_target: None,
            copy_picker_open: false,
            copy_picker_search: String::new(),
            copy_picker_focus: false,
            icon_picker: Default::default(),
            item_icon_picker_alt: false,
            texture_editor: crate::texture_editor::TextureEditor::default(),
            anim_editor: crate::anim_editor::AnimEditor::default(),
            image_editor: crate::image_editor::ImageEditor::default(),
            spell_defs: crate::spells::SpellDefsFile::default(),
            spell_scripts: crate::spells::SpellScriptsFile::default(),
            spell_assets: crate::spell_assets::SpellAssetsFile::default(),
            texture_list: crate::spell_assets::TextureListFile::default(),
            spells_ui: crate::tabs::spells::SpellUiState::default(),
            spell_editor: crate::tabs::spell_nodes::SpellEditorState::default(),
            projectile_rules: Default::default(),
            charclasses: crate::charclass::CharacterClassesFile::default(),
            charclasses_sas2: sas_parser::charclass_sas2::Sas2CharacterClassesFile::default(),
            charclasses_ui: crate::tabs::charclasses::CharclassesUi::default(),
            creed_ui: Default::default(),
            randomizer: Default::default(),
            custom_maps_ui: Default::default(),
            map_sas2: Default::default(),
            map_sprites: Default::default(),
            shared_sheets: Vec::new(),
            templates_ui: Default::default(),
            skilltree_sas2: crate::skilltree_sas2::SkillTreeSas2Editor::default(),
            creed_items: sas_parser::sidecars::CreedItemsFile::default(),
            letter_scaling: sas_parser::sidecars::LetterScalingFile::default(),
            loot_upgrades: sas_parser::sidecars::LootUpgradesFile::default(),
            weapon_classes: Default::default(),
            mage_spawns: Default::default(),
            mage_spawns_ui: Default::default(),
            missions_sas2: Default::default(),
            helpers_ui: crate::tabs::helpers::HelpersUi::default(),
            globals: sas_parser::sidecars::GlobalsFile::default(),
            hit_table: sas_parser::sidecars::HitTableFile::default(),
            hit_table_ui: crate::tabs::hit_table::HitTableUi::default(),
            character_sheet: sas_parser::sidecars::CharacterSheetFile::default(),
            character_sheet_ui: crate::tabs::character_sheet::CharacterSheetUi::default(),
            item_ext: sas_parser::sidecars::ItemExtFile::default(),
            desalinated_import_report: None,
        };

        // Load catalogs immediately if we already have a game path stored
        // Textures load in app.ui()
        if let Some(game_path) = &app.game_path.clone() {
            app.load_catalogs(game_path);
        }

        // Temporary profiling hook: start on a specific tab (SAS2_START_TAB=Items).
        if let Ok(name) = std::env::var("SAS2_START_TAB") {
            app.active_tab = match name.as_str() {
                "Items" => Tab::Items,
                "Monsters" => Tab::Monsters,
                "Projectiles" => Tab::Projectiles,
                "Pierce" => Tab::Pierce,
                "HazeburntSpawns" => Tab::HazeburntSpawns,
                "MageSpawns" => Tab::MageSpawns,
                "Animations" => Tab::Animations,
                "Manager" => Tab::Manager,
                _ => app.active_tab,
            };
        }
        app
    }
}

/// Choice made in the preset tab warning popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PresetTabWarningChoice {
    Okay,
    GoToManager,
    GoToPresetInfo,
    Ignore,
    Cancel,
}

impl Default for ResalinatedApp {
    fn default() -> Self {
        let edition = Edition::Sas2;
        Self::with_config(ResalinatedConfig::load(edition), edition)
    }
}

type TreeTemplate = fn(
    &mut sas_parser::skilltree::SkillTreeCatalog,
    &mut sas_parser::loot_catalog::LootCatalog,
) -> Result<usize, String>;

impl ResalinatedApp {
    /// Clear the preset being edited, so a mode or game switch can never save the new base over it.
    fn reset_preset_editor(&mut self) {
        self.edit_folder_name.clear();
        self.edit_meta = PresetMeta {
            name: String::new(),
            version: "1.0.0".to_string(),
            author: String::new(),
            description: String::new(),
            editor_version: None,
            folder_override: false,
        };
        self.folder_override_enabled = false;
    }

    /// True while no preset is loaded/saved or Preset Info still has no name.
    pub(crate) fn preset_tab_warning_needed(&self) -> bool {
        self.edit_folder_name.trim().is_empty() || self.edit_meta.name.trim().is_empty()
    }

    /// Saved name of the preset being edited, or None when no installed preset is open.
    fn editing_preset_name(&self) -> Option<&str> {
        let preset = self
            .preset_manager
            .installed_presets()
            .iter()
            .find(|preset| preset.folder_name == self.edit_folder_name)?;
        let name = preset.meta.name.trim();
        Some(if name.is_empty() { &preset.folder_name } else { name })
    }

    /// Apply a tab bar click, intercepting editor tabs while the preset guard is active.
    pub(crate) fn apply_tab_bar_request(&mut self, requested: Tab) {
        if requested == self.active_tab {
            return;
        }
        let is_editor_tab = !matches!(requested, Tab::Manager | Tab::PresetInfo);
        if is_editor_tab && self.preset_tab_warning_needed() && !self.preset_tab_warning_ignored {
            self.pending_preset_tab = Some(requested);
        } else {
            self.pending_preset_tab = None;
            self.active_tab = requested;
        }
    }

    /// True while the node editor covers the tabs. Modal popups are handled by the history itself.
    fn tab_history_blocked(&self) -> bool {
        self.spell_editor.open && matches!(self.active_tab, Tab::Spells | Tab::Projectiles)
    }

    /// The back and forward buttons at the start of the tab bar.
    fn show_tab_history_buttons(&mut self, ui: &mut egui::Ui) {
        if let Some(tab) = self.tab_history.buttons(ui, self.config.tabs_font_size) {
            self.apply_tab_bar_request(tab);
        }
    }

    fn handle_tab_history_mouse(&mut self, ctx: &egui::Context) {
        if !self.tab_history_blocked()
            && let Some(tab) = self.tab_history.mouse(ctx)
        {
            self.apply_tab_bar_request(tab);
        }
    }

    /// Runs at the end of a frame, so tab changes made by the editor itself are recorded too.
    fn record_tab_history(&mut self) {
        if self.tab_history_game != self.active_game {
            self.tab_history.clear();
            self.tab_history_game = self.active_game;
        }
        self.tab_history
            .observe(self.active_tab, self.pending_preset_tab.is_some());
    }

    /// Show the warning popup for a guarded tab click.
    fn show_preset_tab_warning_popup(&mut self, ctx: &egui::Context) {
        if self.pending_preset_tab.is_none() {
            return;
        }
        let mut choice: Option<PresetTabWarningChoice> = None;
        egui::Modal::new(egui::Id::new("sas_preset_tab_warning_modal"))
            .backdrop_color(egui::Color32::from_black_alpha(80))
            .show(ctx, |ui| {
                ui.set_min_width(440.0);
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    choice = Some(PresetTabWarningChoice::Cancel);
                }
                ui.heading("Preset not loaded or saved");
                ui.label("You haven't loaded or saved a preset, this might discard your changes");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Okay").clicked() {
                        choice = Some(PresetTabWarningChoice::Okay);
                    }
                    if ui
                        .button("Go to Manager")
                        .on_hover_text("Load one of your presets with Edit")
                        .clicked()
                    {
                        choice = Some(PresetTabWarningChoice::GoToManager);
                    }
                    if ui.button("Go to preset info").clicked() {
                        choice = Some(PresetTabWarningChoice::GoToPresetInfo);
                    }
                    if ui
                        .button("Ignore")
                        .on_hover_text("Proceed and stop showing this warning for this session")
                        .clicked()
                    {
                        choice = Some(PresetTabWarningChoice::Ignore);
                    }
                });
            });
        self.apply_preset_tab_warning_choice(choice);
    }

    /// Apply a choice from the preset tab warning popup.
    fn apply_preset_tab_warning_choice(&mut self, choice: Option<PresetTabWarningChoice>) {
        let Some(choice) = choice else {
            return;
        };
        let requested = self.pending_preset_tab;
        match choice {
            PresetTabWarningChoice::Okay => {
                if let Some(tab) = requested {
                    self.active_tab = tab;
                }
                self.pending_preset_tab = None;
            }
            PresetTabWarningChoice::GoToManager => {
                self.active_tab = Tab::Manager;
                self.pending_preset_tab = None;
            }
            PresetTabWarningChoice::GoToPresetInfo => {
                self.active_tab = Tab::PresetInfo;
                self.pending_preset_tab = None;
                self.focus_preset_name = true;
            }
            PresetTabWarningChoice::Ignore => {
                self.preset_tab_warning_ignored = true;
                if let Some(tab) = requested {
                    self.active_tab = tab;
                }
                self.pending_preset_tab = None;
            }
            PresetTabWarningChoice::Cancel => {
                self.pending_preset_tab = None;
            }
        }
    }

    /// Ask for confirmation before switching the Salt and Sanctuary data set.
    fn request_sas1_classic_switch(&mut self, classic: bool) {
        if classic != self.sas1.classic {
            self.pending_sas1_classic = Some(classic);
        }
    }

    /// Apply a confirmed Enhanced/Classic switch.
    /// Preset Info fields and the active tab are preserved; the selected data set is reloaded and a loaded preset is reapplied on top.
    fn switch_sas1_classic(&mut self, classic: bool) {
        if classic == self.sas1.classic {
            return;
        }
        let Some(root) = self.sas1.root.clone() else {
            return;
        };
        let folder = self.edit_folder_name.clone();
        let meta = self.edit_meta.clone();
        let folder_override_enabled = self.folder_override_enabled;
        let active_tab = self.active_tab;
        if let Err(error) = self.sas1.load(&root, classic) {
            self.error_message = Some(format!(
                "Failed to load {} data set: {error}",
                if classic { "Classic" } else { "Enhanced" }
            ));
            return;
        }
        self.refresh_sas1_vanilla_preset();
        if !folder.is_empty() {
            self.load_sas1_preset(&folder);
            self.active_tab = active_tab;
        }
        self.edit_folder_name = folder;
        self.edit_meta = meta;
        self.folder_override_enabled = folder_override_enabled;
    }

    /// Show the confirmation popup for a pending Enhanced/Classic switch.
    fn show_sas1_mode_switch_popup(&mut self, ctx: &egui::Context) {
        let Some(classic) = self.pending_sas1_classic else {
            return;
        };
        let target = if classic { "Classic" } else { "Enhanced" };
        let mut action: Option<bool> = None;
        egui::Modal::new(egui::Id::new("sas1_mode_switch_modal")).show(ctx, |ui| {
            ui.set_min_width(380.0);
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                action = Some(false);
            }
            ui.heading(format!("Switch to {}?", target));
            ui.label(
                "Switching reloads the selected Salt and Sanctuary data set and discards unsaved data edits.",
            );
            if self.edit_folder_name.is_empty() {
                ui.label("Preset Info fields are kept.");
            } else {
                ui.label(format!(
                    "Preset Info is kept and preset '{}' is reloaded on the new data set.",
                    self.edit_folder_name
                ));
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    action = Some(false);
                }
                if ui.button("OK").clicked() {
                    action = Some(true);
                }
            });
        });
        match action {
            Some(true) => self.confirm_sas1_mode_switch(),
            Some(false) => {
                self.pending_sas1_classic = None;
            }
            None => {}
        }
    }

    /// Apply the confirmed Classic/Enhanced switch after OK.
    fn confirm_sas1_mode_switch(&mut self) {
        if let Some(classic) = self.pending_sas1_classic.take() {
            self.switch_sas1_classic(classic);
        }
    }

    /// Load (or reload) all three catalogs from `game_path`.
    fn load_catalogs(&mut self, game_path: &Path) {
        self.game_path = Some(game_path.to_path_buf());
        self.spell_defs = Default::default();
        self.spell_scripts = Default::default();
        self.spell_assets = Default::default();
        self.texture_list = Default::default();
        self.spells_ui = Default::default();
        self.spell_editor = Default::default();
        self.projectile_rules = Default::default();
        self.charclasses = Default::default();
        self.charclasses_sas2 = Default::default();
        self.charclasses_ui = Default::default();
        self.randomizer = Default::default();
        self.creed_items = Default::default();
        self.letter_scaling = Default::default();
        self.loot_upgrades = Default::default();
        self.weapon_classes = Default::default();
        self.mage_spawns = Default::default();
        self.skilltree_sas2.ext = Default::default();
        self.helpers_ui = Default::default();
        self.globals = Default::default();
        self.hit_table = Default::default();
        self.hit_table_ui = Default::default();
        self.character_sheet = Default::default();
        self.character_sheet_ui = Default::default();
        self.item_ext = Default::default();
        self.desalinated_import_report = None;
        self.map_sprites.reset();
        self.shared_sheets.clear();
        let detected = detect_game_folder(game_path);
        if detected != self.active_game {
            // A preset from one game must never be saved into the other game's store.
            self.reset_preset_editor();
        }
        match detected {
            Some(Game::Sas1) => {
                self.active_game = Some(Game::Sas1);
                self.catalog_error = None;
                self.monster_catalog_error = None;
                self.preset_manager.set_game(Game::Sas1);
                if let Err(error) = self.sas1.load(game_path, false) {
                    self.catalog_error = Some(error);
                }
                let override_path = game_path
                    .join("BepInEx/config/amione.SaS1Resalter")
                    .join(crate::charclass::CHARCLASS_FILE);
                if override_path.exists() {
                    match std::fs::read(&override_path) {
                        Ok(data) => match crate::charclass::CharacterClassesFile::parse(&data) {
                            Ok(file) => self.charclasses = file,
                            Err(error) => {
                                self.error_message = Some(format!(
                                    "Failed to load {}: {error}",
                                    override_path.display()
                                ));
                            }
                        },
                        Err(error) => {
                            self.error_message = Some(format!(
                                "Failed to read {}: {error}",
                                override_path.display()
                            ));
                        }
                    }
                }
                // Seed the SaS1 Vanilla preset and the enabled list.
                self.refresh_sas1_vanilla_preset();
                return;
            }
            Some(Game::Sas2) => {}
            None => {
                self.error_message = Some(
                    "This folder is not a Salt and Sanctuary or Salt and Sacrifice game folder."
                        .into(),
                );
                return;
            }
        }
        self.active_game = Some(Game::Sas2);
        self.skilltree_sas2.reload(game_path);
        self.preset_manager.set_game(Game::Sas2);
        self.preset_manager.set_game_path(&game_path);

        // Re-seed the hazeburnt tab from the new vanilla catalog on next open.
        self.hazeburnt_spawns_initialized = false;

        match load_loot_catalog(game_path) {
            Ok(cat) => {
                self.vanilla_catalog = Some(cat.clone());
                self.working_catalog = Some(cat.clone());
                self.catalog_error = None;
                // Regenerate the vanilla preset from the game's loot data so it's recreated even if its folder was deleted.
                if let Ok(data) =
                    std::fs::read(game_path.join("Loot").join("data").join("loot.zls"))
                {
                    self.vanilla_data = Some(data.clone());
                    self.preset_manager.set_vanilla_data(data);
                }
            }
            Err(e) => {
                self.vanilla_catalog = None;
                self.working_catalog = None;
                self.catalog_error = Some(e);
            }
        }
        match load_monster_catalog(game_path) {
            Ok(cat) => {
                self.vanilla_monster_catalog = Some(cat.clone());
                self.working_monster_catalog = Some(cat.clone());
                self.monster_catalog_error = None;

                // start background texture loading
                let names: Vec<String> = cat
                    .monsters
                    .iter()
                    .filter(|m| !m.texture.is_empty())
                    .map(|m| m.texture.clone())
                    .collect();
                self.monster_texture_cache.set_game_path(game_path);
                self.monster_texture_cache.start_preload(game_path, names);
            }
            Err(e) => {
                self.vanilla_monster_catalog = None;
                self.working_monster_catalog = None;
                self.monster_catalog_error = Some(e);
            }
        }
        match load_dialog_catalog(game_path) {
            Ok(cat) => {
                self.vanilla_dialog = Some(cat.clone());
                self.working_dialog = Some(cat);
            }
            Err(e) => {
                self.vanilla_dialog = None;
                self.working_dialog = None;
                self.catalog_error = Some(e);
            }
        }

        // Missing missions only cost the Mage Spawns tab.
        self.missions_sas2 = load_missions(game_path).unwrap_or_else(|error| {
            eprintln!("{error}");
            Default::default()
        });

        // Area and other UI names. Missing strings.ztx only costs the area names.
        match load_loc_strings(game_path) {
            Ok(strings) => self.loc_strings = strings,
            Err(e) => {
                eprintln!("{}", e);
                self.loc_strings.clear();
            }
        }
        self.projectile_icons = None;
        self.load_merchant_locations(game_path);

        let override_path = game_path
            .join("BepInEx/config/amione.SaS2Resalter")
            .join(sas_parser::charclass_sas2::SAS2_CHARCLASS_FILE);
        if override_path.exists() {
            match std::fs::read(&override_path) {
                Ok(data) => match sas_parser::charclass_sas2::Sas2CharacterClassesFile::parse(&data)
                {
                    Ok(file) => self.charclasses_sas2 = file,
                    Err(error) => {
                        self.error_message = Some(format!(
                            "Failed to load {}: {error}",
                            override_path.display()
                        ));
                    }
                },
                Err(error) => {
                    self.error_message = Some(format!(
                        "Failed to read {}: {error}",
                        override_path.display()
                    ));
                }
            }
        }
    }

    /// Scan the .zax map files for NPC placements and build a dialog-name -> (map, x, y) lookup for the Shop tab.
    fn load_merchant_locations(&mut self, game_path: &Path) {
        self.merchant_locations.clear();
        let Ok((master, flag_defs)) = load_texture_catalog(game_path) else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(game_path.join("Map").join("data")) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if path.extension().and_then(|e| e.to_str()) != Some("zax") {
                continue;
            }
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            let Ok(map) = sas_parser::map::MapData::load_from_bytes(&data, &master, &flag_defs)
            else {
                continue;
            };
            for e in map.entities {
                self.merchant_locations.entry(e.texture.clone()).or_insert((
                    stem.to_string(),
                    e.loc.0,
                    e.loc.1,
                ));
            }
        }
    }

    /// Keep the SaS1 Vanilla preset in sync with the currently selected data set (Enhanced or Classic).
    pub(crate) fn refresh_sas1_vanilla_preset(&mut self) {
        if let Some(loot) = &self.sas1.vanilla_loot
            && let Ok(bytes) = loot.to_bytes()
        {
            self.preset_manager.set_vanilla_data(bytes);
        }
        if let Some(monsters) = &self.sas1.vanilla_monsters
            && let Ok(bytes) = monsters.to_bytes()
        {
            self.preset_manager.set_vanilla_monster_data(bytes);
        }
    }

    /// Update the stored game path, persist it, and reload everything.
    pub fn set_game_path(&mut self, path: PathBuf) {
        let Some(game) = detect_game_folder(&path) else {
            self.error_message = Some(
                "This folder is not a Salt and Sanctuary or Salt and Sacrifice game folder.".into(),
            );
            return;
        };
        self.config.set_game_path(game, path.clone());
        self.config.save(self.edition);
        self.game_path = Some(path.clone());
        self.mod_check = None;

        self.reset_preset_editor();
        self.load_catalogs(&path);

        // Drop the old atlas and texture so they get re-loaded lazily on the next frame that needs them.
        self.item_atlas = None;
        self.texture_editor = crate::texture_editor::TextureEditor::default();
        self.anim_editor = crate::anim_editor::AnimEditor::default();
        self.image_editor = crate::image_editor::ImageEditor::default();
        self.skilltree_sas2.reload(&path);
    }

    pub fn choose_game_folder(&mut self) {
        if let Some(folder) = FileDialog::new().pick_folder() {
            self.set_game_path(folder);
        }
    }

    /// Snapshot the working-assets folder into a preset's `assets/` folder (replacing it).
    fn save_assets_to_preset(&self, folder_name: &str) -> Result<(), String> {
        let working = crate::assets::working_root();
        let dst =
            crate::assets::preset_assets_root(&self.preset_manager.presets_dir().join(folder_name));
        crate::assets::remove_dir_if_exists(&dst);
        crate::assets::copy_dir_all(&working, &dst)
            .map_err(|e| format!("Failed to copy assets into preset: {}", e))?;
        Ok(())
    }

    /// Replace the working-assets folder with a preset's assets, and reset the asset editors so they reload from it.
    fn load_assets_from_preset(&mut self, folder_name: &str) {
        let working = crate::assets::working_root();
        crate::assets::remove_dir_if_exists(&working);
        let src =
            crate::assets::preset_assets_root(&self.preset_manager.presets_dir().join(folder_name));
        let _ = crate::assets::copy_dir_all(&src, &working);
        self.reset_asset_editors();
    }

    fn reset_asset_editors(&mut self) {
        self.texture_editor = crate::texture_editor::TextureEditor::default();
        self.anim_editor = crate::anim_editor::AnimEditor::default();
        self.image_editor = crate::image_editor::ImageEditor::default();
        self.map_sas2.reload();
        self.map_sprites.reset();
        if let Some(game_path) = self.game_path.clone() {
            self.skilltree_sas2.reload(&game_path);
        } else {
            self.skilltree_sas2 = crate::skilltree_sas2::SkillTreeSas2Editor::default();
        }
    }

    /// Merge every enabled preset's assets into the live config the loader reads. Disabled presets' assets are dropped (the config asset dirs are cleared first).
    /// Textures/char-defs/icons are copied last-wins; master.zcm is merged per entry against vanilla; the custom icon atlas is composited.
    pub(crate) fn merge_assets_to_config(&mut self) {
        let Some(gp) = self.game_path.clone() else {
            return;
        };
        let cfg = crate::assets::config_root(&gp);

        // Clear the asset areas so disabled presets stop contributing.
        crate::assets::remove_dir_if_exists(&cfg.join(crate::assets::TEXTURES_DIR));
        crate::assets::remove_dir_if_exists(&cfg.join("Character"));
        crate::assets::remove_dir_if_exists(&cfg.join("SkillTree"));
        crate::assets::remove_dir_if_exists(&cfg.join(crate::assets::ICONS_DIR));
        let _ = std::fs::remove_file(cfg.join(crate::assets::MASTER_REL));

        let presets_dir = self.preset_manager.presets_dir().to_path_buf();
        let mut sheet_presets: Vec<(String, PathBuf)> = Vec::new();

        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let pa = crate::assets::preset_assets_root(&presets_dir.join(folder));
            if !pa.exists() {
                continue;
            }
            let _ = crate::assets::copy_dir_all(
                &pa.join(crate::assets::TEXTURES_DIR),
                &cfg.join(crate::assets::TEXTURES_DIR),
            );
            let _ = crate::assets::copy_dir_all(&pa.join("Character"), &cfg.join("Character"));
            let _ = crate::assets::copy_dir_all(&pa.join("SkillTree"), &cfg.join("SkillTree"));
            let _ = crate::assets::copy_dir_all(
                &pa.join(crate::assets::ICONS_DIR),
                &cfg.join(crate::assets::ICONS_DIR),
            );
            sheet_presets.push((folder.clone(), pa));
        }

        // master.zcm: overlay each preset's changed entries onto vanilla.
        match self.merge_master_zcm(&gp, &sheet_presets) {
            Ok(Some(bytes)) => {
                let dest = cfg.join(crate::assets::MASTER_REL);
                if let Some(parent) = dest.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(&dest, &bytes) {
                    self.error_message = Some(format!("Failed to write master.zcm: {}", e));
                }
            }
            Ok(None) => {}
            Err(error) => self.error_message = Some(format!("Failed to merge master.zcm: {error}")),
        }

        // Custom icon atlas from the merged icon set.
        let icons_dir = cfg.join(crate::assets::ICONS_DIR);
        if icons_dir.exists() {
            if let Err(e) = crate::image_editor::build_custom_atlas(
                &icons_dir,
                &cfg.join(crate::assets::CUSTOM_ITEMS_REL),
            ) {
                self.error_message = Some(e);
            }
        }
    }

    /// Per-entry master.zcm merge: start from vanilla, overlay any entry a preset changed.
    /// `presets` holds the name and assets folder of each enabled preset. None means the game's file fits.
    fn merge_master_zcm(
        &mut self,
        game_path: &Path,
        presets: &[(String, PathBuf)],
    ) -> Result<Option<Vec<u8>>, String> {
        use crate::sheet_merge::{PresetSheets, image_names, merge, remove_dropped_images, shared_lines};
        self.shared_sheets.clear();
        let has_sheets = |assets: &PathBuf| {
            assets.join(crate::assets::MASTER_REL).exists() || assets.join(crate::assets::TEXTURES_DIR).exists()
        };
        if !presets.iter().any(|(_, assets)| has_sheets(assets)) {
            return Ok(None);
        }
        let (vanilla, flag_defs) = load_texture_catalog(game_path)?;
        // The raw name stays with the sheet, since it may not be valid UTF-8.
        let named = |master: MasterTextures| -> Vec<_> {
            master
                .entries
                .into_iter()
                .map(|entry| (String::from_utf8_lossy(&entry.0).into_owned(), entry))
                .collect()
        };
        let mut sheets = Vec::new();
        for (preset, assets) in presets {
            let path = assets.join(crate::assets::MASTER_REL);
            let master = if path.exists() {
                MasterTextures::load_from_path(&path, &flag_defs)
                    .map_err(|error| format!("{}: {error}", path.display()))?
            } else {
                MasterTextures::default()
            };
            sheets.push(PresetSheets {
                preset: preset.clone(),
                sheets: named(master),
                images: image_names(&assets.join(crate::assets::TEXTURES_DIR)),
            });
        }
        let merged = merge(named(vanilla), sheets);
        self.shared_sheets = shared_lines(&merged.shared);
        let textures = crate::assets::config_root(game_path).join(crate::assets::TEXTURES_DIR);
        remove_dropped_images(&textures, &merged.drop_images)?;
        if !merged.changed {
            return Ok(None);
        }
        let master = MasterTextures {
            entries: merged.sheets.into_iter().map(|(_, entry)| entry).collect(),
        };
        master.to_bytes(&flag_defs).map(Some).map_err(|error| error.to_string())
    }

    /// Merge the SaS1 sheets of the enabled presets into the loader folder.
    fn merge_sas1_sheets(&mut self, root: &Path, loader: &Path) -> Result<(), String> {
        use crate::sheet_merge::{PresetSheets, image_names, merge, remove_dropped_images, shared_lines};
        use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
        self.shared_sheets.clear();
        let relative = Path::new("texturesheet/data/master.zcm");
        let load = |path: &Path| -> Result<Vec<_>, String> {
            if !path.exists() {
                return Ok(Vec::new());
            }
            let catalog =
                TextureSheetCatalog::load(path).map_err(|error| format!("{}: {error}", path.display()))?;
            Ok(catalog.sheets.into_iter().map(|sheet| (sheet.name.clone(), sheet)).collect())
        };
        let presets_dir = self.preset_manager.presets_dir().to_path_buf();
        let mut sheets = Vec::new();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let assets = crate::assets::preset_assets_root(&presets_dir.join(folder));
            sheets.push(PresetSheets {
                preset: folder.clone(),
                sheets: load(&assets.join(relative))?,
                images: image_names(&assets.join("textures")),
            });
        }
        if sheets.iter().all(|preset| preset.sheets.is_empty() && preset.images.is_empty()) {
            return Ok(());
        }
        let merged = merge(load(&root.join(relative))?, sheets);
        self.shared_sheets = shared_lines(&merged.shared);
        remove_dropped_images(&loader.join("textures"), &merged.drop_images)?;
        if !merged.changed {
            return Ok(());
        }
        let catalog = TextureSheetCatalog {
            sheets: merged.sheets.into_iter().map(|(_, sheet)| sheet).collect(),
            ..Default::default()
        };
        let path = loader.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        catalog.save(&path).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Disabled loot names from all enabled presets.
    fn collect_loot_disabled(&self) -> HashSet<String> {
        self.collect_disabled_names("loot_disabled.json")
    }

    /// Disabled monster names from all enabled presets.
    fn collect_monster_disabled(&self) -> HashSet<String> {
        self.collect_disabled_names("monster_disabled.json")
    }

    fn collect_disabled_names(&self, file: &str) -> HashSet<String> {
        let mut out = HashSet::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self.preset_manager.get_preset_file(folder_name, file) {
                if let Ok(names) = serde_json::from_slice::<Vec<String>>(&data) {
                    out.extend(names);
                }
            }
        }
        out
    }

    /// Return a name not present in `used` by appending `_1`, `_2`, ... to `base`.
    fn unique_loot_name(used: &HashSet<String>, base: &str) -> String {
        let mut i = 1;
        loop {
            let candidate = format!("{}_{}", base, i);
            if !used.contains(&candidate) {
                return candidate;
            }
            i += 1;
        }
    }

    pub(crate) fn merge_enabled_presets(&self) -> Result<Vec<u8>, String> {
        let vanilla = self
            .vanilla_catalog
            .as_ref()
            .ok_or("No vanilla catalog loaded")?;
        let mut merged = vanilla.clone(); // now works: LootCatalog is Clone

        // Names that exist in vanilla. A preset def whose name matches one of these is a deliberate modification of that vanilla item (replace).
        // A preset def with a brand-new name that clashes with a new item from an earlier preset is an accidental collision, which we dedup by renaming the later one (and fixing its in-preset token_loot references).
        let vanilla_names: HashSet<String> =
            vanilla.loot_defs.iter().map(|d| d.name.clone()).collect();
        let mut used_names: HashSet<String> =
            merged.loot_defs.iter().map(|d| d.name.clone()).collect();

        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(preset_data) = self.preset_manager.get_preset_loot(folder_name) {
                let mut preset = LootCatalog::load_from_bytes(&preset_data)
                    .map_err(|e| format!("Failed to parse preset '{}': {}", folder_name, e))?;

                // Pass 1: compute the final name for each def by index.
                // Vanilla-name defs are modifications (keep name). New-name defs that clash with an already-used name get a unique name.
                // Indexing by position (not by name) means even a preset that contains two identically named new items keeps both instead of collapsing them.
                let mut final_names: Vec<String> = Vec::with_capacity(preset.loot_defs.len());
                let mut rename: HashMap<String, String> = HashMap::new();
                for def in &preset.loot_defs {
                    if vanilla_names.contains(&def.name) {
                        final_names.push(def.name.clone());
                        continue; // modification of a vanilla item, keep name
                    }
                    if used_names.contains(&def.name) {
                        let unique = Self::unique_loot_name(&used_names, &def.name);
                        used_names.insert(unique.clone());
                        rename.insert(def.name.clone(), unique.clone());
                        final_names.push(unique);
                    } else {
                        used_names.insert(def.name.clone());
                        final_names.push(def.name.clone());
                    }
                }

                // Pass 2: apply the final names and remap in-preset token_loot references.
                // token_loot remapping is best-effort when names were duplicated in one preset.
                for (i, def) in preset.loot_defs.iter_mut().enumerate() {
                    def.name = final_names[i].clone();
                    if let Some(new_ref) = rename.get(&def.token_loot) {
                        def.token_loot = new_ref.clone();
                    }
                }

                // Pass 3: merge into the result (replace vanilla matches, append the rest).
                for def in preset.loot_defs {
                    if let Some(existing) = merged.loot_defs.iter_mut().find(|d| d.name == def.name)
                    {
                        *existing = def;
                    } else {
                        merged.loot_defs.push(def);
                    }
                }
            }
        }

        // Disabled items are NOT removed here: this merge is the full catalog used for the working view (so disabled entries remain re-enableable). The exported loot.zls filters them out.

        // Rebuild by_name map
        merged.by_name.clear();
        for (i, def) in merged.loot_defs.iter().enumerate() {
            merged.by_name.insert(def.name.clone(), i);
        }

        merged.black_starstone_index = merged
            .loot_defs
            .iter()
            .position(|d| d.name == "black_pearl")
            .or_else(|| {
                merged
                    .loot_defs
                    .iter()
                    .position(|d| d.title.iter().any(|t| t.contains("Black Starstone")))
            });
        merged.gray_starstone_index = merged
            .loot_defs
            .iter()
            .position(|d| d.name == "gray_pearl")
            .or_else(|| {
                merged
                    .loot_defs
                    .iter()
                    .position(|d| d.title.iter().any(|t| t.contains("Gray Starstone")))
            });

        merged
            .to_bytes()
            .map_err(|e| format!("Serialization error: {}", e))
    }

    /// Merge charm boost configs from all enabled presets (later ones override earlier ones).
    fn merged_charm_boosts(&self) -> Result<HashMap<i32, CharmBoostRange>, String> {
        let mut merged: HashMap<i32, CharmBoostRange> = HashMap::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "charm_boosts.json")
            {
                let boosts: HashMap<i32, CharmBoostRange> =
                    serde_json::from_slice(&data).map_err(|e| {
                        format!("Invalid charm_boosts.json in '{}': {}", folder_name, e)
                    })?;
                for (flag, range) in boosts {
                    merged.insert(flag, range);
                }
            }
        }
        Ok(merged)
    }

    /// Merge artifact boost configs from all enabled presets (later ones override earlier ones).
    fn merged_artifact_boosts(
        &self,
    ) -> Result<HashMap<i32, crate::artifact_boost::ArtifactBoostRange>, String> {
        let mut merged: HashMap<i32, crate::artifact_boost::ArtifactBoostRange> = HashMap::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "artifact_boosts.json")
            {
                let boosts: HashMap<i32, crate::artifact_boost::ArtifactBoostRange> =
                    serde_json::from_slice(&data).map_err(|e| {
                        format!("Invalid artifact_boosts.json in '{}': {}", folder_name, e)
                    })?;
                for (field, range) in boosts {
                    merged.insert(field, range);
                }
            }
        }
        Ok(merged)
    }

    /// Seed the hazeburnt spawn pools from the vanilla assignment the first time the tab is shown (or after a preset without a spawn config was loaded).
    pub fn init_hazeburnt_spawns(&mut self) {
        self.hazeburnt_spawns_initialized = true;
        if !self.hazeburnt_spawns.is_empty() {
            return;
        }
        let Some(cat) = &self.working_monster_catalog else {
            return;
        };
        for (area, names) in hazeburnt_spawns::vanilla_areas(cat) {
            self.hazeburnt_spawns.entry(area).or_default().extend(names);
        }
    }

    /// Cross-preset merge of the pierce selection:
    /// every enabled preset contributes its types (union, pierce is additive), then the working selection of the preset being edited replaces its own entry so unchecking something actually takes effect on Apply.
    fn merged_pierce(&self) -> (HashSet<String>, HashSet<String>) {
        let mut player: HashSet<String> = HashSet::new();
        let mut enemy: HashSet<String> = HashSet::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" || folder_name == &self.edit_folder_name {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "magic_pierce.json")
            {
                match serde_json::from_slice::<HashMap<String, Vec<serde_json::Value>>>(&data) {
                    Ok(map) => {
                        if let Some(entries) = map.get("player") {
                            player.extend(entries.iter().filter_map(pierce_key));
                        }
                        if let Some(entries) = map.get("enemy") {
                            enemy.extend(entries.iter().filter_map(pierce_key));
                        }
                    }
                    Err(e) => {
                        eprintln!("Invalid magic_pierce.json in '{}': {}", folder_name, e);
                    }
                }
            }
        }
        player.extend(self.pierce_player.iter().cloned());
        enemy.extend(self.pierce_enemy.iter().cloned());
        (player, enemy)
    }

    /// Serialize the pierce selection into the loader's magic_pierce.json format.
    fn pierce_json(player: &HashSet<String>, enemy: &HashSet<String>) -> Result<String, String> {
        let mut player: Vec<String> = player.iter().cloned().collect();
        let mut enemy: Vec<String> = enemy.iter().cloned().collect();
        player.sort_unstable();
        enemy.sort_unstable();
        let mut map = serde_json::Map::new();
        map.insert("player".to_string(), serde_json::json!(player));
        map.insert("enemy".to_string(), serde_json::json!(enemy));
        serde_json::to_string_pretty(&serde_json::Value::Object(map))
            .map_err(|e| format!("Serialization error: {}", e))
    }

    /// Cross-preset merge of the hazeburnt spawn pools:
    /// later presets override the areas they define, then the working pools (all 8 areas) replace the merged ones so unsaved edits are reflected on Apply.
    /// When no working pools exist but some preset defines areas, the areas it leaves out keep their vanilla pools instead of being emptied.
    fn merged_hazeburnt_spawns(&self) -> std::collections::BTreeMap<i32, Vec<String>> {
        use crate::tabs::hazeburnt_spawns::AREA_COUNT;
        let mut merged: HashMap<i32, HashSet<String>> = HashMap::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" || folder_name == &self.edit_folder_name {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "hazeburnt_spawns.json")
            {
                match serde_json::from_slice::<HashMap<String, Vec<String>>>(&data) {
                    Ok(map) => {
                        for (area, names) in map {
                            if let Ok(area) = area.parse::<i32>() {
                                merged.insert(area, names.into_iter().collect());
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Invalid hazeburnt_spawns.json in '{}': {}", folder_name, e);
                    }
                }
            }
        }

        if !self.hazeburnt_spawns.is_empty() {
            for area in 1..=AREA_COUNT {
                let names = self
                    .hazeburnt_spawns
                    .get(&area)
                    .cloned()
                    .unwrap_or_default();
                merged.insert(area, names);
            }
        } else if !merged.is_empty() {
            if let Some(cat) = &self.working_monster_catalog {
                for (area, names) in hazeburnt_spawns::vanilla_areas(cat) {
                    merged
                        .entry(area)
                        .or_insert_with(|| names.into_iter().collect());
                }
            }
        }

        Self::pools_to_map(&merged)
    }

    /// Flatten area -> names into a sorted map covering every area (missing areas become empty).
    fn pools_to_map(
        pools: &HashMap<i32, HashSet<String>>,
    ) -> std::collections::BTreeMap<i32, Vec<String>> {
        use crate::tabs::hazeburnt_spawns::AREA_COUNT;
        let mut out: std::collections::BTreeMap<i32, Vec<String>> =
            std::collections::BTreeMap::new();
        for area in 1..=AREA_COUNT {
            let mut names: Vec<String> = pools
                .get(&area)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .collect();
            names.sort();
            out.insert(area, names);
        }
        out
    }

    /// Serialize the hazeburnt spawn pools into the loader's hazeburnt_spawns.json format.
    fn hazeburnt_spawns_json(
        pools: &std::collections::BTreeMap<i32, Vec<String>>,
    ) -> Result<String, String> {
        let mut map = serde_json::Map::new();
        for (area, names) in pools {
            map.insert(area.to_string(), serde_json::json!(names));
        }
        serde_json::to_string_pretty(&serde_json::Value::Object(map))
            .map_err(|e| format!("Serialization error: {}", e))
    }

    /// Merge magic overrides from all enabled presets (later ones override earlier ones).
    fn merged_magic_overrides(
        &self,
    ) -> Result<HashMap<String, HashMap<i32, MagicSlotOverrides>>, String> {
        let mut merged: HashMap<String, HashMap<i32, MagicSlotOverrides>> = HashMap::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "magic_overrides.json")
            {
                let overrides: HashMap<String, HashMap<i32, MagicSlotOverrides>> =
                    serde_json::from_slice(&data).map_err(|e| {
                        format!("Invalid magic_overrides.json in '{}': {}", folder_name, e)
                    })?;
                for (weapon, slots) in overrides {
                    let entry = merged.entry(weapon).or_default();
                    for (slot_id, over) in slots {
                        entry.insert(slot_id, over);
                    }
                }
            }
        }
        Ok(merged)
    }

    /// Merge monster field multipliers from all enabled presets (later ones override earlier ones).
    fn merged_monster_field_mults(&self) -> Result<HashMap<String, HashMap<i32, f32>>, String> {
        let mut merged: HashMap<String, HashMap<i32, f32>> = HashMap::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "monster_field_mults.json")
            {
                let mults: HashMap<String, HashMap<i32, f32>> = serde_json::from_slice(&data)
                    .map_err(|e| {
                        format!(
                            "Invalid monster_field_mults.json in '{}': {}",
                            folder_name, e
                        )
                    })?;
                for (monster, fields) in mults {
                    let entry = merged.entry(monster).or_default();
                    for (field_id, mul) in fields {
                        entry.insert(field_id, mul);
                    }
                }
            }
        }
        Ok(merged)
    }

    /// Serialize one magic slot value (selected by `select`) into the weapon -> {x,y,b} format the loader reads.
    /// Only non-vanilla (!= 1.0) values are written to keep the files small.
    fn magic_slot_json(
        merged: &HashMap<String, HashMap<i32, MagicSlotOverrides>>,
        select: impl Fn(&MagicSlotOverrides) -> f32,
    ) -> Result<String, String> {
        let mut output = serde_json::Map::new();
        for (weapon, slots) in merged {
            let mut weapon_entry = serde_json::Map::new();
            for (slot_id, over) in slots {
                let label = match slot_id {
                    14 => "x",
                    15 => "y",
                    16 => "b",
                    _ => continue,
                };
                let v = select(over);
                if (v - 1.0).abs() > 0.0001 {
                    weapon_entry.insert(label.to_string(), serde_json::json!(v));
                }
            }
            if !weapon_entry.is_empty() {
                output.insert(weapon.clone(), serde_json::Value::Object(weapon_entry));
            }
        }
        serde_json::to_string_pretty(&output).map_err(|e| format!("Serialization error: {}", e))
    }

    /// Create a delta catalog containing only items that differ from vanilla.
    pub(crate) fn build_delta_catalog(&self) -> Result<Vec<u8>, String> {
        let vanilla = self.vanilla_catalog.as_ref().ok_or("No vanilla catalog")?;
        let working = self.working_catalog.as_ref().ok_or("No working catalog")?;

        let mut delta = LootCatalog {
            loot_defs: Vec::new(),
            by_name: HashMap::new(),
            black_starstone_index: None,
            gray_starstone_index: None,
        };

        for def in &working.loot_defs {
            let is_new_or_modified = match vanilla.loot_defs.iter().find(|vd| vd.name == def.name) {
                Some(vdef) => def.to_bytes().ok() != vdef.to_bytes().ok(),
                None => true,
            };
            if is_new_or_modified {
                delta.loot_defs.push(def.clone());
            }
        }

        delta
            .to_bytes()
            .map_err(|e| format!("Delta serialization error: {}", e))
    }

    // Merge monsters enabled presets
    pub(crate) fn merge_enabled_monster_presets(&self) -> Result<Vec<u8>, String> {
        let vanilla = self
            .vanilla_monster_catalog
            .as_ref()
            .ok_or("No vanilla monster catalog")?;
        let mut merged = vanilla.clone();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder_name, "monsters.zms")
            {
                let preset = MonsterCatalog::load_from_bytes(&data).map_err(|e| {
                    format!("Failed to parse monster preset '{}': {}", folder_name, e)
                })?;
                for def in preset.monsters {
                    if let Some(existing) = merged.monsters.iter_mut().find(|d| d.name == def.name)
                    {
                        *existing = def;
                    } else {
                        merged.monsters.push(def);
                    }
                }
            }
        }
        // Disabled monsters are kept in this full merge (for the working view)
        // The exported monsters.zms filters them out.

        merged.by_name.clear();
        for (i, def) in merged.monsters.iter().enumerate() {
            merged.by_name.insert(def.name.clone(), i as i32);
        }
        merged
            .to_bytes()
            .map_err(|e| format!("Serialization error: {}", e))
    }

    // Build delta monster catalog
    pub(crate) fn build_delta_monster_catalog(&self) -> Result<Vec<u8>, String> {
        let vanilla = self
            .vanilla_monster_catalog
            .as_ref()
            .ok_or("No vanilla monster catalog")?;
        let working = self
            .working_monster_catalog
            .as_ref()
            .ok_or("No working monster catalog")?;
        let mut delta = MonsterCatalog {
            monsters: Vec::new(),
            by_name: HashMap::new(),
        };
        for def in &working.monsters {
            let is_new_or_modified = match vanilla.monsters.iter().find(|vd| vd.name == def.name) {
                Some(vdef) => def.to_bytes().ok() != vdef.to_bytes().ok(),
                None => true,
            };
            if is_new_or_modified {
                delta.monsters.push(def.clone());
            }
        }
        delta
            .to_bytes()
            .map_err(|e| format!("Delta serialization error: {}", e))
    }

    /// Full path of the preset folder currently being edited (override or GUID based).
    pub fn preset_folder_path(&self) -> PathBuf {
        self.preset_manager
            .presets_dir()
            .join(&self.edit_folder_name)
    }

    fn show_sas2_tree_templates(&mut self, ui: &mut egui::Ui) {
        let ready = self.working_catalog.is_some() && self.skilltree_sas2.catalog.is_some();
        let mut template: Option<TreeTemplate> = None;
        ui.horizontal(|ui| {
            let mut button = |ui: &mut egui::Ui, label: &str, hint: &str, apply: TreeTemplate| {
                let button = ui.add_enabled(ready, egui::Button::new(label)).on_hover_text(hint);
                if button.clicked() {
                    template = Some(apply);
                }
            };
            button(
                ui,
                "Template: three class ranks",
                "Class 4 and 5 nodes become stat nodes that give the same points, and item rank requirements 1 to 5 become 1, 1, 2, 2, 3.\nSave the preset to keep it.\nUndo restores the tree only, so reload the preset to restore the items.",
                crate::templates_sas2::three_class_ranks,
            );
            button(
                ui,
                "Template: stats only",
                "Every class node becomes a stat node that gives the same points, and item rank requirements are removed.\nExisting saves keep their nodes, so back up first.\nSave the preset to keep it.\nUndo restores the tree only, so reload the preset to restore the items.",
                crate::templates_sas2::stats_only,
            );
        });
        let Some(template) = template else {
            return;
        };
        let (Some(tree), Some(loot)) = (&mut self.skilltree_sas2.catalog, &mut self.working_catalog)
        else {
            return;
        };
        match template(tree, loot) {
            Ok(count) => {
                self.skilltree_sas2.dirty = true;
                self.skilltree_sas2.status = format!("Turned {count} nodes into stat nodes.");
            }
            Err(error) => self.skilltree_sas2.status = error,
        }
    }

    pub(crate) fn merged_projectiles(&self) -> Result<crate::projectile_rules::ProjectilesFile, String> {
        let file = crate::projectile_rules::PROJECTILES_FILE;
        let mut merged = crate::projectile_rules::ProjectilesFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self.preset_manager.get_preset_file(folder, file) {
                let overlay = crate::projectile_rules::ProjectilesFile::from_bytes(&data)
                    .map_err(|e| format!("Invalid {file} in '{folder}': {e}"))?;
                merged.merge(&overlay);
            }
        }
        Ok(merged)
    }

    /// Merge spell_defs.json and spell_scripts.json from every enabled preset (later presets win).
    fn merged_spell_sidecars(
        &self,
    ) -> Result<(crate::spells::SpellDefsFile, crate::spells::SpellScriptsFile), String> {
        let mut defs = crate::spells::SpellDefsFile::default();
        let mut scripts = crate::spells::SpellScriptsFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::spells::SPELL_DEFS_FILE)
            {
                if !data.iter().all(|b| b.is_ascii_whitespace()) {
                    let overlay: crate::spells::SpellDefsFile =
                        serde_json::from_slice(&data).map_err(|e| {
                            format!(
                                "Invalid {} in '{}': {}",
                                crate::spells::SPELL_DEFS_FILE,
                                folder,
                                e
                            )
                        })?;
                    crate::spells::merge_spell_defs(&mut defs, &overlay);
                }
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::spells::SPELL_SCRIPTS_FILE)
            {
                if !data.iter().all(|b| b.is_ascii_whitespace()) {
                    let overlay: crate::spells::SpellScriptsFile =
                        serde_json::from_slice(&data).map_err(|e| {
                            format!(
                                "Invalid {} in '{}': {}",
                                crate::spells::SPELL_SCRIPTS_FILE,
                                folder,
                                e
                            )
                        })?;
                    crate::spells::merge_spell_scripts(&mut scripts, &overlay);
                }
            }
        }
        Ok((defs, scripts))
    }

    fn write_spell_sidecars(
        &self,
        config_dir: &Path,
        defs: &crate::spells::SpellDefsFile,
        scripts: &crate::spells::SpellScriptsFile,
    ) -> Result<(), String> {
        std::fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
        crate::spells::write_spell_defs(
            &config_dir.join(crate::spells::SPELL_DEFS_FILE),
            defs,
        )?;
        crate::spells::write_spell_scripts(
            &config_dir.join(crate::spells::SPELL_SCRIPTS_FILE),
            scripts,
        )?;
        Ok(())
    }

    pub(crate) fn merged_asset_sidecars(
        &self,
    ) -> Result<(crate::spell_assets::TextureListFile, crate::spell_assets::SpellAssetsFile), String> {
        let mut textures = crate::spell_assets::TextureListFile::default();
        let mut assets = crate::spell_assets::SpellAssetsFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::spell_assets::TEXTURE_LIST_FILE)
            {
                if !data.iter().all(|b| b.is_ascii_whitespace()) {
                    let overlay: crate::spell_assets::TextureListFile =
                        serde_json::from_slice(&data).map_err(|e| {
                            format!(
                                "Invalid {} in '{}': {}",
                                crate::spell_assets::TEXTURE_LIST_FILE,
                                folder,
                                e
                            )
                        })?;
                    crate::spell_assets::merge_texture_list(&mut textures, &overlay);
                }
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::spell_assets::SPELL_ASSETS_FILE)
            {
                if !data.iter().all(|b| b.is_ascii_whitespace()) {
                    let overlay: crate::spell_assets::SpellAssetsFile =
                        serde_json::from_slice(&data).map_err(|e| {
                            format!(
                                "Invalid {} in '{}': {}",
                                crate::spell_assets::SPELL_ASSETS_FILE,
                                folder,
                                e
                            )
                        })?;
                    crate::spell_assets::merge_spell_assets(&mut assets, &overlay);
                }
            }
        }
        Ok((textures, assets))
    }

    fn write_asset_sidecars(
        &self,
        config_dir: &Path,
        textures: &crate::spell_assets::TextureListFile,
        assets: &crate::spell_assets::SpellAssetsFile,
    ) -> Result<(), String> {
        let texture_path = config_dir.join(crate::spell_assets::TEXTURE_LIST_CONFIG_REL);
        if textures.is_empty() {
            let _ = std::fs::remove_file(&texture_path);
        } else {
            crate::spell_assets::write_texture_list(&texture_path, textures)?;
        }
        let assets_path = config_dir.join(crate::spell_assets::SPELL_ASSETS_CONFIG_REL);
        if assets.is_empty() {
            let _ = std::fs::remove_file(&assets_path);
        } else {
            crate::spell_assets::write_spell_assets(&assets_path, assets)?;
        }
        Ok(())
    }

    /// Planned sidecar files that flow through presets and Apply. Relative path is both the
    /// preset path and the loader config path.
    const GENERIC_SIDECARS: [&'static str; 1] = ["randomizer.json"];

    fn merge_generic_value(base: &mut serde_json::Value, overlay: &serde_json::Value) {
        if let (serde_json::Value::Object(base_obj), serde_json::Value::Object(overlay_obj)) =
            (&mut *base, overlay)
        {
            for (key, value) in overlay_obj {
                let empty = value.is_null()
                    || value.as_object().is_some_and(|object| object.is_empty())
                    || value.as_array().is_some_and(|array| array.is_empty());
                if empty {
                    base_obj.remove(key);
                } else {
                    let entry = base_obj
                        .entry(key.clone())
                        .or_insert_with(|| serde_json::Value::Object(Default::default()));
                    if entry.is_object() && value.is_object() {
                        Self::merge_generic_value(entry, value);
                    } else {
                        *entry = value.clone();
                    }
                }
            }
        } else {
            *base = overlay.clone();
        }
    }

    fn merged_generic_sidecars(&self) -> Result<BTreeMap<String, serde_json::Value>, String> {
        let mut merged: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            for path in Self::GENERIC_SIDECARS {
                if let Some(data) = self.preset_manager.get_preset_file(folder, path) {
                    if data.iter().all(|b| b.is_ascii_whitespace()) {
                        continue;
                    }
                    let overlay: serde_json::Value = serde_json::from_slice(&data)
                        .map_err(|e| format!("Invalid {} in '{}': {}", path, folder, e))?;
                    let entry = merged
                        .entry(path.to_string())
                        .or_insert_with(|| serde_json::Value::Object(Default::default()));
                    Self::merge_generic_value(entry, &overlay);
                }
            }
        }
        merged.retain(|_, value| {
            !value.is_null()
                && !value.as_object().is_some_and(|object| object.is_empty())
                && !value.as_array().is_some_and(|array| array.is_empty())
        });
        Ok(merged)
    }

    fn write_generic_sidecars(
        &self,
        config_dir: &Path,
        sidecars: &BTreeMap<String, serde_json::Value>,
    ) -> Result<(), String> {
        for path in Self::GENERIC_SIDECARS {
            let dest = config_dir.join(path);
            match sidecars.get(path) {
                Some(value) if !value.is_null() => {
                    if let Some(parent) = dest.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
                    std::fs::write(&dest, data).map_err(|e| e.to_string())?;
                }
                _ => {
                    let _ = std::fs::remove_file(&dest);
                }
            }
        }
        Ok(())
    }

    fn load_randomizer_from_preset(&mut self, folder_name: &str) {
        self.randomizer = Default::default();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, crate::randomizer::RANDOMIZER_FILE)
            && !data.iter().all(|b| b.is_ascii_whitespace())
        {
            match serde_json::from_slice(&data)
                .map_err(|error| error.to_string())
                .and_then(|value| crate::randomizer::RandomizerSettings::from_value(&value))
            {
                Ok(settings) => self.randomizer = settings,
                Err(error) => {
                    self.error_message = Some(format!("Failed to load randomizer: {error}"));
                }
            }
        }
    }

    fn save_randomizer_to_preset(&self, folder_name: &str) -> Result<(), String> {
        // A preset without a randomizer must not carry the file, or it would switch off the
        // randomizer of another enabled preset.
        if self.randomizer.is_enabled() {
            let bytes = serde_json::to_vec_pretty(&self.randomizer)
                .map_err(|e| format!("Failed to save randomizer: {e}"))?;
            self.preset_manager.save_preset_file(
                folder_name,
                crate::randomizer::RANDOMIZER_FILE,
                &bytes,
            )?;
        } else {
            let path = self
                .preset_manager
                .presets_dir()
                .join(folder_name)
                .join(crate::randomizer::RANDOMIZER_FILE);
            if path.exists() {
                std::fs::remove_file(&path)
                    .map_err(|e| format!("Failed to remove randomizer settings: {e}"))?;
            }
        }
        Ok(())
    }

    /// Write or clear the custom and randomized Salt and Sacrifice maps of the enabled presets.
    fn apply_sas2_maps(&self) -> Result<(), String> {
        let (Some(root), Some(loot)) = (&self.game_path, &self.vanilla_catalog) else {
            return Ok(());
        };
        let sidecars = self.merged_generic_sidecars()?;
        let settings = sidecars
            .get(crate::randomizer::RANDOMIZER_FILE)
            .map(crate::randomizer::RandomizerSettings::from_value)
            .transpose()?;
        crate::randomizer_sas2::write_maps(
            root,
            &crate::assets::config_root(root),
            loot,
            settings.as_ref(),
            &crate::custom_map_sas2::deployed_maps(&self.preset_manager),
        )
    }

    fn merged_creed_items(&self) -> Result<sas_parser::sidecars::CreedItemsFile, String> {
        let mut merged = sas_parser::sidecars::CreedItemsFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::CREED_ITEMS_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::CreedItemsFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::CREED_ITEMS_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_creed_items(&mut merged, &overlay);
        }
        Ok(merged)
    }

    pub(crate) fn merged_letter_scaling(&self) -> Result<sas_parser::sidecars::LetterScalingFile, String> {
        let mut merged = sas_parser::sidecars::LetterScalingFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::LETTER_SCALING_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::LetterScalingFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::LETTER_SCALING_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_letter_scaling(&mut merged, &overlay);
        }
        Ok(merged)
    }

    pub(crate) fn merged_loot_upgrades(&self) -> Result<sas_parser::sidecars::LootUpgradesFile, String> {
        let mut merged = sas_parser::sidecars::LootUpgradesFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::LOOT_UPGRADES_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::LootUpgradesFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::LOOT_UPGRADES_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_loot_upgrades(&mut merged, &overlay);
        }
        Ok(merged)
    }

    pub(crate) fn merged_globals(&self) -> Result<sas_parser::sidecars::GlobalsFile, String> {
        let mut merged = sas_parser::sidecars::GlobalsFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::GLOBALS_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::GlobalsFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::GLOBALS_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_globals(&mut merged, &overlay);
        }
        Ok(merged)
    }

    fn merged_hit_table(&self) -> Result<sas_parser::sidecars::HitTableFile, String> {
        let mut merged = sas_parser::sidecars::HitTableFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::HIT_TABLE_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::HitTableFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::HIT_TABLE_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_hit_table(&mut merged, &overlay);
        }
        Ok(merged)
    }

    pub(crate) fn merged_character_sheet(
        &self,
    ) -> Result<sas_parser::sidecars::CharacterSheetFile, String> {
        let mut merged = sas_parser::sidecars::CharacterSheetFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::CHARACTER_SHEET_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::CharacterSheetFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::CHARACTER_SHEET_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_character_sheet(&mut merged, &overlay);
        }
        Ok(merged)
    }

    pub(crate) fn merged_item_ext(&self) -> Result<sas_parser::sidecars::ItemExtFile, String> {
        let mut merged = sas_parser::sidecars::ItemExtFile::default();
        for folder in self.preset_manager.enabled_presets() {
            if folder == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(folder, crate::sidecars::ITEM_EXT_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            let overlay: sas_parser::sidecars::ItemExtFile = serde_json::from_slice(&data)
                .map_err(|e| {
                    format!(
                        "Invalid {} in '{}': {}",
                        crate::sidecars::ITEM_EXT_FILE,
                        folder,
                        e
                    )
                })?;
            crate::sidecars::merge_item_ext(&mut merged, &overlay);
        }
        Ok(merged)
    }

    fn load_spell_sidecars_from_preset(&mut self, folder_name: &str) {
        self.spell_editor.open = false;
        self.spell_editor.snapshot = None;
        self.spell_editor.snapshot_for = None;
        self.spell_editor.selected_nodes.clear();
        self.spell_editor.selected_links.clear();
        self.spell_editor.link_drag = None;
        self.spell_editor.knife = None;
        self.spell_editor.quick_connect = None;
        self.spell_editor.box_select = None;
        self.spell_editor.add_menu = None;
        self.spell_editor.buffers.clear();
        self.spell_editor.field_errors.clear();
        self.spell_editor.history.reset();
        self.spell_editor.pending_undo = false;
        self.spell_editor.pending_redo = false;
        self.spell_defs = match self
            .preset_manager
            .get_preset_file(folder_name, crate::spells::SPELL_DEFS_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice::<crate::spells::SpellDefsFile>(&data) {
                    Ok(defs) => defs,
                    Err(e) => {
                        self.error_message =
                            Some(format!("Failed to load spell definitions: {}", e));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.spell_scripts = match self
            .preset_manager
            .get_preset_file(folder_name, crate::spells::SPELL_SCRIPTS_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match crate::spells::spell_scripts_from_bytes(&data) {
                    Ok(scripts) => scripts,
                    Err(e) => {
                        self.error_message = Some(format!("Failed to load spell scripts: {}", e));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.spell_assets = match self
            .preset_manager
            .get_preset_file(folder_name, crate::spell_assets::SPELL_ASSETS_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice::<crate::spell_assets::SpellAssetsFile>(&data) {
                    Ok(assets) => assets,
                    Err(e) => {
                        self.error_message = Some(format!("Failed to load spell assets: {}", e));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.texture_list = match self
            .preset_manager
            .get_preset_file(folder_name, crate::spell_assets::TEXTURE_LIST_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice::<crate::spell_assets::TextureListFile>(&data) {
                    Ok(list) => list,
                    Err(e) => {
                        self.error_message = Some(format!("Failed to load texture list: {}", e));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
    }

    pub fn save_preset(&mut self, folder_name: &str, meta: PresetMeta) -> Result<(), String> {
        if folder_name == "Vanilla (Base)" {
            return Err(
                "The Vanilla preset is generated by the editor and cannot be saved over."
                    .to_string(),
            );
        }
        if self.active_game == Some(Game::Sas1) {
            return self.save_sas1_preset(folder_name, meta);
        }
        self.map_sas2
            .editor
            .flush_to_working()
            .map_err(|error| format!("Failed to save map edits: {error}"))?;
        let loot_delta = self.build_delta_catalog()?;
        self.preset_manager
            .save_preset_loot(folder_name, &loot_delta)?;

        // Disabled items (kept in the catalog but excluded from export). Sorted for stable output.
        let mut loot_disabled: Vec<String> = self.loot_disabled.iter().cloned().collect();
        loot_disabled.sort();
        let loot_dis_bytes = serde_json::to_vec(&loot_disabled)
            .map_err(|e| format!("Failed to serialize loot disabled: {}", e))?;
        self.preset_manager
            .save_preset_file(folder_name, "loot_disabled.json", &loot_dis_bytes)?;

        if let Some(_) = &self.working_monster_catalog {
            let monster_delta = self.build_delta_monster_catalog()?;
            self.preset_manager
                .save_preset_file(folder_name, "monsters.zms", &monster_delta)?;
            let mut monster_disabled: Vec<String> = self.monster_disabled.iter().cloned().collect();
            monster_disabled.sort();
            let monster_dis_bytes = serde_json::to_vec(&monster_disabled)
                .map_err(|e| format!("Failed to serialize monster disabled: {}", e))?;
            self.preset_manager.save_preset_file(
                folder_name,
                "monster_disabled.json",
                &monster_dis_bytes,
            )?;
        }
        let mult_bytes = serde_json::to_vec(&self.monster_field_mults)
            .map_err(|e| format!("Failed to serialize monster field multipliers: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            "monster_field_mults.json",
            &mult_bytes,
        )?;
        let magic_bytes = serde_json::to_vec(&self.magic_slot_overrides)
            .map_err(|e| format!("Failed to serialize magic overrides: {}", e))?;
        self.preset_manager
            .save_preset_file(folder_name, "magic_overrides.json", &magic_bytes)?;

        let spell_defs_bytes = serde_json::to_vec_pretty(&self.spell_defs)
            .map_err(|e| format!("Failed to serialize spell definitions: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spells::SPELL_DEFS_FILE,
            &spell_defs_bytes,
        )?;
        let spell_scripts_bytes = serde_json::to_vec_pretty(&self.spell_scripts)
            .map_err(|e| format!("Failed to serialize spell scripts: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spells::SPELL_SCRIPTS_FILE,
            &spell_scripts_bytes,
        )?;
        let spell_assets_bytes = serde_json::to_vec_pretty(&self.spell_assets)
            .map_err(|e| format!("Failed to serialize spell assets: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spell_assets::SPELL_ASSETS_FILE,
            &spell_assets_bytes,
        )?;
        let texture_list_bytes = serde_json::to_vec_pretty(&self.texture_list)
            .map_err(|e| format!("Failed to serialize texture list: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spell_assets::TEXTURE_LIST_FILE,
            &texture_list_bytes,
        )?;
        let charclass_bytes = self
            .charclasses_sas2
            .to_json_bytes()
            .map_err(|e| format!("Failed to save character classes: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            sas_parser::charclass_sas2::SAS2_CHARCLASS_FILE,
            &charclass_bytes,
        )?;

        self.save_sas2_rules(folder_name)?;
        self.save_randomizer_to_preset(folder_name)?;

        let charm_bytes = serde_json::to_vec(&self.charm_boosts)
            .map_err(|e| format!("Failed to serialize charm boosts: {}", e))?;
        self.preset_manager
            .save_preset_file(folder_name, "charm_boosts.json", &charm_bytes)?;

        let artifact_bytes = serde_json::to_vec(&self.artifact_boosts)
            .map_err(|e| format!("Failed to serialize artifact boosts: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            "artifact_boosts.json",
            &artifact_bytes,
        )?;

        let shop_bytes = serde_json::to_vec(&self.shop_additions)
            .map_err(|e| format!("Failed to serialize shop additions: {}", e))?;
        self.preset_manager
            .save_preset_file(folder_name, "shop_additions.json", &shop_bytes)?;

        // Shop edits: full dialog delta (only NPCs whose store scripts changed).
        if let Some(working) = &self.working_dialog {
            if let Some(vanilla) = &self.vanilla_dialog {
                let delta = dialog_delta(vanilla, working);
                if !delta.npcs.is_empty() {
                    let bytes = delta
                        .to_bytes()
                        .map_err(|e| format!("Failed to serialize shop edits: {}", e))?;
                    self.preset_manager
                        .save_preset_file(folder_name, "shop_edits.zdx", &bytes)?;
                } else {
                    let _ =
                        self.preset_manager
                            .save_preset_file(folder_name, "shop_edits.zdx", &[]);
                }
            }
        }

        let craft_bytes = serde_json::to_vec(&self.craft_additions)
            .map_err(|e| format!("Failed to serialize craft additions: {}", e))?;
        self.preset_manager
            .save_preset_file(folder_name, "craft_additions.json", &craft_bytes)?;

        // Magic projectile pierce selection (player/enemy particle types).
        let pierce_json = Self::pierce_json(&self.pierce_player, &self.pierce_enemy)
            .map_err(|e| format!("Failed to serialize magic pierce: {}", e))?;
        self.preset_manager.save_preset_file(
            folder_name,
            "magic_pierce.json",
            pierce_json.as_bytes(),
        )?;

        // Hazeburnt spawn pools (only saved when the tab was used, so presets that never touch the system leave the game's own pools alone).
        if !self.hazeburnt_spawns.is_empty() {
            let pools = Self::pools_to_map(&self.hazeburnt_spawns);
            let json = Self::hazeburnt_spawns_json(&pools)
                .map_err(|e| format!("Failed to serialize hazeburnt spawns: {}", e))?;
            self.preset_manager.save_preset_file(
                folder_name,
                "hazeburnt_spawns.json",
                json.as_bytes(),
            )?;
        }

        // Flush in-memory texture and animation edits into the working assets before the
        // snapshot, so .zcm and .zsx changes follow the same preset save and Manager apply flow.
        self.texture_editor
            .flush_to_working()
            .map_err(|error| format!("Failed to save texture edits: {error}"))?;
        self.anim_editor
            .flush_to_working()
            .map_err(|error| format!("Failed to save animation edits: {error}"))?;
        self.skilltree_sas2
            .flush_to_working()
            .map_err(|error| format!("Failed to save skill tree edits: {error}"))?;

        // Snapshot the working assets (textures, master.zcm, char defs, icons) into the preset.
        self.save_assets_to_preset(folder_name)?;

        self.preset_manager.save_preset_meta(folder_name, &meta)?;
        if let Some(id) = self.spell_editor.snapshot_for.clone()
            && let Some(script) = self.spell_scripts.scripts.get(&id).cloned()
        {
            self.spell_editor.snapshot = Some(script);
        }
        self.preset_manager.refresh();
        Ok(())
    }

    /// Save the currently edited preset in place.
    /// If the author/name/version changed, the folder is moved to the new GUID name (the old folder is removed) and the enabled list is updated.
    /// Returns the final folder name.
    pub fn save_preset_in_place(&mut self) -> Result<String, String> {
        let old_folder = self.edit_folder_name.clone();
        if old_folder.is_empty() {
            return Err("No preset loaded".to_string());
        }
        let meta = self.edit_meta.clone();
        let new_folder = if self.folder_override_enabled {
            self.edit_folder_name.clone()
        } else {
            guid_folder_name(&meta)
        };
        if new_folder.is_empty() {
            return Err("Folder name cannot be empty".to_string());
        }

        if new_folder != old_folder {
            // Identity changed: move the folder to the new name, replacing any preset that already occupies it.
            let old_dir = self.preset_manager.presets_dir().join(&old_folder);
            let new_dir = self.preset_manager.presets_dir().join(&new_folder);
            if new_dir.exists() {
                std::fs::remove_dir_all(&new_dir).map_err(|e| e.to_string())?;
            }
            std::fs::rename(&old_dir, &new_dir).map_err(|e| e.to_string())?;
            self.preset_manager
                .rename_enabled_preset(&old_folder, &new_folder);
        }

        self.save_preset(&new_folder, meta)?;
        self.edit_folder_name = new_folder.clone();
        Ok(new_folder)
    }

    /// Save the loaded preset if one is being edited, then apply enabled presets.
    pub fn save_and_apply_current_preset(&mut self) {
        let can_save = !self.edit_folder_name.is_empty()
            && self.edit_folder_name != "Vanilla (Base)";
        if can_save {
            if let Err(error) = self.save_preset_in_place() {
                self.error_message = Some(error);
                return;
            }
            self.error_message = None;
            self.save_feedback_time = Some(std::time::Instant::now());
        }
        self.apply_enabled_presets();
        self.apply_feedback_time = Some(std::time::Instant::now());
    }

    /// Load a Salt and Sanctuary preset into the working catalogs.
    /// SaS1 presets store full catalogs (not deltas), so loading is a direct replacement.
    fn load_sas1_preset(&mut self, folder_name: &str) {
        // Replace the working assets with this preset's snapshot.
        let working = crate::assets::working_root_for(Game::Sas1);
        let assets =
            crate::assets::preset_assets_root(&self.preset_manager.presets_dir().join(folder_name));
        crate::assets::remove_dir_if_exists(&working);
        let _ = crate::assets::copy_dir_all(&assets, &working);
        self.sas1.image_editor = Default::default();

        self.sas1.item_disabled = self
            .preset_manager
            .get_preset_file(folder_name, "loot_disabled.json")
            .and_then(|data| serde_json::from_slice::<Vec<String>>(&data).ok())
            .map(|names| names.into_iter().collect())
            .unwrap_or_default();
        let Some(data) = self.preset_manager.get_preset_loot(folder_name) else {
            self.error_message = Some("Preset loot data not found".to_string());
            return;
        };
        let loot = match Sas1LootCatalog::from_bytes(&data) {
            Ok(loot) => loot,
            Err(error) => {
                self.error_message = Some(format!("Failed to parse preset: {}", error));
                return;
            }
        };
        let monsters = self
            .preset_manager
            .get_preset_monsters(folder_name)
            .and_then(|data| Sas1MonsterCatalog::from_bytes(&data).ok())
            .or_else(|| self.sas1.vanilla_monsters.clone());
        self.sas1.loot = Some(loot);
        if let Some(monsters) = monsters {
            self.sas1.monsters = Some(monsters);
        }
        self.sas1.upgrade_rules = self
            .preset_manager
            .get_preset_file(folder_name, "upgrade_rules.json")
            .and_then(|data| {
                serde_json::from_slice::<BTreeMap<String, crate::sas1_resalinated::UpgradeRule>>(
                    &data,
                )
                .ok()
            })
            .unwrap_or_default();
        self.creed_items = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::CREED_ITEMS_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load creed items: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.letter_scaling = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::LETTER_SCALING_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load letter scaling: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.loot_upgrades = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::LOOT_UPGRADES_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load loot upgrades: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.globals = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::GLOBALS_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message = Some(format!("Failed to load globals: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.hit_table = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::HIT_TABLE_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message = Some(format!("Failed to load hit table: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.character_sheet = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::CHARACTER_SHEET_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load character sheet: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.item_ext = match self
            .preset_manager
            .get_preset_file(folder_name, crate::sidecars::ITEM_EXT_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match serde_json::from_slice(&data) {
                    Ok(file) => file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load item extensions: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        let mut dialog = self.sas1.vanilla_dialog.clone();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, "shop_edits.zdx")
        {
            if !data.is_empty()
                && let Ok(delta) = sas_parser::sas1::DialogCatalog::from_bytes(&data)
            {
                if let Some(base) = dialog.as_mut() {
                    sas_parser::sas1::dialog::merge_dialog(base, &delta);
                }
            }
        }
        self.sas1.dialog = dialog;
        self.load_spell_sidecars_from_preset(folder_name);
        self.sas1.item_selected = None;
        self.sas1.item_selected_many.clear();
        self.sas1.monster_selected = None;
        self.sas1.monster_selected_many.clear();
        self.sas1.monster_textures.clear();
        self.sas1.hitbox_preview = None;
        self.sas1.monster_texture_failed.clear();
        if let Some(preset) = self
            .preset_manager
            .installed_presets()
            .iter()
            .find(|preset| preset.folder_name == folder_name)
        {
            self.edit_meta = preset.meta.clone();
            self.edit_folder_name = preset.folder_name.clone();
            self.folder_override_enabled = preset.meta.folder_override;
        }
        self.sas1.reload_char_defs();
        self.error_message = None;
        self.map_sprites.reset();
        if let Err(error) = self.sas1.reload_sheets_from_working() {
            self.error_message = Some(error);
        }
        let skilltree_ext = match self
            .preset_manager
            .get_preset_file(folder_name, crate::skilltree::SKILLTREE_EXT_FILE)
        {
            Some(data) if !data.iter().all(|b| b.is_ascii_whitespace()) => {
                match crate::skilltree::SkillTreeExtFile::parse(&data) {
                    Ok(ext) => ext,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load skill tree extensions: {error}"));
                        Default::default()
                    }
                }
            }
            _ => Default::default(),
        };
        self.sas1.reload_skilltree(Some(skilltree_ext));
        self.projectile_rules = Default::default();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, crate::projectile_rules::PROJECTILES_FILE)
        {
            match crate::projectile_rules::ProjectilesFile::from_bytes(&data) {
                Ok(file) => self.projectile_rules.file = file,
                Err(error) => {
                    self.error_message = Some(format!("Failed to load projectiles: {error}"));
                }
            }
        }
        // The map reloads lazily from the new working assets when the Map tab opens.
        self.sas1.map_editor = crate::map_editor::MapEditor::default();
        self.load_randomizer_from_preset(folder_name);
        self.charclasses = crate::charclass::CharacterClassesFile::default();
        self.charclasses_ui = Default::default();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, crate::charclass::CHARCLASS_FILE)
        {
            if !data.iter().all(|b| b.is_ascii_whitespace()) {
                match crate::charclass::CharacterClassesFile::parse(&data) {
                    Ok(file) => self.charclasses = file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load character classes: {error}"));
                    }
                }
            }
        }
        self.active_tab = Tab::PresetInfo;
    }

    /// Save the Salt and Sanctuary working catalogs as a preset.
    /// Full catalogs are stored so a preset is also a complete restore point.
    fn save_sas1_preset(&mut self, folder_name: &str, meta: PresetMeta) -> Result<(), String> {
        let loot = self
            .sas1
            .loot
            .as_ref()
            .ok_or("No Salt and Sanctuary loot catalog loaded")?;
        let loot_bytes = loot.to_bytes().map_err(|e| e.to_string())?;
        let monsters = self
            .sas1
            .monsters
            .as_ref()
            .ok_or("No Salt and Sanctuary monster catalog loaded")?;
        let monster_bytes = monsters.to_bytes().map_err(|e| e.to_string())?;

        self.preset_manager
            .save_preset_loot(folder_name, &loot_bytes)?;
        self.preset_manager.save_preset_file(
            folder_name,
            self.preset_manager.monster_file_name(),
            &monster_bytes,
        )?;
        // Disabled items are kept in the preset so they can be re-enabled.
        let mut disabled: Vec<String> = self.sas1.item_disabled.iter().cloned().collect();
        disabled.sort();
        let disabled_bytes = serde_json::to_vec(&disabled)
            .map_err(|e| format!("Failed to save disabled items: {e}"))?;
        self.preset_manager
            .save_preset_file(folder_name, "loot_disabled.json", &disabled_bytes)?;
        let rules_bytes = serde_json::to_vec_pretty(&self.sas1.upgrade_rules)
            .map_err(|e| format!("Failed to save upgrade rules: {e}"))?;
        self.preset_manager
            .save_preset_file(folder_name, "upgrade_rules.json", &rules_bytes)?;
        let creed_bytes = serde_json::to_vec_pretty(&self.creed_items)
            .map_err(|e| format!("Failed to save creed items: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::CREED_ITEMS_FILE,
            &creed_bytes,
        )?;
        let projectile_bytes = self.projectile_rules.file.to_bytes()?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::projectile_rules::PROJECTILES_FILE,
            &projectile_bytes,
        )?;
        let letter_bytes = serde_json::to_vec_pretty(&self.letter_scaling)
            .map_err(|e| format!("Failed to save letter scaling: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::LETTER_SCALING_FILE,
            &letter_bytes,
        )?;
        let loot_upgrades_bytes = serde_json::to_vec_pretty(&self.loot_upgrades)
            .map_err(|e| format!("Failed to save loot upgrades: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::LOOT_UPGRADES_FILE,
            &loot_upgrades_bytes,
        )?;
        let globals_bytes = serde_json::to_vec_pretty(&self.globals)
            .map_err(|e| format!("Failed to save globals: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::GLOBALS_FILE,
            &globals_bytes,
        )?;
        let hit_table_bytes = serde_json::to_vec_pretty(&self.hit_table)
            .map_err(|e| format!("Failed to save hit table: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::HIT_TABLE_FILE,
            &hit_table_bytes,
        )?;
        let character_sheet_bytes = serde_json::to_vec_pretty(&self.character_sheet)
            .map_err(|e| format!("Failed to save character sheet: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::CHARACTER_SHEET_FILE,
            &character_sheet_bytes,
        )?;
        let item_ext_bytes = serde_json::to_vec_pretty(&self.item_ext)
            .map_err(|e| format!("Failed to save item extensions: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::sidecars::ITEM_EXT_FILE,
            &item_ext_bytes,
        )?;
        let spell_defs_bytes = serde_json::to_vec_pretty(&self.spell_defs)
            .map_err(|e| format!("Failed to save spell definitions: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spells::SPELL_DEFS_FILE,
            &spell_defs_bytes,
        )?;
        let spell_scripts_bytes = serde_json::to_vec_pretty(&self.spell_scripts)
            .map_err(|e| format!("Failed to save spell scripts: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spells::SPELL_SCRIPTS_FILE,
            &spell_scripts_bytes,
        )?;
        let spell_assets_bytes = serde_json::to_vec_pretty(&self.spell_assets)
            .map_err(|e| format!("Failed to save spell assets: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spell_assets::SPELL_ASSETS_FILE,
            &spell_assets_bytes,
        )?;
        let texture_list_bytes = serde_json::to_vec_pretty(&self.texture_list)
            .map_err(|e| format!("Failed to save texture list: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::spell_assets::TEXTURE_LIST_FILE,
            &texture_list_bytes,
        )?;
        let charclass_bytes = self
            .charclasses
            .to_json_bytes()
            .map_err(|e| format!("Failed to save character classes: {e}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::charclass::CHARCLASS_FILE,
            &charclass_bytes,
        )?;

        self.save_randomizer_to_preset(folder_name)?;

        // Only changed dialog nodes are stored, so the rest follows the game.
        if let (Some(vanilla), Some(working)) = (&self.sas1.vanilla_dialog, &self.sas1.dialog) {
            let delta = sas_parser::sas1::dialog::dialog_delta(vanilla, working);
            let bytes = delta.to_bytes().map_err(|e| e.to_string())?;
            self.preset_manager
                .save_preset_file(folder_name, "shop_edits.zdx", &bytes)?;
        }
        // Flush in-memory texture and animation edits into the working assets before the
        // snapshot, so .zcm and .zsx changes follow the same preset save and Manager apply flow.
        self.sas1
            .flush_sheets_to_working()
            .map_err(|error| format!("Failed to save texture edits: {error}"))?;
        self.sas1
            .flush_char_def_to_working()
            .map_err(|error| format!("Failed to save animation edits: {error}"))?;
        self.sas1
            .flush_skilltree_to_working()
            .map_err(|error| format!("Failed to save skill tree edits: {error}"))?;
        self.sas1
            .map_editor
            .flush_to_working()
            .map_err(|error| format!("Failed to save map edits: {error}"))?;
        let skilltree_ext_bytes = self
            .sas1
            .skilltree
            .ext
            .to_json_bytes()
            .map_err(|error| format!("Failed to save skill tree extensions: {error}"))?;
        self.preset_manager.save_preset_file(
            folder_name,
            crate::skilltree::SKILLTREE_EXT_FILE,
            &skilltree_ext_bytes,
        )?;

        // Snapshot the SaS1 working assets (custom icons and any future overrides) into the preset.
        let working = crate::assets::working_root_for(Game::Sas1);
        let assets =
            crate::assets::preset_assets_root(&self.preset_manager.presets_dir().join(folder_name));
        crate::assets::remove_dir_if_exists(&assets);
        crate::assets::copy_dir_all(&working, &assets)
            .map_err(|e| format!("Failed to copy assets into preset: {}", e))?;

        self.preset_manager.save_preset_meta(folder_name, &meta)?;
        if let Some(id) = self.spell_editor.snapshot_for.clone()
            && let Some(script) = self.spell_scripts.scripts.get(&id).cloned()
        {
            self.spell_editor.snapshot = Some(script);
        }
        self.preset_manager.refresh();
        Ok(())
    }

    /// Merge the enabled Salt and Sanctuary presets onto the vanilla catalogs and write them to
    /// the SaS1Resalter override folder. Game data files are never replaced.
    fn apply_sas1_presets(&mut self) {
        self.error_message = None;
        let Some(mut merged_loot) = self.sas1.vanilla_loot.clone() else {
            self.error_message = Some("No vanilla Salt and Sanctuary loot catalog".to_string());
            return;
        };
        let Some(mut merged_monsters) = self.sas1.vanilla_monsters.clone() else {
            self.error_message = Some("No vanilla Salt and Sanctuary monster catalog".to_string());
            return;
        };
        let mut merged_dialog = self.sas1.vanilla_dialog.clone();
        let mut merged_rules: BTreeMap<String, crate::sas1_resalinated::UpgradeRule> =
            BTreeMap::new();

        let enabled: Vec<String> = self.preset_manager.enabled_presets().to_vec();
        for folder_name in enabled {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self.preset_manager.get_preset_loot(&folder_name) {
                match Sas1LootCatalog::from_bytes(&data) {
                    Ok(preset) => crate::sas1_resalinated::merge_loot(&mut merged_loot, &preset),
                    Err(error) => {
                        self.error_message = Some(format!(
                            "Failed to parse preset '{}': {}",
                            folder_name, error
                        ));
                    }
                }
            }
            if let Some(data) = self.preset_manager.get_preset_monsters(&folder_name) {
                match Sas1MonsterCatalog::from_bytes(&data) {
                    Ok(preset) => {
                        crate::sas1_resalinated::merge_monsters(&mut merged_monsters, &preset);
                    }
                    Err(error) => {
                        self.error_message = Some(format!(
                            "Failed to parse monster preset '{}': {}",
                            folder_name, error
                        ));
                    }
                }
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(&folder_name, "upgrade_rules.json")
            {
                match serde_json::from_slice::<BTreeMap<String, crate::sas1_resalinated::UpgradeRule>>(
                    &data,
                ) {
                    Ok(rules) => {
                        for (item, rule) in rules {
                            merged_rules.insert(item, rule);
                        }
                    }
                    Err(error) => {
                        self.error_message = Some(format!(
                            "Failed to parse upgrade rules from '{}': {}",
                            folder_name, error
                        ));
                    }
                }
            }
            if let Some(data) = self
                .preset_manager
                .get_preset_file(&folder_name, "shop_edits.zdx")
            {
                if !data.is_empty()
                    && let Ok(delta) = sas_parser::sas1::DialogCatalog::from_bytes(&data)
                {
                    if let Some(base) = merged_dialog.as_mut() {
                        sas_parser::sas1::dialog::merge_dialog(base, &delta);
                    }
                }
            }
        }

        // Disabled items come from the enabled presets, not from whichever preset is open in the editor.
        let disabled = self.collect_loot_disabled();
        self.sas1.item_disabled = disabled.clone();
        if !disabled.is_empty() {
            for category in &mut merged_loot.categories {
                category.items.retain(|item| !disabled.contains(&item.name));
            }
        }
        if let Err(error) = self.sas1.write_catalogs(&merged_loot, &merged_monsters) {
            self.error_message = Some(error);
            return;
        }
        if let Some(dialog) = &merged_dialog
            && let Err(error) = self.sas1.write_dialog(dialog)
        {
            self.error_message = Some(error);
            return;
        }
        let merged_creed_items = match self.merged_creed_items() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge creed items: {error}"));
                Default::default()
            }
        };
        let merged_letter_scaling = match self.merged_letter_scaling() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge letter scaling: {error}"));
                Default::default()
            }
        };
        let merged_loot_upgrades = match self.merged_loot_upgrades() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge loot upgrades: {error}"));
                Default::default()
            }
        };
        let merged_globals = match self.merged_globals() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge globals: {error}"));
                Default::default()
            }
        };
        let merged_hit_table = match self.merged_hit_table() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge hit table: {error}"));
                Default::default()
            }
        };
        let merged_character_sheet = match self.merged_character_sheet() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge character sheet: {error}"));
                Default::default()
            }
        };
        let merged_item_ext = match self.merged_item_ext() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge item extensions: {error}"));
                Default::default()
            }
        };
        let merged_projectiles = match self.merged_projectiles() {
            Ok(file) => file,
            Err(error) => {
                self.error_message = Some(format!("Failed to merge projectiles: {error}"));
                Default::default()
            }
        };
        let mut validation_rules = merged_rules.clone();
        let mut upgrade_warnings = crate::sas1_resalinated::expand_loot_upgrade_groups(
            &merged_loot,
            &merged_loot_upgrades,
            &mut validation_rules,
        );
        if let Some(root) = self.sas1.root.clone() {
            match crate::sas1_resalinated::write_upgrade_rules_file(
                &root,
                &merged_loot,
                &merged_rules,
            ) {
                Ok(mut warnings) => {
                    upgrade_warnings.append(&mut warnings);
                    if !upgrade_warnings.is_empty() {
                        let message = format!(
                            "Upgrade rules skipped: {}",
                            upgrade_warnings.join("; ")
                        );
                        self.error_message = Some(match self.error_message.take() {
                            Some(existing) => format!("{existing}\n{message}"),
                            None => message,
                        });
                    }
                }
                Err(error) => {
                    self.error_message = Some(format!("Failed to write upgrade rules: {error}"));
                    return;
                }
            }
            let config_dir = crate::sas1_resalinated::loader_root(&root);
            if let Err(error) =
                crate::sidecars::write_creed_items(&config_dir, &merged_creed_items)
            {
                self.error_message = Some(format!("Failed to write creed items: {error}"));
                return;
            }
            if let Err(error) =
                crate::sidecars::write_letter_scaling(&config_dir, &merged_letter_scaling)
            {
                self.error_message = Some(format!("Failed to write letter scaling: {error}"));
                return;
            }
            if let Err(error) =
                crate::sidecars::write_loot_upgrades(&config_dir, &merged_loot_upgrades)
            {
                self.error_message = Some(format!("Failed to write loot upgrades: {error}"));
                return;
            }
            if let Err(error) = crate::sidecars::write_globals(&config_dir, &merged_globals) {
                self.error_message = Some(format!("Failed to write globals: {error}"));
                return;
            }
            if let Err(error) = crate::sidecars::write_hit_table(&config_dir, &merged_hit_table) {
                self.error_message = Some(format!("Failed to write hit table: {error}"));
                return;
            }
            if let Err(error) =
                crate::sidecars::write_character_sheet(&config_dir, &merged_character_sheet)
            {
                self.error_message = Some(format!("Failed to write character sheet: {error}"));
                return;
            }
            if let Err(error) = crate::sidecars::write_item_ext(&config_dir, &merged_item_ext) {
                self.error_message = Some(format!("Failed to write item extensions: {error}"));
                return;
            }
            if let Err(error) = crate::projectile_rules::write(&config_dir, &merged_projectiles) {
                self.error_message = Some(format!("Failed to write projectiles: {error}"));
                return;
            }
        } else if !upgrade_warnings.is_empty() {
            let message = format!("Upgrade rules skipped: {}", upgrade_warnings.join("; "));
            self.error_message = Some(match self.error_message.take() {
                Some(existing) => format!("{existing}\n{message}"),
                None => message,
            });
        }
        self.sas1.upgrade_rules = merged_rules;
        self.creed_items = merged_creed_items;
        self.letter_scaling = merged_letter_scaling;
        self.loot_upgrades = merged_loot_upgrades;
        self.globals = merged_globals;
        self.hit_table = merged_hit_table;
        self.character_sheet = merged_character_sheet;
        self.item_ext = merged_item_ext;
        self.projectile_rules.file = merged_projectiles;

        // Texture cell metadata and pixel overrides follow the enabled-preset merge too.
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            crate::assets::remove_dir_if_exists(&loader.join("texturesheet"));
            crate::assets::remove_dir_if_exists(&loader.join("textures"));
            let presets_dir = self.preset_manager.presets_dir().to_path_buf();
            for folder_name in self.preset_manager.enabled_presets() {
                if folder_name == "Vanilla (Base)" {
                    continue;
                }
                let assets = crate::assets::preset_assets_root(&presets_dir.join(folder_name));
                let _ =
                    crate::assets::copy_dir_all(&assets.join("textures"), &loader.join("textures"));
            }
            if let Err(error) = self.merge_sas1_sheets(&root, &loader) {
                self.error_message = Some(format!("Failed to merge texture sheets: {error}"));
            }
        }

        // Character definitions follow the same enabled-preset merge as the other assets.
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            let char_dir = loader.join("character");
            crate::assets::remove_dir_if_exists(&char_dir);
            let presets_dir = self.preset_manager.presets_dir().to_path_buf();
            for folder_name in self.preset_manager.enabled_presets() {
                if folder_name == "Vanilla (Base)" {
                    continue;
                }
                let assets = crate::assets::preset_assets_root(&presets_dir.join(folder_name));
                let _ = crate::assets::copy_dir_all(&assets.join("character"), &char_dir);
            }
        }

        // Skill tree binaries and extensions follow the same enabled-preset merge and deploy
        // under the loader override root. Game files are never touched.
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            let skill_dir = loader.join("skilltree");
            crate::assets::remove_dir_if_exists(&skill_dir);
            let presets_dir = self.preset_manager.presets_dir().to_path_buf();
            for folder_name in self.preset_manager.enabled_presets() {
                if folder_name == "Vanilla (Base)" {
                    continue;
                }
                let assets = crate::assets::preset_assets_root(&presets_dir.join(folder_name));
                let _ = crate::assets::copy_dir_all(&assets.join("skilltree"), &skill_dir);
            }
        }
        // Maps deploy as whole files under map/data/<variant>/; a later preset replaces an
        // earlier one.
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            let map_dir = loader.join("map");
            crate::assets::remove_dir_if_exists(&map_dir);
            let presets_dir = self.preset_manager.presets_dir().to_path_buf();
            for folder_name in self.preset_manager.enabled_presets() {
                if folder_name == "Vanilla (Base)" {
                    continue;
                }
                let assets = crate::assets::preset_assets_root(&presets_dir.join(folder_name));
                let _ = crate::assets::copy_dir_all(&assets.join("map"), &map_dir);
            }
        }
        let mut merged_skilltree_ext = crate::skilltree::SkillTreeExtFile::default();
        for folder_name in self.preset_manager.enabled_presets().to_vec() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(&folder_name, crate::skilltree::SKILLTREE_EXT_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            match crate::skilltree::SkillTreeExtFile::parse(&data) {
                Ok(overlay) => crate::skilltree::merge_skilltree_ext(
                    &mut merged_skilltree_ext,
                    &overlay,
                ),
                Err(error) => {
                    self.error_message = Some(format!(
                        "Failed to parse skilltree_ext.json from '{}': {}",
                        folder_name, error
                    ));
                }
            }
        }
        merged_skilltree_ext.prune_empty();
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            let path = loader.join(crate::skilltree::SKILLTREE_EXT_FILE);
            if merged_skilltree_ext.is_empty() {
                let _ = std::fs::remove_file(&path);
            } else {
                match merged_skilltree_ext.to_json_bytes() {
                    Ok(bytes) => {
                        if let Err(error) = std::fs::create_dir_all(&loader) {
                            self.error_message = Some(format!(
                                "Failed to create loader config folder: {error}"
                            ));
                        } else if let Err(error) = std::fs::write(&path, bytes) {
                            self.error_message = Some(format!(
                                "Failed to write skilltree_ext.json: {error}"
                            ));
                        }
                    }
                    Err(error) => self.error_message = Some(error),
                }
            }
        }

        // Composite the custom icon atlas from the enabled presets and the current working icons.
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            let merged_icons = loader.join("icons_merged");
            crate::assets::remove_dir_if_exists(&merged_icons);
            let _ = std::fs::create_dir_all(&merged_icons);
            for folder_name in self.preset_manager.enabled_presets() {
                if folder_name == "Vanilla (Base)" {
                    continue;
                }
                let icons = crate::assets::preset_assets_root(
                    &self.preset_manager.presets_dir().join(folder_name),
                )
                .join(crate::assets::ICONS_DIR);
                let _ = crate::assets::copy_dir_all(&icons, &merged_icons);
            }
            let working_icons =
                crate::assets::working_root_for(Game::Sas1).join(crate::assets::ICONS_DIR);
            let _ = crate::assets::copy_dir_all(&working_icons, &merged_icons);
            let atlas = loader.join("textures/custom_items.png");
            if let Err(error) = crate::image_editor::build_custom_atlas(&merged_icons, &atlas) {
                self.error_message = Some(error);
            }
            crate::assets::remove_dir_if_exists(&merged_icons);
        }

        match self.merged_spell_sidecars() {
            Ok((defs, scripts)) => {
                if let Some(root) = self.sas1.root.clone() {
                    let config_dir = crate::sas1_resalinated::loader_root(&root);
                    if let Err(error) = self.write_spell_sidecars(&config_dir, &defs, &scripts) {
                        self.error_message = Some(format!(
                            "Failed to write spell sidecars: {error}"
                        ));
                    }
                }
                self.spell_defs = defs;
                self.spell_scripts = scripts;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge spell sidecars: {error}"));
            }
        }

        match self.merged_asset_sidecars() {
            Ok((textures, assets)) => {
                if let Some(root) = self.sas1.root.clone() {
                    let config_dir = crate::sas1_resalinated::loader_root(&root);
                    if let Err(error) = self.write_asset_sidecars(&config_dir, &textures, &assets) {
                        self.error_message = Some(format!("Failed to write spell assets: {error}"));
                    }
                }
                self.texture_list = textures;
                self.spell_assets = assets;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge spell assets: {error}"));
            }
        }

        match self.merged_generic_sidecars() {
            Ok(sidecars) => {
                if let Some(root) = self.sas1.root.clone() {
                    let config_dir = crate::sas1_resalinated::loader_root(&root);
                    if let Err(error) = self.write_generic_sidecars(&config_dir, &sidecars) {
                        self.error_message = Some(format!("Failed to write sidecars: {error}"));
                    }
                    // Runs after the preset maps and sheets are deployed, they are its input.
                    if let Some(value) = sidecars.get(crate::randomizer::RANDOMIZER_FILE)
                        && let Err(error) = crate::randomizer::RandomizerSettings::from_value(value)
                            .and_then(|settings| {
                                crate::randomizer::write_randomized_maps(
                                    &root,
                                    &config_dir,
                                    &merged_loot,
                                    &merged_monsters,
                                    &settings,
                                )
                            })
                    {
                        self.error_message = Some(format!("Failed to randomize: {error}"));
                    }
                }
            }
            Err(error) => self.error_message = Some(format!("Failed to merge sidecars: {error}")),
        }

        let mut merged_charclasses = crate::charclass::CharacterClassesFile::default();
        for folder_name in self.preset_manager.enabled_presets().to_vec() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(&folder_name, crate::charclass::CHARCLASS_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            match crate::charclass::CharacterClassesFile::parse(&data) {
                Ok(overlay) => crate::charclass::merge_charclasses(
                    &mut merged_charclasses,
                    &overlay,
                ),
                Err(error) => {
                    self.error_message = Some(format!(
                        "Failed to parse {} from '{}': {}",
                        crate::charclass::CHARCLASS_FILE,
                        folder_name,
                        error
                    ));
                }
            }
        }
        merged_charclasses.prune_empty();
        if let Some(root) = self.sas1.root.clone() {
            let loader = crate::sas1_resalinated::loader_root(&root);
            let path = loader.join(crate::charclass::CHARCLASS_FILE);
            if merged_charclasses.classes.is_empty() && merged_charclasses.custom_classes.is_empty() {
                let _ = std::fs::remove_file(&path);
            } else {
                match merged_charclasses.to_json_bytes() {
                    Ok(bytes) => {
                        if let Some(parent) = path.parent() {
                            if let Err(error) = std::fs::create_dir_all(parent) {
                                self.error_message = Some(format!(
                                    "Failed to create character class folder: {error}"
                                ));
                            } else if let Err(error) = std::fs::write(&path, bytes) {
                                self.error_message = Some(format!(
                                    "Failed to write character classes: {error}"
                                ));
                            }
                        }
                    }
                    Err(error) => self.error_message = Some(error),
                }
            }
        }
        self.charclasses = merged_charclasses;

        self.sas1.loot = Some(merged_loot);
        self.sas1.monsters = Some(merged_monsters);
        self.sas1.item_selected = None;
        self.sas1.item_selected_many.clear();
        self.sas1.monster_selected = None;
        self.sas1.monster_selected_many.clear();
        self.sas1.monster_textures.clear();
        self.sas1.hitbox_preview = None;
        self.sas1.monster_texture_failed.clear();
    }

    pub(crate) fn apply_enabled_presets(&mut self) {
        if self.active_game == Some(Game::Sas1) {
            self.apply_sas1_presets();
            return;
        }
        // Loot: working view keeps the full merge (disabled items stay, re-enableable)
        // The exported loot.zls has disabled items removed so the game does not load them.
        match self.merge_enabled_presets() {
            Ok(merged_loot) => match LootCatalog::load_from_bytes(&merged_loot) {
                Ok(full) => {
                    let disabled = self.collect_loot_disabled();
                    self.loot_disabled = disabled.clone();
                    if let Some(gp) = &self.game_path {
                        let dest = gp.join("BepInEx/config/amione.SaS2Resalter/loot.zls");
                        match loot_bytes_excluding(&full, &disabled) {
                            Ok(bytes) => {
                                if let Err(e) = std::fs::create_dir_all(dest.parent().unwrap()) {
                                    self.error_message =
                                        Some(format!("Failed to create directory: {}", e));
                                } else if let Err(e) = std::fs::write(&dest, &bytes) {
                                    self.error_message =
                                        Some(format!("Failed to write loot.zls: {}", e));
                                } else {
                                    self.error_message = None;
                                }
                            }
                            Err(e) => self.error_message = Some(e),
                        }
                    }
                    self.working_catalog = Some(full);
                }
                Err(_) => self.error_message = Some("Failed to parse merged loot.zls".to_string()),
            },
            Err(e) => self.error_message = Some(e),
        }

        // Monsters: same model as loot.
        match self.merge_enabled_monster_presets() {
            Ok(merged_monsters) => match MonsterCatalog::load_from_bytes(&merged_monsters) {
                Ok(full) => {
                    let disabled = self.collect_monster_disabled();
                    self.monster_disabled = disabled.clone();
                    if let Some(gp) = &self.game_path {
                        let dest = gp.join("BepInEx/config/amione.SaS2Resalter/monsters.zms");
                        match monster_bytes_excluding(&full, &disabled) {
                            Ok(bytes) => {
                                if let Err(e) = std::fs::create_dir_all(dest.parent().unwrap()) {
                                    self.error_message =
                                        Some(format!("Failed to create directory: {}", e));
                                } else if let Err(e) = std::fs::write(&dest, &bytes) {
                                    self.error_message =
                                        Some(format!("Failed to write monsters.zms: {}", e));
                                } else {
                                    self.error_message = None;
                                }
                            }
                            Err(e) => self.error_message = Some(e),
                        }
                    }
                    self.working_monster_catalog = Some(full);
                }
                Err(_) => {
                    self.error_message = Some("Failed to parse merged monsters.zms".to_string())
                }
            },
            Err(e) => self.error_message = Some(e),
        }

        // Write magic_damage.json, magic_cost.json and magic_cooldown.json (per-weapon, per-slot).
        match self.merged_magic_overrides() {
            Ok(merged) => {
                if let Some(gp) = self.game_path.clone() {
                    let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
                    if let Err(e) = std::fs::create_dir_all(&config_dir) {
                        self.error_message = Some(format!("Failed to create config dir: {}", e));
                    } else {
                        for (file, select) in [
                            (
                                "magic_damage.json",
                                &(|o: &MagicSlotOverrides| o.damage)
                                    as &dyn Fn(&MagicSlotOverrides) -> f32,
                            ),
                            ("magic_cost.json", &(|o: &MagicSlotOverrides| o.cost)),
                            (
                                "magic_cooldown.json",
                                &(|o: &MagicSlotOverrides| o.cooldown),
                            ),
                        ] {
                            match Self::magic_slot_json(&merged, select) {
                                Ok(json) => {
                                    if let Err(e) = std::fs::write(config_dir.join(file), json) {
                                        self.error_message =
                                            Some(format!("Failed to write {}: {}", file, e));
                                    }
                                }
                                Err(e) => self.error_message = Some(e),
                            }
                        }
                    }
                }
            }
            Err(e) => self.error_message = Some(e),
        }

        // Write spell_defs.json and spell_scripts.json merged from the enabled presets.
        match self.merged_spell_sidecars() {
            Ok((defs, scripts)) => {
                if let Some(gp) = self.game_path.clone() {
                    let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
                    if let Err(error) = self.write_spell_sidecars(&config_dir, &defs, &scripts) {
                        self.error_message = Some(format!(
                            "Failed to write spell sidecars: {error}"
                        ));
                    }
                }
                self.spell_defs = defs;
                self.spell_scripts = scripts;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge spell sidecars: {error}"));
            }
        }

        match self.merged_asset_sidecars() {
            Ok((textures, assets)) => {
                if let Some(gp) = self.game_path.clone() {
                    let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
                    if let Err(error) = self.write_asset_sidecars(&config_dir, &textures, &assets) {
                        self.error_message = Some(format!("Failed to write spell assets: {error}"));
                    }
                }
                self.texture_list = textures;
                self.spell_assets = assets;
            }
            Err(error) => {
                self.error_message = Some(format!("Failed to merge spell assets: {error}"));
            }
        }

        match self.merged_generic_sidecars() {
            Ok(sidecars) => {
                if let Some(gp) = self.game_path.clone() {
                    let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
                    if let Err(error) = self.write_generic_sidecars(&config_dir, &sidecars) {
                        self.error_message = Some(format!("Failed to write sidecars: {error}"));
                    }
                }
            }
            Err(error) => self.error_message = Some(format!("Failed to merge sidecars: {error}")),
        }

        let mut merged_charclasses = sas_parser::charclass_sas2::Sas2CharacterClassesFile::default();
        for folder_name in self.preset_manager.enabled_presets().to_vec() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            let Some(data) = self
                .preset_manager
                .get_preset_file(&folder_name, sas_parser::charclass_sas2::SAS2_CHARCLASS_FILE)
            else {
                continue;
            };
            if data.iter().all(|b| b.is_ascii_whitespace()) {
                continue;
            }
            match sas_parser::charclass_sas2::Sas2CharacterClassesFile::parse(&data) {
                Ok(overlay) => sas_parser::charclass_sas2::merge_sas2_charclasses(
                    &mut merged_charclasses,
                    &overlay,
                ),
                Err(error) => {
                    self.error_message = Some(format!(
                        "Failed to parse {} from '{}': {}",
                        sas_parser::charclass_sas2::SAS2_CHARCLASS_FILE,
                        folder_name,
                        error
                    ));
                }
            }
        }
        merged_charclasses.prune_empty();
        if let Some(gp) = self.game_path.clone() {
            let path = gp
                .join("BepInEx/config/amione.SaS2Resalter")
                .join(sas_parser::charclass_sas2::SAS2_CHARCLASS_FILE);
            if merged_charclasses.classes.is_empty() && merged_charclasses.custom_classes.is_empty() {
                let _ = std::fs::remove_file(&path);
            } else {
                match merged_charclasses.to_json_bytes() {
                    Ok(bytes) => {
                        if let Some(parent) = path.parent() {
                            if let Err(error) = std::fs::create_dir_all(parent) {
                                self.error_message = Some(format!(
                                    "Failed to create character class folder: {error}"
                                ));
                            } else if let Err(error) = std::fs::write(&path, bytes) {
                                self.error_message = Some(format!(
                                    "Failed to write character classes: {error}"
                                ));
                            }
                        }
                    }
                    Err(error) => self.error_message = Some(error),
                }
            }
        }
        self.charclasses_sas2 = merged_charclasses;
        self.apply_sas2_rules();

        // Write monster_field_mults.json (per-monster, per-field multipliers).
        // The in-memory edits (Monsters tab) are layered on top of the preset files so "Apply Now" reflects unsaved edits, matching how the other tabs behave.
        let mut merged_mults = match self.merged_monster_field_mults() {
            Ok(m) => m,
            Err(e) => {
                self.error_message = Some(e);
                HashMap::new()
            }
        };
        for (monster, fields) in &self.monster_field_mults {
            let entry = merged_mults.entry(monster.clone()).or_default();
            for (field_id, mul) in fields {
                entry.insert(*field_id, *mul);
            }
        }
        if let Some(gp) = &self.game_path {
            let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
            if let Err(e) = std::fs::create_dir_all(&config_dir) {
                self.error_message = Some(format!("Failed to create config dir: {}", e));
            } else {
                match serde_json::to_string_pretty(&merged_mults) {
                    Ok(json) => {
                        if let Err(e) =
                            std::fs::write(config_dir.join("monster_field_mults.json"), json)
                        {
                            self.error_message =
                                Some(format!("Failed to write monster_field_mults.json: {}", e));
                        }
                    }
                    Err(e) => self.error_message = Some(e.to_string()),
                }
            }
        }

        // Write shop_additions.txt and craft_additions.txt (one "item" or "flag:item" per line).
        let shop_text = self.merged_additions_text("shop_additions.json");
        let craft_text = self.merged_additions_text("craft_additions.json");
        if let Some(gp) = &self.game_path {
            let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
            if let Err(e) = std::fs::create_dir_all(&config_dir) {
                self.error_message = Some(format!("Failed to create config dir: {}", e));
            } else {
                if let Err(e) = std::fs::write(config_dir.join("shop_additions.txt"), shop_text) {
                    self.error_message = Some(format!("Failed to write shop_additions.txt: {}", e));
                }
                if let Err(e) = std::fs::write(config_dir.join("craft_additions.txt"), craft_text) {
                    self.error_message =
                        Some(format!("Failed to write craft_additions.txt: {}", e));
                }
            }
        }

        // Write charm_boosts.json (per-flag talisman boost magnitudes).
        // The in-memory edits (Talisman Boosts tab) are layered on top of the preset files so "Apply Now" reflects unsaved edits, matching how the other tabs behave.
        let mut merged_charm = match self.merged_charm_boosts() {
            Ok(m) => m,
            Err(e) => {
                self.error_message = Some(e);
                HashMap::new()
            }
        };
        for (flag, range) in &self.charm_boosts {
            merged_charm.insert(*flag, range.clone());
        }
        if let Some(gp) = &self.game_path {
            let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
            if let Err(e) = std::fs::create_dir_all(&config_dir) {
                self.error_message = Some(format!("Failed to create config dir: {}", e));
            } else {
                match serde_json::to_string_pretty(&merged_charm) {
                    Ok(json) => {
                        if let Err(e) = std::fs::write(config_dir.join("charm_boosts.json"), json) {
                            self.error_message =
                                Some(format!("Failed to write charm_boosts.json: {}", e));
                        }
                    }
                    Err(e) => self.error_message = Some(e.to_string()),
                }
            }
        }

        // Write artifact_boosts.json (per-field artifact roll ranges).
        // The in-memory edits (Artifacts tab) are layered on top of the preset files so "Apply Now" reflects unsaved edits, matching how the other tabs behave.
        let mut merged_artifact = match self.merged_artifact_boosts() {
            Ok(m) => m,
            Err(e) => {
                self.error_message = Some(e);
                HashMap::new()
            }
        };
        for (field, range) in &self.artifact_boosts {
            merged_artifact.insert(*field, range.clone());
        }
        if let Some(gp) = &self.game_path {
            let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
            if let Err(e) = std::fs::create_dir_all(&config_dir) {
                self.error_message = Some(format!("Failed to create config dir: {}", e));
            } else {
                match serde_json::to_string_pretty(&merged_artifact) {
                    Ok(json) => {
                        if let Err(e) =
                            std::fs::write(config_dir.join("artifact_boosts.json"), json)
                        {
                            self.error_message =
                                Some(format!("Failed to write artifact_boosts.json: {}", e));
                        }
                    }
                    Err(e) => self.error_message = Some(e.to_string()),
                }
            }
        }

        // Write magic_pierce.json (per-item player projectiles and per-type enemy projectiles that pass through enemies). Same preset sidecar and merge flow as magic_overrides.json.
        let (pierce_player, pierce_enemy) = self.merged_pierce();
        if let Some(gp) = &self.game_path {
            let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
            if let Err(e) = std::fs::create_dir_all(&config_dir) {
                self.error_message = Some(format!("Failed to create config dir: {}", e));
            } else {
                match Self::pierce_json(&pierce_player, &pierce_enemy) {
                    Ok(json) => {
                        if let Err(e) = std::fs::write(config_dir.join("magic_pierce.json"), json) {
                            self.error_message =
                                Some(format!("Failed to write magic_pierce.json: {}", e));
                        }
                    }
                    Err(e) => self.error_message = Some(e),
                }
            }
        }

        // Write hazeburnt_spawns.json (per-area hazeburnt spawn pools).
        // Always written so a config from an earlier apply cannot linger:
        // an empty object means "no preset configures this", which the loader treats as the vanilla pools.
        {
            let merged = self.merged_hazeburnt_spawns();
            let json = if merged.is_empty() {
                Ok("{}".to_string())
            } else {
                Self::hazeburnt_spawns_json(&merged)
            };
            if let Some(gp) = &self.game_path {
                let config_dir = gp.join("BepInEx/config/amione.SaS2Resalter");
                if let Err(e) = std::fs::create_dir_all(&config_dir) {
                    self.error_message = Some(format!("Failed to create config dir: {}", e));
                } else {
                    match json {
                        Ok(json) => {
                            if let Err(e) =
                                std::fs::write(config_dir.join("hazeburnt_spawns.json"), json)
                            {
                                self.error_message =
                                    Some(format!("Failed to write hazeburnt_spawns.json: {}", e));
                            }
                        }
                        Err(e) => self.error_message = Some(e),
                    }
                }
            }
        }

        // Write the merged dialog catalog (merchant shop scripts) as an override,
        // but only when some preset actually changed a store script.
        match merge_dialog_edits(self) {
            Ok(merged_dialog) => {
                let changed = self
                    .vanilla_dialog
                    .as_ref()
                    .map(|v| !dialog_delta(v, &merged_dialog).npcs.is_empty())
                    .unwrap_or(false);
                if changed {
                    if let Some(gp) = &self.game_path {
                        let dest =
                            gp.join("BepInEx/config/amione.SaS2Resalter/Dialog/data/dialog.zdx");
                        match merged_dialog.to_bytes() {
                            Ok(bytes) => {
                                if let Err(e) = std::fs::create_dir_all(dest.parent().unwrap()) {
                                    self.error_message =
                                        Some(format!("Failed to create dialog dir: {}", e));
                                } else if let Err(e) = std::fs::write(&dest, &bytes) {
                                    self.error_message =
                                        Some(format!("Failed to write dialog.zdx: {}", e));
                                }
                            }
                            Err(e) => {
                                self.error_message =
                                    Some(format!("Failed to serialize dialog: {}", e))
                            }
                        }
                    }
                }
                self.working_dialog = Some(merged_dialog);
            }
            Err(e) => self.error_message = Some(e),
        }

        // Merge binary assets (textures, master.zcm, char defs, custom icons) into the config.
        self.merge_assets_to_config();

        if let Err(error) = self.apply_sas2_maps() {
            self.error_message = Some(format!("Failed to write maps: {error}"));
        }
    }

    /// Merge per-item additions (shop or craft) from all enabled presets into the loader's line format.
    /// Each entry is "item" or "flag:item".
    /// Later presets override an item's flag.
    fn merged_additions_text(&self, sidecar: &str) -> String {
        let mut merged: HashMap<String, String> = HashMap::new();
        for folder_name in self.preset_manager.enabled_presets() {
            if folder_name == "Vanilla (Base)" {
                continue;
            }
            if let Some(data) = self.preset_manager.get_preset_file(folder_name, sidecar) {
                if let Ok(map) = serde_json::from_slice::<HashMap<String, String>>(&data) {
                    for (item, flag) in map {
                        merged.insert(item, flag);
                    }
                }
            }
        }

        let mut lines: Vec<String> = merged
            .into_iter()
            .map(|(item, flag)| {
                let flag = flag.trim();
                if flag.is_empty() {
                    item
                } else {
                    format!("{}:{}", flag, item)
                }
            })
            .collect();
        lines.sort();
        lines.join("\n")
    }

    /// Load a preset folder into the working catalog by merging it on top of vanilla.
    /// This keeps all vanilla items and only changes the ones the preset modifies.
    pub fn load_preset(&mut self, folder_name: &str) {
        if self.active_game == Some(Game::Sas1) {
            self.load_sas1_preset(folder_name);
            return;
        }
        // Sync the working-assets folder to this preset's assets (resets the asset editors).
        self.load_assets_from_preset(folder_name);

        if let Some(data) = self.preset_manager.get_preset_loot(folder_name) {
            match LootCatalog::load_from_bytes(&data) {
                Ok(preset_cat) => {
                    // Start with a copy of the vanilla catalog
                    let vanilla = match &self.vanilla_catalog {
                        Some(v) => v.clone(),
                        None => {
                            self.error_message = Some("Vanilla catalog not loaded".to_string());
                            return;
                        }
                    };
                    let mut merged = vanilla;

                    // Overlay the presets items
                    for def in preset_cat.loot_defs {
                        if let Some(existing) =
                            merged.loot_defs.iter_mut().find(|d| d.name == def.name)
                        {
                            *existing = def; // replace modified item
                        } else {
                            merged.loot_defs.push(def); // new item
                        }
                    }

                    // Load this preset's disabled set (items stay in the catalog, just marked).
                    if let Some(dis) = self
                        .preset_manager
                        .get_preset_file(folder_name, "loot_disabled.json")
                    {
                        let names: Vec<String> = serde_json::from_slice(&dis).unwrap_or_default();
                        self.loot_disabled = names.into_iter().collect();
                    } else {
                        self.loot_disabled.clear();
                    }

                    // Load magic overrides (if the preset contains them), otherwise start with empty map.
                    if let Some(data) = self
                        .preset_manager
                        .get_preset_file(folder_name, "magic_overrides.json")
                    {
                        match serde_json::from_slice(&data) {
                            Ok(map) => self.magic_slot_overrides = map,
                            Err(e) => {
                                self.magic_slot_overrides.clear();
                                self.error_message =
                                    Some(format!("Failed to load magic overrides: {}", e));
                            }
                        }
                    } else {
                        self.magic_slot_overrides.clear();
                    }

                    // Load charm boosts (if the preset contains them), otherwise start empty.
                    if let Some(data) = self
                        .preset_manager
                        .get_preset_file(folder_name, "charm_boosts.json")
                    {
                        match serde_json::from_slice(&data) {
                            Ok(map) => self.charm_boosts = map,
                            Err(e) => {
                                self.charm_boosts.clear();
                                self.error_message =
                                    Some(format!("Failed to load charm boosts: {}", e));
                            }
                        }
                    } else {
                        self.charm_boosts.clear();
                    }

                    // Load artifact boosts (if the preset contains them), otherwise start empty.
                    if let Some(data) = self
                        .preset_manager
                        .get_preset_file(folder_name, "artifact_boosts.json")
                    {
                        match serde_json::from_slice(&data) {
                            Ok(map) => self.artifact_boosts = map,
                            Err(e) => {
                                self.artifact_boosts.clear();
                                self.error_message =
                                    Some(format!("Failed to load artifact boosts: {}", e));
                            }
                        }
                    } else {
                        self.artifact_boosts.clear();
                    }

                    // Load shop additions (if present), otherwise start empty.
                    if let Some(data) = self
                        .preset_manager
                        .get_preset_file(folder_name, "shop_additions.json")
                    {
                        self.shop_additions = serde_json::from_slice(&data).unwrap_or_default();
                    } else {
                        self.shop_additions.clear();
                    }

                    // Load craft additions (if present), otherwise start empty.
                    if let Some(data) = self
                        .preset_manager
                        .get_preset_file(folder_name, "craft_additions.json")
                    {
                        self.craft_additions = serde_json::from_slice(&data).unwrap_or_default();
                    } else {
                        self.craft_additions.clear();
                    }

                    // Load shop edits (merchant store scripts) on top of vanilla dialog.
                    if let Some(data) = self
                        .preset_manager
                        .get_preset_file(folder_name, "shop_edits.zdx")
                    {
                        if data.is_empty() {
                            self.working_dialog = self.vanilla_dialog.clone();
                        } else {
                            match sas_parser::dialog::DialogCatalog::load_from_bytes(&data) {
                                Ok(delta) => {
                                    let mut merged =
                                        self.vanilla_dialog.clone().unwrap_or_default();
                                    for npc in delta.npcs {
                                        if let Some(existing) = merged.find_npc_mut(&npc.name) {
                                            *existing = npc;
                                        } else {
                                            merged.npcs.push(npc);
                                        }
                                    }
                                    self.working_dialog = Some(merged);
                                }
                                Err(e) => {
                                    self.working_dialog = self.vanilla_dialog.clone();
                                    self.error_message =
                                        Some(format!("Failed to load shop edits: {}", e));
                                }
                            }
                        }
                    } else {
                        self.working_dialog = self.vanilla_dialog.clone();
                    }

                    // Rebuild the by_name map
                    merged.by_name.clear();
                    for (i, def) in merged.loot_defs.iter().enumerate() {
                        merged.by_name.insert(def.name.clone(), i);
                    }

                    // Recalculate starstone indices
                    merged.black_starstone_index = merged
                        .loot_defs
                        .iter()
                        .position(|d| d.name == "black_pearl")
                        .or_else(|| {
                            merged
                                .loot_defs
                                .iter()
                                .position(|d| d.title.iter().any(|t| t.contains("Black Starstone")))
                        });
                    merged.gray_starstone_index = merged
                        .loot_defs
                        .iter()
                        .position(|d| d.name == "gray_pearl")
                        .or_else(|| {
                            merged
                                .loot_defs
                                .iter()
                                .position(|d| d.title.iter().any(|t| t.contains("Gray Starstone")))
                        });

                    self.working_catalog = Some(merged);

                    // Also load the presets metadata
                    if let Some(p) = self
                        .preset_manager
                        .installed_presets()
                        .iter()
                        .find(|p| p.folder_name == folder_name)
                    {
                        self.edit_meta = p.meta.clone();
                        self.edit_folder_name = p.folder_name.clone();
                    }
                    self.error_message = None;
                    self.active_tab = Tab::PresetInfo;
                }
                Err(e) => self.error_message = Some(format!("Failed to parse preset: {}", e)),
            }
        } else {
            self.error_message = Some("Preset loot data not found".to_string());
        }

        // Load monster data
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, "monsters.zms")
        {
            match MonsterCatalog::load_from_bytes(&data) {
                Ok(preset_cat) => {
                    let vanilla = match &self.vanilla_monster_catalog {
                        Some(v) => v.clone(),
                        None => {
                            return;
                        } // just skip if no vanilla monsters
                    };
                    let mut merged = vanilla;
                    for def in preset_cat.monsters {
                        if let Some(existing) =
                            merged.monsters.iter_mut().find(|d| d.name == def.name)
                        {
                            *existing = def;
                        } else {
                            merged.monsters.push(def);
                        }
                    }

                    // Load this preset's disabled monster set (kept in catalog, just marked).
                    if let Some(dis) = self
                        .preset_manager
                        .get_preset_file(folder_name, "monster_disabled.json")
                    {
                        let names: Vec<String> = serde_json::from_slice(&dis).unwrap_or_default();
                        self.monster_disabled = names.into_iter().collect();
                    } else {
                        self.monster_disabled.clear();
                    }

                    merged.by_name.clear();
                    for (i, def) in merged.monsters.iter().enumerate() {
                        merged.by_name.insert(def.name.clone(), i as i32);
                    }
                    self.working_monster_catalog = Some(merged);
                }
                Err(e) => {
                    self.error_message = Some(format!("Failed to parse monster preset: {}", e))
                }
            }
        }

        // Load spell definitions and scripts from the preset sidecars.
        self.load_spell_sidecars_from_preset(folder_name);
        self.load_sas2_rules(folder_name);
        self.load_randomizer_from_preset(folder_name);

        self.charclasses_sas2 = sas_parser::charclass_sas2::Sas2CharacterClassesFile::default();
        self.charclasses_ui = Default::default();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, sas_parser::charclass_sas2::SAS2_CHARCLASS_FILE)
        {
            if !data.iter().all(|b| b.is_ascii_whitespace()) {
                match sas_parser::charclass_sas2::Sas2CharacterClassesFile::parse(&data) {
                    Ok(file) => self.charclasses_sas2 = file,
                    Err(error) => {
                        self.error_message =
                            Some(format!("Failed to load character classes: {error}"));
                    }
                }
            }
        }

        // Load monster field multipliers (if the preset contains them), otherwise start empty.
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, "monster_field_mults.json")
        {
            match serde_json::from_slice(&data) {
                Ok(map) => self.monster_field_mults = map,
                Err(e) => {
                    self.monster_field_mults.clear();
                    self.error_message =
                        Some(format!("Failed to load monster field multipliers: {}", e));
                }
            }
        } else {
            self.monster_field_mults.clear();
        }

        // Load magic projectile pierce selection (if the preset contains it), otherwise start empty.
        self.pierce_player.clear();
        self.pierce_enemy.clear();
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, "magic_pierce.json")
        {
            match serde_json::from_slice::<HashMap<String, Vec<serde_json::Value>>>(&data) {
                Ok(map) => {
                    if let Some(entries) = map.get("player") {
                        self.pierce_player = entries.iter().filter_map(pierce_key).collect();
                    }
                    if let Some(entries) = map.get("enemy") {
                        self.pierce_enemy = entries.iter().filter_map(pierce_key).collect();
                    }
                }
                Err(e) => {
                    self.error_message = Some(format!("Failed to load magic pierce: {}", e));
                }
            }
        }

        // Load hazeburnt spawn pools (if the preset contains them), otherwise re-seed from vanilla the next time the tab is opened.
        self.hazeburnt_spawns.clear();
        self.hazeburnt_spawns_initialized = false;
        if let Some(data) = self
            .preset_manager
            .get_preset_file(folder_name, "hazeburnt_spawns.json")
        {
            match serde_json::from_slice::<HashMap<String, Vec<String>>>(&data) {
                Ok(map) => {
                    for (area, names) in map {
                        if let Ok(area) = area.parse::<i32>() {
                            self.hazeburnt_spawns
                                .insert(area, names.into_iter().collect());
                        }
                    }
                }
                Err(e) => {
                    self.error_message = Some(format!("Failed to load hazeburnt spawns: {}", e));
                }
            }
        }

        // Load metadata
        if let Some(p) = self
            .preset_manager
            .installed_presets()
            .iter()
            .find(|p| p.folder_name == folder_name)
        {
            self.edit_meta = p.meta.clone();
            self.edit_folder_name = p.folder_name.clone();
            self.folder_override_enabled = p.meta.folder_override;
        }
        self.active_tab = Tab::PresetInfo;
    }

    pub fn show_theme_window(&mut self, ctx: &egui::Context) {
        if !self.theme_window_open {
            return;
        }

        let (response, node_changed) = crate::theme::show_theme_window_with_extra(
            ctx,
            &mut self.theme_window_open,
            &mut self.theme,
            &mut self.theme_editor,
            crate::theme::ExtraTheme {
                label: "Node Editor",
                theme: &mut self.config.node_editor_theme,
                state: &mut self.node_theme_editor,
            },
        );
        if node_changed {
            self.config_save_timer = 0.1;
        }
        if response.reset_default {
            self.theme_customized = false;
            self.config.theme = None;
            crate::theme::Theme::reset_context(ctx);
            self.config_save_timer = 0.1;
        } else if response.changed {
            self.theme_customized = true;
            self.config.theme = Some(self.theme.clone());
            self.config_save_timer = 0.1;
        }
    }

    /// Serialize the magic_slot_overrides map to a JSON byte vector.
    pub fn save_magic_overrides_to_bytes(&self) -> Result<Vec<u8>, String> {
        let json = serde_json::to_vec(&self.magic_slot_overrides)
            .map_err(|e| format!("Failed to serialize magic overrides: {}", e))?;
        Ok(json)
    }

    /// Deserialize the magic_slot_overrides map from bytes.
    pub fn load_magic_overrides_from_bytes(&mut self, data: &[u8]) -> Result<(), String> {
        let overrides: HashMap<String, HashMap<i32, MagicSlotOverrides>> =
            serde_json::from_slice(data)
                .map_err(|e| format!("Failed to deserialize magic overrides: {}", e))?;
        self.magic_slot_overrides = overrides;
        Ok(())
    }

    fn update_runtime(&mut self, ctx: &egui::Context) {
        self.monster_texture_cache.update(ctx);

        if self.monster_texture_cache.is_loading() {
            ctx.request_repaint();
        }
    }

    /// Cells open in an external editor are pasted back whichever tab is shown.
    fn poll_cell_edits(&mut self, ctx: &egui::Context) {
        for sheet in self.texture_editor.poll_cell_edits() {
            self.map_sas2.image_changed(&sheet);
        }
        if let (Some(root), Some(sheet)) = (&self.game_path, self.texture_editor.watched_texture()) {
            self.map_sas2.reload_if_saved(root, sheet);
        }
        self.sas1.poll_cell_edits();
        self.sas1.poll_texture_override();
        crate::tabs::map_sprites::poll(self);
        if self.map_sprites.is_editing() || !self.texture_editor.cell_edits.is_empty() || !self.sas1.cell_edits.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    fn update_window_state(&mut self, ctx: &egui::Context) {
        //if self.active_tab == Tab::Monsters {
        self.monster_texture_cache.update(ctx);
        if self.monster_texture_cache.is_loading() {
            ctx.request_repaint();
        }

        // Persist window position/size/maximized state when enabled.
        // Re-arms the throttled config save only when the window state actually changed.
        if self.config.save_window_position || self.config.save_window_state {
            let info = ctx.input(|i| i.viewport().clone());
            let mut changed = false;
            if self.config.save_window_position {
                // Position is unavailable on Wayland (winit cannot query it), keep the last known value in that case.
                if let Some(rect) = info.outer_rect {
                    let pos = [rect.min.x, rect.min.y];
                    if self.config.window_pos != Some(pos) {
                        self.config.window_pos = Some(pos);
                        changed = true;
                    }
                }
                // Size: prefer inner_rect, fall back to the viewport content rect which is available on all platforms.
                let size = info
                    .inner_rect
                    .map(|r| [r.width(), r.height()])
                    .or_else(|| {
                        let r = ctx.viewport_rect();
                        Some([r.width(), r.height()])
                    });
                if let Some(size) = size {
                    if self.config.window_size != Some(size) {
                        self.config.window_size = Some(size);
                        changed = true;
                    }
                }
            }
            if self.config.save_window_state {
                let maximized = info.maximized.unwrap_or(false);
                if self.config.window_maximized != maximized {
                    self.config.window_maximized = maximized;
                    changed = true;
                }
            }
            if changed {
                self.config_save_timer = 0.1;
            }
        }

        if self.config_save_timer > 0.0 {
            self.config_save_timer -= ctx.input(|i| i.stable_dt);

            if self.config_save_timer <= 0.01 {
                self.config.save(self.edition);
                eprintln!("Config saved.");
                self.config_save_timer = 0.0;
            }
        }

        //}
    }
}

impl eframe::App for ResalinatedApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Opt-in diagnostics: set SAS2_FRAME_LOG=1 to stderr-log slow UI frames (per tab).
        let frame_log = std::env::var_os("SAS2_FRAME_LOG").is_some();
        let frame_log_all = matches!(std::env::var("SAS2_FRAME_LOG").as_deref(), Ok("all"));
        let frame_start = std::time::Instant::now();

        let ctx = ui.ctx();

        // Apply the custom theme (or keep tracking the system theme until customized).
        if self.theme_customized {
            self.theme.apply(ctx);
        } else {
            self.theme = crate::theme::Theme::from_visuals(&ui.style().visuals);
        }

        self.show_game_dialogs(ui.ctx());
        let busy = self.startup_picker.is_some() || self.pending_game_switch.is_some();
        if self.updates.show(
            ui.ctx(),
            sas_ui::UpdateSettings {
                check: &mut self.config.check_updates,
                install: &mut self.config.install_updates,
                last_version: &mut self.config.last_version,
            },
            busy,
        ) {
            self.config.save(self.edition);
        }
        let ctx = ui.ctx();
        self.update_runtime(ctx);
        self.update_window_state(ctx);
        self.poll_cell_edits(ctx);
        self.handle_tab_history_mouse(ui.ctx());

        if self.active_game != Some(Game::Sas1) && self.item_atlas.is_none() {
            if let Some(game_path) = self.config.sas2_game_path.clone() {
                match ItemAtlas::load(&game_path, ui.ctx()) {
                    Ok(atlas) => self.item_atlas = Some(atlas),
                    Err(e) => eprintln!("Failed to load item atlas: {}", e),
                }
            }
        }

        if self.active_game != Some(Game::Sas1) && self.projectile_icons.is_none() {
            if let Some(game_path) = self.config.sas2_game_path.clone() {
                self.projectile_icons =
                    Some(crate::projectile_icons::ProjectileIcons::new(&game_path));
            }
        }

        egui::CentralPanel::default().show(ui, |ui| {
            // Menu bar
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open Presets Folder").clicked() {
                        let presets_dir = self.preset_manager.presets_dir();  // expose via a public getter
                        if let Err(e) = open::that(&presets_dir) {
                            self.error_message = Some(format!("Failed to open presets folder: {}", e));
                        }
                    }
                });
                ui.menu_button("Settings", |ui| {
                    if ui.button("Configure").clicked() {
                        self.settings_open = true;
                        ui.close();
                    }
                    if ui.button("UI Theme").clicked() {
                        self.theme_window_open = true;
                        ui.close();
                    }
                    if ui.button("Style").clicked() {
                        self.style_window.open = true;
                        ui.close();
                    }
                });
                ui.menu_button("Game Paths", |ui| self.game_paths_menu(ui));
                self.updates.buttons(ui);
            });

            self.show_settings_window(ui.ctx());
            self.show_theme_window(ui.ctx());
            if self.style_window.show(ui.ctx(), &mut self.config.style) {
                self.config_save_timer = 0.1;
            }

            if let Some(name) = self.editing_preset_name() {
                ui.label(format!("Editing Preset: {name}"));
            }
            let current_game = self.active_game.unwrap_or(self.edition.default_game());
            if self.config.game_path(current_game).is_some() {
                self.show_mod_status(ui, current_game);
            } else {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    format!(
                        "{} game folder not set (needed for item names/icons, and bestiary textures/names).",
                        current_game.label()
                    ),
                );
                ui.horizontal(|ui| {
                    if ui.button("Set Game Folder").clicked() {
                        self.choose_game_folder();
                    }
                    if ui
                        .button("Find Games")
                        .on_hover_text("Look for the games in your Steam libraries.")
                        .clicked()
                    {
                        self.find_games(crate::steam::find_games());
                    }
                });
            }
            if let Some(err) = &self.catalog_error {
                ui.colored_label(egui::Color32::RED, format!("Loot catalog error: {}", err));
            }
            if let Some(err) = &self.monster_catalog_error {
                ui.colored_label(egui::Color32::RED, format!("Monster catalog error: {}", err));
            }
            if let Some(err) = &self.error_message { ui.colored_label(egui::Color32::RED, err); }

            ui.separator();

            if self.active_game == Some(Game::Sas1) {
                self.sas1.ensure_atlas(ui.ctx());
                let sas1_ctx = ui.ctx().clone();
                let external_editor = self.config.external_image_editor.clone();

                // A tab the game lacks falls back to the Manager.
                if !crate::tabs::game_tabs(Game::Sas1)
                    .iter()
                    .any(|entry| entry.tab == self.active_tab)
                {
                    self.active_tab = Tab::Manager;
                }

                ui.horizontal_wrapped(|ui| {
                    self.show_tab_history_buttons(ui);
                    let mut requested_tab = self.active_tab;
                    crate::tabs::tab_bar(
                        ui,
                        self.config.tabs_font_size,
                        &mut requested_tab,
                        Game::Sas1,
                        self.config.use_dropdown_tabs,
                    );
                    self.apply_tab_bar_request(requested_tab);
                    ui.separator();
                    if self.config.sas1_show_classic_toggle {
                        let classic = self.sas1.classic;
                        let enhanced_hint = "Enhanced is the current Salt and Sanctuary mode added in patch 1.0.1.0.\nIt has the rebalanced stats, new items and all later balance updates.\nSwitching asks first, keeps Preset Info and reloads a loaded preset on the new data set; unsaved data edits are discarded.";
                        let classic_hint = "Classic is the legacy pre-patch balance, kept only for old characters.\nThe game still ships Classic data, so it can be edited, but it no longer receives balance updates.\nSwitching asks first, keeps Preset Info and reloads a loaded preset on the new data set; unsaved data edits are discarded.";
                        if ui
                            .selectable_label(!classic, "Enhanced")
                            .on_hover_text(enhanced_hint)
                            .clicked()
                        {
                            self.request_sas1_classic_switch(false);
                        }
                        if ui
                            .selectable_label(classic, "Classic")
                            .on_hover_text(classic_hint)
                            .clicked()
                        {
                            self.request_sas1_classic_switch(true);
                        }
                        ui.separator();
                    }
                    if !self.sas1.status.is_empty() {
                        ui.label(&self.sas1.status);
                    }
                });
                ui.separator();

                match self.active_tab {
                    Tab::Manager => manager::show(self, ui),
                    Tab::PresetInfo => preset_info::show(self, ui),
                    Tab::Items => {
                        let names =
                            crate::projectile_rules::custom_names(&self.projectile_rules.file);
                        crate::tabs::item_bonus::set_custom_shots(ui.ctx(), names);
                        self.sas1.show_items(ui, &self.config, &mut self.item_ext)
                    }
                    Tab::Projectiles => {
                        crate::tabs::projectile_rules::show(self, ui);
                        crate::tabs::spell_nodes::show_overlay(self, ui.ctx());
                    }
                    Tab::Monsters => self.sas1.show_monsters(ui, &self.config),
                    Tab::Shop => shop::sas1::show(&mut self.sas1, ui, &self.config),
                    Tab::Images => images::show_sas1(&mut self.sas1, ui),
                    Tab::Textures => self.sas1.show_textures(ui, &sas1_ctx, &external_editor),
                    Tab::Animations => self.sas1.show_animations(ui, &sas1_ctx),
                    Tab::Spells => crate::tabs::spells::show(self, ui),
                    Tab::CharClasses => crate::tabs::charclasses::show(self, ui),
                    Tab::SkillTree => self.sas1.show_skilltree(ui, &sas1_ctx, &self.config),
                    Tab::Map => self.sas1.show_map(ui, &sas1_ctx, self.config.map_max_sprites),
                    Tab::MapSprites => crate::tabs::map_sprites::show(self, ui),
                    Tab::CreedItems => creed_items::show(self, ui),
                    Tab::Helpers => helpers::show(self, ui),
                    Tab::Globals => globals::show(self, ui),
                    Tab::HitTable => hit_table::show(self, ui),
                    Tab::CharacterSheet => character_sheet::show(self, ui),
                    _ => {}
                }
            } else {
            // Tab bar
            ui.horizontal_wrapped(|ui| {
                self.show_tab_history_buttons(ui);
                let mut requested_tab = self.active_tab;
                crate::tabs::tab_bar(
                    ui,
                    self.config.tabs_font_size,
                    &mut requested_tab,
                    Game::Sas2,
                    self.config.use_dropdown_tabs,
                );
                self.apply_tab_bar_request(requested_tab);

                ui.vertical(|ui| {
                    // progress bar while textures are loading
                    if let Some((loaded, total)) = self.monster_texture_cache.progress() {
                        let fraction = loaded as f32 / total as f32;
                        ui.add(egui::ProgressBar::new(fraction.min(1.0)).show_percentage());
                        ui.label(format!("{}/{} textures loaded...", loaded, total));
                    }
                });
            });

            ui.separator();

            // Content
            let custom_shots = crate::projectile_rules::custom_names(&self.projectile_rules.file);
            crate::script::api::set_custom_projectiles(custom_shots.clone());
            crate::tabs::item_bonus::set_custom_shots(ui.ctx(), custom_shots);
            match self.active_tab {
                Tab::Manager => manager::show(self, ui),
                Tab::PresetInfo => preset_info::show(self, ui),
                Tab::Items => items::show(self, ui),
                Tab::Monsters => monsters::show(self, ui),
                Tab::Textures => textures::show(self, ui),
                Tab::Animations => animations::show(self, ui),
                Tab::Images => images::show(self, ui),
                Tab::Shop => shop::show(self, ui),
                Tab::Spells => crate::tabs::spells::show(self, ui),
                Tab::CharClasses => crate::tabs::charclasses::show(self, ui),
                Tab::Talismans => talismans::show(self, ui),
                Tab::Artifacts => artifacts::show(self, ui),
                Tab::Projectiles => {
                    crate::tabs::projectile_rules::show(self, ui);
                    crate::tabs::spell_nodes::show_overlay(self, ui.ctx());
                }
                Tab::Pierce => projectiles::show(self, ui),
                Tab::Helpers => helpers::show(self, ui),
                Tab::WeaponClasses => crate::tabs::weapon_classes::show(self, ui),
                Tab::Globals => globals::show(self, ui),
                Tab::CharacterSheet => character_sheet::show(self, ui),
                Tab::HazeburntSpawns => hazeburnt_spawns::show(self, ui),
                Tab::MageSpawns => crate::tabs::mage_spawns::show(self, ui),
                Tab::Map => crate::tabs::map_sas2::show(self, ui),
                Tab::MapSprites => crate::tabs::map_sprites::show(self, ui),
                Tab::SkillTree => {
                    let ctx = ui.ctx().clone();
                    self.show_sas2_tree_templates(ui);
                    self.skilltree_sas2.show_skilltree(ui, &ctx);
                }
                Tab::CreedItems
                | Tab::HitTable => {}
            }
            }
            self.show_sas1_mode_switch_popup(ui.ctx());
            self.show_preset_tab_warning_popup(ui.ctx());
            if crate::tabs::utils::take_manager_request(ui.ctx()) {
                self.active_tab = Tab::Manager;
            }
        });
        self.record_tab_history();

        if frame_log {
            let ms = frame_start.elapsed().as_secs_f64() * 1000.0;
            if frame_log_all || ms > 8.0 {
                let dt_ms = ui.input(|i| i.stable_dt) * 1000.0;
                eprintln!(
                    "[frame] ui {:>7.2}ms dt {:>7.2}ms {}",
                    ms,
                    dt_ms,
                    self.active_tab.name()
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset::PresetManager;
    use sas_parser::sas1::catalog::{LOOT_CATEGORIES, LootCategory, LootDef as Sas1LootDef};
    use sas_parser::sas1::dialog::{DialogCatalog, DialogNode, NpcDialog};

    /// Enable a preset below the ones already enabled, so later calls win the merge.
    fn enable_at_bottom(app: &mut ResalinatedApp, folder_name: &str) {
        app.preset_manager.enable_preset(folder_name);
        let bottom = app.preset_manager.enabled_presets().len() - 1;
        app.preset_manager.move_preset(0, bottom);
    }

    #[test]
    fn sas1_preset_round_trip_and_apply() {
        let dir = std::env::temp_dir().join(format!("sas1-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let presets = dir.join("presets");
        let game = dir.join("game");
        std::fs::create_dir_all(game.join("loot/data/enhanced")).unwrap();
        std::fs::create_dir_all(game.join("monsters/data/enhanced")).unwrap();

        let vanilla_loot = Sas1LootCatalog {
            categories: vec![LootCategory::default(); LOOT_CATEGORIES],
        };
        let vanilla_monsters = Sas1MonsterCatalog::default();
        let loot_path = game.join("loot/data/enhanced/loot.zlx");
        let monster_path = game.join("monsters/data/enhanced/monsters.zox");
        let vanilla_loot_bytes = vanilla_loot.to_bytes().unwrap();
        let vanilla_monster_bytes = vanilla_monsters.to_bytes().unwrap();
        std::fs::write(&loot_path, &vanilla_loot_bytes).unwrap();
        std::fs::write(&monster_path, &vanilla_monster_bytes).unwrap();

        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
        app.active_game = Some(Game::Sas1);
        app.preset_manager = PresetManager::new_at(Game::Sas1, presets.clone());
        app.sas1 = crate::sas1_resalinated::Sas1State {
            root: Some(game.clone()),
            loot_variant: "enhanced",
            monster_variant: "enhanced",
            ..Default::default()
        };
        app.sas1.vanilla_loot = Some(vanilla_loot.clone());
        app.sas1.vanilla_monsters = Some(vanilla_monsters.clone());

        let mut loot = vanilla_loot;
        loot.categories[0].items.push(Sas1LootDef {
            name: "test_item".into(),
            category: 0,
            ..Default::default()
        });
        loot.categories[0].items.push(Sas1LootDef {
            name: "group_item".into(),
            category: 0,
            upgrade: 0,
            ..Default::default()
        });
        loot.categories[7].items.push(Sas1LootDef {
            name: "white_spark".into(),
            category: 7,
            loot_type: 2,
            flags: 0,
            ..Default::default()
        });
        loot.categories[7].items.push(Sas1LootDef {
            name: "white_nova".into(),
            category: 7,
            loot_type: 2,
            flags: 3,
            ..Default::default()
        });
        app.sas1.loot = Some(loot);
        app.sas1.upgrade_rules.insert(
            "test_item".into(),
            crate::sas1_resalinated::UpgradeRule {
                levels: vec![
                    crate::sas1_resalinated::UpgradeLevelRule {
                        material: "white_spark".into(),
                        count: 9,
                        salt: 777,
                    };
                    7
                ],
            },
        );
        app.sas1.monsters = Some(vanilla_monsters);
        app.creed_items.creeds.insert(
            "1".into(),
            sas_parser::sidecars::CreedItem {
                id: 1,
                alt_monster_str: "_custom".into(),
                consumables: vec![
                    "roll".into(),
                    "mana_crystal".into(),
                    "buff_sanclit".into(),
                    "horn_sanc_will".into(),
                ],
            },
        );
        app.letter_scaling
            .entries
            .insert("S_Tier".into(), 3.75);
        app.letter_scaling
            .entries
            .insert("A_Tier".into(), 3.125);
        app.loot_upgrades.groups.insert(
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
                        req_count: 2,
                        salt_cost: 9999,
                    },
                ],
                items: Vec::new(),
            },
        );
        app.globals.groups.insert(
            "damageRules".into(),
            serde_json::json!({
                "UsePlayerWeaponVariance": false,
                "EnemyAtkVariance_Val": 0.5
            }),
        );
        app.hit_table.triggers.insert(
            "TRIGGER_SLASH_LIGHT".into(),
            sas_parser::sidecars::HitRow {
                damage_percent: 150.0,
                stagger_add: 20.0,
                stamina_cost: 12.0,
                stamina_cost_one_hand: 10.0,
                stamina_regen_freeze: 1.5,
            },
        );
        app.character_sheet.groups.insert(
            "charStats".into(),
            serde_json::json!({ "health": 125.0 }),
        );
        app.character_sheet.groups.insert(
            "formulas".into(),
            serde_json::json!({ "CharHealthPool_Formula": "lvl*2+100" }),
        );
        app.character_sheet.groups.insert(
            "charAffixes".into(),
            serde_json::json!([{ "eid": "ADD_MAX_HP", "value": "10", "duration": "0", "property": "0" }]),
        );
        app.item_ext.items.insert(
            "test_item".into(),
            sas_parser::sidecars::ItemExt {
                fields: [(
                    "weaponShieldLink".to_string(),
                    serde_json::json!("WeaponBlockHeavy_Base"),
                )]
                .into_iter()
                .collect(),
                affixes: vec![sas_parser::sidecars::AffixDef {
                    eid: "MULT_ALL_TYPE_ATK".into(),
                    value: "0.1".into(),
                    duration: "0".into(),
                    property: "0".into(),
                }],
            },
        );

        let vanilla_dialog = DialogCatalog {
            npcs: vec![NpcDialog {
                name: "merchant_iron".into(),
                nodes: vec![DialogNode {
                    name: "store".into(),
                    store_script: vec!["sword".into()],
                    ..Default::default()
                }],
            }],
        };
        let mut dialog = vanilla_dialog.clone();
        dialog.npcs[0].nodes[0].set_store_script(vec!["sword".into(), "shield".into()]);
        std::fs::create_dir_all(game.join("dialog/data/enhanced")).unwrap();
        std::fs::write(
            game.join("dialog/data/enhanced/dialog.zdx"),
            vanilla_dialog.to_bytes().unwrap(),
        )
        .unwrap();
        app.sas1.vanilla_dialog = Some(vanilla_dialog);
        app.sas1.dialog = Some(dialog);
        app.spell_defs.spells.insert(
            "lit_bolt".into(),
            crate::spells::SpellDef {
                script_id: "lit_bolt_script".into(),
                focus_cost: Some(7.0),
                ..Default::default()
            },
        );
        app.spell_scripts.scripts.insert(
            "lit_bolt_script".into(),
            crate::script::graph::starter_graph_script("lit_bolt_script", "Lit Bolt Script"),
        );
        let mut charclass = crate::charclass::default_class(0);
        charclass.helm = "hero_helm".into();
        charclass.titles[0] = "Knight Test".into();
        charclass.starting_level = 5;
        app.charclasses
            .classes
            .insert("knight".into(), charclass.clone());
        let custom_class = crate::charclass::NamedCharacterClassDef {
            key: "hero_custom".into(),
            class: {
                let mut class = crate::charclass::blank_custom_class();
                class.titles[0] = "Hero".into();
                class
            },
        };
        app.charclasses.custom_classes.push(custom_class.clone());

        let meta = PresetMeta {
            name: "Test".into(),
            version: "1.0.0".into(),
            author: "A".into(),
            description: String::new(),
            editor_version: None,
            folder_override: true,
        };
        let arrow = crate::projectile_rules::builtin("player:arrow").unwrap();
        let mut piercing = arrow.settings();
        piercing.pierce = crate::projectile_rules::Pierce::Pierce;
        app.projectile_rules
            .file
            .projectiles
            .insert(arrow.id.into(), piercing.clone());
        assert!(crate::tabs::projectile_rules::add_custom(
            &crate::projectile_rules::SAS1,
            &mut app.projectile_rules.file,
            "frost_bolt",
            "player:bolt",
            false,
        ));
        app.save_preset("Test", meta).unwrap();
        assert!(presets.join("Test/rules/projectiles.json").exists());
        assert!(presets.join("Test/loot.zlx").exists());
        assert!(presets.join("Test/monsters.zox").exists());
        assert!(presets.join("Test/shop_edits.zdx").exists());
        assert!(presets.join("Test/upgrade_rules.json").exists());
        assert!(presets.join("Test/rules/creeditems.json").exists());
        assert!(presets.join("Test/rules/letterscaling.json").exists());
        assert!(presets.join("Test/rules/lootupgrades.json").exists());
        assert!(presets.join("Test/rules/globals.json").exists());
        assert!(presets.join("Test/rules/hitstable.json").exists());
        assert!(presets.join("Test/rules/charactersheet.json").exists());
        assert!(presets.join("Test/item_ext.json").exists());
        assert!(presets.join("Test/spell_defs.json").exists());
        assert!(presets.join("Test/spell_scripts.json").exists());
        assert!(presets.join("Test/rules/charclass.json").exists());
        app.projectile_rules = Default::default();
        app.load_preset("Test");
        assert_eq!(app.projectile_rules.file.projectiles[arrow.id], piercing);
        assert!(app.projectile_rules.file.custom.contains_key("frost_bolt"));

        // A character definition in the preset assets must reach the loader on Apply.
        let char = sas_parser::sas1::char_def::Sas1CharDef {
            name: "hero".into(),
            path: "hero".into(),
            tex_name: "hero".into(),
            ..Default::default()
        };
        let char_path = presets.join("Test/assets/character/data/enhanced/hero.zsx");
        std::fs::create_dir_all(char_path.parent().unwrap()).unwrap();
        std::fs::write(&char_path, char.to_bytes().unwrap()).unwrap();

        // Texture metadata and pixel overrides in the preset assets must reach the loader.
        let sheets = sas_parser::sas1::TextureSheetCatalog {
            sheets: vec![sas_parser::sas1::TextureSheet {
                name: "hero".into(),
                kind: 0,
                cells: vec![],
            }],
            by_name: Default::default(),
        };
        let master_path = presets.join("Test/assets/texturesheet/data/master.zcm");
        std::fs::create_dir_all(master_path.parent().unwrap()).unwrap();
        std::fs::write(&master_path, sheets.to_bytes().unwrap()).unwrap();
        let png_path = presets.join("Test/assets/textures/hero.png");
        std::fs::create_dir_all(png_path.parent().unwrap()).unwrap();
        image::RgbaImage::new(1, 1).save(&png_path).unwrap();

        // Skill tree binary and extension sidecar in the preset must reach the loader on Apply.
        let skilltree = sas_parser::sas1::skilltree::SkillTreeCatalog {
            nodes: vec![sas_parser::sas1::skilltree::SkillNode {
                id: 0,
                name: "sword_1".into(),
                titles: vec!["Class 1 Swordfighter".into(); 13],
                descriptions: vec!["Wield Swords.".into(); 13],
                base_descriptions: vec![String::new(); 13],
                node_type: 0,
                value: 1,
                cost: 1,
                parents: [-1, -1],
                loc_x: 0.0,
                loc_y: 0.0,
                img: 6,
            }],
            imgs: vec![sas_parser::sas1::skilltree::SkillImg {
                img: 10,
                loc_x: 1.0,
                loc_y: 2.0,
                rotation: 0.5,
                scale_x: 1.5,
                scale_y: 1.5,
            }],
        };
        let skill_path = presets.join("Test/assets/skilltree/data/enhanced/skilltree.zsx");
        std::fs::create_dir_all(skill_path.parent().unwrap()).unwrap();
        std::fs::write(&skill_path, skilltree.to_bytes().unwrap()).unwrap();
        let mut skill_ext = crate::skilltree::SkillTreeExtFile::default();
        skill_ext.nodes.insert(
            "sword_1".into(),
            crate::skilltree::SkillNodeExt {
                max_level: Some(3),
                affixes: vec![crate::skilltree::SkillAffixExt {
                    rank: 2,
                    eid: "ADD_MAX_HP".into(),
                    value: "25".into(),
                    duration: "0".into(),
                    property: "0".into(),
                }],
            },
        );
        std::fs::write(
            presets.join("Test/skilltree_ext.json"),
            skill_ext.to_json_bytes().unwrap(),
        )
        .unwrap();

        enable_at_bottom(&mut app, "Test");
        app.apply_enabled_presets();
        assert!(
            app.error_message.is_none(),
            "apply failed: {:?}",
            app.error_message
        );

        let override_root = crate::sas1_resalinated::loader_root(&game);
        assert_eq!(
            app.sas1.status,
            format!(
                "Saved loader overrides at {}. SaS1Resalter is not installed, so the game will not read them.",
                override_root.display()
            )
        );
        assert!(!app.sas1.status.contains("dialog.zdx"));
        let written =
            Sas1LootCatalog::load(&override_root.join("loot/data/enhanced/loot.zlx")).unwrap();
        assert!(written.find("test_item").is_some());
        assert!(
            override_root
                .join("monsters/data/enhanced/monsters.zox")
                .exists()
        );
        let loaded_char = sas_parser::sas1::char_def::Sas1CharDef::load(
            &override_root.join("character/data/enhanced/hero.zsx"),
        )
        .unwrap();
        assert_eq!(loaded_char.name, "hero");
        let loaded_sheets = sas_parser::sas1::TextureSheetCatalog::load(
            &override_root.join("texturesheet/data/master.zcm"),
        )
        .unwrap();
        assert_eq!(loaded_sheets.sheets.len(), 1);
        assert_eq!(loaded_sheets.sheets[0].name, "hero");
        assert!(override_root.join("textures/hero.png").exists());
        let written = crate::projectile_rules::ProjectilesFile::from_bytes(
            &std::fs::read(override_root.join(crate::projectile_rules::PROJECTILES_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(written.projectiles["player:arrow"], piercing);
        assert!(written.custom.contains_key("frost_bolt"));
        let rules_text = std::fs::read_to_string(override_root.join("upgrade_rules.txt")).unwrap();
        assert!(rules_text.contains("I test_item 2\n"), "{rules_text}");
        assert!(rules_text.contains("L 0 0 9 777\n"), "{rules_text}");
        assert!(rules_text.contains("L 6 0 9 777\n"), "{rules_text}");
        assert!(!rules_text.contains("I group_item"), "{rules_text}");
        let written_creeds: sas_parser::sidecars::CreedItemsFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::CREED_ITEMS_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(written_creeds.creeds["1"].alt_monster_str, "_custom");
        let written_letters: sas_parser::sidecars::LetterScalingFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::LETTER_SCALING_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(written_letters.entries["S_Tier"], 3.75);
        let written_upgrades: sas_parser::sidecars::LootUpgradesFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::LOOT_UPGRADES_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(written_upgrades.groups["soldier"].materials.len(), 2);
        let written_globals: sas_parser::sidecars::GlobalsFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::GLOBALS_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(
            written_globals.groups["damageRules"]["UsePlayerWeaponVariance"],
            false
        );
        assert_eq!(
            written_globals.groups["damageRules"]["EnemyAtkVariance_Val"],
            0.5
        );
        let written_hit_table: sas_parser::sidecars::HitTableFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::HIT_TABLE_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(
            written_hit_table.triggers["TRIGGER_SLASH_LIGHT"].damage_percent,
            150.0
        );
        let written_sheet: sas_parser::sidecars::CharacterSheetFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::CHARACTER_SHEET_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(written_sheet.groups["charStats"]["health"], 125.0);
        assert_eq!(
            written_sheet.groups["formulas"]["CharHealthPool_Formula"],
            "lvl*2+100"
        );
        assert_eq!(written_sheet.groups["charAffixes"][0]["eid"], "ADD_MAX_HP");
        let written_item_ext: sas_parser::sidecars::ItemExtFile = serde_json::from_slice(
            &std::fs::read(override_root.join(crate::sidecars::ITEM_EXT_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(
            written_item_ext.items["test_item"].fields["weaponShieldLink"],
            "WeaponBlockHeavy_Base"
        );
        assert_eq!(
            written_item_ext.items["test_item"].affixes[0].eid,
            "MULT_ALL_TYPE_ATK"
        );
        let written_defs =
            crate::spells::load_spell_defs(&override_root.join("spell_defs.json")).unwrap();
        assert_eq!(
            written_defs.spells["lit_bolt"].focus_cost,
            Some(7.0)
        );
        assert_eq!(written_defs.spells["lit_bolt"].script_id, "lit_bolt_script");
        let loaded_skilltree = sas_parser::sas1::skilltree::SkillTreeCatalog::load(
            &override_root.join("skilltree/data/enhanced/skilltree.zsx"),
        )
        .unwrap();
        assert_eq!(loaded_skilltree, skilltree);
        let loaded_classes = crate::charclass::CharacterClassesFile::parse(
            &std::fs::read(override_root.join(crate::charclass::CHARCLASS_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(loaded_classes.classes["knight"], charclass);
        assert_eq!(loaded_classes.custom_classes, vec![custom_class]);
        let loaded_ext = crate::skilltree::SkillTreeExtFile::parse(
            &std::fs::read(override_root.join(crate::skilltree::SKILLTREE_EXT_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(loaded_ext.nodes["sword_1"].max_level, Some(3));
        assert_eq!(loaded_ext.nodes["sword_1"].affixes[0].rank, 2);
        let written_scripts =
            crate::spells::load_spell_scripts(&override_root.join("spell_scripts.json")).unwrap();
        assert!(written_scripts.scripts.contains_key("lit_bolt_script"));
        let written_dialog =
            DialogCatalog::load(&override_root.join("dialog/data/enhanced/dialog.zdx")).unwrap();
        assert_eq!(
            written_dialog.npcs[0].nodes[0].store_script,
            vec!["sword".to_string(), "shield".to_string()]
        );
        // The game files themselves must stay untouched.
        assert_eq!(std::fs::read(&loot_path).unwrap(), vanilla_loot_bytes);
        assert_eq!(std::fs::read(&monster_path).unwrap(), vanilla_monster_bytes);
        assert!(!loot_path.with_extension("bak").exists());
        assert!(!monster_path.with_extension("bak").exists());

        // Disabling the preset drops the deployed skill tree override and sidecar.
        app.preset_manager.disable_preset("Test").unwrap();
        app.apply_enabled_presets();
        assert!(
            app.error_message.is_none(),
            "apply failed: {:?}",
            app.error_message
        );
        assert!(!override_root.join("skilltree/data/enhanced/skilltree.zsx").exists());
        assert!(!override_root.join(crate::skilltree::SKILLTREE_EXT_FILE).exists());
        assert!(!override_root.join(crate::charclass::CHARCLASS_FILE).exists());
        assert!(!override_root.join(crate::sidecars::CREED_ITEMS_FILE).exists());
        assert!(!override_root.join(crate::sidecars::LETTER_SCALING_FILE).exists());
        assert!(!override_root.join(crate::sidecars::LOOT_UPGRADES_FILE).exists());
        assert!(!override_root.join(crate::sidecars::GLOBALS_FILE).exists());
        assert!(!override_root.join(crate::sidecars::HIT_TABLE_FILE).exists());
        assert!(!override_root.join(crate::sidecars::CHARACTER_SHEET_FILE).exists());
        assert!(!override_root.join(crate::sidecars::ITEM_EXT_FILE).exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn spell_sidecars_merge_last_enabled_wins_and_write_only_to_config() {
        let dir = std::env::temp_dir().join(format!("spells-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let presets = dir.join("presets");
        let game = dir.join("game");
        std::fs::create_dir_all(game.join("Loot/data")).unwrap();

        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.active_game = Some(Game::Sas2);
        app.game_path = Some(game.clone());
        app.preset_manager = PresetManager::new_at(Game::Sas2, presets.clone());

        for (folder, script_id, cost) in [("P1", "s1", 7.0f32), ("P2", "s2", 9.0f32)] {
            let defs = crate::spells::SpellDefsFile {
                schema_version: crate::spells::SPELL_SCHEMA_VERSION,
                spells: [(
                    "lit_bolt".to_string(),
                    crate::spells::SpellDef {
                        script_id: script_id.to_string(),
                        focus_cost: Some(cost),
                        ..Default::default()
                    },
                )]
                .into_iter()
                .collect(),
            };
            let scripts = crate::spells::SpellScriptsFile {
                schema_version: crate::spells::SPELL_SCHEMA_VERSION,
                scripts: [(
                    script_id.to_string(),
                    crate::script::graph::starter_graph_script(script_id, script_id),
                )]
                .into_iter()
                .collect(),
            };
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::spells::SPELL_DEFS_FILE,
                    &serde_json::to_vec(&defs).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::spells::SPELL_SCRIPTS_FILE,
                    &serde_json::to_vec(&scripts).unwrap(),
                )
                .unwrap();
            enable_at_bottom(&mut app, folder);
        }

        let (defs, scripts) = app.merged_spell_sidecars().unwrap();
        assert_eq!(defs.spells["lit_bolt"].script_id, "s2");
        assert_eq!(defs.spells["lit_bolt"].focus_cost, Some(9.0));
        assert!(scripts.scripts.contains_key("s1"));
        assert!(scripts.scripts.contains_key("s2"));

        let config_dir = game.join("BepInEx/config/amione.SaS2Resalter");
        app.write_spell_sidecars(&config_dir, &defs, &scripts)
            .unwrap();
        assert!(config_dir.join("spell_defs.json").exists());
        assert!(config_dir.join("spell_scripts.json").exists());
        assert!(!game.join("Loot/data/loot.zls").exists());
        let loaded =
            crate::spells::load_spell_defs(&config_dir.join("spell_defs.json")).unwrap();
        assert_eq!(loaded.spells["lit_bolt"].script_id, "s2");

        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn spell_asset_sidecars_merge_apply_and_remove_stale_files() {
        let dir = std::env::temp_dir().join(format!(
            "resalinated-spell-assets-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("game");
        std::fs::create_dir_all(game.join("Loot/data")).unwrap();
        let presets = dir.join("presets");
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.active_game = Some(Game::Sas2);
        app.game_path = Some(game.clone());
        app.preset_manager = PresetManager::new_at(Game::Sas2, presets.clone());

        let mut textures = crate::spell_assets::TextureListFile::default();
        textures.textures.insert(
            "sheet_tex".into(),
            crate::spell_assets::TextureEntry {
                file: "sheet_tex".into(),
                description: "sheet texture".into(),
                sprite_reference: "sword_katana".into(),
            },
        );
        let mut assets = crate::spell_assets::SpellAssetsFile::default();
        assets.sheets.insert(
            "burst".into(),
            crate::spell_assets::SpellSheet {
                texture: "sheet_tex".into(),
                fps: 10.0,
                looping: false,
                cells: vec![crate::spell_assets::SpellSheetCell {
                    name: "0".into(),
                    x: 0,
                    y: 0,
                    width: 8,
                    height: 8,
                    origin_x: 4.0,
                    origin_y: 4.0,
                }],
            },
        );
        app.preset_manager
            .save_preset_file(
                "P1",
                crate::spell_assets::SPELL_ASSETS_FILE,
                &serde_json::to_vec(&assets).unwrap(),
            )
            .unwrap();
        app.preset_manager
            .save_preset_file(
                "P1",
                crate::spell_assets::TEXTURE_LIST_FILE,
                &serde_json::to_vec(&textures).unwrap(),
            )
            .unwrap();
        enable_at_bottom(&mut app, "P1");

        let mut disabled_assets = crate::spell_assets::SpellAssetsFile::default();
        disabled_assets.sheets.insert("disabled".into(), crate::spell_assets::SpellSheet::default());
        app.preset_manager
            .save_preset_file(
                "P2",
                crate::spell_assets::SPELL_ASSETS_FILE,
                &serde_json::to_vec(&disabled_assets).unwrap(),
            )
            .unwrap();

        let (merged_textures, merged_assets) = app.merged_asset_sidecars().unwrap();
        assert!(merged_textures.textures.contains_key("sheet_tex"));
        assert!(merged_assets.sheets.contains_key("burst"));
        assert!(!merged_assets.sheets.contains_key("disabled"));

        let config_dir = game.join("BepInEx/config/amione.SaS2Resalter");
        app.write_asset_sidecars(&config_dir, &merged_textures, &merged_assets)
            .unwrap();
        assert!(config_dir.join(crate::spell_assets::TEXTURE_LIST_CONFIG_REL).exists());
        assert!(config_dir.join(crate::spell_assets::SPELL_ASSETS_CONFIG_REL).exists());
        assert!(!game.join("Loot/data/loot.zls").exists());

        let loaded = crate::spell_assets::load_spell_assets(
            &config_dir.join(crate::spell_assets::SPELL_ASSETS_CONFIG_REL),
        )
        .unwrap();
        assert!(loaded.sheets.contains_key("burst"));
        let loaded_textures = crate::spell_assets::load_texture_list(
            &config_dir.join(crate::spell_assets::TEXTURE_LIST_CONFIG_REL),
        )
        .unwrap();
        assert_eq!(
            loaded_textures.textures["sheet_tex"].sprite_reference,
            "sword_katana"
        );

        app.write_asset_sidecars(
            &config_dir,
            &crate::spell_assets::TextureListFile::default(),
            &crate::spell_assets::SpellAssetsFile::default(),
        )
        .unwrap();
        assert!(!config_dir.join(crate::spell_assets::TEXTURE_LIST_CONFIG_REL).exists());
        assert!(!config_dir.join(crate::spell_assets::SPELL_ASSETS_CONFIG_REL).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn typed_sas1_sidecars_merge_last_enabled_and_remove_stale_files() {
        let dir = std::env::temp_dir().join(format!(
            "resalinated-typed-sidecars-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let presets = dir.join("presets");
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
        app.active_game = Some(Game::Sas1);
        app.preset_manager = PresetManager::new_at(Game::Sas1, presets.clone());

        let p1_creeds = serde_json::json!({
            "schema_version": 1,
            "creeds": {
                "1": { "id": 1, "alt_monster_str": "_p1", "consumables": ["roll"] }
            }
        });
        let p1_letters = serde_json::json!({
            "schema_version": 1,
            "entries": { "S_Tier": 3.75, "A_Tier": 3.125 }
        });
        let p1_globals = serde_json::json!({
            "schema_version": 1,
            "groups": {
                "damageRules": {
                    "UsePlayerWeaponVariance": false,
                    "EnemyAtkVariance_Val": 0.25
                },
                "defenseRules": { "UseEnemyEvade": true }
            }
        });
        let p1_hit = serde_json::json!({
            "schema_version": 1,
            "triggers": {
                "TRIGGER_SLASH_LIGHT": {
                    "damage_percent": 150.0,
                    "stagger_add": 20.0,
                    "stamina_cost": 12.0,
                    "stamina_cost_one_hand": 10.0,
                    "stamina_regen_freeze": 1.5
                },
                "TRIGGER_SLASH_MED": {
                    "damage_percent": 125.0,
                    "stagger_add": 10.0,
                    "stamina_cost": 10.0,
                    "stamina_cost_one_hand": 10.0,
                    "stamina_regen_freeze": 1.0
                }
            }
        });
        let p1_sheet = serde_json::json!({
            "schema_version": 1,
            "groups": {
                "charStats": { "health": 120.0, "focus": 20.0 },
                "deathRespawn": {
                    "Respawn_StartingLocation": { "X": 1.0, "Y": 2.0 }
                },
                "charAffixes": [{ "eid": "ADD_MAX_HP", "value": "10", "duration": "0", "property": "0" }]
            }
        });
        let p1_item_ext = serde_json::json!({
            "schema_version": 1,
            "items": {
                "sword": {
                    "fields": {
                        "StatScalingPhysical": { "strength": 0.5, "dexterity": 2.0 },
                        "weaponSpellDamage": 2.0
                    },
                    "affixes": [{ "eid": "ADD_MAX_HP", "value": "10", "duration": "0", "property": "0" }]
                }
            }
        });
        let p1_upgrades = serde_json::json!({
            "schema_version": 1,
            "groups": {
                "soldier": {
                    "materials": [
                        { "name": "white_spark", "req_count": 1, "salt_cost": 250 }
                    ]
                }
            }
        });
        let p2_creeds = serde_json::json!({
            "schema_version": 1,
            "creeds": {
                "1": {},
                "2": { "id": 2, "alt_monster_str": "_p2", "consumables": ["water"] }
            }
        });
        let p2_letters = serde_json::json!({
            "schema_version": 1,
            "entries": { "S_Tier": 0.0, "A_Tier": 3.5 }
        });
        let p2_globals = serde_json::json!({
            "schema_version": 1,
            "groups": {
                "damageRules": {
                    "EnemyAtkVariance_Val": null,
                    "BuffsIgnoreBlock": false
                },
                "defenseRules": {}
            }
        });
        let p2_hit = serde_json::json!({
            "schema_version": 1,
            "triggers": {
                "TRIGGER_SLASH_LIGHT": {},
                "TRIGGER_SLASH_HEAVY": {
                    "damage_percent": 100.0,
                    "stagger_add": 15.0,
                    "stamina_cost": 9.0,
                    "stamina_cost_one_hand": 9.0,
                    "stamina_regen_freeze": 1.0
                }
            }
        });
        let p2_sheet = serde_json::json!({
            "schema_version": 1,
            "groups": {
                "charStats": { "focus": null, "strength": 7.0 },
                "deathRespawn": {
                    "Respawn_StartingLocation": { "Y": 9.0 },
                    "Respawn_DefaultLocation": { "X": 3.0, "Y": 4.0 }
                },
                "charAffixes": [{ "eid": "ADD_MAX_MP", "value": "5", "duration": "0", "property": "0" }]
            }
        });
        let p2_item_ext = serde_json::json!({
            "schema_version": 1,
            "items": {
                "sword": {
                    "fields": {
                        "StatScalingPhysical": { "dexterity": null, "wisdom": 1.0 },
                        "weaponSpellDamage": null
                    },
                    "affixes": [{ "eid": "MULT_ALL_TYPE_ATK", "value": "0.1", "duration": "0", "property": "0" }]
                }
            }
        });
        let p2_upgrades = serde_json::json!({
            "schema_version": 1,
            "groups": {
                "soldier": { "materials": [] },
                "drowned": {
                    "materials": [
                        { "name": "drowning_spark", "req_count": 2, "salt_cost": 500 }
                    ],
                    "items": ["sword"]
                }
            }
        });
        for (folder, creeds, letters, upgrades, globals_json, hit_json, sheet_json, item_ext_json) in [
            ("P1", &p1_creeds, &p1_letters, &p1_upgrades, &p1_globals, &p1_hit, &p1_sheet, &p1_item_ext),
            ("P2", &p2_creeds, &p2_letters, &p2_upgrades, &p2_globals, &p2_hit, &p2_sheet, &p2_item_ext),
        ] {
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::CREED_ITEMS_FILE,
                    &serde_json::to_vec(creeds).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::LETTER_SCALING_FILE,
                    &serde_json::to_vec(letters).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::LOOT_UPGRADES_FILE,
                    &serde_json::to_vec(upgrades).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::GLOBALS_FILE,
                    &serde_json::to_vec(globals_json).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::HIT_TABLE_FILE,
                    &serde_json::to_vec(hit_json).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::CHARACTER_SHEET_FILE,
                    &serde_json::to_vec(sheet_json).unwrap(),
                )
                .unwrap();
            app.preset_manager
                .save_preset_file(
                    folder,
                    crate::sidecars::ITEM_EXT_FILE,
                    &serde_json::to_vec(item_ext_json).unwrap(),
                )
                .unwrap();
            enable_at_bottom(&mut app, folder);
        }

        let creeds = app.merged_creed_items().unwrap();
        assert!(!creeds.creeds.contains_key("1"));
        assert_eq!(creeds.creeds["2"].alt_monster_str, "_p2");
        let letters = app.merged_letter_scaling().unwrap();
        assert!(!letters.entries.contains_key("S_Tier"));
        assert_eq!(letters.entries["A_Tier"], 3.5);
        let upgrades = app.merged_loot_upgrades().unwrap();
        assert!(!upgrades.groups.contains_key("soldier"));
        assert_eq!(upgrades.groups["drowned"].materials[0].salt_cost, 500);
        assert_eq!(upgrades.groups["drowned"].items, vec!["sword"]);
        let globals = app.merged_globals().unwrap();
        assert_eq!(
            globals.groups["damageRules"]["UsePlayerWeaponVariance"],
            false
        );
        assert!(globals.groups["damageRules"]
            .get("EnemyAtkVariance_Val")
            .is_none());
        assert_eq!(globals.groups["damageRules"]["BuffsIgnoreBlock"], false);
        assert!(!globals.groups.contains_key("defenseRules"));
        let hit_table = app.merged_hit_table().unwrap();
        assert!(!hit_table.triggers.contains_key("TRIGGER_SLASH_LIGHT"));
        assert_eq!(hit_table.triggers["TRIGGER_SLASH_MED"].damage_percent, 125.0);
        assert_eq!(hit_table.triggers["TRIGGER_SLASH_HEAVY"].stagger_add, 15.0);
        let sheet = app.merged_character_sheet().unwrap();
        assert_eq!(sheet.groups["charStats"]["health"], 120.0);
        assert_eq!(sheet.groups["charStats"]["strength"], 7.0);
        assert!(sheet.groups["charStats"].get("focus").is_none());
        assert_eq!(
            sheet.groups["deathRespawn"]["Respawn_StartingLocation"]["X"],
            1.0
        );
        assert_eq!(
            sheet.groups["deathRespawn"]["Respawn_StartingLocation"]["Y"],
            9.0
        );
        assert_eq!(sheet.groups["charAffixes"][0]["eid"], "ADD_MAX_MP");
        let item_ext = app.merged_item_ext().unwrap();
        assert_eq!(
            item_ext.items["sword"].fields["StatScalingPhysical"]["strength"],
            0.5
        );
        assert!(item_ext.items["sword"].fields["StatScalingPhysical"]
            .get("dexterity")
            .is_none());
        assert_eq!(
            item_ext.items["sword"].fields["StatScalingPhysical"]["wisdom"],
            1.0
        );
        assert!(!item_ext.items["sword"].fields.contains_key("weaponSpellDamage"));
        assert_eq!(item_ext.items["sword"].affixes[0].eid, "MULT_ALL_TYPE_ATK");

        let config_dir = game.join("BepInEx/config/amione.SaS1Resalter");
        crate::sidecars::write_creed_items(&config_dir, &creeds).unwrap();
        crate::sidecars::write_letter_scaling(&config_dir, &letters).unwrap();
        crate::sidecars::write_loot_upgrades(&config_dir, &upgrades).unwrap();
        crate::sidecars::write_globals(&config_dir, &globals).unwrap();
        crate::sidecars::write_hit_table(&config_dir, &hit_table).unwrap();
        crate::sidecars::write_character_sheet(&config_dir, &sheet).unwrap();
        crate::sidecars::write_item_ext(&config_dir, &item_ext).unwrap();
        assert!(config_dir.join(crate::sidecars::CREED_ITEMS_FILE).exists());
        assert!(config_dir.join(crate::sidecars::LETTER_SCALING_FILE).exists());
        assert!(config_dir.join(crate::sidecars::LOOT_UPGRADES_FILE).exists());
        assert!(config_dir.join(crate::sidecars::GLOBALS_FILE).exists());
        assert!(config_dir.join(crate::sidecars::HIT_TABLE_FILE).exists());
        assert!(config_dir.join(crate::sidecars::CHARACTER_SHEET_FILE).exists());
        assert!(config_dir.join(crate::sidecars::ITEM_EXT_FILE).exists());
        assert!(!game.join("loot.zls").exists());

        crate::sidecars::write_creed_items(
            &config_dir,
            &sas_parser::sidecars::CreedItemsFile::default(),
        )
        .unwrap();
        crate::sidecars::write_letter_scaling(
            &config_dir,
            &sas_parser::sidecars::LetterScalingFile::default(),
        )
        .unwrap();
        crate::sidecars::write_loot_upgrades(
            &config_dir,
            &sas_parser::sidecars::LootUpgradesFile::default(),
        )
        .unwrap();
        crate::sidecars::write_globals(&config_dir, &sas_parser::sidecars::GlobalsFile::default())
            .unwrap();
        crate::sidecars::write_hit_table(
            &config_dir,
            &sas_parser::sidecars::HitTableFile::default(),
        )
        .unwrap();
        crate::sidecars::write_character_sheet(
            &config_dir,
            &sas_parser::sidecars::CharacterSheetFile::default(),
        )
        .unwrap();
        crate::sidecars::write_item_ext(
            &config_dir,
            &sas_parser::sidecars::ItemExtFile::default(),
        )
        .unwrap();
        assert!(!config_dir.join(crate::sidecars::CREED_ITEMS_FILE).exists());
        assert!(!config_dir.join(crate::sidecars::LETTER_SCALING_FILE).exists());
        assert!(!config_dir.join(crate::sidecars::LOOT_UPGRADES_FILE).exists());
        assert!(!config_dir.join(crate::sidecars::GLOBALS_FILE).exists());
        assert!(!config_dir.join(crate::sidecars::HIT_TABLE_FILE).exists());
        assert!(!config_dir.join(crate::sidecars::CHARACTER_SHEET_FILE).exists());
        assert!(!config_dir.join(crate::sidecars::ITEM_EXT_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn generic_sidecars_merge_apply_and_leave_game_data_untouched() {
        let dir = std::env::temp_dir().join(format!(
            "resalinated-p0-sidecars-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("game");
        std::fs::create_dir_all(game.join("Loot/data")).unwrap();
        let loot_file = game.join("Loot/data/loot.zls");
        let loot_bytes = b"vanilla loot bytes".to_vec();
        std::fs::write(&loot_file, &loot_bytes).unwrap();
        let before = std::fs::read(&loot_file).unwrap();

        let presets = dir.join("presets");
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.active_game = Some(Game::Sas2);
        app.game_path = Some(game.clone());
        app.preset_manager = PresetManager::new_at(Game::Sas2, presets.clone());

        let p1 = serde_json::json!({
            "schema_version": 1,
            "settings": { "baseHP": 100, "dropRate": 1.0 }
        });
        let p2 = serde_json::json!({
            "schema_version": 1,
            "settings": { "baseHP": 120 }
        });
        app.preset_manager
            .save_preset_file("P1", "randomizer.json", &serde_json::to_vec(&p1).unwrap())
            .unwrap();
        enable_at_bottom(&mut app, "P1");
        app.preset_manager
            .save_preset_file("P2", "randomizer.json", &serde_json::to_vec(&p2).unwrap())
            .unwrap();
        enable_at_bottom(&mut app, "P2");
        app.preset_manager
            .save_preset_file("P3", "item_ext.json", &serde_json::to_vec(&serde_json::json!({"schema_version":1,"items":{"sword":{}}})).unwrap())
            .unwrap();

        let merged = app.merged_generic_sidecars().unwrap();
        let sheet = &merged["randomizer.json"];
        assert_eq!(sheet["settings"]["baseHP"], 120);
        assert_eq!(sheet["settings"]["dropRate"], 1.0);
        assert!(!merged.contains_key("item_ext.json"));

        let config_dir = game.join("BepInEx/config/amione.SaS2Resalter");
        app.write_generic_sidecars(&config_dir, &merged).unwrap();
        assert!(config_dir.join("randomizer.json").exists());
        assert!(!config_dir.join("item_ext.json").exists());
        assert_eq!(std::fs::read(&loot_file).unwrap(), before);

        app.write_generic_sidecars(&config_dir, &BTreeMap::new()).unwrap();
        assert!(!config_dir.join("randomizer.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sas1_mode_switch_popup_draws_cancel_and_ok() {
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
        app.pending_sas1_classic = Some(true);
        app.edit_folder_name = "ModeTest".into();
        let ctx = egui::Context::default();
        fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(text) => {
                    out.push(text.galley.job.text.clone());
                }
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect_text(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for frame in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 900.0),
                )),
                time: Some(frame as f64 * 0.1),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.show_sas1_mode_switch_popup(ui.ctx());
            });
            output.textures_delta.clear();
            if frame == 2 {
                for clipped in &output.shapes {
                    collect_text(&clipped.shape, &mut texts);
                }
            }
        }
        let joined = texts.join("\n");
        assert!(joined.contains("Switch to Classic?"), "texts: {joined:?}");
        assert!(joined.contains("Cancel"), "texts: {joined:?}");
        assert!(joined.contains("OK"), "texts: {joined:?}");
        assert_eq!(app.pending_sas1_classic, Some(true));
    }

    #[test]
    fn sas1_classic_switch_keeps_preset_info_and_reloads_loaded_preset() {
        let dir = std::env::temp_dir().join(format!("sas1-mode-switch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let presets = dir.join("presets");
        let game = dir.join("game");
        for variant in ["enhanced", "classic"] {
            std::fs::create_dir_all(game.join("loot/data").join(variant)).unwrap();
            std::fs::create_dir_all(game.join("monsters/data").join(variant)).unwrap();
            std::fs::create_dir_all(game.join("skilltree/data").join(variant)).unwrap();
        }
        std::fs::create_dir_all(game.join("texturesheet/data")).unwrap();
        crate::assets::set_test_working_root_override(Some(
            dir.join("config/sas-resalinated"),
        ));

        let vanilla_loot = Sas1LootCatalog {
            categories: vec![LootCategory::default(); LOOT_CATEGORIES],
        };
        let vanilla_monsters = Sas1MonsterCatalog::default();
        let sheets = sas_parser::sas1::TextureSheetCatalog::default();
        std::fs::write(
            game.join("texturesheet/data/master.zcm"),
            sheets.to_bytes().unwrap(),
        )
        .unwrap();
        let make_tree = |name: &str, img: i32| sas_parser::sas1::skilltree::SkillTreeCatalog {
            nodes: vec![sas_parser::sas1::skilltree::SkillNode {
                name: name.into(),
                ..Default::default()
            }],
            imgs: vec![sas_parser::sas1::skilltree::SkillImg {
                img,
                ..Default::default()
            }],
        };
        for (variant, img) in [("enhanced", 10), ("classic", 11)] {
            std::fs::write(
                game.join("loot/data")
                    .join(variant)
                    .join("loot.zlx"),
                vanilla_loot.to_bytes().unwrap(),
            )
            .unwrap();
            std::fs::write(
                game.join("monsters/data")
                    .join(variant)
                    .join("monsters.zox"),
                vanilla_monsters.to_bytes().unwrap(),
            )
            .unwrap();
            std::fs::write(
                game.join("skilltree/data")
                    .join(variant)
                    .join("skilltree.zsx"),
                make_tree(&format!("game_{variant}"), img)
                    .to_bytes()
                    .unwrap(),
            )
            .unwrap();
        }

        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
        app.active_game = Some(Game::Sas1);
        app.preset_manager = PresetManager::new_at(Game::Sas1, presets.clone());
        let meta = PresetMeta {
            name: "Mode Test".into(),
            version: "1.0.0".into(),
            author: "A".into(),
            description: "loaded".into(),
            editor_version: None,
            folder_override: true,
        };
        app.preset_manager
            .save_preset_meta("ModeTest", &meta)
            .unwrap();
        let mut preset_loot = vanilla_loot.clone();
        preset_loot.categories[0].items.push(Sas1LootDef {
            name: "preset_only".into(),
            category: 0,
            ..Default::default()
        });
        app.preset_manager
            .save_preset_loot("ModeTest", &preset_loot.to_bytes().unwrap())
            .unwrap();
        app.preset_manager
            .save_preset_file(
                "ModeTest",
                "monsters.zox",
                &vanilla_monsters.to_bytes().unwrap(),
            )
            .unwrap();
        for (variant, name, img) in [
            ("enhanced", "preset_enhanced", 20),
            ("classic", "preset_classic", 21),
        ] {
            let path = presets
                .join("ModeTest/assets/skilltree/data")
                .join(variant)
                .join("skilltree.zsx");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, make_tree(name, img).to_bytes().unwrap()).unwrap();
        }
        app.preset_manager.refresh();

        app.sas1.root = Some(game.clone());
        app.sas1.load(&game, false).unwrap();
        app.refresh_sas1_vanilla_preset();
        assert_eq!(app.editing_preset_name(), None);
        app.load_preset("ModeTest");
        assert_eq!(app.editing_preset_name(), Some("Mode Test"));
        assert_eq!(app.edit_folder_name, "ModeTest");
        assert_eq!(
            app.sas1.skilltree
                .catalog
                .as_ref()
                .unwrap()
                .nodes[0]
                .name,
            "preset_enhanced"
        );
        assert_eq!(
            app.sas1.skilltree.catalog.as_ref().unwrap().imgs[0].img,
            20
        );

        app.edit_meta.name = "Unsaved Name".into();
        app.edit_meta.description = "Unsaved description".into();
        app.folder_override_enabled = false;
        app.active_tab = Tab::SkillTree;

        app.request_sas1_classic_switch(false);
        assert!(app.pending_sas1_classic.is_none());
        app.request_sas1_classic_switch(true);
        assert_eq!(app.pending_sas1_classic, Some(true));
        app.pending_sas1_classic = None;
        assert!(!app.sas1.classic);

        app.request_sas1_classic_switch(true);
        app.confirm_sas1_mode_switch();
        assert!(app.pending_sas1_classic.is_none());
        assert!(app.sas1.classic);
        assert_eq!(app.edit_folder_name, "ModeTest");
        assert_eq!(app.edit_meta.name, "Unsaved Name");
        assert_eq!(app.edit_meta.description, "Unsaved description");
        assert!(!app.folder_override_enabled);
        assert_eq!(app.active_tab, Tab::SkillTree);
        assert!(app.sas1.loot.as_ref().unwrap().find("preset_only").is_some());
        assert_eq!(
            app.sas1.skilltree
                .catalog
                .as_ref()
                .unwrap()
                .nodes[0]
                .name,
            "preset_classic"
        );
        assert_eq!(
            app.sas1.skilltree.catalog.as_ref().unwrap().imgs[0].img,
            21
        );

        crate::assets::set_test_working_root_override(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preset_tab_guard_needs_folder_and_name() {
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        assert!(app.preset_tab_warning_needed());
        app.edit_folder_name = "Folder".into();
        assert!(app.preset_tab_warning_needed());
        app.edit_meta.name = "Preset".into();
        assert!(!app.preset_tab_warning_needed());
        app.edit_folder_name.clear();
        assert!(app.preset_tab_warning_needed());
        app.edit_folder_name = "Folder".into();
        app.edit_meta.name = "   ".into();
        assert!(app.preset_tab_warning_needed());
    }

    #[test]
    fn preset_tab_guard_intercepts_editor_tabs_until_decision() {
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.active_tab = Tab::Manager;
        app.apply_tab_bar_request(Tab::PresetInfo);
        assert_eq!(app.active_tab, Tab::PresetInfo);
        app.apply_tab_bar_request(Tab::Items);
        assert_eq!(app.active_tab, Tab::PresetInfo);
        assert_eq!(app.pending_preset_tab, Some(Tab::Items));
        app.apply_preset_tab_warning_choice(Some(PresetTabWarningChoice::Cancel));
        assert_eq!(app.active_tab, Tab::PresetInfo);
        assert!(app.pending_preset_tab.is_none());

        app.pending_preset_tab = Some(Tab::Items);
        app.apply_preset_tab_warning_choice(Some(PresetTabWarningChoice::Okay));
        assert_eq!(app.active_tab, Tab::Items);
        assert!(!app.preset_tab_warning_ignored);

        app.active_tab = Tab::PresetInfo;
        app.apply_tab_bar_request(Tab::Items);
        assert_eq!(app.pending_preset_tab, Some(Tab::Items));
        app.apply_preset_tab_warning_choice(Some(PresetTabWarningChoice::GoToPresetInfo));
        assert_eq!(app.active_tab, Tab::PresetInfo);
        assert!(app.focus_preset_name);

        app.apply_tab_bar_request(Tab::Items);
        app.apply_preset_tab_warning_choice(Some(PresetTabWarningChoice::GoToManager));
        assert_eq!(app.active_tab, Tab::Manager);
        assert!(app.pending_preset_tab.is_none());

        app.apply_tab_bar_request(Tab::Items);
        assert_eq!(app.pending_preset_tab, Some(Tab::Items));
        app.apply_preset_tab_warning_choice(Some(PresetTabWarningChoice::Ignore));
        assert_eq!(app.active_tab, Tab::Items);
        assert!(app.preset_tab_warning_ignored);
        app.apply_tab_bar_request(Tab::Monsters);
        assert_eq!(app.active_tab, Tab::Monsters);
        assert!(app.pending_preset_tab.is_none());
    }

    #[test]
    fn preset_tab_guard_allows_clicks_when_preset_is_loaded_and_named() {
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.active_tab = Tab::Manager;
        app.edit_folder_name = "Loaded".into();
        app.edit_meta.name = "My Preset".into();
        app.apply_tab_bar_request(Tab::Items);
        assert_eq!(app.active_tab, Tab::Items);
        assert!(app.pending_preset_tab.is_none());
    }

    #[test]
    fn preset_tab_warning_popup_draws_message_and_buttons() {
        let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
        app.pending_preset_tab = Some(Tab::Items);
        let ctx = egui::Context::default();
        fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(text) => {
                    out.push(text.galley.job.text.clone());
                }
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect_text(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for frame in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 900.0),
                )),
                time: Some(frame as f64 * 0.1),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.show_preset_tab_warning_popup(ui.ctx());
            });
            output.textures_delta.clear();
            if frame == 2 {
                for clipped in &output.shapes {
                    collect_text(&clipped.shape, &mut texts);
                }
            }
        }
        let joined = texts.join("\n");
        assert!(
            joined.contains("You haven't loaded or saved a preset, this might discard your changes"),
            "texts: {joined:?}"
        );
        assert!(joined.contains("Okay"), "texts: {joined:?}");
        assert!(joined.contains("Go to Manager"), "texts: {joined:?}");
        assert!(joined.contains("Go to preset info"), "texts: {joined:?}");
        assert!(joined.contains("Ignore"), "texts: {joined:?}");
        assert_eq!(app.pending_preset_tab, Some(Tab::Items));
    }
}
