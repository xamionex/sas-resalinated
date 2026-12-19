//! Salt and Sacrifice skill tree template. It edits the open skill tree and items, which are then saved in a preset like any other edit.

use sas_parser::loot_catalog::{LootCatalog, LootFieldValue};
use sas_parser::skilltree::{SkillNode, SkillTreeCatalog};

const HIGHEST_KEPT_RANK: i32 = 3;

/// Stat a class node adds its cost to, following `PlayerStats.UpdateStats`.
fn class_stat_type(node_type: i32) -> Option<i32> {
    Some(match node_type {
        9 | 20 | 23 | 29 => 0,
        12 | 13 | 15 | 19 => 1,
        11 | 16 => 2,
        10 | 22 | 30 => 3,
        18 | 25 | 26 => 4,
        17 | 27 => 5,
        14 | 28 => 6,
        21 => 7,
        24 | 31 => 8,
        _ => return None,
    })
}

/// Id of the class rank requirement field of an item type.
fn requirement_field(item_type: i32) -> Option<i32> {
    match item_type {
        0 => Some(16),
        1 => Some(23),
        2 => Some(20),
        7 => Some(2),
        _ => None,
    }
}

/// Turn the class 4 and 5 nodes into stat nodes and make item requirements 1 to 5 into 1, 1, 2, 2, 3.
/// Each converted node gives the same stat points as before and keeps its slot, cost and parents, so existing saves load unchanged.
pub fn three_class_ranks(tree: &mut SkillTreeCatalog, loot: &mut LootCatalog) -> Result<usize, String> {
    let count = convert_class_nodes(tree, HIGHEST_KEPT_RANK)?;
    if count == 0 {
        return Err("The skill tree has no class 4 or 5 nodes. The template may already be applied.".into());
    }
    set_requirements(loot, |rank| (rank + 1) / 2);
    Ok(count)
}

/// Turn every class node into a stat node in place and remove the class rank requirements of items.
/// Starting classes keep their nodes, which now give stat points.
pub fn stats_only(tree: &mut SkillTreeCatalog, loot: &mut LootCatalog) -> Result<usize, String> {
    let count = convert_class_nodes(tree, i32::MIN)?;
    if count == 0 {
        return Err("The skill tree has no class nodes. The template may already be applied.".into());
    }
    set_requirements(loot, |_| 0);
    Ok(count)
}

/// Convert the class nodes above `keep_rank`. Nothing changes when a needed stat node is missing.
fn convert_class_nodes(tree: &mut SkillTreeCatalog, keep_rank: i32) -> Result<usize, String> {
    let stats: Vec<Option<SkillNode>> = (0..=8)
        .map(|stat| tree.nodes.iter().find(|node| node.node_type == stat).cloned())
        .collect();
    let mut changes = Vec::new();
    for (index, node) in tree.nodes.iter().enumerate() {
        let Some(stat) = class_stat_type(node.node_type) else {
            continue;
        };
        if node.value <= keep_rank {
            continue;
        }
        let source = stats[stat as usize]
            .as_ref()
            .ok_or_else(|| format!("The skill tree has no stat node of type {stat}"))?;
        let mut converted = node.clone();
        converted.node_type = stat;
        converted.value = node.cost.max(1);
        converted.titles = source.titles.clone();
        converted.descriptions = source.descriptions.clone();
        converted.base_descriptions = source.base_descriptions.clone();
        changes.push((index, converted));
    }
    let count = changes.len();
    for (index, node) in changes {
        tree.nodes[index] = node;
    }
    Ok(count)
}

fn set_requirements(loot: &mut LootCatalog, new_rank: impl Fn(i32) -> i32) {
    for item in &mut loot.loot_defs {
        let Some(id) = requirement_field(item.type_) else {
            continue;
        };
        if let Some(field) = item.fields.iter_mut().find(|field| field.id == id)
            && let LootFieldValue::Int(rank) = &mut field.value
            && *rank > 0
        {
            *rank = new_rank(*rank);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::loot_catalog::{LootDef, LootField};

    fn node(id: usize, node_type: i32, value: i32) -> SkillNode {
        SkillNode {
            id,
            node_type,
            value,
            cost: 1,
            titles: vec![format!("type {node_type}")],
            ..Default::default()
        }
    }

    #[test]
    fn high_class_ranks_become_stat_nodes_and_requirements_drop() {
        let mut tree = SkillTreeCatalog {
            nodes: vec![node(0, 0, 1), node(1, 9, 3), node(2, 9, 5)],
            imgs: Vec::new(),
            trailing: Vec::new(),
        };
        let mut loot = LootCatalog {
            loot_defs: vec![LootDef {
                id: 0,
                name: "sword".into(),
                title: Vec::new(),
                description: Vec::new(),
                type_: 1,
                sub_type: 0,
                cost: 0.0,
                img: 0,
                alt_img: 0,
                texture: String::new(),
                fields: vec![LootField {
                    id: 23,
                    data_type: 1,
                    value: LootFieldValue::Int(5),
                }],
                flags: Vec::new(),
                token_loot: String::new(),
                token_cost: 0,
            }],
            by_name: Default::default(),
            black_starstone_index: None,
            gray_starstone_index: None,
        };

        assert_eq!(three_class_ranks(&mut tree, &mut loot), Ok(1));
        assert_eq!((tree.nodes[1].node_type, tree.nodes[2].node_type, tree.nodes[2].value), (9, 0, 1));
        assert_eq!(tree.nodes[2].titles, tree.nodes[0].titles);
        assert!(matches!(loot.loot_defs[0].fields[0].value, LootFieldValue::Int(3)));
        assert!(three_class_ranks(&mut tree, &mut loot).is_err());

        assert_eq!(stats_only(&mut tree, &mut loot), Ok(1));
        assert_eq!((tree.nodes.len(), tree.nodes[1].node_type), (3, 0));
        assert!(matches!(loot.loot_defs[0].fields[0].value, LootFieldValue::Int(0)));
        assert!(stats_only(&mut tree, &mut loot).is_err());
    }
}
