//! Monsters, dialog, maps and textures of a mod.

use super::baseline::{Baseline, Row, same, squash};
use super::canonical::{number, text};
use super::loot::{lines, scaled};
use super::{ImportSummary, ImportedPreset};
use crate::spell_assets::{TextureEntry, TextureListFile};
use image::RgbaImage;
use sas_parser::sas1::catalog::{
    LOOT_LANGUAGES, MONSTER_DROPS, MonsterCatalog, MonsterDef, MonsterDrop,
};
use sas_parser::sas1::dialog::{
    DIALOG_LANGUAGES, DIALOG_OPTION_SLOTS, DialogCatalog, DialogNode, DialogOption, NpcDialog,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MONSTERS: &str = "monsters/monsters.sjson";
const DIALOG: &str = "dialog/dialog.sjson";
/// The first merchant, where weapon packs put their stock.
const NOMAD: (&str, &str) = ("nomad", "shop");

/// Monster fields whose names differ from the snake case form of Desalinated's.
fn monster_field(key: &str) -> String {
    match key {
        "type" => return "monster_type".into(),
        "bluntDef" => return "defense".into(),
        "slashDef" => return "bladed_def".into(),
        _ => {}
    }
    let mut out = String::new();
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Apply the fields of a monster row that differ from `base` to the game's monster.
fn monster(row: &Row, base: Option<&Row>, native: &MonsterDef) -> Result<MonsterDef, String> {
    let mut def = serde_json::to_value(native).map_err(|error| error.to_string())?;
    for (key, value) in row {
        if matches!(key.as_str(), "name" | "title" | "desc" | "monsterDrop") {
            continue;
        }
        let base = base.and_then(|base| base.get(key));
        if base.is_some_and(|base| same(value, base)) {
            continue;
        }
        let Some(slot) = def.get_mut(monster_field(key)) else {
            continue;
        };
        *slot = match &*slot {
            Value::String(_) => text(value).into(),
            Value::Bool(_) => {
                (value.as_bool() == Some(true) || value.as_str() == Some("true")).into()
            }
            old => {
                let Some(new) = number(value) else { continue };
                if old.is_f64() {
                    let old = old.as_f64().unwrap_or(0.0) as f32;
                    scaled(old, new, base.and_then(number), new).into()
                } else {
                    (new as i32).into()
                }
            }
        };
    }
    let mut def: MonsterDef = serde_json::from_value(def).map_err(|error| error.to_string())?;
    def.title = lines(row, base, "title", &native.title);
    def.desc = lines(row, base, "desc", &native.desc);
    if let Some(drops) = row.get("monsterDrop")
        && !base
            .and_then(|base| base.get("monsterDrop"))
            .is_some_and(|base| same(drops, base))
    {
        for (slot, drop) in def
            .drops
            .iter_mut()
            .zip(drops.as_array().into_iter().flatten())
        {
            *slot = MonsterDrop {
                drop_rate: number(&drop["dropRate"]).unwrap_or(0.0) as f32,
                drop_loot: text(&drop["dropLoot"]).to_string(),
                drop_count: number(&drop["dropCount"]).unwrap_or(0.0) as i32,
            };
        }
    }
    Ok(def)
}

/// The game's monsters with the mod's changes, or None when the mod changes none.
pub fn monsters(
    rows: &[Value],
    game: &MonsterCatalog,
    summary: &mut ImportSummary,
) -> Option<MonsterCatalog> {
    let mut catalog = game.clone();
    let (mut changed, mut added) = (0, 0);
    for row in rows.iter().filter_map(Value::as_object) {
        let name = row.get("name").map(text).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let position = catalog
            .monsters
            .iter()
            .position(|monster| monster.name == name);
        let base = Baseline::get().row(MONSTERS, name);
        let new = || MonsterDef {
            name: name.to_string(),
            title: vec![String::new(); LOOT_LANGUAGES],
            desc: vec![String::new(); LOOT_LANGUAGES],
            drops: vec![MonsterDrop::default(); MONSTER_DROPS],
            ..Default::default()
        };
        let native = position
            .map(|index| catalog.monsters[index].clone())
            .unwrap_or_else(new);
        match monster(row, position.and(base), &native) {
            Ok(def) if def == native => {}
            Ok(def) => match position {
                Some(index) => {
                    catalog.monsters[index] = def;
                    changed += 1;
                }
                None => {
                    catalog.monsters.push(def);
                    added += 1;
                }
            },
            Err(error) => summary.warning(format!("Monster {name}: {error}")),
        }
    }
    summary.mapped("monsters changed", changed);
    summary.mapped("monsters added", added);
    (changed + added > 0).then_some(catalog)
}

/// Raw game files from another version of the game lack translations or break lines differently. Keep the game's text there.
pub fn keep_translations(new: &mut [String], own: &[String]) {
    let plain = |text: &str| {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    };
    for (new, own) in new.iter_mut().zip(own) {
        if !own.is_empty() && (new.contains("[u2]") || new.is_empty() || plain(new) == plain(own)) {
            new.clone_from(own);
        }
    }
}

fn script(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| text(line).to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

fn dialog_node(row: &Row, base: Option<&Row>, native: DialogNode) -> DialogNode {
    let mut node = native;
    let changed = |key: &str| {
        let value = row.get(key)?;
        let same = base.and_then(|base| base.get(key)).is_some_and(|base| {
            let squashed = squash(&Value::Object(
                [(key.to_string(), value.clone())].into_iter().collect(),
            ));
            same(&squashed[key], base)
        });
        (!same).then_some(value)
    };
    if let Some(languages) = changed("text").and_then(Value::as_array) {
        let page = |language: &Value| {
            let lines = language["text"].as_array().into_iter().flatten();
            lines
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let english = languages.first().map(page).unwrap_or_default();
        node.text = (0..DIALOG_LANGUAGES)
            .map(|index| match languages.get(index).map(page) {
                Some(page) if !page.is_empty() && !page.contains("[u2]") => page,
                // Desalinated marks missing translations with [u2].
                _ if node.text.first() == Some(&english) => {
                    node.text.get(index).cloned().unwrap_or_default()
                }
                _ => english.clone(),
            })
            .collect();
    }
    if let Some(options) = changed("option").and_then(Value::as_array) {
        let mut slots: Vec<DialogOption> = options
            .iter()
            .take(DIALOG_OPTION_SLOTS)
            .map(|option| {
                let label = |index: usize| option["text"][index].as_str().unwrap_or("");
                DialogOption {
                    text: (0..DIALOG_LANGUAGES)
                        .map(|index| {
                            let text = label(index);
                            if text.is_empty() || text.contains("[u2]") {
                                label(0)
                            } else {
                                text
                            }
                            .to_string()
                        })
                        .collect(),
                    action: text(&option["action"]).to_string(),
                    coop_action: text(&option["coopAction"]).to_string(),
                }
            })
            .collect();
        slots.resize_with(DIALOG_OPTION_SLOTS, || DialogOption {
            text: vec![String::new(); DIALOG_LANGUAGES],
            ..Default::default()
        });
        node.options = slots;
    }
    if changed("precheckFlagStr").is_some() || changed("precheckFlagGoto").is_some() {
        let part = |key: &str, index: usize| {
            row.get(key)
                .and_then(|list| list.get(index))
                .map(text)
                .unwrap_or("")
                .to_string()
        };
        node.prechecks = (0..4)
            .map(|index| {
                (
                    part("precheckFlagStr", index),
                    part("precheckFlagGoto", index),
                )
            })
            .collect();
    }
    if let Some(flag) = changed("postSetFlagStr") {
        node.post_set_flag = text(flag).to_string();
    }
    if let Some(goto) = changed("postGoto") {
        node.post_goto = text(goto).to_string();
    }
    if let Some(give) = changed("giveScript") {
        node.give_script = script(give);
        node.give_script_raw.clear();
    }
    if let Some(store) = changed("storeScript") {
        node.set_store_script(script(store));
    }
    node
}

/// The dialog nodes the mod changed, on top of the game's own dialog.
pub fn dialog(rows: &[Value], game: &DialogCatalog, summary: &mut ImportSummary) -> DialogCatalog {
    let mut delta = DialogCatalog::default();
    let mut count = 0;
    for npc in rows.iter().filter_map(Value::as_object) {
        let name = npc.get("name").map(text).unwrap_or("");
        let base = Baseline::get()
            .row(DIALOG, name)
            .and_then(|base| base.get("nodeList"));
        let native = game.find_npc(name);
        let mut nodes = Vec::new();
        for row in npc
            .get("nodeList")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(row) = row.as_object() else { continue };
            let node_name = row.get("name").map(text).unwrap_or("");
            let native =
                native.and_then(|npc| npc.nodes.iter().find(|node| node.name == node_name));
            let base = base
                .and_then(Value::as_array)
                .and_then(|nodes| nodes.iter().find(|node| node["name"] == node_name))
                .and_then(Value::as_object)
                .filter(|_| native.is_some());
            let before = native.cloned().unwrap_or_else(|| DialogNode {
                name: node_name.to_string(),
                text: vec![String::new(); DIALOG_LANGUAGES],
                ..Default::default()
            });
            let after = dialog_node(row, base, before.clone());
            if after != before || native.is_none() {
                nodes.push(after);
            }
        }
        if !nodes.is_empty() {
            count += nodes.len();
            delta.npcs.push(NpcDialog {
                name: name.to_string(),
                nodes,
            });
        }
    }
    summary.mapped("dialog pages changed", count);
    delta
}

/// Put items into the stock of the first merchant, above the entry that leaves the shop.
pub fn stock(
    items: &[String],
    game: &DialogCatalog,
    delta: &mut DialogCatalog,
) -> Result<(), String> {
    let (npc, node) = NOMAD;
    let find = |catalog: &DialogCatalog| {
        catalog
            .find_npc(npc)?
            .nodes
            .iter()
            .find(|entry| entry.name == node)
            .cloned()
    };
    let mut shop = find(delta)
        .or_else(|| find(game))
        .ok_or("The nomad's shop was not found in the dialog.")?;
    let mut lines = shop.store_script.clone();
    let end = lines
        .iter()
        .rposition(|line| !line.trim().is_empty() && !line.starts_with("return"))
        .map_or(0, |index| index + 1);
    let new: Vec<String> = items
        .iter()
        .filter(|item| !lines.contains(item))
        .cloned()
        .collect();
    lines.splice(end..end, new);
    shop.set_store_script(lines);
    let change = DialogCatalog {
        npcs: vec![NpcDialog {
            name: npc.into(),
            nodes: vec![shop],
        }],
    };
    sas_parser::sas1::dialog::merge_dialog(delta, &change);
    Ok(())
}

/// Every file below `root` with one of the extensions, in a stable order.
pub fn files_below(root: &Path, extension: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, extension: &str, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth > 0 {
                walk(&path, depth - 1, extension, out);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|found| found.eq_ignore_ascii_case(extension))
            {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, 8, extension, &mut out);
    out.sort();
    out
}

/// Colors in game textures are multiplied by their alpha. The loader does that again for a PNG, so undo it here.
fn straighten_alpha(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in 0..3 {
            pixel[channel] = ((u32::from(pixel[channel]) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}

fn png(path: &Path) -> Result<Vec<u8>, String> {
    let data = std::fs::read(path).map_err(|error| error.to_string())?;
    let mut image = sas_parser::xnb_loader::load_texture_from_xnb(&data)?;
    straighten_alpha(&mut image);
    let mut out = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(out.into_inner())
}

/// Custom textures named by the mod's texture lists, and its `.xnb` files as PNG.
/// A file without a list entry replaces the game texture of the same name.
pub fn textures(
    lists: &[Value],
    source: &Path,
    game_textures: &BTreeSet<String>,
    imported: &mut ImportedPreset,
) {
    let mut list = TextureListFile::default();
    let mut pictures: BTreeMap<String, PathBuf> = BTreeMap::new();
    for path in files_below(source, "xnb") {
        if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
            pictures.insert(stem.to_ascii_lowercase(), path.clone());
        }
    }
    for row in lists.iter().filter_map(Value::as_array).flatten() {
        let read = |keys: [&str; 2]| {
            keys.iter()
                .map(|key| text(&row[*key]))
                .find(|text| !text.is_empty())
                .unwrap_or("")
                .to_string()
        };
        let name = read(["filename", "fileName"]);
        let reference = read(["spriteReference", "cellReference"]);
        // 2.1 also lists every texture of the game.
        if name.is_empty()
            || reference.is_empty()
            || (name == reference && !pictures.contains_key(&name.to_ascii_lowercase()))
        {
            continue;
        }
        if !pictures.contains_key(&name.to_ascii_lowercase()) {
            imported.summary.skipped(
                "The mod lists these textures but does not include their files",
                &name,
            );
            continue;
        }
        if name != reference {
            list.textures.insert(
                name.clone(),
                TextureEntry {
                    file: name,
                    description: String::new(),
                    sprite_reference: reference,
                },
            );
        }
    }
    let mut count = 0;
    for (key, path) in &pictures {
        let listed = list
            .textures
            .keys()
            .find(|name| name.to_ascii_lowercase() == *key);
        let known = game_textures
            .iter()
            .find(|name| name.to_ascii_lowercase() == *key);
        let Some(name) = listed.or(known) else {
            if !game_textures.is_empty() {
                imported.summary.skipped(
                    "The game has no texture with this name and no texture list names it",
                    key,
                );
                continue;
            }
            continue;
        };
        match png(path) {
            Ok(bytes) => {
                imported
                    .files
                    .insert(format!("assets/textures/{name}.png"), bytes);
                count += 1;
            }
            Err(error) => imported
                .summary
                .warning(format!("{}: {error}", path.display())),
        }
    }
    imported.summary.mapped("textures", count);
    if !list.textures.is_empty()
        && let Ok(bytes) = serde_json::to_vec_pretty(&list)
    {
        imported
            .files
            .insert(crate::spell_assets::TEXTURE_LIST_FILE.into(), bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn changes_only_what_the_mod_changed() {
        let native = MonsterDef {
            name: "zombie".into(),
            hp: 200.0,
            attack: 3.0,
            ..Default::default()
        };
        let base = json!({"name": "zombie", "hp": 100.0, "attack": 1.0, "salt": 5});
        let row = json!({"name": "zombie", "hp": 150.0, "attack": 1.0, "salt": 9});
        let def = monster(row.as_object().unwrap(), base.as_object(), &native).unwrap();
        assert_eq!((def.hp, def.attack, def.salt), (300.0, 3.0, 9));
    }

    #[test]
    fn stock_goes_above_the_way_out() {
        let node = |lines: &[&str]| DialogNode {
            name: "shop".into(),
            store_script: lines.iter().map(|line| line.to_string()).collect(),
            ..Default::default()
        };
        let game = DialogCatalog {
            npcs: vec![NpcDialog {
                name: "nomad".into(),
                nodes: vec![node(&["bolt", "returnlevel menu", ""])],
            }],
        };
        let mut delta = DialogCatalog::default();
        stock(&["sword_new".into()], &game, &mut delta).unwrap();
        stock(&["sword_other".into()], &game, &mut delta).unwrap();
        assert_eq!(
            delta.npcs[0].nodes[0].store_script,
            ["bolt", "sword_new", "sword_other", "returnlevel menu", ""]
        );
    }

    #[test]
    fn alpha_is_undone() {
        let mut image = RgbaImage::from_pixel(1, 1, image::Rgba([64, 0, 128, 128]));
        straighten_alpha(&mut image);
        assert_eq!(image.get_pixel(0, 0).0, [128, 0, 255, 128]);
    }
}
