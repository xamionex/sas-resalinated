use crate::app::ResalinatedApp;
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::dialog::DialogNode;
use std::collections::HashMap;

/// A store script entry: "item" or "flag:item".
fn parse_entry(entry: &str) -> (String, String) {
    if let Some((flag, item)) = entry.split_once(':') {
        (flag.to_string(), item.to_string())
    } else {
        (String::new(), entry.to_string())
    }
}

/// Split a store script into its entries (the game separates them with \r\n).
fn split_script(script: &str) -> Vec<String> {
    script
        .split('\n')
        .map(|l| l.trim_end_matches('\r').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Rejoin entries into a store script.
fn join_script(entries: &[(String, String)]) -> String {
    entries
        .iter()
        .map(|(flag, item)| {
            if flag.is_empty() {
                item.clone()
            } else {
                format!("{}:{}", flag, item)
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Command scripts (sell/salvage/split/reroll) are not item lists.
fn is_command_script(script: &str) -> bool {
    let first = script.lines().next().unwrap_or("").trim();
    matches!(first, "sell" | "salvage" | "split" | "reroll")
}

fn is_shop_node(node: &DialogNode) -> bool {
    !node.store_script.is_empty() && !is_command_script(&node.store_script)
}

enum ShopAction {
    AddItem {
        npc: usize,
        node: usize,
        item: String,
    },
    RemoveEntry {
        npc: usize,
        node: usize,
        entry: usize,
    },
    MoveEntry {
        npc: usize,
        node: usize,
        entry: usize,
        delta: i32,
    },
    SetFlag {
        npc: usize,
        node: usize,
        entry: usize,
        flag: String,
    },
    ResetNode {
        npc: usize,
        node: usize,
    },
    SetCost {
        item: String,
        cost: f32,
    },
    SetTokenCost {
        item: String,
        token_cost: i32,
    },
    SetTokenLoot {
        item: String,
        token_loot: String,
    },
    RemoveItemEverywhere {
        item: String,
    },
    MoveItemEverywhere {
        item: String,
        delta: i32,
    },
    AddItemEverywhere {
        item: String,
    },
    SetFlagsEverywhere {
        item: String,
        flag: String,
    },
    ResetItemEverywhere {
        item: String,
    },
}

/// Put one item of a shop list back to how the game has it, at its old place when it was removed.
fn reset_item(script: &str, vanilla: &str, item: &str) -> String {
    let parse = |text: &str| -> Vec<(String, String)> {
        split_script(text).iter().map(|line| parse_entry(line)).collect()
    };
    let mut entries = parse(script);
    let original = parse(vanilla)
        .into_iter()
        .enumerate()
        .find(|(_, entry)| entry.1 == item);
    match (entries.iter().position(|entry| entry.1 == item), original) {
        (Some(at), Some((_, entry))) => entries[at] = entry,
        (None, Some((at, entry))) => entries.insert(at.min(entries.len()), entry),
        (Some(_), None) => entries.retain(|entry| entry.1 != item),
        (None, None) => return script.to_string(),
    }
    join_script(&entries)
}

fn apply_actions(app: &mut ResalinatedApp, mut actions: Vec<ShopAction>) {
    // Entries are addressed by position, so several removals have to run from the last one up.
    actions.sort_by_key(|action| match action {
        ShopAction::RemoveEntry { entry, .. } => std::cmp::Reverse(*entry),
        _ => std::cmp::Reverse(usize::MAX),
    });
    let Some(dialog) = app.working_dialog.as_mut() else {
        return;
    };
    for action in actions {
        match action {
            ShopAction::AddItem { npc, node, item } => {
                if let Some(n) = dialog.npcs.get_mut(npc) {
                    if let Some(nd) = n.nodes.get_mut(node) {
                        let mut lines = split_script(&nd.store_script);
                        if !lines.contains(&item) {
                            lines.push(item);
                            let entries: Vec<(String, String)> =
                                lines.iter().map(|l| parse_entry(l)).collect();
                            nd.store_script = join_script(&entries);
                        }
                    }
                }
            }
            ShopAction::RemoveEntry { npc, node, entry } => {
                if let Some(n) = dialog.npcs.get_mut(npc) {
                    if let Some(nd) = n.nodes.get_mut(node) {
                        let mut entries: Vec<(String, String)> = split_script(&nd.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .collect();
                        if entry < entries.len() {
                            entries.remove(entry);
                            nd.store_script = join_script(&entries);
                        }
                    }
                }
            }
            ShopAction::MoveEntry {
                npc,
                node,
                entry,
                delta,
            } => {
                if let Some(n) = dialog.npcs.get_mut(npc) {
                    if let Some(nd) = n.nodes.get_mut(node) {
                        let mut entries: Vec<(String, String)> = split_script(&nd.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .collect();
                        let new_idx = entry as i32 + delta;
                        if new_idx >= 0 && new_idx < entries.len() as i32 {
                            let e = entries.remove(entry);
                            entries.insert(new_idx as usize, e);
                            nd.store_script = join_script(&entries);
                        }
                    }
                }
            }
            ShopAction::SetFlag {
                npc,
                node,
                entry,
                flag,
            } => {
                if let Some(n) = dialog.npcs.get_mut(npc) {
                    if let Some(nd) = n.nodes.get_mut(node) {
                        let mut entries: Vec<(String, String)> = split_script(&nd.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .collect();
                        if entry < entries.len() {
                            entries[entry].0 = flag;
                            nd.store_script = join_script(&entries);
                        }
                    }
                }
            }
            ShopAction::ResetNode { npc, node } => {
                if let Some(n) = dialog.npcs.get_mut(npc) {
                    if let Some(nd) = n.nodes.get_mut(node) {
                        if let Some(v) = app
                            .vanilla_dialog
                            .as_ref()
                            .and_then(|d| d.find_npc(&n.name))
                        {
                            if let Some(vn) = v.nodes.iter().find(|vn| vn.name == nd.name) {
                                nd.store_script = vn.store_script.clone();
                            }
                        }
                    }
                }
            }
            ShopAction::SetCost { item, cost } => {
                if let Some(cat) = app.working_catalog.as_mut() {
                    if let Some(def) = cat.loot_defs.iter_mut().find(|d| d.name == item) {
                        def.cost = cost;
                    }
                }
            }
            ShopAction::SetTokenCost { item, token_cost } => {
                if let Some(cat) = app.working_catalog.as_mut() {
                    if let Some(def) = cat.loot_defs.iter_mut().find(|d| d.name == item) {
                        def.token_cost = token_cost;
                    }
                }
            }
            ShopAction::SetTokenLoot { item, token_loot } => {
                if let Some(cat) = app.working_catalog.as_mut() {
                    if let Some(def) = cat.loot_defs.iter_mut().find(|d| d.name == item) {
                        def.token_loot = token_loot;
                    }
                }
            }
            ShopAction::AddItemEverywhere { item } => {
                app.shop_additions.entry(item).or_default();
            }
            ShopAction::SetFlagsEverywhere { item, flag } => {
                if flag.is_empty() {
                    app.shop_additions.remove(&item);
                } else {
                    app.shop_additions.insert(item.clone(), flag.clone());
                }
                for npc in &mut dialog.npcs {
                    for node in &mut npc.nodes {
                        let entries: Vec<(String, String)> = split_script(&node.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .map(|(entry_flag, entry_item)| {
                                if entry_item == item {
                                    (flag.clone(), entry_item)
                                } else {
                                    (entry_flag, entry_item)
                                }
                            })
                            .collect();
                        node.store_script = join_script(&entries);
                    }
                }
            }
            ShopAction::ResetItemEverywhere { item } => {
                app.shop_additions.remove(&item);
                for npc in &mut dialog.npcs {
                    let Some(vanilla) = app
                        .vanilla_dialog
                        .as_ref()
                        .and_then(|dialog| dialog.find_npc(&npc.name))
                    else {
                        continue;
                    };
                    for node in npc.nodes.iter_mut().filter(|node| is_shop_node(node)) {
                        if let Some(original) = vanilla.nodes.iter().find(|other| other.name == node.name) {
                            node.store_script = reset_item(&node.store_script, &original.store_script, &item);
                        }
                    }
                }
            }
            ShopAction::RemoveItemEverywhere { item } => {
                app.shop_additions.remove(&item);
                for npc in &mut dialog.npcs {
                    for node in &mut npc.nodes {
                        let entries: Vec<(String, String)> = split_script(&node.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .collect();
                        let filtered: Vec<(String, String)> = entries
                            .into_iter()
                            .filter(|(_, entry_item)| entry_item != &item)
                            .collect();
                        if filtered.len() != split_script(&node.store_script).len() {
                            node.store_script = join_script(&filtered);
                        }
                    }
                }
            }
            ShopAction::MoveItemEverywhere { item, delta } => {
                for npc in &mut dialog.npcs {
                    for node in &mut npc.nodes {
                        let mut entries: Vec<(String, String)> = split_script(&node.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .collect();
                        let Some(index) = entries
                            .iter()
                            .position(|(_, entry_item)| entry_item == &item)
                        else {
                            continue;
                        };
                        let target = index as i32 + delta;
                        if target >= 0 && (target as usize) < entries.len() {
                            let entry = entries.remove(index);
                            entries.insert(target as usize, entry);
                            node.store_script = join_script(&entries);
                        }
                    }
                }
            }
        }
    }
}

/// Draw one item in a grid cell: icon button + name + optional price line.
/// Returns the button response (clicked state is read by the caller).
fn draw_item_cell(
    ui: &mut Ui,
    app: &ResalinatedApp,
    name: &str,
    display: &str,
    cost: f32,
    token_cost: i32,
    icon_size: f32,
    selected: bool,
) -> egui::Response {
    let def = app
        .working_catalog
        .as_ref()
        .and_then(|c| c.by_name.get(name).map(|&i| &c.loot_defs[i]));
    let response = crate::tabs::items::draw_image_button(
        ui,
        app.item_atlas.as_ref(),
        def,
        icon_size,
        &app.image_editor,
    );
    ui.set_max_width(response.rect.width());
    crate::tabs::monster_grid::wrapped_label(ui, display, app.config.grid_font_size, selected);
    let cost_text = if token_cost > 0 {
        format!("{token_cost}")
    } else {
        format!("{cost:.0}")
    };
    let token_img = if token_cost > 0 {
        def.and_then(|def| {
            app.working_catalog.as_ref().and_then(|catalog| {
                catalog
                    .by_name
                    .get(&def.token_loot)
                    .map(|&index| catalog.loot_defs[index].img)
            })
        })
    } else {
        Some(233)
    };
    let icon = app.item_atlas.as_ref().and_then(|atlas| {
        token_img
            .and_then(|img| atlas.icon_uv_for_img(img))
            .map(|uv| (atlas.texture.id(), uv))
    });
    crate::tabs::multisel::paint_badge(
        ui,
        response.rect,
        &cost_text,
        0,
        egui::Color32::WHITE,
        icon,
    );
    response
}

fn token_names(item_info: &HashMap<String, (String, f32, i32, i32, i32)>) -> Vec<String> {
    let mut names: Vec<String> = item_info.keys().cloned().collect();
    names.sort();
    names
}

/// Internal names of every item of the open catalog.
pub(crate) fn item_names(app: &ResalinatedApp) -> Vec<String> {
    let mut names: Vec<String> = app
        .working_catalog
        .iter()
        .flat_map(|catalog| catalog.loot_defs.iter().map(|def| def.name.clone()))
        .collect();
    names.sort();
    names
}

/// Every item added to the crafting menus, in one place.
fn show_craft_additions(ui: &mut Ui, app: &mut ResalinatedApp) {
    let title = format!("Crafting menu additions ({})", app.craft_additions.len());
    egui::CollapsingHeader::new(title)
        .id_salt("sas2_craft_additions")
        .show(ui, |ui| {
            if app.craft_additions.is_empty() {
                ui.label("Add items under Craft / Equipment menu on the Items tab.");
                return;
            }
            let known = item_names(app);
            let mut items: Vec<String> = app.craft_additions.keys().cloned().collect();
            items.sort();
            for item in items {
                ui.horizontal(|ui| {
                    ui.label(&item);
                    ui.label("from");
                    if let Some(material) = app.craft_additions.get_mut(&item) {
                        ui.push_id(&item, |ui| {
                            crate::tabs::upgrade_materials::name_field(
                                ui, material, &known, "own recipe",
                            );
                        });
                    }
                    if ui.button("Remove").clicked() {
                        app.craft_additions.remove(&item);
                    }
                });
            }
        });
}

/// Editor for the All Shops selection. It mirrors the individual shop sidebar, but every edit
/// applies to every shop the item appears in.
fn show_all_shops_editor(
    ui: &mut Ui,
    app: &mut ResalinatedApp,
    actions: &mut Vec<ShopAction>,
    item_info: &HashMap<String, (String, f32, i32, i32, i32)>,
    item_desc: &HashMap<String, String>,
) {
    ui.heading("Selected Item");
    let Some(name) = app.shop_all_selected.clone() else {
        ui.label("Click an item to edit it.");
        return;
    };
    let Some((display, cost, token_cost, _, _)) = item_info.get(&name) else {
        ui.label("Invalid selection.");
        return;
    };
    ui.label(egui::RichText::new(display).strong());
    if let Some(description) = item_desc
        .get(&name)
        .filter(|description| !description.is_empty())
    {
        ui.add(egui::Label::new(egui::RichText::new(description).weak()).wrap());
    }
    ui.label(format!("Name: {}", name));
    ui.separator();

    let mut flags: Vec<String> = Vec::new();
    if let Some(flag) = app.shop_additions.get(&name) {
        flags.push(flag.clone());
    }
    if let Some(dialog) = app.working_dialog.as_ref() {
        for npc in &dialog.npcs {
            for node in &npc.nodes {
                for (flag, item) in split_script(&node.store_script)
                    .iter()
                    .map(|line| parse_entry(line))
                {
                    if item == name {
                        flags.push(flag);
                    }
                }
            }
        }
    }
    let common_flag = flags
        .first()
        .cloned()
        .filter(|flag| flags.iter().all(|other| other == flag));
    let mut flag = common_flag.clone().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Flag:");
        if common_flag.is_none() {
            ui.label("...");
        }
    });
    if ui
        .text_edit_singleline(&mut flag)
        .on_hover_text("Optional flag required to see this item (empty = always for sale)")
        .changed()
    {
        actions.push(ShopAction::SetFlagsEverywhere {
            item: name.clone(),
            flag: flag.clone(),
        });
    }
    if common_flag.is_some() && ui.button("Reset flag").clicked() {
        actions.push(ShopAction::SetFlagsEverywhere {
            item: name.clone(),
            flag: String::new(),
        });
    }

    let vanilla = app
        .vanilla_catalog
        .as_ref()
        .and_then(|vc| vc.by_name.get(&name).map(|&i| &vc.loot_defs[i]));
    let cost_changed = vanilla
        .map(|v| (v.cost - *cost).abs() > 0.001)
        .unwrap_or(true);
    ui.horizontal(|ui| {
        if cost_changed {
            ui.colored_label(CHANGED_COLOR, "Cost (silver):");
        } else {
            ui.label("Cost (silver):");
        }
        let mut new_cost = *cost;
        if ui
            .add(egui::DragValue::new(&mut new_cost).speed(1.0))
            .changed()
        {
            actions.push(ShopAction::SetCost {
                item: name.clone(),
                cost: new_cost,
            });
        }
        if cost_changed
            && let Some(v) = vanilla
            && ui.button("Reset").clicked()
        {
            actions.push(ShopAction::SetCost {
                item: name.clone(),
                cost: v.cost,
            });
        }
    });
    let token_changed = vanilla.map(|v| v.token_cost != *token_cost).unwrap_or(true);
    ui.horizontal(|ui| {
        if token_changed {
            ui.colored_label(CHANGED_COLOR, "Token cost:");
        } else {
            ui.label("Token cost:");
        }
        let mut new_token = *token_cost;
        if ui.add(egui::DragValue::new(&mut new_token)).changed() {
            actions.push(ShopAction::SetTokenCost {
                item: name.clone(),
                token_cost: new_token,
            });
        }
        if token_changed
            && let Some(v) = vanilla
            && ui.button("Reset").clicked()
        {
            actions.push(ShopAction::SetTokenCost {
                item: name.clone(),
                token_cost: v.token_cost,
            });
        }
    });
    let current_token_loot = app
        .working_catalog
        .as_ref()
        .and_then(|catalog| {
            catalog
                .by_name
                .get(&name)
                .map(|&index| catalog.loot_defs[index].token_loot.clone())
        })
        .unwrap_or_default();
    let vanilla_token_loot = app.vanilla_catalog.as_ref().and_then(|catalog| {
        catalog
            .by_name
            .get(&name)
            .map(|&index| catalog.loot_defs[index].token_loot.clone())
    });
    let token_loot_changed = vanilla_token_loot
        .as_ref()
        .map(|vanilla| vanilla != &current_token_loot)
        .unwrap_or(true);
    ui.horizontal(|ui| {
        if token_loot_changed {
            ui.colored_label(CHANGED_COLOR, "Token Type:");
        } else {
            ui.label("Token Type:");
        }
        let mut token_loot = current_token_loot.clone();
        crate::tabs::upgrade_materials::name_field(ui, &mut token_loot, &token_names(item_info), "item name");
        if token_loot != current_token_loot {
            actions.push(ShopAction::SetTokenLoot {
                item: name.clone(),
                token_loot,
            });
        }
        if let Some(vanilla) = &vanilla_token_loot
            && token_loot_changed
            && ui.button("Reset").clicked()
        {
            actions.push(ShopAction::SetTokenLoot {
                item: name.clone(),
                token_loot: vanilla.clone(),
            });
        }
    });
    ui.label(egui::RichText::new(
        "Cost changes apply to the item everywhere (same as the Items tab).",
    ));

    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Up").clicked() {
            actions.push(ShopAction::MoveItemEverywhere {
                item: name.clone(),
                delta: -1,
            });
        }
        if ui.button("Down").clicked() {
            actions.push(ShopAction::MoveItemEverywhere {
                item: name.clone(),
                delta: 1,
            });
        }
        if ui
            .button("Remove")
            .on_hover_text("Remove this item from every shop")
            .clicked()
        {
            actions.push(ShopAction::RemoveItemEverywhere { item: name.clone() });
            app.shop_all_selected = None;
        }
        if ui
            .button("Reset in all shops")
            .on_hover_text("Restore the flag and place of this item in every shop from the game data.\nShops that do not sell it in the game lose it.")
            .clicked()
        {
            actions.push(ShopAction::ResetItemEverywhere { item: name.clone() });
        }
    });
}

/// Render a searchable item grid (like the Items tab) with selectable cells.
/// Items are grouped by type-subtype category, exactly like the Items tab.
/// Selection is handled by the shared gesture helper (click / ctrl+click / shift+click / box).
/// `is_modified` decides whether an item counts as "modified" for the filter.
fn item_grid_selectable(
    ui: &mut Ui,
    app: &mut ResalinatedApp,
    search: &mut String,
    items: &[(String, String, f32, i32, i32, i32)],
    icon_size: f32,
    selected: &Option<String>,
    show_only_modified: bool,
    is_modified: impl Fn(&ResalinatedApp, &str) -> bool,
    counts: Option<&HashMap<String, usize>>,
) {
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.text_edit_singleline(search);
        ui.checkbox(&mut app.shop_show_only_modified, "Show only modified");
        crate::tabs::multisel::mouse_help_button(ui, &[]);
    });
    let filter = search.to_lowercase();
    let filtered: Vec<&(String, String, f32, i32, i32, i32)> = items
        .iter()
        .filter(|(name, display, _, _, _, _)| {
            if show_only_modified && !is_modified(app, name) {
                return false;
            }
            filter.is_empty()
                || name.to_lowercase().contains(&filter)
                || display.to_lowercase().contains(&filter)
        })
        .collect();

    // Group by type-subtype category, like the Items tab.
    let mut grouped: std::collections::BTreeMap<
        String,
        Vec<&(String, String, f32, i32, i32, i32)>,
    > = std::collections::BTreeMap::new();
    for item in filtered {
        let cat = format!(
            "{} - {}",
            sas_parser::loot_names::get_type_name(item.4),
            sas_parser::loot_names::get_subtype_name(item.4, item.5)
        );
        grouped.entry(cat).or_default().push(item);
    }

    // Selection gesture state (click / ctrl+click / shift+click / shift+drag box).
    let mut gsel = std::mem::take(&mut app.shop_all_grid_sel);
    gsel.begin(ui);

    // Full display order (all filtered items, not just visible ones) so shift+click ranges work across scrolled-out items.
    gsel.display_order.clear();
    for (_, entries) in &grouped {
        for (name, _, _, _, _, _) in entries {
            gsel.display_order.push(name.clone());
        }
    }

    egui::ScrollArea::both()
        .scroll_source(crate::tabs::multisel::grid_scroll_source(ui))
        .auto_shrink([false; 2])
        .show_viewport(ui, |ui, viewport| {
            // Only items whose x-range intersects the visible viewport are laid out each frame.
            // Culled items still advance the grid cursor via allocate_space with the exact cell size, so positions, row heights and the scrollbar stay exact while the widget count stays proportional to the viewport.
            let label_h = ui.fonts_mut(|f| {
                f.row_height(&egui::FontId::proportional(app.config.grid_font_size))
            });
            let spacing_y = ui.spacing().item_spacing.y;
            let pad_x = 2.0 * ui.spacing().button_padding.x;
            let pad_y = 2.0 * ui.spacing().button_padding.y;
            let overscan = 3.0 * (icon_size + pad_x);
            let vp_min = viewport.min.x - overscan;
            let vp_max = viewport.max.x + overscan;

            for (cat, entries) in grouped {
                ui.style_mut().interaction.selectable_labels = false;
                ui.label(
                    egui::RichText::new(&cat)
                        .strong()
                        .size(app.config.category_font_size),
                );
                egui::Grid::new(("shop_item_grid", cat))
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        let mut x = 0.0f32;
                        for (name, display, cost, token_cost, _, _) in entries {
                            let font = egui::FontId::proportional(app.config.grid_font_size);
                            let word_count = ui
                                .fonts_mut(|fonts| {
                                    fonts
                                        .layout(
                                            display.clone(),
                                            font,
                                            egui::Color32::WHITE,
                                            icon_size + pad_x,
                                        )
                                        .rows
                                        .len()
                                })
                                .max(1);
                            // Every tile draws a button-sized frame, including the no-icon placeholder.
                            let item_w = icon_size + pad_x;
                            let item_h =
                                icon_size + pad_y + word_count as f32 * (label_h + spacing_y);
                            let start = x;
                            let end = x + item_w;
                            x = end + 8.0;
                            if end < vp_min || start > vp_max {
                                ui.allocate_space(egui::vec2(item_w, item_h));
                                continue;
                            }

                            ui.vertical(|ui| {
                                let is_sel = selected.as_deref() == Some(name.as_str())
                                    || app.shop_all_selected_multi.contains(name.as_str())
                                    || gsel.is_box_hit(name);
                                let response = draw_item_cell(
                                    ui,
                                    app,
                                    name,
                                    display,
                                    *cost,
                                    *token_cost,
                                    icon_size,
                                    is_sel,
                                );
                                if let Some(count) = counts.and_then(|counts| counts.get(name)) {
                                    crate::tabs::multisel::paint_badge(
                                        ui,
                                        response.rect,
                                        &format!("{count}"),
                                        3,
                                        egui::Color32::WHITE,
                                        None,
                                    );
                                }
                                crate::tabs::multisel::paint_sel_outline(ui, response.rect, is_sel);
                                gsel.cell(response.rect, name.clone());
                            });
                        }
                    });
                ui.add_space(8.0);
            }

            gsel.update_target();
            gsel.paint(ui);
            gsel.end(
                ui,
                &mut app.shop_all_selected_multi,
                &mut app.shop_all_selected,
            );
            app.shop_all_grid_sel = gsel;
        });
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    // Load the custom-icon atlas so custom item icons render in the grids.
    if let Some(gp) = app.game_path.clone() {
        let game = app.active_game.unwrap_or(sas_parser::Game::Sas2);
        let base_dir = crate::assets::working_root_for(game);
        app.image_editor
            .ensure_loaded(ui.ctx(), &gp, game, &base_dir);
    }

    let Some(dialog) = app.working_dialog.as_ref() else {
        ui.heading("Shop");
        crate::tabs::utils::not_loaded(ui, "No dialog catalog loaded.");
        return;
    };
    let Some(cat) = app.working_catalog.as_ref() else {
        ui.heading("Shop");
        crate::tabs::utils::not_loaded(ui, "No catalog loaded.");
        return;
    };

    // Item lookup: name -> (display, cost, token_cost, type, subtype).
    // Owned so the catalog borrow is released before any mutable app access.
    let mut item_info: HashMap<String, (String, f32, i32, i32, i32)> = HashMap::new();
    let mut item_desc: HashMap<String, String> = HashMap::new();
    let mut all_items: Vec<(String, String, f32, i32, i32, i32)> = Vec::new();
    for d in &cat.loot_defs {
        let display = d
            .title
            .first()
            .filter(|t| !t.is_empty())
            .cloned()
            .unwrap_or_else(|| d.name.clone());
        item_info.insert(
            d.name.clone(),
            (display.clone(), d.cost, d.token_cost, d.type_, d.sub_type),
        );
        item_desc.insert(
            d.name.clone(),
            d.description.first().cloned().unwrap_or_default(),
        );
        all_items.push((
            d.name.clone(),
            display,
            d.cost,
            d.token_cost,
            d.type_,
            d.sub_type,
        ));
    }
    all_items.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));

    // Merchants: NPCs with at least one shop node, with their total item count.
    let merchants: Vec<(usize, String, usize)> = dialog
        .npcs
        .iter()
        .enumerate()
        .filter_map(|(i, npc)| {
            let count: usize = npc
                .nodes
                .iter()
                .filter(|n| is_shop_node(n))
                .map(|n| split_script(&n.store_script).len())
                .sum();
            if count > 0 {
                Some((i, npc.name.clone(), count))
            } else {
                None
            }
        })
        .collect();

    // Location label for a merchant: "map (x, y)" when the game places it.
    let location_of =
        |locations: &HashMap<String, (String, f32, f32)>, name: &str| -> Option<String> {
            locations
                .get(name)
                .map(|(map, x, y)| format!("{} ({:.0}, {:.0})", map, x, y))
        };

    // Track the previously viewed merchant so the shelf gesture anchor can be reset when switching shops (range anchors are per-merchant).
    let prev_npc = app.shop_last_npc;
    app.shop_last_npc = if app.shop_all_shops {
        None
    } else {
        app.shop_selected_npc
    };
    if prev_npc != app.shop_last_npc {
        app.shop_shelf_grid_sel.anchor = None;
        app.shop_shelf_grid_sel.reset_gesture();
    }

    // Heading with the merchant picker inlined; the picker wraps to multiple lines so it never runs off-screen.
    ui.horizontal(|ui| {
        ui.heading("Shop");
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(app.shop_all_shops, "All Shops")
                .clicked()
            {
                app.shop_all_shops = true;
                app.shop_selected_npc = None;
                app.shop_selected_entry = None;
            }
            let filter = app.shop_merchant_search.to_lowercase();
            for (i, name, _count) in &merchants {
                if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                    continue;
                }
                if ui
                    .selectable_label(
                        !app.shop_all_shops && app.shop_selected_npc == Some(*i),
                        name,
                    )
                    .clicked()
                {
                    app.shop_selected_npc = Some(*i);
                    app.shop_all_shops = false;
                    app.shop_selected_entry = None;
                }
            }
            ui.label("Search:");
            ui.text_edit_singleline(&mut app.shop_merchant_search);
        });
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "Edit each merchant's inventory (the store script in their dialog). \
                Buy price comes from the item's Cost field; currency is silver, or tokens when the item has a token cost. \
                An optional flag gates an entry behind progression (flag:item).",
            )
            ,
        )
        .wrap(),
    );
    ui.separator();

    let mut actions: Vec<ShopAction> = Vec::new();
    let mut picker_target: Option<(usize, usize)> = None;

    egui::CentralPanel::default()
        .frame(egui::Frame::central_panel(&ui.style()).inner_margin(2.0))
        .show(ui, |ui| {
        if app.shop_all_shops {
            // Items present in any shop: the global additions plus every merchant line.
            let mut in_any_shop: std::collections::HashSet<String> =
                app.shop_additions.keys().cloned().collect();
            if let Some(dialog) = app.working_dialog.as_ref() {
                for npc in &dialog.npcs {
                    for node in &npc.nodes {
                        if !is_shop_node(node) {
                            continue;
                        }
                        for (_, item) in split_script(&node.store_script)
                            .iter()
                            .map(|line| parse_entry(line))
                        {
                            in_any_shop.insert(item);
                        }
                    }
                }
            }
            let shop_items: Vec<(String, String, f32, i32, i32, i32)> = all_items
                .iter()
                .filter(|(name, _, _, _, _, _)| in_any_shop.contains(name))
                .cloned()
                .collect();

        ui.heading("All Shops");
            show_craft_additions(ui, app);
            ui.label(
                egui::RichText::new(
                    "Items selected here are appended to every merchant's buy menu. \
                    An optional flag gates the item behind progression.",
                )
                ,
            );
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.text_edit_singleline(&mut app.shop_all_search);
                ui.checkbox(&mut app.shop_show_only_modified, "Show only modified");
                crate::tabs::multisel::mouse_help_button(ui, &[]);
                crate::tabs::multisel::indicators_help_button(ui);
                if ui
                    .button("Add item")
                    .on_hover_text("Add this item to every shop")
                    .clicked()
                {
                    app.shop_picker_open = true;
                    app.shop_picker_target = None;
                    app.shop_picker_search.clear();
                    app.shop_picker_focus = true;
                }
            });
            ui.separator();

            // Right panel: the same editor as an individual shop, applied everywhere.
            let all_edit = egui::Panel::right("shop_all_edit")
                .resizable(true)
                .default_size(300.0)
                .min_size(220.0)
                .max_size(ui.available_width() * 0.5)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    show_all_shops_editor(
                        ui,
                        app,
                        &mut actions,
                        &item_info,
                        &item_desc,
                    );
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(2.0))
                .show(ui, |ui| {
                    let selected = app.shop_all_selected.clone();
                    let show_only = app.shop_show_only_modified;
                    let mut search = app.shop_all_search.clone();
                    let mut counts: HashMap<String, usize> = HashMap::new();
                    if let Some(dialog) = app.working_dialog.as_ref() {
                        for npc in &dialog.npcs {
                            for node in &npc.nodes {
                                if !is_shop_node(node) {
                                    continue;
                                }
                                for (_, item) in split_script(&node.store_script)
                                    .iter()
                                    .map(|line| parse_entry(line))
                                {
                                    *counts.entry(item).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                    for name in app.shop_additions.keys() {
                        counts.entry(name.clone()).or_insert(0);
                    }
                    item_grid_selectable(
                        ui,
                        app,
                        &mut search,
                        &shop_items,
                        app.config.item_icon_size,
                        &selected,
                        show_only,
                        |app, name| app.shop_additions.contains_key(name),
                        Some(&counts),
                    );
                    app.shop_all_search = search;
                });
            let _ = all_edit;
            return;
        }


        let Some(npc_idx) = app.shop_selected_npc else {
            ui.label("Select a merchant to edit their inventory.");
            return;
        };
        let Some(dialog) = app.working_dialog.as_ref() else {
            return;
        };
        let Some(npc) = dialog.npcs.get(npc_idx) else {
            ui.label("Invalid selection.");
            return;
        };
        let npc_name = npc.name.clone();
        // Owned copy of the NPC so the panel closures don't borrow `app`.
        let npc_owned = npc.clone();
        // Owned vanilla store scripts for this NPC (for the "modified" filter).
        let vanilla_scripts: Vec<Vec<(String, String)>> = app
            .vanilla_dialog
            .as_ref()
            .and_then(|d| d.find_npc(&npc_name))
            .map(|v| {
                v.nodes
                    .iter()
                    .map(|n| {
                        split_script(&n.store_script)
                            .iter()
                            .map(|l| parse_entry(l))
                            .collect()
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Right panel: edit the selected shelf entry (like the Items tab's details panel).
        let edit_panel = egui::Panel::right("shop_entry_edit")
            .resizable(true)
            .default_size(300.0)
            .min_size(220.0)
            .max_size(ui.available_width() * 0.5)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());

                // Multi-selection: remove every selected entry from this merchant.
                let multi_entries: Vec<(usize, usize)> = app
                    .shop_selected_entries_multi
                    .get(&npc_idx)
                    .map(|s| s.iter().copied().collect())
                    .unwrap_or_default();
                if multi_entries.len() > 1 {
                    ui.heading("Edit Selected Entries");
                    ui.label(format!("{} entries selected", multi_entries.len()));
                    ui.add_space(4.0);

                    // Cost / Token cost apply to every selected entry's item.
                    // Seed the fields from the first selected entry.
                    let first_item = multi_entries
                        .first()
                        .and_then(|(n, e)| {
                            npc_owned
                                .nodes
                                .get(*n)
                                .and_then(|nd| {
                                    split_script(&nd.store_script)
                                        .get(*e)
                                        .map(|l| parse_entry(l).1)
                                })
                        })
                        .unwrap_or_default();
                    let first_cost = item_info
                        .get(&first_item)
                        .map(|(_, c, _, _, _)| *c)
                        .unwrap_or(0.0);
                    let first_token = item_info
                        .get(&first_item)
                        .map(|(_, _, tc, _, _)| *tc)
                        .unwrap_or(0);

                    let mut cost = first_cost;
                    let mut token_cost = first_token;
                    let cost_changed = ui
                        .horizontal(|ui| {
                            ui.label("Cost (silver):");
                            ui.add(egui::DragValue::new(&mut cost).speed(1.0)).changed()
                        })
                        .inner;
                    let token_changed = ui
                        .horizontal(|ui| {
                            ui.label("Token cost:");
                            ui.add(egui::DragValue::new(&mut token_cost)).changed()
                        })
                        .inner;
                    if cost_changed || token_changed {
                        // Collect the unique item names among the selected entries.
                        let mut items: Vec<String> = Vec::new();
                        for (n, e) in &multi_entries {
                            if let Some(nd) = npc_owned.nodes.get(*n) {
                                if let Some(l) = split_script(&nd.store_script).get(*e) {
                                    let item = parse_entry(l).1;
                                    if !items.contains(&item) {
                                        items.push(item);
                                    }
                                }
                            }
                        }
                        for item in items {
                            if cost_changed {
                                actions.push(ShopAction::SetCost {
                                    item: item.clone(),
                                    cost,
                                });
                            }
                            if token_changed {
                                actions.push(ShopAction::SetTokenCost {
                                    item,
                                    token_cost,
                                });
                            }
                        }
                    }
                    ui.add_space(4.0);
                    if ui
                        .button("Remove all selected")
                        .on_hover_text("Remove the selected entries from this merchant")
                        .clicked()
                    {
                        for (n, e) in &multi_entries {
                            actions.push(ShopAction::RemoveEntry {
                                npc: npc_idx,
                                node: *n,
                                entry: *e,
                            });
                        }
                        if let Some(sel) = app.shop_selected_entries_multi.get_mut(&npc_idx) {
                            sel.clear();
                        }
                        app.shop_selected_entry = None;
                    }
                    ui.separator();
                    // Hide the single-entry editor while a multi-selection is active.
                    return;
                }

                ui.heading("Selected Item");
                let Some((sel_node, sel_entry)) = app.shop_selected_entry else {
                    ui.label("Click an item on the shelf to edit it.");
                    return;
                };
                let Some(node) = npc_owned.nodes.get(sel_node) else {
                    ui.label("Invalid selection.");
                    return;
                };
                if !is_shop_node(node) {
                    ui.label("Invalid selection.");
                    return;
                }
                let entries: Vec<(String, String)> =
                    split_script(&node.store_script).iter().map(|l| parse_entry(l)).collect();
                if sel_entry >= entries.len() {
                    ui.label("Invalid selection.");
                    return;
                }
                let (_, item) = &entries[sel_entry];
                let mut flag = entries[sel_entry].0.clone();
                let mut node_remove = false;
                let mut node_move: Option<i32> = None;

                match item_info.get(item) {
                    Some((display, cost, token_cost, _, _)) => {
                        ui.label(egui::RichText::new(display).strong());
                        if let Some(description) = item_desc
                            .get(item)
                            .filter(|description| !description.is_empty())
                        {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(description).weak(),
                                )
                                .wrap(),
                            );
                        }
                        ui.label(format!("Name: {}", item));
                        ui.separator();
                        // Vanilla cost for the modified indicator and reset.
                        let vanilla_c = app.vanilla_catalog.as_ref().and_then(|vc| {
                            vc.by_name.get(item).map(|&i| &vc.loot_defs[i])
                        });
                        let flag_changed = vanilla_scripts
                            .get(sel_node)
                            .and_then(|v| v.get(sel_entry))
                            .map(|(vf, _)| vf != &flag)
                            .unwrap_or(true);
                        ui.horizontal(|ui| {
                            if flag_changed {
                                ui.colored_label(CHANGED_COLOR, "Flag:");
                            } else {
                                ui.label("Flag:");
                            }
                            ui.text_edit_singleline(&mut flag).on_hover_text(
                                "Optional flag required to see this item (empty = always for sale)",
                            );
                            if flag_changed && ui.button("Reset").clicked() {
                                if let Some((vf, _)) = vanilla_scripts
                                    .get(sel_node)
                                    .and_then(|v| v.get(sel_entry))
                                {
                                    flag = vf.clone();
                                }
                            }
                        });
                        let cost_changed = vanilla_c
                            .map(|v| (v.cost - *cost).abs() > 0.001)
                            .unwrap_or(true);
                        ui.horizontal(|ui| {
                            if cost_changed {
                                ui.colored_label(CHANGED_COLOR, "Cost (silver):");
                            } else {
                                ui.label("Cost (silver):");
                            }
                            let mut new_cost = *cost;
                            if ui
                                .add(egui::DragValue::new(&mut new_cost).speed(1.0))
                                .changed()
                            {
                                actions.push(ShopAction::SetCost {
                                    item: item.clone(),
                                    cost: new_cost,
                                });
                            }
                            if cost_changed {
                                if let Some(v) = vanilla_c {
                                    if ui.button("Reset").clicked() {
                                        actions.push(ShopAction::SetCost {
                                            item: item.clone(),
                                            cost: v.cost,
                                        });
                                    }
                                }
                            }
                        });
                        let token_changed = vanilla_c
                            .map(|v| v.token_cost != *token_cost)
                            .unwrap_or(true);
                        ui.horizontal(|ui| {
                            if token_changed {
                                ui.colored_label(CHANGED_COLOR, "Token cost:");
                            } else {
                                ui.label("Token cost:");
                            }
                            let mut new_token = *token_cost;
                            if ui.add(egui::DragValue::new(&mut new_token)).changed() {
                                actions.push(ShopAction::SetTokenCost {
                                    item: item.clone(),
                                    token_cost: new_token,
                                });
                            }
                            if token_changed {
                                if let Some(v) = vanilla_c {
                                    if ui.button("Reset").clicked() {
                                        actions.push(ShopAction::SetTokenCost {
                                            item: item.clone(),
                                            token_cost: v.token_cost,
                                        });
                                    }
                                }
                            }
                        });
                        let current_token_loot = app
                            .working_catalog
                            .as_ref()
                            .and_then(|catalog| {
                                catalog
                                    .by_name
                                    .get(item)
                                    .map(|&index| catalog.loot_defs[index].token_loot.clone())
                            })
                            .unwrap_or_default();
                        let vanilla_token_loot = app
                            .vanilla_catalog
                            .as_ref()
                            .and_then(|catalog| {
                                catalog
                                    .by_name
                                    .get(item)
                                    .map(|&index| catalog.loot_defs[index].token_loot.clone())
                            });
                        let token_loot_changed = vanilla_token_loot
                            .as_ref()
                            .map(|vanilla| vanilla != &current_token_loot)
                            .unwrap_or(true);
                        ui.horizontal(|ui| {
                            if token_loot_changed {
                                ui.colored_label(CHANGED_COLOR, "Token Type:");
                            } else {
                                ui.label("Token Type:");
                            }
                            let mut token_loot = current_token_loot.clone();
                            crate::tabs::upgrade_materials::name_field(
                                ui,
                                &mut token_loot,
                                &token_names(&item_info),
                                "item name",
                            );
                            if token_loot != current_token_loot {
                                actions.push(ShopAction::SetTokenLoot {
                                    item: item.clone(),
                                    token_loot,
                                });
                            }
                            if let Some(vanilla) = &vanilla_token_loot
                                && token_loot_changed
                                && ui.button("Reset").clicked()
                            {
                                actions.push(ShopAction::SetTokenLoot {
                                    item: item.clone(),
                                    token_loot: vanilla.clone(),
                                });
                            }
                        });
                        ui.label(
                            egui::RichText::new(
                                "Cost changes apply to the item everywhere (same as the Items tab).",
                            )
                            ,
                        );
                    }
                    None => {
                        ui.label(format!("? {} (unknown item)", item));
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Up").clicked() {
                        node_move = Some(-1);
                    }
                    if ui.button("Down").clicked() {
                        node_move = Some(1);
                    }
                    if ui
                        .button("Remove")
                        .on_hover_text("Remove from this merchant")
                        .clicked()
                    {
                        node_remove = true;
                    }
                });
                if flag != entries[sel_entry].0 {
                    actions.push(ShopAction::SetFlag {
                        npc: npc_idx,
                        node: sel_node,
                        entry: sel_entry,
                        flag,
                    });
                }
                if node_remove {
                    actions.push(ShopAction::RemoveEntry {
                        npc: npc_idx,
                        node: sel_node,
                        entry: sel_entry,
                    });
                    app.shop_selected_entry = None;
                }
                if let Some(d) = node_move {
                    actions.push(ShopAction::MoveEntry {
                        npc: npc_idx,
                        node: sel_node,
                        entry: sel_entry,
                        delta: d,
                    });
                    if let Some((n, e)) = app.shop_selected_entry {
                        let new_e = e as i32 + d;
                        if new_e >= 0 {
                            app.shop_selected_entry = Some((n, new_e as usize));
                        }
                    }
                }
            });

        // Central: one flat shelf per merchant (all shop nodes merged).
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ui.style()).inner_margin(2.0))
            .show(ui, |ui| {
            // Flatten all shop nodes into (node_idx, entry_idx, flag, item).
            let mut flat: Vec<(usize, usize, String, String)> = Vec::new();
            for (node_idx, node) in npc_owned.nodes.iter().enumerate() {
                if !is_shop_node(node) {
                    continue;
                }
                for (e_idx, (flag, item)) in split_script(&node.store_script)
                    .iter()
                    .map(|l| parse_entry(l))
                    .enumerate()
                {
                    flat.push((node_idx, e_idx, flag, item));
                }
            }
            let mut node_add = false;
            let mut node_reset = false;

            let heading = match location_of(&app.merchant_locations, &npc_owned.name) {
                Some(loc) => format!("{} ({}) ({})", npc_owned.name, flat.len(), loc),
                None => format!("{} ({})", npc_owned.name, flat.len()),
            };
            ui.heading(heading);
            ui.horizontal(|ui| {
                if ui
                    .button("Add item")
                    .on_hover_text("Add an item (including custom ones) to this merchant")
                    .clicked()
                {
                    node_add = true;
                }
                if ui
                    .button("Reset to vanilla")
                    .on_hover_text("Restore the vanilla shop list for this merchant")
                    .clicked()
                {
                    node_reset = true;
                }
                let multi_count = app
                    .shop_selected_entries_multi
                    .get(&npc_idx)
                    .map_or(0, |s| s.len());
                if multi_count > 1
                    && ui
                        .button(format!("Remove selected ({})", multi_count))
                        .on_hover_text("Remove the selected entries from this merchant")
                        .clicked()
                {
                    if let Some(sel) = app.shop_selected_entries_multi.get_mut(&npc_idx) {
                        for (n, e) in sel.iter() {
                            actions.push(ShopAction::RemoveEntry {
                                npc: npc_idx,
                                node: *n,
                                entry: *e,
                            });
                        }
                        sel.clear();
                    }
                    app.shop_selected_entry = None;
                }
                ui.checkbox(&mut app.shop_show_only_modified, "Show only modified");
                crate::tabs::multisel::mouse_help_button(ui, &[]);
            });

            // "Modified" = the entry differs from the vanilla store script for that node, the item is in the sell-in-all-shops list, or the item's cost differs from vanilla.
            let is_modified = |app: &ResalinatedApp, node_idx: usize, e_idx: usize, flag: &str, item: &str| -> bool {
                if app.shop_additions.contains_key(item) {
                    return true;
                }
                if vanilla_scripts
                    .get(node_idx)
                    .and_then(|v| v.get(e_idx))
                    .map(|(vf, vi)| vf != flag || vi != item)
                    .unwrap_or(true)
                {
                    return true;
                }
                if let Some((_, cost, token_cost, _, _)) = item_info.get(item) {
                    if let Some(v) = app.vanilla_catalog.as_ref().and_then(|vc| vc.by_name.get(item).map(|&i| &vc.loot_defs[i])) {
                        if (v.cost - *cost).abs() > 0.001 || v.token_cost != *token_cost {
                            return true;
                        }
                    }
                }
                false
            };
            // Shelf: grid of item cells, like the in-game shop window.
            // Columns are pinned to the image button's real width (icon + button padding), so the wrap count matches the grid's per-cell advance and a column can never spill under the edit sidebar, even while dragging it.
            ui.style_mut().interaction.selectable_labels = false;
            // Selection gesture state (click / ctrl+click / shift+click / shift+drag box).
            let mut gsel = std::mem::take(&mut app.shop_shelf_grid_sel);
            gsel.begin(ui);
            // Full display order (respecting the show-only filter) so shift+click ranges work across scrolled-out entries.
            let show_only = app.shop_show_only_modified;
            gsel.display_order.clear();
            for (node_idx, e_idx, flag, item) in &flat {
                if show_only && !is_modified(app, *node_idx, *e_idx, flag, item) {
                    continue;
                }
                gsel.display_order.push((*node_idx, *e_idx));
            }
            egui::ScrollArea::vertical()
                .scroll_source(crate::tabs::multisel::grid_scroll_source(ui))
                .auto_shrink([false; 2])
                .show_viewport(ui, |ui, viewport| {
                    let icon = app.config.item_icon_size;
                    let btn_w = icon + 2.0 * ui.spacing().button_padding.x;
                    let cell_w = btn_w + 8.0;
                    let cols = ((ui.available_width() / cell_w).floor() as usize).max(1);
                    let show_only = app.shop_show_only_modified;
                    // Only rows whose y-range intersects the visible viewport are laid out each frame.
                    // Culled cells still advance the grid cursor via allocate_space with the exact cell size, so positions, row heights and the scrollbar stay exact while the widget count stays proportional to the viewport.
                    let label_h = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(app.config.grid_font_size)));
                    let spacing_y = ui.spacing().item_spacing.y;
                    let pad_y = 2.0 * ui.spacing().button_padding.y;
                    let overscan = 3.0 * (icon + 2.0 * ui.spacing().button_padding.x);
                    let vp_min = viewport.min.y - overscan;
                    let vp_max = viewport.max.y + overscan;
                    egui::Grid::new(("shop_shelf", npc_idx))
                        .spacing([8.0, 8.0])
                        .min_col_width(btn_w)
                        .max_col_width(btn_w)
                        .show(ui, |ui| {
                            let mut vis = 0usize;
                            let mut row_y = 0.0f32;
                            let mut row_h = 0.0f32;
                            for (node_idx, e_idx, flag, item) in &flat {
                                if show_only && !is_modified(app, *node_idx, *e_idx, flag, item) {
                                    continue;
                                }
                                let def = app
                                    .working_catalog
                                    .as_ref()
                                    .and_then(|c| c.by_name.get(item).map(|&i| &c.loot_defs[i]));
                                let display = item_info
                                    .get(item)
                                    .map(|(d, _, _, _, _)| d.as_str())
                                    .unwrap_or("?");
                                let font = egui::FontId::proportional(app.config.grid_font_size);
                                let name_lines = ui
                                    .fonts_mut(|fonts| {
                                        fonts
                                            .layout(
                                                display.to_string(),
                                                font,
                                                egui::Color32::WHITE,
                                                btn_w,
                                            )
                                            .rows
                                            .len()
                                    })
                                    .max(1);
                                // Every tile draws a button-sized frame, including the no-icon placeholder.
                                let cell_h = icon
                                    + pad_y
                                    + name_lines as f32 * (label_h + spacing_y)
                                    + label_h;
                                row_h = row_h.max(cell_h);
                                let row_visible = row_y + row_h >= vp_min && row_y <= vp_max;
                                if !row_visible {
                                    ui.allocate_space(egui::vec2(btn_w, cell_h));
                                } else {
                                    ui.vertical(|ui| {
                                        let selected =
                                            app.shop_selected_entry == Some((*node_idx, *e_idx))
                                            || app
                                                .shop_selected_entries_multi
                                                .get(&npc_idx)
                                                .is_some_and(|s| {
                                                    s.contains(&(*node_idx, *e_idx))
                                                })
                                            || gsel.is_box_hit(&(*node_idx, *e_idx));
                                        let response = crate::tabs::items::draw_image_button(
                                            ui,
                                            app.item_atlas.as_ref(),
                                            def,
                                            icon,
                                            &app.image_editor,
                                        );
                                        gsel.cell(response.rect, (*node_idx, *e_idx));
                                        crate::tabs::multisel::paint_sel_outline(
                                            ui,
                                            response.rect,
                                            selected,
                                        );
                                        // Clamp the labels to the button width so long
                                        // names never widen the cell.
                                        ui.set_max_width(response.rect.width());
                                        let display = item_info
                                            .get(item)
                                            .map(|(d, _, _, _, _)| d.as_str())
                                            .unwrap_or("?");
                                        crate::tabs::monster_grid::wrapped_label(
                                            ui,
                                            display,
                                            app.config.grid_font_size,
                                            selected,
                                        );
                                        if let Some((_, cost, token_cost, _, _)) =
                                            item_info.get(item)
                                        {
                                            let rect = response.rect;
                                            let cost_text = if *token_cost > 0 {
                                                format!("{token_cost}")
                                            } else {
                                                format!("{cost:.0}")
                                            };
                                            let token_img = if *token_cost > 0 {
                                                def.and_then(|def| {
                                                    app.working_catalog.as_ref().and_then(
                                                        |catalog| {
                                                            catalog
                                                                .by_name
                                                                .get(&def.token_loot)
                                                                .map(|&index| {
                                                                    catalog.loot_defs[index]
                                                                        .img
                                                                })
                                                        },
                                                    )
                                                })
                                            } else {
                                                Some(233)
                                            };
                                            let icon = app
                                                .item_atlas
                                                .as_ref()
                                                .and_then(|atlas| {
                                                    token_img
                                                        .and_then(|img| {
                                                            atlas.icon_uv_for_img(img)
                                                        })
                                                        .map(|uv| {
                                                            (atlas.texture.id(), uv)
                                                        })
                                                });
                                            crate::tabs::multisel::paint_badge(
                                                ui,
                                                rect,
                                                &cost_text,
                                                0,
                                                egui::Color32::WHITE,
                                                icon,
                                            );
                                        }
                                    });
                                }
                                vis += 1;
                                if vis % cols == 0 {
                                    ui.end_row();
                                    row_y += row_h + spacing_y;
                                    row_h = 0.0;
                                }
                            }
                        });

                    gsel.update_target();
                    gsel.paint(ui);
                    // The shelf keeps one multi-set per merchant, so apply the gesture into the per-npc set.
                    let mut single = app.shop_selected_entry;
                    let multi = app.shop_selected_entries_multi.entry(npc_idx).or_default();
                    gsel.end(ui, multi, &mut single);
                    app.shop_selected_entry = single;
                    app.shop_shelf_grid_sel = gsel;
                });
            let _ = flat;
            ui.add_space(8.0);

            if node_add {
                // Add to the first shop node of this merchant.
                if let Some((n, _, _, _)) = flat.first() {
                    picker_target = Some((npc_idx, *n));
                }
            }
            if node_reset {
                for (node_idx, _, _, _) in &flat {
                    actions.push(ShopAction::ResetNode {
                        npc: npc_idx,
                        node: *node_idx,
                    });
                }
            }
        });
        let _ = edit_panel;
    });

    apply_actions(app, actions);

    // Open the picker for a merchant node if requested.
    if let Some(target) = picker_target {
        app.shop_picker_target = Some(target);
        app.shop_picker_open = true;
        app.shop_picker_search.clear();
        app.shop_picker_focus = true;
    }

    // "Add item" picker: same item grid as the Items tab (grouped by type-subtype category, both scrollbars) with a search that auto-focuses on open.
    if app.shop_picker_open {
        let mut open = app.shop_picker_open;
        let mut chosen: Option<String> = None;
        egui::Window::new("Add item to shop")
            .collapsible(false)
            .resizable(true)
            .default_width(620.0)
            .default_height(480.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                // Search, auto-focused when the window opens.
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    let resp = ui.text_edit_singleline(&mut app.shop_picker_search);
                    if app.shop_picker_focus {
                        resp.request_focus();
                        app.shop_picker_focus = false;
                    }
                });
                ui.separator();

                // Entries already present in the target node (to mark them).
                let existing: Vec<String> = app
                    .shop_picker_target
                    .and_then(|(npc, node)| {
                        app.working_dialog
                            .as_ref()
                            .and_then(|d| d.npcs.get(npc))
                            .and_then(|n| n.nodes.get(node))
                            .map(|nd| split_script(&nd.store_script))
                    })
                    .unwrap_or_default();

                let needle = app.shop_picker_search.to_lowercase();
                let filtered: Vec<&(String, String, f32, i32, i32, i32)> = all_items
                    .iter()
                    .filter(|(name, display, _, _, _, _)| {
                        needle.is_empty()
                            || name.to_lowercase().contains(&needle)
                            || display.to_lowercase().contains(&needle)
                    })
                    .collect();

                // Group by type-subtype category, exactly like the Items tab.
                let mut grouped: std::collections::BTreeMap<
                    String,
                    Vec<&(String, String, f32, i32, i32, i32)>,
                > = std::collections::BTreeMap::new();
                for item in filtered {
                    let cat = format!(
                        "{} - {}",
                        sas_parser::loot_names::get_type_name(item.4),
                        sas_parser::loot_names::get_subtype_name(item.4, item.5)
                    );
                    grouped.entry(cat).or_default().push(item);
                }

                egui::ScrollArea::both()
                    .auto_shrink([false; 2])
                    .show_viewport(ui, |ui, viewport| {
                        // Only items whose x-range intersects the visible viewport are laid out each frame.
                        // Culled items still advance the grid cursor via allocate_space with the exact cell size, so positions, row heights and the scrollbar stay exact while the widget count stays proportional to the viewport.
                        let icon_size = app.config.item_icon_size;
                        let label_h = ui.fonts_mut(|f| {
                            f.row_height(&egui::FontId::proportional(app.config.grid_font_size))
                        });
                        let spacing_y = ui.spacing().item_spacing.y;
                        let pad_x = 2.0 * ui.spacing().button_padding.x;
                        let pad_y = 2.0 * ui.spacing().button_padding.y;
                        let overscan = 3.0 * (icon_size + pad_x);
                        let vp_min = viewport.min.x - overscan;
                        let vp_max = viewport.max.x + overscan;

                        for (cat, entries) in grouped {
                            ui.style_mut().interaction.selectable_labels = false;
                            ui.label(
                                egui::RichText::new(&cat)
                                    .strong()
                                    .size(app.config.category_font_size),
                            );
                            egui::Grid::new(("shop_pick_grid", cat))
                                .spacing([8.0, 8.0])
                                .show(ui, |ui| {
                                    let mut x = 0.0f32;
                                    for (name, display, cost, token_cost, _, _) in entries {
                                        let word_count = display.split_whitespace().count();
                                        // Every tile draws a button-sized frame, including the no-icon placeholder.
                                        let item_w = icon_size + pad_x;
                                        let item_h = icon_size
                                            + pad_y
                                            + word_count as f32 * (label_h + spacing_y);
                                        let start = x;
                                        let end = x + item_w;
                                        x = end + 8.0;
                                        if end < vp_min || start > vp_max {
                                            ui.allocate_space(egui::vec2(item_w, item_h));
                                            continue;
                                        }

                                        ui.vertical(|ui| {
                                            let already = existing.contains(name);
                                            let response = draw_item_cell(
                                                ui,
                                                app,
                                                name,
                                                display,
                                                *cost,
                                                *token_cost,
                                                icon_size,
                                                false,
                                            );
                                            if already {
                                                ui.label(
                                                    egui::RichText::new("in shop")
                                                        .color(egui::Color32::LIGHT_GREEN),
                                                );
                                            }
                                            if response.clicked() {
                                                chosen = Some(name.clone());
                                            }
                                        });
                                    }
                                });
                            ui.add_space(8.0);
                        }
                    });
            });
        app.shop_picker_open = open;
        if let Some(name) = chosen {
            if let Some((npc, node)) = app.shop_picker_target {
                apply_actions(
                    app,
                    vec![ShopAction::AddItem {
                        npc,
                        node,
                        item: name,
                    }],
                );
            } else {
                apply_actions(app, vec![ShopAction::AddItemEverywhere { item: name }]);
            }
            app.shop_picker_open = false;
            app.shop_picker_target = None;
        }
    }
}

#[cfg(test)]
mod sas2_tests {
    use super::*;
    use sas_parser::dialog::{DialogCatalog, NpcDialog};

    fn names(app: &ResalinatedApp) -> Vec<String> {
        split_script(&app.working_dialog.as_ref().unwrap().npcs[0].nodes[0].store_script)
    }

    fn catalog(items: &[(&str, &str)]) -> DialogCatalog {
        let entries: Vec<_> = items.iter().map(|(flag, item)| (flag.to_string(), item.to_string())).collect();
        let node = DialogNode {
            name: "shop".into(),
            text: Vec::new(),
            node_options: Vec::new(),
            node_prechecks: Vec::new(),
            post_set_flag_str: String::new(),
            post_goto: String::new(),
            coop_give: false,
            give_script: String::new(),
            store_script: join_script(&entries),
            post_set_coop: false,
            b_leave: false,
        };
        let npc = NpcDialog { name: "npc".into(), nodes: vec![node] };
        DialogCatalog { npcs: vec![npc] }
    }

    #[test]
    fn several_removals_hit_the_chosen_entries() {
        let mut app = ResalinatedApp::default();
        app.working_dialog = Some(catalog(&[("", "a"), ("", "b"), ("", "c"), ("", "d")]));
        let remove = |entry| ShopAction::RemoveEntry { npc: 0, node: 0, entry };
        apply_actions(&mut app, vec![remove(0), remove(2)]);
        assert_eq!(names(&app), ["b", "d"]);
    }

    #[test]
    fn resetting_an_item_restores_the_flag_and_place() {
        let script = |items: &[(&str, &str)]| catalog(items).npcs[0].nodes[0].store_script.clone();
        let vanilla = script(&[("", "a"), ("f", "b"), ("", "c")]);
        assert_eq!(reset_item(&script(&[("", "a"), ("g", "b"), ("", "c")]), &vanilla, "b"), vanilla);
        assert_eq!(reset_item(&script(&[("", "a"), ("", "c")]), &vanilla, "b"), vanilla);
        assert_eq!(reset_item(&script(&[("", "a"), ("f", "b"), ("", "c"), ("", "x")]), &vanilla, "x"), vanilla);
    }
}

pub mod sas1 {
    use crate::config::ResalinatedConfig;
    use crate::sas1_resalinated::{
        Sas1State, ShopAllView, TransmutePick, TransmutePicker, UpgradeMaterialPick,
        upgrade_material_for_tier, upgrade_material_level, upgrade_material_type,
    };
    use crate::tabs::monster_grid::{TileEntry, TileGroup, TileSelection, tile_grid};
    use eframe::egui;
    use egui::Ui;
    use sas_parser::sas1::dialog::DialogNode;
    use sas_parser::sas1::loot_names;
    use std::collections::HashMap;

    const COMMANDS: &[&str] = &[
        "sell",
        "hire",
        "forgivesin",
        "fasttravel",
        "fightmode",
        "transmute",
        "workmenu",
        "takehelm",
        "sailwest",
        "saileast",
        "upgrade",
        "captainstabbed",
        "cleanse",
        "returnlevel",
    ];

    #[derive(Clone, Debug, PartialEq)]
    enum Gate {
        None,
        Creed(i32),
        Flag(String),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum MenuKind {
        Transmute,
        Upgrade,
    }

    struct AllShopEntry {
        item: String,
        locations: Vec<(usize, usize, usize)>,
        modified: bool,
    }

    fn is_command(line: &str) -> bool {
        let first = line.split_whitespace().next().unwrap_or("");
        COMMANDS.contains(&first)
    }

    fn menu_kind(lines: &[String]) -> Option<MenuKind> {
        lines
            .iter()
            .find_map(|line| match line.split_whitespace().next().unwrap_or("") {
                "transmute" => Some(MenuKind::Transmute),
                "upgrade" => Some(MenuKind::Upgrade),
                _ => None,
            })
    }

    fn parse_entry(line: &str) -> (Gate, String) {
        if let Some((left, right)) = line.split_once(':') {
            if let Ok(level) = left.parse::<i32>() {
                return (Gate::Creed(level), right.to_string());
            }
        }
        if let Some((flag, item)) = line.split_once('|') {
            return (Gate::Flag(flag.to_string()), item.to_string());
        }
        (Gate::None, line.to_string())
    }

    fn entry_line(gate: &Gate, item: &str) -> String {
        match gate {
            Gate::None => item.to_string(),
            Gate::Creed(level) => format!("{}:{}", level, item),
            Gate::Flag(flag) => format!("{}|{}", flag, item),
        }
    }

    fn gate_label(gate: &Gate) -> String {
        match gate {
            Gate::None => String::new(),
            Gate::Creed(level) => format!("creed {}", level),
            Gate::Flag(flag) => flag.clone(),
        }
    }

    fn script_lines(node: &DialogNode) -> Vec<String> {
        node.store_script
            .iter()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    }

    fn set_script(node: &mut DialogNode, lines: &[String]) {
        node.set_store_script(lines.to_vec());
    }

    fn node_changed(state: &Sas1State, npc_index: usize, node_index: usize) -> bool {
        let Some(working_npc) = state.dialog.as_ref().and_then(|d| d.npcs.get(npc_index)) else {
            return false;
        };
        let Some(working_node) = working_npc.nodes.get(node_index) else {
            return false;
        };
        let Some(vanilla_npc) = state
            .vanilla_dialog
            .as_ref()
            .and_then(|d| d.find_npc(&working_npc.name))
        else {
            return true;
        };
        vanilla_npc
            .nodes
            .iter()
            .find(|node| node.name == working_node.name)
            .map(|node| node.store_script != working_node.store_script)
            .unwrap_or(true)
    }

    fn shop_node_indices(npc: &sas_parser::sas1::dialog::NpcDialog) -> Vec<usize> {
        npc.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| !node.store_script.is_empty())
            .map(|(index, _)| index)
            .collect()
    }

    fn item<'a>(state: &'a Sas1State, name: &str) -> Option<&'a sas_parser::sas1::LootDef> {
        state.loot.as_ref()?.find(name)
    }

    fn item_tile(
        ui: &mut Ui,
        state: &Sas1State,
        item_name: &str,
        icon_size: f32,
    ) -> egui::Response {
        let Some(def) = item(state, item_name) else {
            return crate::tabs::monster_grid::placeholder_tile(ui, icon_size);
        };
        image_tile(ui, state, def.img, icon_size)
    }

    fn shop_icon_groups(state: &Sas1State) -> Vec<TileGroup> {
        let Some(atlas) = state.item_atlas.as_ref() else {
            return Vec::new();
        };
        let Some(loot) = state.loot.as_ref() else {
            return Vec::new();
        };
        crate::tabs::icon_picker::game_icon_groups(
            atlas,
            loot.flat_iter().map(|def| {
                (
                    def.img,
                    display_title(def),
                    loot_names::category_name(def.category).to_string(),
                )
            }),
        )
    }

    fn image_tile(ui: &mut Ui, state: &Sas1State, img: i32, icon_size: f32) -> egui::Response {
        let capacity = state.image_editor.capacity as i32;
        if capacity > 0 && img >= capacity {
            let local = img - capacity;
            if let Some((_, handle)) = state
                .image_editor
                .icons
                .iter()
                .find(|(index, _)| *index == local)
            {
                return ui.add(egui::Button::image(
                    egui::Image::from_texture(handle)
                        .fit_to_exact_size(egui::vec2(icon_size, icon_size)),
                ));
            }
        }
        if let Some(atlas) = state.item_atlas.as_ref()
            && let Some(uv) = atlas.icon_uv_for_img(img)
        {
            return ui.add(egui::Button::image(
                egui::Image::from_texture(&atlas.texture)
                    .fit_to_exact_size(egui::vec2(icon_size, icon_size))
                    .uv(uv),
            ));
        }
        crate::tabs::monster_grid::placeholder_tile(ui, icon_size)
    }

    pub fn show(state: &mut Sas1State, ui: &mut Ui, config: &ResalinatedConfig) {
        if state.dialog.is_none() {
            ui.heading("Shop");
            crate::tabs::utils::not_loaded(ui, "Dialog catalog not loaded. Set the game folder first.");
            return;
        }
        if let Some(root) = state.root.clone() {
            let base = crate::assets::working_root_for(sas_parser::Game::Sas1);
            state
                .image_editor
                .ensure_loaded(ui.ctx(), &root, sas_parser::Game::Sas1, &base);
        }

        ui.horizontal(|ui| {
            ui.label("Search");
            ui.text_edit_singleline(&mut state.shop_search);
            ui.checkbox(&mut state.shop_show_modified, "Show only modified");
            crate::tabs::multisel::mouse_help_button(ui, &[]);
        });
        ui.separator();

        show_shop_list(state, ui);
        if state.shop_all_shops {
            show_all_shops(state, ui, config);
        } else {
            show_merchant(state, ui, config);
        }

        show_add_item_picker(state, ui.ctx(), config);
        show_upgrade_material_picker(state, ui.ctx(), config);
        show_new_upgrade_material(state, ui.ctx(), config);
    }

    fn show_shop_list(state: &mut Sas1State, ui: &mut Ui) {
        let needle = state.shop_search.trim().to_lowercase();
        let npc_rows: Vec<(usize, String, usize, bool)> = state
            .dialog
            .as_ref()
            .map(|dialog| {
                dialog
                    .npcs
                    .iter()
                    .enumerate()
                    .filter_map(|(index, npc)| {
                        let nodes = shop_node_indices(npc);
                        if nodes.is_empty() {
                            return None;
                        }
                        if !needle.is_empty() && !npc.name.to_lowercase().contains(&needle) {
                            return None;
                        }
                        let changed = nodes.iter().any(|node| node_changed(state, index, *node));
                        if state.shop_show_modified && !changed {
                            return None;
                        }
                        Some((index, npc.name.clone(), nodes.len(), changed))
                    })
                    .collect()
            })
            .unwrap_or_default();

        egui::Panel::left("sas1_shop_npcs")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(240.0)
            .show(ui, |ui| {
                ui.heading("Shops");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (view, label) in [
                        (ShopAllView::Shops, "All Shops"),
                        (ShopAllView::Transmutes, "All Transmutes"),
                        (ShopAllView::Upgrades, "All Upgrades"),
                    ] {
                        if ui
                            .selectable_label(
                                state.shop_all_shops && state.shop_all_view == view,
                                label,
                            )
                            .clicked()
                        {
                            state.shop_all_shops = true;
                            state.shop_all_view = view;
                            state.shop_npc_selected = None;
                            state.shop_node_selected = None;
                            state.shop_entry_selected = None;
                            state.shop_all_selected = None;
                            state.shop_all_grid_sel.reset_gesture();
                        }
                    }
                    ui.separator();
                    for (index, name, node_count, changed) in &npc_rows {
                        let label = if *changed {
                            format!("{}  ({} shops, modified)", name, node_count)
                        } else {
                            format!("{}  ({} shops)", name, node_count)
                        };
                        if crate::tabs::monster_grid::modified_selectable_label(
                            ui,
                            !state.shop_all_shops && state.shop_npc_selected == Some(*index),
                            label,
                            *changed,
                        )
                        .clicked()
                        {
                            state.shop_all_shops = false;
                            state.shop_npc_selected = Some(*index);
                            state.shop_node_selected = state
                                .dialog
                                .as_ref()
                                .and_then(|dialog| dialog.npcs.get(*index))
                                .and_then(|npc| shop_node_indices(npc).first().copied());
                            state.shop_entry_selected = None;
                            state.shop_shelf_grid_sel.reset_gesture();
                        }
                    }
                });
            });
    }

    fn show_merchant(state: &mut Sas1State, ui: &mut Ui, config: &ResalinatedConfig) {
        egui::Panel::right("sas1_shop_entry")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(320.0)
            .show(ui, |ui| {
                show_entry_editor(state, ui);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let Some(npc_index) = state.shop_npc_selected else {
                ui.label("Select a merchant.");
                return;
            };
            let node_options: Vec<(usize, String, bool)> = state
                .dialog
                .as_ref()
                .and_then(|dialog| dialog.npcs.get(npc_index))
                .map(|npc| {
                    shop_node_indices(npc)
                        .into_iter()
                        .map(|index| {
                            let name = npc
                                .nodes
                                .get(index)
                                .map(|node| node.name.clone())
                                .unwrap_or_default();
                            let changed = node_changed(state, npc_index, index);
                            (index, name, changed)
                        })
                        .collect()
                })
                .unwrap_or_default();
            if node_options.is_empty() {
                ui.label("This merchant has no shop scripts.");
                return;
            }
            let selected_node = state
                .shop_node_selected
                .filter(|index| {
                    node_options
                        .iter()
                        .any(|(candidate, _, _)| candidate == index)
                })
                .unwrap_or(node_options[0].0);
            state.shop_node_selected = Some(selected_node);
            ui.horizontal_wrapped(|ui| {
                for (index, name, changed) in &node_options {
                    let label = if *changed {
                        format!("{} *", name)
                    } else {
                        name.clone()
                    };
                    if crate::tabs::monster_grid::modified_selectable_label(
                        ui,
                        selected_node == *index,
                        label,
                        *changed,
                    )
                    .clicked()
                    {
                        state.shop_node_selected = Some(*index);
                        state.shop_entry_selected = None;
                        state.shop_shelf_grid_sel.reset_gesture();
                    }
                }
                ui.separator();
                if ui
                    .button("Reset node to vanilla")
                    .on_hover_text("Restore this shop node's stock from the game data")
                    .clicked()
                {
                    reset_node(state, npc_index, selected_node);
                }
                if ui
                    .button("Add item")
                    .on_hover_text("Add an item to this shop node")
                    .clicked()
                {
                    state.shop_item_picker_target = Some((npc_index, selected_node));
                    state.shop_item_picker_search.clear();
                    state.shop_item_picker_focus = true;
                }
            });
            ui.separator();

            let lines: Vec<String> = state
                .dialog
                .as_ref()
                .and_then(|dialog| dialog.npcs.get(npc_index))
                .and_then(|npc| npc.nodes.get(selected_node))
                .map(script_lines)
                .unwrap_or_default();
            if lines.iter().all(|line| is_command(line)) {
                if let Some(kind) = menu_kind(&lines) {
                    let (view, title, description, button) = match kind {
                        MenuKind::Transmute => (
                            ShopAllView::Transmutes,
                            "Transmute menu",
                            "The game opens the transmutation menu here. Recipes are edited in All Transmutes.",
                            "Open All Transmutes",
                        ),
                        MenuKind::Upgrade => (
                            ShopAllView::Upgrades,
                            "Upgrade menu",
                            "The game opens the upgrade menu here. Upgrade families and materials are edited in All Upgrades.",
                            "Open All Upgrades",
                        ),
                    };
                    ui.heading(title);
                    ui.label(description);
                    if ui.button(button).clicked() {
                        state.shop_all_shops = true;
                        state.shop_all_view = view;
                        state.shop_npc_selected = None;
                        state.shop_node_selected = None;
                        state.shop_entry_selected = None;
                        state.shop_all_selected = None;
                        state.shop_all_grid_sel.reset_gesture();
                        state.shop_shelf_grid_sel.reset_gesture();
                    }
                    ui.separator();
                    ui.label("Menu script");
                    for line in &lines {
                        ui.monospace(line);
                    }
                    return;
                }
                ui.label("Command shop. The game runs this as a menu, not an item list.");
                for line in &lines {
                    ui.label(line);
                }
                return;
            }

            let flat: Vec<(usize, Gate, String)> = lines
                .iter()
                .enumerate()
                .filter_map(|(line_index, line)| {
                    if is_command(line) {
                        None
                    } else {
                        let (gate, item_name) = parse_entry(line);
                        Some((line_index, gate, item_name))
                    }
                })
                .collect();

            let icon_size = config.item_icon_size;
            ui.style_mut().interaction.selectable_labels = false;
            let mut gsel = std::mem::take(&mut state.shop_shelf_grid_sel);
            gsel.begin(ui);
            let show_only = state.shop_show_modified;
            gsel.display_order.clear();
            for (line_index, _, _) in &flat {
                if show_only
                    && !line_changed(state, npc_index, selected_node, *line_index)
                {
                    continue;
                }
                gsel.display_order.push(*line_index);
            }
            let mut many = std::collections::HashSet::new();
            let mut single = state.shop_entry_selected;
            egui::ScrollArea::vertical()
                .scroll_source(crate::tabs::multisel::grid_scroll_source(ui))
                .auto_shrink([false; 2])
                .show_viewport(ui, |ui, viewport| {
                    let btn_w = icon_size + 2.0 * ui.spacing().button_padding.x;
                    let cell_w = btn_w + 8.0;
                    let cols = ((ui.available_width() / cell_w).floor() as usize).max(1);
                    let label_h = ui.fonts_mut(|f| {
                        f.row_height(&egui::FontId::proportional(config.grid_font_size))
                    });
                    let spacing_y = ui.spacing().item_spacing.y;
                    let pad_y = 2.0 * ui.spacing().button_padding.y;
                    let overscan = 3.0 * (icon_size + 2.0 * ui.spacing().button_padding.x);
                    let vp_min = viewport.min.y - overscan;
                    let vp_max = viewport.max.y + overscan;
                    egui::Grid::new(("sas1_shop_shelf", npc_index, selected_node))
                        .spacing([8.0, 8.0])
                        .min_col_width(btn_w)
                        .max_col_width(btn_w)
                        .show(ui, |ui| {
                            let mut vis = 0usize;
                            let mut row_y = 0.0f32;
                            let mut row_h = 0.0f32;
                            for (line_index, gate, item_name) in &flat {
                                let modified = line_changed(
                                    state,
                                    npc_index,
                                    selected_node,
                                    *line_index,
                                );
                                if show_only && !modified {
                                    continue;
                                }
                                let display = item(state, item_name)
                                    .and_then(|def| {
                                        def.title
                                            .first()
                                            .filter(|title| !title.is_empty())
                                            .cloned()
                                    })
                                    .unwrap_or_else(|| item_name.clone());
                                let font =
                                    egui::FontId::proportional(config.grid_font_size);
                                let name_lines = ui
                                    .fonts_mut(|fonts| {
                                        fonts
                                            .layout(
                                                display.clone(),
                                                font.clone(),
                                                egui::Color32::WHITE,
                                                btn_w,
                                            )
                                            .rows
                                            .len()
                                    })
                                    .max(1);
                                let gate_line =
                                    if matches!(gate, Gate::None) { 0 } else { 1 };
                                let cell_h = icon_size
                                    + pad_y
                                    + (name_lines + gate_line) as f32
                                        * (label_h + spacing_y)
                                    + label_h;
                                row_h = row_h.max(cell_h);
                                let row_visible =
                                    row_y + row_h >= vp_min && row_y <= vp_max;
                                if !row_visible {
                                    ui.allocate_space(egui::vec2(btn_w, cell_h));
                                } else {
                                    ui.vertical(|ui| {
                                        let is_sel = single == Some(*line_index)
                                            || gsel.is_box_hit(line_index);
                                        let response =
                                            item_tile(ui, state, item_name, icon_size);
                                        gsel.cell(response.rect, *line_index);
                                        crate::tabs::multisel::paint_sel_outline(
                                            ui,
                                            response.rect,
                                            is_sel,
                                        );
                                        ui.set_max_width(response.rect.width());
                                        crate::tabs::monster_grid::wrapped_label_styled(
                                            ui,
                                            &display,
                                            config.grid_font_size,
                                            is_sel,
                                            modified,
                                        );
                                        if !matches!(gate, Gate::None) {
                                            ui.label(
                                                egui::RichText::new(gate_label(gate))
                                                    .size(10.0)
                                                    .color(egui::Color32::from_rgb(
                                                        200, 200, 120,
                                                    )),
                                            );
                                        }
                                        let cost = item(state, item_name)
                                            .map(|def| def.value)
                                            .unwrap_or(0.0);
                                        let rect = response.rect;
                                        crate::tabs::multisel::paint_badge(
                                            ui,
                                            rect,
                                            &format!("{:.0}", cost),
                                            0,
                                            egui::Color32::from_rgb(255, 220, 100),
                                            None,
                                        );
                                    });
                                }
                                vis += 1;
                                if vis % cols == 0 {
                                    ui.end_row();
                                    row_y += row_h + spacing_y;
                                    row_h = 0.0;
                                }
                            }
                        });
                    gsel.update_target();
                    gsel.paint(ui);
                    gsel.end(ui, &mut many, &mut single);
                });
            state.shop_shelf_grid_sel = gsel;
            state.shop_entry_selected = single;
        });
    }

    fn show_entry_editor(state: &mut Sas1State, ui: &mut Ui) {
        let (Some(npc_index), Some(node_index), Some(entry_index)) = (
            state.shop_npc_selected,
            state.shop_node_selected,
            state.shop_entry_selected,
        ) else {
            ui.heading("Shop entry");
            ui.label("Select an item on the shelf.");
            return;
        };
        let Some((line, line_count)) = state
            .dialog
            .as_ref()
            .and_then(|dialog| dialog.npcs.get(npc_index))
            .and_then(|npc| npc.nodes.get(node_index))
            .map(|node| {
                let lines = script_lines(node);
                (lines.get(entry_index).cloned(), lines.len())
            })
        else {
            return;
        };
        let Some(line) = line else {
            ui.label("Entry no longer exists.");
            return;
        };
        if entry_index >= line_count {
            ui.label("Entry no longer exists.");
            return;
        }
        let entry_modified = line_changed(state, npc_index, node_index, entry_index);
        if is_command(&line) {
            ui.heading("Command entry");
            ui.label(line);
            ui.label("Command entries are not item stock and are edited in the dialog data.");
            return;
        }

        let (mut gate, item_name) = parse_entry(&line);
        let original_gate = gate.clone();
        let item_def = state
            .loot
            .as_ref()
            .and_then(|loot| loot.find(&item_name))
            .cloned();
        let title = item_def
            .as_ref()
            .and_then(|def| def.title.first().filter(|title| !title.is_empty()))
            .cloned()
            .unwrap_or_else(|| item_name.clone());
        if entry_modified {
            ui.heading(egui::RichText::new(title).color(crate::tabs::monster_grid::MODIFIED_COLOR));
        } else {
            ui.heading(title);
        }
        if let Some(description) = item_def
            .as_ref()
            .and_then(|def| def.desc.first().filter(|desc| !desc.is_empty()))
        {
            ui.add(egui::Label::new(egui::RichText::new(description).weak()).wrap());
        }
        ui.label(format!("Name: {item_name}"));
        ui.separator();

        ui.label("Requirement");
        let mut gate_kind = match gate {
            Gate::None => 0,
            Gate::Creed(_) => 1,
            Gate::Flag(_) => 2,
        };
        egui::ComboBox::from_id_salt("sas1_shop_gate")
            .selected_text(match gate_kind {
                0 => "Always available",
                1 => "Creed level",
                _ => "Player flag",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut gate_kind, 0, "Always available");
                ui.selectable_value(&mut gate_kind, 1, "Creed level");
                ui.selectable_value(&mut gate_kind, 2, "Player flag");
            });
        match gate_kind {
            0 => gate = Gate::None,
            1 => {
                let mut level = match gate {
                    Gate::Creed(level) => level,
                    _ => 0,
                };
                ui.horizontal(|ui| {
                    ui.label("Creed level");
                    ui.add(egui::DragValue::new(&mut level).range(0..=99));
                });
                gate = Gate::Creed(level);
            }
            _ => {
                let mut flag = match gate {
                    Gate::Flag(flag) => flag,
                    _ => String::new(),
                };
                ui.horizontal(|ui| {
                    ui.label("Flag");
                    ui.text_edit_singleline(&mut flag);
                });
                gate = Gate::Flag(flag);
            }
        }
        if gate != original_gate {
            let new_line = entry_line(&gate, &item_name);
            if let Some(node) = state
                .dialog
                .as_mut()
                .and_then(|dialog| dialog.npcs.get_mut(npc_index))
                .and_then(|npc| npc.nodes.get_mut(node_index))
            {
                let mut lines = script_lines(node);
                if entry_index < lines.len() {
                    lines[entry_index] = new_line;
                    set_script(node, &lines);
                }
            }
        }

        if let Some(def) = &item_def {
            let mut cost = def.value;
            let vanilla_cost = state
                .vanilla_loot
                .as_ref()
                .and_then(|loot| loot.find(&item_name))
                .map(|def| def.value);
            let cost_changed = vanilla_cost
                .map(|vanilla| (vanilla - cost).abs() > 0.001)
                .unwrap_or(true);
            ui.horizontal(|ui| {
                if cost_changed {
                    ui.colored_label(crate::tabs::utils::CHANGED_COLOR, "Cost:");
                } else {
                    ui.label("Cost:");
                }
                let changed = ui.add(egui::DragValue::new(&mut cost).speed(1.0)).changed();
                if changed {
                    if let Some(loot) = state.loot.as_mut() {
                        for category in &mut loot.categories {
                            if let Some(target) = category
                                .items
                                .iter_mut()
                                .find(|item| item.name == item_name)
                            {
                                target.value = cost;
                                break;
                            }
                        }
                    }
                }
                if let Some(vanilla) = vanilla_cost
                    && cost_changed
                    && ui.small_button("Reset").clicked()
                {
                    if let Some(loot) = state.loot.as_mut() {
                        for category in &mut loot.categories {
                            if let Some(target) = category
                                .items
                                .iter_mut()
                                .find(|item| item.name == item_name)
                            {
                                target.value = vanilla;
                                break;
                            }
                        }
                    }
                }
            });
            ui.label(format!(
                "Category: {}",
                loot_names::category_name(def.category)
            ));
            ui.label(format!(
                "Type: {}",
                loot_names::type_label(def.category, def.loot_type)
            ));
        } else {
            ui.colored_label(
                egui::Color32::YELLOW,
                "No item with this internal name. The game will skip this shop entry.",
            );
        }

        ui.separator();
        let mut move_delta: Option<i32> = None;
        let mut remove = false;
        let mut reset_entry = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(entry_index > 0, egui::Button::new("Up"))
                .clicked()
            {
                move_delta = Some(-1);
            }
            if ui
                .add_enabled(entry_index + 1 < line_count, egui::Button::new("Down"))
                .clicked()
            {
                move_delta = Some(1);
            }
            if ui
                .add_enabled(entry_modified, egui::Button::new("Reset entry"))
                .on_hover_text(
                    "Restore this shelf entry's requirement from the game data. Added entries are removed.",
                )
                .clicked()
            {
                reset_entry = true;
            }
            if ui.button("Remove").clicked() {
                remove = true;
            }
        });
        if reset_entry {
            let vanilla_line =
                vanilla_entry_line(state, npc_index, node_index, entry_index, &item_name);
            if let Some(node) = state
                .dialog
                .as_mut()
                .and_then(|dialog| dialog.npcs.get_mut(npc_index))
                .and_then(|npc| npc.nodes.get_mut(node_index))
            {
                let mut lines = script_lines(node);
                if entry_index < lines.len() {
                    match vanilla_line {
                        Some(vanilla) => {
                            lines[entry_index] = vanilla;
                            set_script(node, &lines);
                        }
                        None => {
                            lines.remove(entry_index);
                            set_script(node, &lines);
                            state.shop_entry_selected = None;
                            state.shop_shelf_grid_sel.reset_gesture();
                        }
                    }
                }
            }
        } else if let Some(delta) = move_delta {
            if let Some(node) = state
                .dialog
                .as_mut()
                .and_then(|dialog| dialog.npcs.get_mut(npc_index))
                .and_then(|npc| npc.nodes.get_mut(node_index))
            {
                let mut lines = script_lines(node);
                let target = entry_index as i32 + delta;
                if target >= 0 && (target as usize) < lines.len() {
                    lines.swap(entry_index, target as usize);
                    set_script(node, &lines);
                    state.shop_entry_selected = Some(target as usize);
                }
            }
        } else if remove {
            if let Some(node) = state
                .dialog
                .as_mut()
                .and_then(|dialog| dialog.npcs.get_mut(npc_index))
                .and_then(|npc| npc.nodes.get_mut(node_index))
            {
                let mut lines = script_lines(node);
                if entry_index < lines.len() {
                    lines.remove(entry_index);
                    set_script(node, &lines);
                    state.shop_entry_selected = None;
                }
            }
        }
    }

    fn vanilla_entry_line(
        state: &Sas1State,
        npc_index: usize,
        node_index: usize,
        entry_index: usize,
        item_name: &str,
    ) -> Option<String> {
        let working_npc = state.dialog.as_ref()?.npcs.get(npc_index)?;
        let working_node = working_npc.nodes.get(node_index)?;
        let vanilla_node = state
            .vanilla_dialog
            .as_ref()?
            .find_npc(&working_npc.name)?
            .nodes
            .iter()
            .find(|node| node.name == working_node.name)?;
        if vanilla_node
            .store_script
            .get(entry_index)
            .is_some_and(|line| parse_entry(line).1 == item_name)
        {
            return vanilla_node.store_script.get(entry_index).cloned();
        }
        vanilla_node
            .store_script
            .iter()
            .find(|line| parse_entry(line).1 == item_name)
            .cloned()
    }

    fn line_changed(
        state: &Sas1State,
        npc_index: usize,
        node_index: usize,
        line_index: usize,
    ) -> bool {
        let Some(working_npc) = state
            .dialog
            .as_ref()
            .and_then(|dialog| dialog.npcs.get(npc_index))
        else {
            return false;
        };
        let Some(working_node) = working_npc.nodes.get(node_index) else {
            return false;
        };
        let Some(vanilla_node) = state
            .vanilla_dialog
            .as_ref()
            .and_then(|dialog| dialog.find_npc(&working_npc.name))
            .and_then(|npc| npc.nodes.iter().find(|node| node.name == working_node.name))
        else {
            return true;
        };
        working_node.store_script.get(line_index) != vanilla_node.store_script.get(line_index)
    }

    fn all_shop_locations(state: &Sas1State, name: &str) -> Vec<(usize, usize, usize)> {
        let mut locations = Vec::new();
        if let Some(dialog) = state.dialog.as_ref() {
            for (npc_index, npc) in dialog.npcs.iter().enumerate() {
                for (node_index, node) in npc.nodes.iter().enumerate() {
                    for (line_index, line) in script_lines(node).iter().enumerate() {
                        if is_command(line) {
                            continue;
                        }
                        if parse_entry(line).1 == name {
                            locations.push((npc_index, node_index, line_index));
                        }
                    }
                }
            }
        }
        locations
    }

    fn show_all_shops_entry_editor(state: &mut Sas1State, ui: &mut Ui) {
        ui.heading("Shop entry");
        let Some(name) = state.shop_all_selected.clone() else {
            ui.label("Select an item in All Shops.");
            return;
        };
        let locations = all_shop_locations(state, &name);
        if locations.is_empty() {
            ui.label("This item is no longer in any shop.");
            return;
        }
        let modified = locations
            .iter()
            .any(|(npc, node, line)| line_changed(state, *npc, *node, *line));
        let item_def = state
            .loot
            .as_ref()
            .and_then(|loot| loot.find(&name))
            .cloned();
        let title = item_def
            .as_ref()
            .and_then(|def| def.title.first().filter(|title| !title.is_empty()))
            .cloned()
            .unwrap_or_else(|| name.clone());
        if modified {
            ui.heading(egui::RichText::new(title).color(crate::tabs::monster_grid::MODIFIED_COLOR));
        } else {
            ui.heading(title);
        }
        if let Some(description) = item_def
            .as_ref()
            .and_then(|def| def.desc.first().filter(|desc| !desc.is_empty()))
        {
            ui.add(egui::Label::new(egui::RichText::new(description).weak()).wrap());
        }
        ui.label(format!("Name: {name}"));
        ui.separator();

        let gates: Vec<Gate> = locations
            .iter()
            .map(|(npc, node, line)| {
                state
                    .dialog
                    .as_ref()
                    .and_then(|dialog| dialog.npcs.get(*npc))
                    .and_then(|npc| npc.nodes.get(*node))
                    .and_then(|node| script_lines(node).get(*line).cloned())
                    .map(|line| parse_entry(&line).0)
                    .unwrap_or(Gate::None)
            })
            .collect();
        let common_gate = gates
            .first()
            .cloned()
            .filter(|gate| gates.iter().all(|other| other == gate));
        let mut gate = common_gate.clone().unwrap_or(Gate::None);
        let original_gate = gate.clone();
        ui.horizontal(|ui| {
            ui.label("Requirement");
            if common_gate.is_none() {
                ui.label("...");
            }
        });
        let mut gate_kind = match gate {
            Gate::None => 0,
            Gate::Creed(_) => 1,
            Gate::Flag(_) => 2,
        };
        egui::ComboBox::from_id_salt("sas1_all_shop_gate")
            .selected_text(match gate_kind {
                0 => "Always available",
                1 => "Creed level",
                _ => "Player flag",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut gate_kind, 0, "Always available");
                ui.selectable_value(&mut gate_kind, 1, "Creed level");
                ui.selectable_value(&mut gate_kind, 2, "Player flag");
            });
        match gate_kind {
            0 => gate = Gate::None,
            1 => {
                let mut level = match gate {
                    Gate::Creed(level) => level,
                    _ => 0,
                };
                ui.horizontal(|ui| {
                    ui.label("Creed level");
                    ui.add(egui::DragValue::new(&mut level).range(0..=99));
                });
                gate = Gate::Creed(level);
            }
            _ => {
                let mut flag = match gate {
                    Gate::Flag(flag) => flag,
                    _ => String::new(),
                };
                ui.horizontal(|ui| {
                    ui.label("Flag");
                    ui.text_edit_singleline(&mut flag);
                });
                gate = Gate::Flag(flag);
            }
        }
        if gate != original_gate {
            for (npc, node, line) in &locations {
                if let Some(node) = state
                    .dialog
                    .as_mut()
                    .and_then(|dialog| dialog.npcs.get_mut(*npc))
                    .and_then(|npc| npc.nodes.get_mut(*node))
                {
                    let mut lines = script_lines(node);
                    if *line < lines.len() {
                        lines[*line] = entry_line(&gate, &name);
                        set_script(node, &lines);
                    }
                }
            }
        }

        if let Some(def) = &item_def {
            let mut value = def.value;
            let vanilla_value = state
                .vanilla_loot
                .as_ref()
                .and_then(|loot| loot.find(&name))
                .map(|def| def.value);
            let changed = vanilla_value
                .map(|vanilla| (vanilla - value).abs() > 0.001)
                .unwrap_or(true);
            ui.horizontal(|ui| {
                if changed {
                    ui.colored_label(crate::tabs::utils::CHANGED_COLOR, "Cost:");
                } else {
                    ui.label("Cost:");
                }
                if ui
                    .add(egui::DragValue::new(&mut value).speed(1.0))
                    .changed()
                {
                    if let Some(loot) = state.loot.as_mut() {
                        for category in &mut loot.categories {
                            if let Some(target) =
                                category.items.iter_mut().find(|item| item.name == name)
                            {
                                target.value = value;
                                break;
                            }
                        }
                    }
                }
                if let Some(vanilla) = vanilla_value
                    && changed
                    && ui.small_button("Reset").clicked()
                {
                    if let Some(loot) = state.loot.as_mut() {
                        for category in &mut loot.categories {
                            if let Some(target) =
                                category.items.iter_mut().find(|item| item.name == name)
                            {
                                target.value = vanilla;
                                break;
                            }
                        }
                    }
                }
            });
            ui.label(format!(
                "Category: {}",
                loot_names::category_name(def.category)
            ));
            ui.label(format!(
                "Type: {}",
                loot_names::type_label(def.category, def.loot_type)
            ));
        }

        ui.separator();
        let mut move_delta: Option<i32> = None;
        let mut remove = false;
        let mut reset_all = false;
        ui.horizontal(|ui| {
            if ui.button("Up").clicked() {
                move_delta = Some(-1);
            }
            if ui.button("Down").clicked() {
                move_delta = Some(1);
            }
            if ui
                .add_enabled(modified, egui::Button::new("Reset in all shops"))
                .on_hover_text(
                    "Restore these shop entries from the game data. Added entries are removed.",
                )
                .clicked()
            {
                reset_all = true;
            }
            if ui
                .button("Remove")
                .on_hover_text("Remove this item from every shop")
                .clicked()
            {
                remove = true;
            }
        });
        if reset_all {
            reset_item_in_all_shops(state, &name);
        } else if remove {
            remove_item_from_all_shops(state, &name);
            state.shop_all_selected = None;
        } else if let Some(delta) = move_delta {
            let mut groups: Vec<(usize, usize)> = locations
                .iter()
                .map(|(npc, node, _)| (*npc, *node))
                .collect();
            groups.sort_unstable();
            groups.dedup();
            for (npc, node) in groups {
                if let Some(node) = state
                    .dialog
                    .as_mut()
                    .and_then(|dialog| dialog.npcs.get_mut(npc))
                    .and_then(|npc| npc.nodes.get_mut(node))
                {
                    let mut lines = script_lines(node);
                    if let Some(index) = lines.iter().position(|line| parse_entry(line).1 == name) {
                        let target = index as i32 + delta;
                        if target >= 0 && (target as usize) < lines.len() {
                            lines.swap(index, target as usize);
                            set_script(node, &lines);
                        }
                    }
                }
            }
        }
    }

    fn show_all_shops(state: &mut Sas1State, ui: &mut Ui, config: &ResalinatedConfig) {
        match state.shop_all_view {
            ShopAllView::Shops => show_all_shop_items(state, ui, config),
            ShopAllView::Transmutes => show_all_transmutes(state, ui, config),
            ShopAllView::Upgrades => show_all_upgrades(state, ui, config),
        }
    }

    fn show_all_shop_items(state: &mut Sas1State, ui: &mut Ui, config: &ResalinatedConfig) {
        let needle = state.shop_all_search.trim().to_lowercase();
        let mut entries: HashMap<String, Vec<(usize, usize, usize)>> = HashMap::new();
        let mut modified_names: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        if let Some(dialog) = state.dialog.as_ref() {
            for (npc_index, npc) in dialog.npcs.iter().enumerate() {
                for (node_index, node) in npc.nodes.iter().enumerate() {
                    for (line_index, line) in script_lines(node).iter().enumerate() {
                        if is_command(line) {
                            continue;
                        }
                        let changed = line_changed(state, npc_index, node_index, line_index);
                        if state.shop_show_modified && !changed {
                            continue;
                        }
                        let (_, item_name) = parse_entry(line);
                        if !needle.is_empty()
                            && !item_name.to_lowercase().contains(&needle)
                            && !item(state, &item_name)
                                .and_then(|def| def.title.first().cloned())
                                .unwrap_or_default()
                                .to_lowercase()
                                .contains(&needle)
                        {
                            continue;
                        }
                        if changed {
                            modified_names.insert(item_name.clone());
                        }
                        entries
                            .entry(item_name)
                            .or_default()
                            .push((npc_index, node_index, line_index));
                    }
                }
            }
        }

        let mut grouped: HashMap<String, Vec<TileEntry>> = HashMap::new();
        let mut all_entries: Vec<AllShopEntry> = Vec::new();
        let mut names: Vec<String> = entries.keys().cloned().collect();
        names.sort();
        for name in names {
            let locations = entries.remove(&name).unwrap_or_default();
            let (group, display) = match item(state, &name) {
                Some(def) => (
                    loot_names::category_name(def.category).to_string(),
                    def.title
                        .first()
                        .filter(|title| !title.is_empty())
                        .cloned()
                        .unwrap_or_else(|| name.clone()),
                ),
                None => ("Unknown items".to_string(), name.clone()),
            };
            let id = all_entries.len();
            let modified = modified_names.contains(&name);
            all_entries.push(AllShopEntry {
                item: name,
                locations,
                modified,
            });
            grouped.entry(group).or_default().push(TileEntry {
                id,
                display_name: display,
                extra_lines: 0,
            });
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

        egui::Panel::right("sas1_all_shops_entry")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(320.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                show_all_shops_entry_editor(state, ui);
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(&ui.style())
                    .inner_margin(egui::Margin::same(2)),
            )
            .show(ui, |ui| {
        ui.heading("All Shops");
        ui.label(
            "Items selected here are appended to every merchant's buy menu. An optional flag gates the item behind progression.",
        );
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut state.shop_all_search);
            ui.checkbox(&mut state.shop_show_modified, "Show only modified");
            crate::tabs::multisel::mouse_help_button(ui, &[]);
            crate::tabs::multisel::indicators_help_button(ui);
            if ui
                .button("Add item")
                .on_hover_text("Add this item to every shop")
                .clicked()
            {
                state.shop_add_all = true;
                state.shop_item_picker_target = None;
                state.shop_item_picker_search.clear();
                state.shop_item_picker_focus = true;
            }
        });
        ui.separator();

        let mut gsel = std::mem::take(&mut state.shop_all_grid_sel);
        let mut selected = state
            .shop_all_selected
            .clone()
            .and_then(|name| all_entries.iter().position(|entry| entry.item == name));
        let mut many = std::collections::HashSet::new();
        tile_grid(
            ui,
            config.item_icon_size,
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
                let Some(all) = all_entries.get(entry.id) else {
                    return crate::tabs::monster_grid::placeholder_tile(ui, config.item_icon_size);
                };
                let response = item_tile(ui, state, &all.item, config.item_icon_size);
                let modified = all.modified;
                ui.set_max_width(response.rect.width());
                crate::tabs::monster_grid::wrapped_label_styled(
                    ui,
                    &entry.display_name,
                    metrics.font_size,
                    is_sel,
                    modified,
                );
                let merchants = all.locations.len();
                let cost = item(state, &all.item)
                    .map(|def| def.value)
                    .unwrap_or(0.0);
                let rect = response.rect;
                crate::tabs::multisel::paint_badge(
                    ui,
                    rect,
                    &format!("{merchants}"),
                    3,
                    egui::Color32::from_rgb(220, 220, 140),
                    None,
                );
                crate::tabs::multisel::paint_badge(
                    ui,
                    rect,
                    &format!("{:.0}", cost),
                    0,
                    egui::Color32::from_rgb(255, 220, 100),
                    None,
                );
                response
            },
        );
        state.shop_all_grid_sel = gsel;
        state.shop_all_selected =
            selected.and_then(|index| all_entries.get(index).map(|entry| entry.item.clone()));
        });
    }

    fn show_all_transmutes(state: &mut Sas1State, ui: &mut Ui, config: &ResalinatedConfig) {
        let needle = state.shop_all_search.trim().to_lowercase();
        let mut entries: Vec<String> = Vec::new();
        let mut grouped: HashMap<String, Vec<TileEntry>> = HashMap::new();
        if let Some(loot) = state.loot.as_ref() {
            for category in &loot.categories {
                for def in &category.items {
                    let Some(path) = def.upgrade_path.first() else {
                        continue;
                    };
                    if path.req_loot.is_empty() || path.out_loot.is_empty() {
                        continue;
                    }
                    let title = display_title(def);
                    if !needle.is_empty()
                        && !def.name.to_lowercase().contains(&needle)
                        && !title.to_lowercase().contains(&needle)
                    {
                        continue;
                    }
                    if state.shop_show_modified && !transmute_changed(state, &def.name) {
                        continue;
                    }
                    let id = entries.len();
                    entries.push(def.name.clone());
                    grouped
                        .entry(loot_names::category_name(def.category).to_string())
                        .or_default()
                        .push(TileEntry {
                            id,
                            display_name: title,
                            extra_lines: 0,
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

        egui::Panel::right("sas1_all_shops_entry")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(320.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                show_transmute_editor(state, ui);
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(&ui.style())
                    .inner_margin(egui::Margin::same(2)),
            )
            .show(ui, |ui| {
                ui.heading("All Transmutes");
                ui.label(
                    "Every transmutation recipe in the loot catalog. A recipe turns an item into this item by consuming the required material and the catalyst.",
                );
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.text_edit_singleline(&mut state.shop_all_search);
                    ui.checkbox(&mut state.shop_show_modified, "Show only modified");
                    crate::tabs::multisel::mouse_help_button(ui, &[]);
                    crate::tabs::multisel::indicators_help_button(ui);
                });
                ui.separator();

                let mut gsel = std::mem::take(&mut state.shop_all_grid_sel);
                let mut selected = state
                    .shop_all_selected
                    .clone()
                    .and_then(|name| entries.iter().position(|entry| *entry == name));
                let mut many = std::collections::HashSet::new();
                tile_grid(
                    ui,
                    config.item_icon_size,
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
                        let Some(name) = entries.get(entry.id) else {
                            return crate::tabs::monster_grid::placeholder_tile(
                                ui,
                                config.item_icon_size,
                            );
                        };
                        let mut response = item_tile(ui, state, name, config.item_icon_size);
                        let modified = transmute_changed(state, name);
                        ui.set_max_width(response.rect.width());
                        crate::tabs::monster_grid::wrapped_label_styled(
                            ui,
                            &entry.display_name,
                            metrics.font_size,
                            is_sel,
                            modified,
                        );
                        if let Some(def) = item(state, name)
                            && let Some(path) = def.upgrade_path.first()
                        {
                            crate::tabs::multisel::paint_badge(
                                ui,
                                response.rect,
                                &format!("x{}", path.req_count),
                                3,
                                egui::Color32::from_rgb(220, 220, 140),
                                None,
                            );
                            crate::tabs::multisel::paint_badge(
                                ui,
                                response.rect,
                                &format!("{}", path.cost),
                                0,
                                egui::Color32::from_rgb(255, 220, 100),
                                None,
                            );
                            response = response.on_hover_text(format!(
                                "{}\nMaterial: {} x{}\nCatalyst: {}\nSalt: {}",
                                entry.display_name,
                                path.req_loot,
                                path.req_count,
                                path.out_loot,
                                path.cost
                            ));
                        }
                        response
                    },
                );
                state.shop_all_grid_sel = gsel;
                state.shop_all_selected =
                    selected.and_then(|index| entries.get(index).cloned());
            });
    }

    fn show_transmute_editor(state: &mut Sas1State, ui: &mut Ui) {
        ui.heading("Transmute");
        let Some(name) = state.shop_all_selected.clone() else {
            ui.label("Select an item in All Transmutes.");
            return;
        };
        let Some(def) = state
            .loot
            .as_ref()
            .and_then(|loot| loot.find(&name))
            .cloned()
        else {
            ui.label("This item no longer exists.");
            return;
        };
        let Some(path) = def.upgrade_path.first().cloned() else {
            ui.label("This item has no transmutation recipe.");
            return;
        };
        let modified = transmute_changed(state, &name);
        let title = display_title(&def);
        if modified {
            ui.heading(egui::RichText::new(title).color(crate::tabs::monster_grid::MODIFIED_COLOR));
        } else {
            ui.heading(title);
        }
        ui.label(format!("Name: {}", def.name));
        ui.label(format!(
            "Category: {}",
            loot_names::category_name(def.category)
        ));
        ui.separator();

        ui.label("Recipe");
        let mut picker = None;
        ui.horizontal(|ui| {
            ui.label("Material:");
            match item(state, &path.req_loot) {
                Some(material) => {
                    ui.label(display_title(material));
                }
                None if path.req_loot.is_empty() => {
                    ui.label("(none)");
                }
                None => {
                    ui.colored_label(egui::Color32::YELLOW, "unknown item");
                }
            }
            if ui.button("Choose...").clicked() {
                picker = Some(TransmutePicker::Material);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Catalyst:");
            match item(state, &path.out_loot) {
                Some(catalyst) => {
                    ui.label(display_title(catalyst));
                }
                None if path.out_loot.is_empty() => {
                    ui.label("(none)");
                }
                None => {
                    ui.colored_label(egui::Color32::YELLOW, "unknown item");
                }
            }
            if ui.button("Choose...").clicked() {
                picker = Some(TransmutePicker::Catalyst);
            }
        });
        if let Some(working) = item_mut(state, &name)
            && let Some(working_path) = working.upgrade_path.first_mut()
        {
            ui.horizontal(|ui| {
                ui.label("Required count:");
                ui.add(
                    egui::DragValue::new(&mut working_path.req_count)
                        .speed(1.0)
                        .range(0..=999),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Salt cost:");
                ui.add(
                    egui::DragValue::new(&mut working_path.cost)
                        .speed(1.0)
                        .range(0..=9_999_999),
                );
            });
        }
        if let Some(picker) = picker {
            state.shop_transmute_picker = Some(TransmutePick {
                slot: picker,
                item: name.clone(),
            });
            state.shop_item_picker_search.clear();
            state.shop_item_picker_focus = true;
        }
        let vanilla = state
            .vanilla_loot
            .as_ref()
            .and_then(|loot| loot.find(&name))
            .and_then(|def| def.upgrade_path.first())
            .cloned();
        if let Some(vanilla) = vanilla
            && vanilla != path
            && ui
                .button("Reset recipe to vanilla")
                .on_hover_text("Restore the vanilla material, count, catalyst and salt cost")
                .clicked()
            && let Some(working) = item_mut(state, &name)
            && let Some(working_path) = working.upgrade_path.first_mut()
        {
            *working_path = vanilla;
        }
    }

    fn show_all_upgrades(state: &mut Sas1State, ui: &mut Ui, config: &ResalinatedConfig) {
        let needle = state.shop_all_search.trim().to_lowercase();
        let mut entries: Vec<String> = Vec::new();
        let mut grouped: HashMap<String, Vec<TileEntry>> = HashMap::new();
        if let Some(loot) = state.loot.as_ref() {
            for category in &loot.categories {
                for def in &category.items {
                    if !(0..=2).contains(&def.category) {
                        continue;
                    }
                    let title = display_title(def);
                    if !needle.is_empty()
                        && !def.name.to_lowercase().contains(&needle)
                        && !title.to_lowercase().contains(&needle)
                    {
                        continue;
                    }
                    if state.shop_show_modified && !upgrade_changed(state, &def.name) {
                        continue;
                    }
                    let id = entries.len();
                    entries.push(def.name.clone());
                    grouped
                        .entry(loot_names::category_name(def.category).to_string())
                        .or_default()
                        .push(TileEntry {
                            id,
                            display_name: title,
                            extra_lines: 0,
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

        egui::Panel::right("sas1_all_shops_entry")
            .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
            .resizable(true)
            .default_size(380.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                show_upgrade_editor(state, ui);
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::central_panel(&ui.style())
                    .inner_margin(egui::Margin::same(2)),
            )
            .show(ui, |ui| {
                ui.heading("All Upgrades");
                ui.label(
                    "Every upgradeable item. The upgrade material family comes from the item's material type; the game then picks the material tier for each upgrade level.",
                );
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.text_edit_singleline(&mut state.shop_all_search);
                    ui.checkbox(&mut state.shop_show_modified, "Show only modified");
                    crate::tabs::multisel::mouse_help_button(ui, &[]);
                    crate::tabs::multisel::indicators_help_button(ui);
                });
                ui.separator();

                let mut gsel = std::mem::take(&mut state.shop_all_grid_sel);
                let mut selected = state
                    .shop_all_selected
                    .clone()
                    .and_then(|name| entries.iter().position(|entry| *entry == name));
                let mut many = std::collections::HashSet::new();
                tile_grid(
                    ui,
                    config.item_icon_size,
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
                        let Some(name) = entries.get(entry.id) else {
                            return crate::tabs::monster_grid::placeholder_tile(
                                ui,
                                config.item_icon_size,
                            );
                        };
                        let mut response = item_tile(ui, state, name, config.item_icon_size);
                        let modified = upgrade_changed(state, name);
                        ui.set_max_width(response.rect.width());
                        crate::tabs::monster_grid::wrapped_label_styled(
                            ui,
                            &entry.display_name,
                            metrics.font_size,
                            is_sel,
                            modified,
                        );
                        if let Some(def) = item(state, name) {
                            crate::tabs::multisel::paint_badge(
                                ui,
                                response.rect,
                                &format!("T{}", def.upgrade),
                                3,
                                egui::Color32::from_rgb(220, 220, 140),
                                None,
                            );
                            response = response.on_hover_text(format!(
                                "{}\nMaterial type: {}",
                                entry.display_name,
                                upgrade_choice_label(state, def.upgrade)
                            ));
                        }
                        if state.upgrade_rules.contains_key(name) {
                            crate::tabs::multisel::paint_badge(
                                ui,
                                response.rect,
                                "C",
                                2,
                                egui::Color32::from_rgb(120, 220, 255),
                                None,
                            );
                            response = response.on_hover_text(format!(
                                "{}\nCustom upgrade levels",
                                entry.display_name
                            ));
                        }
                        response
                    },
                );
                state.shop_all_grid_sel = gsel;
                state.shop_all_selected =
                    selected.and_then(|index| entries.get(index).cloned());
            });
    }

    fn show_upgrade_editor(state: &mut Sas1State, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.heading("Upgrade");
                let Some(name) = state.shop_all_selected.clone() else {
                    ui.label("Select an item in All Upgrades.");
                    return;
                };
                let Some(def) = state
                    .loot
                    .as_ref()
                    .and_then(|loot| loot.find(&name))
                    .cloned()
                else {
                    ui.label("This item no longer exists.");
                    return;
                };
                let modified = upgrade_changed(state, &name);
                let title = display_title(&def);
                if modified {
                    ui.heading(
                        egui::RichText::new(title)
                            .color(crate::tabs::monster_grid::MODIFIED_COLOR),
                    );
                } else {
                    ui.heading(title);
                }
                ui.label(format!("Name: {}", def.name));
                ui.label(format!(
                    "Category: {}",
                    loot_names::category_name(def.category)
                ));
                ui.separator();

                let material_choices = [0, 1, 2, 4, 5];
                let mut upgrade = def.upgrade;
                ui.horizontal(|ui| {
                    ui.label("Upgrade family:");
                    egui::ComboBox::from_id_salt("sas1_upgrade_material")
                        .selected_text(upgrade_choice_label(state, upgrade))
                        .show_ui(ui, |ui| {
                            for choice in material_choices {
                                ui.selectable_value(
                                    &mut upgrade,
                                    choice,
                                    upgrade_choice_label(state, choice),
                                );
                            }
                        });
                });
                ui.label(
                    "Every level must use a material from the same family. Changing the family resets custom levels.",
                );
                if upgrade != def.upgrade {
                    if let Some(working) = item_mut(state, &name) {
                        working.upgrade = upgrade;
                    }
                    state.upgrade_rules.remove(&name);
                }
                ui.separator();

                let material_type = upgrade_material_type(upgrade);
                let defaults = state
                    .loot
                    .as_ref()
                    .and_then(|loot| {
                        crate::sas1_resalinated::default_upgrade_rule(loot, &name)
                    });
                let Some(mut rule) = state
                    .upgrade_rules
                    .get(&name)
                    .cloned()
                    .or(defaults)
                else {
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        "The material definitions for this family are missing from the catalog.",
                    );
                    return;
                };
                let custom = state.upgrade_rules.contains_key(&name);

                ui.horizontal(|ui| {
                    ui.label("Upgrade levels");
                    if custom {
                        ui.colored_label(egui::Color32::LIGHT_BLUE, "custom");
                    }
                });
                ui.label(format!(
                    "Level is the current upgrade before the step. This rule has {} level(s), so the maximum rank is +{}.",
                    rule.levels.len(),
                    rule.levels.len()
                ));
                let mut pick_level = None;
                let mut changed = false;
                egui::Grid::new("sas1_upgrade_levels")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("Level");
                        ui.label("Material");
                        ui.label("Count");
                        ui.label("Salt");
                        ui.end_row();
                        for (level, entry) in rule.levels.iter_mut().enumerate() {
                            ui.label(format!("{}", level));
                            let title = state
                                .loot
                                .as_ref()
                                .and_then(|loot| loot.categories.get(7))
                                .and_then(|category| {
                                    category
                                        .items
                                        .iter()
                                        .find(|def| def.name == entry.material)
                                })
                                .map(display_title)
                                .unwrap_or_else(|| format!("missing: {}", entry.material));
                            if ui
                                .button(title)
                                .on_hover_text("Change the material for this level")
                                .clicked()
                            {
                                pick_level = Some(level);
                            }
                            if ui
                                .add(
                                    egui::DragValue::new(&mut entry.count)
                                        .speed(1.0)
                                        .range(0..=999),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            if ui
                                .add(
                                    egui::DragValue::new(&mut entry.salt)
                                        .speed(50.0)
                                        .range(0..=99_999_999),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();
                        }
                    });
                ui.horizontal(|ui| {
                    if ui
                        .button("Add level")
                        .on_hover_text("Add another upgrade step after the last level")
                        .clicked()
                    {
                        let mut next = rule.levels.last().cloned().unwrap_or_default();
                        next.count = 1;
                        next.salt = 0;
                        rule.levels.push(next);
                        changed = true;
                    }
                    if ui
                        .add_enabled(
                            rule.levels.len() > 1,
                            egui::Button::new("Remove last level"),
                        )
                        .on_hover_text("Remove the last upgrade step from this item")
                        .clicked()
                    {
                        rule.levels.pop();
                        changed = true;
                    }
                });
                if let Some(level) = pick_level {
                    state.shop_upgrade_material_pick =
                        Some(UpgradeMaterialPick {
                            item: name.clone(),
                            level,
                            material_type,
                        });
                    state.shop_upgrade_material_search.clear();
                }
                if changed {
                    state.upgrade_rules.insert(name.clone(), rule);
                }
                ui.label(
                    "Custom material choices, counts and salt costs are applied by SaS1Resalter. Without the updated plugin the game uses its hardcoded tier materials and costs.",
                );
                if custom
                    && state.root.is_some()
                    && !state.loader_installed_cached()
                {
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        "SaS1Resalter is not installed in BepInEx/plugins.",
                    );
                }
                ui.separator();

                let vanilla_upgrade = state
                    .vanilla_loot
                    .as_ref()
                    .and_then(|loot| loot.find(&name))
                    .map(|def| def.upgrade);
                let can_reset_family =
                    vanilla_upgrade.is_some_and(|vanilla| vanilla != def.upgrade);
                ui.horizontal(|ui| {
                    if custom && ui.button("Reset levels to vanilla").clicked() {
                        state.upgrade_rules.remove(&name);
                    }
                    if can_reset_family
                        && ui.button("Reset family to vanilla").clicked()
                    {
                        if let (Some(vanilla), Some(working)) =
                            (vanilla_upgrade, item_mut(state, &name))
                        {
                            working.upgrade = vanilla;
                        }
                        state.upgrade_rules.remove(&name);
                    }
                });
            });
    }

    fn show_new_upgrade_material(
        state: &mut Sas1State,
        ctx: &egui::Context,
        config: &ResalinatedConfig,
    ) {
        let Some(mut dialog) = state.shop_new_upgrade_material.clone() else {
            return;
        };
        let mut open = true;
        let mut create = false;
        let mut open_game_icons = false;
        let mut open_custom_icons = false;
        egui::Window::new("New upgrade material")
            .open(&mut open)
            .resizable(true)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Family: {}",
                    material_type_label(dialog.material_type)
                ));
                ui.label(
                    "The new item is appended to category 7 and can be used by this material family.",
                );
                ui.separator();
                ui.label("The internal name cannot contain spaces.");
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut dialog.name);
                });
                ui.horizontal(|ui| {
                    ui.label("Title:");
                    ui.text_edit_singleline(&mut dialog.title);
                });
                ui.horizontal(|ui| {
                    ui.label("Icon:");
                    ui.add(
                        egui::DragValue::new(&mut dialog.img)
                            .speed(1.0)
                            .range(0..=9999),
                    );
                    if ui
                        .button("Pick icon")
                        .on_hover_text("Choose a vanilla game icon, grouped by item type")
                        .clicked()
                    {
                        dialog.picking_icon = true;
                        open_game_icons = true;
                    }
                    let has_custom = state.image_editor.capacity > 0
                        && !state.image_editor.icons.is_empty();
                    if ui
                        .add_enabled(has_custom, egui::Button::new("Pick custom icon"))
                        .on_hover_text(
                            "Choose an icon imported in the Item Icons tab, grouped by atlas row",
                        )
                        .clicked()
                    {
                        dialog.picking_icon = true;
                        open_custom_icons = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Preview:");
                    image_tile(ui, state, dialog.img, config.item_icon_size);
                });
                ui.label(
                    "Icon is an atlas index. After creating the item, edit it in the Items tab to change its other fields.",
                );
                if let Some(error) = &dialog.error {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
                ui.separator();
                if ui.button("Create material").clicked() {
                    create = true;
                }
            });
        if !open {
            if dialog.picking_icon {
                state.icon_picker.open = false;
            }
            state.shop_new_upgrade_material = None;
            return;
        }
        if dialog.picking_icon {
            if open_game_icons {
                state.icon_picker.open_game();
            }
            if open_custom_icons {
                state.icon_picker.open_custom();
            }
            let groups = shop_icon_groups(state);
            if let Some(img) = crate::tabs::icon_picker::show(
                ctx,
                &mut state.icon_picker,
                state.item_atlas.as_ref(),
                Some(&state.image_editor),
                &groups,
                dialog.img,
            ) {
                dialog.img = img;
                dialog.picking_icon = false;
            } else if !state.icon_picker.open {
                dialog.picking_icon = false;
            }
        }
        if create {
            let source = state.loot.as_ref().and_then(|loot| {
                let rule = crate::sas1_resalinated::upgrade_rule_for(
                    loot,
                    &state.upgrade_rules,
                    &dialog.item,
                )?;
                let material = &rule.levels.get(dialog.level)?.material;
                loot.categories
                    .get(7)?
                    .items
                    .iter()
                    .find(|def| &def.name == material)
                    .cloned()
            });
            let result = match state.loot.as_mut() {
                Some(loot) => crate::sas1_resalinated::add_custom_upgrade_material(
                    loot,
                    dialog.material_type,
                    &dialog.name,
                    &dialog.title,
                    dialog.img,
                    source.as_ref(),
                ),
                None => Err("No loot catalog loaded.".to_string()),
            };
            match result {
                Ok(_) => {
                    let target = UpgradeMaterialPick {
                        item: dialog.item.clone(),
                        level: dialog.level,
                        material_type: dialog.material_type,
                    };
                    let material_name = dialog.name.trim().to_string();
                    apply_upgrade_material_choice(state, &target, &material_name);
                    state.shop_new_upgrade_material = None;
                    state.shop_upgrade_material_pick = None;
                    state.shop_upgrade_material_search.clear();
                    state.icon_picker.open = false;
                }
                Err(error) => {
                    dialog.error = Some(error);
                    state.shop_new_upgrade_material = Some(dialog);
                }
            }
        } else {
            state.shop_new_upgrade_material = Some(dialog);
        }
    }

    fn apply_upgrade_material_choice(
        state: &mut Sas1State,
        target: &UpgradeMaterialPick,
        material_name: &str,
    ) {
        let Some(loot) = state.loot.as_ref() else {
            return;
        };
        let Some(mut rule) =
            crate::sas1_resalinated::upgrade_rule_for(loot, &state.upgrade_rules, &target.item)
        else {
            return;
        };
        if let Some(level) = rule.levels.get_mut(target.level) {
            level.material = material_name.to_string();
        }
        state.upgrade_rules.insert(target.item.clone(), rule);
    }

    fn display_title(def: &sas_parser::sas1::LootDef) -> String {
        def.title
            .first()
            .filter(|title| !title.is_empty())
            .cloned()
            .unwrap_or_else(|| def.name.clone())
    }

    fn item_mut<'a>(
        state: &'a mut Sas1State,
        name: &str,
    ) -> Option<&'a mut sas_parser::sas1::LootDef> {
        state
            .loot
            .as_mut()?
            .categories
            .iter_mut()
            .flat_map(|category| category.items.iter_mut())
            .find(|def| def.name == name)
    }

    fn transmute_changed(state: &Sas1State, name: &str) -> bool {
        let Some(working) = state.loot.as_ref().and_then(|loot| loot.find(name)) else {
            return false;
        };
        let Some(vanilla) = state.vanilla_loot.as_ref().and_then(|loot| loot.find(name)) else {
            return true;
        };
        working.upgrade_path.first() != vanilla.upgrade_path.first()
    }

    fn upgrade_changed(state: &Sas1State, name: &str) -> bool {
        if state.upgrade_rules.contains_key(name) {
            return true;
        }
        let Some(working_upgrade) = state
            .loot
            .as_ref()
            .and_then(|loot| loot.find(name))
            .map(|def| def.upgrade)
        else {
            return false;
        };
        let Some(vanilla_loot) = state.vanilla_loot.as_ref() else {
            return true;
        };
        let Some(vanilla_upgrade) = vanilla_loot.find(name).map(|def| def.upgrade) else {
            return true;
        };
        if working_upgrade != vanilla_upgrade {
            return true;
        }
        let Some(working_loot) = state.loot.as_ref() else {
            return false;
        };
        (0..7).any(|level| {
            let working = upgrade_material_def_in(working_loot, working_upgrade, level);
            let vanilla = upgrade_material_def_in(vanilla_loot, vanilla_upgrade, level);
            working.map(|def| (def.name.clone(), def.loot_type, def.flags))
                != vanilla.map(|def| (def.name.clone(), def.loot_type, def.flags))
        })
    }

    fn upgrade_material_def_in<'a>(
        loot: &'a sas_parser::sas1::LootCatalog,
        upgrade: i32,
        level: i32,
    ) -> Option<&'a sas_parser::sas1::LootDef> {
        upgrade_material_for_tier(
            loot,
            upgrade_material_type(upgrade),
            upgrade_material_level(level),
        )
    }

    fn material_type_label(material_type: i32) -> &'static str {
        match material_type {
            0 => "Red carbon",
            1 => "Blue drowned",
            2 => "Normal",
            3 => "Black (unused)",
            4 => "Kraekan",
            5 => "Amber (unused)",
            6 => "Beastly",
            _ => "Unknown",
        }
    }

    fn upgrade_choice_label(state: &Sas1State, upgrade: i32) -> String {
        let family = loot_names::upgrade_material_name(upgrade);
        let family = if family.is_empty() { "Unknown" } else { family };
        match state
            .loot
            .as_ref()
            .and_then(|loot| upgrade_material_for_tier(loot, upgrade_material_type(upgrade), 0))
        {
            Some(material) => format!("{} ({})", family, display_title(material)),
            None => format!("{} (missing tier 0)", family),
        }
    }

    fn show_add_item_picker(
        state: &mut Sas1State,
        ctx: &egui::Context,
        config: &ResalinatedConfig,
    ) {
        if state.shop_item_picker_target.is_none()
            && !state.shop_add_all
            && state.shop_transmute_picker.is_none()
        {
            return;
        }
        let target = state.shop_item_picker_target;
        let add_all = state.shop_add_all;
        let transmute = state.shop_transmute_picker.clone();
        let title = match &transmute {
            Some(target) => match target.slot {
                TransmutePicker::Material => "Choose material",
                TransmutePicker::Catalyst => "Choose catalyst",
            },
            None => "Add item",
        };
        let mut open = true;
        let mut chosen = None;
        egui::Window::new(title)
            .open(&mut open)
            .resizable(true)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Search");
                    let response = ui.text_edit_singleline(&mut state.shop_item_picker_search);
                    if state.shop_item_picker_focus {
                        response.request_focus();
                        state.shop_item_picker_focus = false;
                    }
                });
                ui.separator();
                let needle = state.shop_item_picker_search.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(460.0)
                    .show(ui, |ui| {
                        if let Some(loot) = state.loot.as_ref() {
                            for def in loot.flat_iter() {
                                let title = def
                                    .title
                                    .first()
                                    .filter(|title| !title.is_empty())
                                    .cloned()
                                    .unwrap_or_else(|| def.name.clone());
                                if !needle.is_empty()
                                    && !def.name.to_lowercase().contains(&needle)
                                    && !title.to_lowercase().contains(&needle)
                                {
                                    continue;
                                }
                                ui.horizontal(|ui| {
                                    let icon =
                                        item_tile(ui, state, &def.name, config.item_icon_size);
                                    if icon.clicked()
                                        || ui
                                            .selectable_label(
                                                false,
                                                format!("{} ({})", title, def.name),
                                            )
                                            .clicked()
                                    {
                                        chosen = Some(def.name.clone());
                                    }
                                });
                            }
                        }
                    });
            });
        if !open {
            state.shop_item_picker_target = None;
            state.shop_add_all = false;
            state.shop_transmute_picker = None;
            return;
        }
        if let Some(name) = chosen {
            if let Some(target) = transmute {
                apply_transmute_pick(state, &target, &name);
            } else if add_all {
                add_item_to_all_shops(state, &name);
            } else if let Some((npc_index, node_index)) = target {
                add_item_to_node(state, npc_index, node_index, name);
            }
            state.shop_item_picker_target = None;
            state.shop_add_all = false;
            state.shop_transmute_picker = None;
            state.shop_item_picker_search.clear();
        }
    }

    fn apply_transmute_pick(state: &mut Sas1State, target: &TransmutePick, name: &str) {
        let Some(working) = item_mut(state, &target.item) else {
            return;
        };
        let Some(path) = working.upgrade_path.first_mut() else {
            return;
        };
        match target.slot {
            TransmutePicker::Material => path.req_loot = name.to_string(),
            TransmutePicker::Catalyst => path.out_loot = name.to_string(),
        }
    }

    fn show_upgrade_material_picker(
        state: &mut Sas1State,
        ctx: &egui::Context,
        config: &ResalinatedConfig,
    ) {
        let Some(target) = state.shop_upgrade_material_pick.clone() else {
            return;
        };
        let current_material = state
            .loot
            .as_ref()
            .and_then(|loot| {
                crate::sas1_resalinated::upgrade_rule_for(loot, &state.upgrade_rules, &target.item)
            })
            .and_then(|rule| {
                rule.levels
                    .get(target.level)
                    .map(|entry| entry.material.clone())
            });
        let mut open = true;
        let mut chosen = None;
        let mut new_material = false;
        egui::Window::new("Choose upgrade material")
            .open(&mut open)
            .resizable(true)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Level {} uses materials from the {} family.",
                    target.level,
                    material_type_label(target.material_type)
                ));
                ui.label(
                    "Every level must use the same family. Create a custom material to add a new item to this family.",
                );
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.text_edit_singleline(&mut state.shop_upgrade_material_search);
                });
                if ui.button("New material...").clicked() {
                    new_material = true;
                }
                ui.separator();
                let needle = state.shop_upgrade_material_search.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(460.0)
                    .show(ui, |ui| {
                        let Some(loot) = state.loot.as_ref() else {
                            return;
                        };
                        let Some(category) = loot.categories.get(7) else {
                            ui.label("This catalog has no category 7.");
                            return;
                        };
                        let mut any = false;
                        for def in &category.items {
                            if def.loot_type != target.material_type
                                || !crate::sas1_resalinated::is_upgrade_material(def)
                            {
                                continue;
                            }
                            let title = display_title(def);
                            if !needle.is_empty()
                                && !def.name.to_lowercase().contains(&needle)
                                && !title.to_lowercase().contains(&needle)
                            {
                                continue;
                            }
                            any = true;
                            let is_current =
                                current_material.as_deref() == Some(def.name.as_str());
                            let tier = if def.flags
                                >= crate::sas1_resalinated::CUSTOM_MATERIAL_FLAG_BASE
                            {
                                "custom".to_string()
                            } else {
                                format!("tier {}", def.flags)
                            };
                            ui.horizontal(|ui| {
                                let icon =
                                    image_tile(ui, state, def.img, config.item_icon_size);
                                let label = format!("{}  ({})", title, tier);
                                if icon.clicked()
                                    || ui.selectable_label(is_current, label).clicked()
                                {
                                    chosen = Some(def.name.clone());
                                }
                            });
                        }
                        if !any {
                            ui.label(
                                "No materials for this family yet. Use New material... to create one.",
                            );
                        }
                    });
            });
        if !open {
            state.shop_upgrade_material_pick = None;
            state.shop_upgrade_material_search.clear();
            return;
        }
        if new_material {
            let source = state.loot.as_ref().and_then(|loot| {
                let rule = crate::sas1_resalinated::upgrade_rule_for(
                    loot,
                    &state.upgrade_rules,
                    &target.item,
                )?;
                let material = &rule.levels.get(target.level)?.material;
                loot.categories
                    .get(7)?
                    .items
                    .iter()
                    .find(|def| &def.name == material)
                    .cloned()
            });
            let (name, title) = next_custom_material_name(state.loot.as_ref());
            state.shop_new_upgrade_material =
                Some(crate::sas1_resalinated::NewUpgradeMaterialState {
                    item: target.item.clone(),
                    level: target.level,
                    material_type: target.material_type,
                    name,
                    title,
                    img: source.as_ref().map(|def| def.img).unwrap_or(0),
                    picking_icon: false,
                    error: None,
                });
            state.shop_upgrade_material_pick = None;
            state.shop_upgrade_material_search.clear();
        } else if let Some(name) = chosen {
            apply_upgrade_material_choice(state, &target, &name);
            state.shop_upgrade_material_pick = None;
            state.shop_upgrade_material_search.clear();
        }
    }

    fn next_custom_material_name(loot: Option<&sas_parser::sas1::LootCatalog>) -> (String, String) {
        let mut number = 1;
        loop {
            let name = format!("custom_upgrade_{number}");
            let free = loot.map_or(true, |loot| loot.flat_iter().all(|def| def.name != name));
            if free {
                return (name, format!("Custom Material {number}"));
            }
            number += 1;
        }
    }

    fn add_item_to_all_shops(state: &mut Sas1State, name: &str) {
        let Some(dialog) = state.dialog.as_mut() else {
            return;
        };
        for npc in &mut dialog.npcs {
            for node in &mut npc.nodes {
                let mut lines = script_lines(node);
                if lines.is_empty() || lines.iter().all(|line| is_command(line)) {
                    continue;
                }
                if lines.iter().any(|line| parse_entry(line).1 == name) {
                    continue;
                }
                lines.push(name.to_string());
                set_script(node, &lines);
            }
        }
    }

    fn reset_item_in_all_shops(state: &mut Sas1State, name: &str) {
        let locations = all_shop_locations(state, name);
        let mut by_node: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (npc, node, line) in locations {
            by_node.entry((npc, node)).or_default().push(line);
        }
        for ((npc_index, node_index), mut line_indices) in by_node {
            line_indices.sort_unstable();
            line_indices.reverse();
            let Some(working_npc) = state
                .dialog
                .as_ref()
                .and_then(|dialog| dialog.npcs.get(npc_index))
            else {
                continue;
            };
            let working_npc_name = working_npc.name.clone();
            let Some(working_node) = working_npc.nodes.get(node_index) else {
                continue;
            };
            let working_node_name = working_node.name.clone();
            let vanilla_lines = state
                .vanilla_dialog
                .as_ref()
                .and_then(|dialog| dialog.find_npc(&working_npc_name))
                .and_then(|npc| npc.nodes.iter().find(|node| node.name == working_node_name))
                .map(|node| node.store_script.clone())
                .unwrap_or_default();
            if let Some(node) = state
                .dialog
                .as_mut()
                .and_then(|dialog| dialog.npcs.get_mut(npc_index))
                .and_then(|npc| npc.nodes.get_mut(node_index))
            {
                let mut lines = script_lines(node);
                for line_index in line_indices {
                    if line_index >= lines.len() {
                        continue;
                    }
                    match vanilla_lines
                        .iter()
                        .find(|line| parse_entry(line).1 == name)
                    {
                        Some(vanilla) => lines[line_index] = vanilla.clone(),
                        None => {
                            lines.remove(line_index);
                        }
                    }
                }
                set_script(node, &lines);
            }
        }
        state.shop_all_grid_sel.reset_gesture();
    }

    fn remove_item_from_all_shops(state: &mut Sas1State, name: &str) {
        let Some(dialog) = state.dialog.as_mut() else {
            return;
        };
        for npc in &mut dialog.npcs {
            for node in &mut npc.nodes {
                let lines = script_lines(node);
                let filtered: Vec<String> = lines
                    .iter()
                    .filter(|line| parse_entry(line).1 != name)
                    .cloned()
                    .collect();
                if filtered.len() != lines.len() {
                    set_script(node, &filtered);
                }
            }
        }
    }

    fn add_item_to_node(state: &mut Sas1State, npc_index: usize, node_index: usize, name: String) {
        let Some(node) = state
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.npcs.get_mut(npc_index))
            .and_then(|npc| npc.nodes.get_mut(node_index))
        else {
            return;
        };
        let mut lines = script_lines(node);
        if !lines.iter().any(|line| {
            let (_, item_name) = parse_entry(line);
            item_name == name
        }) {
            lines.push(name);
            set_script(node, &lines);
        }
    }

    fn reset_node(state: &mut Sas1State, npc_index: usize, node_index: usize) {
        let Some(working_npc) = state
            .dialog
            .as_ref()
            .and_then(|dialog| dialog.npcs.get(npc_index))
        else {
            return;
        };
        let Some(working_node) = working_npc.nodes.get(node_index) else {
            return;
        };
        let npc_name = working_npc.name.clone();
        let node_name = working_node.name.clone();
        let vanilla_node = state
            .vanilla_dialog
            .as_ref()
            .and_then(|dialog| dialog.find_npc(&npc_name))
            .and_then(|npc| npc.nodes.iter().find(|node| node.name == node_name))
            .cloned();
        let Some(vanilla_node) = vanilla_node else {
            return;
        };
        if let Some(node) = state
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.npcs.get_mut(npc_index))
            .and_then(|npc| npc.nodes.get_mut(node_index))
        {
            node.store_script = vanilla_node.store_script;
            node.store_script_raw = vanilla_node.store_script_raw;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use sas_parser::sas1::dialog::{DialogCatalog, DialogNode, NpcDialog};

        fn state_with(vanilla: Vec<&str>, working: Vec<&str>) -> Sas1State {
            let make = |lines: Vec<&str>| DialogCatalog {
                npcs: vec![NpcDialog {
                    name: "merchant".into(),
                    nodes: vec![DialogNode {
                        name: "store".into(),
                        store_script: lines.into_iter().map(str::to_string).collect(),
                        ..Default::default()
                    }],
                }],
            };
            let mut state = Sas1State::default();
            state.dialog = Some(make(working));
            state.vanilla_dialog = Some(make(vanilla));
            state
        }

        fn working_lines(state: &Sas1State) -> Vec<String> {
            script_lines(&state.dialog.as_ref().unwrap().npcs[0].nodes[0])
        }

        #[test]
        fn vanilla_entry_line_matches_by_index_or_item_name() {
            let state = state_with(vec!["sword_a", "shield_a"], vec!["5:sword_a", "shield_a"]);
            assert_eq!(
                vanilla_entry_line(&state, 0, 0, 0, "sword_a").as_deref(),
                Some("sword_a")
            );

            let moved = state_with(vec!["sword_a", "shield_a"], vec!["shield_a", "sword_a"]);
            assert_eq!(
                vanilla_entry_line(&moved, 0, 0, 1, "sword_a").as_deref(),
                Some("sword_a")
            );
            assert_eq!(vanilla_entry_line(&state, 0, 0, 2, "added"), None);
        }

        #[test]
        fn resetting_shop_entries_restores_lines_and_removes_added_ones() {
            let mut state = state_with(
                vec!["sword_a", "shield_a"],
                vec!["5:sword_a", "shield_a", "added"],
            );
            reset_item_in_all_shops(&mut state, "sword_a");
            assert_eq!(working_lines(&state), vec!["sword_a", "shield_a", "added"]);
            reset_item_in_all_shops(&mut state, "added");
            assert_eq!(working_lines(&state), vec!["sword_a", "shield_a"]);
        }
    }
}
