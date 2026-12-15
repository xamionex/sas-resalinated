//! Headless UI check for the Manager tab import report.
mod support;

use eframe::egui;
use sas_parser::Edition;
use sas_resalinated::app::ResalinatedApp;
use sas_resalinated::config::ResalinatedConfig;
use support::Screen;

#[test]
fn manager_draws_long_import_report_and_clears_when_closed() {
    let mut screen = Screen::new();
    let mut app = ResalinatedApp::with_config(ResalinatedConfig::default(), Edition::Sas1);
    let mut report = String::from("Desalinated import summary\n");
    for i in 0..80 {
        report.push_str(&format!(
            "Mapped row {i}: {} very long unmapped field name\n",
            "x".repeat(120)
        ));
    }
    app.desalinated_import_report = Some(report);

    let run = |ui: &mut egui::Ui, app: &mut ResalinatedApp| {
        sas_resalinated::tabs::manager::show(app, ui);
    };
    screen.settle(&mut app, &run);
    assert!(app.desalinated_import_report.is_some());

    app.desalinated_import_report = None;
    screen.settle(&mut app, &run);
    assert!(app.desalinated_import_report.is_none());
}
