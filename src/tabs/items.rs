use crate::app::ResalinatedApp;
use crate::atlas::ItemAtlas;
use crate::magic_slot::MagicSlotOverrides;
use crate::spell_weapons::WEAPON_MAGIC_SLOT_IDS;
use crate::tabs::utils::{
    CHANGED_COLOR, field_row, language_indices, language_name, language_short,
};
use eframe::egui;
use egui::{Response, Ui};
use sas_parser::Game;
use sas_parser::loot_catalog::{LootCatalog, LootDef, LootField, LootFieldValue};
use sas_parser::loot_names;
use std::collections::HashMap;

/// Draw one icon button.
/// Vanilla icons come from the items atlas
/// An icon at or beyond the vanilla capacity is a custom icon drawn from the custom-icon atlas.
/// A missing/empty icon renders an invisible placeholder so grid columns stay aligned.
pub fn draw_image_button(
    ui: &mut Ui,
    atlas: Option<&ItemAtlas>,
    def: Option<&LootDef>,
    icon_size: f32,
    image_editor: &crate::image_editor::ImageEditor,
) -> Response {
    // Custom icon?
    if let Some(d) = def {
        let cap = image_editor.capacity as i32;
        if cap > 0 && d.img >= cap {
            let local = d.img - cap;
            if let Some((_, handle)) = image_editor.icons.iter().find(|(i, _)| *i == local) {
                return ui.add(egui::Button::image(
                    egui::Image::from_texture(handle)
                        .fit_to_exact_size(egui::vec2(icon_size, icon_size)),
                ));
            }
        }
    }

    let uv = atlas.zip(def).and_then(|(a, d)| {
        a.icon_uv(d).or_else(|| {
            // Some custom items carry a usable alternate image while the primary one is outside the atlas.
            (d.alt_img > 0)
                .then(|| a.icon_uv_for_img(d.alt_img))
                .flatten()
        })
    });
    if let (Some(uv), Some(atlas)) = (uv, atlas) {
        ui.add(egui::Button::image(
            egui::Image::from_texture(&atlas.texture)
                .fit_to_exact_size(egui::vec2(icon_size, icon_size))
                .uv(uv),
        ))
    } else {
        crate::tabs::monster_grid::placeholder_tile(ui, icon_size)
    }
}

/// Render a word-wrapped item name. When `selected`, the name is green.
pub fn add_item_label(ui: &mut Ui, title: &str, font_size: f32, selected: bool) {
    let color = if selected {
        egui::Color32::LIGHT_GREEN
    } else {
        ui.visuals().text_color()
    };
    for word in title.split_whitespace() {
        ui.add(
            egui::Label::new(egui::RichText::new(word).size(font_size).color(color))
                .wrap_mode(egui::TextWrapMode::Truncate)
                .halign(egui::Align::Center)
                .show_tooltip_when_elided(false),
        );
    }
}

/// Display title at the selected language, falling back to English and the internal name.
fn item_title(def: &LootDef, language: usize) -> String {
    def.title
        .get(language)
        .filter(|title| !title.is_empty())
        .or_else(|| def.title.first().filter(|title| !title.is_empty()))
        .cloned()
        .unwrap_or_else(|| def.name.clone())
}

/// True when the item differs from its vanilla definition or has magic-slot overrides.
fn sas2_item_modified(app: &ResalinatedApp, def: &LootDef) -> bool {
    let Some(vanilla) = app.vanilla_catalog.as_ref() else {
        return true;
    };
    let Some(&index) = vanilla.by_name.get(&def.name) else {
        return true;
    };
    let vanilla_def = &vanilla.loot_defs[index];
    let bytes_changed = def.to_bytes().ok() != vanilla_def.to_bytes().ok();
    let magic_changed = app
        .magic_slot_overrides
        .get(&def.name)
        .is_some_and(|slots| {
            slots.values().any(|overrides| {
                (overrides.damage - 0.0).abs() > 0.001
                    || (overrides.cost - 1.0).abs() > 0.001
                    || (overrides.cooldown - 1.0).abs() > 0.001
            })
        });
    bytes_changed || magic_changed || app.item_ext.items.contains_key(&def.name)
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    if app.working_catalog.is_none() {
        crate::tabs::utils::not_loaded(ui, "No catalog loaded.");
        return;
    }

    // Load the custom-icon atlas info so the editor can offer vanilla vs custom icons.
    if let Some(gp) = app.game_path.clone() {
        let game = app.active_game.unwrap_or(sas_parser::Game::Sas2);
        let base_dir = crate::assets::working_root_for(game);
        app.image_editor
            .ensure_loaded(ui.ctx(), &gp, game, &base_dir);
    }
    let icon_capacity = app.image_editor.capacity as i32;

    let full_width = ui.available_width();
    let min_size = 250.0;
    let panel_width = if app.config.items_details_panel_width > 0.0 {
        app.config.items_details_panel_width.max(min_size)
    } else {
        full_width * 0.5
    };

    // Build magic items list once for the dropdown picker
    let mut magic_items: Vec<MagicItemChoice> = app
        .working_catalog
        .as_ref()
        .map(|c| {
            c.loot_defs
                .iter()
                .filter(|d| d.type_ == 7)
                .map(|d| {
                    let display = d
                        .title
                        .first()
                        .filter(|t| !t.is_empty())
                        .cloned()
                        .unwrap_or_else(|| d.name.clone());
                    let custom = app
                        .vanilla_catalog
                        .as_ref()
                        .is_none_or(|vanilla| !vanilla.by_name.contains_key(&d.name));
                    MagicItemChoice {
                        name: d.name.clone(),
                        title: display,
                        img: d.img,
                        custom,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    // Sort by display text
    magic_items.sort_by(|a, b| a.title.cmp(&b.title));

    // Candidates for "Copy logic from": (name, display, type, subtype) for every item, so the editor can offer same-type items to copy fields/flags from
    // (e.g. give a new weapon the logic of an existing zweihander).
    let copy_candidates: Vec<(String, String, i32, i32)> = app
        .working_catalog
        .as_ref()
        .map(|c| {
            c.loot_defs
                .iter()
                .map(|d| {
                    let display = d
                        .title
                        .first()
                        .filter(|t| !t.is_empty())
                        .cloned()
                        .unwrap_or_else(|| d.name.clone());
                    (d.name.clone(), display, d.type_, d.sub_type)
                })
                .collect()
        })
        .unwrap_or_default();

    // Right panel: item editor
    let right_panel = egui::Panel::right("item_details")
        .resizable(true)
        .default_size(panel_width)
        .min_size(min_size)
        .max_size(full_width * 0.8)
        .size_range(min_size..=full_width * 0.8)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Multi-selection: edit the common fields of every selected item.
            let multi: Vec<usize> = app.selected_item_idxs.iter().copied().collect();
            if multi.len() > 1 {
                ui.heading("Edit Selected Items");
                ui.label(format!("{} items selected", multi.len()));
                ui.add_space(4.0);

                // Name / Cost / Token cost apply to every selected item.
                let first_name = app
                    .working_catalog
                    .as_ref()
                    .and_then(|c| c.loot_defs.get(multi[0]))
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                let first_cost = app
                    .working_catalog
                    .as_ref()
                    .and_then(|c| c.loot_defs.get(multi[0]))
                    .map(|d| d.cost)
                    .unwrap_or(0.0);
                let first_token = app
                    .working_catalog
                    .as_ref()
                    .and_then(|c| c.loot_defs.get(multi[0]))
                    .map(|d| d.token_cost)
                    .unwrap_or(0);

                let mut name = first_name;
                let mut cost = first_cost;
                let mut token_cost = first_token;
                let name_changed = ui
                    .horizontal(|ui| {
                        ui.label("Name:");
                        ui.text_edit_singleline(&mut name).changed()
                    })
                    .inner;
                let cost_changed = ui
                    .horizontal(|ui| {
                        ui.label("Cost:");
                        ui.add(egui::DragValue::new(&mut cost).speed(1.0)).changed()
                    })
                    .inner;
                let token_changed = ui
                    .horizontal(|ui| {
                        ui.label("Token cost:");
                        ui.add(egui::DragValue::new(&mut token_cost)).changed()
                    })
                    .inner;

                if name_changed || cost_changed || token_changed {
                    if let Some(cat) = app.working_catalog.as_mut() {
                        for &idx in &multi {
                            if let Some(d) = cat.loot_defs.get_mut(idx) {
                                if name_changed {
                                    d.name = name.clone();
                                }
                                if cost_changed {
                                    d.cost = cost;
                                }
                                if token_changed {
                                    d.token_cost = token_cost;
                                }
                            }
                        }
                        if name_changed {
                            cat.by_name.clear();
                            for (i, d) in cat.loot_defs.iter().enumerate() {
                                cat.by_name.insert(d.name.clone(), i);
                            }
                        }
                    }
                }

                // Mass-edit fields shared by all selected items.
                let shared_fields: Vec<(i32, String)> = {
                    let defs: Vec<&LootDef> = multi
                        .iter()
                        .filter_map(|&idx| {
                            app.working_catalog
                                .as_ref()
                                .and_then(|c| c.loot_defs.get(idx))
                        })
                        .collect();
                    shared_field_ids(&defs)
                        .into_iter()
                        .map(|id| {
                            (
                                id,
                                loot_names::get_field_name(defs[0].type_, id).to_string(),
                            )
                        })
                        .collect()
                };
                if !shared_fields.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new("Shared Fields").strong());
                    for (fid, fname) in &shared_fields {
                        // Show the value from the first item as the editable seed.
                        let first_val = app
                            .working_catalog
                            .as_ref()
                            .and_then(|c| c.loot_defs.get(multi[0]))
                            .and_then(|d| d.fields.iter().find(|f| f.id == *fid))
                            .map(|f| f.value.clone());
                        let Some(first_val) = first_val else { continue };
                        let mut changed = false;
                        let mut new_val = first_val.clone();
                        ui.horizontal(|ui| {
                            ui.label(format!("{}:", fname));
                            match &mut new_val {
                                LootFieldValue::Float(v) => {
                                    changed = ui.add(egui::DragValue::new(v)).changed();
                                }
                                LootFieldValue::Int(v) => {
                                    changed = ui.add(egui::DragValue::new(v)).changed();
                                }
                                LootFieldValue::Bool(v) => {
                                    changed = ui.checkbox(v, "").changed();
                                }
                                LootFieldValue::String(v) => {
                                    changed = ui.text_edit_singleline(v).changed();
                                }
                            }
                        });
                        if changed {
                            if let Some(cat) = app.working_catalog.as_mut() {
                                for &idx in &multi {
                                    if let Some(d) = cat.loot_defs.get_mut(idx) {
                                        if let Some(f) = d.fields.iter_mut().find(|f| f.id == *fid)
                                        {
                                            f.value = new_val.clone();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ui.add_space(4.0);
                if ui.button("Remove all selected").clicked() {
                    let mut to_remove = multi.clone();
                    to_remove.sort_unstable();
                    to_remove.reverse();
                    if let Some(cat) = app.working_catalog.as_mut() {
                        for idx in &to_remove {
                            if *idx < cat.loot_defs.len() {
                                let name = cat.loot_defs[*idx].name.clone();
                                cat.loot_defs.remove(*idx);
                                app.loot_disabled.remove(&name);
                                app.shop_additions.remove(&name);
                                app.craft_additions.remove(&name);
                            }
                        }
                        cat.by_name.clear();
                        for (i, d) in cat.loot_defs.iter().enumerate() {
                            cat.by_name.insert(d.name.clone(), i);
                        }
                        cat.black_starstone_index =
                            cat.loot_defs.iter().position(|d| d.name == "black_pearl");
                        cat.gray_starstone_index =
                            cat.loot_defs.iter().position(|d| d.name == "gray_pearl");
                    }
                    app.selected_item_idxs.clear();
                    app.selected_item_idx = None;
                }
                ui.separator();
                // With a multi-selection active, hide the single-item editor so it doesn't give the false impression that changes apply to one item.
                return;
            }

            show_lootdef_editor(app, ui, &magic_items, &copy_candidates, icon_capacity);
        });

    let actual_width = right_panel.response.rect.width();
    if (actual_width - app.config.items_details_panel_width).abs() > 0.1 {
        app.config.items_details_panel_width = actual_width;
        app.config_save_timer = 0.25;
    }

    // Central panel: search + list
    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ui.style())
                .inner_margin(egui::Margin::same(2)),
        )
        .show(ui, |ui| {
        ui.set_min_width(200.0);

        // Search & checkbox
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut app.search_filter);
            crate::tabs::multisel::mouse_help_button(ui, &[]);
        });
        ui.checkbox(&mut app.show_only_changed_items, "Show Only Changed Items");

        // Create / clone items.
        ui.horizontal(|ui| {
            if ui.button("New Item").clicked() {
                create_blank_item(app);
            }
            let has_sel = app.selected_item_idx.is_some();
            if ui
                .add_enabled(has_sel, egui::Button::new("Clone Selected"))
                .on_hover_text("Duplicate the selected item(s) under new unique names")
                .clicked()
            {
                clone_selected_item(app);
            }

            // Multi-select: disable/enable/delete selected / remove all by type.
            let multi_count = app.selected_item_idxs.len();
            if multi_count > 1 || !app.items_remove_all_open {
                if multi_count > 1 {
                    // Disable / Enable selected: toggles the disabled set for all selected.
                    let all_disabled = app.selected_item_idxs.iter().all(|&idx| {
                        app.working_catalog
                            .as_ref()
                            .and_then(|c| c.loot_defs.get(idx))
                            .is_some_and(|d| app.loot_disabled.contains(&d.name))
                    });
                    if all_disabled {
                        if ui
                            .button(format!("Enable selected ({})", multi_count))
                            .on_hover_text("Re-include the selected items in the game")
                            .clicked()
                        {
                            for &idx in &app.selected_item_idxs {
                                if let Some(d) = app
                                    .working_catalog
                                    .as_ref()
                                    .and_then(|c| c.loot_defs.get(idx))
                                {
                                    app.loot_disabled.remove(&d.name);
                                }
                            }
                        }
                    } else if ui
                        .button(format!("Disable selected ({})", multi_count))
                        .on_hover_text("Exclude the selected items from the game but keep them (re-enableable)")
                        .clicked()
                    {
                        for &idx in &app.selected_item_idxs {
                            if let Some(d) = app
                                .working_catalog
                                .as_ref()
                                .and_then(|c| c.loot_defs.get(idx))
                            {
                                app.loot_disabled.insert(d.name.clone());
                            }
                        }
                    }
                    // Delete selected: only non-vanilla items that are already disabled, mirroring the single-item delete rule.
                    let deletable: Vec<usize> = app
                        .selected_item_idxs
                        .iter()
                        .copied()
                        .filter(|&idx| {
                            app.working_catalog
                                .as_ref()
                                .and_then(|c| c.loot_defs.get(idx))
                                .is_some_and(|d| {
                                    !app.vanilla_catalog.as_ref().map_or(false, |v| {
                                        v.by_name.contains_key(&d.name)
                                    }) && app.loot_disabled.contains(&d.name)
                                })
                        })
                        .collect();
                    if !deletable.is_empty()
                        && ui
                            .button(format!("Delete selected ({})", deletable.len()))
                            .on_hover_text("Permanently remove the selected non-vanilla items (they must be disabled first)")
                            .clicked()
                    {
                        let mut to_remove = deletable;
                        to_remove.sort_unstable();
                        to_remove.reverse();
                        if let Some(cat) = app.working_catalog.as_mut() {
                            for idx in &to_remove {
                                if *idx < cat.loot_defs.len() {
                                    let name = cat.loot_defs[*idx].name.clone();
                                    cat.loot_defs.remove(*idx);
                                    app.loot_disabled.remove(&name);
                                    app.shop_additions.remove(&name);
                                    app.craft_additions.remove(&name);
                                }
                            }
                            cat.by_name.clear();
                            for (i, d) in cat.loot_defs.iter().enumerate() {
                                cat.by_name.insert(d.name.clone(), i);
                            }
                            cat.black_starstone_index =
                                cat.loot_defs.iter().position(|d| d.name == "black_pearl");
                            cat.gray_starstone_index =
                                cat.loot_defs.iter().position(|d| d.name == "gray_pearl");
                        }
                        app.selected_item_idxs.clear();
                        app.selected_item_idx = None;
                    }
                }
                if ui
                    .button("Remove all by type...")
                    .on_hover_text(
                        "Open a picker to remove every item of the chosen type-subtype categories",
                    )
                    .clicked()
                {
                    app.items_remove_all_open = true;
                    app.items_remove_all_types.clear();
                }
            }

            // Disable (reversible) / Enable / Delete.
            // Vanilla items can only be disabled, a non-vanilla item must be disabled first, after which Delete (permanent) appears.
            let sel = app.selected_item_idx.and_then(|idx| {
                app.working_catalog
                    .as_ref()
                    .and_then(|c| c.loot_defs.get(idx))
                    .map(|d| d.name.clone())
            });
            if let Some(name) = sel {
                let is_vanilla = app
                    .vanilla_catalog
                    .as_ref()
                    .map_or(false, |v| v.by_name.contains_key(&name));
                let is_disabled = app.loot_disabled.contains(&name);
                if is_disabled {
                    if ui
                        .button("Enable")
                        .on_hover_text("Re-include this item in the game")
                        .clicked()
                    {
                        app.loot_disabled.remove(&name);
                    }
                    if !is_vanilla
                        && ui
                            .button("Delete")
                            .on_hover_text("Permanently remove this non-vanilla item")
                            .clicked()
                    {
                        delete_selected_item(app);
                    }
                } else if ui
                    .button("Disable")
                    .on_hover_text("Exclude from the game but keep it (re-enableable)")
                    .clicked()
                {
                    app.loot_disabled.insert(name);
                }
            }
        });
        ui.add_space(4.0);

        let filter = app.search_filter.to_lowercase();

        // Build filtered list
        let filtered_indices: Vec<(usize, &LootDef)> = app
            .working_catalog
            .as_ref()
            .unwrap()
            .loot_defs
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                let matches_search = d.name.to_lowercase().contains(&filter)
                    || d.title
                        .iter()
                        .any(|t| t.to_lowercase().contains(&filter));
                if !matches_search {
                    return false;
                }
                if app.show_only_changed_items {
                    return sas2_item_modified(app, d);
                }
                true
            })
            .collect();

        // Group by type-subtype category
        let mut grouped: HashMap<String, Vec<(usize, &LootDef)>> = HashMap::new();
        for (idx, def) in filtered_indices {
            let cat = format!(
                "{} - {}",
                loot_names::get_type_name(def.type_),
                loot_names::get_subtype_name(def.type_, def.sub_type)
            );
            grouped.entry(cat).or_default().push((idx, def));
        }

        let mut categories: Vec<_> = grouped.keys().cloned().collect();
        categories.sort();

        let mut gsel = std::mem::take(&mut app.items_grid_sel);
        let mut selected = app.selected_item_idx;
        let mut many = std::mem::take(&mut app.selected_item_idxs);
        let groups: Vec<crate::tabs::monster_grid::TileGroup> = categories
            .into_iter()
            .map(|cat| {
                let entries = grouped
                    .remove(&cat)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(idx, def)| crate::tabs::monster_grid::TileEntry {
                        id: idx,
                        display_name: item_title(def, app.item_language),
                        extra_lines: if app.loot_disabled.contains(&def.name) {
                            1
                        } else {
                            0
                        },
                    })
                    .collect();
                crate::tabs::monster_grid::TileGroup {
                    title: cat,
                    entries,
                    ..Default::default()
                }
            })
            .collect();
        crate::tabs::monster_grid::tile_grid(
            ui,
            app.config.item_icon_size,
            app.config.grid_font_size,
            app.config.category_font_size,
            &groups,
            true,
            crate::tabs::monster_grid::TileSelection {
                gsel: &mut gsel,
                selected: &mut selected,
                selected_many: &mut many,
            },
            &mut |ui, entry, metrics, is_sel| {
                let def = app
                    .working_catalog
                    .as_ref()
                    .and_then(|catalog| catalog.loot_defs.get(entry.id));
                let response = draw_image_button(
                    ui,
                    app.item_atlas.as_ref(),
                    def,
                    metrics.icon_size,
                    &app.image_editor,
                );
                ui.set_max_width(response.rect.width());
                let modified = def.is_some_and(|def| sas2_item_modified(app, def));
                crate::tabs::monster_grid::wrapped_label_styled(
                    ui,
                    &entry.display_name,
                    metrics.font_size,
                    is_sel,
                    modified,
                );
                if def.is_some_and(|def| app.loot_disabled.contains(&def.name)) {
                    ui.label(
                        egui::RichText::new("(disabled)")
                            .color(egui::Color32::from_rgb(220, 120, 120)),
                    );
                }
                response
            },
        );
        app.items_grid_sel = gsel;
        app.selected_item_idx = selected;
        app.selected_item_idxs = many;
    });

    // "Remove all by type" picker window.
    if app.items_remove_all_open {
        let mut open = app.items_remove_all_open;
        let mut do_remove = false;
        egui::Window::new("Remove all by type")
            .collapsible(false)
            .resizable(true)
            .default_width(360.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                let mut cats: Vec<String> = Vec::new();
                if let Some(cat) = app.working_catalog.as_ref() {
                    for d in &cat.loot_defs {
                        let c = format!(
                            "{} - {}",
                            loot_names::get_type_name(d.type_),
                            loot_names::get_subtype_name(d.type_, d.sub_type)
                        );
                        if !cats.contains(&c) {
                            cats.push(c);
                        }
                    }
                }
                cats.sort();
                crate::tabs::multisel::category_checkboxes(
                    ui,
                    &cats,
                    &mut app.items_remove_all_types,
                );
                ui.separator();
                if ui
                    .add_enabled(
                        !app.items_remove_all_types.is_empty(),
                        egui::Button::new("Remove"),
                    )
                    .clicked()
                {
                    do_remove = true;
                }
            });
        app.items_remove_all_open = open;
        if do_remove {
            let mut to_remove: Vec<usize> = Vec::new();
            let mut vanilla_blocked = 0usize;
            if let Some(cat) = app.working_catalog.as_ref() {
                for (idx, d) in cat.loot_defs.iter().enumerate() {
                    let c = format!(
                        "{} - {}",
                        loot_names::get_type_name(d.type_),
                        loot_names::get_subtype_name(d.type_, d.sub_type)
                    );
                    if app.items_remove_all_types.contains(&c) {
                        // Vanilla items can only be disabled, never removed.
                        if app
                            .vanilla_catalog
                            .as_ref()
                            .map_or(false, |v| v.by_name.contains_key(&d.name))
                        {
                            vanilla_blocked += 1;
                            app.loot_disabled.insert(d.name.clone());
                        } else {
                            to_remove.push(idx);
                        }
                    }
                }
            }
            if vanilla_blocked > 0 {
                app.error_message = Some(format!(
                    "{} vanilla item(s) were disabled instead of removed (vanilla items cannot be deleted).",
                    vanilla_blocked
                ));
            }
            to_remove.sort_unstable();
            to_remove.reverse();
            if let Some(cat) = app.working_catalog.as_mut() {
                for idx in &to_remove {
                    if *idx < cat.loot_defs.len() {
                        let name = cat.loot_defs[*idx].name.clone();
                        cat.loot_defs.remove(*idx);
                        app.loot_disabled.remove(&name);
                        app.shop_additions.remove(&name);
                        app.craft_additions.remove(&name);
                    }
                }
                cat.by_name.clear();
                for (i, d) in cat.loot_defs.iter().enumerate() {
                    cat.by_name.insert(d.name.clone(), i);
                }
                cat.black_starstone_index =
                    cat.loot_defs.iter().position(|d| d.name == "black_pearl");
                cat.gray_starstone_index =
                    cat.loot_defs.iter().position(|d| d.name == "gray_pearl");
            }
            app.selected_item_idxs.clear();
            app.selected_item_idx = None;
            app.items_remove_all_open = false;
        }
    }
}

/// Return a name not already used by any loot def (appends _1, _2, ... on collision).
fn next_unique_name(catalog: &LootCatalog, base: &str) -> String {
    let exists = |n: &str| catalog.loot_defs.iter().any(|d| d.name == n);
    if !exists(base) {
        return base.to_string();
    }
    let mut i = 1;
    loop {
        let candidate = format!("{}_{}", base, i);
        if !exists(&candidate) {
            return candidate;
        }
        i += 1;
    }
}

/// Append a new loot def to the working catalog, keep the name index in sync, and select it.
fn add_item(app: &mut ResalinatedApp, def: LootDef) {
    if let Some(cat) = app.working_catalog.as_mut() {
        let idx = cat.loot_defs.len();
        cat.by_name.insert(def.name.clone(), idx);
        cat.loot_defs.push(def);
        app.selected_item_idx = Some(idx);
        // Clear the filter so the newly added item is visible in the list.
        app.search_filter.clear();
        app.show_only_changed_items = false;
    }
}

/// Create a blank item from scratch.
/// Title/description must keep exactly 20 slots so the binary layout stays valid, fields/flags start empty and are filled in by the editor afterwards.
fn create_blank_item(app: &mut ResalinatedApp) {
    let name = app
        .working_catalog
        .as_ref()
        .map(|c| next_unique_name(c, "new_item"))
        .unwrap_or_else(|| "new_item".to_string());

    let mut def = LootDef {
        id: 0,
        name,
        title: vec![String::new(); 20],
        description: vec![String::new(); 20],
        type_: 0,
        sub_type: 0,
        cost: 0.0,
        img: -1,
        alt_img: -1,
        texture: String::new(),
        fields: Vec::new(),
        flags: Vec::new(),
        token_loot: String::new(),
        token_cost: 0,
    };
    if app.config.auto_type_fields {
        def.fields = type_field_template(app.vanilla_catalog.as_ref(), def.type_);
    }
    add_item(app, def);
}

/// Remove the selected item from the working catalog and reindex.
/// Vanilla items removed here are recorded as deletions when the preset is saved, so they also drop out of the applied catalog.
fn delete_selected_item(app: &mut ResalinatedApp) {
    let Some(idx) = app.selected_item_idx else {
        return;
    };
    let removed_name = app
        .working_catalog
        .as_ref()
        .and_then(|c| c.loot_defs.get(idx))
        .map(|d| d.name.clone());
    if let Some(cat) = app.working_catalog.as_mut() {
        if idx >= cat.loot_defs.len() {
            return;
        }
        cat.loot_defs.remove(idx);
        cat.by_name.clear();
        for (i, d) in cat.loot_defs.iter().enumerate() {
            cat.by_name.insert(d.name.clone(), i);
        }
        cat.black_starstone_index = cat.loot_defs.iter().position(|d| d.name == "black_pearl");
        cat.gray_starstone_index = cat.loot_defs.iter().position(|d| d.name == "gray_pearl");
    }
    if let Some(name) = removed_name {
        app.loot_disabled.remove(&name);
        app.shop_additions.remove(&name);
        app.craft_additions.remove(&name);
        app.item_ext.items.remove(&name);
    }
    app.selected_item_idx = None;
}

/// Clone the selected item under a new unique "<name>_copy" name (full structure preserved).
fn clone_selected_item(app: &mut ResalinatedApp) {
    // Clone every multi-selected item (or just the single selection when none).
    let sources: Vec<usize> = if app.selected_item_idxs.len() > 1 {
        let mut v: Vec<usize> = app.selected_item_idxs.iter().copied().collect();
        v.sort_unstable();
        v
    } else {
        app.selected_item_idx.into_iter().collect()
    };
    if sources.is_empty() {
        return;
    }

    // Clone the sources and compute fresh names while only borrowing the catalog immutably.
    let new_defs: Vec<(String, LootDef)> = {
        let Some(cat) = app.working_catalog.as_ref() else {
            return;
        };
        sources
            .iter()
            .filter_map(|&idx| {
                let src = cat.loot_defs.get(idx)?;
                let mut def = src.clone();
                def.name = next_unique_name(cat, &format!("{}_copy", src.name));
                Some((src.name.clone(), def))
            })
            .collect()
    };
    for (source, def) in new_defs {
        if let Some(ext) = app.item_ext.items.get(&source).cloned() {
            app.item_ext.items.insert(def.name.clone(), ext);
        }
        add_item(app, def);
    }
}

/// One multiplier row (1.0 = vanilla) for magic cost/cooldown, colored when non-default, with a reset-to-1.0 button.
fn magic_mul_row(ui: &mut Ui, label: &str, value: &mut f32, speed: f32) {
    let changed = (*value - 1.0).abs() > 0.001;
    let label_rich = if changed {
        egui::RichText::new(label).color(CHANGED_COLOR)
    } else {
        egui::RichText::new(label)
    };
    ui.horizontal(|ui| {
        ui.label(label_rich);
        ui.add(egui::DragValue::new(value).speed(speed).range(0.0..=100.0))
            .on_hover_text("Multiplier vs vanilla: 1.0 = unchanged, 0.5 = half, 2.0 = double. (0 is treated as unchanged, use a small value like 0.01 for near-free.)");
        if changed && ui.button("Reset").clicked() {
            *value = 1.0;
        }
    });
}

/// A default (zeroed) value of the same variant.
fn default_field_value(v: &LootFieldValue) -> LootFieldValue {
    match v {
        LootFieldValue::Float(_) => LootFieldValue::Float(0.0),
        LootFieldValue::Int(_) => LootFieldValue::Int(0),
        LootFieldValue::Bool(_) => LootFieldValue::Bool(false),
        LootFieldValue::String(_) => LootFieldValue::String(String::new()),
    }
}

/// The canonical field set for a loot type, taken from the vanilla item of that type with the most fields.
/// Values are reset to defaults, ids and data types are preserved.
fn type_field_template(vanilla: Option<&LootCatalog>, type_: i32) -> Vec<LootField> {
    let Some(v) = vanilla else {
        return Vec::new();
    };
    v.loot_defs
        .iter()
        .filter(|d| d.type_ == type_)
        .max_by_key(|d| d.fields.len())
        .map(|t| {
            t.fields
                .iter()
                .map(|f| LootField {
                    id: f.id,
                    data_type: f.data_type,
                    value: default_field_value(&f.value),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Replace `def.fields` with the type template, preserving values of fields that already exist
/// (matched by id and value variant).
fn apply_type_template(def: &mut LootDef, template: Vec<LootField>) {
    if template.is_empty() {
        return;
    }
    let old = std::mem::take(&mut def.fields);
    def.fields = template
        .into_iter()
        .map(|mut tf| {
            if let Some(of) = old.iter().find(|o| {
                o.id == tf.id
                    && std::mem::discriminant(&o.value) == std::mem::discriminant(&tf.value)
            }) {
                tf.value = of.value.clone();
            }
            tf
        })
        .collect();
}

/// Replace the item at `idx`'s fields and flags with those of `src_name` (its "logic").
fn apply_copy_logic(app: &mut ResalinatedApp, idx: usize, src_name: &str) {
    let src = app
        .working_catalog
        .as_ref()
        .and_then(|c| c.loot_defs.iter().find(|d| d.name == src_name))
        .map(|d| (d.fields.clone(), d.flags.clone()));
    if let Some((fields, flags)) = src {
        if let Some(cat) = app.working_catalog.as_mut() {
            if let Some(def) = cat.loot_defs.get_mut(idx) {
                def.fields = fields;
                def.flags = flags;
            }
        }
    }
}

/// The magic slot field ids on weapons (X / Y / B).
const MAGIC_SLOT_IDS: [i32; 3] = WEAPON_MAGIC_SLOT_IDS;

/// The weapon field that makes its magic need the Dark Glyphs skill instead of Divine Glyphs.
const DARK_GLYPHS_ID: i32 = 27;

/// One entry of the weapon magic-slot spell picker.
#[derive(Clone)]
struct MagicItemChoice {
    name: String,
    title: String,
    img: i32,
    custom: bool,
}

/// Copy the magic state (slot fields + per-slot multipliers) of `def` into the magic clipboard.
fn copy_magic_from_def(
    def: &LootDef,
    overrides: &HashMap<String, HashMap<i32, MagicSlotOverrides>>,
    clipboard: &mut crate::magic_slot::MagicClipboard,
) {
    let mut fields: Vec<LootField> = Vec::new();
    for f in &def.fields {
        if MAGIC_SLOT_IDS.contains(&f.id) {
            fields.push(f.clone());
        }
    }
    let slot_overrides = overrides.get(&def.name).cloned().unwrap_or_default();
    let source = def
        .title
        .first()
        .filter(|t| !t.is_empty())
        .cloned()
        .unwrap_or_else(|| def.name.clone());
    *clipboard = crate::magic_slot::MagicClipboard {
        fields,
        overrides: slot_overrides,
        source: Some(source),
    };
}

/// Apply the magic clipboard to `def`: replaces the magic slot fields and the per-slot multipliers.
fn paste_magic_to_def(
    def: &mut LootDef,
    clip: &crate::magic_slot::MagicClipboard,
    overrides: &mut HashMap<String, HashMap<i32, MagicSlotOverrides>>,
) {
    let weapon_name = def.name.clone();
    for f in &mut def.fields {
        if MAGIC_SLOT_IDS.contains(&f.id) {
            if let Some(src) = clip.fields.iter().find(|sf| sf.id == f.id) {
                f.value = src.value.clone();
            }
        }
    }
    let slot_overrides = overrides.entry(weapon_name).or_default();
    for slot_id in MAGIC_SLOT_IDS {
        if let Some(src) = clip.overrides.get(&slot_id) {
            slot_overrides.insert(slot_id, src.clone());
        }
    }
}

/// Reset all magic on `def` to vanilla: slot fields get the vanilla values and the per-slot multipliers are cleared.
fn default_magic_on_def(
    def: &mut LootDef,
    vanilla: Option<&LootDef>,
    overrides: &mut HashMap<String, HashMap<i32, MagicSlotOverrides>>,
) {
    let weapon_name = def.name.clone();
    let vanilla_fields: Vec<LootField> = vanilla
        .map(|vd| {
            vd.fields
                .iter()
                .filter(|f| MAGIC_SLOT_IDS.contains(&f.id))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for f in &mut def.fields {
        if MAGIC_SLOT_IDS.contains(&f.id) {
            if let Some(vf) = vanilla_fields.iter().find(|vf| vf.id == f.id) {
                f.value = vf.value.clone();
            }
        }
    }
    overrides.remove(&weapon_name);
}

/// Copy the magic state of the item at `src_idx` into the app's magic clipboard.
fn copy_magic_from(app: &mut ResalinatedApp, src_idx: usize) {
    let Some(cat) = app.working_catalog.as_ref() else {
        return;
    };
    let Some(src) = cat.loot_defs.get(src_idx) else {
        return;
    };
    copy_magic_from_def(src, &app.magic_slot_overrides, &mut app.magic_clipboard);
}

/// Apply the magic clipboard to the item at `idx`.
fn paste_magic_to(app: &mut ResalinatedApp, idx: usize) {
    let clip = app.magic_clipboard.clone();
    let Some(cat) = app.working_catalog.as_mut() else {
        return;
    };
    let Some(def) = cat.loot_defs.get_mut(idx) else {
        return;
    };
    paste_magic_to_def(def, &clip, &mut app.magic_slot_overrides);
}

/// Copy the flags of `def` into the flags clipboard.
fn copy_flags_from_def(def: &LootDef, clipboard: &mut Option<crate::magic_slot::FlagsClipboard>) {
    let source = def
        .title
        .first()
        .filter(|t| !t.is_empty())
        .cloned()
        .unwrap_or_else(|| def.name.clone());
    *clipboard = Some(crate::magic_slot::FlagsClipboard {
        flags: def.flags.clone(),
        source: Some(source),
    });
}

/// Apply the flags clipboard to `def`.
fn paste_flags_to_def(def: &mut LootDef, clip: &crate::magic_slot::FlagsClipboard) {
    def.flags = clip.flags.clone();
}

/// Reset all flags on `def` to vanilla.
fn default_flags_on_def(def: &mut LootDef, vanilla: Option<&LootDef>) {
    def.flags = vanilla.map(|v| v.flags.clone()).unwrap_or_default();
}

/// Copy the flags of the item at `src_idx` into the flags clipboard.
fn copy_flags_from(app: &mut ResalinatedApp, src_idx: usize) {
    let Some(cat) = app.working_catalog.as_ref() else {
        return;
    };
    let Some(src) = cat.loot_defs.get(src_idx) else {
        return;
    };
    copy_flags_from_def(src, &mut app.flags_clipboard);
}

/// Apply the flags clipboard to the item at `idx`.
fn paste_flags_to(app: &mut ResalinatedApp, idx: usize) {
    let Some(clip) = app.flags_clipboard.clone() else {
        return;
    };
    let Some(cat) = app.working_catalog.as_mut() else {
        return;
    };
    let Some(def) = cat.loot_defs.get_mut(idx) else {
        return;
    };
    paste_flags_to_def(def, &clip);
}

/// Baseline override matching the UI's "unchanged" values (damage 0.0, cost/cooldown 1.0).
fn default_slot_override() -> MagicSlotOverrides {
    MagicSlotOverrides {
        damage: 0.0,
        cost: 1.0,
        cooldown: 1.0,
    }
}

/// Where the item sidebar shows a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldGroup {
    Stats,
    CraftingLoot,
    Magic,
    Upgrade,
    /// Has its own row above Cost.
    Weight,
    /// Everything without a dropdown of its own.
    Fields,
    /// Not shown, because nothing in the game reads it.
    Unused,
}

/// The same id is a different field in every item type.
/// The unused ones were checked against the code of the game, so a value there does nothing.
fn field_group(type_: i32, id: i32) -> FieldGroup {
    use FieldGroup::*;
    match (type_, id) {
        // Armor
        (0, 0..=5 | 13 | 16 | 17) => Stats,
        (0, 6) => Weight,
        (0, 7..=12) => CraftingLoot,
        (0, 15) => Upgrade,
        (0, 14) => Unused,
        // Weapon
        (1, 0 | 1 | 8..=11 | 22 | 23 | 31 | 32) => Stats,
        (1, 2..=7) => CraftingLoot,
        (1, 14..=16 | 27) => Magic,
        (1, 12 | 13) => Upgrade,
        (1, 17..=21 | 24..=26 | 28..=30 | 33..=35) => Unused,
        // Ranged
        (2, 0 | 1 | 8..=11 | 19 | 20) => Stats,
        (2, 2..=7) => CraftingLoot,
        (2, 12 | 13) => Upgrade,
        (2, 14..=18) => Unused,
        // Consumable
        (3, 6..=37) => Upgrade,
        // Charm
        (6, 0..=5) => CraftingLoot,
        _ => Fields,
    }
}

/// Ids of the fields `def` has in `group`, in the order of the game file.
fn field_ids(def: &LootDef, group: FieldGroup) -> Vec<i32> {
    def.fields
        .iter()
        .map(|field| field.id)
        .filter(|id| field_group(def.type_, *id) == group)
        .collect()
}

/// Ids of the fields that can be edited for all of `defs` at once.
/// Only items of one type share fields, because the same id is something else in another type.
/// The kind of value has to match too. An item can keep the fields of its old type, and a wrong kind of value makes the saved file unreadable.
fn shared_field_ids(defs: &[&LootDef]) -> Vec<i32> {
    let Some((first, others)) = defs.split_first() else {
        return Vec::new();
    };
    if others.iter().any(|def| def.type_ != first.type_) {
        return Vec::new();
    }
    first
        .fields
        .iter()
        .filter(|field| field_group(first.type_, field.id) != FieldGroup::Unused)
        .filter(|field| {
            others.iter().all(|def| {
                def.fields
                    .iter()
                    .find(|other| other.id == field.id)
                    .is_some_and(|other| {
                        std::mem::discriminant(&other.value) == std::mem::discriminant(&field.value)
                    })
            })
        })
        .map(|field| field.id)
        .collect()
}

/// A dropdown with the fields of one group. An item without such fields does not get one.
fn show_field_group(
    ui: &mut Ui,
    title: &str,
    group: FieldGroup,
    def: &mut LootDef,
    vanilla: Option<&LootDef>,
    drag_speed: f32,
) {
    let ids = field_ids(def, group);
    if ids.is_empty() {
        return;
    }
    ui.separator();
    ui.collapsing(title, |ui| {
        for id in ids {
            sas2_field_row(ui, def, vanilla, id, drag_speed);
        }
    });
}

/// One field row: label, value and a reset against vanilla.
fn sas2_field_row_labeled(
    ui: &mut Ui,
    def: &mut LootDef,
    vanilla: Option<&LootDef>,
    id: i32,
    label: &str,
    drag_speed: f32,
) {
    let Some(field) = def.fields.iter_mut().find(|field| field.id == id) else {
        return;
    };
    let changed = vanilla
        .and_then(|vanilla| vanilla.fields.iter().find(|field| field.id == id))
        .map(|vanilla| values_differ(&field.value, &vanilla.value))
        .unwrap_or(true);
    ui.horizontal(|ui| {
        if changed {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        match &mut field.value {
            LootFieldValue::Float(value) => {
                ui.add(egui::DragValue::new(value).speed(drag_speed));
            }
            LootFieldValue::Int(value) => {
                ui.add(egui::DragValue::new(value));
            }
            LootFieldValue::String(value) => {
                ui.text_edit_singleline(value);
            }
            LootFieldValue::Bool(value) => {
                ui.checkbox(value, "");
            }
        }
        if changed
            && let Some(vanilla) = vanilla
            && let Some(vanilla_field) = vanilla.fields.iter().find(|field| field.id == id)
            && ui.small_button("Reset").clicked()
        {
            field.value = vanilla_field.value.clone();
        }
    });
}

fn sas2_field_row(
    ui: &mut Ui,
    def: &mut LootDef,
    vanilla: Option<&LootDef>,
    id: i32,
    drag_speed: f32,
) {
    sas2_field_row_labeled(
        ui,
        def,
        vanilla,
        id,
        loot_names::get_field_name(def.type_, id),
        drag_speed,
    );
}

/// 'magic_items': (internal_name, display_title) pairs for all magic-type items in the catalog.
/// 'copy_candidates': (name, display, type, subtype) for "Copy logic from".
fn show_lootdef_editor(
    app: &mut ResalinatedApp,
    ui: &mut Ui,
    magic_items: &[MagicItemChoice],
    copy_candidates: &[(String, String, i32, i32)],
    icon_capacity: i32,
) {
    // Get the selected item index
    let Some(idx) = app.selected_item_idx else {
        ui.label("Select an item to edit.");
        return;
    };

    let known_names = crate::tabs::shop::item_names(app);

    // Get working catalog and mutable def
    let working_catalog = match app.working_catalog.as_mut() {
        Some(c) => c,
        None => {
            ui.label("No working catalog.");
            return;
        }
    };
    let def = match working_catalog.loot_defs.get_mut(idx) {
        Some(d) => d,
        None => {
            ui.label("Invalid selection.");
            return;
        }
    };

    // Get vanilla def for comparison
    let vanilla = app
        .vanilla_catalog
        .as_ref()
        .and_then(|vc| vc.by_name.get(&def.name).map(|&i| &vc.loot_defs[i]))
        .cloned();

    // The type of the selected item, used by the copy-logic picker (rendered after the editor).
    let selected_type = def.type_;
    let selected_sub = def.sub_type;
    let selected_name = def.name.clone();

    let mut reset_requested = false;
    let mut clone_requested = false;

    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            ui.style_mut().override_text_style = Some(egui::TextStyle::Body);
            ui.style_mut().text_styles.insert(
                egui::TextStyle::Body,
                egui::FontId::proportional(app.config.sidebar_font_size),
            );
            let mut language = app
                .item_language
                .min(def.title.len().saturating_sub(1));
            let current_title = def
                .title
                .get(language)
                .filter(|title| !title.is_empty())
                .or_else(|| def.title.first().filter(|title| !title.is_empty()))
                .cloned()
                .unwrap_or_else(|| def.name.clone());
            let changed = vanilla.as_ref().is_some_and(|vanilla| {
                def.to_bytes().ok() != vanilla.to_bytes().ok()
            });
            let has_bonus = app.item_ext.items.contains_key(&def.name);
            let modified = vanilla.is_none() || changed || has_bonus;
            ui.horizontal(|ui| {
                if modified {
                    ui.heading(
                        egui::RichText::new(current_title)
                            .color(crate::tabs::monster_grid::MODIFIED_COLOR),
                    );
                } else {
                    ui.heading(current_title);
                }
                if vanilla.is_some() {
                    if ui
                        .add_enabled(changed || has_bonus, egui::Button::new("Reset item to vanilla"))
                        .on_hover_text("Restore every field of this item from the game's vanilla data")
                        .clicked()
                    {
                        reset_requested = true;
                    }
                }
            });
            if reset_requested {
                return;
            }

            ui.separator();

            field_row(
                ui,
                "Name:",
                vanilla.as_ref().map(|v| def.name != v.name).unwrap_or(true),
                |ui| {
                    ui.text_edit_singleline(&mut def.name);
                    if let Some(v) = &vanilla {
                        if def.name != v.name && ui.button("Reset").clicked() {
                            def.name = v.name.clone();
                        }
                    }
                },
            );

            field_row(
                ui,
                "Texture:",
                vanilla
                    .as_ref()
                    .map(|v| def.texture != v.texture)
                    .unwrap_or(true),
                |ui| {
                    ui.text_edit_singleline(&mut def.texture);
                    if let Some(v) = &vanilla {
                        if def.texture != v.texture && ui.button("Reset").clicked() {
                            def.texture = v.texture.clone();
                        }
                    }
                },
            );

            ui.separator();
            ui.label("Localization");
            let slots = language_indices(
                Game::Sas2,
                app.config.show_unused_language_slots,
                def.title.len().max(def.description.len()),
            );
            ui.horizontal_wrapped(|ui| {
                for index in slots {
                    if ui
                        .selectable_label(language == index, language_short(Game::Sas2, index))
                        .on_hover_text(language_name(Game::Sas2, index))
                        .clicked()
                    {
                        language = index;
                    }
                }
            });
            app.item_language = language;

            let vanilla_title = vanilla
                .as_ref()
                .and_then(|vanilla| vanilla.title.get(language))
                .cloned();
            if let Some(title) = def.title.get_mut(language) {
                field_row(
                    ui,
                    "Title:",
                    vanilla_title
                        .as_ref()
                        .is_some_and(|vanilla| vanilla != title),
                    |ui| {
                        ui.text_edit_singleline(title);
                        if let Some(vanilla) = &vanilla_title {
                            if vanilla != title && ui.button("Reset").clicked() {
                                *title = vanilla.clone();
                            }
                        }
                    },
                );
            }
            let vanilla_desc = vanilla
                .as_ref()
                .and_then(|vanilla| vanilla.description.get(language))
                .cloned();
            if let Some(desc) = def.description.get_mut(language) {
                field_row(
                    ui,
                    "Description:",
                    vanilla_desc
                        .as_ref()
                        .is_some_and(|vanilla| vanilla != desc),
                    |ui| {
                        ui.text_edit_multiline(desc);
                        if let Some(vanilla) = &vanilla_desc {
                            if vanilla != desc && ui.button("Reset").clicked() {
                                *desc = vanilla.clone();
                            }
                        }
                    },
                );
            }

            ui.separator();

            // Type (editable dropdown) and subtype.
            let type_before = def.type_;
            field_row(
                ui,
                "Type:",
                vanilla
                    .as_ref()
                    .map(|v| def.type_ != v.type_)
                    .unwrap_or(true),
                |ui| {
                    egui::ComboBox::from_id_salt("item_type")
                        .selected_text(format!(
                            "{} ({})",
                            def.type_,
                            loot_names::get_type_name(def.type_)
                        ))
                        .show_ui(ui, |ui| {
                            for t in 0..=8 {
                                ui.selectable_value(
                                    &mut def.type_,
                                    t,
                                    format!("{} {}", t, loot_names::get_type_name(t)),
                                );
                            }
                        });
                    if let Some(v) = &vanilla {
                        if def.type_ != v.type_ && ui.button("Reset").clicked() {
                            def.type_ = v.type_;
                        }
                    }
                },
            );
            // When the type changes and auto-fill is on, adopt that type's field set.
            if def.type_ != type_before {
                let subtype_count = loot_names::get_subtype_count(def.type_);
                if def.sub_type >= subtype_count {
                    def.sub_type = 0;
                }
            }
            if def.type_ != type_before && app.config.auto_type_fields {
                let template = type_field_template(app.vanilla_catalog.as_ref(), def.type_);
                apply_type_template(def, template);
            }
            field_row(
                ui,
                "Subtype:",
                vanilla
                    .as_ref()
                    .map(|v| def.sub_type != v.sub_type)
                    .unwrap_or(true),
                |ui| {
                    let subtype_count = loot_names::get_subtype_count(def.type_);
                    egui::ComboBox::from_id_salt("item_subtype")
                        .selected_text(format!(
                            "{} {}",
                            def.sub_type,
                            loot_names::get_subtype_name(def.type_, def.sub_type)
                        ))
                        .show_ui(ui, |ui| {
                            for subtype in 0..subtype_count {
                                ui.selectable_value(
                                    &mut def.sub_type,
                                    subtype,
                                    format!(
                                        "{} {}",
                                        subtype,
                                        loot_names::get_subtype_name(def.type_, subtype)
                                    ),
                                );
                            }
                        });
                    if let Some(v) = &vanilla {
                        if def.sub_type != v.sub_type && ui.button("Reset").clicked() {
                            def.sub_type = v.sub_type;
                        }
                    }
                },
            );

            // Craft / equipment menu: independent of Shops. Adds this item to crafting menus.
            ui.collapsing("Craft / Equipment menu", |ui| {
                let name = def.name.clone();
                let mut craftable = app.craft_additions.contains_key(&name);
                if ui
                    .checkbox(&mut craftable, "Add to craft / equipment menu")
                    .changed()
                {
                    if craftable {
                        app.craft_additions.entry(name.clone()).or_default();
                    } else {
                        app.craft_additions.remove(&name);
                    }
                }
                if let Some(material) = app.craft_additions.get_mut(&name) {
                    ui.horizontal(|ui| {
                        ui.label("Craft material (optional):");
                        crate::tabs::upgrade_materials::name_field(ui, material, &known_names, "item name");
                    });
                    ui.label(
                        egui::RichText::new(
                            "If the item already has a recipe it appears as-is. \
                            Otherwise set a material (an item's internal name) to craft it from. \
                            Applies after Apply Changes.",
                        )
                        ,
                    );
                }
            });

            if def.type_ == 0
                && let Some(field) = def.fields.iter_mut().find(|field| field.id == 6)
            {
                field_row(ui, "Weight:", false, |ui| {
                    if let LootFieldValue::Float(value) = &mut field.value {
                        ui.add(egui::DragValue::new(value).speed(0.01));
                    }
                });
            }
            field_row(
                ui,
                "Cost:",
                vanilla
                    .as_ref()
                    .map(|v| (def.cost - v.cost).abs() > 0.001)
                    .unwrap_or(true),
                |ui| {
                    let mut cost = def.cost;
                    if ui.add(egui::DragValue::new(&mut cost).speed(1.0)).changed() {
                        def.cost = cost;
                    }
                    if let Some(v) = &vanilla {
                        if (cost - v.cost).abs() > 0.001 && ui.button("Reset").clicked() {
                            def.cost = v.cost;
                        }
                    }
                },
            );

            field_row(
                ui,
                "Token Cost:",
                vanilla
                    .as_ref()
                    .map(|v| def.token_cost != v.token_cost)
                    .unwrap_or(true),
                |ui| {
                    ui.add(egui::DragValue::new(&mut def.token_cost));
                    ui.label(
                        egui::RichText::new(
                            "When > 0, the item costs this many tokens instead of silver.",
                        )
                        ,
                    );
                    if let Some(v) = &vanilla {
                        if def.token_cost != v.token_cost && ui.button("Reset").clicked() {
                            def.token_cost = v.token_cost;
                        }
                    }
                },
            );

            field_row(
                ui,
                "Icon:",
                vanilla.as_ref().map(|v| def.img != v.img).unwrap_or(true),
                |ui| {
                    ui.add(egui::DragValue::new(&mut def.img));
                    // Indicate whether this is a vanilla or custom-atlas icon.
                    if icon_capacity > 0 && def.img >= icon_capacity {
                        ui.label(
                            egui::RichText::new(format!("custom #{}", def.img - icon_capacity))
                                .color(egui::Color32::LIGHT_GREEN),
                        );
                    }
                    if ui
                        .button("Pick icon")
                        .on_hover_text("Choose a vanilla game icon, grouped by item type")
                        .clicked()
                    {
                        app.item_icon_picker_alt = false;
                        app.icon_picker.open_game();
                    }
                    let has_custom = app.image_editor.capacity > 0
                        && !app.image_editor.icons.is_empty();
                    if ui
                        .add_enabled(has_custom, egui::Button::new("Pick custom icon"))
                        .on_hover_text(
                            "Choose an icon imported in the Item Icons tab, grouped by atlas row",
                        )
                        .clicked()
                    {
                        app.item_icon_picker_alt = false;
                        app.icon_picker.open_custom();
                    }
                    if let Some(v) = &vanilla {
                        if def.img != v.img && ui.button("Reset").clicked() {
                            def.img = v.img;
                        }
                    }
                },
            );

            field_row(
                ui,
                "Alt Icon:",
                vanilla
                    .as_ref()
                    .map(|v| def.alt_img != v.alt_img)
                    .unwrap_or(true),
                |ui| {
                    ui.add(egui::DragValue::new(&mut def.alt_img));
                    ui.label("(?)").on_hover_text(
                        "Held or thrown visual for consumables and ranged items. -1 uses the main Icon.",
                    );
                    if ui
                        .button("Pick icon")
                        .on_hover_text("Choose a vanilla game icon for the held/thrown visual")
                        .clicked()
                    {
                        app.item_icon_picker_alt = true;
                        app.icon_picker.open_game();
                    }
                    let has_custom = app.image_editor.capacity > 0
                        && !app.image_editor.icons.is_empty();
                    if ui
                        .add_enabled(has_custom, egui::Button::new("Pick custom icon"))
                        .on_hover_text("Choose a custom icon for the held/thrown visual")
                        .clicked()
                    {
                        app.item_icon_picker_alt = true;
                        app.icon_picker.open_custom();
                    }
                    if let Some(v) = &vanilla {
                        if def.alt_img != v.alt_img && ui.button("Reset").clicked() {
                            def.alt_img = v.alt_img;
                        }
                    }
                },
            );

            ui.separator();

            // Copy logic (fields + flags) from another item, to give a new item working logic.
            if ui
                .button("Copy logic from...")
                .on_hover_text(
                    "Replace this item's fields and flags with another item's (its logic)",
                )
                .clicked()
            {
                app.copy_picker_open = true;
                app.copy_picker_search.clear();
                app.copy_picker_focus = true;
            }

            let drag_speed = app.config.drag_value_sensitivity;
            show_field_group(ui, "Stats", FieldGroup::Stats, def, vanilla.as_ref(), drag_speed);
            show_field_group(
                ui,
                "Crafting Loot",
                FieldGroup::CraftingLoot,
                def,
                vanilla.as_ref(),
                drag_speed,
            );

            if !field_ids(def, FieldGroup::Magic).is_empty() {
                ui.separator();
                ui.collapsing("Magic", |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .button("Default magic")
                            .on_hover_text("Set all magic on this item back to vanilla")
                            .clicked()
                        {
                            default_magic_on_def(def, vanilla.as_ref(), &mut app.magic_slot_overrides);
                        }
                        if ui
                            .button("Copy magic (pick)")
                            .on_hover_text("Open the item picker, then copy the selected item's magic onto this item")
                            .clicked()
                        {
                            app.magic_copy_picker_open = true;
                            app.copy_picker_search.clear();
                            app.copy_picker_focus = true;
                        }
                        if ui
                            .button("Copy magic")
                            .on_hover_text("Copy this item's magic to the clipboard")
                            .clicked()
                        {
                            copy_magic_from_def(def, &app.magic_slot_overrides, &mut app.magic_clipboard);
                        }
                        let has_clip = !app.magic_clipboard.fields.is_empty()
                            || !app.magic_clipboard.overrides.is_empty();
                        let paste_resp = ui.add_enabled(has_clip, egui::Button::new("Paste magic"));
                        let paste_hover = if has_clip {
                            match &app.magic_clipboard.source {
                                Some(s) => format!("Apply the copied magic (from {}) to this item", s),
                                None => "Apply the copied magic to this item".to_string(),
                            }
                        } else {
                            "Copy magic first".to_string()
                        };
                        if paste_resp.on_hover_text(paste_hover).clicked() {
                            paste_magic_to_def(def, &app.magic_clipboard, &mut app.magic_slot_overrides);
                        }
                    });
                    ui.separator();
                    sas2_field_row(ui, def, vanilla.as_ref(), DARK_GLYPHS_ID, drag_speed);

                    let weapon_name = def.name.clone();
                    for field in def
                        .fields
                        .iter_mut()
                        .filter(|field| MAGIC_SLOT_IDS.contains(&field.id))
                    {
                        let field_name = loot_names::get_field_name(def.type_, field.id);
                        let changed = vanilla
                            .as_ref()
                            .and_then(|vdef| vdef.fields.iter().find(|vf| vf.id == field.id))
                            .map(|vf| values_differ(&field.value, &vf.value))
                            .unwrap_or(true);

                        let label = if changed {
                            egui::RichText::new(format!("{}: ", field_name))
                                .color(CHANGED_COLOR)
                        } else {
                            egui::RichText::new(format!("{}: ", field_name))
                        };

                        let current = match &field.value {
                            LootFieldValue::String(s) => s.clone(),
                            _ => String::new(),
                        };
                        let vanilla_val = vanilla
                            .as_ref()
                            .and_then(|v| v.fields.iter().find(|vf| vf.id == field.id))
                            .map(|vf| match &vf.value {
                                LootFieldValue::String(s) => s.clone(),
                                _ => String::new(),
                            });

                        let current_choice = magic_items
                            .iter()
                            .find(|choice| choice.name == current);
                        let current_display = if current.is_empty() {
                            "- None -".to_string()
                        } else if let Some(choice) = current_choice {
                            format!(
                                "{}{} ({})",
                                choice.title,
                                if choice.custom { " [custom]" } else { "" },
                                current
                            )
                        } else {
                            format!("? {}", current)
                        };

                        // Button that opens the popup
                        ui.horizontal(|ui| {
                            ui.label(label);
                            if let Some(choice) = current_choice {
                                let _ = crate::tabs::icon_picker::icon_for_img(
                                    ui,
                                    app.item_atlas.as_ref(),
                                    Some(&app.image_editor),
                                    choice.img,
                                    20.0,
                                    false,
                                );
                            }
                            if ui.button(&current_display).clicked() {
                                app.magic_item_picker_open = true;
                                app.magic_item_search.clear();
                                app.magic_item_picker_focus = true;
                                app.magic_item_picker_target_slot_id = Some(field.id);
                            }
                            if !current.is_empty()
                                && ui
                                    .button("Clear")
                                    .on_hover_text("Remove the spell from this slot")
                                    .clicked()
                            {
                                field.value = LootFieldValue::String(String::new());
                            }
                            if let Some(van) = &vanilla_val {
                                if van != &current && ui.button("Reset").clicked() {
                                    field.value = LootFieldValue::String(van.clone());
                                }
                            }
                        });

                        // Magic damage/cost/cooldown overrides.
                        let slot_id = field.id;
                        let mut slot_override = app
                            .magic_slot_overrides
                            .get(&weapon_name)
                            .and_then(|m| m.get(&slot_id))
                            .cloned()
                            .unwrap_or_else(default_slot_override);

                        let dmg_label = match slot_id {
                            14 => "Magic [X] Damage Multiplier:",
                            15 => "Magic [Y] Damage Multiplier:",
                            16 => "Magic [B] Damage Multiplier:",
                            _ => "Magic Damage Multiplier:",
                        };

                        let changed = slot_override.damage.abs() > 0.001;
                        let label_rich = if changed {
                            egui::RichText::new(dmg_label).color(CHANGED_COLOR)
                        } else {
                            egui::RichText::new(dmg_label)
                        };

                        ui.horizontal(|ui| {
                            ui.label(label_rich);
                            ui.add(
                                egui::DragValue::new(&mut slot_override.damage)
                                    .speed(app.config.drag_value_sensitivity),
                            );
                            if changed && ui.button("Reset").clicked() {
                                slot_override.damage = 0.0;
                            }
                        });

                        // Cost (MP/Rage) and cooldown multipliers for the same slot.
                        let slot_letter = match slot_id {
                            14 => "X",
                            15 => "Y",
                            16 => "B",
                            _ => "?",
                        };
                        magic_mul_row(
                            ui,
                            &format!("Magic [{}] Cost Multiplier:", slot_letter),
                            &mut slot_override.cost,
                            app.config.drag_value_sensitivity,
                        );
                        magic_mul_row(
                            ui,
                            &format!("Magic [{}] Cooldown Multiplier:", slot_letter),
                            &mut slot_override.cooldown,
                            app.config.drag_value_sensitivity,
                        );

                        // Write back only if non-default; otherwise remove any stale entry for this slot (and drop the whole weapon entry if it becomes empty).
                        let is_default = slot_override.damage.abs() <= 0.0001
                            && (slot_override.cost - 1.0).abs() <= 0.0001
                            && (slot_override.cooldown - 1.0).abs() <= 0.0001;
                        if is_default {
                            if let Some(map) =
                                app.magic_slot_overrides.get_mut(&weapon_name)
                            {
                                map.remove(&slot_id);
                                if map.is_empty() {
                                    app.magic_slot_overrides.remove(&weapon_name);
                                }
                            }
                        } else {
                            app.magic_slot_overrides
                                .entry(weapon_name.clone())
                                .or_default()
                                .insert(slot_id, slot_override);
                        }
                    }
                });
            }

            let other_ids = field_ids(def, FieldGroup::Fields);
            if !other_ids.is_empty() {
                ui.separator();
                egui::CollapsingHeader::new(format!("Fields ({})", other_ids.len()))
                    .id_salt("item_fields")
                    .show(ui, |ui| {
                        let mut removed = None;
                        for id in other_ids {
                            ui.horizontal(|ui| {
                                sas2_field_row(ui, def, vanilla.as_ref(), id, drag_speed);
                                if ui
                                    .small_button("x")
                                    .on_hover_text("Remove this field")
                                    .clicked()
                                {
                                    removed = Some(id);
                                }
                            });
                        }
                        if let Some(id) = removed {
                            def.fields.retain(|field| field.id != id);
                        }
                    });
            }

            ui.separator();

            // Flags
            let flag_count = loot_names::get_loot_flag_count(def.type_);
            egui::CollapsingHeader::new(format!(
                "Flags ({} active / {} total)",
                def.flags.len(),
                flag_count
            ))
            .id_salt(("item_flags", idx))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button("Default flags")
                        .on_hover_text("Set all flags on this item back to vanilla")
                        .clicked()
                    {
                        default_flags_on_def(def, vanilla.as_ref());
                    }
                    if ui
                        .button("Copy flags (pick)")
                        .on_hover_text("Open the item picker, then copy the selected item's flags onto this item")
                        .clicked()
                    {
                        app.flags_copy_picker_open = true;
                        app.copy_picker_search.clear();
                        app.copy_picker_focus = true;
                    }
                    if ui
                        .button("Copy flags")
                        .on_hover_text("Copy this item's flags to the clipboard")
                        .clicked()
                    {
                        copy_flags_from_def(def, &mut app.flags_clipboard);
                    }
                    let has_clip = app.flags_clipboard.is_some();
                    let paste_resp = ui.add_enabled(has_clip, egui::Button::new("Paste flags"));
                    let paste_hover = if has_clip {
                        match &app.flags_clipboard.as_ref().unwrap().source {
                            Some(s) => format!("Apply the copied flags (from {}) to this item", s),
                            None => "Apply the copied flags to this item".to_string(),
                        }
                    } else {
                        "Copy flags first".to_string()
                    };
                    if paste_resp.on_hover_text(paste_hover).clicked() {
                        if let Some(clip) = &app.flags_clipboard {
                            paste_flags_to_def(def, clip);
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        show_flag_checkboxes(
                            ui,
                            &mut def.flags,
                            flag_count,
                            def.type_,
                            vanilla.as_ref().map(|v| &v.flags),
                            loot_names::get_flag_name,
                        );
                    });
                // For talismans (type 6), show the configured boost range next to each flag.
                if def.type_ == 6 {
                    ui.separator();
                    ui.label(
                        egui::RichText::new("Boost configs (Talisman Boosts tab)")
                            .strong(),
                    );
                    for f in &def.flags {
                        let name = loot_names::get_flag_name(6, *f);
                        let unit = crate::charm_boost::charm_boost_unit(*f);
                        let suffix = match unit {
                            crate::charm_boost::CharmBoostUnit::Percent => "%",
                            crate::charm_boost::CharmBoostUnit::Flat => "",
                        };
                        let range = app
                            .charm_boosts
                            .get(f)
                            .cloned()
                            .unwrap_or_else(|| crate::charm_boost::CharmBoostRange::vanilla(*f));
                        let changed = range.is_modified(*f);
                        ui.horizontal(|ui| {
                            if changed {
                                ui.colored_label(CHANGED_COLOR, name);
                            } else {
                                ui.label(name);
                            }
                            if range.static_boost {
                                ui.label(format!("static {:.1}{}", range.static_value, suffix));
                            } else if (range.max - range.min).abs() > 0.0001 {
                                ui.label(format!(
                                    "{:.1}{} - {:.1}{}",
                                    range.min, suffix, range.max, suffix
                                ));
                            } else {
                                ui.label(format!("{:.1}{}", range.min, suffix));
                            }
                        });
                    }
                }
            });

            // Only consumables keep the materials of every level on the item itself.
            if def.type_ == 3 && !field_ids(def, FieldGroup::Upgrade).is_empty() {
                ui.separator();
                ui.collapsing("Upgrade", |ui| {
                    let labels = ["Material A", "Count A", "Material B", "Count B"];
                    for level in 0..8 {
                        ui.label(format!("Upgrade {level}"));
                        for (id, label) in (6 + level * 4..).zip(labels) {
                            sas2_field_row_labeled(
                                ui,
                                def,
                                vanilla.as_ref(),
                                id,
                                label,
                                drag_speed,
                            );
                        }
                        ui.separator();
                    }
                });
            } else {
                show_field_group(
                    ui,
                    "Upgrade",
                    FieldGroup::Upgrade,
                    def,
                    vanilla.as_ref(),
                    drag_speed,
                );
            }

            if def.name != selected_name {
                crate::tabs::item_bonus_sas2::rename(&mut app.item_ext, &selected_name, &def.name);
                if let Some(binding) = app.spell_defs.spells.remove(&selected_name) {
                    app.spell_defs.spells.insert(def.name.clone(), binding);
                }
            }
            // Consumables run a bound script when used, so this is the same binding the Spells tab edits.
            if def.type_ == 3 {
                crate::tabs::spells::show_use_effect(ui, &mut app.spell_defs, &mut app.spell_scripts, &def.name);
            }
            crate::tabs::item_bonus_sas2::show(ui, &mut app.item_ext, &def.name, def.type_, def.sub_type);

            ui.separator();
            if ui
                .button("Clone")
                .on_hover_text("Duplicate this item under a unique name")
                .clicked()
            {
                clone_requested = true;
            }
        });

    // Apply the deferred reset now that `def`'s borrow has been released by the ScrollArea closure.
    // `app.working_catalog` and `app.magic_slot_overrides` are disjoint fields, so both can be borrowed here without conflict.
    if reset_requested {
        if let Some(vdef) = vanilla.as_ref() {
            let name = def.name.clone();
            *def = vdef.clone();
            app.magic_slot_overrides.remove(&name);
            app.item_ext.items.remove(&name);
        }
    }

    // "Copy logic from" picker: a searchable popup of same-type items (def borrow released here).
    if app.copy_picker_open {
        let mut chosen: Option<String> = None;
        let mut open = app.copy_picker_open;
        egui::Window::new("Copy logic from")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.set_width(320.0);
                ui.label(format!(
                    "Items of type {} ({})",
                    selected_type,
                    loot_names::get_type_name(selected_type)
                ));
                ui.horizontal(|ui| {
                    ui.label("Search");
                    let resp = ui.text_edit_singleline(&mut app.copy_picker_search);
                    if app.copy_picker_focus {
                        resp.request_focus();
                        app.copy_picker_focus = false;
                    }
                });
                ui.separator();

                let needle = app.copy_picker_search.to_lowercase();
                let mut matches: Vec<&(String, String, i32, i32)> = copy_candidates
                    .iter()
                    .filter(|(n, disp, t, _)| {
                        *t == selected_type
                            && n != &selected_name
                            && (needle.is_empty()
                                || n.to_lowercase().contains(&needle)
                                || disp.to_lowercase().contains(&needle))
                    })
                    .collect();
                // Same subtype first for relevance.
                matches.sort_by_key(|(_, _, _, st)| (*st != selected_sub) as i32);

                // Virtualized rows: only the rows visible in the scroll viewport are laid out each frame.
                let row_height = ui
                    .text_style_height(&egui::TextStyle::Body)
                    .max(ui.spacing().interact_size.y);
                egui::ScrollArea::vertical().max_height(400.0).show_rows(
                    ui,
                    row_height,
                    matches.len(),
                    |ui, row_range| {
                        for i in row_range {
                            let (n, disp, _, st) = matches[i];
                            let label = if *st == selected_sub {
                                format!("{} ({})", disp, n)
                            } else {
                                format!("{} ({}) [sub {}]", disp, n, st)
                            };
                            if ui
                                .add(egui::Button::selectable(false, label).truncate())
                                .clicked()
                            {
                                chosen = Some(n.clone());
                            }
                        }
                    },
                );
            });
        app.copy_picker_open = open;
        if let Some(src_name) = chosen {
            apply_copy_logic(app, idx, &src_name);
            app.copy_picker_open = false;
        }
    }

    // "Copy magic (pick)" picker: same list as copy logic, but copies only the magic state (slot fields + multipliers) instead of the full logic.
    if app.magic_copy_picker_open {
        let mut chosen: Option<String> = None;
        let mut open = app.magic_copy_picker_open;
        egui::Window::new("Copy magic from")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.set_width(320.0);
                ui.label(format!(
                    "Weapons of type {} ({})",
                    selected_type,
                    loot_names::get_type_name(selected_type)
                ));
                ui.horizontal(|ui| {
                    ui.label("Search");
                    let resp = ui.text_edit_singleline(&mut app.copy_picker_search);
                    if app.copy_picker_focus {
                        resp.request_focus();
                        app.copy_picker_focus = false;
                    }
                });
                ui.separator();

                let needle = app.copy_picker_search.to_lowercase();
                let mut matches: Vec<&(String, String, i32, i32)> = copy_candidates
                    .iter()
                    .filter(|(n, disp, t, _)| {
                        *t == selected_type
                            && n != &selected_name
                            && (needle.is_empty()
                                || n.to_lowercase().contains(&needle)
                                || disp.to_lowercase().contains(&needle))
                    })
                    .collect();
                matches.sort_by_key(|(_, _, _, st)| (*st != selected_sub) as i32);

                // Virtualized rows: only the rows visible in the scroll viewport are laid out each frame.
                let row_height = ui
                    .text_style_height(&egui::TextStyle::Body)
                    .max(ui.spacing().interact_size.y);
                egui::ScrollArea::vertical().max_height(400.0).show_rows(
                    ui,
                    row_height,
                    matches.len(),
                    |ui, row_range| {
                        for i in row_range {
                            let (n, disp, _, st) = matches[i];
                            let label = if *st == selected_sub {
                                format!("{} ({})", disp, n)
                            } else {
                                format!("{} ({}) [sub {}]", disp, n, st)
                            };
                            if ui
                                .add(egui::Button::selectable(false, label).truncate())
                                .clicked()
                            {
                                chosen = Some(n.clone());
                            }
                        }
                    },
                );
            });
        app.magic_copy_picker_open = open;
        if let Some(src_name) = chosen {
            if let Some(src_idx) = app
                .working_catalog
                .as_ref()
                .and_then(|c| c.by_name.get(&src_name).copied())
            {
                copy_magic_from(app, src_idx as usize);
                paste_magic_to(app, idx);
            }
            app.magic_copy_picker_open = false;
        }
    }

    // "Copy flags (pick)" picker: same list as copy logic, but copies only the flags instead of the full logic.
    if app.flags_copy_picker_open {
        let mut chosen: Option<String> = None;
        let mut open = app.flags_copy_picker_open;
        egui::Window::new("Copy flags from")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.set_width(320.0);
                ui.label(format!(
                    "Items of type {} ({})",
                    selected_type,
                    loot_names::get_type_name(selected_type)
                ));
                ui.horizontal(|ui| {
                    ui.label("Search");
                    let resp = ui.text_edit_singleline(&mut app.copy_picker_search);
                    if app.copy_picker_focus {
                        resp.request_focus();
                        app.copy_picker_focus = false;
                    }
                });
                ui.separator();

                let needle = app.copy_picker_search.to_lowercase();
                let mut matches: Vec<&(String, String, i32, i32)> = copy_candidates
                    .iter()
                    .filter(|(n, disp, t, _)| {
                        *t == selected_type
                            && n != &selected_name
                            && (needle.is_empty()
                                || n.to_lowercase().contains(&needle)
                                || disp.to_lowercase().contains(&needle))
                    })
                    .collect();
                matches.sort_by_key(|(_, _, _, st)| (*st != selected_sub) as i32);

                // Virtualized rows: only the rows visible in the scroll viewport are laid out each frame.
                let row_height = ui
                    .text_style_height(&egui::TextStyle::Body)
                    .max(ui.spacing().interact_size.y);
                egui::ScrollArea::vertical().max_height(400.0).show_rows(
                    ui,
                    row_height,
                    matches.len(),
                    |ui, row_range| {
                        for i in row_range {
                            let (n, disp, _, st) = matches[i];
                            let label = if *st == selected_sub {
                                format!("{} ({})", disp, n)
                            } else {
                                format!("{} ({}) [sub {}]", disp, n, st)
                            };
                            if ui
                                .add(egui::Button::selectable(false, label).truncate())
                                .clicked()
                            {
                                chosen = Some(n.clone());
                            }
                        }
                    },
                );
            });
        app.flags_copy_picker_open = open;
        if let Some(src_name) = chosen {
            if let Some(src_idx) = app
                .working_catalog
                .as_ref()
                .and_then(|c| c.by_name.get(&src_name).copied())
            {
                copy_flags_from(app, src_idx as usize);
                paste_flags_to(app, idx);
            }
            app.flags_copy_picker_open = false;
        }
    }

    // Shared icon picker: game icons and custom icons in one both-axis tile grid.
    let current_img = app
        .working_catalog
        .as_ref()
        .and_then(|catalog| catalog.loot_defs.get(idx))
        .map(|def| def.img)
        .unwrap_or(-1);
    let game_groups = match app.item_atlas.as_ref() {
        Some(atlas) => app
            .working_catalog
            .as_ref()
            .map(|catalog| {
                crate::tabs::icon_picker::game_icon_groups(
                    atlas,
                    catalog.loot_defs.iter().map(|def| {
                        (
                            def.img,
                            item_title(def, app.item_language),
                            loot_names::get_type_name(def.type_).to_string(),
                        )
                    }),
                )
            })
            .unwrap_or_default(),
        None => Vec::new(),
    };
    if let Some(img) = crate::tabs::icon_picker::show(
        ui.ctx(),
        &mut app.icon_picker,
        app.item_atlas.as_ref(),
        Some(&app.image_editor),
        &game_groups,
        current_img,
    ) {
        if let Some(def) = app
            .working_catalog
            .as_mut()
            .and_then(|catalog| catalog.loot_defs.get_mut(idx))
        {
            if app.item_icon_picker_alt {
                def.alt_img = img;
            } else {
                def.img = img;
            }
        }
        app.item_icon_picker_alt = false;
    }

    if app.magic_item_picker_open {
        let target_slot_id = match app.magic_item_picker_target_slot_id {
            Some(id) => id,
            None => {
                // Shouldn't happen, but close safely
                app.magic_item_picker_open = false;
                return;
            }
        };

        let current_spell = app
            .selected_item_idx
            .and_then(|idx| app.working_catalog.as_ref()?.loot_defs.get(idx))
            .and_then(|def| {
                def.fields
                    .iter()
                    .find(|field| field.id == target_slot_id)
            })
            .and_then(|field| match &field.value {
                LootFieldValue::String(value) => Some(value.clone()),
                _ => None,
            })
            .unwrap_or_default();
        egui::Window::new("Select Magic Item")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.set_width(300.0);
                ui.horizontal(|ui| {
                    ui.label("Search");
                    let resp = ui.text_edit_singleline(&mut app.magic_item_search);
                    if app.magic_item_picker_focus {
                        resp.request_focus();
                        app.magic_item_picker_focus = false;
                    }
                });
                ui.separator();

                let search_lower = app.magic_item_search.to_lowercase();
                let filtered: Vec<&MagicItemChoice> = magic_items
                    .iter()
                    .filter(|choice| {
                        search_lower.is_empty()
                            || choice.name.to_lowercase().contains(&search_lower)
                            || choice.title.to_lowercase().contains(&search_lower)
                    })
                    .collect();

                // Virtualized rows: only the rows visible in the scroll viewport are laid out each frame.
                let row_height = ui
                    .text_style_height(&egui::TextStyle::Body)
                    .max(26.0)
                    .max(ui.spacing().interact_size.y);
                if filtered.is_empty() {
                    ui.label("No magic items found.");
                }
                egui::ScrollArea::vertical().max_height(400.0).show_rows(
                    ui,
                    row_height,
                    filtered.len(),
                    |ui, row_range| {
                        for i in row_range {
                            let choice = filtered[i];
                            let clicked = ui
                                .horizontal(|ui| {
                                    let _ = crate::tabs::icon_picker::icon_for_img(
                                        ui,
                                        app.item_atlas.as_ref(),
                                        Some(&app.image_editor),
                                        choice.img,
                                        22.0,
                                        false,
                                    );
                                    let entry_label = format!(
                                        "{}{} ({})",
                                        choice.title,
                                        if choice.custom { " [custom]" } else { "" },
                                        choice.name
                                    );
                                    ui.add(
                                        egui::Button::selectable(
                                            choice.name == current_spell,
                                            entry_label,
                                        )
                                        .truncate(),
                                    )
                                    .clicked()
                                })
                                .inner;
                            if clicked {
                                // Update the correct magic slot field
                                if let Some(def) = app
                                    .working_catalog
                                    .as_mut()
                                    .and_then(|c| c.loot_defs.get_mut(app.selected_item_idx?))
                                {
                                    if let Some(field) =
                                        def.fields.iter_mut().find(|f| f.id == target_slot_id)
                                    {
                                        field.value =
                                            LootFieldValue::String(choice.name.clone());
                                    }
                                }
                                app.magic_item_picker_open = false;
                                app.magic_item_picker_target_slot_id = None;
                            }
                        }
                    },
                );

                ui.separator();
                if ui.button("Cancel").clicked() {
                    app.magic_item_picker_open = false;
                    app.magic_item_picker_target_slot_id = None;
                }
            });
    }

    if clone_requested {
        clone_selected_item(app);
    }
}

/// Render the full flag list as checkboxes, one per defined flag index.
/// 'get_name_fn' maps (type_, flag_idx) -> &str.
fn show_flag_checkboxes(
    ui: &mut Ui,
    flags: &mut Vec<i32>,
    flag_count: i32,
    type_: i32,
    vanilla_flags: Option<&Vec<i32>>,
    get_name_fn: fn(i32, i32) -> &'static str,
) {
    for i in 0..flag_count {
        let is_set = flags.contains(&i);
        let vanilla_set = vanilla_flags.map(|vf| vf.contains(&i));
        let changed = vanilla_set.map(|vs| vs != is_set).unwrap_or(false);

        let label = format!("[{}] {}", i, get_name_fn(type_, i));
        let label_rich = if changed {
            egui::RichText::new(&label).color(CHANGED_COLOR)
        } else {
            egui::RichText::new(&label)
        };

        let mut checked = is_set;
        if ui.checkbox(&mut checked, label_rich).changed() {
            if checked {
                if !flags.contains(&i) {
                    flags.push(i);
                    flags.sort_unstable();
                }
            } else {
                flags.retain(|&f| f != i);
            }
        }
    }

    // Show any out-of-range flags the item actually has (future-proofing)
    let extra: Vec<i32> = flags.iter().copied().filter(|&f| f >= flag_count).collect();
    if !extra.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new("Unknown flags (raw):").italics());
        for f in extra {
            ui.label(format!("  [{}] Unknown Flag", f));
        }
    }
}

fn values_differ(a: &LootFieldValue, b: &LootFieldValue) -> bool {
    match (a, b) {
        (LootFieldValue::Float(x), LootFieldValue::Float(y)) => (x - y).abs() > 0.001,
        (LootFieldValue::Int(x), LootFieldValue::Int(y)) => x != y,
        (LootFieldValue::Bool(x), LootFieldValue::Bool(y)) => x != y,
        (LootFieldValue::String(x), LootFieldValue::String(y)) => x != y,
        _ => true,
    }
}

pub mod sas1 {
    use crate::config::ResalinatedConfig;
    use crate::sas1_resalinated::Sas1State;
    use crate::tabs::icon_picker;
    use crate::tabs::picker::ChoiceEntry;
    use crate::tabs::monster_grid::{
        TileEntry, TileGroup, TileSelection, tile_grid, wrapped_label_styled,
    };
    use crate::tabs::utils::{
        CHANGED_COLOR, field_row, language_indices, language_name, language_short,
    };
    use eframe::egui;
    use egui::{Ui, vec2};
    use sas_parser::Game;
    use sas_parser::sas1::catalog::{LootDef, upgrade_path_count, value_count};
    use sas_parser::sas1::loot_names;
    use sas_parser::sidecars::ItemExtFile;
    use std::collections::{HashMap, HashSet};

    const TAG_ITEM_TYPE: &str = "sas1_item_type";
    const TAG_ITEM_UPGRADE: &str = "sas1_item_upgrade";
    const TAG_MULTI_UPGRADE: &str = "sas1_item_upgrade_multi";

    fn subtype_choice_entries(category: i32) -> Vec<ChoiceEntry> {
        (0..64)
            .filter_map(|value| {
                let name = loot_names::subtype_name(category, value);
                (!name.is_empty()).then(|| ChoiceEntry::new(value, name))
            })
            .collect()
    }

    fn upgrade_choice_entries() -> Vec<ChoiceEntry> {
        (0..=5)
            .filter_map(|value| {
                let name = loot_names::upgrade_material_name(value);
                (!name.is_empty()).then(|| ChoiceEntry::new(value, name))
            })
            .collect()
    }

    impl Sas1State {
        pub fn show_items(
            &mut self,
            ui: &mut Ui,
            config: &ResalinatedConfig,
            item_ext: &mut ItemExtFile,
        ) {
            if self.loot.is_none() {
                crate::tabs::utils::not_loaded(ui, "Load the game folder first.");
                return;
            }
            if let Some(root) = self.root.clone() {
                let base = crate::assets::working_root_for(Game::Sas1);
                self.image_editor
                    .ensure_loaded(ui.ctx(), &root, Game::Sas1, &base);
            }
            ui.horizontal(|ui| {
                ui.label("Search");
                ui.text_edit_singleline(&mut self.item_search);
                crate::tabs::multisel::mouse_help_button(ui, &[]);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.item_show_modified, "Show only modified");
            });
            ui.horizontal(|ui| {
                if ui
                    .button("New item")
                    .on_hover_text("Add a blank item to the selected item's category")
                    .clicked()
                {
                    self.new_item();
                }
                let can_clone = self.item_selected.is_some();
                if ui
                    .add_enabled(can_clone, egui::Button::new("Clone selected"))
                    .on_hover_text("Duplicate the selected item under a unique name")
                    .clicked()
                {
                    self.clone_selected_item();
                }
                if ui
                    .button("Remove all by type...")
                    .on_hover_text("Open a picker to disable vanilla items and remove custom items by type-subtype")
                    .clicked()
                {
                    self.items_remove_all_open = true;
                    self.items_remove_all_types.clear();
                }
                if let Some(flat_id) = self.item_selected
                    && let Some(item) = self.item_at(flat_id)
                {
                    let name = item.name.clone();
                    let disabled = self.item_disabled.contains(&name);
                    let label = if disabled { "Enable" } else { "Disable" };
                    if ui
                        .button(label)
                        .on_hover_text(if disabled {
                            "Re-include this item in the game"
                        } else {
                            "Exclude this item from the game but keep it in the preset"
                        })
                        .clicked()
                    {
                        if disabled {
                            self.item_disabled.remove(&name);
                        } else {
                            self.item_disabled.insert(name);
                        }
                    }
                }
            });

            let full_width = ui.available_width();
            egui::Panel::right("sas1_res_item_details")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(full_width * 0.42)
                .min_size(280.0)
                .max_size(full_width * 0.8)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if self.item_selected_many.len() > 1 {
                        self.show_items_multi_edit(ui, config);
                    } else {
                        self.show_item_details(ui, config, item_ext);
                    }
                });

            let filter = self.item_search.trim().to_lowercase();
            let atlas = self.item_atlas.as_ref();
            let mut icons: HashMap<usize, i32> = HashMap::new();
            let mut disabled_ids: HashSet<usize> = HashSet::new();
            let mut modified_ids: HashSet<usize> = HashSet::new();
            let mut grouped: HashMap<String, Vec<TileEntry>> = HashMap::new();
            if let Some(loot) = self.loot.as_ref() {
                for (category_index, category) in loot.categories.iter().enumerate() {
                    for (position, item) in category.items.iter().enumerate() {
                        if !self.item_matches_filter(item, &filter, item_ext) {
                            continue;
                        }
                        let Some(flat_id) = loot.flat_id(category_index, position) else {
                            continue;
                        };
                        let title = localized_title(item, self.item_language);
                        icons.insert(flat_id, item.img);
                        let disabled = self.item_disabled.contains(&item.name);
                        if disabled {
                            disabled_ids.insert(flat_id);
                        }
                        if self.item_is_modified(item, item_ext) {
                            modified_ids.insert(flat_id);
                        }
                        grouped
                            .entry(loot_names::type_label(item.category, item.loot_type))
                            .or_default()
                            .push(TileEntry {
                                id: flat_id,
                                display_name: title,
                                extra_lines: if disabled { 1 } else { 0 },
                            });
                    }
                }
            }
            let mut titles: Vec<String> = grouped.keys().cloned().collect();
            titles.sort();
            let groups: Vec<TileGroup> = titles
                .into_iter()
                .map(|title| {
                    let entries = grouped.remove(&title).unwrap_or_default();
                    TileGroup {
                        title,
                        entries,
                        ..Default::default()
                    }
                })
                .collect();

            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    let icon_size = config.item_icon_size;
                    let mut gsel = std::mem::take(&mut self.item_grid_sel);
                    let mut selected = self.item_selected;
                    let mut many = std::mem::take(&mut self.item_selected_many);
                    let custom_capacity = self.image_editor.capacity as i32;
                    let custom_icons = &self.image_editor.icons;
                    tile_grid(
                        ui,
                        icon_size,
                        config.grid_font_size,
                        config.category_font_size,
                        &groups,
                        true,
                        TileSelection {
                            gsel: &mut gsel,
                            selected: &mut selected,
                            selected_many: &mut many,
                        },
                        &mut |ui, entry, metrics, is_sel| {
                            let img = icons.get(&entry.id).copied().unwrap_or(-1);
                            let response = if custom_capacity > 0 && img >= custom_capacity {
                                let local = img - custom_capacity;
                                if let Some((_, handle)) =
                                    custom_icons.iter().find(|(index, _)| *index == local)
                                {
                                    ui.add(egui::Button::image(
                                        egui::Image::from_texture(handle)
                                            .fit_to_exact_size(vec2(icon_size, icon_size)),
                                    ))
                                } else {
                                    crate::tabs::monster_grid::placeholder_tile(ui, icon_size)
                                }
                            } else if let Some((atlas, uv)) =
                                atlas.and_then(|a| a.icon_uv_for_img(img).map(|uv| (a, uv)))
                            {
                                ui.add(egui::Button::image(
                                    egui::Image::from_texture(&atlas.texture)
                                        .fit_to_exact_size(vec2(icon_size, icon_size))
                                        .uv(uv),
                                ))
                            } else {
                                crate::tabs::monster_grid::placeholder_tile(ui, icon_size)
                            };
                            let modified = modified_ids.contains(&entry.id);
                            ui.set_max_width(response.rect.width());
                            wrapped_label_styled(
                                ui,
                                &entry.display_name,
                                metrics.font_size,
                                is_sel,
                                modified,
                            );
                            if disabled_ids.contains(&entry.id) {
                                ui.label(
                                    egui::RichText::new("(disabled)")
                                        .color(egui::Color32::from_rgb(220, 120, 120)),
                                );
                            }
                            response
                        },
                    );
                    self.item_grid_sel = gsel;
                    self.item_selected = selected;
                    self.item_selected_many = many;
                });

            self.show_icon_picker(ui.ctx());
            self.show_remove_all_by_type(ui.ctx());
        }

        fn show_icon_picker(&mut self, ctx: &egui::Context) {
            let current = self
                .item_selected
                .and_then(|id| self.item_at(id))
                .map(|def| def.img)
                .unwrap_or(-1);
            let game_groups = self.game_icon_groups();
            if let Some(img) = icon_picker::show(
                ctx,
                &mut self.icon_picker,
                self.item_atlas.as_ref(),
                Some(&self.image_editor),
                &game_groups,
                current,
            ) {
                if let Some(def) = self.item_selected.and_then(|id| self.item_at_mut(id)) {
                    def.img = img;
                }
            }
        }

        fn game_icon_groups(&self) -> Vec<TileGroup> {
            let Some(atlas) = self.item_atlas.as_ref() else {
                return Vec::new();
            };
            let Some(loot) = self.loot.as_ref() else {
                return Vec::new();
            };
            icon_picker::game_icon_groups(
                atlas,
                loot.flat_iter().map(|def| {
                    (
                        def.img,
                        localized_title(def, self.item_language),
                        loot_names::category_name(def.category).to_string(),
                    )
                }),
            )
        }

        fn show_remove_all_by_type(&mut self, ctx: &egui::Context) {
            if !self.items_remove_all_open {
                return;
            }
            let mut open = self.items_remove_all_open;
            let mut categories: Vec<String> = self
                .loot
                .as_ref()
                .map(|loot| {
                    loot.flat_iter()
                        .map(|item| loot_names::type_label(item.category, item.loot_type))
                        .collect()
                })
                .unwrap_or_default();
            categories.sort();
            categories.dedup();
            let mut remove = false;
            egui::Window::new("Remove all by type")
                .collapsible(false)
                .resizable(true)
                .default_width(360.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    crate::tabs::multisel::category_checkboxes(
                        ui,
                        &categories,
                        &mut self.items_remove_all_types,
                    );
                    ui.separator();
                    if ui
                        .add_enabled(
                            !self.items_remove_all_types.is_empty(),
                            egui::Button::new("Remove"),
                        )
                        .clicked()
                    {
                        remove = true;
                    }
                });
            self.items_remove_all_open = open;
            if remove {
                let selected = self.items_remove_all_types.clone();
                let vanilla_names: HashSet<String> =
                    self.vanilla_loot_index.keys().cloned().collect();
                let Sas1State {
                    loot,
                    item_disabled,
                    ..
                } = self;
                if let Some(loot) = loot.as_mut() {
                    for category in &mut loot.categories {
                        let mut kept = Vec::new();
                        for item in category.items.drain(..) {
                            let group = loot_names::type_label(item.category, item.loot_type);
                            if selected.contains(&group) {
                                if vanilla_names.contains(&item.name) {
                                    item_disabled.insert(item.name.clone());
                                    kept.push(item);
                                }
                            } else {
                                kept.push(item);
                            }
                        }
                        category.items = kept;
                    }
                }
                self.item_selected = None;
                self.item_selected_many.clear();
                self.item_grid_sel.reset_gesture();
                self.status = format!(
                    "Removed or disabled all items in {} categories.",
                    selected.len()
                );
            }
        }

        fn item_matches_filter(
            &self,
            item: &LootDef,
            filter: &str,
            item_ext: &ItemExtFile,
        ) -> bool {
            if !filter.is_empty() {
                let matches_name = item.name.to_lowercase().contains(filter);
                let matches_title = item
                    .title
                    .iter()
                    .any(|title| title.to_lowercase().contains(filter));
                if !matches_name && !matches_title {
                    return false;
                }
            }
            if self.item_show_modified {
                return self.item_is_modified(item, item_ext);
            }
            true
        }

        fn item_is_modified(&self, item: &LootDef, item_ext: &ItemExtFile) -> bool {
            if item_ext.items.contains_key(&item.name) {
                return true;
            }
            match self.vanilla_loot_index.get(&item.name) {
                Some(&(category, position)) => self
                    .vanilla_loot
                    .as_ref()
                    .and_then(|loot| loot.categories.get(category))
                    .and_then(|category| category.items.get(position))
                    .is_none_or(|vanilla| vanilla != item),
                None => true,
            }
        }

        fn unique_item_name(&self, base: &str) -> String {
            let used: HashSet<&str> = self
                .loot
                .as_ref()
                .map(|loot| loot.flat_iter().map(|item| item.name.as_str()).collect())
                .unwrap_or_default();
            if !used.contains(base) {
                return base.to_string();
            }
            let mut index = 1;
            loop {
                let candidate = format!("{base}_{index}");
                if !used.contains(candidate.as_str()) {
                    return candidate;
                }
                index += 1;
            }
        }

        fn item_at(&self, flat_id: usize) -> Option<&LootDef> {
            self.loot.as_ref()?.flat_get(flat_id)
        }

        fn item_at_mut(&mut self, flat_id: usize) -> Option<&mut LootDef> {
            let (category, position) = self.item_position(flat_id)?;
            self.loot
                .as_mut()?
                .categories
                .get_mut(category)?
                .items
                .get_mut(position)
        }

        fn item_position(&self, flat_id: usize) -> Option<(usize, usize)> {
            let loot = self.loot.as_ref()?;
            let mut remaining = flat_id;
            for (category, items) in loot.categories.iter().enumerate() {
                if remaining < items.items.len() {
                    return Some((category, remaining));
                }
                remaining -= items.items.len();
            }
            None
        }

        fn vanilla_item(&self, name: &str) -> Option<&LootDef> {
            let &(category, position) = self.vanilla_loot_index.get(name)?;
            self.vanilla_loot
                .as_ref()?
                .categories
                .get(category)?
                .items
                .get(position)
        }

        fn flat_id_for_name(&self, name: &str) -> Option<usize> {
            let loot = self.loot.as_ref()?;
            for (category, items) in loot.categories.iter().enumerate() {
                if let Some(position) = items.items.iter().position(|item| item.name == name) {
                    return loot.flat_id(category, position);
                }
            }
            None
        }

        fn new_item(&mut self) {
            let category = self
                .item_selected
                .and_then(|id| self.item_position(id))
                .map(|(category, _)| category)
                .unwrap_or(0);
            let name = self.unique_item_name("new_item");
            if let Some(loot) = self.loot.as_mut() {
                let mut def = LootDef {
                    name,
                    category: category as i32,
                    ..Default::default()
                };
                def.title = vec![String::new(); 13];
                def.desc = vec![String::new(); 13];
                def.values = vec![0.0; value_count(def.category)];
                def.upgrade_path = vec![Default::default(); upgrade_path_count(def.category)];
                loot.categories[category].items.push(def);
                let flat = loot.flat_id(category, loot.categories[category].items.len() - 1);
                self.item_selected = flat;
                self.item_selected_many.clear();
                if let Some(id) = flat {
                    self.item_selected_many.insert(id);
                }
            }
        }

        fn clone_selected_item(&mut self) {
            let Some(flat_id) = self.item_selected else {
                return;
            };
            let Some((category, _)) = self.item_position(flat_id) else {
                return;
            };
            let Some(source) = self.item_at(flat_id).cloned() else {
                return;
            };
            let mut clone = source;
            clone.name = self.unique_item_name(&clone.name);
            if let Some(loot) = self.loot.as_mut() {
                loot.categories[category].items.push(clone);
                let flat = loot.flat_id(category, loot.categories[category].items.len() - 1);
                self.item_selected = flat;
                self.item_selected_many.clear();
                if let Some(id) = flat {
                    self.item_selected_many.insert(id);
                }
            }
        }

        fn delete_selected_item(&mut self) {
            let Some(flat_id) = self.item_selected else {
                return;
            };
            let Some(item) = self.item_at(flat_id) else {
                return;
            };
            if self.vanilla_loot_index.contains_key(&item.name) {
                self.status =
                    "Vanilla items cannot be deleted. Use Reset to vanilla instead.".to_string();
                return;
            }
            let Some((category, position)) = self.item_position(flat_id) else {
                return;
            };
            if let Some(loot) = self.loot.as_mut() {
                if position < loot.categories[category].items.len() {
                    loot.categories[category].items.remove(position);
                }
            }
            self.item_selected = None;
            self.item_selected_many.clear();
        }

        fn reset_selected_item(&mut self) {
            let Some(flat_id) = self.item_selected else {
                return;
            };
            let Some(item) = self.item_at(flat_id).cloned() else {
                return;
            };
            let Some(vanilla) = self.vanilla_item(&item.name).cloned() else {
                return;
            };
            let Some((working_category, position)) = self.item_position(flat_id) else {
                return;
            };
            let Some(vanilla_position) = self
                .vanilla_loot_index
                .get(&item.name)
                .map(|(category, position)| (*category, *position))
            else {
                return;
            };
            if working_category == vanilla_position.0 {
                if let Some(loot) = self.loot.as_mut() {
                    if position < loot.categories[working_category].items.len() {
                        loot.categories[working_category].items[position] = vanilla;
                    }
                }
            } else if let Some(loot) = self.loot.as_mut() {
                if position < loot.categories[working_category].items.len() {
                    loot.categories[working_category].items.remove(position);
                    loot.categories[vanilla_position.0].items.push(vanilla);
                    let flat = loot.flat_id(
                        vanilla_position.0,
                        loot.categories[vanilla_position.0].items.len() - 1,
                    );
                    self.item_selected = flat;
                    self.item_selected_many.clear();
                    if let Some(id) = flat {
                        self.item_selected_many.insert(id);
                    }
                }
            }
            self.status = format!("Reset {} to vanilla.", item.name);
        }

        fn move_selected_item(&mut self, target: usize) {
            let Some(flat_id) = self.item_selected else {
                return;
            };
            let Some((source, position)) = self.item_position(flat_id) else {
                return;
            };
            if source == target {
                return;
            }
            if let Some(loot) = self.loot.as_mut() {
                if position >= loot.categories[source].items.len() {
                    return;
                }
                let mut moved = loot.categories[source].items.remove(position);
                moved.category = target as i32;
                moved.values.resize(value_count(target as i32), 0.0);
                moved
                    .upgrade_path
                    .resize_with(upgrade_path_count(target as i32), Default::default);
                loot.categories[target].items.push(moved);
                let flat = loot.flat_id(target, loot.categories[target].items.len() - 1);
                self.item_selected = flat;
                self.item_selected_many.clear();
                if let Some(id) = flat {
                    self.item_selected_many.insert(id);
                }
            }
        }

        fn show_item_details(
            &mut self,
            ui: &mut Ui,
            config: &ResalinatedConfig,
            item_ext: &mut ItemExtFile,
        ) {
            let Some(flat_id) = self.item_selected else {
                ui.label("Select an item.");
                return;
            };
            let Some(source) = self.item_at(flat_id).cloned() else {
                ui.label("Item no longer exists.");
                return;
            };
            let is_vanilla = self.vanilla_loot_index.get(&source.name).copied();
            let vanilla = self.vanilla_item(&source.name).cloned();
            let source_name = source.name.clone();
            let mut def = source;
            let mut move_to: Option<usize> = None;
            let mut reset = false;
            let mut delete = false;
            let mut clone = false;
            let mut open_icon_picker: Option<icon_picker::IconPickerMode> = None;

            egui::ScrollArea::vertical()
                .id_salt("sas1_res_item_details_scroll")
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    let changed = vanilla.as_ref().is_some_and(|vanilla| vanilla != &def);
                    let modified = is_vanilla.is_none() || changed;
                    ui.horizontal(|ui| {
                        let title = localized_title(&def, self.item_language);
                        if modified {
                            ui.heading(
                                egui::RichText::new(title)
                                    .color(crate::tabs::monster_grid::MODIFIED_COLOR),
                            );
                        } else {
                            ui.heading(title);
                        }
                        if is_vanilla.is_some() {
                            if ui
                                .add_enabled(changed, egui::Button::new("Reset item to vanilla"))
                                .on_hover_text(
                                    "Restore every field of this item from the game's vanilla data",
                                )
                                .clicked()
                            {
                                reset = true;
                            }
                        }
                    });
                    if is_vanilla.is_none() {
                        ui.colored_label(
                            egui::Color32::LIGHT_BLUE,
                            "New item (not in the vanilla catalog)",
                        );
                    }

                    ui.separator();
                    field_row(
                        ui,
                        "Name:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.name != def.name)
                            .unwrap_or(true),
                        |ui| {
                            ui.text_edit_singleline(&mut def.name);
                            if let Some(vanilla) = &vanilla
                                && def.name != vanilla.name
                                && ui.button("Reset").clicked()
                            {
                                def.name = vanilla.name.clone();
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Texture:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.texture != def.texture)
                            .unwrap_or(true),
                        |ui| {
                            ui.text_edit_singleline(&mut def.texture);
                            if let Some(vanilla) = &vanilla
                                && def.texture != vanilla.texture
                                && ui.button("Reset").clicked()
                            {
                                def.texture = vanilla.texture.clone();
                            }
                        },
                    );
                    ui.separator();
                    ui.label("Localization");
                    let indices = language_indices(
                        Game::Sas1,
                        config.show_unused_language_slots,
                        def.title.len().max(def.desc.len()).max(13),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for index in indices {
                            if ui
                                .selectable_label(
                                    self.item_language == index,
                                    language_short(Game::Sas1, index),
                                )
                                .on_hover_text(language_name(Game::Sas1, index))
                                .clicked()
                            {
                                self.item_language = index;
                            }
                        }
                    });
                    let language = self.item_language;
                    let vanilla_title = vanilla
                        .as_ref()
                        .and_then(|vanilla| vanilla.title.get(language))
                        .cloned();
                    if let Some(title) = def.title.get_mut(language) {
                        field_row(
                            ui,
                            "Title",
                            vanilla_title
                                .as_ref()
                                .is_some_and(|vanilla| vanilla != title),
                            |ui| {
                                ui.text_edit_singleline(title);
                                if let Some(vanilla) = &vanilla_title
                                    && vanilla != title
                                    && ui.button("Reset").clicked()
                                {
                                    *title = vanilla.clone();
                                }
                            },
                        );
                    }
                    let vanilla_desc = vanilla
                        .as_ref()
                        .and_then(|vanilla| vanilla.desc.get(language))
                        .cloned();
                    if let Some(desc) = def.desc.get_mut(language) {
                        field_row(
                            ui,
                            "Description",
                            vanilla_desc.as_ref().is_some_and(|vanilla| vanilla != desc),
                            |ui| {
                                ui.text_edit_multiline(desc);
                                if let Some(vanilla) = &vanilla_desc
                                    && vanilla != desc
                                    && ui.button("Reset").clicked()
                                {
                                    *desc = vanilla.clone();
                                }
                            },
                        );
                    }

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Category");
                        let mut category = def.category.max(0) as usize;
                        egui::ComboBox::from_id_salt("sas1_res_category")
                            .selected_text(loot_names::category_name(category as i32))
                            .show_ui(ui, |ui| {
                                for index in 0..8 {
                                    ui.selectable_value(
                                        &mut category,
                                        index,
                                        loot_names::category_name(index as i32),
                                    );
                                }
                            });
                        if category != def.category as usize {
                            def.category = category as i32;
                            def.values.resize(value_count(def.category), 0.0);
                            def.upgrade_path
                                .resize_with(upgrade_path_count(def.category), Default::default);
                            move_to = Some(category);
                        }
                    });
                    field_row(
                        ui,
                        "Type:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.loot_type != def.loot_type)
                            .unwrap_or(true),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut def.loot_type));
                                if ui
                                    .small_button("Pick")
                                    .on_hover_text("Pick an item subtype")
                                    .clicked()
                                {
                                    self.choice_picker.open(
                                        TAG_ITEM_TYPE,
                                        "Pick item type",
                                        subtype_choice_entries(def.category),
                                        Some(def.loot_type),
                                        None,
                                    );
                                }
                                let name = loot_names::subtype_name(def.category, def.loot_type);
                                if !name.is_empty() {
                                    ui.label(name);
                                }
                            });
                            if let Some(vanilla) = &vanilla
                                && def.loot_type != vanilla.loot_type
                                && ui.button("Reset").clicked()
                            {
                                def.loot_type = vanilla.loot_type;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Upgrade material:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.upgrade != def.upgrade)
                            .unwrap_or(true),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut def.upgrade));
                                if ui
                                    .small_button("Pick")
                                    .on_hover_text("Pick an upgrade material family")
                                    .clicked()
                                {
                                    self.choice_picker.open(
                                        TAG_ITEM_UPGRADE,
                                        "Pick upgrade material",
                                        upgrade_choice_entries(),
                                        Some(def.upgrade),
                                        None,
                                    );
                                }
                                let name = loot_names::upgrade_material_name(def.upgrade);
                                if !name.is_empty() {
                                    ui.label(name);
                                }
                            });
                            if let Some(vanilla) = &vanilla
                                && def.upgrade != vanilla.upgrade
                                && ui.button("Reset").clicked()
                            {
                                def.upgrade = vanilla.upgrade;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Upgrade Scale:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| (vanilla.upgrade_fac - def.upgrade_fac).abs() > 0.001)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.upgrade_fac).speed(0.01));
                            if let Some(vanilla) = &vanilla
                                && (vanilla.upgrade_fac - def.upgrade_fac).abs() > 0.001
                                && ui.button("Reset").clicked()
                            {
                                def.upgrade_fac = vanilla.upgrade_fac;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Flags:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.flags != def.flags)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.flags));
                            let name = loot_names::flags_name(def.category, def.flags);
                            if !name.is_empty() {
                                ui.label(name);
                            }
                            let flag_max = match def.category {
                                loot_names::CATEGORY_WEAPON | loot_names::CATEGORY_MAGIC => 22,
                                loot_names::CATEGORY_ARMOR => 17,
                                _ => 0,
                            };
                            if flag_max > 0 {
                                egui::ComboBox::from_id_salt("sas1_item_flags_pick")
                                    .selected_text("Pick")
                                    .show_ui(ui, |ui| {
                                        for value in 0..flag_max {
                                            ui.selectable_value(
                                                &mut def.flags,
                                                value,
                                                format!(
                                                    "{} {}",
                                                    value,
                                                    loot_names::flags_name(def.category, value)
                                                ),
                                            );
                                        }
                                    });
                            }
                            if let Some(vanilla) = &vanilla
                                && def.flags != vanilla.flags
                                && ui.button("Reset").clicked()
                            {
                                def.flags = vanilla.flags;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Weight:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| (vanilla.weight - def.weight).abs() > 0.001)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.weight).speed(0.01));
                            if let Some(vanilla) = &vanilla
                                && (vanilla.weight - def.weight).abs() > 0.001
                                && ui.button("Reset").clicked()
                            {
                                def.weight = vanilla.weight;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Special:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.special != def.special)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.special));
                            let name = special_name(def.category, def.special);
                            if !name.is_empty() {
                                ui.label(name);
                            }
                            if def.category == loot_names::CATEGORY_WEAPON {
                                egui::ComboBox::from_id_salt("sas1_item_special_pick")
                                    .selected_text("Pick")
                                    .show_ui(ui, |ui| {
                                        for value in 0..=14 {
                                            ui.selectable_value(
                                                &mut def.special,
                                                value,
                                                format!(
                                                    "{} {}",
                                                    value,
                                                    special_name(def.category, value)
                                                ),
                                            );
                                        }
                                    });
                            }
                            if let Some(vanilla) = &vanilla
                                && def.special != vanilla.special
                                && ui.button("Reset").clicked()
                            {
                                def.special = vanilla.special;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Icon:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| vanilla.img != def.img)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.img));
                            if ui
                                .button("Pick icon")
                                .on_hover_text("Choose a vanilla game icon, grouped by item type")
                                .clicked()
                            {
                                open_icon_picker = Some(icon_picker::IconPickerMode::Game);
                            }
                            let has_custom = self.image_editor.capacity > 0
                                && !self.image_editor.icons.is_empty();
                            if ui
                                .add_enabled(has_custom, egui::Button::new("Pick custom icon"))
                                .on_hover_text(
                                    "Choose an icon imported in the Item Icons tab, grouped by atlas row",
                                )
                                .clicked()
                            {
                                open_icon_picker = Some(icon_picker::IconPickerMode::Custom);
                            }
                            if let Some(vanilla) = &vanilla
                                && def.img != vanilla.img
                                && ui.button("Reset").clicked()
                            {
                                def.img = vanilla.img;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Value:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| (vanilla.value - def.value).abs() > 0.001)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.value).speed(0.1));
                            if let Some(vanilla) = &vanilla
                                && (vanilla.value - def.value).abs() > 0.001
                                && ui.button("Reset").clicked()
                            {
                                def.value = vanilla.value;
                            }
                        },
                    );
                    let custom_icon = self.image_editor.capacity > 0
                        && def.img >= self.image_editor.capacity as i32
                        && self.image_editor.icons.iter().any(|(local, _)| {
                            *local == def.img - self.image_editor.capacity as i32
                        });
                    if !custom_icon
                        && self
                            .item_atlas
                            .as_ref()
                            .is_some_and(|atlas| !atlas.has_icon(def.img))
                    {
                        ui.colored_label(
                    egui::Color32::YELLOW,
                    "This Image value has no visible icon in the atlas. Pick an icon or set -1.",
                );
                    }

                    field_row(
                        ui,
                        "Durability:",
                        vanilla
                            .as_ref()
                            .map(|vanilla| (vanilla.durability - def.durability).abs() > 0.001)
                            .unwrap_or(true),
                        |ui| {
                            ui.add(egui::DragValue::new(&mut def.durability).speed(0.1));
                            if let Some(vanilla) = &vanilla
                                && (vanilla.durability - def.durability).abs() > 0.001
                                && ui.button("Reset").clicked()
                            {
                                def.durability = vanilla.durability;
                            }
                        },
                    );

                    ui.separator();
                    let values_reset = vanilla
                        .as_ref()
                        .is_some_and(|vanilla| vanilla.category == def.category);
                    egui::CollapsingHeader::new(format!("Stats ({})", def.values.len()))
                        .default_open(true)
                        .show(ui, |ui| {
                            if values_reset && ui.button("Reset values to vanilla").clicked() {
                                if let Some(vanilla) = &vanilla {
                                    def.values = vanilla.values.clone();
                                }
                            }
                            let mut reset_index: Option<usize> = None;
                            for (index, value) in def.values.iter_mut().enumerate() {
                                let vanilla_value = vanilla
                                    .as_ref()
                                    .filter(|vanilla| vanilla.category == def.category)
                                    .and_then(|vanilla| vanilla.values.get(index))
                                    .copied();
                                let changed = vanilla_value
                                    .map(|vanilla| (vanilla - *value).abs() > 0.001)
                                    .unwrap_or(false);
                                ui.horizontal(|ui| {
                                    let label = loot_names::value_label(def.category, index);
                                    if changed {
                                        ui.colored_label(CHANGED_COLOR, label);
                                    } else {
                                        ui.label(label);
                                    }
                                    ui.add(egui::DragValue::new(value).speed(0.01));
                                    if changed
                                        && vanilla_value.is_some()
                                        && ui.button("Reset").clicked()
                                    {
                                        reset_index = Some(index);
                                    }
                                });
                            }
                            if let Some(index) = reset_index
                                && let Some(vanilla) = &vanilla
                                && let Some(value) = def.values.get_mut(index)
                                && let Some(vanilla_value) = vanilla.values.get(index)
                            {
                                *value = *vanilla_value;
                            }
                        });

                    ui.separator();
                    egui::CollapsingHeader::new(format!(
                        "Upgrade Paths ({})",
                        def.upgrade_path.len()
                    ))
                    .show(ui, |ui| {
                        for (path_index, path) in def.upgrade_path.iter_mut().enumerate() {
                            egui::CollapsingHeader::new(format!("Path {path_index}")).show(
                                ui,
                                |ui| {
                                    egui::Grid::new(("sas1_res_up", path_index))
                                        .num_columns(2)
                                        .show(ui, |ui| {
                                            ui.label("Required loot");
                                            ui.text_edit_singleline(&mut path.req_loot);
                                            ui.end_row();
                                            ui.label("Required count");
                                            ui.add(egui::DragValue::new(&mut path.req_count));
                                            ui.end_row();
                                            ui.label("Output loot");
                                            ui.text_edit_singleline(&mut path.out_loot);
                                            ui.end_row();
                                            ui.label("Cost");
                                            ui.add(egui::DragValue::new(&mut path.cost));
                                            ui.end_row();
                                        });
                                },
                            );
                        }
                    });

                    ui.separator();
                    let mut ext = item_ext
                        .items
                        .get(&source_name)
                        .cloned()
                        .unwrap_or_default();
                    crate::tabs::item_bonus::show(ui, &def, &mut ext);
                    crate::tabs::item_ext::show_section(ui, &def, &mut ext);
                    if ext.fields.is_empty() && ext.affixes.is_empty() {
                        item_ext.items.remove(&source_name);
                    } else {
                        item_ext.items.insert(source_name.clone(), ext);
                    }
                    if item_ext
                        .items
                        .get(&source_name)
                        .is_some_and(|ext| !ext.fields.is_empty() || !ext.affixes.is_empty())
                    {
                        ui.colored_label(
                            crate::tabs::utils::CHANGED_COLOR,
                            "Item extension modified",
                        );
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Clone").clicked() {
                            clone = true;
                        }
                        if is_vanilla.is_none()
                            && ui
                                .button("Delete item")
                                .on_hover_text("Permanently remove this new item from the catalog")
                                .clicked()
                        {
                            delete = true;
                        }
                    });
                });

            if let Some(result) = self.choice_picker.show(ui.ctx()) {
                match result.tag {
                    TAG_ITEM_TYPE => def.loot_type = result.value,
                    TAG_ITEM_UPGRADE => def.upgrade = result.value,
                    _ => {}
                }
            }

            if delete {
                self.delete_selected_item();
                return;
            }
            if reset {
                self.reset_selected_item();
                return;
            }
            if let Some(mode) = open_icon_picker {
                match mode {
                    icon_picker::IconPickerMode::Game => self.icon_picker.open_game(),
                    icon_picker::IconPickerMode::Custom => self.icon_picker.open_custom(),
                }
            }

            let final_name = def.name.clone();
            if final_name != source_name
                && let Some(ext) = item_ext.items.remove(&source_name)
                && (!ext.fields.is_empty() || !ext.affixes.is_empty())
            {
                item_ext.items.insert(final_name, ext);
            }
            if let Some((category, position)) = self.item_position(flat_id)
                && let Some(loot) = self.loot.as_mut()
                && position < loot.categories[category].items.len()
            {
                loot.categories[category].items[position] = def;
            }
            if let Some(target) = move_to {
                self.move_selected_item(target);
                return;
            }
            if clone {
                self.clone_selected_item();
            }
        }

        fn show_items_multi_edit(&mut self, ui: &mut Ui, config: &ResalinatedConfig) {
            let mut indices: Vec<usize> = self.item_selected_many.iter().copied().collect();
            indices.sort_unstable();
            indices.retain(|id| self.item_at(*id).is_some());
            if indices.len() < 2 {
                ui.label("Select at least two items to edit them together.");
                return;
            }
            let Some(first) = self.item_at(indices[0]).cloned() else {
                return;
            };
            let first_category = self
                .item_position(indices[0])
                .map(|(category, _)| category)
                .unwrap_or(0);
            let same_category = indices.iter().all(|id| {
                self.item_position(*id)
                    .map(|(category, _)| category == first_category)
                    .unwrap_or(false)
            });

            ui.heading(format!("{} items selected", indices.len()));
            ui.label("Changes apply to every selected item.");

            let mut upgrade = first.upgrade;
            let mut upgrade_fac = first.upgrade_fac;
            let mut flags = first.flags;
            let mut weight = first.weight;
            let mut special = first.special;
            let mut img = first.img;
            let mut value = first.value;
            let mut durability = first.durability;
            let mut change_upgrade = false;
            let mut change_upgrade_fac = false;
            let mut change_flags = false;
            let mut change_weight = false;
            let mut change_special = false;
            let mut change_img = false;
            let mut change_value = false;
            let mut change_durability = false;

            egui::Grid::new("sas1_res_multi_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    field_row(ui, "Upgrade material", false, |ui| {
                        ui.horizontal(|ui| {
                            change_upgrade =
                                ui.add(egui::DragValue::new(&mut upgrade)).changed();
                            if ui
                                .small_button("Pick")
                                .on_hover_text("Pick an upgrade material family")
                                .clicked()
                            {
                                self.choice_picker.open(
                                    TAG_MULTI_UPGRADE,
                                    "Pick upgrade material",
                                    upgrade_choice_entries(),
                                    Some(upgrade),
                                    None,
                                );
                            }
                        });
                    });
                    ui.end_row();
                    field_row(ui, "Upgrade factor", false, |ui| {
                        change_upgrade_fac = ui
                            .add(egui::DragValue::new(&mut upgrade_fac).speed(0.01))
                            .changed();
                    });
                    ui.end_row();
                    field_row(ui, "Flags", false, |ui| {
                        change_flags = ui.add(egui::DragValue::new(&mut flags)).changed();
                    });
                    ui.end_row();
                    field_row(ui, "Weight", false, |ui| {
                        change_weight = ui
                            .add(egui::DragValue::new(&mut weight).speed(0.01))
                            .changed();
                    });
                    ui.end_row();
                    field_row(ui, "Special", false, |ui| {
                        change_special = ui.add(egui::DragValue::new(&mut special)).changed();
                    });
                    ui.end_row();
                    field_row(ui, "Image", false, |ui| {
                        change_img = ui.add(egui::DragValue::new(&mut img)).changed();
                    });
                    ui.end_row();
                    field_row(ui, "Value", false, |ui| {
                        change_value = ui
                            .add(egui::DragValue::new(&mut value).speed(0.1))
                            .changed();
                    });
                    ui.end_row();
                    field_row(ui, "Durability", false, |ui| {
                        change_durability = ui
                            .add(egui::DragValue::new(&mut durability).speed(0.1))
                            .changed();
                    });
                    ui.end_row();
                });

            if let Some(result) = self.choice_picker.show(ui.ctx()) {
                if result.tag == TAG_MULTI_UPGRADE {
                    upgrade = result.value;
                    change_upgrade = true;
                }
            }

            if change_upgrade
                || change_upgrade_fac
                || change_flags
                || change_weight
                || change_special
                || change_img
                || change_value
                || change_durability
            {
                for &id in &indices {
                    if let Some(item) = self.item_at_mut(id) {
                        if change_upgrade {
                            item.upgrade = upgrade;
                        }
                        if change_upgrade_fac {
                            item.upgrade_fac = upgrade_fac;
                        }
                        if change_flags {
                            item.flags = flags;
                        }
                        if change_weight {
                            item.weight = weight;
                        }
                        if change_special {
                            item.special = special;
                        }
                        if change_img {
                            item.img = img;
                        }
                        if change_value {
                            item.value = value;
                        }
                        if change_durability {
                            item.durability = durability;
                        }
                    }
                }
            }

            let indices_for_language = language_indices(
                Game::Sas1,
                config.show_unused_language_slots,
                first.title.len().max(first.desc.len()).max(13),
            );
            let mut language = self.item_language;
            ui.separator();
            ui.label("Localization");
            ui.horizontal_wrapped(|ui| {
                for index in indices_for_language {
                    if ui
                        .selectable_label(language == index, language_short(Game::Sas1, index))
                        .on_hover_text(language_name(Game::Sas1, index))
                        .clicked()
                    {
                        language = index;
                    }
                }
            });
            self.item_language = language;
            let mut title = first.title.get(language).cloned().unwrap_or_default();
            let mut desc = first.desc.get(language).cloned().unwrap_or_default();
            let title_changed = ui
                .horizontal(|ui| {
                    ui.label("Title");
                    ui.text_edit_singleline(&mut title).changed()
                })
                .inner;
            let desc_changed = ui
                .horizontal(|ui| {
                    ui.label("Description");
                    ui.text_edit_multiline(&mut desc).changed()
                })
                .inner;
            if title_changed || desc_changed {
                for &id in &indices {
                    if let Some(item) = self.item_at_mut(id) {
                        if title_changed && let Some(slot) = item.title.get_mut(language) {
                            *slot = title.clone();
                        }
                        if desc_changed && let Some(slot) = item.desc.get_mut(language) {
                            *slot = desc.clone();
                        }
                    }
                }
            }

            if same_category {
                let mut values = first.values.clone();
                let mut values_changed = false;
                ui.separator();
                ui.label("Values");
                egui::Grid::new("sas1_res_multi_values")
                    .num_columns(4)
                    .show(ui, |ui| {
                        for (index, value) in values.iter_mut().enumerate() {
                            ui.label(loot_names::value_label(first.category, index));
                            values_changed |=
                                ui.add(egui::DragValue::new(value).speed(0.01)).changed();
                            if (index + 1) % 2 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                if values_changed {
                    for &id in &indices {
                        if let Some(item) = self.item_at_mut(id) {
                            item.values.clone_from(&values);
                        }
                    }
                }
            } else {
                ui.separator();
                ui.label(
                "Values can only be edited together when every selected item has the same category.",
            );
            }

            ui.separator();
            let mut move_all = None;
            ui.horizontal(|ui| {
                let mut target = first_category;
                egui::ComboBox::from_id_salt("sas1_res_multi_category")
                    .selected_text(loot_names::category_name(target as i32))
                    .show_ui(ui, |ui| {
                        for index in 0..8 {
                            ui.selectable_value(
                                &mut target,
                                index,
                                loot_names::category_name(index as i32),
                            );
                        }
                    });
                if ui
                    .add_enabled(
                        target != first_category,
                        egui::Button::new("Move all to category"),
                    )
                    .clicked()
                {
                    move_all = Some(target);
                }
            });
            if let Some(target) = move_all {
                let mut selected: Vec<(usize, usize, LootDef)> = indices
                    .iter()
                    .filter_map(|id| {
                        let (category, position) = self.item_position(*id)?;
                        let item = self.item_at(*id)?.clone();
                        Some((category, position, item))
                    })
                    .collect();
                selected.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
                let first_name = first.name.clone();
                if let Some(loot) = self.loot.as_mut() {
                    for (category, position, mut item) in selected {
                        if position >= loot.categories[category].items.len() {
                            continue;
                        }
                        loot.categories[category].items.remove(position);
                        item.category = target as i32;
                        item.values.resize(value_count(target as i32), 0.0);
                        item.upgrade_path
                            .resize_with(upgrade_path_count(target as i32), Default::default);
                        loot.categories[target].items.push(item);
                    }
                }
                let flat = self.flat_id_for_name(&first_name);
                self.item_selected = flat;
                self.item_selected_many.clear();
                if let Some(id) = flat {
                    self.item_selected_many.insert(id);
                }
            }

            let deletable: Vec<(usize, usize)> = indices
                .iter()
                .filter_map(|id| {
                    let (category, position) = self.item_position(*id)?;
                    let item = self.item_at(*id)?;
                    (!self.vanilla_loot_index.contains_key(&item.name))
                        .then_some((category, position))
                })
                .collect();
            if !deletable.is_empty()
                && ui
                    .button(format!("Delete selected ({})", deletable.len()))
                    .on_hover_text("Permanently remove the selected new items from the catalog")
                    .clicked()
            {
                let mut selected = deletable;
                selected.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
                if let Some(loot) = self.loot.as_mut() {
                    for (category, position) in selected {
                        if position < loot.categories[category].items.len() {
                            loot.categories[category].items.remove(position);
                        }
                    }
                }
                self.item_selected = None;
                self.item_selected_many.clear();
            }
        }
    }

    fn localized_title(def: &LootDef, language: usize) -> String {
        def.title
            .get(language)
            .filter(|title| !title.is_empty())
            .or_else(|| def.title.first().filter(|title| !title.is_empty()))
            .cloned()
            .unwrap_or_else(|| def.name.clone())
    }

    fn special_name(category: i32, special: i32) -> &'static str {
        match category {
            loot_names::CATEGORY_WEAPON => loot_names::weapon_special_name(special),
            loot_names::CATEGORY_SHIELD | loot_names::CATEGORY_ARMOR => match special {
                0 => "None",
                1 => "Healing",
                2 => "Stamina Regen",
                _ => "",
            },
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Names of the fields of one group, by id.
    fn names(type_: i32, group: FieldGroup) -> Vec<&'static str> {
        (0..64)
            .filter(|id| field_group(type_, *id) == group)
            .map(|id| loot_names::get_field_name(type_, id))
            .collect()
    }

    #[test]
    fn fields_are_in_the_dropdown_their_name_belongs_to() {
        use FieldGroup::*;
        let crafting = [
            "Crafting Loot 1",
            "- Loot 1 Count",
            "Crafting Loot 2",
            "- Loot 2 Count",
            "Crafting Loot 3",
            "- Loot 3 Count",
        ];
        for type_ in [0, 1, 2, 6] {
            assert_eq!(names(type_, CraftingLoot), crafting, "type {type_}");
        }
        assert_eq!(
            names(0, Stats),
            [
                "Phys Def",
                "Fire Def",
                "Cold Def",
                "Poison Def",
                "Light Def",
                "Dark Def",
                "Poise",
                "Class Level",
                "Heavy",
            ]
        );
        assert_eq!(
            names(1, Stats),
            [
                "Phys Atk",
                "Elem Percent",
                "Str Scale",
                "Dex Scale",
                "Arcana Scale",
                "Luck Scale",
                "Conv Scale",
                "Class Level",
                "BlockDam(50-100)",
                "BlockStm(0-50)",
            ]
        );
        assert_eq!(
            names(2, Stats),
            [
                "Phys Atk",
                "Elem Percent",
                "Str Scale",
                "Dex Scale",
                "Arcana Scale",
                "Luck Scale",
                "Conv Scale",
                "Class Level",
            ]
        );
        assert_eq!(names(0, Weight), ["Weight"]);
        assert_eq!(names(0, Upgrade), ["Base Upgrade"]);
        assert_eq!(names(1, Upgrade), ["Upgrade Scale", "Base Upgrade"]);
        assert_eq!(names(2, Upgrade), ["Upgrade Scale", "Base Upgrade"]);
        assert_eq!(
            names(1, Magic),
            ["Magic [X]", "Magic [Y]", "Magic [B]", "Dark Glyphs"]
        );
    }

    #[test]
    fn only_fields_the_game_never_reads_are_hidden() {
        use FieldGroup::Unused;
        assert_eq!(names(0, Unused), ["Upgrade Scale"]);
        assert_eq!(
            names(1, Unused),
            [
                "Req Str",
                "Req Dex",
                "Req Arcana",
                "Req Luck",
                "Req Conv",
                "Magic 1 Class",
                "Magic 2 Class",
                "Magic 3 Class",
                "Magic 1 Cost",
                "Magic 2 Cost",
                "Magic 3 Cost",
                "Magic 1 Cooldown",
                "Magic 2 Cooldown",
                "Magic 3 Cooldown",
            ]
        );
        assert_eq!(
            names(2, Unused),
            ["Req Str", "Req Dex", "Req Arcana", "Req Luck", "Req Conv"]
        );
        for type_ in 3..=8 {
            assert!(names(type_, Unused).is_empty(), "type {type_}");
        }
    }

    /// An item with only these fields.
    fn item(type_: i32, fields: Vec<(i32, LootFieldValue)>) -> LootDef {
        LootDef {
            id: 0,
            name: String::new(),
            title: Vec::new(),
            description: Vec::new(),
            type_,
            sub_type: 0,
            cost: 0.0,
            img: 0,
            alt_img: 0,
            texture: String::new(),
            fields: fields
                .into_iter()
                .map(|(id, value)| LootField {
                    id,
                    data_type: 0,
                    value,
                })
                .collect(),
            flags: Vec::new(),
            token_loot: String::new(),
            token_cost: 0,
        }
    }

    #[test]
    fn items_share_fields_of_the_same_type_and_kind_of_value() {
        let number = || LootFieldValue::Float(1.0);
        let text = || LootFieldValue::String("iron".into());
        let armor = item(0, vec![(0, number()), (2, number())]);
        let weapon = item(1, vec![(0, number()), (2, text()), (17, number())]);
        assert_eq!(shared_field_ids(&[&weapon, &weapon]), [0, 2]);
        assert!(shared_field_ids(&[&armor, &weapon]).is_empty());
        assert!(shared_field_ids(&[&weapon, &weapon, &armor]).is_empty());
        assert!(shared_field_ids(&[]).is_empty());

        // This armor became a weapon, but kept its fields because auto-fill is off.
        let converted = LootDef { type_: 1, ..armor };
        assert_eq!(shared_field_ids(&[&converted, &weapon]), [0]);
        assert_eq!(shared_field_ids(&[&weapon, &converted]), [0]);
        // A field that one of them does not have is not shared either.
        let empty = item(1, Vec::new());
        assert!(shared_field_ids(&[&weapon, &empty]).is_empty());
    }

    #[test]
    fn a_field_without_a_dropdown_is_still_listed() {
        for type_ in 0..=8 {
            assert_eq!(field_group(type_, 63), FieldGroup::Fields, "type {type_}");
        }
        for type_ in [0, 1, 2, 6] {
            let listed = names(type_, FieldGroup::Fields);
            assert!(
                listed.iter().all(|name| *name == "Unknown Field"),
                "type {type_}: {listed:?}"
            );
        }
    }
}
