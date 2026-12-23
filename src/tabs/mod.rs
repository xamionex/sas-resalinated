pub mod animations;
pub mod charclasses;
pub mod artifacts;
pub mod character_sheet;
pub mod consumable_scripts;
pub mod creed_items;
pub mod custom_maps_sas2;
pub mod globals;
pub mod hazeburnt_spawns;
pub mod mage_spawns;
pub mod helpers;
pub mod hitbox;
pub mod hit_table;
pub mod icon_picker;
pub mod images;
pub mod item_bonus;
pub mod bonus_value;
pub mod item_bonus_sas2;
pub mod item_ext;
pub mod item_picker;
pub mod items;
pub mod manager;
pub mod map;
pub mod map_sas2;
pub mod map_sprites;
pub mod monster_grid;
pub mod monsters;
pub mod multisel;
pub mod part_canvas;
pub mod picker;
pub mod preset_info;
pub mod projectiles;
pub mod projectile_rules;
pub mod randomizer;
pub mod templates;
pub mod sheet_widgets;
pub mod shop;
pub mod skill_picker;
pub mod skilltree;
pub mod skilltree_sas2;
pub mod skilltree_sas2_localization;
pub mod spell_editor_support;
pub mod spell_nodes;
pub mod spells;
pub mod talismans;
pub mod textures;
pub mod transform;
pub mod upgrade_materials;
pub mod utils;
pub mod weapon_classes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    PresetInfo,
    Items,
    Manager,
    Monsters,
    Textures,
    Animations,
    Images,
    Shop,
    Spells,
    CharClasses,
    SkillTree,
    Map,
    MapSprites,
    Talismans,
    Artifacts,
    Projectiles,
    Pierce,
    HazeburntSpawns,
    MageSpawns,
    CreedItems,
    Helpers,
    Globals,
    HitTable,
    CharacterSheet,
    WeaponClasses,
}

impl Tab {
    /// Short name used by diagnostics (frame-time log).
    pub fn name(&self) -> &'static str {
        match self {
            Tab::PresetInfo => "PresetInfo",
            Tab::Items => "Items",
            Tab::Manager => "Manager",
            Tab::Monsters => "Monsters",
            Tab::Textures => "Textures",
            Tab::Animations => "Animations",
            Tab::Images => "Item Icons",
            Tab::Shop => "Shop",
            Tab::Spells => "Spells",
            Tab::CharClasses => "CharClasses",
            Tab::SkillTree => "SkillTree",
            Tab::Map => "Map",
            Tab::MapSprites => "MapSprites",
            Tab::Talismans => "Talismans",
            Tab::Artifacts => "Artifacts",
            Tab::Projectiles => "Projectiles",
            Tab::Pierce => "Pierce",
            Tab::HazeburntSpawns => "HazeburntSpawns",
            Tab::MageSpawns => "MageSpawns",
            Tab::CreedItems => "CreedItems",
            Tab::Helpers => "Scaling & Upgrades",
            Tab::Globals => "Globals",
            Tab::HitTable => "HitTable",
            Tab::CharacterSheet => "CharacterSheet",
            Tab::WeaponClasses => "WeaponClasses",
        }
    }
}

/// Group label for the item, gear, shop, scaling and icon tabs.
pub const ITEMS_TAB_GROUP: &str = "Items";
/// Group label for the player character tabs.
pub const PLAYER_TAB_GROUP: &str = "Player";
/// Group label for the monster and animation tabs.
pub const CREATURES_TAB_GROUP: &str = "Creatures";
/// Group label for the spell, projectile, hit and global rule tabs.
pub const COMBAT_TAB_GROUP: &str = "Combat";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TabEntry {
    pub tab: Tab,
    pub label: &'static str,
    pub group: Option<&'static str>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TabControl {
    Tab(TabEntry),
    Group {
        label: &'static str,
        members: Vec<TabEntry>,
    },
}

/// Rects of the tab widgets drawn this frame, used for hover hit testing in tests.
#[derive(Clone, Debug, Default)]
pub struct TabBarLayout {
    pub tabs: Vec<(Tab, eframe::egui::Rect)>,
    pub groups: Vec<(&'static str, eframe::egui::Rect)>,
}

const TAB_ENTRIES: [TabEntry; 25] = [
    TabEntry {
        tab: Tab::Manager,
        label: "Manager",
        group: None,
    },
    TabEntry {
        tab: Tab::PresetInfo,
        label: "Preset Info",
        group: None,
    },
    TabEntry {
        tab: Tab::Items,
        label: "Items",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::WeaponClasses,
        label: "Weapon Classes",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Talismans,
        label: "Talisman Boosts",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Artifacts,
        label: "Artifact Boosts",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::CreedItems,
        label: "Creed Items",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Shop,
        label: "Shop",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Helpers,
        label: "Scaling & Upgrades",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Images,
        label: "Item Icons",
        group: Some(ITEMS_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::CharacterSheet,
        label: "Character Sheet",
        group: Some(PLAYER_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::CharClasses,
        label: "Character Classes",
        group: Some(PLAYER_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::SkillTree,
        label: "Skill Tree",
        group: Some(PLAYER_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Monsters,
        label: "Monsters",
        group: Some(CREATURES_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Animations,
        label: "Animations",
        group: Some(CREATURES_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::HazeburntSpawns,
        label: "Hazeburnt Spawns",
        group: Some(CREATURES_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::MageSpawns,
        label: "Mage Spawns",
        group: Some(CREATURES_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Spells,
        label: "Spells",
        group: Some(COMBAT_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Projectiles,
        label: "Projectiles",
        group: Some(COMBAT_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Pierce,
        label: "Pierce",
        group: Some(COMBAT_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::HitTable,
        label: "Hit Table",
        group: Some(COMBAT_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Globals,
        label: "Globals",
        group: Some(COMBAT_TAB_GROUP),
    },
    TabEntry {
        tab: Tab::Map,
        label: "Map",
        group: None,
    },
    TabEntry {
        tab: Tab::MapSprites,
        label: "Map Sprites",
        group: None,
    },
    TabEntry {
        tab: Tab::Textures,
        label: "Textures",
        group: None,
    },
];

fn game_supports_tab(game: sas_parser::Game, tab: Tab) -> bool {
    match game {
        sas_parser::Game::Sas1 => !matches!(
            tab,
            Tab::Talismans
                | Tab::Artifacts
                | Tab::HazeburntSpawns
                | Tab::MageSpawns
                | Tab::WeaponClasses
                | Tab::Pierce
        ),
        sas_parser::Game::Sas2 => !matches!(
            tab,
            Tab::CreedItems | Tab::HitTable
        ),
    }
}

/// Tab entries in fixed display order for a game. Group members stay adjacent to their group.
pub fn game_tabs(game: sas_parser::Game) -> Vec<TabEntry> {
    TAB_ENTRIES
        .into_iter()
        .filter(|entry| game_supports_tab(game, entry.tab))
        .collect()
}

/// Collapse groups with at least two visible members into a dropdown control.
/// A group with only one available member stays a normal tab.
pub fn tab_controls(entries: &[TabEntry]) -> Vec<TabControl> {
    let mut controls = Vec::new();
    let mut seen_groups: Vec<&'static str> = Vec::new();
    for entry in entries {
        let Some(group) = entry.group else {
            controls.push(TabControl::Tab(*entry));
            continue;
        };
        if seen_groups.contains(&group) {
            continue;
        }
        seen_groups.push(group);
        let members: Vec<TabEntry> = entries
            .iter()
            .copied()
            .filter(|candidate| candidate.group == Some(group))
            .collect();
        if members.len() >= 2 {
            controls.push(TabControl::Group {
                label: group,
                members,
            });
        } else {
            for member in members {
                controls.push(TabControl::Tab(member));
            }
        }
    }
    controls
}

#[derive(Clone, Copy, Default)]
struct TabBarState {
    open: Option<&'static str>,
    suppress_hover: Option<&'static str>,
}

/// Tab buttons for the active game. Expects a wrapping layout (for example
/// `ui.horizontal_wrapped`) so inline tabs flow onto additional lines.
///
/// With `use_dropdown_tabs` on, grouped tabs collapse under one parent button
/// ("Items", "Player", "Creatures" and "Combat") whose dropdown opens on hover or click.
/// With it off, every tab is shown inline in the same grouped order.
pub fn tab_bar(
    ui: &mut eframe::egui::Ui,
    font_size: f32,
    active: &mut Tab,
    game: sas_parser::Game,
    use_dropdown_tabs: bool,
) -> TabBarLayout {
    use eframe::egui::{self, Align, Layout, RichText};

    let entries = game_tabs(game);
    let mut layout = TabBarLayout::default();
    let state_id = ui.make_persistent_id("resalinated_tab_bar_state");
    if !use_dropdown_tabs {
        ui.memory_mut(|memory| {
            memory.data.insert_temp(state_id, TabBarState::default());
        });
        for entry in &entries {
            let response = ui.selectable_value(
                active,
                entry.tab,
                RichText::new(entry.label).size(font_size),
            );
            layout.tabs.push((entry.tab, response.rect));
        }
        return layout;
    }

    let controls = tab_controls(&entries);
    let state: TabBarState = ui
        .memory(|memory| memory.data.get_temp(state_id))
        .unwrap_or_default();
    let pointer_pos = ui.ctx().pointer_hover_pos();
    let mut next_open = state.open;
    let mut next_suppress = state.suppress_hover;
    let mut selected_member = false;
    let mut groups_to_render = Vec::new();

    for control in controls {
        match control {
            TabControl::Tab(entry) => {
                let response = ui.selectable_value(
                    active,
                    entry.tab,
                    RichText::new(entry.label).size(font_size),
                );
                if response.clicked() {
                    next_open = None;
                    next_suppress = None;
                }
                layout.tabs.push((entry.tab, response.rect));
            }
            TabControl::Group { label, members } => {
                let active_in_group = members.iter().any(|member| member.tab == *active);
                let response =
                    ui.selectable_label(active_in_group, RichText::new(label).size(font_size));
                if next_suppress == Some(label) && !response.hovered() {
                    next_suppress = None;
                }
                if response.clicked() {
                    next_open = Some(label);
                    next_suppress = None;
                } else if response.hovered() && next_suppress != Some(label) {
                    next_open = Some(label);
                }
                layout.groups.push((label, response.rect));
                groups_to_render.push((label, response, members));
            }
        }
    }

    for (label, response, members) in groups_to_render {
        let is_open = next_open == Some(label) && !selected_member;
        let min_width = response.rect.width();
        let popup = egui::Popup::from_response(&response)
            .id(ui.make_persistent_id(("resalinated_tab_group_popup", label)))
            .open(is_open)
            .layout(Layout::top_down_justified(Align::Min))
            .gap(0.0)
            .frame(egui::Frame::popup(ui.style()))
            .show(|ui| {
                ui.set_min_width(min_width);
                for member in &members {
                    let selected = *active == member.tab;
                    let member_response =
                        ui.selectable_label(selected, RichText::new(member.label).size(font_size));
                    if is_open {
                        layout.tabs.push((member.tab, member_response.rect));
                    }
                    if member_response.clicked() {
                        *active = member.tab;
                        selected_member = true;
                    }
                }
            });
        if is_open && !selected_member {
            let over_parent = pointer_pos.is_some_and(|pos| response.rect.contains(pos));
            let over_popup = pointer_pos.is_some_and(|pos| {
                popup
                    .as_ref()
                    .is_some_and(|inner| inner.response.rect.contains(pos))
            });
            if pointer_pos.is_some() && !over_parent && !over_popup {
                if next_open == Some(label) {
                    next_open = None;
                }
            }
        }
    }

    if ui.input(|input| input.key_pressed(egui::Key::Escape)) && next_open.is_some() {
        next_suppress = next_open;
        next_open = None;
    }
    if selected_member {
        next_open = None;
        next_suppress = None;
    }
    ui.memory_mut(|memory| {
        memory.data.insert_temp(
            state_id,
            TabBarState {
                open: next_open,
                suppress_hover: next_suppress,
            },
        );
    });
    layout
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::Game;

    fn labels(entries: &[TabEntry]) -> Vec<&'static str> {
        entries.iter().map(|entry| entry.label).collect()
    }

    #[test]
    fn sas2_inline_order_places_group_members_together() {
        assert_eq!(
            labels(&game_tabs(Game::Sas2)),
            vec![
                "Manager",
                "Preset Info",
                "Items",
                "Weapon Classes",
                "Talisman Boosts",
                "Artifact Boosts",
                "Shop",
                "Scaling & Upgrades",
                "Item Icons",
                "Character Sheet",
                "Character Classes",
                "Skill Tree",
                "Monsters",
                "Animations",
                "Hazeburnt Spawns",
                "Mage Spawns",
                "Spells",
                "Projectiles",
                "Pierce",
                "Globals",
                "Map",
                "Map Sprites",
                "Textures",
            ]
        );
    }

    #[test]
    fn sas1_filters_unavailable_tabs_in_the_same_group_order() {
        assert_eq!(
            labels(&game_tabs(Game::Sas1)),
            vec![
                "Manager",
                "Preset Info",
                "Items",
                "Creed Items",
                "Shop",
                "Scaling & Upgrades",
                "Item Icons",
                "Character Sheet",
                "Character Classes",
                "Skill Tree",
                "Monsters",
                "Animations",
                "Spells",
                "Projectiles",
                "Hit Table",
                "Globals",
                "Map",
                "Map Sprites",
                "Textures",
            ]
        );
    }

    #[test]
    fn dropdown_controls_collapse_groups_and_keep_members_in_order() {
        let controls = tab_controls(&game_tabs(Game::Sas2));
        let summary: Vec<String> = controls
            .iter()
            .map(|control| match control {
                TabControl::Tab(entry) => entry.label.to_string(),
                TabControl::Group { label, members } => {
                    format!("{label}: {}", labels(members).join(", "))
                }
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                "Manager",
                "Preset Info",
                "Items: Items, Weapon Classes, Talisman Boosts, Artifact Boosts, Shop, Scaling & Upgrades, Item Icons",
                "Player: Character Sheet, Character Classes, Skill Tree",
                "Creatures: Monsters, Animations, Hazeburnt Spawns, Mage Spawns",
                "Combat: Spells, Projectiles, Pierce, Globals",
                "Map",
                "Map Sprites",
                "Textures",
            ]
        );
    }

    #[test]
    fn sas1_dropdown_controls_filter_group_members() {
        let controls = tab_controls(&game_tabs(Game::Sas1));
        let summary: Vec<String> = controls
            .iter()
            .map(|control| match control {
                TabControl::Tab(entry) => entry.label.to_string(),
                TabControl::Group { label, members } => {
                    format!("{label}: {}", labels(members).join(", "))
                }
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                "Manager",
                "Preset Info",
                "Items: Items, Creed Items, Shop, Scaling & Upgrades, Item Icons",
                "Player: Character Sheet, Character Classes, Skill Tree",
                "Creatures: Monsters, Animations",
                "Combat: Spells, Projectiles, Hit Table, Globals",
                "Map",
                "Map Sprites",
                "Textures",
            ]
        );
    }
}
