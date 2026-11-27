//! Default binary. The release builds use the `sas1-resalinated` and `sas2-resalinated` binaries
//! in `src/bin/`; this one keeps `cargo run` working with the Salt and Sacrifice edition.
fn main() -> eframe::Result<()> {
    sas_resalinated::run(sas_parser::Edition::Sas2)
}
