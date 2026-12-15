pub mod affix_names;
pub mod anim_editor;
pub mod anim_history;
pub mod anim_scripts;
pub mod anim_tools;
pub mod anim_triggers;
pub mod app;
pub mod artifact_boost;
pub mod assets;
pub mod atlas;
pub mod catalog;
pub mod charclass;
pub mod character_sheet;
pub mod charm_boost;
pub mod config;
pub mod desalinated_import;
pub mod globals;
pub mod hit_table_defaults;
pub mod image_editor;
pub mod item_ext;
pub mod magic_slot;
pub mod preset;
pub mod projectile_icons;
pub mod sas1_resalinated;
pub mod script;
pub mod sidecars;
pub mod skilltree;
pub mod skilltree_sas2;
pub mod spell_weapons;
pub mod spell_assets;
pub mod spells;
pub mod tabs;
pub mod texture_editor;
pub mod theme;

use crate::app::ResalinatedApp;
use crate::config::ResalinatedConfig;
#[cfg(not(debug_assertions))]
use hide_console::hide_console;
use sas_parser::Edition;

/// Detects if the hardware is a Steam Deck (LCD or OLED) and forces winit to ignore X11 physical dimensions to prevent massive DPI scaling.
fn apply_steam_deck_dpi_workaround() {
    #[cfg(target_os = "linux")]
    unsafe {
        use std::fs;
        if let Ok(vendor) = fs::read_to_string("/sys/devices/virtual/dmi/id/board_vendor") {
            if vendor.trim() == "Valve" {
                if let Ok(board) = fs::read_to_string("/sys/devices/virtual/dmi/id/board_name") {
                    let board_name = board.trim();
                    // "Jupiter" = LCD Deck, "Galileo" = OLED Deck
                    if board_name == "Jupiter" || board_name == "Galileo" {
                        std::env::set_var("WINIT_X11_SCALE_FACTOR", "1");
                    }
                }
            }
        }
    }
}

/// Run a Resalinated edition. The edition decides the default supported game and config folder.
pub fn run(edition: Edition) -> eframe::Result<()> {
    #[cfg(not(debug_assertions))]
    hide_console();

    unsafe {
        std::env::set_var("SAS_EDITION", edition.short_label());
    }
    apply_steam_deck_dpi_workaround();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--hide-lootdef-logging") {
        sas_parser::set_loot_logging_enabled(false);
    }
    if args.iter().any(|a| a == "--hide-monster-logging") {
        sas_parser::set_monster_logging_enabled(false);
    }

    let config = ResalinatedConfig::load(edition);
    let mut builder = egui::ViewportBuilder::default().with_title(format!(
        "{} Resalinated (v{})",
        edition.short_label(),
        env!("CARGO_PKG_VERSION")
    ));
    if config.save_window_position {
        if let Some([x, y]) = config.window_pos {
            builder = builder.with_position(egui::pos2(x, y));
        }
        if let Some([w, h]) = config.window_size {
            builder = builder.with_inner_size(egui::vec2(w, h));
        }
    }
    if config.save_window_state && config.window_maximized {
        builder = builder.with_maximized(true);
    }

    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport: builder,
        renderer: if std::env::var("SAS_GL").is_ok() {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        ..Default::default()
    };

    // Native Wayland cannot query the window position in the current winit version. When position
    // saving is on, force_x11 is on and XWayland is available, use X11 so position can be saved.
    #[cfg(target_os = "linux")]
    if config.save_window_position
        && config.force_x11
        && std::env::var("WAYLAND_DISPLAY").is_ok()
        && std::env::var("DISPLAY").is_ok()
    {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }

    let app_name = match edition {
        Edition::Sas1 => "SaS1 Resalinated",
        Edition::Sas2 => "SaS2 Resalinated",
    };
    eframe::run_native(
        app_name,
        options,
        Box::new(move |_cc| Ok(Box::new(ResalinatedApp::with_config(config, edition)))),
    )
}
