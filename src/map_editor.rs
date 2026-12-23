//! Map editor state, undo history and map edit operations for both games.

use crate::tabs::transform::{Handles, Placement};
use eframe::egui::{TextureHandle, Vec2};
use sas_parser::Game;
use sas_parser::sas1::map::{
    CELL_HEIGHT, CELL_WIDTH, ENTITY_LAYER, LAYER_COUNT, MapEntity, MapSeg, MapSequence, Sas1Map, SequenceSeg, SequenceState,
    seg_has_flags,
};
use sas_parser::sas1::texture_sheet::TextureSheetCatalog;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAP_FILE: &str = "fortress.zax";
const HISTORY_LIMIT: usize = 20;
const MISSING_SPRITES_LISTED: usize = 8;

/// Collision code names from the MapEdit collision palette (codes 0..19).
pub const COLLISION_NAMES: [&str; 20] = [
    "COL_NONE",
    "COL_FULL",
    "COL_RISE",
    "COL_FALL",
    "COL_SPIKES",
    "COL_LEDGE",
    "COL_LEDGE_RISE",
    "COL_LEDGE_FALL",
    "COL_TRAPDOOR_RISE",
    "COL_TRAPDOOR_FALL",
    "COL_LADDER_RIGHT",
    "COL_LADDER_LEFT",
    "COL_PLAT_TOP_LIMIT",
    "COL_PLAT_BOTTOM_LIMIT",
    "COL_OBELISK_LIMIT",
    "COL_POISON",
    "COL_PIPE_UP",
    "COL_PIPE_DOWN",
    "COL_PIPE_RIGHT",
    "COL_PIPE_LEFT",
];

/// Layer names and parallax depths from `MapEdit.map.Layer` and `Map.ResetLayers`.
pub const LAYER_INFO: [(&str, f32); LAYER_COUNT] = [
    ("Outside back 5", 20.0),
    ("Outside back 4", 12.0),
    ("Outside back 3", 8.0),
    ("Outside back 2", 4.0),
    ("Outside back 1", 2.0),
    ("Outside mid", 1.0),
    ("Outside fore 1", 1.0),
    ("Outside fore 2", 0.0),
    ("Outside fore 3", -1.0),
    ("Outside fore 4", -2.0),
    ("Outside fore 5", -4.0),
    ("Inside back 4", 12.0),
    ("Inside back 3", 8.0),
    ("Inside back 2", 4.0),
    ("Inside back 1", 2.0),
    ("Inside mid", 1.0),
    ("Inside fore 1", 1.0),
    ("Inside fore 2", 0.0),
    ("Inside fore 3", -1.0),
    ("Entities", 1.0),
];

/// Collision codes after [`COLLISION_NAMES`] that only SaS2 has.
const SAS2_COLLISION_NAMES: [&str; 4] = [
    "COL_GRAPPLE_POINT",
    "COL_LUNA_LEDGE",
    "COL_LUNA_GRAPPLE",
    "COL_ETHER_VENT",
];

fn collision_names(game: Game) -> Vec<&'static str> {
    let mut names = COLLISION_NAMES.to_vec();
    if game == Game::Sas2 {
        names.extend(SAS2_COLLISION_NAMES);
    }
    names
}

/// Codes offered in the brush list.
pub fn collision_count(game: Game) -> u8 {
    collision_names(game).len() as u8
}

/// Height of a grid cell in world units. The width is the same in both games.
pub fn cell_height(game: Game) -> f32 {
    match game {
        Game::Sas1 => CELL_HEIGHT,
        Game::Sas2 => 48.0,
    }
}

/// Parallax depth of a layer. SaS2 moves the two farthest layers further back.
pub fn layer_depth(game: Game, layer: usize) -> f32 {
    match (game, layer) {
        (Game::Sas2, 0) => 30.0,
        (Game::Sas2, 1) => 16.0,
        _ => LAYER_INFO[layer].1,
    }
}

/// Whether the games show a layer only while the camera is indoors. Entities belong to both views.
pub fn is_underground(layer: usize) -> bool {
    (11..ENTITY_LAYER).contains(&layer)
}

/// Visual layers from back to front, with the shown view in front of the other one.
pub fn draw_order(underground: bool) -> Vec<usize> {
    let mut layers: Vec<usize> = (0..ENTITY_LAYER).collect();
    layers.sort_by_key(|layer| is_underground(*layer) == underground);
    layers
}

pub fn collision_name(game: Game, code: u8) -> String {
    collision_names(game)
        .get(code as usize)
        .map(|name| name.to_string())
        .unwrap_or_else(|| format!("code {code}"))
}

/// Screen scale of a layer relative to the gameplay plane (depth 1). The game projects layers
/// with a perspective camera 10 units in front of depth 0.
pub fn parallax_scale(depth: f32) -> f32 {
    11.0 / (depth + 10.0)
}

pub fn map_working_path(classic: bool) -> PathBuf {
    crate::assets::working_root_for(Game::Sas1)
        .join("map")
        .join("data")
        .join(crate::sas1_resalinated::variant_name(classic))
        .join(MAP_FILE)
}

/// The map being edited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapFile {
    Sas1 { root: PathBuf, classic: bool },
    /// `name` is the file name in the game's map folder.
    Sas2 { root: PathBuf, name: String },
}

impl MapFile {
    pub fn game(&self) -> Game {
        match self {
            MapFile::Sas1 { .. } => Game::Sas1,
            MapFile::Sas2 { .. } => Game::Sas2,
        }
    }

    /// Copy that belongs to the preset being edited.
    pub fn working_path(&self) -> PathBuf {
        match self {
            MapFile::Sas1 { classic, .. } => map_working_path(*classic),
            MapFile::Sas2 { name, .. } => crate::custom_map_sas2::working_dir().join(name),
        }
    }

    pub fn game_path(&self) -> PathBuf {
        match self {
            MapFile::Sas1 { root, classic } => root
                .join("map")
                .join("data")
                .join(crate::sas1_resalinated::variant_name(*classic))
                .join(MAP_FILE),
            MapFile::Sas2 { root, name } => root.join(crate::custom_map_sas2::MAP_DIR).join(name),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            MapFile::Sas1 { classic: true, .. } => "classic",
            MapFile::Sas1 { classic: false, .. } => "enhanced",
            MapFile::Sas2 { name, .. } => name.trim_end_matches(".zax"),
        }
    }
}

/// Read a map file of either game into the editor's model.
pub fn read_map_file(game: Game, path: &Path, sheets: &TextureSheetCatalog) -> Result<Sas1Map, String> {
    let data = fs::read(path).map_err(|error| error.to_string())?;
    match game {
        Game::Sas1 => Sas1Map::from_bytes(&data, sheets).map_err(|error| error.to_string()),
        Game::Sas2 => crate::map_editor_sas2::read_map(&data, sheets),
    }
}

/// Text and number pairs the game reads after a seg with this texture and cell.
pub fn flag_pairs(
    game: Game,
    sheets: &TextureSheetCatalog,
    texture: &str,
    idx: i32,
) -> Result<usize, String> {
    match game {
        Game::Sas1 => seg_has_flags(sheets, texture, idx).map(usize::from),
        Game::Sas2 => Ok(crate::map_editor_sas2::flag_pairs(sheets, texture, idx)),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct ObjectsSnapshot {
    layers: Vec<Vec<MapSeg>>,
    entities: Vec<MapEntity>,
    sequences: Vec<MapSequence>,
    trailing: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct GridsSnapshot {
    x_units: i32,
    y_units: i32,
    collision: Vec<u8>,
    area: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MapSnapshot {
    objects: Option<ObjectsSnapshot>,
    grids: Option<GridsSnapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Objects,
    Grids,
    All,
}

fn objects_of(map: &Sas1Map) -> ObjectsSnapshot {
    ObjectsSnapshot {
        layers: map.layers.clone(),
        entities: map.entities.clone(),
        sequences: map.sequences.clone(),
        trailing: map.trailing.clone(),
    }
}

fn grids_of(map: &Sas1Map) -> GridsSnapshot {
    GridsSnapshot {
        x_units: map.x_units,
        y_units: map.y_units,
        collision: map.collision.clone(),
        area: map.area.clone(),
    }
}

fn restore(map: &mut Sas1Map, snapshot: MapSnapshot) {
    if let Some(objects) = snapshot.objects {
        map.layers = objects.layers;
        map.entities = objects.entities;
        map.sequences = objects.sequences;
        map.trailing = objects.trailing;
    }
    if let Some(grids) = snapshot.grids {
        map.x_units = grids.x_units;
        map.y_units = grids.y_units;
        map.collision = grids.collision;
        map.area = grids.area;
    }
}

/// Snapshot history that only copies the parts of the map an edit touches. An edit stays open
/// while the pointer is held or a text field is focused, so a drag is one undo step.
#[derive(Default)]
pub struct MapHistory {
    undo: Vec<MapSnapshot>,
    redo: Vec<MapSnapshot>,
    open: bool,
}

impl MapHistory {
    /// Whether undo or redo can bring a sprite back onto the map.
    pub fn uses(&self, sheet: &str, index: usize) -> bool {
        self.undo
            .iter()
            .chain(&self.redo)
            .filter_map(|snapshot| snapshot.objects.as_ref())
            .flat_map(|objects| objects.layers.iter().flatten())
            .any(|seg| usize::try_from(seg.idx) == Ok(index) && seg.texture == sheet)
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.open = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Record the pre-edit state before mutating `map`.
    pub fn checkpoint(&mut self, map: &Sas1Map, kind: EditKind) {
        let wants_objects = matches!(kind, EditKind::Objects | EditKind::All);
        let wants_grids = matches!(kind, EditKind::Grids | EditKind::All);
        if self.open
            && let Some(top) = self.undo.last_mut()
        {
            // Parts not captured yet are still in their pre-edit state.
            if wants_objects && top.objects.is_none() {
                top.objects = Some(objects_of(map));
            }
            if wants_grids && top.grids.is_none() {
                top.grids = Some(grids_of(map));
            }
            return;
        }
        self.undo.push(MapSnapshot {
            objects: wants_objects.then(|| objects_of(map)),
            grids: wants_grids.then(|| grids_of(map)),
        });
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.open = true;
    }

    pub fn end_edit(&mut self) {
        self.open = false;
    }

    /// Put the map back to where the open edit began and forget the edit.
    pub fn cancel_edit(&mut self, map: &mut Sas1Map) -> bool {
        if !std::mem::take(&mut self.open) {
            return false;
        }
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        restore(map, snapshot);
        true
    }

    fn counterpart(map: &Sas1Map, snapshot: &MapSnapshot) -> MapSnapshot {
        MapSnapshot {
            objects: snapshot.objects.as_ref().map(|_| objects_of(map)),
            grids: snapshot.grids.as_ref().map(|_| grids_of(map)),
        }
    }

    pub fn undo(&mut self, map: &mut Sas1Map) -> bool {
        self.open = false;
        let Some(snapshot) = self.undo.pop() else {
            return false;
        };
        self.redo.push(Self::counterpart(map, &snapshot));
        restore(map, snapshot);
        true
    }

    pub fn redo(&mut self, map: &mut Sas1Map) -> bool {
        self.open = false;
        let Some(snapshot) = self.redo.pop() else {
            return false;
        };
        self.undo.push(Self::counterpart(map, &snapshot));
        restore(map, snapshot);
        true
    }
}

fn sequence_layers_mut(
    map: &mut Sas1Map,
    layer: usize,
) -> impl Iterator<Item = &mut Vec<SequenceSeg>> {
    map.sequences
        .iter_mut()
        .flat_map(|sequence| sequence.states.iter_mut())
        .filter_map(move |state| state.layers.get_mut(layer).and_then(|layer| layer.as_mut()))
}

fn layer_len(map: &Sas1Map, layer: usize) -> usize {
    if layer == ENTITY_LAYER {
        map.entities.len()
    } else {
        map.layers.get(layer).map(Vec::len).unwrap_or(0)
    }
}

/// Remove a seg (or an entity on layer 19) and keep sequence seg IDs pointing at the same segs.
pub fn delete_object(map: &mut Sas1Map, layer: usize, index: usize) -> bool {
    if index >= layer_len(map, layer) {
        return false;
    }
    if layer == ENTITY_LAYER {
        map.entities.remove(index);
    } else {
        map.layers[layer].remove(index);
    }
    let removed = index as i32;
    for segs in sequence_layers_mut(map, layer) {
        segs.retain(|seg| seg.id != removed);
        for seg in segs.iter_mut() {
            if seg.id > removed {
                seg.id -= 1;
            }
        }
    }
    true
}

/// Move a seg to a new draw order position and remap sequence IDs.
pub fn move_object(map: &mut Sas1Map, layer: usize, from: usize, to: usize) -> bool {
    let len = layer_len(map, layer);
    if from >= len || to >= len || from == to {
        return false;
    }
    if layer == ENTITY_LAYER {
        let entity = map.entities.remove(from);
        map.entities.insert(to, entity);
    } else {
        let seg = map.layers[layer].remove(from);
        map.layers[layer].insert(to, seg);
    }
    let (from, to) = (from as i32, to as i32);
    for segs in sequence_layers_mut(map, layer) {
        for seg in segs.iter_mut() {
            seg.id = if seg.id == from {
                to
            } else if from < to && seg.id > from && seg.id <= to {
                seg.id - 1
            } else if from > to && seg.id >= to && seg.id < from {
                seg.id + 1
            } else {
                seg.id
            };
        }
    }
    true
}

/// Append a copy of a seg or entity, offset so it is visible. Returns the new index.
pub fn duplicate_object(map: &mut Sas1Map, layer: usize, index: usize) -> Option<usize> {
    if layer == ENTITY_LAYER {
        let mut entity = map.entities.get(index)?.clone();
        entity.loc_x += 64.0;
        map.entities.push(entity);
        Some(map.entities.len() - 1)
    } else {
        let mut seg = map.layers.get(layer)?.get(index)?.clone();
        seg.loc_x += 64.0;
        seg.loc_y += 32.0;
        map.layers[layer].push(seg);
        Some(map.layers[layer].len() - 1)
    }
}

/// Paint a square brush of `radius` cells around a cell. Returns the changed cell bounds
/// `(x0, y0, x1, y1)` inclusive, or `None` when nothing changed.
pub fn paint_cells(
    map: &mut Sas1Map,
    area: bool,
    x: i32,
    y: i32,
    radius: i32,
    value: u8,
) -> Option<(i32, i32, i32, i32)> {
    fill_rect(
        map,
        area,
        x - radius,
        y - radius,
        x + radius,
        y + radius,
        value,
    )
}

/// Fill an inclusive cell rectangle, clipped to the map.
pub fn fill_rect(
    map: &mut Sas1Map,
    area: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    value: u8,
) -> Option<(i32, i32, i32, i32)> {
    let (x0, x1) = (x0.min(x1).max(0), x0.max(x1).min(map.x_units - 1));
    let (y0, y1) = (y0.min(y1).max(0), y0.max(y1).min(map.y_units - 1));
    if x0 > x1 || y0 > y1 {
        return None;
    }
    let y_units = map.y_units;
    let grid = if area {
        &mut map.area
    } else {
        &mut map.collision
    };
    let mut changed = false;
    for x in x0..=x1 {
        for y in y0..=y1 {
            let cell = &mut grid[(x * y_units + y) as usize];
            if *cell != value {
                *cell = value;
                changed = true;
            }
        }
    }
    changed.then_some((x0, y0, x1, y1))
}

/// Baseline captured when recording starts or after the previous recorded node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordingBaseline {
    pub layers: Vec<Vec<SequenceSeg>>,
    pub collision: Vec<u8>,
    pub start_layers: Vec<Vec<MapSeg>>,
    pub start_entities: Vec<MapEntity>,
    pub start_collision: Vec<u8>,
}

fn transforms_of(map: &Sas1Map) -> Vec<Vec<SequenceSeg>> {
    let mut layers: Vec<Vec<SequenceSeg>> = map
        .layers
        .iter()
        .map(|segs| {
            segs.iter()
                .enumerate()
                .map(|(index, seg)| SequenceSeg {
                    id: index as i32,
                    rotation: seg.rotation,
                    loc_x: seg.loc_x,
                    loc_y: seg.loc_y,
                    scale_x: seg.scale_x,
                    scale_y: seg.scale_y,
                })
                .collect()
        })
        .collect();
    layers.push(
        map.entities
            .iter()
            .enumerate()
            .map(|(index, entity)| SequenceSeg {
                id: index as i32,
                rotation: 0.0,
                loc_x: entity.loc_x,
                loc_y: entity.loc_y,
                scale_x: 1.0,
                scale_y: 1.0,
            })
            .collect(),
    );
    layers
}

pub fn begin_recording(map: &Sas1Map) -> RecordingBaseline {
    RecordingBaseline {
        layers: transforms_of(map),
        collision: map.collision.clone(),
        start_layers: map.layers.clone(),
        start_entities: map.entities.clone(),
        start_collision: map.collision.clone(),
    }
}

/// Diff the map against the baseline and append an (off, on) state pair to the sequence, like
/// MapEdit's Record Snapshot. The baseline moves to the current map so the next node chains.
pub fn record_node(
    map: &Sas1Map,
    sequence: &mut MapSequence,
    baseline: &mut RecordingBaseline,
) -> Result<usize, String> {
    let current = transforms_of(map);
    if current.len() != baseline.layers.len()
        || current
            .iter()
            .zip(&baseline.layers)
            .any(|(now, before)| now.len() != before.len())
        || map.collision.len() != baseline.collision.len()
    {
        return Err(
            "Segs were added, removed or the map was resized while recording. Only move, rotate and scale segs and paint collision while recording."
                .to_string(),
        );
    }
    let mut off = SequenceState {
        layers: vec![None; LAYER_COUNT],
        ..Default::default()
    };
    let mut on = off.clone();
    let mut changed = 0usize;
    for (layer, (now, before)) in current.iter().zip(&baseline.layers).enumerate() {
        let moved: Vec<usize> = (0..now.len()).filter(|&i| now[i] != before[i]).collect();
        if moved.is_empty() {
            continue;
        }
        changed += moved.len();
        off.layers[layer] = Some(moved.iter().map(|&i| before[i]).collect());
        on.layers[layer] = Some(moved.iter().map(|&i| now[i]).collect());
    }
    let y_units = map.y_units.max(0) as usize;
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    for (index, (now, before)) in map.collision.iter().zip(&baseline.collision).enumerate() {
        if now != before {
            let (x, y) = (index / y_units.max(1), index % y_units.max(1));
            bounds = Some(match bounds {
                None => (x, y, x, y),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
            });
        }
    }
    if let Some((x0, y0, x1, y1)) = bounds {
        let (width, height) = (x1 - x0 + 1, y1 - y0 + 1);
        for state in [&mut off, &mut on] {
            state.col_x = x0 as i32;
            state.col_y = y0 as i32;
            state.col_width = width as i32;
            state.col_height = height as i32;
            state.col = vec![-1; width * height];
        }
        for dx in 0..width {
            for dy in 0..height {
                let index = (x0 + dx) * y_units + y0 + dy;
                if map.collision[index] != baseline.collision[index] {
                    off.col[dx * height + dy] = baseline.collision[index] as i32;
                    on.col[dx * height + dy] = map.collision[index] as i32;
                    changed += 1;
                }
            }
        }
    }
    if changed == 0 {
        return Err("Nothing changed since the last recorded node.".to_string());
    }
    sequence.states.push(off);
    sequence.states.push(on);
    baseline.layers = current;
    baseline.collision = map.collision.clone();
    Ok(changed)
}

/// Put the map back into the state it had when recording started (the sequence off state).
pub fn finish_recording(map: &mut Sas1Map, baseline: RecordingBaseline) {
    if baseline.start_collision.len() == map.collision.len() {
        map.layers = baseline.start_layers;
        map.entities = baseline.start_entities;
        map.collision = baseline.start_collision;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapIssue {
    pub error: bool,
    pub message: String,
}

/// Checks that would crash or misbehave in game: sequence IDs past the layer, unpaired states,
/// seg flag layout and unknown entity monsters.
pub fn validate_map(
    game: Game,
    map: &Sas1Map,
    sheets: Option<&TextureSheetCatalog>,
    monsters: &HashSet<String>,
) -> Vec<MapIssue> {
    let mut issues = Vec::new();
    for sequence in &map.sequences {
        if sequence.states.len() % 2 != 0 {
            issues.push(MapIssue {
                error: true,
                message: format!(
                    "Sequence '{}' has an odd number of states; states play in off/on pairs.",
                    sequence.name
                ),
            });
        }
        for (state_index, state) in sequence.states.iter().enumerate() {
            for (layer, segs) in state.layers.iter().enumerate() {
                let Some(segs) = segs else { continue };
                let len = layer_len(map, layer) as i32;
                if let Some(seg) = segs.iter().find(|seg| seg.id >= len) {
                    issues.push(MapIssue {
                        error: true,
                        message: format!(
                            "Sequence '{}' state {} points at seg {} on layer {} which has {} segs.",
                            sequence.name, state_index, seg.id, layer, len
                        ),
                    });
                }
            }
            if state_index % 2 == 0
                && let Some(on) = sequence.states.get(state_index + 1)
            {
                let mismatch = state
                    .layers
                    .iter()
                    .zip(&on.layers)
                    .any(|(a, b)| a.as_ref().map(Vec::len) != b.as_ref().map(Vec::len));
                if mismatch {
                    issues.push(MapIssue {
                        error: true,
                        message: format!(
                            "Sequence '{}' node {} has different seg lists in its off and on states.",
                            sequence.name,
                            state_index / 2
                        ),
                    });
                }
            }
        }
    }
    if let Some(sheets) = sheets {
        for (layer, segs) in map.layers.iter().enumerate() {
            for (index, seg) in segs.iter().enumerate() {
                match flag_pairs(game, sheets, &seg.texture, seg.idx) {
                    Ok(needs) if needs != seg.flags.len() => issues.push(MapIssue {
                        error: true,
                        message: format!(
                            "Layer {layer} seg {index} ({} cell {}) has the wrong flag layout; selecting it fixes the layout.",
                            seg.texture, seg.idx
                        ),
                    }),
                    Err(error) => issues.push(MapIssue {
                        error: true,
                        message: format!("Layer {layer} seg {index}: {error}"),
                    }),
                    _ => {}
                }
            }
        }
    }
    if let Some(sheets) = sheets {
        let mut missing: BTreeMap<(&str, i32), usize> = BTreeMap::new();
        for seg in map.layers.iter().flatten() {
            let cell = usize::try_from(seg.idx)
                .ok()
                .and_then(|idx| sheets.get(&seg.texture)?.cells.get(idx)?.as_ref());
            if cell.is_none() {
                *missing.entry((&seg.texture, seg.idx)).or_default() += 1;
            }
        }
        if !missing.is_empty() {
            let mut names: Vec<String> = missing
                .iter()
                .take(MISSING_SPRITES_LISTED)
                .map(|((sheet, idx), count)| format!("{sheet} {idx} ({count}x)"))
                .collect();
            if missing.len() > MISSING_SPRITES_LISTED {
                names.push(format!("{} more", missing.len() - MISSING_SPRITES_LISTED));
            }
            issues.push(MapIssue {
                error: false,
                message: format!(
                    "The map uses sprites that don't exist, which can crash the game: {}",
                    names.join(", ")
                ),
            });
        }
    }
    if !monsters.is_empty() {
        let unknown: Vec<&str> = map
            .entities
            .iter()
            .filter(|entity| !monsters.contains(&entity.texture))
            .map(|entity| entity.texture.as_str())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if !unknown.is_empty() {
            let mut names = unknown;
            names.sort();
            issues.push(MapIssue {
                error: false,
                message: format!(
                    "Entities use monster names missing from the catalog (the game falls back to entry 0): {}",
                    names.join(", ")
                ),
            });
        }
    }
    issues
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapTool {
    #[default]
    Select,
    Collision,
    Area,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapOverlay {
    None,
    #[default]
    Collision,
    Area,
}

pub struct MapEditor {
    pub map: Option<Sas1Map>,
    pub file: Option<MapFile>,
    pub dirty: bool,
    pub status: String,
    pub center: Vec2,
    pub zoom: f32,
    pub parallax: bool,
    pub layer_visible: [bool; LAYER_COUNT],
    pub dim_other_layers: bool,
    /// Show the inside layers in front instead of the outside ones.
    pub underground: bool,
    pub dim_other_view: bool,
    pub overlay: MapOverlay,
    pub overlay_alpha: f32,
    pub tool: MapTool,
    pub selected_layer: usize,
    pub selected: Option<usize>,
    pub brush_value: u8,
    pub brush_radius: i32,
    pub rect_mode: bool,
    pub rect_start: Option<(i32, i32)>,
    pub palette_sheet: String,
    pub palette_cell: Option<i32>,
    pub palette_search: String,
    pub monster_search: String,
    pub entity_monster: String,
    pub history: MapHistory,
    pub collision_tex: Option<TextureHandle>,
    pub area_tex: Option<TextureHandle>,
    pub overlay_dirty: bool,
    /// Painted cell bounds waiting for a partial overlay texture update: (area, x0, y0, x1, y1).
    pub pending_overlay: Vec<(bool, (i32, i32, i32, i32))>,
    pub dragging: bool,
    /// Move, resize or rotate drag of the object at (layer, index).
    pub handles: Handles<((usize, usize), Placement)>,
    /// Object (layer, index) below the pressed one, selected when the press ends as a click instead of a drag.
    pub click_next: Option<(usize, usize)>,
    pub selected_sequence: Option<usize>,
    pub recording: Option<(usize, RecordingBaseline)>,
    pub new_size: (i32, i32),
    pub import_path: String,
    pub frame_requested: bool,
    pub issues: Vec<MapIssue>,
    pub issues_revision: u64,
    pub revision: u64,
    /// Sheets whose image failed to load, so the canvas does not retry them every frame.
    pub missing_textures: HashSet<String>,
    /// Pass the tab was last drawn in.
    last_pass: u64,
}

/// Every edit of every map gets its own number, so counts kept for one map never pass for another.
pub(crate) fn next_revision() -> u64 {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Default for MapEditor {
    fn default() -> Self {
        Self {
            map: None,
            file: None,
            dirty: false,
            status: String::new(),
            center: Vec2::ZERO,
            zoom: 0.25,
            parallax: false,
            layer_visible: [true; LAYER_COUNT],
            dim_other_layers: true,
            underground: false,
            dim_other_view: true,
            overlay: MapOverlay::Collision,
            overlay_alpha: 0.35,
            tool: MapTool::Select,
            selected_layer: 7,
            selected: None,
            brush_value: 1,
            brush_radius: 0,
            rect_mode: false,
            rect_start: None,
            palette_sheet: String::new(),
            palette_cell: None,
            palette_search: String::new(),
            monster_search: String::new(),
            entity_monster: String::new(),
            history: MapHistory::default(),
            collision_tex: None,
            area_tex: None,
            overlay_dirty: true,
            pending_overlay: Vec::new(),
            dragging: false,
            handles: Handles::default(),
            click_next: None,
            selected_sequence: None,
            recording: None,
            new_size: (200, 200),
            import_path: String::new(),
            frame_requested: true,
            issues: Vec::new(),
            issues_revision: u64::MAX,
            revision: next_revision(),
            missing_textures: HashSet::new(),
            last_pass: 0,
        }
    }
}

impl MapEditor {
    pub fn game(&self) -> Game {
        self.file.as_ref().map_or(Game::Sas1, MapFile::game)
    }

    /// Whether the tab was just opened. Sprites may have changed elsewhere, so the map is checked again.
    pub fn opened(&mut self, ctx: &eframe::egui::Context) -> bool {
        let pass = ctx.cumulative_pass_nr();
        let opened = self.last_pass == 0 || self.last_pass + 1 < pass;
        self.last_pass = pass;
        if opened {
            self.issues_revision = u64::MAX;
            self.missing_textures.clear();
        }
        opened
    }

    /// Mark the map changed after an edit.
    pub fn touch(&mut self) {
        self.dirty = true;
        self.revision = next_revision();
    }

    /// Replace the map (load, import or new) and reset per-map state.
    pub fn set_map(&mut self, map: Sas1Map, status: String) {
        self.handles.clear();
        self.center = Vec2::new(
            map.x_units as f32 * CELL_WIDTH * 0.5,
            map.y_units as f32 * cell_height(self.game()) * 0.5,
        );
        self.new_size = (map.x_units, map.y_units);
        self.map = Some(map);
        self.history.clear();
        self.selected = None;
        self.selected_sequence = None;
        self.recording = None;
        self.rect_start = None;
        self.collision_tex = None;
        self.area_tex = None;
        self.overlay_dirty = true;
        self.frame_requested = true;
        self.status = status;
        self.revision = next_revision();
    }

    /// Load the working override when present, otherwise the game map.
    pub fn load(&mut self, file: MapFile, sheets: &TextureSheetCatalog) {
        self.dirty = false;
        let working = file.working_path();
        let game = file.game_path();
        self.file = Some(file);
        let (path, label) = if working.exists() {
            (working, "working override")
        } else {
            (game, "game file")
        };
        match read_map_file(self.game(), &path, sheets) {
            Ok(map) => self.set_map(map, format!("Loaded {} ({label})", path.display())),
            Err(error) => {
                self.map = None;
                self.status = format!("Failed to load {}: {error}", path.display());
            }
        }
    }

    /// Write the edited map into the preset working folder.
    pub fn flush_to_working(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        let (Some(map), Some(file)) = (self.map.as_ref(), self.file.as_ref()) else {
            return Ok(());
        };
        let errors: Vec<&str> = self
            .issues
            .iter()
            .filter(|issue| issue.error)
            .map(|issue| issue.message.as_str())
            .collect();
        if !errors.is_empty() && self.issues_revision == self.revision {
            return Err(format!(
                "Fix the map errors before saving: {}",
                errors.join(" ")
            ));
        }
        let bytes = match file.game() {
            Game::Sas1 => map.to_bytes().map_err(|error| error.to_string())?,
            Game::Sas2 => crate::map_editor_sas2::write_map(map)?,
        };
        let path = file.working_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        self.dirty = false;
        self.status = format!("Saved working override {}", path.display());
        Ok(())
    }

    /// Delete the working override so the next load and preset save use the game map.
    pub fn revert_to_game(&mut self, sheets: &TextureSheetCatalog) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let working = file.working_path();
        if working.exists()
            && let Err(error) = fs::remove_file(&working)
        {
            self.status = format!("Failed to remove {}: {error}", working.display());
            return;
        }
        self.load(file, sheets);
        self.status = "Reverted to the game map; save the preset to store the change.".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(x: f32) -> MapSeg {
        MapSeg {
            loc_x: x,
            scale_x: 1.0,
            scale_y: 1.0,
            texture: "t".into(),
            ..Default::default()
        }
    }

    fn sample() -> Sas1Map {
        let mut map = Sas1Map::new_blank(4, 3);
        map.layers[7] = vec![seg(0.0), seg(1.0), seg(2.0), seg(3.0)];
        let ids = |ids: &[i32]| {
            ids.iter()
                .map(|id| SequenceSeg {
                    id: *id,
                    ..Default::default()
                })
                .collect::<Vec<_>>()
        };
        let mut state = SequenceState {
            layers: vec![None; LAYER_COUNT],
            ..Default::default()
        };
        state.layers[7] = Some(ids(&[1, 3]));
        map.sequences.push(MapSequence {
            name: "door".into(),
            states: vec![state.clone(), state],
            script: Vec::new(),
        });
        map
    }

    fn seq_ids(map: &Sas1Map) -> Vec<i32> {
        map.sequences[0].states[0].layers[7]
            .as_ref()
            .unwrap()
            .iter()
            .map(|seg| seg.id)
            .collect()
    }

    #[test]
    fn delete_and_move_remap_sequence_ids() {
        let mut map = sample();
        assert!(delete_object(&mut map, 7, 1));
        assert_eq!(seq_ids(&map), vec![2]);
        assert_eq!(map.layers[7].len(), 3);
        let mut map = sample();
        assert!(move_object(&mut map, 7, 3, 0));
        assert_eq!(seq_ids(&map), vec![2, 0]);
        assert_eq!(map.layers[7][0].loc_x, 3.0);
        let mut map = sample();
        assert!(move_object(&mut map, 7, 0, 3));
        assert_eq!(seq_ids(&map), vec![0, 2]);
        assert!(!move_object(&mut map, 7, 0, 9));
        assert_eq!(duplicate_object(&mut map, 7, 0), Some(4));
    }

    #[test]
    fn paint_and_fill_clip_and_report_changes() {
        let mut map = sample();
        assert_eq!(paint_cells(&mut map, false, 0, 0, 1, 1), Some((0, 0, 1, 1)));
        assert_eq!(map.collision[0], 1);
        assert_eq!(map.collision[3 + 1], 1);
        assert_eq!(paint_cells(&mut map, false, 0, 0, 1, 1), None);
        assert_eq!(
            fill_rect(&mut map, true, 3, 2, 10, 10, 5),
            Some((3, 2, 3, 2))
        );
        assert_eq!(map.area[3 * 3 + 2], 5);
        assert_eq!(fill_rect(&mut map, true, 9, 9, 10, 10, 5), None);
    }

    #[test]
    fn history_groups_open_edits_and_restores_parts() {
        let mut map = sample();
        let mut history = MapHistory::default();
        history.checkpoint(&map, EditKind::Objects);
        map.layers[7][0].loc_x = 50.0;
        history.checkpoint(&map, EditKind::Grids);
        map.collision[0] = 9;
        history.end_edit();
        history.checkpoint(&map, EditKind::Grids);
        map.collision[1] = 4;
        history.end_edit();
        assert!(history.undo(&mut map));
        assert_eq!(map.collision[1], 0);
        assert_eq!(map.collision[0], 9);
        assert!(history.undo(&mut map));
        assert_eq!(map.layers[7][0].loc_x, 0.0);
        assert_eq!(map.collision[0], 0);
        assert!(!history.undo(&mut map));
        assert!(history.redo(&mut map));
        assert_eq!(map.layers[7][0].loc_x, 50.0);
        assert_eq!(map.collision[0], 9);
    }

    #[test]
    fn recording_builds_state_pairs_and_restores_off_state() {
        let mut map = sample();
        map.sequences.clear();
        let mut sequence = MapSequence {
            name: "gate".into(),
            ..Default::default()
        };
        let mut baseline = begin_recording(&map);
        assert!(record_node(&map, &mut sequence, &mut baseline).is_err());
        map.layers[7][2].loc_y = 100.0;
        map.collision[4] = 1;
        assert_eq!(record_node(&map, &mut sequence, &mut baseline).unwrap(), 2);
        assert_eq!(sequence.states.len(), 2);
        let off = sequence.states[0].layers[7].as_ref().unwrap();
        let on = sequence.states[1].layers[7].as_ref().unwrap();
        assert_eq!((off[0].id, off[0].loc_y), (2, 0.0));
        assert_eq!((on[0].id, on[0].loc_y), (2, 100.0));
        assert_eq!((sequence.states[1].col_x, sequence.states[1].col_y), (1, 1));
        assert_eq!(sequence.states[0].col, vec![0]);
        assert_eq!(sequence.states[1].col, vec![1]);
        map.sequences.push(sequence);
        assert!(validate_map(Game::Sas1, &map, None, &HashSet::new()).is_empty());
        finish_recording(&mut map, baseline);
        assert_eq!(map.layers[7][2].loc_y, 0.0);
        assert_eq!(map.collision[4], 0);
    }

    #[test]
    fn validation_reports_bad_ids_odd_states_and_unknown_monsters() {
        let mut map = sample();
        map.layers[7].truncate(2);
        map.sequences[0].states.pop();
        map.entities.push(MapEntity {
            texture: "ghost".into(),
            ..Default::default()
        });
        let monsters: HashSet<String> = ["knight".to_string()].into_iter().collect();
        let issues = validate_map(Game::Sas1, &map, None, &monsters);
        assert!(
            issues
                .iter()
                .any(|i| i.error && i.message.contains("odd number"))
        );
        assert!(
            issues
                .iter()
                .any(|i| i.error && i.message.contains("seg 3"))
        );
        assert!(
            issues
                .iter()
                .any(|i| !i.error && i.message.contains("ghost"))
        );
    }

    #[test]
    fn the_shown_view_is_drawn_last() {
        let outside = draw_order(false);
        assert_eq!((outside[0], outside[7], outside[8], outside[18]), (11, 18, 0, 10));
        assert_eq!(draw_order(true), (0..ENTITY_LAYER).collect::<Vec<_>>());
        assert!(!is_underground(ENTITY_LAYER));
    }

    #[test]
    fn working_and_game_paths_use_the_variant_folder() {
        let file = |classic| MapFile::Sas1 {
            root: "g".into(),
            classic,
        };
        assert!(file(true).game_path().ends_with("map/data/classic/fortress.zax"));
        assert!(file(false).working_path().ends_with("map/data/enhanced/fortress.zax"));
        let sas2 = MapFile::Sas2 {
            root: "g".into(),
            name: "camp.zax".into(),
        };
        assert_eq!(sas2.game_path(), Path::new("g/Map/data/camp.zax"));
        assert!(sas2.working_path().ends_with("Map/data/camp.zax"));
        assert_eq!((cell_height(Game::Sas2), layer_depth(Game::Sas2, 0)), (48.0, 30.0));
        assert_eq!(collision_name(Game::Sas2, 23), "COL_ETHER_VENT");
        assert!((parallax_scale(1.0) - 1.0).abs() < 1e-6);
        assert!(parallax_scale(20.0) < parallax_scale(0.0));
        assert_eq!(collision_name(Game::Sas1, 1), "COL_FULL");
        assert_eq!(collision_name(Game::Sas1, 95), "code 95");
    }
}
