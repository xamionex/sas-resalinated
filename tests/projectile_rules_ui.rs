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

fn loot(name: &str, sub_type: i32) -> sas_parser::loot_catalog::LootDef {
    sas_parser::loot_catalog::LootDef {
        id: 0,
        name: name.into(),
        title: vec![name.to_uppercase()],
        description: Vec::new(),
        type_: 2,
        sub_type,
        cost: 0.0,
        img: 0,
        alt_img: 0,
        texture: String::new(),
        fields: Vec::new(),
        flags: Vec::new(),
        token_loot: String::new(),
        token_cost: 0,
    }
}

#[test]
fn right_click_opens_the_weapons_of_a_projectile_and_keeps_the_selection() {
    let ctx = egui::Context::default();
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);
    app.working_catalog = Some(sas_parser::loot_catalog::LootCatalog {
        loot_defs: vec![loot("oakbow", 3), loot("ironbow", 3), loot("handbolt", 1)],
        by_name: Default::default(),
        black_starstone_index: None,
        gray_starstone_index: None,
    });
    let at = |texts: &[(String, Pos2)], wanted: &str| {
        texts.iter().find(|(text, _)| text == wanted).map(|(_, pos)| *pos - vec2(0.0, 45.0))
    };
    let click = |app: &mut ResalinatedApp, pos: Pos2, button: PointerButton| {
        for pressed in [true, false] {
            let event = Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
            frame(&ctx, app, vec![Event::PointerMoved(pos), event]);
        }
        settle(&ctx, app)
    };
    let mut texts = settle(&ctx, &mut app);
    assert!(at(&texts, "OAKBOW").is_none());
    let bolts = at(&texts, "Crossbow\nbolts").or(at(&texts, "Crossbow bolts")).unwrap();
    click(&mut app, bolts, PointerButton::Primary);
    let arrows = at(&texts, "Bow\narrows").or(at(&texts, "Bow arrows")).unwrap();
    texts = click(&mut app, arrows, PointerButton::Secondary);
    assert!(at(&texts, "IRONBOW").is_some() && at(&texts, "HANDBOLT").is_none());
    // The bolts moved to the right and stay selected.
    assert!(texts.iter().filter(|(text, _)| text.replace('\n', " ") == "Crossbow bolts").count() == 2);

    let bow = at(&texts, "OAKBOW").unwrap();
    texts = click(&mut app, bow, PointerButton::Primary);
    assert!(texts.iter().any(|(text, _)| text.contains("Part of Bow arrows.")));
    assert!(texts.iter().any(|(text, _)| text == "same as group (1)"));
    texts = click(&mut app, bow, PointerButton::Secondary);
    assert!(at(&texts, "OAKBOW").is_none());
}
