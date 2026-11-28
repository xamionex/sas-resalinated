//! Monster tile helpers re-exported from the shared grid.
//!
//! The layout, selection, scroll behaviour and tile drawing live in `sas_ui::grid`. This module
//! keeps the historical `crate::tabs::monster_grid::*` paths working for the editor tabs.

pub use sas_ui::grid::{
    GridMetrics, MODIFIED_COLOR, TileCell, TileEntry, TileGroup, TileSelection,
    modified_selectable_label, monster_label, monster_label_styled, monster_tile,
    monster_tile_styled, placeholder_tile, tile_grid, tile_grid_row, wrapped_label,
    wrapped_label_styled,
};
