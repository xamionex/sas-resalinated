//! Setting game paths, switching games and answering the startup picker.

use eframe::egui;
use sas_parser::{Edition, Game};
use sas_resalinated::app::ResalinatedApp;
use sas_resalinated::config::ResalinatedConfig;
use std::fs;

/// One test, since it points the config folder at a temporary directory for the whole process.
#[test]
fn paths_and_game_switching() {
    let root = std::env::temp_dir().join(format!("resalinated-switch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", root.join("config"));
    }
    assert!(ResalinatedConfig::root_dir().starts_with(&root));
    let sas1 = root.join("sas1");
    let sas2 = root.join("sas2");
    for (folder, file) in [
        (&sas1, "loot/data/enhanced/loot.zlx"),
        (&sas2, "Loot/data/loot.zls"),
    ] {
        fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
        fs::write(folder.join(file), []).unwrap();
    }
    let ctx = egui::Context::default();
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas2);

    app.set_path_for(Game::Sas2, sas1.clone());
    assert!(app.error_message.take().is_some());
    assert_eq!(app.config.sas2_game_path, None);

    app.set_path_for(Game::Sas1, sas1.clone());
    assert_eq!(app.config.sas1_game_path.as_ref(), Some(&sas1));
    assert_eq!(
        app.active_game,
        Some(Game::Sas2),
        "setting the other path must not switch"
    );

    // Found folders fill what is missing and load the open game, but never replace a working folder.
    app.config.sas2_game_path = None;
    app.find_games(Vec::new());
    assert!(app.error_message.take().is_some());
    app.find_games(vec![(Game::Sas1, root.join("other")), (Game::Sas2, sas2.clone())]);
    assert_eq!(app.error_message, None);
    assert_eq!(app.config.sas1_game_path.as_ref(), Some(&sas1));
    assert_eq!(app.config.sas2_game_path.as_ref(), Some(&sas2));
    assert_eq!(app.game_path.as_ref(), Some(&sas2));

    app.edit_folder_name = "unsaved".into();
    app.switch_game(&ctx, Game::Sas1);
    assert_eq!(app.active_game, Some(Game::Sas1));
    assert!(app.edit_folder_name.is_empty());
    assert_eq!(app.config.sas1_game_path.as_ref(), Some(&sas1));
    app.switch_game(&ctx, Game::Sas2);
    assert_eq!(app.active_game, Some(Game::Sas2));

    app.config.pick_game_on_startup = true;
    app.startup_picker = Some(false);
    app.pick_startup_game(&ctx, Game::Sas1, false);
    assert_eq!(app.active_game, Some(Game::Sas1));
    assert!(app.config.pick_game_on_startup);
    assert_eq!(app.config.startup_game(), None);

    app.startup_picker = Some(true);
    app.pick_startup_game(&ctx, Game::Sas2, true);
    assert_eq!(app.startup_picker, None);
    let saved = ResalinatedConfig::load(Edition::Sas1);
    assert!(!saved.pick_game_on_startup);
    assert_eq!(saved.startup_game(), Some(Game::Sas2));

    fs::remove_dir_all(&root).unwrap();
}
