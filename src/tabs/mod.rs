pub mod animations;
pub mod charclasses;
pub mod artifacts;
pub mod hazeburnt_spawns;
pub mod icon_picker;
pub mod images;
pub mod items;
pub mod manager;
pub mod monster_grid;
pub mod monsters;
pub mod multisel;
pub mod preset_info;
pub mod projectiles;
pub mod sheet_widgets;
pub mod shop;
pub mod skilltree;
pub mod skilltree_sas2;
pub mod spell_editor_support;
pub mod spell_nodes;
pub mod spells;
pub mod talismans;
pub mod textures;
pub mod utils;

#[derive(Clone, Copy, PartialEq)]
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
    Talismans,
    Artifacts,
    Projectiles,
    HazeburntSpawns,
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
            Tab::Images => "Images",
            Tab::Shop => "Shop",
            Tab::Spells => "Spells",
            Tab::CharClasses => "CharClasses",
            Tab::SkillTree => "SkillTree",
            Tab::Talismans => "Talismans",
            Tab::Artifacts => "Artifacts",
            Tab::Projectiles => "Projectiles",
            Tab::HazeburntSpawns => "HazeburntSpawns",
        }
    }
}

/// A row of tab buttons in the editor's tab style, shared by every game.
pub fn tab_bar<T: PartialEq + Copy>(
    ui: &mut eframe::egui::Ui,
    font_size: f32,
    active: &mut T,
    tabs: &[(T, &str)],
) {
    for &(tab, label) in tabs {
        ui.selectable_value(
            active,
            tab,
            eframe::egui::RichText::new(label).size(font_size),
        );
    }
}
