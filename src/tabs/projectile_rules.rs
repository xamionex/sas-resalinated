//! Projectile rules of both games: per side settings of built in projectiles and custom clones.

use crate::app::ResalinatedApp;
use crate::projectile_members::{Members, item_members, monster_members};
use crate::projectile_rules::{
    self as data, Builtin, Catalog, Effect, Field, Icon, Pierce, ProjectilesFile, Settings,
};
use crate::tabs::monster_grid::{TileEntry, TileGroup, TileSelection, placeholder_tile, tile_grid};
use eframe::egui;
use egui::Ui;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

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
    /// Built in projectiles that show their items or monsters, by id.
    expanded: HashSet<&'static str>,
    /// Monsters of each projectile with the game folder they were read from.
    monsters: Option<(PathBuf, Members)>,
}

/// An item or monster shown under its projectile.
#[derive(Clone)]
struct Member {
    /// "item:name" or "monster:name".
    source: String,
    /// Index in the loot or monster catalog.
    index: usize,
}

#[derive(Clone)]
struct Tile {
    /// Catalog id of a built in, or the name of a custom projectile.
    key: String,
    custom: bool,
    title: String,
    builtin: Option<&'static Builtin>,
    changed: bool,
    /// Set on the tiles inside an expanded projectile, whose `builtin` is that projectile.
    member: Option<Member>,
    /// Items or monsters this projectile can expand into.
    inside: usize,
    /// How many of them have their own changes.
    changed_inside: usize,
    /// Color of the frame around an expanded projectile and everything inside it.
    frame: Option<egui::Color32>,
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

fn first_title(titles: &[String], name: &str) -> String {
    titles
        .first()
        .filter(|title| !title.is_empty())
        .cloned()
        .unwrap_or_else(|| name.to_string())
}

/// Name of a member's item or monster in the open game.
pub fn source_title(app: &ResalinatedApp, source: &str) -> String {
    let (kind, name) = source.split_once(':').unwrap_or(("", source));
    let title = if kind == "monster" {
        app.working_monster_catalog
            .as_ref()
            .and_then(|catalog| catalog.monsters.iter().find(|m| m.name == name))
            .map(|m| first_title(&m.titles, name))
    } else {
        app.working_catalog
            .as_ref()
            .and_then(|catalog| catalog.loot_defs.iter().find(|d| d.name == name))
            .map(|d| first_title(&d.title, name))
    };
    title.unwrap_or_else(|| name.to_string())
}

fn draw_loot_icon(app: &ResalinatedApp, ui: &mut Ui, img: i32, size: f32) -> egui::Response {
    if let Some(atlas) = app.item_atlas.as_ref()
        && let Some(uv) = atlas.icon_uv_for_img(img)
    {
        return ui.add(egui::Button::image(
            egui::Image::from_texture(&atlas.texture)
                .fit_to_exact_size(egui::vec2(size, size))
                .uv(uv),
        ));
    }
    placeholder_tile(ui, size)
}

/// The icon of a tile. Members use the picture of their item or monster.
fn draw_tile_icon(app: &mut ResalinatedApp, ui: &mut Ui, tile: &Tile, size: f32) -> egui::Response {
    let Some(member) = &tile.member else {
        return draw_icon(app, ui, tile.builtin.map(|b| b.icon), size);
    };
    if member.source.starts_with("monster:") {
        let monster = app
            .working_monster_catalog
            .as_ref()
            .and_then(|catalog| catalog.monsters.get(member.index))
            .map(|m| (m.def.clone(), m.texture.clone()));
        if let Some((def, texture)) = monster
            && !texture.is_empty()
            && let Some(handle) = app.monster_texture_cache.get_or_assemble(ui.ctx(), &def, &texture)
        {
            let pad = 2.0 * ui.spacing().button_padding;
            let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size) + pad, egui::Sense::click());
            let fill = ui.style().interact(&response).weak_bg_fill;
            ui.painter().rect_filled(rect, 2.0, fill);
            let full = handle.size_vec2();
            let fitted = full * (size / full.x.max(full.y).max(1.0));
            egui::Image::from_texture(&handle)
                .paint_at(ui, egui::Rect::from_center_size(rect.center(), fitted));
            return response;
        }
        return placeholder_tile(ui, size);
    }
    let img = app
        .working_catalog
        .as_ref()
        .and_then(|catalog| catalog.loot_defs.get(member.index))
        .map(|def| def.img);
    match img {
        Some(img) => draw_loot_icon(app, ui, img, size),
        None => placeholder_tile(ui, size),
    }
}

/// Frame color of an expanded projectile. Neighbors in the list get clearly different hues.
fn frame_color(builtin: &Builtin, catalog: &Catalog) -> egui::Color32 {
    let index = catalog.builtins.iter().position(|b| b.id == builtin.id).unwrap_or(0);
    egui::ecolor::Hsva::new((0.55 + index as f32 * 0.618) % 1.0, 0.7, 0.95, 1.0).into()
}

fn draw_icon(app: &ResalinatedApp, ui: &mut Ui, icon: Option<Icon>, size: f32) -> egui::Response {
    let size_vec = egui::vec2(size, size);
    let sas2 = app.active_game == Some(sas_parser::Game::Sas2);
    match icon {
        Some(Icon::Item(name)) if sas2 => {
            if let Some(catalog) = app.working_catalog.as_ref()
                && let Some(def) = catalog.loot_defs.iter().find(|def| def.name == name)
            {
                return draw_loot_icon(app, ui, def.img, size);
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

/// Items and monsters of every projectile. Only Salt and Sacrifice groups several under one.
fn all_members(app: &mut ResalinatedApp) -> Members {
    if app.active_game != Some(sas_parser::Game::Sas2) {
        return Members::new();
    }
    if let (Some(game), Some(catalog)) = (&app.game_path, &app.working_monster_catalog) {
        let state = &mut app.projectile_rules;
        if state.monsters.as_ref().is_none_or(|(read, _)| read != game) {
            state.monsters = Some((game.clone(), monster_members(game, catalog)));
        }
    }
    let mut members = app.working_catalog.as_ref().map(item_members).unwrap_or_default();
    if let Some((_, monsters)) = &app.projectile_rules.monsters {
        members.extend(monsters.iter().map(|(id, list)| (*id, list.clone())));
    }
    members
}

fn member_tiles(app: &ResalinatedApp, builtin: &'static Builtin, indices: &[usize]) -> Vec<Tile> {
    indices
        .iter()
        .filter_map(|&index| {
            let (source, title) = if builtin.player {
                let def = app.working_catalog.as_ref()?.loot_defs.get(index)?;
                (format!("item:{}", def.name), first_title(&def.title, &def.name))
            } else {
                let monster = app.working_monster_catalog.as_ref()?.monsters.get(index)?;
                (format!("monster:{}", monster.name), first_title(&monster.titles, &monster.name))
            };
            let key = data::member_key(builtin.id, &source);
            Some(Tile {
                changed: app
                    .projectile_rules
                    .file
                    .members
                    .get(&key)
                    .is_some_and(Settings::has_changes),
                key,
                custom: false,
                title,
                builtin: Some(builtin),
                member: Some(Member { source, index }),
                inside: 0,
                changed_inside: 0,
                frame: None,
            })
        })
        .collect()
}

/// Tiles in grid order, grouped by side and kind.
fn tiles(app: &ResalinatedApp, members: &Members) -> Vec<(String, Vec<Tile>)> {
    let state = &app.projectile_rules;
    let catalog = catalog(app);
    let search = state.search.to_lowercase();
    let mut groups: Vec<(String, Vec<Tile>)> = Vec::new();
    let found = |tile: &Tile| {
        search.is_empty()
            || tile.title.to_lowercase().contains(&search)
            || tile.key.to_lowercase().contains(&search)
    };
    let mut push = |group: String, tile: Tile| match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, list)) => list.push(tile),
            None => groups.push((group, vec![tile])),
        };
    for (name, settings) in &state.file.custom {
        let tile = Tile {
            key: name.clone(),
            custom: true,
            title: name.clone(),
            builtin: catalog.builtin(&settings.base),
            changed: false,
            member: None,
            inside: 0,
            changed_inside: 0,
            frame: None,
        };
        if found(&tile) {
            push("Custom".to_string(), tile);
        }
    }
    for builtin in catalog.builtins {
        let side = if builtin.player { "Player" } else { "Enemy" };
        let inside = members
            .get(builtin.id)
            .map(|indices| member_tiles(app, builtin, indices))
            .unwrap_or_default();
        let tile = Tile {
            key: builtin.id.to_string(),
            custom: false,
            title: title_of(app, builtin),
            builtin: Some(builtin),
            changed: state
                .file
                .projectiles
                .get(builtin.id)
                .is_some_and(Settings::has_changes),
            member: None,
            inside: inside.len(),
            changed_inside: inside.iter().filter(|tile| tile.changed).count(),
            frame: None,
        };
        let expanded = state.expanded.contains(builtin.id);
        // A search that only fits something inside a projectile shows just that.
        let whole = found(&tile);
        let mut run = vec![tile];
        run.extend(inside.into_iter().filter(|tile| {
            if whole { expanded } else { found(tile) }
        }));
        if !whole && run.len() == 1 {
            continue;
        }
        if let [_, .., _] = run[..] {
            let color = frame_color(builtin, catalog);
            for tile in &mut run {
                tile.frame = Some(color);
            }
        }
        for tile in run {
            push(format!("{side}: {}", builtin.group), tile);
        }
    }
    groups
}

/// Where the changes of a tile that is not a custom projectile are kept.
fn built_in_entries<'a>(file: &'a ProjectilesFile, tile: &Tile) -> &'a BTreeMap<String, Settings> {
    if tile.member.is_some() { &file.members } else { &file.projectiles }
}

fn built_in_entries_mut<'a>(
    file: &'a mut ProjectilesFile,
    tile: &Tile,
) -> &'a mut BTreeMap<String, Settings> {
    if tile.member.is_some() { &mut file.members } else { &mut file.projectiles }
}

fn current_settings(file: &ProjectilesFile, tile: &Tile) -> Settings {
    let stored = if tile.custom {
        file.custom.get(&tile.key)
    } else {
        built_in_entries(file, tile).get(&tile.key)
    };
    match (stored, tile.builtin) {
        (Some(settings), _) => settings.clone(),
        (None, Some(builtin)) if let Some(member) = &tile.member => {
            builtin.member_settings(&member.source)
        }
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
        built_in_entries_mut(file, tile).insert(tile.key.clone(), settings);
    } else {
        built_in_entries_mut(file, tile).remove(&tile.key);
    }
}

fn blocked(tile: &Tile, field: Field) -> Option<&'static str> {
    tile.builtin.and_then(|b| b.blocked(field))
}

/// What a number is while it is not changed.
#[derive(Clone, Copy)]
enum Unset {
    Game(f32),
    /// A member follows the projectile it belongs to.
    Group(f32),
}

/// A row with a checkbox that stores a value only while it is changed.
fn number_row(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<f32>,
    unset: Unset,
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
    reason: Option<&str>,
) {
    let (Unset::Game(default) | Unset::Group(default)) = unset;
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
                ui.weak(match unset {
                    Unset::Game(value) => format!("game value ({value})"),
                    Unset::Group(value) => format!("same as group ({value})"),
                });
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
    group: Option<&Settings>,
) {
    let unset = |value: fn(&Settings) -> Option<f32>, game: f32| match group {
        Some(group) => Unset::Group(value(group).unwrap_or(game)),
        None => Unset::Game(game),
    };
    let gravity = tile.builtin.map_or(0.0, |b| b.gravity);
    egui::Grid::new(("projectile_rules_fields", &tile.key))
        .num_columns(2)
        .show(ui, |ui| {
            number_row(ui, "Speed multiplier", &mut settings.speed, unset(|s| s.speed, 1.0), 0.05..=10.0, 0.01, blocked(tile, Field::Speed));
            number_row(ui, "Gravity", &mut settings.gravity, unset(|s| s.gravity, gravity), -5000.0..=10000.0, 10.0, blocked(tile, Field::Gravity));
            number_row(ui, "Lifetime multiplier", &mut settings.lifetime, unset(|s| s.lifetime, 1.0), 0.05..=20.0, 0.01, blocked(tile, Field::Lifetime));
            number_row(ui, "Size multiplier", &mut settings.size, unset(|s| s.size, 1.0), 0.1..=10.0, 0.01, blocked(tile, Field::Size));
            number_row(ui, "Damage multiplier", &mut settings.damage, unset(|s| s.damage, 1.0), 0.0..=100.0, 0.01, blocked(tile, Field::Damage));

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
                    Some(if group.is_some() { "same as group" } else { "game value" }),
                ),
            }
            ui.end_row();

            ui.label("Pierce");
            match blocked(tile, Field::Pierce) {
                Some(reason) => {
                    ui.weak(reason);
                }
                None => pierce_combo(ui, ("pierce", &tile.key), &mut settings.pierce, tile_follow_label(tile)),
            }
            ui.end_row();

            if settings.pierce == Pierce::Pierce && blocked(tile, Field::Pierce).is_none() {
                number_row(ui, "Damage kept per extra target", &mut settings.pierce_kept, unset(|s| s.pierce_kept, 1.0), 0.0..=2.0, 0.01, None);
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
            None => {
                if effects.is_empty() && group.is_some() {
                    ui.weak("Same as group. Adding one here replaces the group's.");
                }
                show_effects(ui, title, effects, names, catalog);
            }
        }
        ui.add_space(4.0);
    }
}

fn tile_follow_label(tile: &Tile) -> &'static str {
    if tile.member.is_some() {
        "Same as group"
    } else {
        Pierce::Follow.label(tile.builtin.is_some_and(|b| b.sas2))
    }
}

fn pierce_combo(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    pierce: &mut Pierce,
    follow: &str,
) {
    let label = |value: Pierce| match value {
        Pierce::Follow => follow,
        other => other.label(true),
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(label(*pierce))
        .show_ui(ui, |ui| {
            for value in [Pierce::Follow, Pierce::Pierce, Pierce::Never] {
                ui.selectable_value(pierce, value, label(value));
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
                draw_tile_icon(app, ui, tile, size);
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
            } else {
                let group = tile.member.as_ref().and(tile.builtin);
                if let Some(group) = group {
                    ui.label(format!(
                        "Part of {}.\nOnly this one changes. Anything you don't set follows the group.",
                        group.name
                    ));
                }
                let label = if group.is_some() { "Reset to group values" } else { "Reset to game values" };
                if ui.button(label).clicked() {
                    built_in_entries_mut(&mut app.projectile_rules.file, tile).remove(&tile.key);
                }
            }
            ui.separator();
            let mut settings = current_settings(&app.projectile_rules.file, tile);
            let before = settings.clone();
            let group = tile.member.as_ref().and(tile.builtin).map(|builtin| {
                let stored = app.projectile_rules.file.projectiles.get(builtin.id).cloned();
                stored.unwrap_or_else(|| builtin.settings())
            });
            show_fields(ui, tile, &mut settings, &names, catalog, group.as_ref());
            if settings != before {
                store(&mut app.projectile_rules.file, tile, settings);
            }
            if tile.member.is_some() {
                return;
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
            if ui.button("Reset selected").clicked() {
                for tile in many.iter().filter(|t| !t.custom) {
                    built_in_entries_mut(&mut app.projectile_rules.file, tile).remove(&tile.key);
                }
            }
        }
    }
}

/// Expand or collapse a projectile. The selection is kept by key, since the tiles after it move.
fn toggle(app: &mut ResalinatedApp, id: &'static str, before: &[Tile], members: &Members) {
    let state = &mut app.projectile_rules;
    if !state.expanded.remove(id) {
        state.expanded.insert(id);
    }
    let after: Vec<String> = tiles(app, members)
        .into_iter()
        .flat_map(|(_, list)| list)
        .map(|tile| tile.key)
        .collect();
    let moved = |index: &usize| {
        let key = &before.get(*index)?.key;
        after.iter().position(|other| other == key)
    };
    let state = &mut app.projectile_rules;
    state.selected = state.selected.as_ref().and_then(moved);
    state.selected_many = state.selected_many.iter().filter_map(moved).collect();
    state.grid_sel.anchor = None;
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
    if sas2 {
        ui.label("Right-click a projectile to show the spells, weapons or monsters that use it, and change them one by one.\nRight-click again to hide them.");
    }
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

    let members = all_members(app);
    let groups = tiles(app, &members);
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
            title: format!("{title} ({})", list.iter().filter(|tile| tile.member.is_none()).count()),
            entries: list
                .iter()
                .map(|tile| {
                    let entry = TileEntry {
                        id: next,
                        display_name: tile.title.clone(),
                        extra_lines: usize::from(tile.changed || tile.changed_inside > 0),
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
    let mut toggled = None;
    let mut frames: BTreeMap<&str, (egui::Color32, egui::Rect)> = BTreeMap::new();
    let mut clip = egui::Rect::NOTHING;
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
                let response = draw_tile_icon(app, ui, tile, metrics.icon_size);
                if response.secondary_clicked() && (tile.inside > 0 || tile.member.is_some()) {
                    toggled = tile.builtin.map(|b| b.id);
                }
                ui.set_max_width(response.rect.width());
                crate::tabs::monster_grid::wrapped_label(
                    ui,
                    &entry.display_name,
                    metrics.font_size,
                    is_sel,
                );
                if tile.changed {
                    ui.colored_label(crate::tabs::monster_grid::MODIFIED_COLOR, "changed");
                } else if tile.changed_inside > 0 {
                    ui.colored_label(
                        crate::tabs::monster_grid::MODIFIED_COLOR,
                        format!("{} inside", tile.changed_inside),
                    );
                }
                if let (Some(color), Some(builtin)) = (tile.frame, tile.builtin) {
                    // Tiles scrolled far out of view are not drawn, which puts that edge out of view too.
                    let (_, rect) = frames.entry(builtin.id).or_insert((color, egui::Rect::NOTHING));
                    *rect = rect.union(ui.min_rect());
                    // The first tile touches the edge of the scroll area, so leave room for the line beside it.
                    clip = ui.clip_rect();
                    clip.min.x -= 6.0;
                }
                if tile.inside == 0 {
                    return response.on_hover_text(&tile.key);
                }
                let what = match tile.builtin {
                    Some(b) if !b.player => "monsters",
                    Some(b) if b.group == "Spells" => "spells",
                    _ => "items",
                };
                response.on_hover_text(format!(
                    "{}\nRight-click to show or hide its {} {what}\n{} changed",
                    tile.key, tile.inside, tile.changed_inside
                ))
            },
        );
        for (color, rect) in frames.values() {
            ui.painter().with_clip_rect(clip).rect_stroke(
                rect.expand2(egui::vec2(4.0, 3.0)),
                3.0,
                egui::Stroke::new(2.0, *color),
                egui::StrokeKind::Middle,
            );
        }
    });
    app.projectile_rules.grid_sel = gsel;
    app.projectile_rules.selected = single;
    if let Some(id) = toggled {
        toggle(app, id, &flat, &members);
    }
    app.projectile_rules.selected_many = multi;
}
