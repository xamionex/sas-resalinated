//! Spells tab: modify magic items, extended spell definitions, custom spells and their scripts.

use crate::app::ResalinatedApp;
use crate::projectile_rules::{BUILTINS, ELEMENTS, Field, Icon, ProjectilesFile};
use crate::script::graph::starter_graph_script;
use crate::spell_assets::SpellSheetCell;
use crate::spell_weapons::{
    WEAPON_MAGIC_SLOT_LABELS, assign_spell_to_weapon_slot, clear_spell_from_all_weapons,
    clear_weapon_slot, has_weapon_magic_slots, slot_letter, weapon_slots, weapons_using_spell,
};
use crate::spells::{SpellDef, SpellScriptsFile, add_sas1_spell, add_sas2_spell, unique_name};
use crate::tabs::picker::ChoiceEntry;
use eframe::egui;
use egui::{Color32, Ui};
use sas_parser::Game;
use std::collections::HashMap;

const TAG_SAS1_CAST_FLAGS: &str = "spell_sas1_cast_flags";
const TAG_SAS2_SPELL_CLASS: &str = "spell_sas2_class";

/// Names from the game's LootEdit.loot.Magic FLAGS_* constants.
const SPELL_CAST_FLAG_NAMES: [&str; 46] = [
    "Bolt",
    "Great Bolt",
    "Missile",
    "Great Missile",
    "Heal",
    "Great Heal",
    "Regenerate",
    "Fireball",
    "Great Fireball",
    "Storm",
    "Great Storm",
    "Buff Weapon",
    "Great Buff Weapon",
    "Buff Shield",
    "Great Buff Shield",
    "Protection",
    "Great Protection",
    "Cure",
    "Great Cure",
    "Ball",
    "Great Ball",
    "Light",
    "Orbiters",
    "Satellite",
    "Ghost Wing",
    "Turret",
    "Poison Buff",
    "Vision Buff",
    "Rapid",
    "Great Rapid",
    "Dragonfire",
    "Flashfire",
    "Holy Orbiters",
    "Bandage",
    "Will Buff",
    "Phys Protect",
    "Mag Protect",
    "Cleanse",
    "Firestar",
    "Poison Gas",
    "Witch Swarm",
    "Witch Laser",
    "Revive",
    "Stars",
    "Starfall",
    "Hover Blade",
];

fn cast_flag_entries() -> Vec<ChoiceEntry> {
    SPELL_CAST_FLAG_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| ChoiceEntry::new(index as i32, *name))
        .collect()
}

fn spell_class_entries() -> Vec<ChoiceEntry> {
    (0..=10)
        .map(|value| {
            let label = if value == 0 {
                "None".to_string()
            } else {
                format!("Level {}", value)
            };
            ChoiceEntry::new(value, label)
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct SpellUiState {
    pub selected: Option<String>,
    pub search: String,
    pub show_modified_only: bool,
    pub status: Option<String>,
    /// Spell whose icon picker modal is open.
    pub icon_picker_spell: Option<String>,
    /// Search filter of the SaS2 "Equip on weapon" panel.
    pub weapon_search: String,
    /// Spell Assets editor window state.
    pub assets_open: bool,
    pub assets_new_texture: String,
    pub assets_new_sheet: String,
    pub assets_selected_texture: Option<String>,
    pub assets_selected_sheet: Option<String>,
    pub assets_preview_playing: bool,
    pub assets_preview_time: f64,
    pub assets_preview_frame: usize,
    pub assets_status: Option<String>,
}

#[derive(Clone)]
struct SpellRow {
    name: String,
    title: String,
    img: i32,
    has_script: bool,
    modified: bool,
}

fn sas1_spell_item<'a>(
    loot: &'a sas_parser::sas1::LootCatalog,
    name: &str,
) -> Option<&'a sas_parser::sas1::LootDef> {
    loot.categories
        .iter()
        .flat_map(|c| c.items.iter())
        .find(|i| i.name == name)
}

fn sas2_spell_item<'a>(
    cat: &'a sas_parser::loot_catalog::LootCatalog,
    name: &str,
) -> Option<&'a sas_parser::loot_catalog::LootDef> {
    cat.loot_defs.iter().find(|d| d.name == name)
}

fn spell_modified(app: &ResalinatedApp, game: Game, name: &str) -> bool {
    let base_changed = match game {
        Game::Sas1 => {
            let Some(loot) = &app.sas1.loot else {
                return false;
            };
            let Some(item) = sas1_spell_item(loot, name) else {
                return true;
            };
            let vanilla = app
                .sas1
                .vanilla_loot
                .as_ref()
                .and_then(|v| sas1_spell_item(v, name));
            match vanilla {
                Some(v) => item != v,
                None => true,
            }
        }
        _ => {
            let Some(cat) = &app.working_catalog else {
                return false;
            };
            let Some(item) = sas2_spell_item(cat, name) else {
                return true;
            };
            let vanilla = app
                .vanilla_catalog
                .as_ref()
                .and_then(|v| sas2_spell_item(v, name));
            match vanilla {
                Some(v) => item.to_bytes().ok() != v.to_bytes().ok(),
                None => true,
            }
        }
    };
    let def_changed = app
        .spell_defs
        .spells
        .get(name)
        .is_some_and(|d| !d.is_default());
    base_changed || def_changed
}

fn collect_rows(app: &ResalinatedApp) -> Vec<SpellRow> {
    let game = app.active_game.unwrap_or(Game::Sas2);
    let mut rows = Vec::new();
    match game {
        Game::Sas1 => {
            if let Some(loot) = &app.sas1.loot
                && let Some(category) = loot.categories.get(5)
            {
                for item in &category.items {
                    let title = item.title.first().cloned().unwrap_or_default();
                    let has_script = app
                        .spell_defs
                        .spells
                        .get(&item.name)
                        .is_some_and(|d| !d.script_id.is_empty());
                    rows.push(SpellRow {
                        name: item.name.clone(),
                        title: if title.is_empty() {
                            item.name.clone()
                        } else {
                            title
                        },
                        img: item.img,
                        has_script,
                        modified: spell_modified(app, game, &item.name),
                    });
                }
            }
        }
        _ => {
            if let Some(cat) = &app.working_catalog {
                for item in cat.loot_defs.iter().filter(|d| d.type_ == 7) {
                    let title = item.title.first().cloned().unwrap_or_default();
                    let has_script = app
                        .spell_defs
                        .spells
                        .get(&item.name)
                        .is_some_and(|d| !d.script_id.is_empty());
                    rows.push(SpellRow {
                        name: item.name.clone(),
                        title: if title.is_empty() {
                            item.name.clone()
                        } else {
                            title
                        },
                        img: item.img,
                        has_script,
                        modified: spell_modified(app, game, &item.name),
                    });
                }
            }
        }
    }
    rows
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let game = app.active_game.unwrap_or(Game::Sas2);
    let has_catalog = match game {
        Game::Sas1 => app.sas1.loot.is_some(),
        Game::Sas2 => app.working_catalog.is_some(),
    };
    if !has_catalog {
        crate::tabs::utils::not_loaded(ui, "Load the game folder first.");
        return;
    }
    if let Some(game_path) = app.game_path.clone() {
        match game {
            Game::Sas1 => {
                app.sas1.ensure_atlas(ui.ctx());
                let base = crate::assets::working_root_for(Game::Sas1);
                app.sas1
                    .image_editor
                    .ensure_loaded(ui.ctx(), &game_path, Game::Sas1, &base);
            }
            _ => {
                let base = crate::assets::working_root_for(Game::Sas2);
                app.image_editor
                    .ensure_loaded(ui.ctx(), &game_path, Game::Sas2, &base);
            }
        }
    }

    let rows = collect_rows(app);
    let filter = app.spells_ui.search.trim().to_lowercase();
    let mut action: Option<&'static str> = None;
    egui::Panel::left("spells_list_panel")
        .resizable(true)
        .default_size(280.0)
        .show(ui, |ui| {
            ui.heading("Spells");
            ui.horizontal(|ui| {
                ui.label("Search");
                ui.text_edit_singleline(&mut app.spells_ui.search);
            });
            ui.horizontal(|ui| {
                if ui
                    .button("New spell")
                    .on_hover_text("Append a custom spell to the catalog and create a starter script")
                    .clicked()
                {
                    action = Some("new");
                }
                let can_clone = app.spells_ui.selected.is_some();
                if ui
                    .add_enabled(can_clone, egui::Button::new("Clone"))
                    .on_hover_text("Clone the selected spell and its script under a new name")
                    .clicked()
                {
                    action = Some("clone");
                }
            });
            if ui.button("Spell Assets...").on_hover_text("Edit custom spell textures and sprite sheets").clicked() {
                app.spells_ui.assets_open = true;
            }
            ui.checkbox(&mut app.spells_ui.show_modified_only, "Show only modified");
            if let Some(status) = &app.spells_ui.status {
                ui.colored_label(Color32::LIGHT_GREEN, status);
            }
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for row in &rows {
                    if app.spells_ui.show_modified_only && !row.modified {
                        continue;
                    }
                    let hay = format!("{} {}", row.name, row.title).to_lowercase();
                    if !filter.is_empty() && !hay.contains(&filter) {
                        continue;
                    }
                    let selected = app.spells_ui.selected.as_deref() == Some(row.name.as_str());
                    let label = format!(
                        "{}{} ({}){}",
                        row.title,
                        if row.has_script { " [script]" } else { "" },
                        row.name,
                        if row.modified { " *" } else { "" }
                    );
                    ui.horizontal(|ui| {
                        let (atlas, editor) = match game {
                            Game::Sas1 => (
                                app.sas1.item_atlas.as_ref(),
                                Some(&app.sas1.image_editor),
                            ),
                            _ => (app.item_atlas.as_ref(), Some(&app.image_editor)),
                        };
                        let _ = crate::tabs::icon_picker::icon_for_img(
                            ui,
                            atlas,
                            editor,
                            row.img,
                            20.0,
                        );
                        if ui.selectable_label(selected, label).clicked() {
                            app.spells_ui.selected = Some(row.name.clone());
                            app.spells_ui.weapon_search.clear();
                            app.spells_ui.icon_picker_spell = None;
                            crate::tabs::spell_nodes::clear_edit_state(&mut app.spell_editor);
                        }
                    });
                }
            });
        });

    if let Some(name) = &app.spells_ui.selected
        && !rows.iter().any(|row| row.name == *name)
    {
        app.spells_ui.selected = None;
    }
    // The dropdowns are on the right, everything else about the spell is in the middle.
    egui::Panel::right("spells_details_panel")
        .resizable(true)
        .default_size(ui.available_width() * 0.5)
        .size_range(250.0..=(ui.available_width() - 250.0).max(250.0))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                if let Some(name) = app.spells_ui.selected.clone() {
                    show_spell_dropdowns(app, ui, game, &name);
                }
            });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            if let Some(name) = app.spells_ui.selected.clone() {
                show_spell_general(app, ui, game, &name);
            } else {
                ui.label("Select a spell or create a new one.");
            }
        });
    });

    match action {
        Some("new") => {
            let result = match game {
                Game::Sas1 => app
                    .sas1
                    .loot
                    .as_mut()
                    .ok_or_else(|| "No catalog".to_string())
                    .and_then(|loot| add_sas1_spell(loot, None)),
                _ => app
                    .working_catalog
                    .as_mut()
                    .ok_or_else(|| "No catalog".to_string())
                    .and_then(|cat| add_sas2_spell(cat, None)),
            };
            match result {
                Ok(name) => {
                    let script_id = format!("{}_script", name);
                    app.spell_scripts.scripts.insert(
                        script_id.clone(),
                        starter_graph_script(&script_id, &format!("{} script", name)),
                    );
                    app.spell_defs.spells.insert(
                        name.clone(),
                        SpellDef {
                            script_id,
                            ..Default::default()
                        },
                    );
                    app.spells_ui.selected = Some(name.clone());
                    app.spells_ui.weapon_search.clear();
                    app.spells_ui.icon_picker_spell = None;
                    app.spells_ui.status = Some(format!("Added {}", name));
                    app.spell_editor.snapshot = None;
                    app.spell_editor.snapshot_for = None;
                    crate::tabs::spell_nodes::clear_editor_for_new_script(&mut app.spell_editor);
                }
                Err(e) => app.spells_ui.status = Some(e),
            }
        }
        Some("clone") => {
            if let Some(src_name) = app.spells_ui.selected.clone() {
                match clone_spell(app, game, &src_name) {
                    Ok(new_name) => {
                        app.spells_ui.selected = Some(new_name.clone());
                        app.spells_ui.weapon_search.clear();
                        app.spells_ui.icon_picker_spell = None;
                        app.spells_ui.status = Some(format!("Cloned to {}", new_name));
                        app.spell_editor.snapshot = None;
                        app.spell_editor.snapshot_for = None;
                        crate::tabs::spell_nodes::clear_editor_for_new_script(&mut app.spell_editor);
                    }
                    Err(e) => app.spells_ui.status = Some(e),
                }
            }
        }
        _ => {}
    }

    show_spell_icon_picker(app, ui.ctx(), game);
    show_spell_assets_window(app, ui.ctx(), game);
    crate::tabs::spell_nodes::show_overlay(app, ui.ctx());
}

fn clone_spell(app: &mut ResalinatedApp, game: Game, src_name: &str) -> Result<String, String> {
    let new_name = match game {
        Game::Sas1 => {
            let loot = app.sas1.loot.as_mut().ok_or("No catalog")?;
            let existing = loot
                .categories
                .iter()
                .flat_map(|c| c.items.iter().map(|i| i.name.as_str()));
            let new_name = unique_name(existing, &format!("{}_copy", src_name));
            let src = loot
                .categories
                .iter()
                .flat_map(|c| c.items.iter())
                .find(|i| i.name == src_name)
                .cloned()
                .ok_or("Spell item not found")?;
            let mut clone = src;
            clone.name = new_name.clone();
            let category = clone.category.max(0) as usize;
            loot.categories[category].items.push(clone);
            new_name
        }
        _ => {
            let cat = app.working_catalog.as_mut().ok_or("No catalog")?;
            let existing = cat.loot_defs.iter().map(|d| d.name.as_str());
            let new_name = unique_name(existing, &format!("{}_copy", src_name));
            let src = cat
                .loot_defs
                .iter()
                .find(|d| d.name == src_name)
                .cloned()
                .ok_or("Spell item not found")?;
            let mut clone = src;
            clone.name = new_name.clone();
            let idx = cat.loot_defs.len();
            cat.by_name.insert(new_name.clone(), idx);
            cat.loot_defs.push(clone);
            new_name
        }
    };
    let mut def = app
        .spell_defs
        .spells
        .get(src_name)
        .cloned()
        .unwrap_or_default();
    if !def.script_id.is_empty() {
        let new_script_id = format!("{}_script", new_name);
        if let Some(mut script) = app.spell_scripts.scripts.get(&def.script_id).cloned() {
            script.id = new_script_id.clone();
            script.name = format!("{} script", new_name);
            app.spell_scripts.scripts.insert(new_script_id.clone(), script);
        }
        def.script_id = new_script_id;
    }
    if !def.is_default() {
        app.spell_defs.spells.insert(new_name.clone(), def);
    }
    Ok(new_name)
}

/// The right panel: the item and the definition of the spell.
fn show_spell_dropdowns(app: &mut ResalinatedApp, ui: &mut Ui, game: Game, name: &str) {
    egui::CollapsingHeader::new("Base spell item").default_open(true).show(ui, |ui| {
        show_base_item(ui, app, game, name);
    });
    ui.separator();

    let mut def = app
        .spell_defs
        .spells
        .get(name)
        .cloned()
        .unwrap_or_default();
    let before = def.clone();
    egui::CollapsingHeader::new("Extended spell definition").default_open(true).show(ui, |ui| {
        show_extended_def(
            ui,
            game,
            &mut def,
            name,
            &mut app.spell_scripts,
            &mut app.spells_ui,
        );
        if game == Game::Sas1 {
            show_projectile(ui, &mut app.projectile_rules.file, name);
        }
    });
    if def != before {
        def.prune_defaults();
        if def.is_default() {
            app.spell_defs.spells.remove(name);
        } else {
            app.spell_defs.spells.insert(name.to_string(), def);
        }
    }
}

/// The middle: icon, weapons and script of the spell.
fn show_spell_general(app: &mut ResalinatedApp, ui: &mut Ui, game: Game, name: &str) {
    let mut removed = false;
    let mut revert = false;
    ui.horizontal_wrapped(|ui| {
        ui.heading(name);
        if is_vanilla_spell(app, game, name) {
            let modified = spell_modified(app, game, name);
            if ui
                .add_enabled(modified, egui::Button::new("Revert spell"))
                .on_hover_text("Restore the vanilla spell item, clear the extended definition and detach the script")
                .clicked()
            {
                revert = true;
            }
        } else if ui.button("Remove custom spell").clicked() {
            remove_custom_spell(app, game, name);
            removed = true;
        }
    });
    if removed {
        return;
    }
    if revert {
        revert_spell(app, game, name);
        return;
    }
    ui.separator();
    show_spell_icon_section(ui, app, game, name);
    if game != Game::Sas1 {
        ui.separator();
        egui::CollapsingHeader::new("Equip on weapon")
            .default_open(true)
            .show(ui, |ui| {
                show_weapon_slots_section(app, ui, name);
            });
    }
    ui.separator();
    let current = app
        .spell_defs
        .spells
        .get(name)
        .map(|d| d.script_id.clone())
        .unwrap_or_default();
    let mut remove_script = false;
    ui.horizontal(|ui| {
        ui.label("Script:");
        if current.is_empty() {
            ui.label("- none -");
        } else {
            ui.label(&current);
        }
        if ui.button("Open script editor").clicked() {
            app.spell_editor.open = true;
        }
        if !current.is_empty() && ui.button("Remove script").clicked() {
            remove_script = true;
        }
    });
    if remove_script {
        if let Some(def) = app.spell_defs.spells.get_mut(name) {
            def.script_id.clear();
            if def.is_default() {
                app.spell_defs.spells.remove(name);
            }
        }
        let still_used = app
            .spell_defs
            .spells
            .values()
            .any(|d| d.script_id == current);
        if !still_used {
            app.spell_scripts.scripts.remove(&current);
        }
        app.spell_editor.open = false;
        app.spell_editor.snapshot = None;
        app.spell_editor.snapshot_for = None;
        app.spells_ui.status = Some(format!("Removed script from {}", name));
    }
    if let Some(def) = app.spell_defs.spells.get(name)
        && !def.script_id.is_empty()
        && !app.spell_scripts.scripts.contains_key(&def.script_id)
    {
        ui.colored_label(
            Color32::YELLOW,
            format!("Script '{}' does not exist yet.", def.script_id),
        );
    }
    let all_missing = crate::spells::missing_script_references(&app.spell_defs, &app.spell_scripts);
    for warning in all_missing {
        ui.colored_label(Color32::YELLOW, warning);
    }
}

/// The script a consumable runs when used. It is edited on the Spells tab.
pub(crate) fn show_use_effect(
    ui: &mut Ui,
    defs: &mut crate::spells::SpellDefsFile,
    scripts: &mut crate::spells::SpellScriptsFile,
    item: &str,
) {
    let current = defs.spells.get(item).map(|def| def.script_id.clone()).unwrap_or_default();
    let mut chosen = current.clone();
    let mut new_script = false;
    ui.horizontal(|ui| {
        ui.label("Use effect");
        egui::ComboBox::from_id_salt("sas2_use_effect")
            .width(220.0)
            .selected_text(if current.is_empty() { "Game default" } else { &current })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, String::new(), "Game default");
                for id in scripts.scripts.keys() {
                    ui.selectable_value(&mut chosen, id.clone(), id);
                }
            });
        new_script = ui
            .button("New script")
            .on_hover_text("Make a script for this item, then edit it on the Spells tab.")
            .clicked();
    })
    .response
    .on_hover_text("A script that runs when the item is used, next to the item's own effect.");
    if new_script {
        chosen = format!("{item}_script");
        scripts
            .scripts
            .entry(chosen.clone())
            .or_insert_with(|| starter_graph_script(&chosen, &format!("{item} script")));
    }
    if chosen == current {
        return;
    }
    let mut def = defs.spells.get(item).cloned().unwrap_or_default();
    def.script_id = chosen;
    if def == SpellDef::default() {
        defs.spells.remove(item);
    } else {
        defs.spells.insert(item.to_string(), def);
    }
}

fn is_vanilla_spell(app: &ResalinatedApp, game: Game, name: &str) -> bool {
    match game {
        Game::Sas1 => app.sas1.vanilla_loot_index.contains_key(name),
        _ => app
            .vanilla_catalog
            .as_ref()
            .is_some_and(|c| c.by_name.contains_key(name)),
    }
}

fn revert_spell(app: &mut ResalinatedApp, game: Game, name: &str) {
    match game {
        Game::Sas1 => {
            let vanilla = app
                .sas1
                .vanilla_loot
                .as_ref()
                .and_then(|v| sas1_spell_item(v, name))
                .cloned();
            if let (Some(vanilla), Some(loot)) = (vanilla, app.sas1.loot.as_mut()) {
                let found = loot
                    .categories
                    .iter_mut()
                    .flat_map(|c| c.items.iter_mut())
                    .find(|i| i.name == name);
                if let Some(item) = found {
                    *item = vanilla;
                }
            }
            app.sas1.item_disabled.remove(name);
        }
        _ => {
            let vanilla = app
                .vanilla_catalog
                .as_ref()
                .and_then(|v| sas2_spell_item(v, name))
                .cloned();
            if let (Some(vanilla), Some(cat)) = (vanilla, app.working_catalog.as_mut()) {
                if let Some(item) = cat.loot_defs.iter_mut().find(|d| d.name == name) {
                    *item = vanilla;
                }
            }
        }
    }
    let script_id = app
        .spell_defs
        .spells
        .remove(name)
        .map(|d| d.script_id)
        .unwrap_or_default();
    if !script_id.is_empty() {
        let still_used = app
            .spell_defs
            .spells
            .values()
            .any(|d| d.script_id == script_id);
        if !still_used {
            app.spell_scripts.scripts.remove(&script_id);
        }
    }
    app.spell_editor.open = false;
    app.spell_editor.snapshot = None;
    app.spell_editor.snapshot_for = None;
    crate::tabs::spell_nodes::clear_editor_for_new_script(&mut app.spell_editor);
    app.spells_ui.status = Some(format!("Reverted {}", name));
}

fn remove_custom_spell(app: &mut ResalinatedApp, game: Game, name: &str) {
    if is_vanilla_spell(app, game, name) {
        app.spells_ui.status = Some("Vanilla spells cannot be removed".to_string());
        return;
    }
    let mut cleared_weapon_slots = 0usize;
    match game {
        Game::Sas1 => {
            if let Some(loot) = app.sas1.loot.as_mut() {
                for category in &mut loot.categories {
                    category.items.retain(|item| item.name != name);
                }
            }
            app.sas1.item_disabled.remove(name);
            app.sas1.item_selected = None;
            app.sas1.item_selected_many.clear();
        }
        _ => {
            if let Some(cat) = app.working_catalog.as_mut() {
                cleared_weapon_slots = clear_spell_from_all_weapons(cat, name);
                cat.loot_defs.retain(|d| d.name != name);
                cat.by_name.clear();
                for (i, d) in cat.loot_defs.iter().enumerate() {
                    cat.by_name.insert(d.name.clone(), i);
                }
                cat.black_starstone_index = cat.loot_defs.iter().position(|d| d.name == "black_pearl");
                cat.gray_starstone_index = cat.loot_defs.iter().position(|d| d.name == "gray_pearl");
            }
            app.loot_disabled.remove(name);
            app.shop_additions.remove(name);
            app.craft_additions.remove(name);
            app.magic_slot_overrides.remove(name);
            app.selected_item_idx = None;
        }
    }
    let script_id = app
        .spell_defs
        .spells
        .remove(name)
        .map(|d| d.script_id)
        .unwrap_or_default();
    if !script_id.is_empty() {
        let still_used = app
            .spell_defs
            .spells
            .values()
            .any(|d| d.script_id == script_id);
        if !still_used {
            app.spell_scripts.scripts.remove(&script_id);
        }
    }
    app.spells_ui.selected = None;
    app.spells_ui.weapon_search.clear();
    app.spells_ui.icon_picker_spell = None;
    app.spell_editor.open = false;
    app.spell_editor.snapshot = None;
    app.spell_editor.snapshot_for = None;
    crate::tabs::spell_nodes::clear_editor_for_new_script(&mut app.spell_editor);
    app.spells_ui.status = Some(if cleared_weapon_slots > 0 {
        format!(
            "Removed {} (cleared {} weapon slot{})",
            name,
            cleared_weapon_slots,
            if cleared_weapon_slots == 1 { "" } else { "s" }
        )
    } else {
        format!("Removed {}", name)
    });
}

fn spell_item_img(app: &ResalinatedApp, game: Game, name: &str) -> Option<i32> {
    match game {
        Game::Sas1 => app
            .sas1
            .loot
            .as_ref()
            .and_then(|loot| loot.categories.get(5))
            .and_then(|category| category.items.iter().find(|item| item.name == name))
            .map(|item| item.img),
        _ => app
            .working_catalog
            .as_ref()
            .and_then(|catalog| catalog.loot_defs.iter().find(|def| def.name == name))
            .map(|def| def.img),
    }
}

fn set_spell_item_img(app: &mut ResalinatedApp, game: Game, name: &str, img: i32) {
    match game {
        Game::Sas1 => {
            if let Some(item) = app
                .sas1
                .loot
                .as_mut()
                .and_then(|loot| loot.categories.get_mut(5))
                .and_then(|category| category.items.iter_mut().find(|item| item.name == name))
            {
                item.img = img;
            }
        }
        _ => {
            if let Some(def) = app
                .working_catalog
                .as_mut()
                .and_then(|catalog| catalog.loot_defs.iter_mut().find(|def| def.name == name))
            {
                def.img = img;
            }
        }
    }
}

fn show_spell_icon_section(
    ui: &mut Ui,
    app: &mut ResalinatedApp,
    game: Game,
    name: &str,
) {
    let Some(img) = spell_item_img(app, game, name) else {
        return;
    };
    let (capacity, has_custom_icons) = match game {
        Game::Sas1 => {
            let editor = &app.sas1.image_editor;
            (
                editor.capacity as i32,
                editor.capacity > 0 && !editor.icons.is_empty(),
            )
        }
        _ => {
            let editor = &app.image_editor;
            (
                editor.capacity as i32,
                editor.capacity > 0 && !editor.icons.is_empty(),
            )
        }
    };
    ui.label(egui::RichText::new("Spell icon").strong());
    ui.horizontal(|ui| {
        let _ = {
            let (atlas, editor) = match game {
                Game::Sas1 => (
                    app.sas1.item_atlas.as_ref(),
                    Some(&app.sas1.image_editor),
                ),
                _ => (app.item_atlas.as_ref(), Some(&app.image_editor)),
            };
            crate::tabs::icon_picker::icon_for_img(ui, atlas, editor, img, 64.0)
        };
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Pick game icon")
                    .on_hover_text("Choose a vanilla game icon for this spell")
                    .clicked()
                {
                    app.spells_ui.icon_picker_spell = Some(name.to_string());
                    match game {
                        Game::Sas1 => app.sas1.icon_picker.open_game(),
                        _ => app.icon_picker.open_game(),
                    }
                }
                if ui
                    .add_enabled(has_custom_icons, egui::Button::new("Pick custom icon"))
                    .on_hover_text(
                        "Choose an icon from the custom icon atlas. Import one below if the list is empty.",
                    )
                    .clicked()
                {
                    app.spells_ui.icon_picker_spell = Some(name.to_string());
                    match game {
                        Game::Sas1 => app.sas1.icon_picker.open_custom(),
                        _ => app.icon_picker.open_custom(),
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Import custom image...")
                    .on_hover_text("Import a PNG or JPEG as a custom 128x128 spell icon")
                    .clicked()
                {
                    import_spell_icon(ui.ctx(), app, game, name);
                }
                if img >= 0 && ui.button("Clear icon").clicked() {
                    set_spell_item_img(app, game, name, -1);
                    app.spells_ui.status = Some(format!("Cleared icon for {}", name));
                }
            });
            let detail = if capacity > 0 && img >= capacity {
                format!("Custom icon #{} (image index {})", img - capacity, img)
            } else if img >= 0 {
                format!("Game icon {}", img)
            } else {
                "No icon".to_string()
            };
            ui.small(detail);
        });
    });
}

fn import_spell_icon(ctx: &egui::Context, app: &mut ResalinatedApp, game: Game, name: &str) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Image", &["png", "jpg", "jpeg"])
        .pick_file()
    else {
        return;
    };
    let Some(game_path) = app.game_path.clone() else {
        app.spells_ui.status = Some("Set the game folder first".to_string());
        return;
    };
    let ctx = ctx.clone();
    let base = crate::assets::working_root_for(game);
    let result = match game {
        Game::Sas1 => {
            app.sas1
                .image_editor
                .ensure_loaded(&ctx, &game_path, Game::Sas1, &base);
            app.sas1.image_editor.import_icon(&ctx, &game_path, &path)
        }
        _ => {
            app.image_editor
                .ensure_loaded(&ctx, &game_path, Game::Sas2, &base);
            app.image_editor.import_icon(&ctx, &game_path, &path)
        }
    };
    match result {
        Ok(local) => {
            let img = match game {
                Game::Sas1 => app.sas1.image_editor.global_img(local),
                _ => app.image_editor.global_img(local),
            };
            set_spell_item_img(app, game, name, img);
            app.spells_ui.status = Some(format!(
                "Imported custom icon #{} for {}",
                local, name
            ));
        }
        Err(error) => {
            app.spells_ui.status = Some(format!("Failed to import icon: {}", error));
        }
    }
}

fn show_spell_icon_picker(app: &mut ResalinatedApp, ctx: &egui::Context, game: Game) {
    let Some(name) = app.spells_ui.icon_picker_spell.clone() else {
        return;
    };
    let is_open = match game {
        Game::Sas1 => app.sas1.icon_picker.open,
        _ => app.icon_picker.open,
    };
    if !is_open {
        app.spells_ui.icon_picker_spell = None;
        return;
    }
    let current_img = spell_item_img(app, game, &name).unwrap_or(-1);
    let chosen = match game {
        Game::Sas1 => {
            let game_groups = match (app.sas1.item_atlas.as_ref(), app.sas1.loot.as_ref()) {
                (Some(atlas), Some(loot)) => crate::tabs::icon_picker::game_icon_groups(
                    atlas,
                    loot.flat_iter().map(|def| {
                        (
                            def.img,
                            def.title.first().cloned().unwrap_or_default(),
                            sas_parser::sas1::loot_names::category_name(def.category).to_string(),
                        )
                    }),
                ),
                _ => Vec::new(),
            };
            crate::tabs::icon_picker::show(
                ctx,
                &mut app.sas1.icon_picker,
                app.sas1.item_atlas.as_ref(),
                Some(&app.sas1.image_editor),
                &game_groups,
                current_img,
                &app.config.style.items,
            )
        }
        _ => {
            let game_groups = match (app.item_atlas.as_ref(), app.working_catalog.as_ref()) {
                (Some(atlas), Some(catalog)) => crate::tabs::icon_picker::game_icon_groups(
                    atlas,
                    catalog.loot_defs.iter().map(|def| {
                        (
                            def.img,
                            def.title.first().cloned().unwrap_or_default(),
                            sas_parser::loot_names::get_type_name(def.type_).to_string(),
                        )
                    }),
                ),
                _ => Vec::new(),
            };
            crate::tabs::icon_picker::show(
                ctx,
                &mut app.icon_picker,
                app.item_atlas.as_ref(),
                Some(&app.image_editor),
                &game_groups,
                current_img,
                &app.config.style.items,
            )
        }
    };
    if let Some(img) = chosen {
        set_spell_item_img(app, game, &name, img);
        app.spells_ui.status = Some(format!("Updated icon for {}", name));
        app.spells_ui.icon_picker_spell = None;
    }
}

struct WeaponSpellRow {
    name: String,
    title: String,
    img: i32,
    slots: [Option<String>; 3],
}

fn show_weapon_slots_section(app: &mut ResalinatedApp, ui: &mut Ui, spell_name: &str) {
    let (uses, rows, title_lookup) = {
        let Some(catalog) = app.working_catalog.as_ref() else {
            ui.label("No working catalog.");
            return;
        };
        let uses = weapons_using_spell(catalog, spell_name);
        let search = app.spells_ui.weapon_search.trim().to_lowercase();
        let title_lookup: HashMap<String, String> = catalog
            .loot_defs
            .iter()
            .filter(|def| def.type_ == 7)
            .map(|def| {
                let title = def
                    .title
                    .first()
                    .filter(|title| !title.is_empty())
                    .cloned()
                    .unwrap_or_else(|| def.name.clone());
                (def.name.clone(), title)
            })
            .collect();
        let mut rows: Vec<WeaponSpellRow> = catalog
            .loot_defs
            .iter()
            .filter(|def| has_weapon_magic_slots(def))
            .filter_map(|def| {
                let title = def
                    .title
                    .first()
                    .filter(|title| !title.is_empty())
                    .cloned()
                    .unwrap_or_else(|| def.name.clone());
                if !search.is_empty()
                    && !title.to_lowercase().contains(&search)
                    && !def.name.to_lowercase().contains(&search)
                {
                    return None;
                }
                Some(WeaponSpellRow {
                    name: def.name.clone(),
                    title,
                    img: def.img,
                    slots: weapon_slots(def),
                })
            })
            .collect();
        rows.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        (uses, rows, title_lookup)
    };

    let mut pending_assign: Option<(String, usize)> = None;
    let mut pending_clear: Option<(String, usize)> = None;

    ui.label("Current assignments:");
    if uses.is_empty() {
        ui.weak("Not assigned to any weapon slot.");
    } else {
        for use_item in &uses {
            let letter = slot_letter(use_item.slot_index).unwrap_or("?");
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} ({}) - Slot {}",
                    use_item.title, use_item.weapon_name, letter
                ));
                if ui.small_button("Clear").clicked() {
                    pending_clear = Some((use_item.weapon_name.clone(), use_item.slot_index));
                }
            });
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Search weapons:");
        ui.text_edit_singleline(&mut app.spells_ui.weapon_search);
    });
    if rows.is_empty() {
        ui.label("No weapons with magic slots match.");
    } else {
        egui::ScrollArea::vertical()
            .id_salt("spell_weapon_assign_list")
            .max_height(240.0)
            .show(ui, |ui| {
                for row in &rows {
                    ui.horizontal(|ui| {
                        let _ = crate::tabs::icon_picker::icon_for_img(
                            ui,
                            app.item_atlas.as_ref(),
                            Some(&app.image_editor),
                            row.img,
                            24.0,
                        );
                        ui.vertical(|ui| {
                            ui.label(&row.title);
                            ui.small(&row.name);
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(28.0);
                        for slot_index in 0..3 {
                            let letter = WEAPON_MAGIC_SLOT_LABELS[slot_index];
                            let current = row.slots[slot_index].as_deref();
                            let current_title = current
                                .and_then(|name| title_lookup.get(name).cloned())
                                .or_else(|| current.map(str::to_string))
                                .unwrap_or_else(|| "-".to_string());
                            let is_current = current == Some(spell_name);
                            let label = format!(
                                "{}: {}{}",
                                letter,
                                current_title,
                                if is_current { " (this)" } else { "" }
                            );
                            let response = ui
                                .add_enabled(!is_current, egui::Button::new(label))
                                .on_hover_text(if is_current {
                                    "This spell is already in this slot".to_string()
                                } else {
                                    format!(
                                        "Assign {} to slot {} (replaces the current slot spell)",
                                        spell_name, letter
                                    )
                                });
                            if response.clicked() {
                                pending_assign = Some((row.name.clone(), slot_index));
                            }
                            if current.is_some()
                                && ui
                                    .small_button("x")
                                    .on_hover_text("Clear this slot")
                                    .clicked()
                            {
                                pending_clear = Some((row.name.clone(), slot_index));
                            }
                        }
                    });
                    ui.separator();
                }
            });
    }

    if let Some((weapon_name, slot_index)) = pending_assign {
        if let Some(catalog) = app.working_catalog.as_mut() {
            match assign_spell_to_weapon_slot(catalog, &weapon_name, slot_index, spell_name) {
                Ok(()) => {
                    app.spells_ui.status = Some(format!(
                        "Assigned {} to {} slot {}",
                        spell_name,
                        weapon_name,
                        slot_letter(slot_index).unwrap_or("?")
                    ));
                }
                Err(error) => app.spells_ui.status = Some(error),
            }
        }
    } else if let Some((weapon_name, slot_index)) = pending_clear {
        if let Some(catalog) = app.working_catalog.as_mut() {
            match clear_weapon_slot(catalog, &weapon_name, slot_index) {
                Ok(()) => {
                    app.spells_ui.status = Some(format!(
                        "Cleared {} slot {}",
                        weapon_name,
                        slot_letter(slot_index).unwrap_or("?")
                    ));
                }
                Err(error) => app.spells_ui.status = Some(error),
            }
        }
    }
}

fn show_base_item(ui: &mut Ui, app: &mut ResalinatedApp, game: Game, name: &str) {
    match game {
        Game::Sas1 => {
            let Some(def) = app
                .sas1
                .loot
                .as_ref()
                .and_then(|loot| {
                    loot.categories[5]
                        .items
                        .iter()
                        .position(|i| i.name == name)
                        .map(|pos| loot.categories[5].items[pos].clone())
                })
            else {
                ui.label("Spell item not found in the magic category.");
                return;
            };
            let mut edited = def.clone();
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("Internal name:");
                ui.label(&edited.name);
            });
            if edited.title.is_empty() {
                edited.title.resize(13, String::new());
            }
            if edited.desc.is_empty() {
                edited.desc.resize(13, String::new());
            }
            ui.horizontal(|ui| {
                ui.label("Title (EN):");
                changed |= ui.text_edit_singleline(&mut edited.title[0]).changed();
            });
            ui.label("Description (EN):");
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut edited.desc[0])
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed();
            ui.horizontal(|ui| {
                ui.label("Spell type:");
                egui::ComboBox::from_id_salt("sas1_spell_type")
                    .selected_text(spell_type_name(edited.loot_type))
                    .show_ui(ui, |ui| {
                        for t in 0..6 {
                            changed |= ui
                                .selectable_value(&mut edited.loot_type, t, spell_type_name(t))
                                .changed();
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Cast flags:");
                changed |= ui
                    .add(egui::DragValue::new(&mut edited.flags).range(0..=45))
                    .on_hover_text("Vanilla cast behaviour index (0..45). Ignored when a script is bound.")
                    .changed();
                if ui
                    .small_button("Pick")
                    .on_hover_text("Pick a vanilla cast behaviour")
                    .clicked()
                {
                    app.choice_picker.open(
                        TAG_SAS1_CAST_FLAGS,
                        "Pick cast flags",
                        cast_flag_entries(),
                        Some(edited.flags),
                        None,
                    );
                }
                if let Some(name) = SPELL_CAST_FLAG_NAMES.get(edited.flags.max(0) as usize) {
                    ui.label(*name);
                }
            });
            if edited.values.len() >= 3 {
                ui.horizontal(|ui| {
                    ui.label("Focus cost (values[2]):");
                    changed |= ui
                        .add(egui::DragValue::new(&mut edited.values[2]).speed(0.1))
                        .changed();
                });
            }
            ui.horizontal(|ui| {
                ui.label("Icon (img):");
                changed |= ui.add(egui::DragValue::new(&mut edited.img)).changed();
                ui.label("Texture:");
                changed |= ui.text_edit_singleline(&mut edited.texture).changed();
            });
            if let Some(result) = app.choice_picker.show(ui.ctx()) {
                if result.tag == TAG_SAS1_CAST_FLAGS {
                    edited.flags = result.value;
                    changed = true;
                }
            }
            if changed && let Some(loot) = app.sas1.loot.as_mut() {
                if let Some(item) = loot.categories[5].items.iter_mut().find(|i| i.name == name) {
                    *item = edited;
                }
            }
        }
        _ => {
            let Some(def) = app.working_catalog.as_ref().and_then(|cat| {
                cat.loot_defs
                    .iter()
                    .find(|d| d.name == name)
                    .cloned()
            }) else {
                ui.label("Spell item not found.");
                return;
            };
            let mut edited = def.clone();
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("Internal name:");
                ui.label(&edited.name);
            });
            if edited.title.len() < 20 {
                edited.title.resize(20, String::new());
            }
            if edited.description.len() < 20 {
                edited.description.resize(20, String::new());
            }
            ui.horizontal(|ui| {
                ui.label("Title (EN):");
                changed |= ui.text_edit_singleline(&mut edited.title[0]).changed();
            });
            ui.label("Description (EN):");
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut edited.description[0])
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed();
            // Fields: 0 Cost (float), 1 Magic type (int), 2 Class (int), 3 Cooldown (int).
            if let Some(field) = edited.fields.iter_mut().find(|f| f.id == 0)
                && let sas_parser::loot_catalog::LootFieldValue::Float(v) = &mut field.value
            {
                ui.horizontal(|ui| {
                    ui.label("Cost:");
                    changed |= ui.add(egui::DragValue::new(v).speed(0.1)).changed();
                });
            }
            if let Some(field) = edited.fields.iter_mut().find(|f| f.id == 1)
                && let sas_parser::loot_catalog::LootFieldValue::Int(v) = &mut field.value
            {
                ui.horizontal(|ui| {
                    ui.label("Magic type:");
                    egui::ComboBox::from_id_salt("sas2_spell_magic_type")
                        .selected_text(sas_parser::loot_names::get_magic_type_name(*v))
                        .show_ui(ui, |ui| {
                            for t in 0..13 {
                                changed |= ui
                                    .selectable_value(
                                        v,
                                        t,
                                        sas_parser::loot_names::get_magic_type_name(t),
                                    )
                                    .changed();
                            }
                        });
                });
            }
            if let Some(field) = edited.fields.iter_mut().find(|f| f.id == 2)
                && let sas_parser::loot_catalog::LootFieldValue::Int(v) = &mut field.value
            {
                ui.horizontal(|ui| {
                    ui.label("Class:");
                    changed |= ui.add(egui::DragValue::new(v)).changed();
                    if ui
                        .small_button("Pick")
                        .on_hover_text("Pick the required class level")
                        .clicked()
                    {
                        app.choice_picker.open(
                            TAG_SAS2_SPELL_CLASS,
                            "Pick class level requirement",
                            spell_class_entries(),
                            Some(*v),
                            None,
                        );
                    }
                    ui.label(if *v == 0 {
                        "None".to_string()
                    } else {
                        format!("Level {}", *v)
                    });
                });
            }
            if let Some(field) = edited.fields.iter_mut().find(|f| f.id == 3)
                && let sas_parser::loot_catalog::LootFieldValue::Int(v) = &mut field.value
            {
                ui.horizontal(|ui| {
                    ui.label("Cooldown:");
                    changed |= ui.add(egui::DragValue::new(v)).changed();
                });
            }
            ui.horizontal(|ui| {
                ui.label("Icon (img):");
                changed |= ui.add(egui::DragValue::new(&mut edited.img)).changed();
                ui.label("Texture:");
                changed |= ui.text_edit_singleline(&mut edited.texture).changed();
            });
            if let Some(result) = app.choice_picker.show(ui.ctx()) {
                if result.tag == TAG_SAS2_SPELL_CLASS
                    && let Some(field) = edited.fields.iter_mut().find(|f| f.id == 2)
                    && let sas_parser::loot_catalog::LootFieldValue::Int(v) = &mut field.value
                {
                    *v = result.value;
                    changed = true;
                }
            }
            if changed && let Some(cat) = app.working_catalog.as_mut() {
                if let Some(item) = cat.loot_defs.iter_mut().find(|d| d.name == name) {
                    *item = edited;
                }
            }
        }
    }
}

fn spell_type_name(t: i32) -> &'static str {
    match t {
        0 => "Elemental Spell",
        1 => "Elemental Incantation",
        2 => "Blood Spell",
        3 => "Blood Incantation",
        4 => "Holy Spell",
        5 => "Holy Incantation",
        _ => "Unknown",
    }
}

/// Damage, speed and element of the spell's projectile, stored with the other projectiles.
fn show_projectile(ui: &mut Ui, file: &mut ProjectilesFile, name: &str) {
    ui.separator();
    let builtin = BUILTINS
        .iter()
        .find(|entry| entry.player && matches!(entry.icon, Icon::Item(item) if item == name));
    let custom = file.custom.contains_key(name);
    let Some((id, mut settings)) = file
        .custom
        .get(name)
        .map(|settings| (name.to_string(), settings.clone()))
        .or_else(|| {
            let entry = builtin?;
            let stored = file.projectiles.get(entry.id).cloned();
            Some((
                entry.id.to_string(),
                stored.unwrap_or_else(|| entry.settings()),
            ))
        })
    else {
        ui.weak("The game fixes the damage and speed of this spell.");
        return;
    };
    let base = if custom {
        BUILTINS.iter().find(|entry| entry.id == settings.base)
    } else {
        builtin
    };
    let blocked = |field: Field| base.and_then(|entry| entry.blocked(field));
    let before = settings.clone();
    ui.label("Projectile")
        .on_hover_text("The Projectiles tab has the same values and more.");
    for (label, field, value) in [
        ("Damage", Field::Damage, &mut settings.damage),
        ("Speed", Field::Speed, &mut settings.speed),
    ] {
        ui.horizontal(|ui| {
            ui.label(label);
            if let Some(reason) = blocked(field) {
                ui.weak(format!("Fixed: {reason}"));
                return;
            }
            let mut factor = value.unwrap_or(1.0);
            let drag = egui::DragValue::new(&mut factor)
                .speed(0.01)
                .range(0.0..=100.0)
                .prefix("x");
            if ui.add(drag).changed() {
                *value = (factor != 1.0).then_some(factor);
            }
        });
    }
    if blocked(Field::Element).is_none() {
        ui.horizontal(|ui| {
            ui.label("Element");
            let shown = if settings.element.is_empty() {
                "Unchanged"
            } else {
                &settings.element
            }
            .to_string();
            egui::ComboBox::from_id_salt("spell_projectile_element")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.element, String::new(), "Unchanged");
                    for element in ELEMENTS {
                        ui.selectable_value(&mut settings.element, element.to_string(), element);
                    }
                });
        });
    }
    if settings != before {
        let target = if custom {
            &mut file.custom
        } else {
            &mut file.projectiles
        };
        target.insert(id, settings);
        file.prune();
    }
}

fn show_extended_def(
    ui: &mut Ui,
    game: Game,
    def: &mut SpellDef,
    spell_name: &str,
    scripts: &mut SpellScriptsFile,
    ui_state: &mut SpellUiState,
) {
    ui.horizontal(|ui| {
        ui.label("Script id:");
        ui.add(
            egui::TextEdit::singleline(&mut def.script_id)
                .desired_width(240.0)
                .hint_text("spell script id"),
        );
        if ui.button("New script").clicked() {
            let id = if def.script_id.trim().is_empty() {
                format!("{}_script", spell_name)
            } else {
                def.script_id.trim().to_string()
            };
            if !scripts.scripts.contains_key(&id) {
                scripts
                    .scripts
                    .insert(id.clone(), starter_graph_script(&id, &format!("{} script", spell_name)));
            }
            def.script_id = id;
            ui_state.status = Some("Created starter script".to_string());
        }
    });
    if game == Game::Sas1 {
        ui.horizontal(|ui| {
            ui.label("Action effect:");
            ui.add(
                egui::TextEdit::singleline(&mut def.action_effect)
                    .desired_width(220.0)
                    .hint_text("built-in effect or custom projectile"),
            );
        });
        optional_f32(ui, "Focus cost", &mut def.focus_cost, 0.1);
        optional_f32(ui, "Stamina cost", &mut def.stamina_cost, 0.1);
        let label = |kind: &str| match kind {
            "none" => "None",
            "fire" => "Fire",
            "lit" => "Lightning",
            "blood" => "Blood",
            _ => "Unchanged",
        };
        ui.horizontal(|ui| {
            ui.label("Balance:");
            egui::ComboBox::from_id_salt("spell_balance_type")
                .selected_text(label(&def.balance_type))
                .show_ui(ui, |ui| {
                    for kind in ["", "none", "fire", "lit", "blood"] {
                        ui.selectable_value(&mut def.balance_type, kind.to_string(), label(kind));
                    }
                });
        });
        optional_f32(ui, "Balance amount", &mut def.balance_value, 0.05);
        ui.weak("The balance runs from 10 for fire to 10 for lightning. For blood the amount is seconds.");
    }
    ui.horizontal(|ui| {
        ui.label("Notes:");
        ui.add(
            egui::TextEdit::singleline(&mut def.notes)
                .desired_width(f32::INFINITY)
                .hint_text("optional author notes"),
        );
    });
}

fn optional_f32(ui: &mut Ui, label: &str, value: &mut Option<f32>, speed: f32) {
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, label).changed() {
            *value = if on { Some(0.0) } else { None };
        }
        if let Some(v) = value {
            ui.add(egui::DragValue::new(v).speed(speed));
        } else {
            ui.weak("-");
        }
    });
}



fn spell_assets_texture_dir(game: Game) -> std::path::PathBuf {
    crate::assets::working_root_for(game).join(crate::assets::TEXTURES_DIR)
}

fn load_asset_preview(ctx: &egui::Context, path: &std::path::Path, key: &str) -> Option<egui::TextureHandle> {
    let image = image::open(path).ok()?.to_rgba8();
    let (w, h) = image.dimensions();
    let pixels = image.into_raw();
    Some(ctx.load_texture(
        key.to_string(),
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels),
        egui::TextureOptions::LINEAR,
    ))
}

fn show_spell_assets_window(app: &mut ResalinatedApp, ctx: &egui::Context, game: Game) {
    if !app.spells_ui.assets_open {
        return;
    }
    let mut open = app.spells_ui.assets_open;
    let tex_dir = spell_assets_texture_dir(game);
    egui::Window::new("Spell Assets")
        .open(&mut open)
        .resizable(true)
        .default_size([920.0, 620.0])
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(260.0);
                    ui.heading("Textures");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut app.spells_ui.assets_new_texture).hint_text("texture name").desired_width(130.0));
                        if ui.button("Add").clicked() {
                            let name = app.spells_ui.assets_new_texture.trim().to_string();
                            if !name.is_empty() {
                                app.texture_list.textures.entry(name.clone()).or_default();
                                app.spells_ui.assets_selected_texture = Some(name.clone());
                                app.spells_ui.assets_new_texture.clear();
                                app.spells_ui.assets_status = Some(format!("Added texture {}", name));
                            }
                        }
                        if ui.button("Import PNG").clicked() {
                            if let Some(path) = rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file() {
                                let name = if app.spells_ui.assets_new_texture.trim().is_empty() {
                                    path.file_stem().and_then(|s| s.to_str()).unwrap_or("custom_texture").to_string()
                                } else {
                                    app.spells_ui.assets_new_texture.trim().to_string()
                                };
                                let stem = app.texture_list.textures.get(&name).map(|e| e.file.clone()).filter(|f| !f.is_empty()).unwrap_or_else(|| name.clone());
                                let dest = tex_dir.join(format!("{}.png", stem));
                                let result = std::fs::create_dir_all(&tex_dir).map_err(|e| e.to_string()).and_then(|_| {
                                    let img = image::open(&path).map_err(|e| format!("read image: {}", e))?;
                                    img.to_rgba8().save(&dest).map_err(|e| format!("write PNG: {}", e))
                                });
                                match result {
                                    Ok(()) => {
                                        app.texture_list.textures.entry(name.clone()).or_default();
                                        app.spells_ui.assets_selected_texture = Some(name.clone());
                                        app.spells_ui.assets_status = Some(format!("Imported {}", dest.display()));
                                    }
                                    Err(e) => app.spells_ui.assets_status = Some(format!("Import failed: {}", e)),
                                }
                            }
                        }
                    });
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        let mut remove_tex = None;
                        for name in app.texture_list.textures.keys().cloned().collect::<Vec<_>>() {
                            let selected = app.spells_ui.assets_selected_texture.as_deref() == Some(name.as_str());
                            let stem = app.texture_list.textures.get(&name).map(|e| e.file.clone()).unwrap_or_default();
                            let exists = tex_dir.join(format!("{}.png", if stem.is_empty() { &name } else { &stem })).exists();
                            let label = if exists { name.clone() } else { format!("{} (missing PNG)", name) };
                            if ui.selectable_label(selected, label).clicked() {
                                app.spells_ui.assets_selected_texture = Some(name.clone());
                            }
                            if selected && ui.small_button("Remove").clicked() {
                                remove_tex = Some(name.clone());
                            }
                        }
                        if let Some(name) = remove_tex {
                            app.texture_list.textures.remove(&name);
                            app.spells_ui.assets_selected_texture = None;
                        }
                    });
                    if let Some(name) = app.spells_ui.assets_selected_texture.clone() {
                        let entry = app.texture_list.textures.entry(name.clone()).or_default();
                        ui.separator();
                        ui.label(format!("Texture: {}", name));
                        ui.horizontal(|ui| {
                            ui.label("PNG file stem:");
                            ui.add(egui::TextEdit::singleline(&mut entry.file).desired_width(130.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Sprite reference:");
                            ui.add(
                                egui::TextEdit::singleline(&mut entry.sprite_reference)
                                    .hint_text("vanilla texture")
                                    .desired_width(130.0),
                            )
                            .on_hover_text(
                                "Vanilla texture name whose sprite cells this custom texture reuses.\nThe entry's name can then be typed as the Texture of an item or monster.\nThe PNG must have the same layout as that sheet.\nLeave empty for script VFX sheets.",
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Description:");
                            ui.add(egui::TextEdit::singleline(&mut entry.description).desired_width(180.0));
                        });
                        let stem = if entry.file.is_empty() { name.clone() } else { entry.file.clone() };
                        let path = tex_dir.join(format!("{}.png", stem));
                        if let Some(tex) = load_asset_preview(ui.ctx(), &path, &format!("spell-tex-{}", stem)) {
                            let size = tex.size_vec2();
                            let scale = (220.0 / size.x.max(1.0)).min(160.0 / size.y.max(1.0)).min(2.0);
                            ui.add(egui::Image::from_texture(&tex).fit_to_exact_size(size * scale));
                        } else {
                            ui.colored_label(Color32::YELLOW, format!("PNG not found: {}", path.display()));
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.heading("Sprite sheets");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut app.spells_ui.assets_new_sheet).hint_text("sheet name").desired_width(160.0));
                        if ui.button("New sheet").clicked() {
                            let name = app.spells_ui.assets_new_sheet.trim().to_string();
                            if !name.is_empty() {
                                app.spell_assets.sheets.entry(name.clone()).or_default();
                                app.spells_ui.assets_selected_sheet = Some(name.clone());
                                app.spells_ui.assets_new_sheet.clear();
                                app.spells_ui.assets_status = Some(format!("Added sheet {}", name));
                            }
                        }
                    });
                    let sheet_names: Vec<String> = app.spell_assets.sheets.keys().cloned().collect();
                    ui.horizontal_wrapped(|ui| {
                        for name in &sheet_names {
                            let selected = app.spells_ui.assets_selected_sheet.as_deref() == Some(name.as_str());
                            if ui.selectable_label(selected, name).clicked() {
                                app.spells_ui.assets_selected_sheet = Some(name.clone());
                                app.spells_ui.assets_preview_time = 0.0;
                                app.spells_ui.assets_preview_frame = 0;
                            }
                        }
                    });
                    let mut remove_sheet_request: Option<String> = None;
                    if let Some(name) = app.spells_ui.assets_selected_sheet.clone() {
                        let texture_names: Vec<String> = app.texture_list.textures.keys().cloned().collect();
                        let stem_list = crate::assets::png_stems(&tex_dir);
                        let sheet = app.spell_assets.sheets.entry(name.clone()).or_default();
                        ui.horizontal(|ui| {
                            ui.label("Texture:");
                            egui::ComboBox::from_id_salt("spell_sheet_texture").selected_text(if sheet.texture.is_empty() { "(none)" } else { sheet.texture.as_str() }).show_ui(ui, |ui| {
                                for tex_name in texture_names.iter().chain(stem_list.iter()) {
                                    ui.selectable_value(&mut sheet.texture, tex_name.clone(), tex_name);
                                }
                            });
                            ui.label("FPS:");
                            ui.add(egui::DragValue::new(&mut sheet.fps).range(0.1..=120.0).speed(0.1));
                            ui.checkbox(&mut sheet.looping, "Loop");
                            if ui.button("Remove sheet").clicked() {
                                remove_sheet_request = Some(name.clone());
                            }
                        });
                        if sheet.cells.is_empty() {
                            ui.label("No cells yet. Add a cell to define a frame or sprite region.");
                        }
                        let mut remove_cell = None;
                        let mut move_cell: Option<(usize, i32)> = None;
                        for (index, cell) in sheet.cells.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("Cell {}", index + 1));
                                ui.add(egui::TextEdit::singleline(&mut cell.name).hint_text("name").desired_width(60.0));
                                ui.label("X"); ui.add(egui::DragValue::new(&mut cell.x).speed(0.5));
                                ui.label("Y"); ui.add(egui::DragValue::new(&mut cell.y).speed(0.5));
                                ui.label("W"); ui.add(egui::DragValue::new(&mut cell.width).range(1..=8192));
                                ui.label("H"); ui.add(egui::DragValue::new(&mut cell.height).range(1..=8192));
                                ui.label("OX"); ui.add(egui::DragValue::new(&mut cell.origin_x).speed(0.1));
                                ui.label("OY"); ui.add(egui::DragValue::new(&mut cell.origin_y).speed(0.1));
                                if ui.small_button("Up").clicked() { move_cell = Some((index, -1)); }
                                if ui.small_button("Down").clicked() { move_cell = Some((index, 1)); }
                                if ui.small_button("x").clicked() { remove_cell = Some(index); }
                            });
                        }
                        if let Some(index) = remove_cell {
                            sheet.cells.remove(index);
                        }
                        if let Some((index, dir)) = move_cell {
                            let target = index as i32 + dir;
                            if target >= 0 && (target as usize) < sheet.cells.len() {
                                sheet.cells.swap(index, target as usize);
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Add cell").clicked() {
                                sheet.cells.push(SpellSheetCell { name: format!("{}", sheet.cells.len()), x: 0, y: 0, width: 32, height: 32, origin_x: 16.0, origin_y: 16.0 });
                            }
                            if ui.button(if app.spells_ui.assets_preview_playing { "Pause" } else { "Play" }).clicked() {
                                app.spells_ui.assets_preview_playing = !app.spells_ui.assets_preview_playing;
                                app.spells_ui.assets_preview_time = 0.0;
                            }
                        });
                        // Preview.
                        let texture_name = sheet.texture.clone();
                        let fps = sheet.fps.max(0.1);
                        let looping = sheet.looping;
                        let cells = sheet.cells.clone();
                        if !texture_name.is_empty() && !cells.is_empty() {
                            let file_stem = app.texture_list.textures.get(&texture_name).map(|e| if e.file.is_empty() { texture_name.clone() } else { e.file.clone() }).unwrap_or(texture_name.clone());
                            let path = tex_dir.join(format!("{}.png", file_stem));
                            if let Some(handle) = load_asset_preview(ui.ctx(), &path, &format!("spell-sheet-{}", file_stem)) {
                                let img_size = handle.size_vec2();
                                if app.spells_ui.assets_preview_playing {
                                    app.spells_ui.assets_preview_time += ui.input(|i| i.stable_dt).min(0.1) as f64;
                                    let frames = ((app.spells_ui.assets_preview_time * fps as f64).floor() as usize) % cells.len();
                                    app.spells_ui.assets_preview_frame = frames;
                                    if !looping && (app.spells_ui.assets_preview_time * fps as f64).floor() as usize >= cells.len() {
                                        app.spells_ui.assets_preview_playing = false;
                                        app.spells_ui.assets_preview_frame = cells.len() - 1;
                                    }
                                    ui.ctx().request_repaint();
                                }
                                let cell_index = app.spells_ui.assets_preview_frame.min(cells.len() - 1);
                                let cell = &cells[cell_index];
                                if img_size.x > 0.0 && img_size.y > 0.0 {
                                    let uv = egui::Rect::from_min_max(
                                        egui::pos2(cell.x as f32 / img_size.x, cell.y as f32 / img_size.y),
                                        egui::pos2((cell.x + cell.width) as f32 / img_size.x, (cell.y + cell.height) as f32 / img_size.y),
                                    );
                                    ui.label(format!("Preview cell {} / {} ({:.1} fps)", cell_index + 1, cells.len(), fps));
                                    ui.add(egui::Image::from_texture(&handle).uv(uv).fit_to_exact_size(egui::vec2(cell.width as f32, cell.height as f32).max(egui::vec2(96.0, 96.0))));
                                }
                            } else {
                                ui.colored_label(Color32::YELLOW, format!("Texture PNG not found: {}", path.display()));
                            }
                        }
                    }
                    if let Some(name) = remove_sheet_request {
                        app.spell_assets.sheets.remove(&name);
                        app.spells_ui.assets_selected_sheet = None;
                    }
                    let issues = crate::spell_assets::validate_spell_assets(&app.spell_assets, &app.texture_list);
                    ui.separator();
                    if issues.is_empty() {
                        ui.colored_label(Color32::LIGHT_GREEN, "Spell assets are valid.");
                    } else {
                        ui.colored_label(Color32::YELLOW, format!("{} validation issue(s)", issues.len()));
                        for issue in issues {
                            ui.label(issue);
                        }
                    }
                    if let Some(status) = &app.spells_ui.assets_status {
                        ui.colored_label(Color32::LIGHT_GREEN, status);
                    }
                });
            });
        });
    app.spells_ui.assets_open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_flag_and_spell_class_choices_cover_expected_values() {
        let flags = cast_flag_entries();
        assert_eq!(flags.len(), 46);
        assert_eq!(flags[0].value, 0);
        assert_eq!(flags[0].label, "Bolt");
        assert_eq!(flags[45].value, 45);
        assert_eq!(flags[45].label, "Hover Blade");
        let classes = spell_class_entries();
        assert_eq!(classes.len(), 11);
        assert_eq!(classes[0].value, 0);
        assert_eq!(classes[0].label, "None");
        assert_eq!(classes[10].value, 10);
        assert_eq!(classes[10].label, "Level 10");
    }
}
