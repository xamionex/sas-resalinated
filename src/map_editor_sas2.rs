//! Salt and Sacrifice maps in the shared map editor.
//!
//! The editor works on the Salt and Sanctuary map model, which holds everything a Salt and Sacrifice map stores. These functions convert maps and texture sheets to it and back.

use sas_parser::map::{self as sas2, MapData};
use sas_parser::sas1::map::{
    MapEntity, MapSeg, MapSequence, Sas1Map, SegFlags, SequenceSeg, SequenceState,
};
use sas_parser::sas1::texture_sheet::{SpriteCell, TextureSheet, TextureSheetCatalog};
use sas_parser::subflags::SubFlagDefCatalog;
use sas_parser::xtexture::MasterTextures;

/// Most cells a map can have, so a damaged file fails instead of filling the memory.
const MAX_CELLS: i64 = 100_000_000;

/// Sheets for the map editor. The flags of a map sheet cell hold how many text and number pairs its segs store.
pub fn sheets_from_master(master: &MasterTextures, flag_defs: &SubFlagDefCatalog) -> TextureSheetCatalog {
    let mut catalog = TextureSheetCatalog::default();
    for (name, texture) in &master.entries {
        let cells = texture.cells.iter().enumerate().map(|(index, cell)| {
            let cell = cell.as_ref()?;
            let (x, y, width, height) = cell.src_rect;
            Some(SpriteCell {
                name: cell.name().into_owned(),
                x,
                y,
                width,
                height,
                origin_x: cell.origin.0,
                origin_y: cell.origin.1,
                char_ref: 0,
                flags: sas2::flag_count(texture, index as i32, flag_defs) as i32,
            })
        });
        let name = String::from_utf8_lossy(name).into_owned();
        // The game uses the first of two sheets with the same name.
        catalog.by_name.entry(name.clone()).or_insert(catalog.sheets.len());
        catalog.sheets.push(TextureSheet {
            name,
            kind: texture.texture_type,
            cells: cells.collect(),
        });
    }
    catalog
}

/// Text and number pairs a seg with this texture and cell stores.
pub fn flag_pairs(sheets: &TextureSheetCatalog, texture: &str, idx: i32) -> usize {
    let Some(sheet) = sheets.get(texture) else {
        return 0;
    };
    match sheet.kind {
        3 => 1,
        2 => usize::try_from(idx)
            .ok()
            .and_then(|idx| sheet.cells.get(idx)?.as_ref())
            .map_or(0, |cell| cell.flags as usize),
        _ => 0,
    }
}

pub fn read_map(data: &[u8], sheets: &TextureSheetCatalog) -> Result<Sas1Map, String> {
    let map = MapData::load_with(data, &|texture, idx| flag_pairs(sheets, texture, idx))
        .map_err(|error| error.to_string())?;
    if map.y_units < 0 || i64::from(map.x_units) * i64::from(map.y_units) > MAX_CELLS {
        return Err(format!("Invalid map size {}x{}", map.x_units, map.y_units));
    }
    Ok(Sas1Map {
        x_units: map.x_units,
        y_units: map.y_units,
        collision: flat_grid(&map.collision, map.y_units)?,
        area: flat_grid(&map.cell_layers, map.y_units)?,
        layers: map
            .layers
            .into_iter()
            .map(|layer| layer.into_iter().map(seg_in).collect())
            .collect(),
        entities: map
            .entities
            .into_iter()
            .map(|entity| MapEntity {
                idx: entity.idx,
                loc_x: entity.loc.0,
                loc_y: entity.loc.1,
                int_flag: entity.int_flag,
                texture: entity.texture,
                str_flag: entity.str_flag,
            })
            .collect(),
        sequences: map.sequences.into_iter().map(sequence_in).collect(),
        trailing: map.trailing,
    })
}

pub fn write_map(map: &Sas1Map) -> Result<Vec<u8>, String> {
    MapData {
        x_units: map.x_units,
        y_units: map.y_units,
        layers: map
            .layers
            .iter()
            .map(|layer| layer.iter().map(seg_out).collect())
            .collect(),
        entities: map
            .entities
            .iter()
            .map(|entity| sas2::MapEntity {
                idx: entity.idx,
                loc: (entity.loc_x, entity.loc_y),
                int_flag: entity.int_flag,
                texture: entity.texture.clone(),
                str_flag: entity.str_flag.clone(),
            })
            .collect(),
        collision: run_grid(&map.collision, map.x_units, map.y_units),
        cell_layers: run_grid(&map.area, map.x_units, map.y_units),
        sequences: map.sequences.iter().map(sequence_out).collect(),
        trailing: map.trailing.clone(),
    }
    .to_bytes()
    .map_err(|error| error.to_string())
}

fn flat_grid(columns: &[Vec<sas2::CellRun>], rows: i32) -> Result<Vec<u8>, String> {
    let rows = rows as usize;
    let mut grid = vec![0; columns.len() * rows];
    if rows == 0 {
        return Ok(grid);
    }
    for (column, cells) in columns.iter().zip(grid.chunks_mut(rows)) {
        let mut start = 0usize;
        for (length, value) in column {
            let end = usize::try_from(*length).ok().and_then(|length| start.checked_add(length));
            let run = end.and_then(|end| cells.get_mut(start..end));
            run.ok_or("A grid column is longer than the map")?.fill(*value);
            start += *length as usize;
        }
    }
    Ok(grid)
}

fn run_grid(grid: &[u8], columns: i32, rows: i32) -> Vec<Vec<sas2::CellRun>> {
    if rows == 0 {
        return vec![Vec::new(); columns as usize];
    }
    grid.chunks(rows as usize)
        .map(|column| column.chunk_by(|a, b| a == b).map(|run| (run.len() as i32, run[0])).collect())
        .collect()
}

fn seg_in(seg: sas2::MapSeg) -> MapSeg {
    MapSeg {
        idx: seg.idx,
        loc_x: seg.loc.0,
        loc_y: seg.loc.1,
        rotation: seg.rotation,
        scale_x: seg.scaling.0,
        scale_y: seg.scaling.1,
        texture: seg.texture,
        flip: seg.flip,
        flags: seg
            .flags
            .into_iter()
            .map(|(str_flag, int_flag)| SegFlags { str_flag, int_flag })
            .collect(),
    }
}

fn seg_out(seg: &MapSeg) -> sas2::MapSeg {
    sas2::MapSeg {
        idx: seg.idx,
        loc: (seg.loc_x, seg.loc_y),
        rotation: seg.rotation,
        scaling: (seg.scale_x, seg.scale_y),
        texture: seg.texture.clone(),
        flip: seg.flip,
        flags: seg.flags.iter().map(|pair| (pair.str_flag.clone(), pair.int_flag)).collect(),
    }
}

fn sequence_in(sequence: sas2::MapSequence) -> MapSequence {
    let segs = |segs: Vec<sas2::SequenceSeg>| {
        segs.into_iter()
            .map(|seg| SequenceSeg {
                id: seg.id,
                rotation: seg.rotation,
                loc_x: seg.loc.0,
                loc_y: seg.loc.1,
                scale_x: seg.scaling.0,
                scale_y: seg.scaling.1,
            })
            .collect()
    };
    MapSequence {
        name: sequence.name,
        script: sequence.script,
        states: sequence
            .states
            .into_iter()
            .map(|state| SequenceState {
                layers: state.layers.into_iter().map(|layer| layer.map(segs)).collect(),
                col_x: state.col_origin.0,
                col_y: state.col_origin.1,
                col_width: state.col_size.0,
                col_height: state.col_size.1,
                col: state.col,
            })
            .collect(),
    }
}

fn sequence_out(sequence: &MapSequence) -> sas2::MapSequence {
    let segs = |segs: &Vec<SequenceSeg>| {
        segs.iter()
            .map(|seg| sas2::SequenceSeg {
                id: seg.id,
                rotation: seg.rotation,
                loc: (seg.loc_x, seg.loc_y),
                scaling: (seg.scale_x, seg.scale_y),
            })
            .collect()
    };
    sas2::MapSequence {
        name: sequence.name.clone(),
        script: sequence.script.clone(),
        states: sequence
            .states
            .iter()
            .map(|state| sas2::SequenceState {
                layers: state.layers.iter().map(|layer| layer.as_ref().map(segs)).collect(),
                col_origin: (state.col_x, state.col_y),
                col_size: (state.col_width, state.col_height),
                col: state.col.clone(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_editor::validate_map;
    use sas_parser::Game;
    use std::collections::{BTreeMap, HashSet};
    use std::path::Path;

    #[test]
    fn grids_survive_the_conversion() {
        let columns = vec![vec![(2, 1), (1, 0)], vec![(3, 4)]];
        let grid = flat_grid(&columns, 3).unwrap();
        assert_eq!(grid, [1, 1, 0, 4, 4, 4]);
        assert_eq!(run_grid(&grid, 2, 3), columns);
        assert!(flat_grid(&columns, 2).is_err());
        assert!(flat_grid(&[vec![(-2, 1)]], 2).is_err());
    }

    /// Every installed map must save back unchanged and pass the checks that block a save.
    #[test]
    fn installed_maps_round_trip_without_errors() {
        let game = Path::new("/home/petar/.local/share/Steam/steamapps/common/Project Mage");
        let Ok((master, flag_defs)) = crate::catalog::load_texture_catalog(game) else {
            eprintln!("Skipped, the game is not installed");
            return;
        };
        let sheets = sheets_from_master(&master, &flag_defs);
        let monsters: HashSet<String> = crate::catalog::load_monster_catalog(game)
            .unwrap()
            .monsters
            .iter()
            .map(|monster| monster.name.clone())
            .collect();
        let (mut codes, mut areas) = (BTreeMap::new(), BTreeMap::new());
        let dir = game.join(crate::custom_map_sas2::MAP_DIR);
        for name in crate::custom_map_sas2::map_names(&dir) {
            let data = std::fs::read(dir.join(&name)).unwrap();
            let map = read_map(&data, &sheets).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(write_map(&map).unwrap() == data, "{name} changed");
            for (counts, grid) in [(&mut codes, &map.collision), (&mut areas, &map.area)] {
                for cell in grid {
                    *counts.entry(*cell).or_insert(0usize) += 1;
                }
            }
            let issues = validate_map(Game::Sas2, &map, Some(&sheets), &monsters);
            println!("{name}: {}x{}, {} issues {issues:?}", map.x_units, map.y_units, issues.len());
            assert!(issues.iter().all(|issue| !issue.error), "{name}");
        }
        println!("collision {codes:?}\nareas {areas:?}");
    }
}
