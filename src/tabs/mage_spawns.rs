//! SaS2 Mage Spawns tab backed by rules/magespawns.json.

use crate::app::ResalinatedApp;
use crate::mage_spawns::{
    GAUNTLET_ALWAYS, GAUNTLET_MAGES, GAUNTLET_MIN_MAGES, GAUNTLET_ROUNDS, gauntlet_start_count, mages, prune,
};
use crate::tabs::hazeburnt_spawns::{area_label, display_name};
use crate::tabs::utils::CHANGED_COLOR;
use eframe::egui;
use egui::Ui;
use sas_parser::missions::{
    FLAG_AMBUSH_RAGE, FLAG_AMBUSH_SUMMON, FLAG_EYE_SEEKER, FLAG_HEART_SEEKER, Mission, MissionTarget,
    TYPE_BOUNTY_TEMPLATE, TYPE_FATED_HUNT, TYPE_NAMED_HUNT, TYPE_WORLD,
};
use sas_parser::sidecars::{MageGauntlet, MageMission, MageSlot, MageSpawnsFile};
use std::collections::BTreeMap;

const GROUPS: [(i32, &str, &str); 4] = [
    (TYPE_WORLD, "Roaming mages", "Mages that wander an area outside of hunts. Up to 4 are out at once, and the next slot follows when one dies."),
    (TYPE_NAMED_HUNT, "Named hunts", "The first mage is the one to hunt. The others roam the area during the hunt."),
    (TYPE_FATED_HUNT, "Fated hunts", "Repeat hunts that open after the named hunt of the same mage."),
    (TYPE_BOUNTY_TEMPLATE, "Bounty templates", "Daily bounties pick up to 4 mages of a template and make one of them the target.\nThe game adds that mage's name to the title where it says [n]."),
];

/// Selection key of the gauntlet page, which is not a mission slot list.
const GAUNTLET: &str = "w_arena_gauntlet";
/// The gauntlet menu offers a run for every fifth tier.
const GAUNTLET_TIERS: std::ops::Range<i32> = 0..8;
const TIER_STEP: i32 = 5;

#[derive(Default)]
pub struct MageSpawnsUi {
    mission: String,
    bulk_from: String,
    bulk_to: String,
    bulk_everywhere: bool,
}

/// Mage names with their labels, sorted by label.
struct Choices(Vec<(String, String)>);

impl Choices {
    fn label<'a>(&'a self, name: &'a str) -> &'a str {
        self.0.iter().find(|(key, _)| key == name).map_or(name, |(_, label)| label)
    }

    fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|(key, _)| key == name)
    }

    fn combo(&self, ui: &mut Ui, id: impl egui::AsIdSalt, value: &mut String, empty: &str) {
        let text = if value.is_empty() { empty } else { self.label(value) };
        egui::ComboBox::from_id_salt(id).width(210.0).height(400.0).selected_text(text).show_ui(ui, |ui| {
            for (name, label) in &self.0 {
                ui.selectable_value(value, name.clone(), label);
            }
        });
    }
}

fn is_listed(mission: &Mission) -> bool {
    !mission.targets.is_empty() && GROUPS.iter().any(|(kind, _, _)| *kind == mission.kind)
}

fn mission_label(mission: &Mission, loc_strings: &[String]) -> String {
    let area = area_label(mission.area, loc_strings);
    match mission.kind {
        TYPE_WORLD => area,
        TYPE_BOUNTY_TEMPLATE => format!("{area}: {}", mission.name),
        _ => format!("{area}: {}", mission.title),
    }
}

pub fn show(app: &mut ResalinatedApp, ui: &mut Ui) {
    let Some(catalog) = &app.working_monster_catalog else {
        crate::tabs::utils::not_loaded(ui, "No monster catalog loaded.");
        return;
    };
    let mut missions: Vec<Mission> = app.missions_sas2.missions.iter().filter(|m| is_listed(m)).cloned().collect();
    missions.sort_by_key(|mission| (mission.kind, mission.area));
    if missions.is_empty() {
        ui.label("Missions/data/missions.zms could not be read, so there are no mage slots to edit.");
        return;
    }
    let vanilla_names: Vec<&str> = app.vanilla_monster_catalog.iter().flat_map(mages).map(|def| def.name.as_str()).collect();
    let mut custom: Vec<String> = Vec::new();
    let mut choices: Vec<(String, String)> = mages(catalog)
        .map(|def| {
            let is_custom = !vanilla_names.contains(&def.name.as_str());
            if is_custom {
                custom.push(def.name.clone());
            }
            // Copies keep the title of their source, so custom mages also show their own name.
            let label = if is_custom { format!("{} ({})", display_name(def), def.name) } else { display_name(def) };
            (def.name.clone(), label)
        })
        .collect();
    choices.sort_by_key(|(_, label)| label.to_lowercase());
    let choices = Choices(choices);
    let gauntlet_open = app.mage_spawns_ui.mission == GAUNTLET;
    if !gauntlet_open && !missions.iter().any(|mission| mission.name == app.mage_spawns_ui.mission) {
        app.mage_spawns_ui.mission = missions[0].name.clone();
    }

    egui::Panel::left("mage_spawns_missions").resizable(true).default_size(290.0).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for (kind, title, hover) in GROUPS {
                egui::CollapsingHeader::new(title)
                    .default_open(kind == TYPE_WORLD || kind == TYPE_NAMED_HUNT)
                    .show(ui, |ui| {
                        for mission in missions.iter().filter(|mission| mission.kind == kind) {
                            let mut text = egui::RichText::new(mission_label(mission, &app.loc_strings));
                            if app.mage_spawns.missions.contains_key(&mission.name) {
                                text = text.color(CHANGED_COLOR);
                            }
                            if ui.selectable_label(app.mage_spawns_ui.mission == mission.name, text).clicked() {
                                app.mage_spawns_ui.mission = mission.name.clone();
                            }
                        }
                    })
                    .header_response
                    .on_hover_text(hover);
            }
            let mut text = egui::RichText::new("Gauntlet");
            if !app.mage_spawns.gauntlet.is_empty() {
                text = text.color(CHANGED_COLOR);
            }
            if ui.selectable_label(gauntlet_open, text).clicked() {
                app.mage_spawns_ui.mission = GAUNTLET.to_string();
            }
        });
    });

    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::both().auto_shrink([false; 2]).show(ui, |ui| {
            ui.label("Choose the mage of every slot.\nA replacement keeps the path and the progress of the mage it replaces, and unlocks when that mage was hunted.");
            ui.label("To add your own mage, clone one in the Monsters tab.\nIt then appears in the lists here.\nIn online co-op every player needs the same custom monsters.");
            ui.separator();
            show_bulk(app, ui, &missions, &choices);
            ui.separator();
            if gauntlet_open {
                show_gauntlet(&mut app.mage_spawns, ui, &choices);
            } else if let Some(mission) = missions.iter().find(|mission| mission.name == app.mage_spawns_ui.mission) {
                show_mission(app, ui, mission, &choices);
            }
            ui.separator();
            show_minions(&mut app.mage_spawns.minions_from, ui, &custom, &choices);
        });
    });
    prune(&mut app.mage_spawns);
}

/// Put `to` into every slot whose vanilla mage is `from`. Choosing the vanilla mage itself undoes a swap.
fn swap_all(entries: &mut BTreeMap<String, MageMission>, mission: &Mission, from: &str, to: &str) {
    for (index, target) in mission.targets.iter().enumerate().filter(|(_, target)| target.monster == from) {
        let slot = entries.entry(mission.name.clone()).or_default().targets.entry(index).or_default();
        slot.mage = (target.monster != to).then(|| to.to_string());
    }
}

fn show_bulk(app: &mut ResalinatedApp, ui: &mut Ui, missions: &[Mission], choices: &Choices) {
    ui.horizontal_wrapped(|ui| {
        let state = &mut app.mage_spawns_ui;
        ui.label("Swap every");
        choices.combo(ui, "mage_bulk_from", &mut state.bulk_from, "Pick a mage");
        ui.label("with");
        choices.combo(ui, "mage_bulk_to", &mut state.bulk_to, "Pick a replacement");
        ui.checkbox(&mut state.bulk_everywhere, "In all missions")
            .on_hover_text("Off: only the selected mission.\nOn: roaming mages, hunts and bounties of every area, and the gauntlet.");
        let ready = !state.bulk_from.is_empty() && !state.bulk_to.is_empty();
        if ui.add_enabled(ready, egui::Button::new("Swap")).clicked() {
            for mission in missions.iter().filter(|m| state.bulk_everywhere || m.name == state.mission) {
                swap_all(&mut app.mage_spawns.missions, mission, &state.bulk_from, &state.bulk_to);
            }
            let in_gauntlet = GAUNTLET_MAGES.contains(&state.bulk_from.as_str());
            if in_gauntlet && (state.bulk_everywhere || state.mission == GAUNTLET) {
                let entry = app.mage_spawns.gauntlet.pool.entry(state.bulk_from.clone()).or_default();
                entry.mage = (state.bulk_from != state.bulk_to).then(|| state.bulk_to.clone());
            }
        }
        if ui.button("Reset everything").on_hover_text("Remove every change made in this tab").clicked() {
            app.mage_spawns = Default::default();
        }
    });
}

fn show_mission(app: &mut ResalinatedApp, ui: &mut Ui, mission: &Mission, choices: &Choices) {
    let mut entry = app.mage_spawns.missions.get(&mission.name).cloned().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.heading(mission_label(mission, &app.loc_strings));
        if ui.add_enabled(entry != MageMission::default(), egui::Button::new("Reset mission")).clicked() {
            entry = MageMission::default();
        }
    });
    if mission.kind != TYPE_WORLD {
        text_row(ui, "Title", &mut entry.title, &mission.title, false);
        text_row(ui, "Description", &mut entry.description, &mission.description, true);
        ui.label("Changed texts are used for every language.");
    }
    egui::Grid::new(("mage_slots", &mission.name)).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
        for title in ["Slot", "Vanilla mage", "Spawns", "Mage", "Tier"] {
            ui.strong(title);
        }
        for (title, hover, _, _) in BEHAVIORS {
            ui.strong(title).on_hover_text(hover);
        }
        ui.strong(if mission.kind == TYPE_WORLD { "" } else { "Objective" });
        ui.end_row();
        for (index, target) in mission.targets.iter().enumerate() {
            let mut slot = entry.targets.get(&index).cloned().unwrap_or_default();
            show_slot(ui, mission, index, target, &mut slot, choices);
            entry.targets.insert(index, slot);
        }
    });
    app.mage_spawns.missions.insert(mission.name.clone(), entry);
}

fn text_row(ui: &mut Ui, label: &str, stored: &mut Option<String>, vanilla: &str, multiline: bool) {
    let mut text = stored.clone().unwrap_or_else(|| vanilla.to_string());
    ui.horizontal(|ui| {
        if stored.is_some() {
            ui.colored_label(CHANGED_COLOR, label);
        } else {
            ui.label(label);
        }
        if ui.add_enabled(stored.is_some(), egui::Button::new("Reset")).clicked() {
            *stored = None;
        }
    });
    let edit = if multiline { egui::TextEdit::multiline(&mut text).desired_rows(3) } else { egui::TextEdit::singleline(&mut text) };
    if ui.add(edit.desired_width(700.0)).changed() {
        // The loader reads an empty text as unchanged.
        *stored = (text != vanilla && !text.is_empty()).then_some(text);
    }
}

type BehaviorField = fn(&mut MageSlot) -> &mut Option<bool>;

const BEHAVIORS: [(&str, &str, i32, BehaviorField); 4] = [
    ("Ambush", "Summons minions on its own after a while", FLAG_AMBUSH_SUMMON, |slot| &mut slot.ambush_summon),
    ("Rage", "Attacks on its own after a while", FLAG_AMBUSH_RAGE, |slot| &mut slot.ambush_rage),
    ("Eye seekers", "Can summon eye seekers", FLAG_EYE_SEEKER, |slot| &mut slot.eye_seeker),
    ("Heart seekers", "Can summon heart seekers", FLAG_HEART_SEEKER, |slot| &mut slot.heart_seeker),
];

fn show_slot(ui: &mut Ui, mission: &Mission, index: usize, target: &MissionTarget, slot: &mut MageSlot, choices: &Choices) {
    let changed = *slot != MageSlot::default();
    let number = (index + 1).to_string();
    if changed {
        ui.colored_label(CHANGED_COLOR, number);
    } else {
        ui.label(number);
    }
    ui.label(choices.label(&target.monster));

    // Any mage of a bounty template can become the one to hunt, so none of them can be left out.
    let mut spawns = !slot.off;
    ui.add_enabled_ui(!target.is_required(), |ui| {
        if ui.checkbox(&mut spawns, "").on_disabled_hover_text("The hunt needs this mage").changed() {
            slot.off = !spawns;
        }
    });

    ui.horizontal(|ui| {
        let mut mage = slot.mage.clone().unwrap_or_else(|| target.monster.clone());
        ui.add_enabled_ui(spawns, |ui| choices.combo(ui, ("mage_slot", &mission.name, index), &mut mage, ""));
        show_missing(ui, choices, &mage);
        slot.mage = (mage != target.monster).then_some(mage);
    });

    let mut tier = slot.tier.unwrap_or(target.tier);
    let response = ui.add_enabled(spawns, egui::DragValue::new(&mut tier).range(0..=255).speed(0.1));
    if response.changed() {
        slot.tier = (tier != target.tier).then_some(tier);
    }
    response.on_hover_text(format!("Difficulty added on top of the area.\nVanilla: {}", target.tier));

    for (_, hover, flag, field) in BEHAVIORS {
        let vanilla = target.flags.contains(&flag);
        let stored = field(slot);
        let mut value = stored.unwrap_or(vanilla);
        if ui.add_enabled(spawns, egui::Checkbox::without_text(&mut value)).on_hover_text(hover).changed() {
            *stored = (value != vanilla).then_some(value);
        }
    }

    ui.horizontal(|ui| {
        if ui.add_enabled(changed, egui::Button::new("Reset")).clicked() {
            *slot = MageSlot::default();
        }
        if mission.kind != TYPE_WORLD && target.is_required() {
            let mut text = slot.objective.clone().unwrap_or_else(|| target.title.clone());
            if ui.add_sized([220.0, 20.0], egui::TextEdit::singleline(&mut text)).changed() {
                slot.objective = (text != target.title && !text.is_empty()).then_some(text);
            }
        }
    });
    ui.end_row();
}

fn show_missing(ui: &mut Ui, choices: &Choices, mage: &str) {
    if !choices.contains(mage) {
        ui.colored_label(ui.visuals().error_fg_color, "missing")
            .on_hover_text("This monster does not exist or has no Mage flag. The game ignores this change.");
    }
}

fn show_gauntlet(file: &mut MageSpawnsFile, ui: &mut Ui, choices: &Choices) {
    ui.horizontal(|ui| {
        ui.heading("Gauntlet");
        if ui.add_enabled(!file.gauntlet.is_empty(), egui::Button::new("Reset gauntlet")).clicked() {
            file.gauntlet = MageGauntlet::default();
        }
    });
    ui.label("A run has 5 rounds with random mages from the pool. Each round is one tier harder than the last.");
    let count = gauntlet_start_count(file);
    if count < GAUNTLET_MIN_MAGES {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!("Only {count} of these mages are there without hunts.\nThe game needs {GAUNTLET_MIN_MAGES}, so it uses the vanilla pool until hunts add more."),
        );
    }
    let gauntlet = &mut file.gauntlet;

    egui::CollapsingHeader::new("Fixed rounds").default_open(true).show(ui, |ui| {
        egui::Grid::new("gauntlet_rounds").striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.strong("Start tier");
            for round in 1..=GAUNTLET_ROUNDS {
                ui.strong(format!("Round {round}"));
            }
            ui.end_row();
            for tier in GAUNTLET_TIERS.map(|index| index * TIER_STEP) {
                // The game counts tiers from 1 in its menu.
                ui.label((tier + 1).to_string());
                let rounds = gauntlet.tiers.entry(tier).or_default();
                for round in 0..GAUNTLET_ROUNDS {
                    let mut mage = rounds.get(&round).cloned().unwrap_or_default();
                    ui.horizontal(|ui| {
                        choices.combo(ui, ("gauntlet_round", tier, round), &mut mage, "Random");
                        if !mage.is_empty() {
                            show_missing(ui, choices, &mage);
                            if ui.small_button("x").on_hover_text("Random again").clicked() {
                                mage.clear();
                            }
                        }
                    });
                    if mage.is_empty() {
                        rounds.remove(&round);
                    } else {
                        rounds.insert(round, mage);
                    }
                }
                ui.end_row();
            }
        });
    });

    egui::CollapsingHeader::new("Extra mages").default_open(true).show(ui, |ui| {
        ui.label("Added to the pool from the start, without replacing a mage.");
        let mut removed = None;
        for (index, name) in gauntlet.extra.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("x").on_hover_text("Remove").clicked() {
                    removed = Some(index);
                }
                ui.label(choices.label(name));
                show_missing(ui, choices, name);
            });
        }
        if let Some(index) = removed {
            gauntlet.extra.remove(index);
        }
        let mut added = String::new();
        choices.combo(ui, "gauntlet_extra", &mut added, "Add a mage");
        if !added.is_empty() && !gauntlet.extra.contains(&added) {
            gauntlet.extra.push(added);
        }
    });

    egui::CollapsingHeader::new("Pool").default_open(true).show(ui, |ui| {
        egui::Grid::new("gauntlet_pool").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for title in ["Vanilla mage", "In pool", "From the start", "Mage", ""] {
                ui.strong(title);
            }
            ui.end_row();
            for (index, vanilla) in GAUNTLET_MAGES.into_iter().enumerate() {
                let entry = gauntlet.pool.entry(vanilla.to_string()).or_default();
                let changed = *entry != Default::default();
                if changed {
                    ui.colored_label(CHANGED_COLOR, choices.label(vanilla));
                } else {
                    ui.label(choices.label(vanilla));
                }
                let mut in_pool = !entry.off;
                ui.checkbox(&mut in_pool, "");
                entry.off = !in_pool;
                if index < GAUNTLET_ALWAYS {
                    ui.add_enabled(false, egui::Checkbox::without_text(&mut true)).on_disabled_hover_text("The game always adds this mage");
                } else {
                    ui.add_enabled(in_pool, egui::Checkbox::without_text(&mut entry.always))
                        .on_hover_text("Off: joins after the named hunt of the vanilla mage.");
                }
                let mut mage = entry.mage.clone().unwrap_or_else(|| vanilla.to_string());
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(in_pool, |ui| choices.combo(ui, ("gauntlet_pool_mage", index), &mut mage, ""));
                    show_missing(ui, choices, &mage);
                });
                entry.mage = (mage != vanilla).then_some(mage);
                if ui.add_enabled(changed, egui::Button::new("Reset")).clicked() {
                    *entry = Default::default();
                }
                ui.end_row();
            }
        });
    });
}

fn show_minions(minions_from: &mut BTreeMap<String, String>, ui: &mut Ui, custom: &[String], choices: &Choices) {
    ui.strong("Minions of custom mages");
    ui.label("Every minion belongs to one mage, set as Summoner in the Monsters tab.\nA mage without minions uses those of the mage it replaces or was cloned from, unless you pick another one here.");
    let mut names: Vec<String> = custom.to_vec();
    names.extend(minions_from.keys().filter(|name| !custom.contains(name)).cloned());
    if names.is_empty() {
        ui.label("There are no custom mages yet.");
        return;
    }
    egui::Grid::new("mage_minions").num_columns(3).striped(true).show(ui, |ui| {
        for name in names {
            let mut source = minions_from.get(&name).cloned().unwrap_or_default();
            ui.label(choices.label(&name));
            choices.combo(ui, ("mage_minions", &name), &mut source, "Automatic");
            if ui.add_enabled(!source.is_empty(), egui::Button::new("Automatic")).clicked() {
                source.clear();
            }
            ui.end_row();
            if source.is_empty() {
                minions_from.remove(&name);
            } else {
                minions_from.insert(name, source);
            }
        }
    });
}
