//! The Pierce tab of Salt and Sacrifice: which items and monsters fire piercing shots.

use crate::app::ResalinatedApp;
use crate::projectile_rules_sas2::{pierce_override, pierce_overrides};
use crate::tabs::monster_grid::MODIFIED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::loot_catalog::{LootCatalog, LootDef};
use std::collections::HashSet;

/// One entry of a player item list: catalog icon, display name and pierce key.
struct ItemEntry {
    key: String,
    display: String,
    img: i32,
    /// Why the Projectiles tab decides for this item instead of this tab.
    overridden: Option<String>,
}

/// One enemy: display name, sprite source, pierce key and role group.
struct MonsterEntry {
    key: String,
    display: String,
    char_def: String,
    texture: String,
    group: String,
    group_order: usize,
}

struct PlayerItems {
    magic: Vec<ItemEntry>,
    ranged: Vec<ItemEntry>,
    thrown: Vec<ItemEntry>,
}

fn collect(
    app: &ResalinatedApp,
    catalog: &LootCatalog,
    search: &str,
    filter: impl Fn(&LootDef) -> bool,
) -> Vec<ItemEntry> {
    catalog
        .loot_defs
        .iter()
        .filter(|d| filter(d))
        .filter(|d| {
            search.is_empty()
                || d.name.to_lowercase().contains(search)
                || d.title.iter().any(|t| t.to_lowercase().contains(search))
        })
        .map(|d| ItemEntry {
            key: format!("item:{}", d.name),
            display: d
                .title
                .first()
                .filter(|t| !t.is_empty())
                .cloned()
                .unwrap_or_else(|| d.name.clone()),
            img: d.img,
            overridden: override_reason(app, d),
        })
        .collect()
}

fn override_reason(app: &ResalinatedApp, item: &LootDef) -> Option<String> {
    let shoots = app
        .item_ext
        .items
        .get(&item.name)
        .and_then(|ext| ext.fields.get("shoots"))
        .and_then(|value| value.as_str());
    let (name, pierce) = pierce_override(&app.projectile_rules.file, shoots, item)?;
    Some(format!(
        "Overridden: {name} is set to {} in the Projectiles tab.\nChanging it here has no effect.",
        pierce.label(true)
    ))
}

fn collect_player_items(app: &ResalinatedApp, catalog: &LootCatalog, search: &str) -> PlayerItems {
    PlayerItems {
        // Every LootMagic rune.
        magic: collect(app, catalog, search, |d| d.type_ == 7),
        // LootRanged: bows, crossbows, throwing weapons and channeling rods.
        ranged: collect(app, catalog, search, |d| d.type_ == 2),
        // Consumables with the "+Throwable" flag: bombs and decoctions.
        thrown: collect(app, catalog, search, |d| d.type_ == 3 && d.flags.contains(&3)),
    }
}

fn tile_font(ui: &Ui) -> f32 {
    ui.style().text_styles[&egui::TextStyle::Small].size
}

fn pierce_state(ui: &mut Ui, enabled: bool, overridden: bool) {
    let small = tile_font(ui);
    if overridden {
        ui.label(egui::RichText::new("overridden").size(small - 1.0).color(MODIFIED_COLOR));
        return;
    }
    ui.label(
        egui::RichText::new(if enabled { "pierce on" } else { "off" })
            .size(small - 1.0)
            .color(if enabled {
                egui::Color32::LIGHT_GREEN
            } else {
                egui::Color32::GRAY
            }),
    );
}

/// Buttons of one side, placed next to its search box.
#[derive(Default)]
struct SideActions {
    enable_selected: bool,
    disable_selected: bool,
    enable_all: bool,
    disable_all: bool,
}

/// Search box + Enable/Disable (selection) and Enable All/Disable All (every entry of the side,
/// filter and selection ignored).
fn side_controls(
    ui: &mut Ui,
    title: &str,
    search: &mut String,
    hint: &str,
    total: usize,
    selected: usize,
    toggle_on_click: &mut bool,
    config_save_timer: &mut f32,
) -> SideActions {
    let mut actions = SideActions::default();
    // Wrapped so the pinned row folds instead of being clipped when the window is narrow.
    ui.horizontal_wrapped(|ui| {
        ui.strong(title);
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(search)
                .hint_text(hint)
                .desired_width(180.0),
        );
        let has_selection = selected > 0;
        if ui
            .add_enabled(has_selection, egui::Button::new("Enable"))
            .on_hover_text("Turn pierce on for the selected entries")
            .clicked()
        {
            actions.enable_selected = true;
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Disable"))
            .on_hover_text("Turn pierce off for the selected entries")
            .clicked()
        {
            actions.disable_selected = true;
        }
        ui.label(
            egui::RichText::new(format!("{} selected", selected)).color(egui::Color32::GRAY),
        );
        if ui
            .button("Enable All")
            .on_hover_text(format!(
                "Turn pierce on for all {} entries of this side, ignoring the filter and the selection",
                total
            ))
            .clicked()
        {
            actions.enable_all = true;
        }
        if ui
            .button("Disable All")
            .on_hover_text(format!(
                "Turn pierce off for all {} entries of this side, ignoring the filter and the selection",
                total
            ))
            .clicked()
        {
            actions.disable_all = true;
        }
        if ui
            .checkbox(toggle_on_click, "Toggle on selection")
            .on_hover_text(
                "On: clicking toggles pierce for that entry. \nOff: clicking only selects it; use Enable / Disable.",
            )
            .changed()
        {
            *config_save_timer = 0.1;
        }
        // Same shared help text as every other grid; no tab-specific lines.
        crate::tabs::multisel::mouse_help_button(ui, &[]);
    });
    actions
}

/// Click behavior of a pierce tile: enable-only when "Enable on click" is on, otherwise toggle.
/// Click behavior of a pierce tile: toggle when "Toggle on selection" is on, otherwise the click
/// only selects the entry and the Enable All / Disable All buttons change the state.
fn set_pierce(
    set: &mut HashSet<String>,
    key: &str,
    currently_enabled: bool,
    toggle_on_click: bool,
) {
    if !toggle_on_click {
        return;
    }
    if currently_enabled {
        set.remove(key);
    } else {
        set.insert(key.to_string());
    }
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    ui.label(
        "Projectiles normally disappear on the first enemy they touch.\nWith pierce on, they fly through enemies, hit each of them once and only stop at terrain.\nPlayer projectiles are chosen per item, enemy projectiles per monster.",
    );
    let overrides = pierce_overrides(&app.projectile_rules.file, |source| {
        crate::tabs::projectile_rules::source_title(app, source)
    });
    if !overrides.is_empty() {
        ui.colored_label(
            MODIFIED_COLOR,
            format!(
                "These have their own Pierce setting in the Projectiles tab, which overrides this tab: {}.",
                overrides.join(", ")
            ),
        );
        if ui.button("Go to Projectiles").clicked() {
            app.active_tab = crate::tabs::Tab::Projectiles;
        }
    }
    ui.add_space(6.0);

    let search = app.pierce_item_search.to_lowercase();
    let enemy_search = app.pierce_enemy_search.to_lowercase();
    let player_items = app
        .working_catalog
        .as_ref()
        .map(|c| collect_player_items(app, c, &search))
        .unwrap_or(PlayerItems {
            magic: Vec::new(),
            ranged: Vec::new(),
            thrown: Vec::new(),
        });
    let monsters: Vec<MonsterEntry> = app
        .working_monster_catalog
        .as_ref()
        .map(|cat| {
            cat.monsters
                .iter()
                .filter(|m| m.type_ == 1)
                .filter(|m| {
                    enemy_search.is_empty()
                        || m.name.to_lowercase().contains(&enemy_search)
                        || m.titles
                            .iter()
                            .any(|t| t.to_lowercase().contains(&enemy_search))
                })
                .map(|m| {
                    let (group, group_order) = crate::tabs::hazeburnt_spawns::role_group(m);
                    MonsterEntry {
                        key: format!("monster:{}", m.name),
                        display: m
                            .titles
                            .first()
                            .filter(|t| !t.is_empty())
                            .cloned()
                            .unwrap_or_else(|| m.name.clone()),
                        char_def: m.def.clone(),
                        texture: m.texture.clone(),
                        group,
                        group_order,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    // The control rows sit outside the ScrollArea so they stay in place while the tile grids scroll (same pinned-control layout as the Hazeburnt Spawns tab).
    let player_keys: Vec<String> = player_items
        .magic
        .iter()
        .chain(&player_items.ranged)
        .chain(&player_items.thrown)
        .map(|e| e.key.clone())
        .collect();
    let player_selected: Vec<String> = app
        .projectile_selected_multi
        .iter()
        .chain(app.projectile_selected_single.iter())
        .filter(|i| **i < player_keys.len())
        .filter_map(|i| player_keys.get(*i).cloned())
        .collect();
    let player_actions = side_controls(
        ui,
        "Player Projectiles",
        &mut app.pierce_item_search,
        "item name",
        player_keys.len(),
        player_selected.len(),
        &mut app.config.projectile_toggle_on_click,
        &mut app.config_save_timer,
    );
    if player_actions.enable_selected || player_actions.disable_selected {
        for key in &player_selected {
            if player_actions.enable_selected {
                app.pierce_player.insert(key.clone());
            }
            if player_actions.disable_selected {
                app.pierce_player.remove(key);
            }
        }
    }
    if player_actions.enable_all {
        for key in &player_keys {
            app.pierce_player.insert(key.clone());
        }
    }
    if player_actions.disable_all {
        for key in &player_keys {
            app.pierce_player.remove(key);
        }
    }
    ui.add_space(4.0);

    // Enemy controls
    let player_count = player_keys.len();
    let monster_keys: Vec<String> = monsters.iter().map(|m| m.key.clone()).collect();
    let monster_selected: Vec<String> = app
        .projectile_selected_multi
        .iter()
        .chain(app.projectile_selected_single.iter())
        .filter(|i| **i >= player_count)
        .filter_map(|i| monster_keys.get(*i - player_count).cloned())
        .collect();
    let monster_actions = side_controls(
        ui,
        "Enemy Projectiles",
        &mut app.pierce_enemy_search,
        "monster name",
        monster_keys.len(),
        monster_selected.len(),
        &mut app.config.projectile_toggle_on_click,
        &mut app.config_save_timer,
    );
    ui.label(
        egui::RichText::new(format!(
            "{} of {} shown monsters piercing",
            monsters
                .iter()
                .filter(|m| app.pierce_enemy.contains(&m.key))
                .count(),
            monsters.len()
        ))
        .color(egui::Color32::GRAY),
    );
    if monster_actions.enable_selected || monster_actions.disable_selected {
        for key in &monster_selected {
            if monster_actions.enable_selected {
                app.pierce_enemy.insert(key.clone());
            }
            if monster_actions.disable_selected {
                app.pierce_enemy.remove(key);
            }
        }
    }
    if monster_actions.enable_all {
        for key in &monster_keys {
            app.pierce_enemy.insert(key.clone());
        }
    }
    if monster_actions.disable_all {
        for key in &monster_keys {
            app.pierce_enemy.remove(key);
        }
    }
    ui.separator();

    use crate::tabs::monster_grid::{TileEntry, TileGroup, TileSelection, monster_tile, tile_grid};
    let mut player_map: std::collections::HashMap<usize, &ItemEntry> =
        std::collections::HashMap::new();
    let mut monster_map: std::collections::HashMap<usize, &MonsterEntry> =
        std::collections::HashMap::new();
    let mut groups: Vec<TileGroup> = Vec::new();
    let mut base = 0usize;
    for (title, list) in [
        ("Magic (runes)", &player_items.magic),
        ("Ranged weapons", &player_items.ranged),
        ("Thrown items", &player_items.thrown),
    ] {
        let mut entries = Vec::new();
        for (offset, entry) in list.iter().enumerate() {
            let idx = base + offset;
            player_map.insert(idx, entry);
            entries.push(TileEntry {
                id: idx,
                display_name: entry.display.clone(),
                extra_lines: 1,
            });
        }
        groups.push(TileGroup {
            title: format!("{} ({})", title, list.len()),
            entries,
            ..Default::default()
        });
        base += list.len();
    }
    let mut monster_groups: std::collections::BTreeMap<(usize, String), Vec<usize>> =
        std::collections::BTreeMap::new();
    for (mi, entry) in monsters.iter().enumerate() {
        monster_groups
            .entry((entry.group_order, entry.group.clone()))
            .or_default()
            .push(mi);
    }
    let monster_base = base;
    for ((_, group), indices) in &monster_groups {
        let mut entries = Vec::new();
        for &mi in indices {
            let Some(entry) = monsters.get(mi) else {
                continue;
            };
            let idx = monster_base + mi;
            monster_map.insert(idx, entry);
            entries.push(TileEntry {
                id: idx,
                display_name: entry.display.clone(),
                extra_lines: 1,
            });
        }
        groups.push(TileGroup {
            title: format!("{} ({})", group, entries.len()),
            entries,
            ..Default::default()
        });
    }

    let mut gsel = std::mem::take(&mut app.projectile_grid_sel);
    let mut single = app.projectile_selected_single;
    let mut multi = std::mem::take(&mut app.projectile_selected_multi);
    tile_grid(
        ui,
        app.config.item_icon_size,
        app.config.grid_font_size,
        app.config.category_font_size,
        &groups,
        true,
        TileSelection {
            gsel: &mut gsel,
            selected: &mut single,
            selected_many: &mut multi,
        },
        &mut |ui, entry, metrics, is_sel| {
            let idx = entry.id;
            if let Some(item) = player_map.get(&idx) {
                let enabled = app.pierce_player.contains(&item.key);
                let capacity = app.image_editor.capacity as i32;
                let custom = if capacity > 0 && item.img >= capacity {
                    app.image_editor
                        .icons
                        .iter()
                        .find(|(i, _)| *i == item.img - capacity)
                        .map(|(_, handle)| handle.clone())
                } else {
                    None
                };
                let response = if let Some(handle) = custom {
                    ui.add(egui::Button::image(
                        egui::Image::from_texture(&handle)
                            .fit_to_exact_size(egui::vec2(metrics.icon_size, metrics.icon_size)),
                    ))
                } else if let Some(atlas) = app.item_atlas.as_ref()
                    && let Some(uv) = atlas.icon_uv_for_img(item.img)
                {
                    ui.add(egui::Button::image(
                        egui::Image::from_texture(&atlas.texture)
                            .fit_to_exact_size(egui::vec2(metrics.icon_size, metrics.icon_size))
                            .uv(uv),
                    ))
                } else {
                    crate::tabs::monster_grid::placeholder_tile(ui, metrics.icon_size)
                };
                ui.set_max_width(response.rect.width());
                crate::tabs::monster_grid::wrapped_label(
                    ui,
                    &entry.display_name,
                    metrics.font_size,
                    is_sel,
                );
                pierce_state(ui, enabled, item.overridden.is_some());
                if enabled && item.overridden.is_none() {
                    crate::tabs::multisel::paint_sel_outline(ui, response.rect, true);
                }
                let hint = item
                    .overridden
                    .as_deref()
                    .unwrap_or("Click to toggle pierce, right-click or drag to select");
                let hover = format!("{}\n{}\n{hint}", item.display, item.key);
                let response = response.on_hover_text(hover);
                if response.clicked() {
                    set_pierce(
                        &mut app.pierce_player,
                        &item.key,
                        enabled,
                        app.config.projectile_toggle_on_click,
                    );
                }
                response
            } else if let Some(monster) = monster_map.get(&idx) {
                let enabled = app.pierce_enemy.contains(&monster.key);
                let tex = if monster.texture.is_empty() {
                    None
                } else {
                    app.monster_texture_cache.get_or_assemble(
                        ui.ctx(),
                        &monster.char_def,
                        &monster.texture,
                    )
                };
                let response =
                    monster_tile(ui, tex.as_ref(), &entry.display_name, metrics, is_sel, None);
                pierce_state(ui, enabled, false);
                if enabled {
                    crate::tabs::multisel::paint_sel_outline(ui, response.rect, true);
                }
                let hover = format!(
                    "{}\n{}\nClick to toggle pierce, right-click or drag to select",
                    monster.display, monster.key
                );
                let response = response.on_hover_text(hover);
                if response.clicked() {
                    set_pierce(
                        &mut app.pierce_enemy,
                        &monster.key,
                        enabled,
                        app.config.projectile_toggle_on_click,
                    );
                }
                response
            } else {
                crate::tabs::monster_grid::placeholder_tile(ui, metrics.icon_size)
            }
        },
    );
    app.projectile_grid_sel = gsel;
    app.projectile_selected_single = single;
    app.projectile_selected_multi = multi;
}
