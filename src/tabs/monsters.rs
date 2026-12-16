use crate::app::ResalinatedApp;
use crate::atlas::HitboxPreview;
use crate::tabs::icon_picker;
use crate::tabs::picker::ChoiceEntry;
use crate::tabs::utils::{CHANGED_COLOR, field_row};
use eframe::egui;
use egui::Ui;
use sas_parser::monster_catalog::{MonsterCatalog, MonsterDef, MonsterFieldValue};
use sas_parser::monster_names;
use std::collections::{BTreeMap, HashMap};

const TAG_SAS1_MONSTER_TYPE: &str = "monster_sas1_type";
const TAG_SAS2_MONSTER_TYPE: &str = "monster_sas2_type";
const TAG_SAS2_MONSTER_SUBTYPE: &str = "monster_sas2_subtype";

fn sas1_monster_type_entries() -> Vec<ChoiceEntry> {
    [
        "NPC",
        "Monster",
        "Chest",
        "Switch",
        "Tripwire",
        "Trap",
        "Destructible Trap",
        "Critter",
        "Mimic",
        "Extractable",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, name)| ChoiceEntry::new(index as i32, name))
    .collect()
}

fn sas2_monster_type_entries() -> Vec<ChoiceEntry> {
    (0..=7)
        .map(|value| ChoiceEntry::new(value, monster_names::get_monster_type_name(value)))
        .collect()
}

fn sas2_monster_subtype_entries(
    working: Option<&MonsterCatalog>,
    vanilla: Option<&MonsterCatalog>,
) -> Vec<ChoiceEntry> {
    let mut groups: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for catalog in [vanilla, working].into_iter().flatten() {
        for monster in &catalog.monsters {
            let names = groups.entry(monster.sub_type).or_default();
            if names.len() < 4 && !names.contains(&monster.name) {
                names.push(monster.name.clone());
            }
        }
    }
    groups
        .into_iter()
        .map(|(value, names)| {
            ChoiceEntry::new(value, format!("Subtype {}", value)).with_detail(names.join(", "))
        })
        .collect()
}

#[derive(Default)]
struct MonsterDefPickerRequests {
    type_picker: bool,
    subtype_picker: bool,
    icon_picker: bool,
    alt_icon_picker: bool,
}

/// Return a monster name not already used in the catalog (appends _1, _2, ... on collision).
fn next_unique_monster_name(catalog: &MonsterCatalog, base: &str) -> String {
    let exists = |n: &str| catalog.monsters.iter().any(|m| m.name == n);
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

/// Append a monster def, keep the name index in sync, select it, and clear filters so it shows.
fn add_monster(app: &mut ResalinatedApp, def: MonsterDef) {
    if let Some(cat) = app.working_monster_catalog.as_mut() {
        let idx = cat.monsters.len();
        cat.by_name.insert(def.name.clone(), idx as i32);
        cat.monsters.push(def);
        app.selected_monster_idx = Some(idx);
        app.monster_search_filter.clear();
        app.show_only_changed_monsters = false;
    }
}

/// Create a blank monster.
/// Title/description keep exactly 20 slots so the binary layout stays valid; everything else starts neutral and is filled in via the editor.
fn create_blank_monster(app: &mut ResalinatedApp) {
    let name = app
        .working_monster_catalog
        .as_ref()
        .map(|c| next_unique_monster_name(c, "new_monster"))
        .unwrap_or_else(|| "new_monster".to_string());

    let def = MonsterDef {
        name,
        titles: vec![String::new(); 20],
        descriptions: vec![String::new(); 20],
        type_: 0,
        sub_type: 0,
        cost: 0.0,
        img: -1,
        alt_img: -1,
        texture: String::new(),
        def: String::new(),
        box_width: 64,
        box_height: 96,
        box_sub_height: 0,
        shadow_width: 48,
        shadow_height: 16,
        fields: Vec::new(),
        flags: Vec::new(),
    };
    add_monster(app, def);
}

/// Remove the selected monster from the working catalog and reindex.
/// Vanilla monsters removed here are recorded as deletions on save, so they also drop out of the applied catalog.
fn delete_selected_monster(app: &mut ResalinatedApp) {
    let Some(idx) = app.selected_monster_idx else {
        return;
    };
    let removed_name = app
        .working_monster_catalog
        .as_ref()
        .and_then(|c| c.monsters.get(idx))
        .map(|d| d.name.clone());
    if let Some(cat) = app.working_monster_catalog.as_mut() {
        if idx >= cat.monsters.len() {
            return;
        }
        cat.monsters.remove(idx);
        cat.by_name.clear();
        for (i, d) in cat.monsters.iter().enumerate() {
            cat.by_name.insert(d.name.clone(), i as i32);
        }
    }
    if let Some(name) = removed_name {
        app.monster_disabled.remove(&name);
    }
    app.selected_monster_idx = None;
}

/// Clone the selected monster under a new unique "<name>_copy" name (full structure preserved).
fn clone_selected_monster(app: &mut ResalinatedApp) {
    // Clone every multi-selected monster (or just the single selection when none).
    let sources: Vec<usize> = if app.selected_monster_idxs.len() > 1 {
        let mut v: Vec<usize> = app.selected_monster_idxs.iter().copied().collect();
        v.sort_unstable();
        v
    } else {
        app.selected_monster_idx.into_iter().collect()
    };
    if sources.is_empty() {
        return;
    }
    let new_defs = {
        let Some(cat) = app.working_monster_catalog.as_ref() else {
            return;
        };
        sources
            .iter()
            .filter_map(|&idx| {
                let src = cat.monsters.get(idx)?;
                let mut def = src.clone();
                def.name = next_unique_monster_name(cat, &format!("{}_copy", src.name));
                Some(def)
            })
            .collect::<Vec<_>>()
    };
    for def in new_defs {
        add_monster(app, def);
    }
}

/// True when the monster differs from its vanilla definition.
fn sas2_monster_modified(vanilla: Option<&MonsterCatalog>, def: &MonsterDef) -> bool {
    let Some(vanilla) = vanilla else {
        return true;
    };
    let Some(&index) = vanilla.by_name.get(&def.name) else {
        return true;
    };
    def.to_bytes().ok() != vanilla.monsters[index as usize].to_bytes().ok()
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    if app.working_monster_catalog.is_none() {
        ui.label("No monster catalog loaded.");
        return;
    }

    let full_width = ui.available_width();
    let min_size = 250.0;
    let panel_width = if app.config.monsters_details_panel_width > 0.0 {
        app.config.monsters_details_panel_width.max(min_size)
    } else {
        full_width * 0.5
    };

    // Candidates for "Copy logic from" (name, display, type, subtype).
    let copy_candidates: Vec<(String, String, i32, i32)> = app
        .working_monster_catalog
        .as_ref()
        .map(|c| {
            c.monsters
                .iter()
                .map(|d| {
                    let display = d
                        .titles
                        .first()
                        .filter(|t| !t.is_empty())
                        .cloned()
                        .unwrap_or_else(|| d.name.clone());
                    (d.name.clone(), display, d.type_, d.sub_type)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut request_copy_picker = false;
    let mut picker_requests = MonsterDefPickerRequests::default();

    // Assemble the selected monster's sprite (with origin) for the hitbox overlay, before the detail panel borrows the catalog mutably.
    let hitbox_preview: Option<HitboxPreview> = app.selected_monster_idx.and_then(|idx| {
        let names = app
            .working_monster_catalog
            .as_ref()
            .and_then(|c| c.monsters.get(idx))
            .map(|d| (d.def.clone(), d.texture.clone()));
        match names {
            Some((def_name, texture)) if !def_name.is_empty() && !texture.is_empty() => app
                .monster_texture_cache
                .get_idle_with_origin(ui.ctx(), &def_name, &texture),
            _ => None,
        }
    });

    // Right panel: editor
    let right_panel = egui::Panel::right("monster_details")
        .resizable(true)
        .default_size(panel_width)
        .min_size(min_size)
        .max_size(full_width * 0.8)
        .size_range(min_size..=full_width * 0.8)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Multi-selection: edit the common fields of every selected monster.
            let multi: Vec<usize> = app.selected_monster_idxs.iter().copied().collect();
            if multi.len() > 1 {
                ui.heading("Edit Selected Monsters");
                ui.label(format!("{} monsters selected", multi.len()));
                ui.add_space(4.0);

                // Name / Cost apply to every selected monster.
                let first_name = app
                    .working_monster_catalog
                    .as_ref()
                    .and_then(|c| c.monsters.get(multi[0]))
                    .map(|d| d.name.clone())
                    .unwrap_or_default();
                let first_cost = app
                    .working_monster_catalog
                    .as_ref()
                    .and_then(|c| c.monsters.get(multi[0]))
                    .map(|d| d.cost)
                    .unwrap_or(0.0);

                let mut name = first_name;
                let mut cost = first_cost;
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

                if name_changed || cost_changed {
                    if let Some(cat) = app.working_monster_catalog.as_mut() {
                        for &idx in &multi {
                            if let Some(d) = cat.monsters.get_mut(idx) {
                                if name_changed {
                                    d.name = name.clone();
                                }
                                if cost_changed {
                                    d.cost = cost;
                                }
                            }
                        }
                        if name_changed {
                            cat.by_name.clear();
                            for (i, d) in cat.monsters.iter().enumerate() {
                                cat.by_name.insert(d.name.clone(), i as i32);
                            }
                        }
                    }
                }
                ui.add_space(4.0);
                if ui.button("Remove all selected").clicked() {
                    let mut to_remove = multi.clone();
                    to_remove.sort_unstable();
                    to_remove.reverse();
                    if let Some(cat) = app.working_monster_catalog.as_mut() {
                        for idx in &to_remove {
                            if *idx < cat.monsters.len() {
                                let name = cat.monsters[*idx].name.clone();
                                cat.monsters.remove(*idx);
                                app.monster_disabled.remove(&name);
                            }
                        }
                        cat.by_name.clear();
                        for (i, d) in cat.monsters.iter().enumerate() {
                            cat.by_name.insert(d.name.clone(), i as i32);
                        }
                    }
                    app.selected_monster_idxs.clear();
                    app.selected_monster_idx = None;
                }
                ui.separator();
                // With a multi-selection active, hide the single-monster editor so it doesn't give the false impression that changes apply to one monster.
                return;
            }

            if let Some(idx) = app.selected_monster_idx {
                let vanilla_def = app
                    .vanilla_monster_catalog
                    .as_ref()
                    .and_then(|vc| {
                        app.working_monster_catalog
                            .as_ref()
                            .unwrap()
                            .monsters
                            .get(idx)
                            .and_then(|def| {
                                vc.by_name.get(&def.name).map(|&i| &vc.monsters[i as usize])
                            })
                    })
                    .cloned();
                let mut clone_requested = false;
                if let Some(def) = app
                    .working_monster_catalog
                    .as_mut()
                    .unwrap()
                    .monsters
                    .get_mut(idx)
                {
                    show_monsterdef_editor(
                        ui,
                        def,
                        vanilla_def.as_ref(),
                        hitbox_preview.as_ref(),
                        &mut app.monster_field_mults,
                        &mut request_copy_picker,
                        &mut app.drops_clipboard,
                        &mut app.drops_copy_picker_open,
                        &mut app.copy_picker_search,
                        &mut app.copy_picker_focus,
                        &mut app.drop_item_picker_target,
                        &mut app.drop_item_picker_focus,
                        &mut picker_requests,
                        &mut app.monster_text_picker,
                        &mut clone_requested,
                        &mut app.monster_language,
                        app.config.show_unused_language_slots,
                        app.config.drag_value_sensitivity,
                        app.config.sidebar_font_size,
                    );
                } else {
                    ui.label("Invalid selection.");
                }
                if clone_requested {
                    clone_selected_monster(app);
                }
            } else {
                ui.label("Select a monster to edit.");
            }
        });

    if picker_requests.type_picker {
        let current = app
            .selected_monster_idx
            .and_then(|idx| {
                app.working_monster_catalog
                    .as_ref()
                    .and_then(|catalog| catalog.monsters.get(idx))
            })
            .map(|def| def.type_);
        app.choice_picker.open(
            TAG_SAS2_MONSTER_TYPE,
            "Pick monster type",
            sas2_monster_type_entries(),
            current,
            None,
        );
    }
    if picker_requests.subtype_picker {
        let current = app
            .selected_monster_idx
            .and_then(|idx| {
                app.working_monster_catalog
                    .as_ref()
                    .and_then(|catalog| catalog.monsters.get(idx))
            })
            .map(|def| def.sub_type);
        let entries = sas2_monster_subtype_entries(
            app.working_monster_catalog.as_ref(),
            app.vanilla_monster_catalog.as_ref(),
        );
        app.choice_picker.open(
            TAG_SAS2_MONSTER_SUBTYPE,
            "Pick monster subtype",
            entries,
            current,
            None,
        );
    }
    if app.choice_picker.open {
        if let Some(result) = app.choice_picker.show(ui.ctx()) {
            if let Some(idx) = app.selected_monster_idx
                && let Some(def) = app
                    .working_monster_catalog
                    .as_mut()
                    .and_then(|catalog| catalog.monsters.get_mut(idx))
            {
                match result.tag {
                    TAG_SAS2_MONSTER_TYPE => def.type_ = result.value,
                    TAG_SAS2_MONSTER_SUBTYPE => def.sub_type = result.value,
                    _ => {}
                }
            }
        }
    }
    if (picker_requests.icon_picker || picker_requests.alt_icon_picker)
        && let Some(idx) = app.selected_monster_idx
    {
        app.monster_icon_picker = Some((idx, picker_requests.alt_icon_picker));
        app.icon_picker.open_game();
    }
    if let Some((idx, alt)) = app.monster_icon_picker {
        if !app.icon_picker.open {
            app.monster_icon_picker = None;
        } else {
            let current_img = app
                .working_monster_catalog
                .as_ref()
                .and_then(|catalog| catalog.monsters.get(idx))
                .map(|def| if alt { def.alt_img } else { def.img })
                .unwrap_or(-1);
            let game_groups = match (app.item_atlas.as_ref(), app.working_catalog.as_ref()) {
                (Some(atlas), Some(catalog)) => icon_picker::game_icon_groups(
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
            if let Some(img) = icon_picker::show(
                ui.ctx(),
                &mut app.icon_picker,
                app.item_atlas.as_ref(),
                Some(&app.image_editor),
                &game_groups,
                current_img,
            ) {
                if let Some(def) = app
                    .working_monster_catalog
                    .as_mut()
                    .and_then(|catalog| catalog.monsters.get_mut(idx))
                {
                    if alt {
                        def.alt_img = img;
                    } else {
                        def.img = img;
                    }
                }
                app.monster_icon_picker = None;
            }
            if !app.icon_picker.open {
                app.monster_icon_picker = None;
            }
        }
    }

    if request_copy_picker {
        app.copy_picker_open = true;
        app.copy_picker_search.clear();
        app.copy_picker_focus = true;
    }

    // "Copy logic from" picker: searchable popup of same-type monsters.
    if app.copy_picker_open {
        let sel = app.selected_monster_idx.and_then(|idx| {
            app.working_monster_catalog
                .as_ref()
                .and_then(|c| c.monsters.get(idx))
                .map(|d| (d.name.clone(), d.type_, d.sub_type))
        });
        if let Some((sel_name, sel_type, sel_sub)) = sel {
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
                        "Monsters of type {} ({})",
                        sel_type,
                        monster_names::get_monster_type_name(sel_type)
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
                            *t == sel_type
                                && n != &sel_name
                                && (needle.is_empty()
                                    || n.to_lowercase().contains(&needle)
                                    || disp.to_lowercase().contains(&needle))
                        })
                        .collect();
                    matches.sort_by_key(|(_, _, _, st)| (*st != sel_sub) as i32);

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
                                let label = if *st == sel_sub {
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
                if let Some(idx) = app.selected_monster_idx {
                    apply_monster_copy_logic(app, idx, &src_name);
                }
                app.copy_picker_open = false;
            }
        } else {
            app.copy_picker_open = false;
        }
    }

    // "Copy drops (pick)" picker: same list as copy logic, but copies only the drops (fields 45-59) instead of the full logic.
    if app.drops_copy_picker_open {
        let sel = app.selected_monster_idx.and_then(|idx| {
            app.working_monster_catalog
                .as_ref()
                .and_then(|c| c.monsters.get(idx))
                .map(|d| (d.name.clone(), d.type_, d.sub_type))
        });
        if let Some((sel_name, sel_type, sel_sub)) = sel {
            let mut chosen: Option<String> = None;
            let mut open = app.drops_copy_picker_open;
            egui::Window::new("Copy drops from")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.set_width(320.0);
                    ui.label(format!(
                        "Monsters of type {} ({})",
                        sel_type,
                        monster_names::get_monster_type_name(sel_type)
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
                            *t == sel_type
                                && n != &sel_name
                                && (needle.is_empty()
                                    || n.to_lowercase().contains(&needle)
                                    || disp.to_lowercase().contains(&needle))
                        })
                        .collect();
                    matches.sort_by_key(|(_, _, _, st)| (*st != sel_sub) as i32);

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
                                let label = if *st == sel_sub {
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
            app.drops_copy_picker_open = open;
            if let Some(src_name) = chosen {
                if let Some(src_idx) = app
                    .working_monster_catalog
                    .as_ref()
                    .and_then(|c| c.by_name.get(&src_name).copied())
                {
                    copy_drops_from(app, src_idx as usize);
                }
                if let Some(idx) = app.selected_monster_idx {
                    paste_drops_to(app, idx);
                }
                app.drops_copy_picker_open = false;
            }
        } else {
            app.drops_copy_picker_open = false;
        }
    }

    // Item picker for a drop type field: grouped grid like the shop's add-item picker, with a materials-only toggle.
    if app.drop_item_picker_target.is_some() {
        let mut open = true;
        let mut chosen: Option<String> = None;
        egui::Window::new("Pick item")
            .collapsible(false)
            .resizable(true)
            .default_width(620.0)
            .default_height(480.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.drop_item_picker_materials_only, "Materials only");
                    ui.label("Search:");
                    let resp = ui.text_edit_singleline(&mut app.drop_item_picker_search);
                    if app.drop_item_picker_focus {
                        resp.request_focus();
                        app.drop_item_picker_focus = false;
                    }
                });
                ui.separator();

                let needle = app.drop_item_picker_search.to_lowercase();
                let loot = app.working_catalog.as_ref();
                let mut grouped: std::collections::BTreeMap<
                    String,
                    Vec<&sas_parser::loot_catalog::LootDef>,
                > = std::collections::BTreeMap::new();
                if let Some(cat) = loot {
                    for d in &cat.loot_defs {
                        if app.drop_item_picker_materials_only && d.type_ != 4 {
                            continue;
                        }
                        let display = d
                            .title
                            .first()
                            .filter(|t| !t.is_empty())
                            .cloned()
                            .unwrap_or_else(|| d.name.clone());
                        if !needle.is_empty()
                            && !d.name.to_lowercase().contains(&needle)
                            && !display.to_lowercase().contains(&needle)
                        {
                            continue;
                        }
                        let cat_name = format!(
                            "{} - {}",
                            sas_parser::loot_names::get_type_name(d.type_),
                            sas_parser::loot_names::get_subtype_name(d.type_, d.sub_type)
                        );
                        grouped.entry(cat_name).or_default().push(d);
                    }
                }

                egui::ScrollArea::both()
                    .auto_shrink([false; 2])
                    .show_viewport(ui, |ui, viewport| {
                        // Only items whose x-range intersects the visible viewport are laid out each frame.
                        // Culled items still advance the grid cursor via allocate_space with the exact cell size, so positions, row heights and the scrollbar stay exact while the widget count stays proportional to the viewport.
                        let icon_size = app.config.item_icon_size;
                        let font_size = app.config.grid_font_size;
                        let label_h =
                            ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(font_size)));
                        let spacing_y = ui.spacing().item_spacing.y;
                        let pad_x = 2.0 * ui.spacing().button_padding.x;
                        let pad_y = 2.0 * ui.spacing().button_padding.y;
                        let overscan = 3.0 * (icon_size + pad_x);
                        let vp_min = viewport.min.x - overscan;
                        let vp_max = viewport.max.x + overscan;

                        for (cat_name, entries) in grouped {
                            ui.style_mut().interaction.selectable_labels = false;
                            ui.label(
                                egui::RichText::new(&cat_name)
                                    .strong()
                                    .size(app.config.category_font_size),
                            );
                            egui::Grid::new(("drop_pick_grid", cat_name))
                                .spacing([8.0, 8.0])
                                .show(ui, |ui| {
                                    let mut x = 0.0f32;
                                    for d in entries {
                                        let display = d
                                            .title
                                            .first()
                                            .filter(|t| !t.is_empty())
                                            .cloned()
                                            .unwrap_or_else(|| d.name.clone());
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
                                            let response = crate::tabs::items::draw_image_button(
                                                ui,
                                                app.item_atlas.as_ref(),
                                                Some(d),
                                                icon_size,
                                                &app.image_editor,
                                            );
                                            if response.clicked() {
                                                chosen = Some(d.name.clone());
                                            }
                                            crate::tabs::items::add_item_label(
                                                ui, &display, font_size, false,
                                            );
                                        });
                                    }
                                });
                            ui.add_space(8.0);
                        }
                    });
            });

        if let Some(name) = chosen {
            if let (Some(idx), Some(field_id)) =
                (app.selected_monster_idx, app.drop_item_picker_target)
            {
                if let Some(cat) = app.working_monster_catalog.as_mut() {
                    if let Some(def) = cat.monsters.get_mut(idx) {
                        if let Some(field) = def.fields.iter_mut().find(|f| f.id == field_id) {
                            field.value = MonsterFieldValue::String(name);
                        }
                    }
                }
            }
            app.drop_item_picker_target = None;
            app.drop_item_picker_search.clear();
        }
        if !open {
            app.drop_item_picker_target = None;
            app.drop_item_picker_search.clear();
        }
    }

    show_monster_text_picker(app, ui.ctx());

    let actual_width = right_panel.response.rect.width();
    if (actual_width - app.config.monsters_details_panel_width).abs() > 0.1 {
        app.config.monsters_details_panel_width = actual_width;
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

        // search & checkbox
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut app.monster_search_filter);
            crate::tabs::multisel::mouse_help_button(ui, &[]);
        });
        ui.checkbox(
            &mut app.show_only_changed_monsters,
            "Show Only Changed Monsters",
        );

        // Create / clone monsters.
        ui.horizontal(|ui| {
            if ui.button("New Monster").clicked() {
                create_blank_monster(app);
            }
            let has_sel = app.selected_monster_idx.is_some();
            if ui
                .add_enabled(has_sel, egui::Button::new("Clone Selected"))
                .on_hover_text("Duplicate the selected monster(s) under new unique names")
                .clicked()
            {
                clone_selected_monster(app);
            }

            // Multi-select: disable/enable/delete selected / remove all by type.
            let multi_count = app.selected_monster_idxs.len();
            if multi_count > 1 || !app.monsters_remove_all_open {
                if multi_count > 1 {
                    // Disable / Enable selected: toggles the disabled set for all selected.
                    let all_disabled = app.selected_monster_idxs.iter().all(|&idx| {
                        app.working_monster_catalog
                            .as_ref()
                            .and_then(|c| c.monsters.get(idx))
                            .is_some_and(|d| app.monster_disabled.contains(&d.name))
                    });
                    if all_disabled {
                        if ui
                            .button(format!("Enable selected ({})", multi_count))
                            .on_hover_text("Re-include the selected monsters in the game")
                            .clicked()
                        {
                            for &idx in &app.selected_monster_idxs {
                                if let Some(d) = app
                                    .working_monster_catalog
                                    .as_ref()
                                    .and_then(|c| c.monsters.get(idx))
                                {
                                    app.monster_disabled.remove(&d.name);
                                }
                            }
                        }
                    } else if ui
                        .button(format!("Disable selected ({})", multi_count))
                        .on_hover_text("Exclude the selected monsters from the game but keep them (re-enableable)")
                        .clicked()
                    {
                        for &idx in &app.selected_monster_idxs {
                            if let Some(d) = app
                                .working_monster_catalog
                                .as_ref()
                                .and_then(|c| c.monsters.get(idx))
                            {
                                app.monster_disabled.insert(d.name.clone());
                            }
                        }
                    }
                    // Delete selected: only non-vanilla monsters that are already disabled, mirroring the single-item delete rule.
                    let deletable: Vec<usize> = app
                        .selected_monster_idxs
                        .iter()
                        .copied()
                        .filter(|&idx| {
                            app.working_monster_catalog
                                .as_ref()
                                .and_then(|c| c.monsters.get(idx))
                                .is_some_and(|d| {
                                    !app.vanilla_monster_catalog.as_ref().map_or(false, |v| {
                                        v.by_name.contains_key(&d.name)
                                    }) && app.monster_disabled.contains(&d.name)
                                })
                        })
                        .collect();
                    if !deletable.is_empty()
                        && ui
                            .button(format!("Delete selected ({})", deletable.len()))
                            .on_hover_text("Permanently remove the selected non-vanilla monsters (they must be disabled first)")
                            .clicked()
                    {
                        let mut to_remove = deletable;
                        to_remove.sort_unstable();
                        to_remove.reverse();
                        if let Some(cat) = app.working_monster_catalog.as_mut() {
                            for idx in &to_remove {
                                if *idx < cat.monsters.len() {
                                    let name = cat.monsters[*idx].name.clone();
                                    cat.monsters.remove(*idx);
                                    app.monster_disabled.remove(&name);
                                }
                            }
                            cat.by_name.clear();
                            for (i, d) in cat.monsters.iter().enumerate() {
                                cat.by_name.insert(d.name.clone(), i as i32);
                            }
                        }
                        app.selected_monster_idxs.clear();
                        app.selected_monster_idx = None;
                    }
                }
                if ui
                    .button("Remove all by type...")
                    .on_hover_text("Open a picker to remove every monster of the chosen type-subtype categories")
                    .clicked()
                {
                    app.monsters_remove_all_open = true;
                    app.monsters_remove_all_types.clear();
                }
            }

            // Disable (reversible) / Enable / Delete, mirroring the Items tab.
            let sel = app.selected_monster_idx.and_then(|idx| {
                app.working_monster_catalog
                    .as_ref()
                    .and_then(|c| c.monsters.get(idx))
                    .map(|d| d.name.clone())
            });
            if let Some(name) = sel {
                let is_vanilla = app
                    .vanilla_monster_catalog
                    .as_ref()
                    .map_or(false, |v| v.by_name.contains_key(&name));
                let is_disabled = app.monster_disabled.contains(&name);
                if is_disabled {
                    if ui
                        .button("Enable")
                        .on_hover_text("Re-include this monster in the game")
                        .clicked()
                    {
                        app.monster_disabled.remove(&name);
                    }
                    if !is_vanilla
                        && ui
                            .button("Delete")
                            .on_hover_text("Permanently remove this non-vanilla monster")
                            .clicked()
                    {
                        delete_selected_monster(app);
                    }
                } else if ui
                    .button("Disable")
                    .on_hover_text("Exclude from the game but keep it (re-enableable)")
                    .clicked()
                {
                    app.monster_disabled.insert(name);
                }
            }
        });
        ui.add_space(4.0);

        let filter = app.monster_search_filter.to_lowercase();

        // Build filtered list
        let filtered: Vec<(usize, &MonsterDef)> = app
            .working_monster_catalog
            .as_ref()
            .unwrap()
            .monsters
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                let matches = d.name.to_lowercase().contains(&filter)
                    || d.titles
                        .iter()
                        .any(|t| t.to_lowercase().contains(&filter));
                if !matches {
                    return false;
                }
                if app.show_only_changed_monsters {
                    return sas2_monster_modified(app.vanilla_monster_catalog.as_ref(), d);
                }
                true
            })
            .collect();

        let mut grouped: std::collections::HashMap<String, Vec<(usize, &MonsterDef)>> =
            std::collections::HashMap::new();
        for (idx, def) in filtered {
            let cat = format!(
                "{} - SubType {}",
                monster_names::get_monster_type_name(def.type_),
                def.sub_type
            );
            grouped.entry(cat).or_default().push((idx, def));
        }
        let mut categories: Vec<_> = grouped.keys().cloned().collect();
        categories.sort();

        let groups: Vec<crate::tabs::monster_grid::TileGroup> = categories
            .into_iter()
            .map(|title| {
                let entries = grouped[&title]
                    .iter()
                    .map(|(idx, def)| crate::tabs::monster_grid::TileEntry {
                        id: *idx,
                        display_name: def
                            .titles
                            .get(app.monster_language)
                            .filter(|t| !t.is_empty())
                            .or_else(|| def.titles.first().filter(|t| !t.is_empty()))
                            .cloned()
                            .unwrap_or_else(|| def.name.clone()),
                        extra_lines: if app.monster_disabled.contains(&def.name) { 1 } else { 0 },
                    })
                    .collect();
                crate::tabs::monster_grid::TileGroup { title, entries, ..Default::default() }
            })
            .collect();
        // Look up what each tile draws by monster index.
        let defs: std::collections::HashMap<usize, &MonsterDef> = grouped
            .values()
            .flatten()
            .map(|(idx, def)| (*idx, *def))
            .collect();

        let mut gsel = std::mem::take(&mut app.monsters_grid_sel);
        let (icon_size, font_size, category_font_size) = (
            app.config.item_icon_size,
            app.config.grid_font_size,
            app.config.category_font_size,
        );
        crate::tabs::monster_grid::tile_grid(
            ui,
            icon_size,
            font_size,
            category_font_size,
            &groups,
            true,
            crate::tabs::monster_grid::TileSelection {
                gsel: &mut gsel,
                selected: &mut app.selected_monster_idx,
                selected_many: &mut app.selected_monster_idxs,
            },
            &mut |ui, entry, metrics, is_sel| {
                let def = defs[&entry.id];
                let tex = if def.texture.is_empty() {
                    None
                } else {
                    app.monster_texture_cache
                        .get_or_assemble(ui.ctx(), &def.def, &def.texture)
                };
                let note = (entry.extra_lines > 0)
                    .then(|| ("(disabled)", egui::Color32::from_rgb(220, 120, 120)));
                let modified = sas2_monster_modified(app.vanilla_monster_catalog.as_ref(), def);
                crate::tabs::monster_grid::monster_tile_styled(
                    ui,
                    tex.as_ref(),
                    &entry.display_name,
                    metrics,
                    is_sel,
                    note,
                    modified,
                )
            },
        );
        app.monsters_grid_sel = gsel;
    });

    // "Remove all by type" picker window.
    if app.monsters_remove_all_open {
        let mut open = app.monsters_remove_all_open;
        let mut do_remove = false;
        egui::Window::new("Remove all by type")
            .collapsible(false)
            .resizable(true)
            .default_width(360.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                let mut cats: Vec<String> = Vec::new();
                if let Some(cat) = app.working_monster_catalog.as_ref() {
                    for d in &cat.monsters {
                        let c = format!(
                            "{} - SubType {}",
                            monster_names::get_monster_type_name(d.type_),
                            d.sub_type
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
                    &mut app.monsters_remove_all_types,
                );
                ui.separator();
                if ui
                    .add_enabled(
                        !app.monsters_remove_all_types.is_empty(),
                        egui::Button::new("Remove"),
                    )
                    .clicked()
                {
                    do_remove = true;
                }
            });
        app.monsters_remove_all_open = open;
        if do_remove {
            let mut to_remove: Vec<usize> = Vec::new();
            let mut vanilla_blocked = 0usize;
            if let Some(cat) = app.working_monster_catalog.as_ref() {
                for (idx, d) in cat.monsters.iter().enumerate() {
                    let c = format!(
                        "{} - SubType {}",
                        monster_names::get_monster_type_name(d.type_),
                        d.sub_type
                    );
                    if app.monsters_remove_all_types.contains(&c) {
                        // Vanilla monsters can only be disabled, never removed.
                        if app
                            .vanilla_monster_catalog
                            .as_ref()
                            .map_or(false, |v| v.by_name.contains_key(&d.name))
                        {
                            vanilla_blocked += 1;
                            app.monster_disabled.insert(d.name.clone());
                        } else {
                            to_remove.push(idx);
                        }
                    }
                }
            }
            if vanilla_blocked > 0 {
                app.error_message = Some(format!(
                    "{} vanilla monster(s) were disabled instead of removed (vanilla monsters cannot be deleted).",
                    vanilla_blocked
                ));
            }
            to_remove.sort_unstable();
            to_remove.reverse();
            if let Some(cat) = app.working_monster_catalog.as_mut() {
                for idx in &to_remove {
                    if *idx < cat.monsters.len() {
                        let name = cat.monsters[*idx].name.clone();
                        cat.monsters.remove(*idx);
                        app.monster_disabled.remove(&name);
                    }
                }
                cat.by_name.clear();
                for (i, d) in cat.monsters.iter().enumerate() {
                    cat.by_name.insert(d.name.clone(), i as i32);
                }
            }
            app.selected_monster_idxs.clear();
            app.selected_monster_idx = None;
            app.monsters_remove_all_open = false;
        }
    }
}

fn monster_values_differ(a: &MonsterFieldValue, b: &MonsterFieldValue) -> bool {
    match (a, b) {
        (MonsterFieldValue::Float(x), MonsterFieldValue::Float(y)) => (x - y).abs() > 0.001,
        (MonsterFieldValue::Int(x), MonsterFieldValue::Int(y)) => x != y,
        (MonsterFieldValue::String(x), MonsterFieldValue::String(y)) => x != y,
        _ => true,
    }
}

/// Replace the monster at `idx`'s fields and flags with those of `src_name`.
fn apply_monster_copy_logic(app: &mut ResalinatedApp, idx: usize, src_name: &str) {
    let src = app
        .working_monster_catalog
        .as_ref()
        .and_then(|c| c.monsters.iter().find(|d| d.name == src_name))
        .map(|d| (d.fields.clone(), d.flags.clone()));
    if let Some((fields, flags)) = src {
        if let Some(cat) = app.working_monster_catalog.as_mut() {
            if let Some(def) = cat.monsters.get_mut(idx) {
                def.fields = fields;
                def.flags = flags;
            }
        }
    }
}

/// Drop tier field triples (Type / Prob / Count) for a monster type.
/// Monsters (type 1) use fields 45-59; harvest (type 5) uses fields 0-14.
fn drop_tiers(monster_type: i32) -> Vec<(i32, i32, i32)> {
    let base = if monster_type == 5 { 0 } else { 45 };
    (0..5)
        .map(|i| (base + i * 3, base + i * 3 + 1, base + i * 3 + 2))
        .collect()
}

/// Drop field ids for a monster type: five loot tiers (Type / Prob / Count).
fn drop_field_ids(monster_type: i32) -> Vec<i32> {
    drop_tiers(monster_type)
        .into_iter()
        .flat_map(|(t, p, c)| [t, p, c])
        .collect()
}

/// Copy the drops (five loot tiers) of `def` into the drops clipboard.
fn copy_drops_from_def(
    def: &MonsterDef,
    clipboard: &mut Option<crate::magic_slot::DropsClipboard>,
) {
    let ids = drop_field_ids(def.type_);
    let fields: Vec<(i32, MonsterFieldValue)> = def
        .fields
        .iter()
        .filter(|f| ids.contains(&f.id))
        .map(|f| (f.id, f.value.clone()))
        .collect();
    let source = def
        .titles
        .first()
        .filter(|t| !t.is_empty())
        .cloned()
        .unwrap_or_else(|| def.name.clone());
    *clipboard = Some(crate::magic_slot::DropsClipboard {
        fields,
        source: Some(source),
    });
}

/// Apply the drops clipboard to `def`.
fn paste_drops_to_def(def: &mut MonsterDef, clip: &crate::magic_slot::DropsClipboard) {
    let ids = drop_field_ids(def.type_);
    for f in &mut def.fields {
        if ids.contains(&f.id) {
            if let Some((_, v)) = clip.fields.iter().find(|(id, _)| *id == f.id) {
                f.value = v.clone();
            }
        }
    }
}

/// Reset all drops on `def` to vanilla.
fn default_drops_on_def(def: &mut MonsterDef, vanilla: Option<&MonsterDef>) {
    let ids = drop_field_ids(def.type_);
    let vanilla_fields: Vec<(i32, MonsterFieldValue)> = vanilla
        .map(|v| {
            v.fields
                .iter()
                .filter(|f| ids.contains(&f.id))
                .map(|f| (f.id, f.value.clone()))
                .collect()
        })
        .unwrap_or_default();
    for f in &mut def.fields {
        if ids.contains(&f.id) {
            if let Some((_, v)) = vanilla_fields.iter().find(|(id, _)| *id == f.id) {
                f.value = v.clone();
            }
        }
    }
}

/// Copy the drops of the monster at `src_idx` into the drops clipboard.
fn copy_drops_from(app: &mut ResalinatedApp, src_idx: usize) {
    let Some(cat) = app.working_monster_catalog.as_ref() else {
        return;
    };
    let Some(src) = cat.monsters.get(src_idx) else {
        return;
    };
    copy_drops_from_def(src, &mut app.drops_clipboard);
}

/// Apply the drops clipboard to the monster at `idx`.
fn paste_drops_to(app: &mut ResalinatedApp, idx: usize) {
    let Some(clip) = app.drops_clipboard.clone() else {
        return;
    };
    let Some(cat) = app.working_monster_catalog.as_mut() else {
        return;
    };
    let Some(def) = cat.monsters.get_mut(idx) else {
        return;
    };
    paste_drops_to_def(def, &clip);
}

fn sound_field_ids(type_: i32) -> &'static [i32] {
    match type_ {
        1 => &[18, 19, 20, 21, 22, 23, 24, 40],
        6 => &[0],
        _ => &[],
    }
}

fn show_monster_text_picker(app: &mut ResalinatedApp, ctx: &egui::Context) {
    let Some((field_id, kind)) = app.monster_text_picker else {
        return;
    };
    let selected = app
        .selected_monster_idx
        .and_then(|index| app.working_monster_catalog.as_ref()?.monsters.get(index));
    let def_name = selected
        .map(|monster| monster.def.clone())
        .unwrap_or_default();
    let type_ = selected.map(|monster| monster.type_).unwrap_or(0);

    let values: Vec<String> = match kind {
        crate::app::MonsterTextPickerKind::Animation => {
            let path = app.game_path.as_ref().map(|game_path| {
                game_path
                    .join("Character/data")
                    .join(format!("{def_name}.zsx"))
            });
            path.and_then(|path| sas_parser::char_def::CharDef::load_from_path(&path).ok())
                .map(|char_def| {
                    let mut names: Vec<String> = char_def
                        .animations
                        .iter()
                        .map(|animation| animation.name.clone())
                        .filter(|name| !name.is_empty())
                        .collect();
                    names.sort();
                    names.dedup();
                    names
                })
                .unwrap_or_default()
        }
        crate::app::MonsterTextPickerKind::Sound => {
            let ids = sound_field_ids(type_);
            let mut values: Vec<String> = Vec::new();
            if let Some(catalog) = app.working_monster_catalog.as_ref() {
                for monster in &catalog.monsters {
                    for field in &monster.fields {
                        if ids.contains(&field.id)
                            && let MonsterFieldValue::String(value) = &field.value
                            && !value.is_empty()
                            && !values.contains(value)
                        {
                            values.push(value.clone());
                        }
                    }
                }
            }
            values.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
            values
        }
    };

    let title = match kind {
        crate::app::MonsterTextPickerKind::Animation => "Pick animation",
        crate::app::MonsterTextPickerKind::Sound => "Pick sound",
    };
    let mut open = true;
    let mut chosen: Option<String> = None;
    egui::Window::new(title)
        .open(&mut open)
        .resizable(true)
        .default_width(360.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Search");
                let response = ui.text_edit_singleline(&mut app.monster_text_search);
                if app.monster_text_focus {
                    response.request_focus();
                    app.monster_text_focus = false;
                }
            });
            ui.separator();
            let needle = app.monster_text_search.trim().to_lowercase();
            if values.is_empty() {
                ui.label("No values found. Type the value in the field instead.");
            } else {
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        for name in &values {
                            if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                                continue;
                            }
                            if ui
                                .add(egui::Button::selectable(false, name).truncate())
                                .clicked()
                            {
                                chosen = Some(name.clone());
                            }
                        }
                    });
            }
            if ui.button("Clear").clicked() {
                chosen = Some(String::new());
            }
        });
    if !open {
        app.monster_text_picker = None;
        app.monster_text_search.clear();
    }
    if let Some(name) = chosen {
        if let Some(index) = app.selected_monster_idx
            && let Some(monster) = app
                .working_monster_catalog
                .as_mut()
                .and_then(|catalog| catalog.monsters.get_mut(index))
            && let Some(field) = monster.fields.iter_mut().find(|field| field.id == field_id)
        {
            field.value = MonsterFieldValue::String(name);
        }
        app.monster_text_picker = None;
        app.monster_text_search.clear();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MonsterFieldPick {
    Item,
    Animation,
    Sound,
}

fn monster_field_changed(def: &MonsterDef, vanilla: Option<&MonsterDef>, id: i32) -> bool {
    let Some(field) = def.fields.iter().find(|field| field.id == id) else {
        return false;
    };
    vanilla
        .and_then(|vanilla| vanilla.fields.iter().find(|field| field.id == id))
        .map(|vanilla| monster_values_differ(&field.value, &vanilla.value))
        .unwrap_or(true)
}

fn float_field_row(
    ui: &mut Ui,
    label: &str,
    def: &mut MonsterDef,
    vanilla: Option<&MonsterDef>,
    id: i32,
    speed: f32,
) {
    let changed = monster_field_changed(def, vanilla, id);
    let vanilla_value = vanilla
        .and_then(|vanilla| vanilla.fields.iter().find(|field| field.id == id))
        .and_then(|field| match &field.value {
            MonsterFieldValue::Float(value) => Some(*value),
            _ => None,
        });
    let Some(field) = def.fields.iter_mut().find(|field| field.id == id) else {
        return;
    };
    let MonsterFieldValue::Float(value) = &mut field.value else {
        return;
    };
    ui.horizontal(|ui| {
        if changed {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(egui::DragValue::new(value).speed(speed));
        if changed
            && let Some(vanilla_value) = vanilla_value
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla_value;
        }
    });
}

fn int_field_row(
    ui: &mut Ui,
    label: &str,
    def: &mut MonsterDef,
    vanilla: Option<&MonsterDef>,
    id: i32,
) {
    let changed = monster_field_changed(def, vanilla, id);
    let vanilla_value = vanilla
        .and_then(|vanilla| vanilla.fields.iter().find(|field| field.id == id))
        .and_then(|field| match &field.value {
            MonsterFieldValue::Int(value) => Some(*value),
            _ => None,
        });
    let Some(field) = def.fields.iter_mut().find(|field| field.id == id) else {
        return;
    };
    let MonsterFieldValue::Int(value) = &mut field.value else {
        return;
    };
    ui.horizontal(|ui| {
        if changed {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(egui::DragValue::new(value));
        if changed
            && let Some(vanilla_value) = vanilla_value
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla_value;
        }
    });
}

fn string_field_row(
    ui: &mut Ui,
    label: &str,
    def: &mut MonsterDef,
    vanilla: Option<&MonsterDef>,
    id: i32,
    pick: MonsterFieldPick,
    drop_item_picker_target: &mut Option<i32>,
    pick_text: &mut Option<(i32, crate::app::MonsterTextPickerKind)>,
) {
    let changed = monster_field_changed(def, vanilla, id);
    let vanilla_value = vanilla
        .and_then(|vanilla| vanilla.fields.iter().find(|field| field.id == id))
        .and_then(|field| match &field.value {
            MonsterFieldValue::String(value) => Some(value.clone()),
            _ => None,
        });
    let Some(field) = def.fields.iter_mut().find(|field| field.id == id) else {
        return;
    };
    let MonsterFieldValue::String(value) = &mut field.value else {
        return;
    };
    ui.horizontal(|ui| {
        if changed {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
        match pick {
            MonsterFieldPick::Item => {
                if ui
                    .small_button("Pick...")
                    .on_hover_text("Pick an item from the loot catalog")
                    .clicked()
                {
                    *drop_item_picker_target = Some(id);
                }
            }
            MonsterFieldPick::Animation => {
                if ui
                    .small_button("Pick...")
                    .on_hover_text("Pick an animation from this monster's character def")
                    .clicked()
                {
                    *pick_text = Some((id, crate::app::MonsterTextPickerKind::Animation));
                }
            }
            MonsterFieldPick::Sound => {
                if ui
                    .small_button("Pick...")
                    .on_hover_text("Pick a sound used by another monster")
                    .clicked()
                {
                    *pick_text = Some((id, crate::app::MonsterTextPickerKind::Sound));
                }
            }
        }
        if changed
            && let Some(vanilla_value) = vanilla_value
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla_value;
        }
    });
}

fn named_field_row(
    ui: &mut Ui,
    label: &str,
    def: &mut MonsterDef,
    vanilla: Option<&MonsterDef>,
    id: i32,
    names: &[&str],
) {
    let changed = monster_field_changed(def, vanilla, id);
    let vanilla_value = vanilla
        .and_then(|vanilla| vanilla.fields.iter().find(|field| field.id == id))
        .and_then(|field| match &field.value {
            MonsterFieldValue::Int(value) => Some(*value),
            _ => None,
        });
    let Some(field) = def.fields.iter_mut().find(|field| field.id == id) else {
        return;
    };
    let MonsterFieldValue::Int(value) = &mut field.value else {
        return;
    };
    ui.horizontal(|ui| {
        if changed {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        let selected = names.get(*value as usize).copied().unwrap_or("Unknown");
        egui::ComboBox::from_id_salt((label, id))
            .selected_text(format!("{} {}", value, selected))
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    ui.selectable_value(value, index as i32, format!("{} {}", index, name));
                }
            });
        if changed
            && let Some(vanilla_value) = vanilla_value
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla_value;
        }
    });
}

const SAS2_HAIR_NAMES: [&str; 25] = [
    "Bald",
    "Short",
    "Messy",
    "Dreads",
    "Emo",
    "Bob",
    "Crew",
    "Topknot",
    "Princess",
    "Shaved",
    "Mohawk",
    "Buns",
    "Spiky",
    "Shag",
    "Wavy",
    "Balding",
    "Dual",
    "Cropped",
    "Firestarter",
    "Short Fro",
    "Short Round",
    "Dumb Bob",
    "Hip",
    "Natural",
    "Smooth Dreads",
];

const SAS2_BEARD_NAMES: [&str; 11] = [
    "None",
    "Beard",
    "Goatee",
    "Moustache",
    "Epic",
    "True Goat",
    "Full",
    "Soul",
    "Whiskers",
    "Fancy Goat",
    "Hipster",
];

const SAS2_COLOR_NAMES: [&str; 18] = [
    "Black",
    "Dark Brown",
    "Brown",
    "Cream",
    "Blonde",
    "Sandy",
    "Orange",
    "Auburn",
    "Gray",
    "White",
    "Bright White",
    "Blue",
    "Magenta",
    "Green",
    "Red",
    "Purple",
    "Teal",
    "Pink",
];

const SAS2_EYE_NAMES: [&str; 10] = [
    "Brown",
    "Gray",
    "Blue",
    "Green",
    "Silver",
    "Black",
    "Red",
    "Clear",
    "Light Blue",
    "Yellow",
];

fn show_monsterdef_editor(
    ui: &mut Ui,
    def: &mut MonsterDef,
    vanilla: Option<&MonsterDef>,
    hitbox_preview: Option<&HitboxPreview>,
    field_mults: &mut HashMap<String, HashMap<i32, f32>>,
    request_copy_picker: &mut bool,
    drops_clipboard: &mut Option<crate::magic_slot::DropsClipboard>,
    drops_copy_picker_open: &mut bool,
    copy_picker_search: &mut String,
    copy_picker_focus: &mut bool,
    drop_item_picker_target: &mut Option<i32>,
    drop_item_picker_focus: &mut bool,
    picker_requests: &mut MonsterDefPickerRequests,
    pick_text: &mut Option<(i32, crate::app::MonsterTextPickerKind)>,
    clone_requested: &mut bool,
    language: &mut usize,
    show_unused_languages: bool,
    drag_speed: f32,
    sidebar_font_size: f32,
) {
    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .show(ui, |ui| {
            ui.style_mut().override_text_style = Some(egui::TextStyle::Body);
            ui.style_mut().text_styles.insert(
                egui::TextStyle::Body,
                egui::FontId::proportional(sidebar_font_size),
            );
            let language_slot = (*language).min(def.titles.len().saturating_sub(1));
            let current_title = def
                .titles
                .get(language_slot)
                .filter(|title| !title.is_empty())
                .or_else(|| def.titles.first().filter(|title| !title.is_empty()))
                .cloned()
                .unwrap_or_else(|| def.name.clone());
            let changed = vanilla.is_some_and(|vanilla_def| {
                def.to_bytes().ok() != vanilla_def.to_bytes().ok()
            });
            let modified = vanilla.is_none() || changed;
            ui.horizontal(|ui| {
                if modified {
                    ui.heading(
                        egui::RichText::new(current_title)
                            .color(crate::tabs::monster_grid::MODIFIED_COLOR),
                    );
                } else {
                    ui.heading(current_title);
                }
                if let Some(vanilla_def) = vanilla {
                    if ui
                        .add_enabled(changed, egui::Button::new("Reset monster to vanilla"))
                        .on_hover_text(
                            "Restore every field of this monster from the game's vanilla data",
                        )
                        .clicked()
                    {
                        *def = vanilla_def.clone();
                        return;
                    }
                }
            });
            ui.separator();

            egui::CollapsingHeader::new("Identity")
                .default_open(true)
                .show(ui, |ui| {
                    field_row(
                        ui,
                        "Name:",
                        vanilla.map(|v| def.name != v.name).unwrap_or(true),
                        |ui| {
                            ui.text_edit_singleline(&mut def.name);
                            if let Some(v) = vanilla
                                && def.name != v.name
                                && ui.button("Reset").clicked()
                            {
                                def.name = v.name.clone();
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Texture:",
                        vanilla
                            .map(|v| def.texture != v.texture)
                            .unwrap_or(true),
                        |ui| {
                            ui.text_edit_singleline(&mut def.texture);
                            if let Some(v) = vanilla
                                && def.texture != v.texture
                                && ui.button("Reset").clicked()
                            {
                                def.texture = v.texture.clone();
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Definition:",
                        vanilla.map(|v| def.def != v.def).unwrap_or(true),
                        |ui| {
                            ui.text_edit_singleline(&mut def.def);
                            if let Some(v) = vanilla
                                && def.def != v.def
                                && ui.button("Reset").clicked()
                            {
                                def.def = v.def.clone();
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Type:",
                        vanilla.map(|v| def.type_ != v.type_).unwrap_or(true),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut def.type_));
                                if ui
                                    .small_button("Pick")
                                    .on_hover_text("Pick a monster type")
                                    .clicked()
                                {
                                    picker_requests.type_picker = true;
                                }
                                ui.label(monster_names::get_monster_type_name(def.type_));
                            });
                            if let Some(v) = vanilla
                                && def.type_ != v.type_
                                && ui.button("Reset").clicked()
                            {
                                def.type_ = v.type_;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Subtype:",
                        vanilla.map(|v| def.sub_type != v.sub_type).unwrap_or(true),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut def.sub_type));
                                if ui
                                    .small_button("Pick")
                                    .on_hover_text("Pick a subtype used by a monster")
                                    .clicked()
                                {
                                    picker_requests.subtype_picker = true;
                                }
                            });
                            if let Some(v) = vanilla
                                && def.sub_type != v.sub_type
                                && ui.button("Reset").clicked()
                            {
                                def.sub_type = v.sub_type;
                            }
                        },
                    );
                    field_row(
                        ui,
                        "Img:",
                        vanilla.map(|v| def.img != v.img).unwrap_or(true),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut def.img));
                                if ui
                                    .small_button("Pick icon")
                                    .on_hover_text(
                                        "Pick the icon drawn while this monster is held for a heart/grab",
                                    )
                                    .clicked()
                                {
                                    picker_requests.icon_picker = true;
                                }
                            });
                            ui.label("(?)").on_hover_text(
                                "Icon drawn while this monster is held for a heart/grab. Uses the item atlas.",
                            );
                            if let Some(v) = vanilla
                                && def.img != v.img
                                && ui.button("Reset").clicked()
                            {
                                def.img = v.img;
                            }
                        },
                    );
                });

            ui.separator();
            ui.label("Localization");
            let slots = crate::tabs::utils::language_indices(
                sas_parser::Game::Sas2,
                show_unused_languages,
                def.titles.len().max(def.descriptions.len()),
            );
            let mut selected_language = language_slot;
            ui.horizontal_wrapped(|ui| {
                for index in slots {
                    if ui
                        .selectable_label(
                            selected_language == index,
                            crate::tabs::utils::language_short(sas_parser::Game::Sas2, index),
                        )
                        .on_hover_text(crate::tabs::utils::language_name(
                            sas_parser::Game::Sas2,
                            index,
                        ))
                        .clicked()
                    {
                        selected_language = index;
                    }
                }
            });
            *language = selected_language;

            ui.horizontal(|ui| {
                ui.label("Language");
                egui::ComboBox::from_id_salt("sas2_monster_language")
                    .selected_text(crate::tabs::utils::language_name(
                        sas_parser::Game::Sas2,
                        selected_language,
                    ))
                    .show_ui(ui, |ui| {
                        for index in crate::tabs::utils::language_indices(
                            sas_parser::Game::Sas2,
                            show_unused_languages,
                            def.titles.len().max(def.descriptions.len()),
                        ) {
                            ui.selectable_value(
                                &mut selected_language,
                                index,
                                crate::tabs::utils::language_name(
                                    sas_parser::Game::Sas2,
                                    index,
                                ),
                            );
                        }
                    });
            });

            let vanilla_title = vanilla
                .and_then(|v| v.titles.get(selected_language))
                .cloned();
            if let Some(title) = def.titles.get_mut(selected_language) {
                ui.label("Title");
                ui.text_edit_singleline(title);
                if let Some(v) = &vanilla_title
                    && v != title
                    && ui.button("Reset").clicked()
                {
                    *title = v.clone();
                }
            }
            let vanilla_desc = vanilla
                .and_then(|v| v.descriptions.get(selected_language))
                .cloned();
            if let Some(desc) = def.descriptions.get_mut(selected_language) {
                ui.label("Description");
                ui.text_edit_multiline(desc);
                if let Some(v) = &vanilla_desc
                    && v != desc
                    && ui.button("Reset").clicked()
                {
                    *desc = v.clone();
                }
            }

            ui.separator();
            if def.type_ == 1 {
                egui::CollapsingHeader::new("Stats")
                    .default_open(true)
                    .show(ui, |ui| {
                        float_field_row(ui, "HP", def, vanilla, 0, drag_speed);
                        float_field_row(ui, "Attack power", def, vanilla, 1, drag_speed);
                        float_field_row(ui, "Stamina", def, vanilla, 17, drag_speed);
                        float_field_row(ui, "Poise", def, vanilla, 39, drag_speed);
                        float_field_row(ui, "Poise attack", def, vanilla, 41, drag_speed);
                        float_field_row(ui, "Phase threshold", def, vanilla, 25, drag_speed);
                        float_field_row(ui, "Craze threshold", def, vanilla, 26, drag_speed);
                    });

                egui::CollapsingHeader::new("Defenses")
                    .default_open(true)
                    .show(ui, |ui| {
                        float_field_row(ui, "Physical", def, vanilla, 2, drag_speed);
                        float_field_row(ui, "Fire", def, vanilla, 3, drag_speed);
                        float_field_row(ui, "Cold", def, vanilla, 4, drag_speed);
                        float_field_row(ui, "Poison", def, vanilla, 5, drag_speed);
                        float_field_row(ui, "Lightning", def, vanilla, 6, drag_speed);
                        float_field_row(ui, "Dark", def, vanilla, 7, drag_speed);
                    });

                egui::CollapsingHeader::new("Behavior")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Behavior data");
                            ui.label("(?)").on_hover_text(
                                "AI, run and hover values drive movement and attack patterns.\n\
                                 Shield, riposte and dodge values tune the defensive behaviour.",
                            );
                        });
                        int_field_row(ui, "AI", def, vanilla, 8);
                        float_field_row(ui, "Run speed", def, vanilla, 9, drag_speed);
                        float_field_row(ui, "Hover speed", def, vanilla, 42, drag_speed);
                        float_field_row(ui, "Hover acceleration", def, vanilla, 43, drag_speed);
                        int_field_row(ui, "Summoner", def, vanilla, 44);
                        float_field_row(ui, "Shield time", def, vanilla, 60, drag_speed);
                        float_field_row(ui, "Shield cooldown", def, vanilla, 61, drag_speed);
                        float_field_row(ui, "Riposte distance", def, vanilla, 64, drag_speed);
                        float_field_row(ui, "Dodge cooldown", def, vanilla, 65, drag_speed);
                        float_field_row(ui, "Dodge window", def, vanilla, 66, drag_speed);
                    });
            } else if def.type_ == 4 {
                egui::CollapsingHeader::new("Stats")
                    .default_open(true)
                    .show(ui, |ui| {
                        float_field_row(ui, "Attack power", def, vanilla, 0, drag_speed);
                        float_field_row(ui, "Poise attack", def, vanilla, 1, drag_speed);
                    });
            } else if def.type_ == 3 {
                egui::CollapsingHeader::new("Behavior")
                    .default_open(true)
                    .show(ui, |ui| {
                        int_field_row(ui, "Required mage kills", def, vanilla, 0);
                    });
            }

            ui.separator();
            egui::CollapsingHeader::new("Hitbox and Render")
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Hitbox");
                        ui.label("(?)").on_hover_text(
                            "Damage-receiving box, centered on the monster's ground origin.\n\
                             Width spans +/- BoxWidth/2.\n\
                             BoxHeight extends up from the origin, BoxSubHeight down.\n\
                             Shadow Width/Height size the ground shadow only.",
                        );
                    });
                    draw_hurtbox_schematic(ui, def, hitbox_preview);
                    for (label, val, van) in [
                        ("Box Width:", &mut def.box_width, vanilla.map(|v| v.box_width)),
                        ("Box Height:", &mut def.box_height, vanilla.map(|v| v.box_height)),
                        (
                            "Box Sub Height:",
                            &mut def.box_sub_height,
                            vanilla.map(|v| v.box_sub_height),
                        ),
                        (
                            "Shadow Width:",
                            &mut def.shadow_width,
                            vanilla.map(|v| v.shadow_width),
                        ),
                        (
                            "Shadow Height:",
                            &mut def.shadow_height,
                            vanilla.map(|v| v.shadow_height),
                        ),
                    ] {
                        let changed = van.map(|vv| *val != vv).unwrap_or(true);
                        ui.horizontal(|ui| {
                            if changed {
                                ui.colored_label(CHANGED_COLOR, label);
                            } else {
                                ui.label(label);
                            }
                            ui.add(egui::DragValue::new(val));
                            if let Some(vv) = van
                                && *val != vv
                                && ui.button("Reset").clicked()
                            {
                                *val = vv;
                            }
                        });
                    }
                });

            if def.type_ == 0 || def.type_ == 6 {
                ui.separator();
                egui::CollapsingHeader::new("Equipment and cosmetics")
                    .default_open(true)
                    .show(ui, |ui| {
                        if def.type_ == 0 {
                            for (id, label) in [
                                (0, "Armor:"),
                                (1, "Helm:"),
                                (2, "Boots:"),
                                (3, "Gloves:"),
                            ] {
                                string_field_row(
                                    ui,
                                    label,
                                    def,
                                    vanilla,
                                    id,
                                    MonsterFieldPick::Item,
                                    drop_item_picker_target,
                                    pick_text,
                                );
                            }
                            named_field_row(ui, "Sex:", def, vanilla, 4, &["Male", "Female"]);
                            int_field_row(ui, "Ancestry:", def, vanilla, 5);
                            named_field_row(
                                ui,
                                "Eye color:",
                                def,
                                vanilla,
                                6,
                                &SAS2_EYE_NAMES,
                            );
                            named_field_row(ui, "Hair:", def, vanilla, 7, &SAS2_HAIR_NAMES);
                            named_field_row(
                                ui,
                                "Hair color:",
                                def,
                                vanilla,
                                8,
                                &SAS2_COLOR_NAMES,
                            );
                            named_field_row(ui, "Beard:", def, vanilla, 9, &SAS2_BEARD_NAMES);
                            named_field_row(
                                ui,
                                "Beard color:",
                                def,
                                vanilla,
                                10,
                                &SAS2_COLOR_NAMES,
                            );
                            named_field_row(
                                ui,
                                "Eyebrow color:",
                                def,
                                vanilla,
                                11,
                                &SAS2_COLOR_NAMES,
                            );
                            int_field_row(ui, "Boss form:", def, vanilla, 12);
                        } else {
                            int_field_row(ui, "Boss form:", def, vanilla, 1);
                        }
                    });
            }

            if def.type_ == 1 {
                egui::CollapsingHeader::new("Animations")
                    .show(ui, |ui| {
                        for (id, label) in [
                            (10, "Idle:"),
                            (11, "Run start:"),
                            (12, "Run end:"),
                            (13, "Run:"),
                            (14, "Attack:"),
                            (15, "Strong:"),
                            (16, "Special:"),
                        ] {
                            string_field_row(
                                ui,
                                label,
                                def,
                                vanilla,
                                id,
                                MonsterFieldPick::Animation,
                                drop_item_picker_target,
                                pick_text,
                            );
                        }
                    });
                egui::CollapsingHeader::new("Sounds")
                    .show(ui, |ui| {
                        for (id, label) in [
                            (18, "Vox jab:"),
                            (19, "Vox fierce:"),
                            (20, "Vox hit:"),
                            (21, "Vox die:"),
                            (22, "Vox laugh:"),
                            (23, "Vox scream:"),
                            (24, "Vox growl:"),
                            (40, "Step sound:"),
                        ] {
                            string_field_row(
                                ui,
                                label,
                                def,
                                vanilla,
                                id,
                                MonsterFieldPick::Sound,
                                drop_item_picker_target,
                                pick_text,
                            );
                        }
                    });
            } else if def.type_ == 6 {
                egui::CollapsingHeader::new("Sounds")
                    .show(ui, |ui| {
                        string_field_row(
                            ui,
                            "Step sound:",
                            def,
                            vanilla,
                            0,
                            MonsterFieldPick::Sound,
                            drop_item_picker_target,
                            pick_text,
                        );
                    });
            }

            ui.separator();
            let tiers = drop_tiers(def.type_);
            let has_drops = def
                .fields
                .iter()
                .any(|f| tiers.iter().any(|(t, p, c)| f.id == *t || f.id == *p || f.id == *c));
            if !tiers.is_empty() {
                egui::CollapsingHeader::new("Drops")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .button("Default drops")
                                .on_hover_text("Set all drops on this monster back to vanilla")
                                .clicked()
                            {
                                default_drops_on_def(def, vanilla);
                            }
                            if ui
                                .button("Copy drops (pick)")
                                .on_hover_text("Open the monster picker, then copy the selected monster's drops onto this one")
                                .clicked()
                            {
                                *drops_copy_picker_open = true;
                                copy_picker_search.clear();
                                *copy_picker_focus = true;
                            }
                            if ui
                                .button("Copy drops")
                                .on_hover_text("Copy this monster's drops to the clipboard")
                                .clicked()
                            {
                                copy_drops_from_def(def, drops_clipboard);
                            }
                            let has_clip = drops_clipboard.is_some();
                            let paste_resp =
                                ui.add_enabled(has_clip, egui::Button::new("Paste drops"));
                            let paste_hover = if has_clip {
                                match &drops_clipboard.as_ref().unwrap().source {
                                    Some(s) => {
                                        format!("Apply the copied drops (from {}) to this monster", s)
                                    }
                                    None => "Apply the copied drops to this monster".to_string(),
                                }
                            } else {
                                "Copy drops first".to_string()
                            };
                            if paste_resp.on_hover_text(paste_hover).clicked()
                                && let Some(clip) = drops_clipboard
                            {
                                paste_drops_to_def(def, clip);
                            }
                        });
                        ui.separator();
                        if !has_drops {
                            ui.label("No drop fields on this monster yet.");
                        } else {
                            egui::ScrollArea::vertical()
                                .max_height(280.0)
                                .show(ui, |ui| {
                                    for (ti, (type_id, prob_id, count_id)) in
                                        tiers.iter().enumerate()
                                    {
                                        let changed = vanilla
                                            .map(|v| {
                                                let vf = |id| {
                                                    v.fields
                                                        .iter()
                                                        .find(|f| f.id == id)
                                                        .map(|f| &f.value)
                                                };
                                                let cf = |id| {
                                                    def.fields
                                                        .iter()
                                                        .find(|f| f.id == id)
                                                        .map(|f| &f.value)
                                                };
                                                match (
                                                    cf(*type_id),
                                                    vf(*type_id),
                                                    cf(*prob_id),
                                                    vf(*prob_id),
                                                    cf(*count_id),
                                                    vf(*count_id),
                                                ) {
                                                    (
                                                        Some(a),
                                                        Some(b),
                                                        Some(c),
                                                        Some(d),
                                                        Some(e),
                                                        Some(f),
                                                    ) => {
                                                        monster_values_differ(a, b)
                                                            || monster_values_differ(c, d)
                                                            || monster_values_differ(e, f)
                                                    }
                                                    _ => true,
                                                }
                                            })
                                            .unwrap_or(true);

                                        let label = if changed {
                                            egui::RichText::new(format!("Item {}:", ti + 1))
                                                .color(CHANGED_COLOR)
                                        } else {
                                            egui::RichText::new(format!("Item {}:", ti + 1))
                                        };
                                        ui.horizontal(|ui| {
                                            ui.label(label);
                                            for (fi, id) in
                                                [*type_id, *prob_id, *count_id].iter().enumerate()
                                            {
                                                let Some(field) = def
                                                    .fields
                                                    .iter_mut()
                                                    .find(|f| f.id == *id)
                                                else {
                                                    continue;
                                                };
                                                let field_label = match fi {
                                                    1 => "Prob:",
                                                    2 => "Count:",
                                                    _ => "",
                                                };
                                                if !field_label.is_empty() {
                                                    ui.label(field_label);
                                                }
                                                match &mut field.value {
                                                    MonsterFieldValue::String(v) => {
                                                        ui.add(
                                                            egui::TextEdit::singleline(v)
                                                                .desired_width(
                                                                    ui.available_width() * 0.4,
                                                                ),
                                                        );
                                                        if fi == 0
                                                            && ui
                                                                .small_button("Pick")
                                                                .on_hover_text(
                                                                    "Pick an item from the catalog",
                                                                )
                                                                .clicked()
                                                        {
                                                            *drop_item_picker_target = Some(*id);
                                                            *drop_item_picker_focus = true;
                                                        }
                                                    }
                                                    MonsterFieldValue::Float(v) => {
                                                        ui.add(
                                                            egui::DragValue::new(v)
                                                                .speed(drag_speed),
                                                        );
                                                    }
                                                    MonsterFieldValue::Int(v) => {
                                                        ui.add(egui::DragValue::new(v));
                                                    }
                                                }
                                            }
                                        });
                                    }
                                });
                        }
                    });
            }

            // Fields: only the ids that are not shown in a dedicated section above.
            let mut hidden: std::collections::HashSet<i32> = std::collections::HashSet::new();
            match def.type_ {
                0 => hidden.extend(0..=12),
                1 => {
                    hidden.extend([
                        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 17, 25, 26, 39, 41, 42, 43, 44,
                        60, 61, 64, 65, 66, 40,
                    ]);
                    hidden.extend(10..=24);
                    hidden.extend(45..=59);
                }
                3 => {
                    hidden.insert(0);
                }
                4 => {
                    hidden.insert(0);
                    hidden.insert(1);
                }
                5 => hidden.extend(0..=14),
                6 => {
                    hidden.insert(0);
                    hidden.insert(1);
                }
                _ => {}
            }
            let visible_fields = def.fields.iter().filter(|f| !hidden.contains(&f.id)).count();
            egui::CollapsingHeader::new(format!("Fields ({})", visible_fields)).show(ui, |ui| {
                if ui
                    .button("Copy logic from...")
                    .on_hover_text("Replace this monster's fields and flags with another monster's")
                    .clicked()
                {
                    *request_copy_picker = true;
                }

                let mut remove_field: Option<usize> = None;
                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .show(ui, |ui| {
                        for (field_index, field) in def.fields.iter_mut().enumerate() {
                            if hidden.contains(&field.id) {
                                continue;
                            }
                            let fname = format!(
                                "{}: {}",
                                field.id,
                                monster_names::get_monster_field_name(def.type_, field.id)
                            );
                            let changed = vanilla
                                .and_then(|vdef| {
                                    vdef.fields.iter().find(|vf| vf.id == field.id)
                                })
                                .map(|vf| monster_values_differ(&field.value, &vf.value))
                                .unwrap_or(true);

                            let label = if changed {
                                egui::RichText::new(&fname).color(CHANGED_COLOR)
                            } else {
                                egui::RichText::new(&fname)
                            };

                            ui.horizontal(|ui| {
                                ui.label(label);
                                match &mut field.value {
                                    MonsterFieldValue::Float(v) => {
                                        ui.add(
                                            egui::DragValue::new(v).speed(drag_speed),
                                        );
                                        if let Some(vanilla_def) = vanilla
                                            && let Some(vf) = vanilla_def
                                                .fields
                                                .iter()
                                                .find(|vf| vf.id == field.id)
                                            && monster_values_differ(
                                                &field.value,
                                                &vf.value,
                                            )
                                            && ui.button("Reset").clicked()
                                        {
                                            field.value = vf.value.clone();
                                        }
                                        let mults = field_mults
                                            .entry(def.name.clone())
                                            .or_default();
                                        let mul = mults.entry(field.id).or_insert(1.0);
                                        let mul_changed = (*mul - 1.0).abs() > 0.001;
                                        ui.add(
                                            egui::DragValue::new(mul)
                                                .speed(0.01)
                                                .range(0.0..=100.0)
                                                .prefix("x")
                                                .custom_formatter(|n, _| {
                                                    format!("{:.2}", n)
                                                })
                                                .custom_parser(|s| {
                                                    s.trim_start_matches(['x', 'X'])
                                                        .parse::<f64>()
                                                        .ok()
                                                }),
                                        )
                                        .on_hover_text(
                                            "Multiplier vs the field value: 1.0 = unchanged, 0.5 = half, 2.0 = double. (0 is treated as unchanged, use a small value like 0.01 for near-zero.)",
                                        );
                                        if mul_changed && ui.button("Reset").clicked() {
                                            *mul = 1.0;
                                        }
                                        if *mul == 1.0 {
                                            mults.remove(&field.id);
                                        }
                                    }
                                    MonsterFieldValue::Int(v) => {
                                        ui.add(egui::DragValue::new(v));
                                        if let Some(vanilla_def) = vanilla
                                            && let Some(vf) = vanilla_def
                                                .fields
                                                .iter()
                                                .find(|vf| vf.id == field.id)
                                            && monster_values_differ(
                                                &field.value,
                                                &vf.value,
                                            )
                                            && ui.button("Reset").clicked()
                                        {
                                            field.value = vf.value.clone();
                                        }
                                    }
                                    MonsterFieldValue::String(v) => {
                                        ui.text_edit_singleline(v);
                                        if let Some(vanilla_def) = vanilla
                                            && let Some(vf) = vanilla_def
                                                .fields
                                                .iter()
                                                .find(|vf| vf.id == field.id)
                                            && monster_values_differ(
                                                &field.value,
                                                &vf.value,
                                            )
                                            && ui.button("Reset").clicked()
                                        {
                                            field.value = vf.value.clone();
                                        }
                                    }
                                }
                                if ui
                                    .small_button("x")
                                    .on_hover_text("Remove this field")
                                    .clicked()
                                {
                                    remove_field = Some(field_index);
                                }
                            });
                        }
                    });

                if let Some(field_index) = remove_field
                    && field_index < def.fields.len()
                {
                    def.fields.remove(field_index);
                }
            });

            ui.separator();
            let flag_count = monster_names::get_monster_flag_count(def.type_);
            egui::CollapsingHeader::new(format!(
                "Flags ({} active / {} total)",
                def.flags.len(),
                flag_count
            ))
            .show(ui, |ui| {
                if let Some(vanilla) = vanilla
                    && ui
                        .button("Reset flags to vanilla")
                        .on_hover_text("Restore every flag from the game's data")
                        .clicked()
                {
                    def.flags = vanilla.flags.clone();
                }
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for flag in 0..flag_count {
                            let is_set = def.flags.contains(&flag);
                            let vanilla_set =
                                vanilla.map(|vanilla| vanilla.flags.contains(&flag));
                            let changed = vanilla_set
                                .map(|vanilla_set| vanilla_set != is_set)
                                .unwrap_or(false);
                            let label = format!(
                                "[{}] {}",
                                flag,
                                monster_names::get_monster_flag_name(def.type_, flag)
                            );
                            let label = if changed {
                                egui::RichText::new(label).color(CHANGED_COLOR)
                            } else {
                                egui::RichText::new(label)
                            };
                            let mut checked = is_set;
                            if ui.checkbox(&mut checked, label).changed() {
                                if checked {
                                    if !def.flags.contains(&flag) {
                                        def.flags.push(flag);
                                        def.flags.sort_unstable();
                                    }
                                } else {
                                    def.flags.retain(|value| *value != flag);
                                }
                            }
                            if let Some(vanilla_set) = vanilla_set
                                && vanilla_set != checked
                                && ui.small_button("Reset").clicked()
                            {
                                if vanilla_set {
                                    if !def.flags.contains(&flag) {
                                        def.flags.push(flag);
                                        def.flags.sort_unstable();
                                    }
                                } else {
                                    def.flags.retain(|value| *value != flag);
                                }
                            }
                        }
                        let extra: Vec<i32> = def
                            .flags
                            .iter()
                            .copied()
                            .filter(|flag| *flag >= flag_count)
                            .collect();
                        if !extra.is_empty() {
                            ui.separator();
                            ui.label(egui::RichText::new("Unknown flags (raw):").italics());
                            for flag in extra {
                                ui.label(format!("  [{flag}] Unknown Flag"));
                            }
                        }
                    });
            });

            ui.separator();
            egui::CollapsingHeader::new("Unused").show(ui, |ui| {
                ui.label(
                    "The game serializes these values but does not read them for monsters.",
                );
                field_row(
                    ui,
                    "Cost:",
                    vanilla
                        .map(|v| (def.cost - v.cost).abs() > 0.001)
                        .unwrap_or(true),
                    |ui| {
                        let mut cost = def.cost;
                        if ui
                            .add(egui::DragValue::new(&mut cost).speed(1.0))
                            .changed()
                        {
                            def.cost = cost;
                        }
                        if let Some(v) = vanilla
                            && (cost - v.cost).abs() > 0.001
                            && ui.button("Reset").clicked()
                        {
                            def.cost = v.cost;
                        }
                    },
                );
                field_row(
                    ui,
                    "Alt Img:",
                    vanilla.map(|v| def.alt_img != v.alt_img).unwrap_or(true),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut def.alt_img));
                            if ui
                                .small_button("Pick icon")
                                .on_hover_text("Pick the alternate item atlas icon")
                                .clicked()
                            {
                                picker_requests.alt_icon_picker = true;
                            }
                        });
                        if let Some(v) = vanilla
                            && def.alt_img != v.alt_img
                            && ui.button("Reset").clicked()
                        {
                            def.alt_img = v.alt_img;
                        }
                    },
                );
            });

            ui.separator();
            if ui
                .button("Clone")
                .on_hover_text("Duplicate this monster under a unique name")
                .clicked()
            {
                *clone_requested = true;
            }
        });
}

fn draw_hurtbox_schematic(ui: &mut Ui, def: &MonsterDef, preview: Option<&HitboxPreview>) {
    use egui::{Color32, Pos2, Rect, Stroke};

    let bw = def.box_width.max(1) as f32;
    let bh = def.box_height.max(0) as f32;
    let bsh = def.box_sub_height.max(0) as f32;
    let sw = def.shadow_width.max(0) as f32;

    // Extents from the origin, expanded to contain both the box and (if present) the sprite.
    let mut ext_l = bw * 0.5;
    let mut ext_r = bw * 0.5;
    let mut ext_u = bh;
    let mut ext_d = bsh;
    if let Some(p) = preview {
        let (ox, oy) = p.origin;
        let (pw, ph) = (p.size.0 as f32, p.size.1 as f32);
        ext_l = ext_l.max(ox);
        ext_r = ext_r.max(pw - ox);
        ext_u = ext_u.max(oy);
        ext_d = ext_d.max(ph - oy);
    }
    let total_w = (ext_l + ext_r).max(1.0);
    let total_h = (ext_u + ext_d).max(1.0);

    let area = egui::vec2(ui.available_width().min(260.0), 200.0);
    let (rect, _) = ui.allocate_exact_size(area, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_gray(28));

    let pad = 18.0;
    let scale = ((rect.width() - 2.0 * pad) / total_w).min((rect.height() - 2.0 * pad) / total_h);
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }

    // Origin position inside the drawing area.
    let cx = rect.min.x + pad + ext_l * scale;
    let origin_y = rect.min.y + pad + ext_u * scale;

    // Sprite (behind the box).
    if let Some(p) = preview {
        let (ox, oy) = p.origin;
        let (pw, ph) = (p.size.0 as f32, p.size.1 as f32);
        let top_left = Pos2::new(cx - ox * scale, origin_y - oy * scale);
        let spr_rect = Rect::from_min_size(top_left, egui::vec2(pw * scale, ph * scale));
        painter.image(
            p.handle.id(),
            spr_rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    // Hurtbox.
    let left = cx - bw * 0.5 * scale;
    let right = cx + bw * 0.5 * scale;
    let top = origin_y - bh * scale;
    let bottom = origin_y + bsh * scale;
    let box_rect = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom));
    painter.rect_filled(
        box_rect,
        0.0,
        Color32::from_rgba_unmultiplied(220, 60, 60, 40),
    );
    painter.rect_stroke(
        box_rect,
        0.0,
        Stroke::new(1.5_f32, Color32::from_rgb(230, 80, 80)),
        egui::StrokeKind::Middle,
    );

    // Ground shadow (width only, drawn at the origin line).
    if sw > 0.0 {
        let half = sw * 0.5 * scale;
        painter.line_segment(
            [
                Pos2::new(cx - half, origin_y),
                Pos2::new(cx + half, origin_y),
            ],
            Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(120, 120, 180, 160)),
        );
    }

    // Origin marker (ground position).
    let oc = Color32::from_rgb(255, 220, 80);
    painter.line_segment(
        [Pos2::new(cx - 5.0, origin_y), Pos2::new(cx + 5.0, origin_y)],
        Stroke::new(1.5_f32, oc),
    );
    painter.line_segment(
        [Pos2::new(cx, origin_y - 5.0), Pos2::new(cx, origin_y + 5.0)],
        Stroke::new(1.5_f32, oc),
    );
}
pub mod sas1 {
    use crate::config::ResalinatedConfig;
    use crate::sas1_resalinated::Sas1State;
    use crate::tabs::monster_grid::{
        TileEntry, TileGroup, TileSelection, monster_tile_styled, tile_grid,
    };
    use super::{TAG_SAS1_MONSTER_TYPE, sas1_monster_type_entries};
    use eframe::egui;
    use egui::{Ui, vec2};
    use sas_parser::sas1::catalog::MonsterDef;
    use std::collections::HashMap;

    fn monster_item_icon(
        ui: &mut Ui,
        def: &sas_parser::sas1::catalog::LootDef,
        atlas: Option<&crate::atlas::ItemAtlas>,
        editor: &crate::image_editor::ImageEditor,
        size: f32,
    ) -> egui::Response {
        let capacity = editor.capacity as i32;
        if capacity > 0 && def.img >= capacity {
            let local = def.img - capacity;
            if let Some((_, handle)) = editor.icons.iter().find(|(index, _)| *index == local) {
                return ui.add(egui::Button::image(
                    egui::Image::from_texture(handle).fit_to_exact_size(egui::vec2(size, size)),
                ));
            }
        }
        if let Some(atlas) = atlas
            && let Some(uv) = atlas.icon_uv_for_img(def.img)
        {
            return ui.add(egui::Button::image(
                egui::Image::from_texture(&atlas.texture)
                    .fit_to_exact_size(egui::vec2(size, size))
                    .uv(uv),
            ));
        }
        crate::tabs::monster_grid::placeholder_tile(ui, size)
    }

    const HAIR_NAMES: [&str; 25] = [
        "Bald",
        "Short",
        "Messy",
        "Dreads",
        "Emo",
        "Bob",
        "Crew",
        "Topknot",
        "Princess",
        "Shaved",
        "Mohawk",
        "Buns",
        "Spiky",
        "Shag",
        "Wavy",
        "Balding",
        "Dual",
        "Cropped",
        "Firestarter",
        "Short Fro",
        "Short Round",
        "Dumb Bob",
        "Hip",
        "Natural",
        "Smooth Dreads",
    ];

    const BEARD_NAMES: [&str; 11] = [
        "None",
        "Beard",
        "Goatee",
        "Moustache",
        "Epic",
        "True Goat",
        "Full",
        "Soul",
        "Whiskers",
        "Fancy Goat",
        "Hipster",
    ];

    const HAIR_COLOR_NAMES: [&str; 18] = [
        "Black",
        "Dark Brown",
        "Brown",
        "Cream",
        "Blonde",
        "Sandy",
        "Orange",
        "Auburn",
        "Gray",
        "White",
        "Bright White",
        "Blue",
        "Magenta",
        "Green",
        "Red",
        "Purple",
        "Teal",
        "Pink",
    ];

    const EYE_NAMES: [&str; 10] = [
        "Brown",
        "Gray",
        "Blue",
        "Green",
        "Silver",
        "Black",
        "Red",
        "Clear",
        "Light Blue",
        "Yellow",
    ];

    fn f32_row(ui: &mut Ui, label: &str, value: &mut f32, vanilla: Option<f32>, speed: f32) {
        let changed = vanilla.is_some_and(|vanilla| (vanilla - *value).abs() > 0.0001);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(egui::DragValue::new(value).speed(speed));
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla;
        }
        ui.end_row();
    }

    fn i32_row(ui: &mut Ui, label: &str, value: &mut i32, vanilla: Option<i32>) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != *value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(egui::DragValue::new(value));
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla;
        }
        ui.end_row();
    }

    fn bool_row(ui: &mut Ui, label: &str, value: &mut bool, vanilla: Option<bool>) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != *value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.checkbox(value, "");
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla;
        }
        ui.end_row();
    }

    fn string_row(ui: &mut Ui, label: &str, value: &mut String, vanilla: Option<&String>) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(egui::TextEdit::singleline(value).desired_width(220.0));
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla.clone();
        }
        ui.end_row();
    }

    fn multiline_row(ui: &mut Ui, label: &str, value: &mut String, vanilla: Option<&String>) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.add(
            egui::TextEdit::multiline(value)
                .desired_width(220.0)
                .desired_rows(2),
        );
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla.clone();
        }
        ui.end_row();
    }

    fn named_int_row(
        ui: &mut Ui,
        label: &str,
        value: &mut i32,
        names: &[&str],
        vanilla: Option<i32>,
    ) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != *value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        let selected = names.get(*value as usize).copied().unwrap_or("Unknown");
        egui::ComboBox::from_id_salt(label)
            .selected_text(format!("{} {}", value, selected))
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    ui.selectable_value(value, index as i32, format!("{} {}", index, name));
                }
            });
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla;
        }
        ui.end_row();
    }

    fn hair_row(ui: &mut Ui, label: &str, value: &mut i32, vanilla: Option<i32>) {
        named_int_row(ui, label, value, &HAIR_NAMES, vanilla);
    }

    fn beard_row(ui: &mut Ui, label: &str, value: &mut i32, vanilla: Option<i32>) {
        named_int_row(ui, label, value, &BEARD_NAMES, vanilla);
    }

    fn hair_color_row(ui: &mut Ui, label: &str, value: &mut i32, vanilla: Option<i32>) {
        named_int_row(ui, label, value, &HAIR_COLOR_NAMES, vanilla);
    }

    fn eye_color_row(ui: &mut Ui, label: &str, value: &mut i32, vanilla: Option<i32>) {
        named_int_row(ui, label, value, &EYE_NAMES, vanilla);
    }

    fn monster_type_row(
        ui: &mut Ui,
        value: &mut i32,
        vanilla: Option<i32>,
        picker: &mut crate::tabs::picker::ChoicePicker,
    ) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != *value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, "Type");
        } else {
            ui.label("Type");
        }
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(value));
            if ui
                .small_button("Pick")
                .on_hover_text("Pick a monster type")
                .clicked()
            {
                picker.open(
                    TAG_SAS1_MONSTER_TYPE,
                    "Pick monster type",
                    sas1_monster_type_entries(),
                    Some(*value),
                    None,
                );
            }
            ui.label(match *value {
                0 => "NPC",
                1 => "Monster",
                2 => "Chest",
                3 => "Switch",
                4 => "Tripwire",
                5 => "Trap",
                6 => "Destructible Trap",
                7 => "Critter",
                8 => "Mimic",
                9 => "Extractable",
                _ => "Other",
            });
        });
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla;
        }
        ui.end_row();
    }

    fn equipment_row(
        ui: &mut Ui,
        label: &str,
        slot: usize,
        value: &mut String,
        vanilla: Option<&String>,
        state: &mut Sas1State,
    ) {
        let changed = vanilla.is_some_and(|vanilla| vanilla != value);
        if changed {
            ui.colored_label(crate::tabs::utils::CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
            if ui
                .small_button("Pick...")
                .on_hover_text("Pick an item from the loot catalog")
                .clicked()
            {
                state.monster_equipment_picker = Some(slot);
                state.monster_equipment_search.clear();
                state.monster_picker_focus = true;
            }
        });
        if let Some(vanilla) = vanilla
            && changed
            && ui.small_button("Reset").clicked()
        {
            *value = vanilla.clone();
        }
        ui.end_row();
    }

    fn animation_row(
        ui: &mut Ui,
        label: &str,
        slot: usize,
        value: &mut String,
        state: &mut Sas1State,
    ) {
        ui.label(label);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
            if ui
                .small_button("Pick...")
                .on_hover_text("Pick an animation name from this monster's character def")
                .clicked()
            {
                state.monster_anim_picker = Some(slot);
                state.monster_anim_search.clear();
                state.monster_picker_focus = true;
            }
        });
        ui.label("");
        ui.end_row();
    }

    fn sound_row(ui: &mut Ui, label: &str, slot: usize, value: &mut String, state: &mut Sas1State) {
        ui.label(label);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
            if ui
                .small_button("Pick...")
                .on_hover_text("Pick a sound used by another monster")
                .clicked()
            {
                state.monster_sound_picker = Some(slot);
                state.monster_sound_search.clear();
                state.monster_picker_focus = true;
            }
        });
        ui.label("");
        ui.end_row();
    }

    fn draw_sas1_hurtbox_schematic(
        ui: &mut Ui,
        def: &MonsterDef,
        preview: Option<&egui::TextureHandle>,
    ) {
        let width = def.box_width.max(1.0);
        let height = def.box_height.max(1.0);
        let area = egui::vec2(ui.available_width().min(260.0), 200.0);
        let (rect, _) = ui.allocate_exact_size(area, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, egui::Color32::from_gray(28));

        let pad = 18.0;
        let scale = ((rect.width() - 2.0 * pad) / width.max(1.0))
            .min((rect.height() - 2.0 * pad) / height.max(1.0))
            .max(0.01);
        let origin_x = rect.center().x;
        let origin_y = rect.min.y + pad + height * scale;

        if let Some(handle) = preview {
            let size = handle.size_vec2();
            let sprite_scale = (height * scale / size.y.max(1.0)).min(1.0);
            let sprite_size = egui::vec2(size.x * sprite_scale, size.y * sprite_scale);
            let sprite_rect = egui::Rect::from_min_size(
                egui::pos2(origin_x - sprite_size.x / 2.0, origin_y - sprite_size.y),
                sprite_size,
            );
            painter.image(
                handle.id(),
                sprite_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }

        let box_rect = egui::Rect::from_min_max(
            egui::pos2(origin_x - width * 0.5 * scale, origin_y - height * scale),
            egui::pos2(origin_x + width * 0.5 * scale, origin_y),
        );
        painter.rect_filled(
            box_rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(220, 60, 60, 40),
        );
        painter.rect_stroke(
            box_rect,
            0.0,
            egui::Stroke::new(1.5, egui::Color32::from_rgb(230, 80, 80)),
            egui::StrokeKind::Middle,
        );

        let origin = egui::Color32::from_rgb(255, 220, 80);
        painter.line_segment(
            [
                egui::pos2(origin_x - 5.0, origin_y),
                egui::pos2(origin_x + 5.0, origin_y),
            ],
            egui::Stroke::new(1.5, origin),
        );
        painter.line_segment(
            [
                egui::pos2(origin_x, origin_y - 5.0),
                egui::pos2(origin_x, origin_y + 5.0),
            ],
            egui::Stroke::new(1.5, origin),
        );
    }

    impl Sas1State {
        /// Sprites composed per frame. SaS1 sprites are built on the spot, so a screenful at once would freeze the window.
        const SPRITES_PER_FRAME: usize = 6;

        pub fn show_monsters(&mut self, ui: &mut Ui, config: &ResalinatedConfig) {
            if self.monsters.is_none() {
                ui.label("Load the game folder first.");
                return;
            }
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.text_edit_singleline(&mut self.monster_search);
                crate::tabs::multisel::mouse_help_button(ui, &[]);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.monster_show_modified, "Show only changed");
            });
            ui.horizontal(|ui| {
                if ui
                    .button("New monster")
                    .on_hover_text("Add a blank monster at the end of the catalog")
                    .clicked()
                {
                    self.new_monster();
                }
                let can_clone = self.monster_selected.is_some();
                if ui
                    .add_enabled(can_clone, egui::Button::new("Clone selected"))
                    .on_hover_text("Duplicate the selected monster under a unique name")
                    .clicked()
                {
                    self.clone_selected_monster();
                }
                if ui
                    .button("Remove all by type...")
                    .on_hover_text("Remove custom monsters and skip vanilla monsters by type")
                    .clicked()
                {
                    self.monsters_remove_all_open = true;
                    self.monsters_remove_all_types.clear();
                }
            });
            ui.add_space(4.0);

            let full_width = ui.available_width();
            egui::Panel::right("sas1_res_monster_details")
                .frame(egui::Frame::side_top_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .resizable(true)
                .default_size(full_width * 0.4)
                .min_size(250.0)
                .max_size(full_width * 0.8)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if self.monster_selected_many.len() > 1 {
                        self.show_monsters_multi_edit(ui);
                    } else {
                        self.show_monster_details(ui, config);
                    }
                });

            // Group by type, like the SaS2 tab groups by type and subtype.
            let filter = self.monster_search.trim().to_lowercase();
            let mut grouped: HashMap<&'static str, Vec<TileEntry>> = HashMap::new();
            if let Some(catalog) = self.monsters.as_ref() {
                for (index, monster) in catalog.monsters.iter().enumerate() {
                    if !self.monster_matches_filter(monster, &filter) {
                        continue;
                    }
                    let title = monster
                        .title
                        .get(self.monster_language)
                        .filter(|title| !title.is_empty())
                        .or_else(|| monster.title.first().filter(|title| !title.is_empty()))
                        .cloned()
                        .unwrap_or_else(|| monster.name.clone());
                    grouped
                        .entry(monster.type_name())
                        .or_default()
                        .push(TileEntry {
                            id: index,
                            display_name: title,
                            extra_lines: 0,
                        });
                }
            }
            let mut titles: Vec<&'static str> = grouped.keys().copied().collect();
            titles.sort();
            let groups: Vec<TileGroup> = titles
                .into_iter()
                .map(|title| TileGroup {
                    title: title.to_string(),
                    entries: grouped.remove(title).unwrap_or_default(),
                    ..Default::default()
                })
                .collect();

            let ctx = ui.ctx().clone();
            let mut sprites_left = Self::SPRITES_PER_FRAME;
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ui.style()).inner_margin(egui::Margin::same(2)))
                .show(ui, |ui| {
                    let mut gsel = std::mem::take(&mut self.monster_grid_sel);
                    let mut selected = self.monster_selected;
                    let mut many = std::mem::take(&mut self.monster_selected_many);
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
                            let modified = self
                                .monsters
                                .as_ref()
                                .and_then(|catalog| catalog.monsters.get(entry.id))
                                .is_some_and(|def| self.monster_is_modified(def));
                            let texture =
                                self.monster_tile_texture(&ctx, entry.id, &mut sprites_left);
                            monster_tile_styled(
                                ui,
                                texture.as_ref(),
                                &entry.display_name,
                                metrics,
                                is_sel,
                                None,
                                modified,
                            )
                        },
                    );
                    self.monster_grid_sel = gsel;
                    self.monster_selected = selected;
                    self.monster_selected_many = many;
                });

            self.show_drop_picker(ui.ctx());
            self.show_monster_pickers(ui.ctx());
            self.show_remove_all_monsters(ui.ctx());
        }

        fn show_remove_all_monsters(&mut self, ctx: &egui::Context) {
            if !self.monsters_remove_all_open {
                return;
            }
            let mut open = self.monsters_remove_all_open;
            let mut categories: Vec<String> = self
                .monsters
                .as_ref()
                .map(|catalog| {
                    catalog
                        .monsters
                        .iter()
                        .map(|monster| monster.type_name().to_string())
                        .collect()
                })
                .unwrap_or_default();
            categories.sort();
            categories.dedup();
            let mut remove = false;
            egui::Window::new("Remove all by type")
                .collapsible(false)
                .resizable(true)
                .default_width(320.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    crate::tabs::multisel::category_checkboxes(
                        ui,
                        &categories,
                        &mut self.monsters_remove_all_types,
                    );
                    ui.separator();
                    if ui
                        .add_enabled(
                            !self.monsters_remove_all_types.is_empty(),
                            egui::Button::new("Remove"),
                        )
                        .clicked()
                    {
                        remove = true;
                    }
                });
            self.monsters_remove_all_open = open;
            if remove {
                let selected = self.monsters_remove_all_types.clone();
                let vanilla: std::collections::HashSet<String> =
                    self.vanilla_monster_index.keys().cloned().collect();
                if let Some(catalog) = self.monsters.as_mut() {
                    catalog.monsters.retain(|monster| {
                        let group = monster.type_name();
                        if selected.contains(group) {
                            vanilla.contains(&monster.name)
                        } else {
                            true
                        }
                    });
                }
                self.monster_selected = None;
                self.monster_selected_many.clear();
                self.monster_grid_sel.reset_gesture();
                self.status = format!(
                    "Removed custom monsters in {} types. Vanilla monsters were kept.",
                    selected.len()
                );
            }
        }

        /// The sprite of one catalog monster, built a few per frame. Failures are remembered.
        fn monster_tile_texture(
            &mut self,
            ctx: &egui::Context,
            index: usize,
            sprites_left: &mut usize,
        ) -> Option<egui::TextureHandle> {
            let monster = self.monsters.as_ref()?.monsters.get(index)?;
            let (def, texture) = (monster.def.clone(), monster.texture.clone());
            let key = if def.is_empty() {
                texture.clone()
            } else {
                def.clone()
            };
            if let Some(handle) = self.monster_textures.get(&key) {
                return Some(handle.clone());
            }
            if self.monster_texture_failed.contains(&key) {
                return None;
            }
            if *sprites_left == 0 {
                // Come back next frame for the rest.
                ctx.request_repaint();
                return None;
            }
            *sprites_left -= 1;
            let handle = self.monster_texture(ctx, &def, &texture);
            if handle.is_none() {
                self.monster_texture_failed.insert(key);
            }
            handle
        }

        fn monster_at(&self, index: usize) -> Option<&MonsterDef> {
            self.monsters
                .as_ref()
                .and_then(|catalog| catalog.monsters.get(index))
        }

        fn monster_matches_filter(&self, monster: &MonsterDef, filter: &str) -> bool {
            if !filter.is_empty() {
                let matches_name = monster.name.to_lowercase().contains(filter);
                let matches_title = monster
                    .title
                    .first()
                    .is_some_and(|title| title.to_lowercase().contains(filter));
                if !matches_name && !matches_title {
                    return false;
                }
            }
            if self.monster_show_modified {
                return self.monster_is_modified(monster);
            }
            true
        }

        fn monster_is_modified(&self, monster: &MonsterDef) -> bool {
            match self.vanilla_monster_index.get(&monster.name) {
                Some(&position) => self
                    .vanilla_monsters
                    .as_ref()
                    .and_then(|catalog| catalog.monsters.get(position))
                    .is_none_or(|vanilla| vanilla != monster),
                None => true,
            }
        }

        fn unique_monster_name(&self, base: &str) -> String {
            let used: std::collections::HashSet<&str> = self
                .monsters
                .as_ref()
                .map(|catalog| {
                    catalog
                        .monsters
                        .iter()
                        .map(|monster| monster.name.as_str())
                        .collect()
                })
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

        fn new_monster(&mut self) {
            let name = self.unique_monster_name("new_monster");
            if let Some(catalog) = self.monsters.as_mut() {
                let mut def = MonsterDef {
                    name,
                    ..Default::default()
                };
                def.title = vec![String::new(); 13];
                def.desc = vec![String::new(); 13];
                def.drops = vec![Default::default(); 6];
                catalog.monsters.push(def);
                let index = catalog.monsters.len() - 1;
                self.monster_selected = Some(index);
                self.monster_selected_many.clear();
                self.monster_selected_many.insert(index);
            }
        }

        fn clone_selected_monster(&mut self) {
            let Some(index) = self.monster_selected else {
                return;
            };
            let Some(source) = self.monster_at(index).cloned() else {
                return;
            };
            let mut clone = source;
            clone.name = self.unique_monster_name(&clone.name);
            if let Some(catalog) = self.monsters.as_mut() {
                catalog.monsters.push(clone);
                let index = catalog.monsters.len() - 1;
                self.monster_selected = Some(index);
                self.monster_selected_many.clear();
                self.monster_selected_many.insert(index);
            }
        }

        fn delete_selected_monster(&mut self) {
            let Some(index) = self.monster_selected else {
                return;
            };
            let Some(monster) = self.monster_at(index) else {
                return;
            };
            if self.vanilla_monster_index.contains_key(&monster.name) {
                self.status =
                    "Vanilla monsters cannot be deleted. Use Reset to vanilla instead.".to_string();
                return;
            }
            if let Some(catalog) = self.monsters.as_mut() {
                if index < catalog.monsters.len() {
                    catalog.monsters.remove(index);
                }
            }
            self.monster_selected = None;
            self.monster_selected_many.clear();
        }

        fn reset_selected_monster(&mut self) {
            let Some(index) = self.monster_selected else {
                return;
            };
            let Some(monster) = self.monster_at(index).cloned() else {
                return;
            };
            let Some(&position) = self.vanilla_monster_index.get(&monster.name) else {
                return;
            };
            let Some(vanilla) = self
                .vanilla_monsters
                .as_ref()
                .and_then(|catalog| catalog.monsters.get(position))
                .cloned()
            else {
                return;
            };
            if let Some(catalog) = self.monsters.as_mut() {
                if index < catalog.monsters.len() {
                    catalog.monsters[index] = vanilla;
                }
            }
            self.status = format!("Reset {} to vanilla.", monster.name);
        }

        fn show_monster_pickers(&mut self, ctx: &egui::Context) {
            self.show_equipment_picker(ctx);
            self.show_animation_picker(ctx);
            self.show_sound_picker(ctx);
        }

        fn show_equipment_picker(&mut self, ctx: &egui::Context) {
            let Some(slot) = self.monster_equipment_picker else {
                return;
            };
            let mut open = true;
            let mut chosen = None;
            let search = &mut self.monster_equipment_search;
            let focus = &mut self.monster_picker_focus;
            let loot = self.loot.as_ref();
            let atlas = self.item_atlas.as_ref();
            let editor = &self.image_editor;
            egui::Window::new("Pick equipment")
                .open(&mut open)
                .resizable(true)
                .default_width(420.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Search");
                        let response = ui.text_edit_singleline(search);
                        if *focus {
                            response.request_focus();
                            *focus = false;
                        }
                    });
                    ui.separator();
                    let needle = search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(460.0)
                        .show(ui, |ui| {
                            if let Some(loot) = loot {
                                for def in loot.flat_iter() {
                                    let title = def
                                        .title
                                        .first()
                                        .filter(|title| !title.is_empty())
                                        .cloned()
                                        .unwrap_or_else(|| def.name.clone());
                                    if !needle.is_empty()
                                        && !def.name.to_lowercase().contains(&needle)
                                        && !def
                                            .title
                                            .iter()
                                            .any(|title| title.to_lowercase().contains(&needle))
                                    {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        monster_item_icon(ui, def, atlas, editor, 24.0);
                                        if ui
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
                    if ui.button("Clear").clicked() {
                        chosen = Some(String::new());
                    }
                });
            if !open {
                self.monster_equipment_picker = None;
                self.monster_equipment_search.clear();
            }
            if let Some(name) = chosen {
                if let Some(monster) = self
                    .monster_selected
                    .and_then(|index| self.monsters.as_mut()?.monsters.get_mut(index))
                {
                    match slot {
                        0 => monster.helm = name,
                        1 => monster.armor = name,
                        2 => monster.gloves = name,
                        3 => monster.boots = name,
                        4 => monster.weapon = name,
                        5 => monster.shield = name,
                        _ => {}
                    }
                }
                self.monster_equipment_picker = None;
                self.monster_equipment_search.clear();
            }
        }

        fn show_animation_picker(&mut self, ctx: &egui::Context) {
            let Some(slot) = self.monster_anim_picker else {
                return;
            };
            let def_name = self
                .monster_selected
                .and_then(|index| self.monster_at(index))
                .map(|monster| monster.def.clone())
                .unwrap_or_default();
            let root = self.root.clone();
            let classic = self.classic;
            let names: Vec<String> = if def_name.is_empty() {
                Vec::new()
            } else {
                root.as_deref()
                    .and_then(|root| {
                        sas_parser::sas1::sprite::load_char_def(root, &def_name, !classic).ok()
                    })
                    .map(|char_def| {
                        let mut names: Vec<String> = char_def
                            .animations
                            .iter()
                            .filter_map(|animation| animation.as_ref())
                            .map(|animation| animation.name.clone())
                            .filter(|name| !name.is_empty())
                            .collect();
                        names.sort();
                        names.dedup();
                        names
                    })
                    .unwrap_or_default()
            };

            let mut open = true;
            let mut chosen = None;
            let search = &mut self.monster_anim_search;
            let focus = &mut self.monster_picker_focus;
            egui::Window::new("Pick animation")
            .open(&mut open)
            .resizable(true)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Search");
                    let response = ui.text_edit_singleline(search);
                    if *focus {
                        response.request_focus();
                        *focus = false;
                    }
                });
                ui.separator();
                if names.is_empty() {
                    ui.label(
                        "Could not read this monster's character def. Type the animation name in the field instead.",
                    );
                } else {
                    let needle = search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(420.0)
                        .show(ui, |ui| {
                            for name in &names {
                                if !needle.is_empty()
                                    && !name.to_lowercase().contains(&needle)
                                {
                                    continue;
                                }
                                if ui
                                    .add(egui::Button::selectable(false, name).truncate())
                                    .clicked()
                                {
                                    chosen = Some(name.clone());
                                }
                            }
                        });
                }
                if ui.button("Clear").clicked() {
                    chosen = Some(String::new());
                }
            });
            if !open {
                self.monster_anim_picker = None;
                self.monster_anim_search.clear();
            }
            if let Some(name) = chosen {
                if let Some(monster) = self
                    .monster_selected
                    .and_then(|index| self.monsters.as_mut()?.monsters.get_mut(index))
                {
                    let target = match slot {
                        0 => &mut monster.attack_anim,
                        1 => &mut monster.strong_anim,
                        2 => &mut monster.special_anim,
                        3 => &mut monster.idle_anim,
                        4 => &mut monster.run_anim,
                        5 => &mut monster.run_start_anim,
                        6 => &mut monster.run_end_anim,
                        7 => &mut monster.block_anim,
                        8 => &mut monster.block_in_anim,
                        9 => &mut monster.block_out_anim,
                        10 => &mut monster.block_adv_anim,
                        11 => &mut monster.block_ret_anim,
                        12 => &mut monster.block_abs_anim,
                        _ => return,
                    };
                    *target = name;
                }
                self.monster_anim_picker = None;
                self.monster_anim_search.clear();
            }
        }

        fn show_sound_picker(&mut self, ctx: &egui::Context) {
            let Some(slot) = self.monster_sound_picker else {
                return;
            };
            let mut values: Vec<String> = Vec::new();
            if let Some(monsters) = self.monsters.as_ref() {
                for monster in &monsters.monsters {
                    for sound in [
                        &monster.step_snd,
                        &monster.jab_snd,
                        &monster.fierce_snd,
                        &monster.hit_snd,
                        &monster.growl_snd,
                        &monster.laugh_snd,
                        &monster.die_snd,
                        &monster.scream_snd,
                    ] {
                        if !sound.is_empty() && !values.contains(sound) {
                            values.push(sound.clone());
                        }
                    }
                }
            }
            values.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));

            let mut open = true;
            let mut chosen = None;
            let search = &mut self.monster_sound_search;
            let focus = &mut self.monster_picker_focus;
            egui::Window::new("Pick sound")
                .open(&mut open)
                .resizable(true)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Search");
                        let response = ui.text_edit_singleline(search);
                        if *focus {
                            response.request_focus();
                            *focus = false;
                        }
                    });
                    ui.separator();
                    let needle = search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(420.0)
                        .show(ui, |ui| {
                            for name in &values {
                                if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                                    continue;
                                }
                                if ui
                                    .add(egui::Button::selectable(false, name).truncate())
                                    .clicked()
                                {
                                    chosen = Some(name.clone());
                                }
                            }
                        });
                    if ui.button("Clear").clicked() {
                        chosen = Some(String::new());
                    }
                });
            if !open {
                self.monster_sound_picker = None;
                self.monster_sound_search.clear();
            }
            if let Some(name) = chosen {
                if let Some(monster) = self
                    .monster_selected
                    .and_then(|index| self.monsters.as_mut()?.monsters.get_mut(index))
                {
                    let target = match slot {
                        0 => &mut monster.step_snd,
                        1 => &mut monster.jab_snd,
                        2 => &mut monster.fierce_snd,
                        3 => &mut monster.hit_snd,
                        4 => &mut monster.growl_snd,
                        5 => &mut monster.laugh_snd,
                        6 => &mut monster.die_snd,
                        7 => &mut monster.scream_snd,
                        _ => return,
                    };
                    *target = name;
                }
                self.monster_sound_picker = None;
                self.monster_sound_search.clear();
            }
        }

        fn show_monster_details(&mut self, ui: &mut Ui, config: &ResalinatedConfig) {
            let Some(index) = self.monster_selected else {
                ui.label("Select a monster.");
                return;
            };
            let Some(source) = self.monster_at(index).cloned() else {
                ui.label("Monster no longer exists.");
                return;
            };
            let is_vanilla = self.vanilla_monster_index.get(&source.name).copied();
            let vanilla = self
                .vanilla_monsters
                .as_ref()
                .and_then(|catalog| is_vanilla.and_then(|position| catalog.monsters.get(position)))
                .cloned();
            let mut def = source;
            let mut pick_drop: Option<usize> = None;
            let mut reset = false;
            let mut delete = false;
            let mut clone = false;

            egui::ScrollArea::vertical().show(ui, |ui| {
            let title = def
                .title
                .get(self.monster_language)
                .filter(|title| !title.is_empty())
                .or_else(|| def.title.first().filter(|title| !title.is_empty()))
                .cloned()
                .unwrap_or_else(|| def.name.clone());
            let changed = vanilla.as_ref().is_some_and(|vanilla| vanilla != &def);
            let modified = is_vanilla.is_none() || changed;
            ui.horizontal(|ui| {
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
                        .add_enabled(changed, egui::Button::new("Reset monster to vanilla"))
                        .on_hover_text("Restore every field of this monster from the game's vanilla data")
                        .clicked()
                    {
                        reset = true;
                    }
                }
            });
            if is_vanilla.is_none() {
                ui.colored_label(egui::Color32::LIGHT_BLUE, "New monster (not in the vanilla catalog)");
            }
            let preview_handle = self.monster_texture(ui.ctx(), &def.def, &def.texture);

            egui::CollapsingHeader::new("Identity")
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new("sas1_res_monster_identity")
                        .num_columns(3)
                        .show(ui, |ui| {
                            string_row(ui, "Name", &mut def.name, vanilla.as_ref().map(|v| &v.name));
                            string_row(ui, "Texture", &mut def.texture, vanilla.as_ref().map(|v| &v.texture));
                            string_row(ui, "Definition", &mut def.def, vanilla.as_ref().map(|v| &v.def));
                            monster_type_row(
                                ui,
                                &mut def.monster_type,
                                vanilla.as_ref().map(|v| v.monster_type),
                                &mut self.choice_picker,
                            );
                        });
                });

            ui.separator();
            ui.label("Localization");
            let slots = crate::tabs::utils::language_indices(
                sas_parser::Game::Sas1,
                config.show_unused_language_slots,
                def.title.len().max(def.desc.len()).max(13),
            );
            let mut language = self.monster_language;
            ui.horizontal_wrapped(|ui| {
                for slot in slots {
                    if ui
                        .selectable_label(
                            language == slot,
                            crate::tabs::utils::language_short(sas_parser::Game::Sas1, slot),
                        )
                        .on_hover_text(crate::tabs::utils::language_name(
                            sas_parser::Game::Sas1,
                            slot,
                        ))
                        .clicked()
                    {
                        language = slot;
                    }
                }
            });
            self.monster_language = language;
            ui.horizontal(|ui| {
                ui.label("Language");
                egui::ComboBox::from_id_salt("sas1_monster_language")
                    .selected_text(crate::tabs::utils::language_name(
                        sas_parser::Game::Sas1,
                        language,
                    ))
                    .show_ui(ui, |ui| {
                        for index in crate::tabs::utils::language_indices(
                            sas_parser::Game::Sas1,
                            config.show_unused_language_slots,
                            def.title.len().max(def.desc.len()).max(13),
                        ) {
                            ui.selectable_value(
                                &mut language,
                                index,
                                crate::tabs::utils::language_name(
                                    sas_parser::Game::Sas1,
                                    index,
                                ),
                            );
                        }
                    });
            });
            self.monster_language = language;
            let vanilla_title = vanilla
                .as_ref()
                .and_then(|vanilla| vanilla.title.get(language))
                .cloned();
            if let Some(title) = def.title.get_mut(language) {
                string_row(ui, "Title", title, vanilla_title.as_ref());
            }
            let vanilla_desc = vanilla
                .as_ref()
                .and_then(|vanilla| vanilla.desc.get(language))
                .cloned();
            if let Some(desc) = def.desc.get_mut(language) {
                multiline_row(ui, "Description", desc, vanilla_desc.as_ref());
            }

            ui.separator();
            egui::CollapsingHeader::new("Stats")
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new("sas1_res_monster_stats")
                        .num_columns(3)
                        .show(ui, |ui| {
                            f32_row(ui, "HP", &mut def.hp, vanilla.as_ref().map(|v| v.hp), 1.0);
                            f32_row(ui, "Attack", &mut def.attack, vanilla.as_ref().map(|v| v.attack), 0.1);
                            f32_row(ui, "Defense", &mut def.defense, vanilla.as_ref().map(|v| v.defense), 0.1);
                            f32_row(ui, "Stamina", &mut def.stamina, vanilla.as_ref().map(|v| v.stamina), 0.1);
                            f32_row(ui, "Poise", &mut def.poise, vanilla.as_ref().map(|v| v.poise), 0.1);
                            f32_row(ui, "Poise attack", &mut def.poise_attack, vanilla.as_ref().map(|v| v.poise_attack), 0.1);
                            f32_row(ui, "Phase threshold", &mut def.phase_thresh, vanilla.as_ref().map(|v| v.phase_thresh), 0.01);
                            f32_row(ui, "Craze threshold", &mut def.craze_thresh, vanilla.as_ref().map(|v| v.craze_thresh), 0.01);
                            f32_row(ui, "Run speed", &mut def.run_speed, vanilla.as_ref().map(|v| v.run_speed), 1.0);
                            i32_row(ui, "Salt", &mut def.salt, vanilla.as_ref().map(|v| v.salt));
                        });
                });

            egui::CollapsingHeader::new("Defenses")
                .default_open(true)
                .show(ui, |ui| {
                    egui::Grid::new("sas1_res_monster_defenses")
                        .num_columns(3)
                        .show(ui, |ui| {
                            f32_row(ui, "Fire", &mut def.fire_def, vanilla.as_ref().map(|v| v.fire_def), 0.1);
                            f32_row(ui, "Lightning", &mut def.lit_def, vanilla.as_ref().map(|v| v.lit_def), 0.1);
                            f32_row(ui, "Bladed", &mut def.bladed_def, vanilla.as_ref().map(|v| v.bladed_def), 0.1);
                            f32_row(ui, "Poison", &mut def.poison_def, vanilla.as_ref().map(|v| v.poison_def), 0.1);
                            f32_row(ui, "Holy", &mut def.holy_def, vanilla.as_ref().map(|v| v.holy_def), 0.1);
                            f32_row(ui, "Dark", &mut def.dark_def, vanilla.as_ref().map(|v| v.dark_def), 0.1);
                            f32_row(ui, "Block reduce", &mut def.block_reduce, vanilla.as_ref().map(|v| v.block_reduce), 0.01);
                            f32_row(ui, "Block deflect", &mut def.block_deflect, vanilla.as_ref().map(|v| v.block_deflect), 0.01);
                            f32_row(ui, "Block damage reduce", &mut def.block_dmg_reduce, vanilla.as_ref().map(|v| v.block_dmg_reduce), 0.01);
                            f32_row(ui, "Block magic reduce", &mut def.block_mag_reduce, vanilla.as_ref().map(|v| v.block_mag_reduce), 0.01);
                        });
                });

            egui::CollapsingHeader::new("Behavior")
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Behavior data");
                        ui.label("(?)").on_hover_text(
                            "AI and creature ids drive attack patterns and spawn logic.\n\
                             Flags is the raw monster flag bitmask.",
                        );
                    });
                    egui::Grid::new("sas1_res_monster_behaviour")
                        .num_columns(3)
                        .show(ui, |ui| {
                            i32_row(ui, "AI", &mut def.ai, vanilla.as_ref().map(|v| v.ai));
                            i32_row(ui, "Creature", &mut def.creature, vanilla.as_ref().map(|v| v.creature));
                            bool_row(ui, "Slow back", &mut def.slow_back, vanilla.as_ref().map(|v| v.slow_back));
                            bool_row(ui, "Giant", &mut def.giant, vanilla.as_ref().map(|v| v.giant));
                            bool_row(ui, "Hover", &mut def.hover, vanilla.as_ref().map(|v| v.hover));
                            bool_row(ui, "Bestiary", &mut def.bestiary, vanilla.as_ref().map(|v| v.bestiary));
                            bool_row(ui, "Fade layer", &mut def.fade_layer, vanilla.as_ref().map(|v| v.fade_layer));
                        });
                });

            ui.separator();
            egui::CollapsingHeader::new("Hitbox and Render")
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("Hitbox");
                        ui.label("(?)").on_hover_text(
                            "The damage-receiving box, centered on the monster's ground origin.\n\
                             Width spans the horizontal box. Height extends up from the origin.",
                        );
                    });
                    draw_sas1_hurtbox_schematic(ui, &def, preview_handle.as_ref());
                    egui::Grid::new("sas1_res_monster_hitbox")
                        .num_columns(3)
                        .show(ui, |ui| {
                            f32_row(ui, "Box width", &mut def.box_width, vanilla.as_ref().map(|v| v.box_width), 1.0);
                            f32_row(ui, "Box height", &mut def.box_height, vanilla.as_ref().map(|v| v.box_height), 1.0);
                        });
                });

            ui.separator();
            egui::CollapsingHeader::new("Equipment and cosmetics")
                .show(ui, |ui| {
                    egui::Grid::new("sas1_res_monster_equipment")
                        .num_columns(3)
                        .show(ui, |ui| {
                            equipment_row(ui, "Helm", 0, &mut def.helm, vanilla.as_ref().map(|v| &v.helm), self);
                            equipment_row(ui, "Armor", 1, &mut def.armor, vanilla.as_ref().map(|v| &v.armor), self);
                            equipment_row(ui, "Gloves", 2, &mut def.gloves, vanilla.as_ref().map(|v| &v.gloves), self);
                            equipment_row(ui, "Boots", 3, &mut def.boots, vanilla.as_ref().map(|v| &v.boots), self);
                            equipment_row(ui, "Weapon", 4, &mut def.weapon, vanilla.as_ref().map(|v| &v.weapon), self);
                            equipment_row(ui, "Shield", 5, &mut def.shield, vanilla.as_ref().map(|v| &v.shield), self);
                            hair_row(ui, "Hair", &mut def.hair, vanilla.as_ref().map(|v| v.hair));
                            hair_color_row(ui, "Hair color", &mut def.hair_color, vanilla.as_ref().map(|v| v.hair_color));
                            beard_row(ui, "Beard", &mut def.beard, vanilla.as_ref().map(|v| v.beard));
                            hair_color_row(ui, "Beard color", &mut def.beard_color, vanilla.as_ref().map(|v| v.beard_color));
                            i32_row(ui, "Skin index", &mut def.skin_idx, vanilla.as_ref().map(|v| v.skin_idx));
                            i32_row(ui, "Skin class", &mut def.skin_class, vanilla.as_ref().map(|v| v.skin_class));
                            eye_color_row(ui, "Eyes", &mut def.eyes, vanilla.as_ref().map(|v| v.eyes));
                        });
                });

            ui.separator();
            egui::CollapsingHeader::new("Animations")
                .show(ui, |ui| {
                    egui::Grid::new("sas1_res_monster_anims")
                        .num_columns(3)
                        .show(ui, |ui| {
                            let fields: [(&str, &mut String); 13] = [
                                ("Attack", &mut def.attack_anim),
                                ("Strong", &mut def.strong_anim),
                                ("Special", &mut def.special_anim),
                                ("Idle", &mut def.idle_anim),
                                ("Run", &mut def.run_anim),
                                ("Run start", &mut def.run_start_anim),
                                ("Run end", &mut def.run_end_anim),
                                ("Block", &mut def.block_anim),
                                ("Block in", &mut def.block_in_anim),
                                ("Block out", &mut def.block_out_anim),
                                ("Block advance", &mut def.block_adv_anim),
                                ("Block return", &mut def.block_ret_anim),
                                ("Block absorb", &mut def.block_abs_anim),
                            ];
                            for (slot, (label, value)) in fields.into_iter().enumerate() {
                                animation_row(ui, label, slot, value, self);
                            }
                        });
                    egui::Grid::new("sas1_res_monster_reach")
                        .num_columns(3)
                        .show(ui, |ui| {
                            i32_row(ui, "Attack reach", &mut def.attack_reach, vanilla.as_ref().map(|v| v.attack_reach));
                            i32_row(ui, "Strong reach", &mut def.strong_reach, vanilla.as_ref().map(|v| v.strong_reach));
                            i32_row(ui, "Special reach", &mut def.special_reach, vanilla.as_ref().map(|v| v.special_reach));
                        });
                });

            egui::CollapsingHeader::new("Sounds")
                .show(ui, |ui| {
                    egui::Grid::new("sas1_res_monster_sounds")
                        .num_columns(3)
                        .show(ui, |ui| {
                            let fields: [(&str, &mut String); 8] = [
                                ("Step", &mut def.step_snd),
                                ("Jab", &mut def.jab_snd),
                                ("Fierce", &mut def.fierce_snd),
                                ("Hit", &mut def.hit_snd),
                                ("Growl", &mut def.growl_snd),
                                ("Laugh", &mut def.laugh_snd),
                                ("Die", &mut def.die_snd),
                                ("Scream", &mut def.scream_snd),
                            ];
                            for (slot, (label, value)) in fields.into_iter().enumerate() {
                                sound_row(ui, label, slot, value, self);
                            }
                        });
                });

            ui.separator();
            egui::CollapsingHeader::new("Drops")
                .default_open(true)
                .show(ui, |ui| {
                    if let Some(vanilla) = &vanilla
                        && ui
                            .button("Reset drops to vanilla")
                            .on_hover_text("Restore all drop rates, items and counts")
                            .clicked()
                    {
                        def.drops = vanilla.drops.clone();
                    }
                    egui::Grid::new("sas1_res_monster_drops")
                        .num_columns(4)
                        .show(ui, |ui| {
                            for (drop_index, drop) in def.drops.iter_mut().enumerate() {
                                let vanilla_drop = vanilla
                                    .as_ref()
                                    .and_then(|vanilla| vanilla.drops.get(drop_index));
                                ui.label(format!("Drop {drop_index}"));
                                ui.add(egui::DragValue::new(&mut drop.drop_rate).speed(0.01));
                                ui.add(egui::DragValue::new(&mut drop.drop_count));
                                ui.text_edit_singleline(&mut drop.drop_loot);
                                if ui.button("Pick...").clicked() {
                                    pick_drop = Some(drop_index);
                                }
                                if let Some(vanilla_drop) = vanilla_drop
                                    && vanilla_drop != drop
                                    && ui.small_button("Reset").clicked()
                                {
                                    *drop = vanilla_drop.clone();
                                }
                                ui.end_row();
                            }
                        });
                });

            ui.separator();
            egui::CollapsingHeader::new("Flags").show(ui, |ui| {
                egui::Grid::new("sas1_res_monster_flags")
                    .num_columns(3)
                    .show(ui, |ui| {
                        i32_row(ui, "Flags", &mut def.flags, vanilla.as_ref().map(|v| v.flags));
                    });
            });

            ui.separator();
            egui::CollapsingHeader::new("Fields").show(ui, |ui| {
                ui.label(
                    "Salt and Sanctuary stores the fields above as named fields; there are no generic field slots.",
                );
            });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Clone").clicked() {
                    clone = true;
                }
                if is_vanilla.is_none()
                    && ui
                        .button("Delete monster")
                        .on_hover_text("Permanently remove this new monster from the catalog")
                        .clicked()
                {
                    delete = true;
                }
            });
        });

            if let Some(result) = self.choice_picker.show(ui.ctx()) {
                if result.tag == TAG_SAS1_MONSTER_TYPE {
                    def.monster_type = result.value;
                }
            }

            if delete {
                self.delete_selected_monster();
                return;
            }
            if reset {
                self.reset_selected_monster();
                return;
            }
            if let Some(catalog) = self.monsters.as_mut()
                && index < catalog.monsters.len()
            {
                catalog.monsters[index] = def;
            }
            if let Some(drop_index) = pick_drop {
                self.drop_picker_target = Some(drop_index);
                self.drop_picker_search.clear();
                self.drop_picker_focus = true;
            }
            if clone {
                self.clone_selected_monster();
            }
        }

        fn show_monsters_multi_edit(&mut self, ui: &mut Ui) {
            let mut indices: Vec<usize> = self.monster_selected_many.iter().copied().collect();
            indices.sort_unstable();
            let count = self
                .monsters
                .as_ref()
                .map(|catalog| catalog.monsters.len())
                .unwrap_or(0);
            indices.retain(|&index| index < count);
            if indices.len() < 2 {
                ui.label("Select at least two monsters to edit them together.");
                return;
            }
            let Some(first) = self.monster_at(indices[0]).cloned() else {
                return;
            };

            ui.heading(format!("{} monsters selected", indices.len()));
            ui.label("Changes apply to every selected monster.");

            let mut hp = first.hp;
            let mut attack = first.attack;
            let mut defense = first.defense;
            let mut poise = first.poise;
            let mut stamina = first.stamina;
            let mut salt = first.salt;
            let mut run_speed = first.run_speed;
            let mut poise_attack = first.poise_attack;
            let mut flags = first.flags;
            let mut monster_type = first.monster_type;
            let mut change_hp = false;
            let mut change_attack = false;
            let mut change_defense = false;
            let mut change_poise = false;
            let mut change_stamina = false;
            let mut change_salt = false;
            let mut change_run_speed = false;
            let mut change_poise_attack = false;
            let mut change_flags = false;
            let mut change_type = false;

            egui::Grid::new("sas1_res_multi_monsters")
                .num_columns(4)
                .show(ui, |ui| {
                    ui.label("HP");
                    change_hp = ui.add(egui::DragValue::new(&mut hp).speed(1.0)).changed();
                    ui.label("Attack");
                    change_attack = ui
                        .add(egui::DragValue::new(&mut attack).speed(0.1))
                        .changed();
                    ui.end_row();
                    ui.label("Defense");
                    change_defense = ui
                        .add(egui::DragValue::new(&mut defense).speed(0.1))
                        .changed();
                    ui.label("Poise");
                    change_poise = ui
                        .add(egui::DragValue::new(&mut poise).speed(0.1))
                        .changed();
                    ui.end_row();
                    ui.label("Stamina");
                    change_stamina = ui
                        .add(egui::DragValue::new(&mut stamina).speed(0.1))
                        .changed();
                    ui.label("Poise attack");
                    change_poise_attack = ui
                        .add(egui::DragValue::new(&mut poise_attack).speed(0.1))
                        .changed();
                    ui.end_row();
                    ui.label("Salt");
                    change_salt = ui.add(egui::DragValue::new(&mut salt)).changed();
                    ui.label("Run speed");
                    change_run_speed = ui
                        .add(egui::DragValue::new(&mut run_speed).speed(1.0))
                        .changed();
                    ui.end_row();
                    ui.label("Flags");
                    change_flags = ui.add(egui::DragValue::new(&mut flags)).changed();
                    ui.label("Type");
                    change_type = ui.add(egui::DragValue::new(&mut monster_type)).changed();
                    ui.end_row();
                });

            if change_hp
                || change_attack
                || change_defense
                || change_poise
                || change_stamina
                || change_salt
                || change_run_speed
                || change_poise_attack
                || change_flags
                || change_type
            {
                if let Some(catalog) = self.monsters.as_mut() {
                    for &index in &indices {
                        if let Some(monster) = catalog.monsters.get_mut(index) {
                            if change_hp {
                                monster.hp = hp;
                            }
                            if change_attack {
                                monster.attack = attack;
                            }
                            if change_defense {
                                monster.defense = defense;
                            }
                            if change_poise {
                                monster.poise = poise;
                            }
                            if change_stamina {
                                monster.stamina = stamina;
                            }
                            if change_salt {
                                monster.salt = salt;
                            }
                            if change_run_speed {
                                monster.run_speed = run_speed;
                            }
                            if change_poise_attack {
                                monster.poise_attack = poise_attack;
                            }
                            if change_flags {
                                monster.flags = flags;
                            }
                            if change_type {
                                monster.monster_type = monster_type;
                            }
                        }
                    }
                }
            }

            let deletable: Vec<usize> = indices
                .iter()
                .copied()
                .filter(|&index| {
                    self.monster_at(index).is_some_and(|monster| {
                        !self.vanilla_monster_index.contains_key(&monster.name)
                    })
                })
                .collect();
            if !deletable.is_empty()
                && ui
                    .button(format!("Delete selected ({})", deletable.len()))
                    .on_hover_text("Permanently remove the selected new monsters from the catalog")
                    .clicked()
            {
                let mut selected = deletable;
                selected.sort_unstable();
                selected.reverse();
                if let Some(catalog) = self.monsters.as_mut() {
                    for index in selected {
                        if index < catalog.monsters.len() {
                            catalog.monsters.remove(index);
                        }
                    }
                }
                self.monster_selected = None;
                self.monster_selected_many.clear();
            }
        }

        fn show_drop_picker(&mut self, ctx: &egui::Context) {
            let Some(drop_index) = self.drop_picker_target else {
                return;
            };
            let Some(monster_index) = self.monster_selected else {
                self.drop_picker_target = None;
                return;
            };
            let mut open = true;
            let mut chosen: Option<String> = None;
            egui::Window::new("Pick drop item")
                .open(&mut open)
                .resizable(true)
                .default_width(380.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Search");
                        let response = ui.text_edit_singleline(&mut self.drop_picker_search);
                        if self.drop_picker_focus {
                            response.request_focus();
                            self.drop_picker_focus = false;
                        }
                    });
                    let needle = self.drop_picker_search.trim().to_lowercase();
                    let atlas = self.item_atlas.as_ref();
                    let editor = &self.image_editor;
                    let capacity = editor.capacity as i32;
                    egui::ScrollArea::vertical()
                        .max_height(400.0)
                        .show(ui, |ui| {
                            if let Some(loot) = self.loot.as_ref() {
                                for item in loot.flat_iter() {
                                    let title = item
                                        .title
                                        .first()
                                        .filter(|title| !title.is_empty())
                                        .cloned()
                                        .unwrap_or_else(|| item.name.clone());
                                    if !needle.is_empty()
                                        && !item.name.to_lowercase().contains(&needle)
                                        && !item
                                            .title
                                            .iter()
                                            .any(|title| title.to_lowercase().contains(&needle))
                                    {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        let handle = (capacity > 0 && item.img >= capacity)
                                            .then(|| {
                                                editor
                                                    .icons
                                                    .iter()
                                                    .find(|(local, _)| {
                                                        *local == item.img - capacity
                                                    })
                                                    .map(|(_, handle)| handle.clone())
                                            })
                                            .flatten();
                                        if let Some(handle) = handle {
                                            ui.add(
                                                egui::Image::from_texture(&handle)
                                                    .fit_to_exact_size(vec2(24.0, 24.0)),
                                            );
                                        } else if let Some(atlas) = atlas {
                                            if let Some(uv) = atlas.icon_uv_for_img(item.img) {
                                                ui.add(
                                                    egui::Image::from_texture(&atlas.texture)
                                                        .fit_to_exact_size(vec2(24.0, 24.0))
                                                        .uv(uv),
                                                );
                                            } else {
                                                ui.add_space(24.0);
                                            }
                                        }
                                        if ui
                                            .selectable_label(
                                                false,
                                                format!("{} ({})", title, item.name),
                                            )
                                            .clicked()
                                        {
                                            chosen = Some(item.name.clone());
                                        }
                                    });
                                }
                            }
                        });
                    if ui.button("Clear drop").clicked() {
                        chosen = Some(String::new());
                    }
                });
            if !open {
                self.drop_picker_target = None;
                self.drop_picker_search.clear();
            }
            if let Some(name) = chosen {
                if let Some(monster) = self
                    .monsters
                    .as_mut()
                    .and_then(|catalog| catalog.monsters.get_mut(monster_index))
                {
                    if let Some(drop) = monster.drops.get_mut(drop_index) {
                        drop.drop_loot = name;
                    }
                }
                self.drop_picker_target = None;
                self.drop_picker_search.clear();
            }
        }
    }
}
