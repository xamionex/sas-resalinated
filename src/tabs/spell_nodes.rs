//! Opens the shared node editor from `sas-ui` on the selected spell or projectile script.

use crate::app::ResalinatedApp;
use crate::script::graph_validate::asset_reference_warnings;
use eframe::egui;
use egui::{Rect, Sense, Vec2};
use sas_ui::node_editor::support::editor_visuals;
use sas_ui::node_editor::{edit_script, open_script};

pub use sas_ui::node_editor::{
    NodeEditorState as SpellEditorState, clear_edit_state, clear_editor_for_new_script,
};

pub fn show_overlay(app: &mut ResalinatedApp, ctx: &egui::Context) {
    if !app.spell_editor.open {
        return;
    }
    // The Projectiles tab binds a custom projectile's script, the Spells tab the selected spell's.
    let projectile = (app.active_tab == crate::tabs::Tab::Projectiles)
        .then(|| app.projectile_rules.editing_script.clone())
        .flatten();
    let is_projectile = projectile.is_some();
    let Some(spell_name) = projectile.or_else(|| app.spells_ui.selected.clone()) else {
        app.spell_editor.open = false;
        return;
    };
    let script_id = if is_projectile {
        app.projectile_rules
            .file
            .custom
            .get(&spell_name)
            .map(|d| d.script_id.clone())
    } else {
        app.spell_defs
            .spells
            .get(&spell_name)
            .map(|d| d.script_id.clone())
    }
    .unwrap_or_default();
    if script_id.is_empty() {
        app.spell_editor.open = false;
        return;
    }
    let Some(mut script) = app.spell_scripts.scripts.get(&script_id).cloned() else {
        app.spells_ui.status = Some(format!("Script '{}' not found", script_id));
        app.spell_editor.open = false;
        return;
    };
    open_script(&mut app.spell_editor, &script_id, &script);
    app.spell_editor.asset_warnings =
        asset_reference_warnings(&script, &|name| app.spell_assets.sheets.contains_key(name));
    app.spell_editor
        .history
        .set_limit(app.config.spell_editor_history_limit);
    let editor_theme = editor_visuals(&ctx.global_style(), app.config.node_editor_theme.as_ref());

    let screen = ctx.content_rect();
    let mut changed = false;
    let mut close = false;
    let editor = &mut app.spell_editor;
    egui::Area::new(egui::Id::new("spell_editor_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain_to(screen)
        .show(ctx, |ui| {
            ui.set_style(editor_theme.style.clone());
            let _blocker = ui.interact(
                Rect::from_min_size(screen.min, screen.size()),
                ui.id().with("spell_editor_blocker"),
                Sense::click_and_drag(),
            );
            egui::Frame::new()
                .fill(editor_theme.palette.overlay_bg)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    let inner = (screen.size() - Vec2::splat(16.0)).max(Vec2::new(200.0, 160.0));
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);
                    ui.set_width(inner.x);
                    ui.set_height(inner.y);
                    if is_projectile {
                        ui.label(
                            "Projectile behavior: Cast runs on spawn, Tick in flight, Hit on hit, Expire on expiry.",
                        );
                    }
                    let title = format!("Spell script: {}", spell_name);
                    let outcome = edit_script(ui, &mut script, editor, &title, &editor_theme);
                    changed = outcome.changed;
                    close = outcome.close;
                });
        });

    if changed {
        app.spell_scripts.scripts.insert(script_id.clone(), script);
    }
    if close {
        app.spell_editor.open = false;
    }
}
