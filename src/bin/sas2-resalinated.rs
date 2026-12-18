#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use sas_parser::Edition;

fn main() -> eframe::Result<()> {
    sas_resalinated::run(Edition::Sas2)
}
