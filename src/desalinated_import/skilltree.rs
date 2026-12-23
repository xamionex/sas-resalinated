//! Skill tree of a mod, as changes to the game's own tree.

use super::baseline::{Baseline, Row, same};
use super::canonical::{affix_name, formula};
use super::canonical::{number, text};
use super::loot::lines;
use super::{GameData, ImportedPreset, i32_of, read_sjson};
use sas_parser::sas1::skilltree::{
    NODE_TYPE_COUNT, NODE_TYPE_NAMES, SkillImg, SkillNode, SkillTreeCatalog,
};
use sas_parser::sas1::skilltree_ext::{SkillAffixExt, SkillNodeExt, SkillTreeExtFile};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const TREE: &str = "skilltree/skilltree.sjson";

fn letters(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

fn node_type(value: &Value) -> Option<i32> {
    if let Some(number) = value.as_f64() {
        return Some(number as i32);
    }
    let wanted = letters(value.as_str()?);
    NODE_TYPE_NAMES[..NODE_TYPE_COUNT]
        .iter()
        .position(|name| letters(name) == wanted)
        .map(|index| index as i32)
}

fn pair(text: &str) -> (f32, f32) {
    let mut parts = text
        .split(',')
        .map(|part| part.trim().parse().unwrap_or(0.0));
    (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0))
}

/// Rename the fields of a 2.1 node to those of 3.0.
fn renamed(row: &Row) -> Row {
    const NAMES: [(&str, &str); 8] = [
        ("baseDesc", "skillDesc"),
        ("desc", "flavorDesc"),
        ("value", "statsPerLevel"),
        ("cost", "costPerLevel"),
        ("img", "imageID"),
        ("max", "maxLevel"),
        ("parent", "parents"),
        ("loc", "location"),
    ];
    row.iter()
        .map(|(key, value)| {
            let key = NAMES
                .iter()
                .find(|(old, _)| old == key)
                .map_or(key.as_str(), |(_, new)| new);
            (key.to_string(), value.clone())
        })
        .collect()
}

/// Everything about a node except its texts.
fn numbers(index: usize, row: &Row, ids: &BTreeMap<String, i32>, native: &SkillNode) -> SkillNode {
    let int = |key: &str, fallback: i32| {
        row.get(key)
            .and_then(number)
            .map_or(fallback, |value| value as i32)
    };
    let (loc_x, loc_y) = match row.get("location") {
        Some(Value::String(text)) => pair(text),
        Some(point) => {
            let axis = |key: &str| point.get(key).and_then(number).unwrap_or(0.0) as f32;
            (axis("X"), axis("Y"))
        }
        None => (native.loc_x, native.loc_y),
    };
    let parent = |slot: usize| match row.get("parents").and_then(|parents| parents.get(slot)) {
        Some(Value::String(name)) => ids.get(name).copied().unwrap_or(-1),
        Some(id) => number(id).map_or(-1, |id| id as i32),
        None => -1,
    };
    SkillNode {
        id: index,
        node_type: row
            .get("type")
            .and_then(node_type)
            .unwrap_or(native.node_type),
        value: int("statsPerLevel", native.value),
        cost: int("costPerLevel", native.cost),
        parents: [parent(0), parent(1)],
        loc_x,
        loc_y,
        img: int("imageID", native.img),
        ..native.clone()
    }
}

fn affixes(row: &Row) -> Vec<SkillAffixExt> {
    let read = |value: &Value| match value {
        Value::String(text) => text.clone(),
        value => value.to_string(),
    };
    row.get("skillAffix")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, affix)| !text(&affix["eid"]).is_empty())
        .map(|(index, affix)| SkillAffixExt {
            rank: index as i32 + 1,
            eid: affix_name(text(&affix["eid"])).to_string(),
            value: formula(&read(&affix["value"])),
            duration: formula(&read(&affix["duration"])),
            property: read(&affix["property"]),
        })
        .collect()
}

fn images(root: &Path, imported: &mut ImportedPreset) -> Vec<SkillImg> {
    let Some(Value::Array(rows)) = read_sjson(root, "skilltree/imgs.sjson", &mut imported.summary)
    else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(Value::as_object)
        .map(|row| {
            let read =
                |key: &str, fallback| row.get(key).and_then(Value::as_str).map_or(fallback, pair);
            let (loc_x, loc_y) = read("loc", (0.0, 0.0));
            let (scale_x, scale_y) = read("scale", (1.0, 1.0));
            SkillImg {
                img: i32_of(row.get("img"), 0),
                loc_x,
                loc_y,
                rotation: row.get("rotation").and_then(number).unwrap_or(0.0) as f32,
                scale_x,
                scale_y,
            }
        })
        .collect()
}

/// Import the tree and return the node index of every name, which starting classes refer to.
pub fn skill_tree(
    root: &Path,
    game: &GameData,
    imported: &mut ImportedPreset,
) -> BTreeMap<String, i32> {
    let Some(Value::Array(rows)) = read_sjson(root, TREE, &mut imported.summary) else {
        return BTreeMap::new();
    };
    let rows: Vec<Row> = rows
        .iter()
        .filter_map(Value::as_object)
        .map(renamed)
        .collect();
    let names = |rows: &mut dyn Iterator<Item = &Row>| -> BTreeMap<String, i32> {
        rows.enumerate()
            .filter_map(|(index, row)| Some((row.get("name")?.as_str()?.to_string(), index as i32)))
            .collect()
    };
    let ids = names(&mut rows.iter());
    let base: Vec<&Row> = Baseline::get()
        .file(TREE)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect();
    let base_ids = names(&mut base.iter().copied());
    // Nodes are matched by position, which only works while the mod and the game have the same tree.
    let native = game
        .skill_tree
        .as_ref()
        .filter(|tree| tree.nodes.len() == base.len());

    let mut ext = SkillTreeExtFile::default();
    let mut catalog = SkillTreeCatalog::default();
    let mut changed = 0;
    for (index, row) in rows.iter().enumerate() {
        let name = row.get("name").map(text).unwrap_or("").to_string();
        let blank = SkillNode {
            id: index,
            name: name.clone(),
            titles: Vec::new(),
            descriptions: Vec::new(),
            base_descriptions: Vec::new(),
            node_type: 0,
            value: 1,
            cost: 1,
            parents: [-1, -1],
            loc_x: 0.0,
            loc_y: 0.0,
            img: -1,
        };
        let old = native.and_then(|tree| tree.nodes.get(index));
        let base = base.get(index).copied().filter(|_| old.is_some());
        let start = old.cloned().unwrap_or_else(|| blank.clone());
        let new = numbers(index, row, &ids, &blank);
        let was = base.map(|base| numbers(index, base, &base_ids, &blank));
        let mut node = start.clone();
        macro_rules! take {
            ($($field:ident),*) => { $(
                if was.as_ref().is_none_or(|was| was.$field != new.$field) { node.$field = new.$field; }
            )* };
        }
        take!(node_type, value, cost, parents, img);
        let far = |a: f32, b: f32| (a - b).abs() > 0.01;
        if was
            .as_ref()
            .is_none_or(|was| far(was.loc_x, new.loc_x) || far(was.loc_y, new.loc_y))
        {
            (node.loc_x, node.loc_y) = (new.loc_x, new.loc_y);
        }
        node.titles = lines(row, base, "title", &start.titles);
        node.descriptions = lines(row, base, "skillDesc", &start.descriptions);
        node.base_descriptions = lines(row, base, "flavorDesc", &start.base_descriptions);
        let differs = |key: &str| {
            row.get(key).is_some_and(|value| {
                !base
                    .and_then(|base| base.get(key))
                    .is_some_and(|base| same(value, base))
            })
        };
        let mut extra = SkillNodeExt::default();
        if differs("maxLevel") {
            let max = i32_of(row.get("maxLevel"), 0);
            extra.max_level = (max > 0 && max != node.max_unlock()).then_some(max);
        }
        if differs("skillAffix") {
            extra.affixes = affixes(row);
        }
        if !extra.is_empty() {
            ext.nodes.insert(node.name.clone(), extra);
        }
        changed += usize::from(old != Some(&node));
        catalog.nodes.push(node);
    }
    catalog.imgs = images(root, imported);
    let same_images = native.is_some_and(|tree| {
        catalog.imgs.is_empty()
            || tree.imgs.len() == catalog.imgs.len()
                && tree.imgs.iter().zip(&catalog.imgs).all(|(a, b)| {
                    a.img == b.img
                        && (a.loc_x - b.loc_x).abs() < 0.1
                        && (a.loc_y - b.loc_y).abs() < 0.1
                })
    });
    if same_images && let Some(tree) = native {
        catalog.imgs = tree.imgs.clone();
    }
    imported.summary.mapped("skill tree nodes changed", changed);
    if (changed > 0 || !same_images)
        && let Ok(bytes) = catalog.to_bytes()
    {
        imported.files.insert(
            format!("assets/skilltree/data/{}/skilltree.zsx", game.variant()),
            bytes,
        );
    }
    if !ext.is_empty()
        && let Ok(bytes) = ext.to_json_bytes()
    {
        imported
            .files
            .insert(crate::skilltree::SKILLTREE_EXT_FILE.into(), bytes);
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn old_nodes_read_like_new_ones() {
        let old = json!({"name": "a", "type": 2.0, "value": 1.0, "cost": 1.0, "parent": [0.0, -1.0], "img": 4.0, "loc": "302.5, -249.5"});
        let new = json!({"name": "a", "type": "MACE_CLASS", "statsPerLevel": 1.0, "costPerLevel": 1.0, "parents": ["b", "none"], "imageID": 4.0, "location": {"X": 302.5, "Y": -249.5}});
        let ids = BTreeMap::from([("b".to_string(), 0)]);
        let blank = SkillNode {
            id: 0,
            name: String::new(),
            titles: vec![],
            descriptions: vec![],
            base_descriptions: vec![],
            node_type: 0,
            value: 0,
            cost: 0,
            parents: [-1, -1],
            loc_x: 0.0,
            loc_y: 0.0,
            img: -1,
        };
        let old = numbers(1, &renamed(old.as_object().unwrap()), &ids, &blank);
        assert_eq!(old, numbers(1, new.as_object().unwrap(), &ids, &blank));
    }
}
