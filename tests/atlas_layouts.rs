//! Icon positions for both items.xnb layouts.
mod support;
use sas_resalinated::atlas::{AtlasLayout, ItemAtlas};
use support::Screen;

fn atlas(layout: AtlasLayout, width: u32, height: u32) -> ItemAtlas {
    let screen = Screen::new();
    ItemAtlas {
        texture: screen.texture("atlas", 8, 8),
        width,
        height,
        layout,
        // Treat every cell as usable for the layout math test.
        cell_nonempty: vec![true; 4096],
    }
}

#[test]
fn sas2_icons_sit_on_one_32_wide_grid() {
    let atlas = atlas(AtlasLayout::Sas2, 4096, 2048);
    let uv = atlas.icon_uv_for_img(33).unwrap();
    assert_eq!((uv.min.x * 4096.0, uv.min.y * 2048.0), (128.0, 128.0));
    assert!(atlas.icon_uv_for_img(-1).is_none());
    // Past the bottom of the sheet is a custom icon, not a vanilla one.
    assert!(atlas.icon_uv_for_img(32 * 16).is_none());
}

#[test]
fn sas1_icons_sit_in_blocks_of_512() {
    let atlas = atlas(AtlasLayout::Sas1, 8192, 4096);
    // Second row of the first block.
    let uv = atlas.icon_uv_for_img(17).unwrap();
    assert_eq!((uv.min.x * 8192.0, uv.min.y * 4096.0), (128.0, 128.0));
    // Icon 512 starts the second block, 2048 pixels to the right.
    let uv = atlas.icon_uv_for_img(512).unwrap();
    assert_eq!((uv.min.x * 8192.0, uv.min.y * 4096.0), (2048.0, 0.0));
    // A block that does not fit in this sheet has no icon.
    assert!(atlas.icon_uv_for_img(512 * 5).is_none());
}

#[test]
fn empty_atlas_cells_have_no_icon_and_sas1_capacity_is_1024() {
    let screen = Screen::new();
    let mut cells = vec![true; 1024];
    cells[29] = false;
    let atlas = ItemAtlas {
        texture: screen.texture("atlas", 8, 8),
        width: 4096,
        height: 4096,
        layout: AtlasLayout::Sas1,
        cell_nonempty: cells,
    };
    assert_eq!(atlas.capacity(), 1024);
    assert!(atlas.has_icon(28));
    assert!(!atlas.has_icon(29));
    assert!(atlas.icon_uv_for_img(29).is_none());
    // Custom icon indices start at the capacity.
    assert!(!atlas.has_icon(1024));
}
