//! Draws the SaS1 Projectiles tab through real egui frames.
use eframe::egui;
use egui::{Event, PointerButton, Pos2, RawInput, Rect, Shape, vec2};
use sas_resalinated::app::ResalinatedApp;
use sas_parser::Edition;
use sas_resalinated::config::ResalinatedConfig;
use sas_resalinated::tabs::projectile_rules;

/// Run one frame and return every drawn text with its center.
fn frame(ctx: &egui::Context, app: &mut ResalinatedApp, events: Vec<Event>) -> Vec<(String, Pos2)> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| projectile_rules::show(app, ui));
    });
    output.textures_delta.clear();
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        if let Shape::Text(text) = &clipped.shape {
            let rect = text.visual_bounding_rect();
            texts.push((text.galley.text().to_string(), rect.center()));
        }
    }
    texts
}

fn settle(ctx: &egui::Context, app: &mut ResalinatedApp) -> Vec<(String, Pos2)> {
    for _ in 0..3 {
        frame(ctx, app, Vec::new());
    }
    frame(ctx, app, Vec::new())
}

#[test]
fn clicking_a_projectile_opens_its_settings() {
    let ctx = egui::Context::default();
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
    assert!(projectile_rules::add_custom(
        &sas_resalinated::projectile_rules::SAS1,
        &mut app.projectile_rules.file,
        "frost_bolt",
        "player:bolt",
        false,
    ));
    let texts = settle(&ctx, &mut app);
    let has = |texts: &[(String, Pos2)], wanted: &str| texts.iter().any(|(t, _)| t.contains(wanted));
    assert!(has(&texts, "Select a projectile to edit it."));
    assert!(has(&texts, "Player: Arrows and bolts (7)"));
    // The tile icon sits above its label.
    let pos = texts.iter().find(|(t, _)| t == "frost_bolt").unwrap().1 - vec2(0.0, 38.0);
    let press = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&ctx, &mut app, vec![Event::PointerMoved(pos), press(true)]);
    frame(&ctx, &mut app, vec![press(false)]);
    let texts = settle(&ctx, &mut app);
    assert!(has(&texts, "Edit behavior"), "{texts:?}");
    assert!(has(&texts, "Effects on hit"));
}
