//! Projectile rules of both games: per side settings of built in projectiles and custom clones.

use crate::app::ResalinatedApp;
use crate::projectile_rules::{
    self as data, Builtin, Catalog, Effect, Field, Icon, Pierce, ProjectilesFile, Settings,
};
use crate::tabs::monster_grid::{TileEntry, TileGroup, TileSelection, placeholder_tile, tile_grid};
use eframe::egui;
use egui::Ui;
use std::collections::HashSet;

#[derive(Default)]
pub struct State {
    pub file: ProjectilesFile,
    pub search: String,
    grid_sel: sas_ui::grid::GridSel<usize>,
    selected: Option<usize>,
    selected_many: HashSet<usize>,
    new_name: String,
    /// Custom projectile whose node script is open in the node editor.
    pub editing_script: Option<String>,
}

#[derive(Clone)]
struct Tile {
    /// Catalog id of a built in, or the name of a custom projectile.
    key: String,
    custom: bool,
    title: String,
    builtin: Option<&'static Builtin>,
    changed: bool,
}

fn catalog(app: &ResalinatedApp) -> &'static Catalog {
    if app.active_game == Some(sas_parser::Game::Sas2) {
        &crate::projectile_rules_sas2::SAS2
    } else {
        &data::SAS1
    }
}

/// Item title and icon for the loot item a player projectile comes from.
fn item_info(app: &ResalinatedApp, name: &str) -> Option<(String, i32)> {
    let loot = app.sas1.loot.as_ref()?;
    let item = loot
        .categories
        .iter()
        .flat_map(|c| &c.items)
        .find(|item| item.name == name)?;
    let title = item
        .title
        .first()
        .filter(|t| !t.is_empty())
        .cloned()
        .unwrap_or_else(|| item.name.clone());
    Some((title, item.img))
}

fn title_of(app: &ResalinatedApp, builtin: &Builtin) -> String {
    match builtin.icon {
        // The item only lends its icon there.
        _ if builtin.sas2 => builtin.name.to_string(),
        Icon::Item(item) => item_info(app, item)
            .map(|(title, _)| title)
            .unwrap_or_else(|| builtin.name.to_string()),
        Icon::Sprite(..) => builtin.name.to_string(),
    }
}

fn draw_icon(app: &ResalinatedApp, ui: &mut Ui, icon: Option<Icon>, size: f32) -> egui::Response {
    let size_vec = egui::vec2(size, size);
    let sas2 = app.active_game == Some(sas_parser::Game::Sas2);
    match icon {
        Some(Icon::Item(name)) if sas2 => {
            if let Some(catalog) = app.working_catalog.as_ref()
                && let Some(def) = catalog.loot_defs.iter().find(|def| def.name == name)
                && let Some(atlas) = app.item_atlas.as_ref()
                && let Some(uv) = atlas.icon_uv_for_img(def.img)
            {
                return ui.add(egui::Button::image(
                    egui::Image::from_texture(&atlas.texture)
                        .fit_to_exact_size(size_vec)
                        .uv(uv),
                ));
            }
        }
        Some(Icon::Item(name)) => {
            if let Some((_, img)) = item_info(app, name)
                && let Some(atlas) = app.sas1.item_atlas.as_ref()
                && let Some(uv) = atlas.icon_uv_for_img(img)
            {
                return ui.add(egui::Button::image(
                    egui::Image::from_texture(&atlas.texture)
                        .fit_to_exact_size(size_vec)
                        .uv(uv),
                ));
            }
        }
        Some(Icon::Sprite(cell, tint)) => {
            if let Some(texture) = app.sas1.sheet_textures.get("sprites")
                && let Some(sheets) = app.sas1.sheets.as_ref()
                && let Some(sheet) = sheets
                    .by_name
                    .get("sprites")
                    .and_then(|i| sheets.sheets.get(*i))
                && let Some(Some(cell)) = sheet.cells.get(cell)
                && cell.width > 0
                && cell.height > 0
            {
                let full = texture.size_vec2();
                let min = egui::pos2(cell.x as f32 / full.x, cell.y as f32 / full.y);
                let max = egui::pos2(
                    (cell.x + cell.width) as f32 / full.x,
                    (cell.y + cell.height) as f32 / full.y,
                );
                let scale = size / cell.width.max(cell.height) as f32;
                let fitted = egui::vec2(cell.width as f32 * scale, cell.height as f32 * scale);
                let pad = (size_vec - fitted) / 2.0 + ui.spacing().button_padding;
                let response =
                    ui.allocate_response(size_vec + 2.0 * ui.spacing().button_padding, egui::Sense::click());
                let visuals = ui.style().interact(&response);
                ui.painter()
                    .rect_filled(response.rect, 2.0, visuals.weak_bg_fill);
                egui::Image::from_texture(texture)
                    .uv(egui::Rect::from_min_max(min, max))
                    .tint(egui::Color32::from_rgb(tint[0], tint[1], tint[2]))
                    .paint_at(
                        ui,
                        egui::Rect::from_min_size(response.rect.min + pad, fitted),
                    );
                return response;
            }
        }
        None => {}
    }
    placeholder_tile(ui, size)
}

/// Tiles in grid order, grouped by side and kind.
fn tiles(app: &ResalinatedApp) -> Vec<(String, Vec<Tile>)> {
    let state = &app.projectile_rules;
    let catalog = catalog(app);
    let search = state.search.to_lowercase();
    let mut groups: Vec<(String, Vec<Tile>)> = Vec::new();
    let mut push = |group: String, tile: Tile| {
        if !search.is_empty()
            && !tile.title.to_lowercase().contains(&search)
            && !tile.key.to_lowercase().contains(&search)
        {
            return;
        }
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, list)) => list.push(tile),
            None => groups.push((group, vec![tile])),
        }
    };
    for (name, settings) in &state.file.custom {
        push(
            "Custom".to_string(),
            Tile {
                key: name.clone(),
                custom: true,
                title: name.clone(),
                builtin: catalog.builtin(&settings.base),
                changed: false,
            },
        );
    }
    for builtin in catalog.builtins {
        let side = if builtin.player { "Player" } else { "Enemy" };
        push(
            format!("{side}: {}", builtin.group),
            Tile {
                key: builtin.id.to_string(),
                custom: false,
                title: title_of(app, builtin),
                builtin: Some(builtin),
                changed: state
                    .file
                    .projectiles
                    .get(builtin.id)
                    .is_some_and(Settings::has_changes),
            },
        );
    }
    groups
}

fn current_settings(file: &ProjectilesFile, tile: &Tile) -> Settings {
    let stored = if tile.custom {
        file.custom.get(&tile.key)
    } else {
        file.projectiles.get(&tile.key)
    };
    match (stored, tile.builtin) {
        (Some(settings), _) => settings.clone(),
        (None, Some(builtin)) => builtin.settings(),
        (None, None) => Settings::default(),
    }
}

fn store(file: &mut ProjectilesFile, tile: &Tile, mut settings: Settings) {
    settings.base_gravity = settings
        .gravity
        .and_then(|_| tile.builtin.map(|b| b.gravity));
    if tile.custom {
        file.custom.insert(tile.key.clone(), settings);
    } else if settings.has_changes() {
        file.projectiles.insert(tile.key.clone(), settings);
    } else {
        file.projectiles.remove(&tile.key);
    }
}

fn blocked(tile: &Tile, field: Field) -> Option<&'static str> {
    tile.builtin.and_then(|b| b.blocked(field))
}

/// A row with a checkbox that stores a value only while it is changed.
fn number_row(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<f32>,
    default: f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
    reason: Option<&str>,
) {
    ui.add_enabled_ui(reason.is_none(), |ui| {
        let mut enabled = value.is_some();
        if ui.checkbox(&mut enabled, label).changed() {
            *value = enabled.then_some(default);
        }
    });
    ui.horizontal(|ui| {
        if let Some(reason) = reason {
            ui.weak(reason);
            return;
        }
        match value {
            Some(number) => {
                ui.add(egui::DragValue::new(number).range(range).speed(speed));
            }
            None => {
                ui.weak(format!("game value ({default})"));
            }
        }
    });
    ui.end_row();
}

fn element_combo(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    elements: &[&str],
    element: &mut String,
    unset: Option<&str>,
) {
    let selected = if element.is_empty() {
        unset.unwrap_or("fire").to_string()
    } else {
        element.clone()
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if let Some(unset) = unset
                && ui.selectable_label(element.is_empty(), unset).clicked()
            {
                element.clear();
            }
            for &name in elements {
                if ui.selectable_label(element == name, name).clicked() {
                    *element = name.to_string();
                }
            }
        });
}

fn effect_label(effect: &Effect) -> &'static str {
    match effect {
        Effect::Area { .. } => "Area damage",
        Effect::Effect { .. } => "Action effect",
        Effect::Sound { .. } => "Sound",
        Effect::Heal { .. } => "Heal shooter",
    }
}

fn label_in(effect: &Effect, sas2: bool) -> &'static str {
    match effect {
        Effect::Effect { .. } if sas2 => "Custom projectile",
        _ => effect_label(effect),
    }
}

fn show_effects(
    ui: &mut Ui,
    id: &str,
    effects: &mut Vec<Effect>,
    names: &[String],
    catalog: &Catalog,
) {
    // SaS2Resalter spawns only custom projectiles from an effect, and its area damage has no element.
    let sas2 = std::ptr::eq(catalog.builtins, crate::projectile_rules_sas2::BUILTINS);
    let mut removed = None;
    for (index, effect) in effects.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(label_in(effect, sas2));
            match effect {
                Effect::Area {
                    radius,
                    damage,
                    element,
                } => {
                    ui.label("radius");
                    ui.add(egui::DragValue::new(radius).range(1.0..=2000.0));
                    ui.label("damage");
                    ui.add(egui::DragValue::new(damage).range(0.0..=100000.0));
                    if !sas2 {
                        element_combo(ui, (id, index), catalog.elements, element, None);
                    }
                }
                Effect::Effect { name } => {
                    ui.add(egui::TextEdit::singleline(name).desired_width(140.0));
                    egui::ComboBox::from_id_salt((id, index))
                        .selected_text("Pick")
                        .show_ui(ui, |ui| {
                            let built_in = crate::tabs::item_bonus::SHOT_EFFECTS
                                .iter()
                                .filter(|_| !sas2)
                                .map(|s| s.to_string());
                            for choice in built_in.chain(names.iter().cloned()) {
                                if ui.selectable_label(*name == choice, &choice).clicked() {
                                    *name = choice;
                                }
                            }
                        });
                }
                Effect::Sound { name } => {
                    ui.add(
                        egui::TextEdit::singleline(name)
                            .hint_text("sound cue")
                            .desired_width(160.0),
                    );
                }
                Effect::Heal { amount } => {
                    ui.add(egui::DragValue::new(amount).range(0.0..=100000.0));
                }
            }
            if ui.small_button("Remove").clicked() {
                removed = Some(index);
            }
        });
    }
    if let Some(index) = removed {
        effects.remove(index);
    }
    ui.menu_button("Add effect", |ui| {
        let choices = [
            Effect::Area {
                radius: 100.0,
                damage: 20.0,
                element: "fire".into(),
            },
            Effect::Effect {
                name: if sas2 { String::new() } else { "fireball".into() },
            },
            Effect::Sound {
                name: String::new(),
            },
            Effect::Heal { amount: 10.0 },
        ];
        for choice in choices {
            if ui.button(label_in(&choice, sas2)).clicked() {
                effects.push(choice);
                ui.close();
            }
        }
    });
}

fn show_fields(
    ui: &mut Ui,
    tile: &Tile,
    settings: &mut Settings,
    names: &[String],
    catalog: &Catalog,
) {
    let gravity = tile.builtin.map_or(0.0, |b| b.gravity);
    egui::Grid::new(("projectile_rules_fields", &tile.key))
        .num_columns(2)
        .show(ui, |ui| {
            number_row(ui, "Speed multiplier", &mut settings.speed, 1.0, 0.05..=10.0, 0.01, blocked(tile, Field::Speed));
            number_row(ui, "Gravity", &mut settings.gravity, gravity, -5000.0..=10000.0, 10.0, blocked(tile, Field::Gravity));
            number_row(ui, "Lifetime multiplier", &mut settings.lifetime, 1.0, 0.05..=20.0, 0.01, blocked(tile, Field::Lifetime));
            number_row(ui, "Size multiplier", &mut settings.size, 1.0, 0.1..=10.0, 0.01, blocked(tile, Field::Size));
            number_row(ui, "Damage multiplier", &mut settings.damage, 1.0, 0.0..=100.0, 0.01, blocked(tile, Field::Damage));

            ui.label("Element");
            match blocked(tile, Field::Element) {
                Some(reason) => {
                    ui.weak(reason);
                }
                None => element_combo(
                    ui,
                    ("element", &tile.key),
                    catalog.elements,
                    &mut settings.element,
                    Some("game value"),
                ),
            }
            ui.end_row();

            ui.label("Pierce");
            match blocked(tile, Field::Pierce) {
                Some(reason) => {
                    ui.weak(reason);
                }
                None => pierce_combo(ui, ("pierce", &tile.key), &mut settings.pierce, tile.builtin.is_some_and(|b| b.sas2)),
            }
            ui.end_row();

            if settings.pierce == Pierce::Pierce && blocked(tile, Field::Pierce).is_none() {
                number_row(ui, "Damage kept per extra target", &mut settings.pierce_kept, 1.0, 0.0..=2.0, 0.01, None);
            }
        });
    if let Some(note) = tile.builtin.and_then(Builtin::note) {
        ui.weak(note);
    }
    ui.add_space(6.0);
    for (title, field, effects) in [
        ("Effects on hit", Field::OnHit, &mut settings.on_hit),
        ("Effects on expiry", Field::OnExpire, &mut settings.on_expire),
    ] {
        ui.strong(title);
        match blocked(tile, field) {
            Some(reason) => {
                ui.weak(reason);
            }
            None => show_effects(ui, title, effects, names, catalog),
        }
        ui.add_space(4.0);
    }
}

fn pierce_combo(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pierce: &mut Pierce,
    sas2: bool,
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(pierce.label(sas2))
        .show_ui(ui, |ui| {
            for value in [Pierce::Follow, Pierce::Pierce, Pierce::Never] {
                ui.selectable_value(pierce, value, value.label(sas2));
            }
        });
}

/// Clone a built in (with its changes) or another custom projectile under a new name.
pub fn add_custom(
    catalog: &Catalog,
    file: &mut ProjectilesFile,
    name: &str,
    source: &str,
    custom: bool,
) -> bool {
    let name = name.trim();
    if data::name_problem(file, name).is_some() {
        return false;
    }
    let settings = if custom {
        let Some(mut copy) = file.custom.get(source).cloned() else {
            return false;
        };
        copy.script_id.clear();
        copy
    } else {
        let Some(builtin) = catalog.builtin(source) else {
            return false;
        };
        if builtin.clone_blocked().is_some() {
            return false;
        }
        builtin.clone_settings(file.projectiles.get(source))
    };
    file.custom.insert(name.to_string(), settings);
    true
}

fn free_script_id(scripts: &crate::spells::SpellScriptsFile, name: &str) -> String {
    let base = format!("projectile_{}", data::normalize_name(name));
    let mut id = base.clone();
    let mut suffix = 2;
    while scripts.scripts.contains_key(&id) {
        id = format!("{base}_{suffix}");
        suffix += 1;
    }
    id
}

/// Give a cloned custom projectile its own copy of the source's behavior.
fn copy_script(
    state: &mut State,
    scripts: &mut crate::spells::SpellScriptsFile,
    source: &str,
    name: &str,
) {
    let Some(mut script) = state
        .file
        .custom
        .get(source)
        .and_then(|settings| scripts.scripts.get(&settings.script_id))
        .cloned()
    else {
        return;
    };
    let id = free_script_id(scripts, name);
    script.id = id.clone();
    script.name = name.to_string();
    scripts.scripts.insert(id.clone(), script);
    if let Some(settings) = state.file.custom.get_mut(name) {
        settings.script_id = id;
    }
}

fn open_script(app: &mut ResalinatedApp, name: &str) {
    let Some(settings) = app.projectile_rules.file.custom.get_mut(name) else {
        return;
    };
    if settings.script_id.is_empty() {
        settings.script_id = free_script_id(&app.spell_scripts, name);
    }
    let id = settings.script_id.clone();
    app.spell_scripts.scripts.entry(id.clone()).or_insert_with(|| {
        crate::script::graph::GraphScript {
            id: id.clone(),
            name: name.to_string(),
            ..Default::default()
        }
    });
    app.projectile_rules.editing_script = Some(name.to_string());
    app.spell_editor.open = true;
}

fn show_panel(app: &mut ResalinatedApp, ui: &mut Ui, selected: &[Tile]) {
    let sas2 = app.active_game == Some(sas_parser::Game::Sas2);
    let names = data::custom_names(&app.projectile_rules.file);
    let catalog = catalog(app);
    match selected {
        [] => {
            ui.weak("Select a projectile to edit it.");
        }
        [tile] => {
            ui.horizontal(|ui| {
                let size = app.config.item_icon_size;
                draw_icon(app, ui, tile.builtin.map(|b| b.icon), size);
                ui.vertical(|ui| {
                    ui.heading(&tile.title);
                    let side = if tile.custom {
                        "Custom projectile"
                    } else if tile.builtin.is_some_and(|b| b.player) {
                        "Player side"
                    } else {
                        "Enemy side"
                    };
                    ui.weak(side);
                });
            });
            if tile.custom {
                let base = tile
                    .builtin
                    .map(|b| title_of(app, b))
                    .unwrap_or_else(|| "unknown".into());
                ui.label(format!(
                    "Cloned from {base}. Pick it under Shoots on a weapon or consumable."
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button("Edit behavior")
                        .on_hover_text("Events: Cast runs on spawn, Tick in flight, Hit on hit, Expire on expiry")
                        .clicked()
                    {
                        open_script(app, &tile.key);
                    }
                    if ui.button("Delete").clicked() {
                        if let Some(settings) = app.projectile_rules.file.custom.remove(&tile.key) {
                            app.spell_scripts.scripts.remove(&settings.script_id);
                        }
                        app.projectile_rules.selected = None;
                        app.projectile_rules.selected_many.clear();
                    }
                });
                if !app.projectile_rules.file.custom.contains_key(&tile.key) {
                    return;
                }
            } else if ui.button("Reset to game values").clicked() {
                app.projectile_rules.file.projectiles.remove(&tile.key);
            }
            ui.separator();
            let mut settings = current_settings(&app.projectile_rules.file, tile);
            let before = settings.clone();
            show_fields(ui, tile, &mut settings, &names, catalog);
            if settings != before {
                store(&mut app.projectile_rules.file, tile, settings);
            }
            ui.separator();
            ui.strong("Clone as custom projectile");
            if let Some(reason) = tile.builtin.and_then(Builtin::clone_blocked) {
                ui.weak(format!("Not available, {reason}."));
                return;
            }
            let state = &mut app.projectile_rules;
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_name)
                        .hint_text("name")
                        .desired_width(160.0),
                );
                let problem = data::name_problem(&state.file, &state.new_name);
                if ui
                    .add_enabled(problem.is_none(), egui::Button::new("Clone"))
                    .clicked()
                    && add_custom(catalog, &mut state.file, &state.new_name, &tile.key, tile.custom)
                {
                    let name = std::mem::take(&mut state.new_name);
                    if tile.custom {
                        copy_script(state, &mut app.spell_scripts, &tile.key, name.trim());
                    }
                }
                if let Some(problem) = problem.filter(|_| !state.new_name.is_empty()) {
                    ui.colored_label(egui::Color32::LIGHT_RED, problem);
                }
            });
        }
        many => {
            ui.heading(format!("{} projectiles selected", many.len()));
            let allowed: Vec<&Tile> = many
                .iter()
                .filter(|t| blocked(t, Field::Pierce).is_none())
                .collect();
            ui.label(format!("Pierce can be set on {} of them.", allowed.len()));
            ui.horizontal_wrapped(|ui| {
                for value in [Pierce::Follow, Pierce::Pierce, Pierce::Never] {
                    if ui.button(value.label(sas2)).clicked() {
                        for tile in &allowed {
                            let mut settings = current_settings(&app.projectile_rules.file, tile);
                            settings.pierce = value;
                            store(&mut app.projectile_rules.file, tile, settings);
                        }
                    }
                }
            });
            if ui.button("Reset selected to game values").clicked() {
                for tile in many.iter().filter(|t| !t.custom) {
                    app.projectile_rules.file.projectiles.remove(&tile.key);
                }
            }
        }
    }
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let sas2 = app.active_game == Some(sas_parser::Game::Sas2);
    if !sas2 {
        app.sas1.ensure_atlas(ui.ctx());
        let _ = app.sas1.sheet_texture(ui.ctx(), "sprites");
    }

    let pierce = if sas2 {
        "Pierce normally comes from the Pierce tab. Choosing Pierce or Never pierce here overrides that tab."
    } else {
        "Pierce normally comes from the weapon. Choosing Pierce or Never pierce here overrides the weapon."
    };
    ui.label(format!(
        "Player and enemy projectiles are set separately, even when they look the same.\n{pierce}\nIn co-op every player needs the same preset."
    ));
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut app.projectile_rules.search)
                .hint_text("name")
                .desired_width(180.0),
        );
        crate::tabs::multisel::mouse_help_button(ui, &[]);
    });
    ui.separator();

    let groups = tiles(app);
    let flat: Vec<Tile> = groups.iter().flat_map(|(_, list)| list.clone()).collect();
    let mut selected: Vec<usize> = app
        .projectile_rules
        .selected_many
        .iter()
        .chain(app.projectile_rules.selected.iter())
        .copied()
        .filter(|i| *i < flat.len())
        .collect();
    selected.sort_unstable();
    selected.dedup();
    let selected: Vec<Tile> = selected.into_iter().map(|i| flat[i].clone()).collect();

    egui::Panel::right("projectile_rules_panel")
        .resizable(true)
        .default_size(420.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| show_panel(app, ui, &selected));
        });

    let mut next = 0;
    let tile_groups: Vec<TileGroup> = groups
        .iter()
        .map(|(title, list)| TileGroup {
            title: format!("{title} ({})", list.len()),
            entries: list
                .iter()
                .map(|tile| {
                    let entry = TileEntry {
                        id: next,
                        display_name: tile.title.clone(),
                        extra_lines: 1,
                    };
                    next += 1;
                    entry
                })
                .collect(),
            ..Default::default()
        })
        .collect();

    let mut gsel = std::mem::take(&mut app.projectile_rules.grid_sel);
    let mut single = app.projectile_rules.selected;
    let mut multi = std::mem::take(&mut app.projectile_rules.selected_many);
    egui::CentralPanel::default().show(ui, |ui| {
        tile_grid(
            ui,
            app.config.item_icon_size,
            app.config.grid_font_size,
            app.config.category_font_size,
            &tile_groups,
            true,
            TileSelection {
                gsel: &mut gsel,
                selected: &mut single,
                selected_many: &mut multi,
            },
            &mut |ui, entry, metrics, is_sel| {
                let Some(tile) = flat.get(entry.id) else {
                    return placeholder_tile(ui, metrics.icon_size);
                };
                let response = draw_icon(app, ui, tile.builtin.map(|b| b.icon), metrics.icon_size);
                ui.set_max_width(response.rect.width());
                crate::tabs::monster_grid::wrapped_label(
                    ui,
                    &entry.display_name,
                    metrics.font_size,
                    is_sel,
                );
                if tile.changed {
                    ui.colored_label(crate::tabs::monster_grid::MODIFIED_COLOR, "changed");
                }
                response.on_hover_text(&tile.key)
            },
        );
    });
    app.projectile_rules.grid_sel = gsel;
    app.projectile_rules.selected = single;
    app.projectile_rules.selected_many = multi;
}
