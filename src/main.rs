//! Default binary. The release builds use the `sas1-resalinated` and `sas2-resalinated` binaries
//! in `src/bin/`; this one opens whichever game is installed.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() -> eframe::Result<()> {
    sas_resalinated::run_any_game()
}
