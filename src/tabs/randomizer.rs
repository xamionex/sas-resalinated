//! Randomizer settings, shown on the Preset Info tab.

use crate::randomizer::RandomizerSettings;
use egui::Ui;
use std::time::{SystemTime, UNIX_EPOCH};

/// `items_only` hides the monster options, which Salt and Sacrifice does not have.
pub fn show(settings: &mut RandomizerSettings, items_only: bool, ui: &mut Ui) {
    ui.strong("Randomizer");
    ui.horizontal(|ui| {
        ui.checkbox(&mut settings.items, "Items")
            .on_hover_text(if items_only {
                "Shuffle the items of chests, sacks and one time drops between all maps.\nKeys, tomes and traversal tools stay.\nEveryone online needs the same preset."
            } else {
                "Shuffle chest, sack and one time enemy drops. Keys, boss drops and story items stay."
            });
        if items_only {
            return;
        }
        ui.checkbox(&mut settings.enemies, "Enemies")
            .on_hover_text("Shuffle normal enemies. NPCs, traps and scripted enemies stay.");
        ui.checkbox(&mut settings.bosses, "Bosses")
            .on_hover_text("Shuffle bosses between arenas of the same size. Story and multi boss fights stay.");
        ui.add_enabled(
            settings.enemies || settings.bosses,
            egui::Checkbox::new(&mut settings.keep_tiers, "Keep difficulty tiers"),
        )
        .on_hover_text("Moved monsters are not rescaled, so turning this off can put late game enemies and bosses at the start.");
    });
    ui.horizontal(|ui| {
        ui.label("Seed:");
        ui.add(egui::DragValue::new(&mut settings.seed));
        if ui.button("New seed").clicked() {
            settings.seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|time| time.subsec_nanos() ^ time.as_secs() as u32)
                .unwrap_or_default();
        }
    });
    if settings.is_enabled() {
        ui.label("The map is generated on Apply while this preset is enabled.\nStart a new character after changing these settings.");
    }
}
