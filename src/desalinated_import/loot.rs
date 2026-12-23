//! Turns the loot rows of a Desalinated mod into the game's own items.
//!
//! An item starts as the game's version of it. Only the fields the mod changed are converted, so a mod keeps the numbers of the edition it is imported into.
//! What the game has no number for goes to `item_ext.json`, `spell_defs.json` or `rules/projectiles.json`, and what nothing can use is listed in the report.

use super::ImportSummary;
use super::baseline::{Baseline, Row, same, squash};
use super::canonical::{self, DAMAGE, STATS, is_caster, number, skill_rank, text};
use crate::projectile_rules::{BUILTINS, Builtin, Field, Icon, ProjectilesFile};
use crate::spells::{SpellDef, SpellDefsFile};
use sas_parser::sas1::catalog::{
    LootCatalog, LootCategory, LootDef, UpgradePath, upgrade_path_count, value_count,
};
use sas_parser::sidecars::{AffixDef, ItemExt, ItemExtFile};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const LANGUAGES: usize = 13;
const CONSUMABLE: usize = 4;
const MAGIC: usize = 5;
/// Desalinated's scaling numbers are the game's times this.
pub const SCALING: f64 = 1.25;
const FLINTLOCK: i32 = 14;
const FLINTLOCK_DAMAGE: f64 = 1.5;

/// Weapon types that need one more class rank to be held in one hand.
fn is_two_handed(weapon_type: i32) -> bool {
    matches!(weapon_type, 5 | 6 | 7 | 12 | 13 | 17)
}

/// Class skills a weapon type is checked against, as Desalinated spells them.
fn class_of(weapon_type: i32) -> &'static str {
    match weapon_type {
        1 | 6 | 17 | 18 | 20 => "sword",
        2 | 3 => "mace",
        7 | 12 => "greathammer",
        4 | 5 | 13 => "poleaxe",
        0 => "dagger",
        8 => "bow",
        9 | 14 => "crossbow",
        10 => "staff",
        11 | 19 | 21 => "whip",
        16 => "wand",
        _ => "",
    }
}

#[derive(Default)]
pub struct ImportedLoot {
    pub catalog: LootCatalog,
    pub item_ext: ItemExtFile,
    pub spells: SpellDefsFile,
    pub projectiles: ProjectilesFile,
}

/// One item: the mod's row, Desalinated's own row for it and the item being built.
struct Item<'a> {
    row: &'a Row,
    base: Option<&'a Row>,
    known: bool,
    def: LootDef,
    ext: ItemExt,
}

impl Item<'_> {
    fn base(&self, key: &str) -> Option<&Value> {
        self.base?.get(key)
    }

    /// The mod's value when the mod changed it, or always for a new item.
    fn changed(&self, key: &str) -> Option<&Value> {
        let value = self.row.get(key)?;
        match self.base(key) {
            Some(base) if same(value, base) => None,
            _ => Some(value),
        }
    }

    fn changed_number(&self, key: &str) -> Option<f64> {
        self.changed(key).and_then(number)
    }

    fn numbers(&self, key: &str) -> Vec<f64> {
        list(self.row.get(key))
    }

    /// Set a value slot from a number that may have a different scale in this edition.
    fn scale(&mut self, slot: usize, value: f64, base: Option<f64>, converted: f64) {
        self.def.values[slot] = scaled(self.def.values[slot], value, base, converted);
    }
}

fn list(value: Option<&Value>) -> Vec<f64> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|value| number(value).unwrap_or(0.0))
                .collect()
        })
        .unwrap_or_default()
}

/// The game's number moved by as much as the mod moved Desalinated's, or the converted number when there is nothing to compare.
pub fn scaled(native: f32, value: f64, base: Option<f64>, converted: f64) -> f32 {
    let result = match base {
        Some(base) if (base - value).abs() < 0.0005 => return native,
        Some(base) if base != 0.0 && native != 0.0 => f64::from(native) * value / base,
        _ => converted,
    };
    ((result * 1000.0).round() / 1000.0) as f32
}

/// Element flag of a weapon and the share of its damage the element makes up.
fn element(damage: &[f64]) -> (i32, f64) {
    let total: f64 = damage.iter().take(7).sum();
    let (slot, most) =
        damage
            .iter()
            .copied()
            .enumerate()
            .take(7)
            .skip(2)
            .fold(
                (0, 0.0),
                |best, now| if now.1 > best.1 { now } else { best },
            );
    if most <= 0.0 || total <= 0.0 {
        return (0, 0.0);
    }
    let flag = match DAMAGE[slot] {
        "fire" => 1,
        "lightning" => 2,
        "poison" => 3,
        "holy" => 5,
        _ => 6,
    };
    (flag, damage[2..7].iter().sum::<f64>() / total)
}

/// Weapon special for the share of blunt damage in the physical part.
fn physical_special(damage: &[f64]) -> i32 {
    let physical = damage[0] + damage[1];
    if physical <= 0.0 {
        return 0;
    }
    match damage[0] / physical {
        share if share > 0.9 => 11,
        share if share > 0.56 => 3,
        share if share < 0.1 => 12,
        share if share < 0.44 => 4,
        _ => 0,
    }
}

fn affix_list(value: &Value) -> Vec<AffixDef> {
    let part = |row: &Value, index: usize| row[index].as_str().unwrap_or("0").to_string();
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| AffixDef {
            eid: part(row, 0),
            value: part(row, 1),
            duration: part(row, 2),
            property: part(row, 3),
        })
        .collect()
}

/// Localized lines: the game's where the mod left them alone. Desalinated marks missing translations with `[u2]`.
pub fn lines(row: &Row, base: Option<&Row>, key: &str, native: &[String]) -> Vec<String> {
    let Some(new) = row.get(key).and_then(Value::as_array) else {
        return native.to_vec();
    };
    let squashed = squash(&json!({ key: new }));
    let base = base
        .and_then(|base| base.get(key))
        .and_then(Value::as_array);
    let english = new.first().and_then(Value::as_str).unwrap_or("");
    (0..LANGUAGES)
        .map(|index| {
            let hash = squashed[key].get(index);
            let untouched = hash.is_some() && hash == base.and_then(|base| base.get(index));
            match native.get(index) {
                Some(native) if untouched => native.clone(),
                _ => match new.get(index).and_then(Value::as_str) {
                    Some(line) if !line.trim().is_empty() && !line.contains("[u2]") => {
                        line.to_string()
                    }
                    _ => english.to_string(),
                },
            }
        })
        .collect()
}

pub struct LootImporter<'a> {
    classic: bool,
    game: &'a LootCatalog,
    summary: &'a mut ImportSummary,
    /// Damage of 2.1's missiles by name, which its spells and thrown items point to.
    missiles: BTreeMap<String, Value>,
    pub out: ImportedLoot,
}

impl<'a> LootImporter<'a> {
    pub fn new(
        game: Option<&'a LootCatalog>,
        classic: bool,
        missiles: BTreeMap<String, Value>,
        summary: &'a mut ImportSummary,
    ) -> Self {
        static NONE: LootCatalog = LootCatalog {
            categories: Vec::new(),
        };
        let game = game.unwrap_or(&NONE);
        let mut catalog = game.clone();
        catalog.categories.resize_with(8, LootCategory::default);
        Self {
            game,
            classic,
            summary,
            missiles,
            out: ImportedLoot {
                catalog,
                ..Default::default()
            },
        }
    }

    fn game_item(&self, category: usize, name: &str) -> Option<&'a LootDef> {
        self.game
            .categories
            .get(category)?
            .items
            .iter()
            .find(|item| item.name == name)
    }

    /// Import one file's rows.
    pub fn import(&mut self, category: usize, legacy: bool, rows: &[Value]) {
        let file = canonical::FILES[category];
        let (mut changed, mut added) = (0, 0);
        for source in rows.iter().filter_map(Value::as_object) {
            let mut row = canonical::loot_row(category, legacy, source);
            let name = row.get("name").map(text).unwrap_or("").to_string();
            if name.is_empty() {
                continue;
            }
            if let Some(damage) = row
                .get("missile")
                .and_then(|missile| self.missiles.get(text(missile)))
            {
                row.insert("damage".into(), damage.clone());
            }
            let base = Baseline::get().row(file, &name);
            let native = self.game_item(category, &name);
            let hashed = squash(&Value::Object(row.clone()));
            let untouched = base.is_some_and(|base| same(&hashed, &Value::Object(base.clone())));
            if untouched && (native.is_some() || !self.game.categories.is_empty()) {
                continue;
            }
            if native.is_none() && name.ends_with("_Base") {
                self.summary
                    .skipped("Desalinated's internal blocking items were left out", &name);
                continue;
            }
            let mut item = Item {
                row: &row,
                base: if native.is_some() { base } else { None },
                known: native.is_some(),
                def: native.cloned().unwrap_or_else(|| LootDef {
                    name: name.clone(),
                    category: category as i32,
                    upgrade_fac: 1.1,
                    durability: 100.0,
                    values: vec![0.0; value_count(category as i32)],
                    upgrade_path: vec![UpgradePath::default(); upgrade_path_count(category as i32)],
                    ..Default::default()
                }),
                ext: ItemExt::default(),
            };
            self.common(category, &mut item);
            match category {
                0 => self.weapon(&mut item),
                1 => self.shield(&mut item),
                2 => self.armor(&mut item),
                3 => self.ring(&mut item),
                4 => self.consumable(&mut item),
                5 => self.magic(&mut item),
                _ => {
                    if let Some(flags) = item.changed_number("flags") {
                        item.def.flags = flags as i32;
                    }
                }
            }
            let Item {
                def, ext, known, ..
            } = item;
            if !ext.fields.is_empty() || !ext.affixes.is_empty() {
                self.out.item_ext.items.insert(name.clone(), ext);
            } else if known && native == Some(&def) && !self.out.spells.spells.contains_key(&name) {
                continue;
            }
            let items = &mut self.out.catalog.categories[category].items;
            match items.iter_mut().find(|item| item.name == name) {
                Some(slot) => *slot = def,
                None => items.push(def),
            }
            if known { changed += 1 } else { added += 1 }
        }
        let label = file.trim_start_matches("loot/").trim_end_matches(".sjson");
        self.summary.mapped(&format!("{label} changed"), changed);
        self.summary.mapped(&format!("{label} added"), added);
    }

    fn common(&mut self, category: usize, item: &mut Item) {
        item.def.title = lines(item.row, item.base, "title", &item.def.title);
        item.def.desc = lines(item.row, item.base, "desc", &item.def.desc);
        if let Some(image) = item.changed_number("image") {
            item.def.img = image as i32;
        }
        if let Some(gold) = item.changed_number("gold") {
            item.def.value = gold as f32;
        }
        if let Some(kind) = item.changed_number("type") {
            item.def.loot_type = kind as i32;
        }
        if category > 2 {
            return;
        }
        if let Some(texture) = item.changed("texture") {
            item.def.texture = text(texture).to_string();
        }
        if let Some(weight) = item.changed_number("weight") {
            item.def.weight = weight as f32;
        }
        if let Some(upgrade) = item.changed_number("upgrade") {
            item.def.upgrade = upgrade as i32;
        }
        if let Some(factor) = item.changed_number("upgrade_factor") {
            item.def.upgrade_fac = factor as f32;
        }
        if let Some(paths) = item.changed("paths").and_then(Value::as_array).cloned() {
            for (slot, path) in item.def.upgrade_path.iter_mut().zip(&paths) {
                *slot = UpgradePath {
                    req_loot: text(&path[0]).to_string(),
                    out_loot: text(&path[1]).to_string(),
                    cost: number(&path[2]).unwrap_or(0.0) as i32,
                    req_count: number(&path[3]).unwrap_or(0.0) as i32,
                };
            }
        }
    }

    /// Store the mod's affixes when it changed them. Returns true when they replace what the game does for this item.
    fn affixes(&mut self, item: &mut Item) -> bool {
        let Some(changed) = item.changed("affixes") else {
            return false;
        };
        let affixes = affix_list(changed);
        let had = !list_is_empty(item.base("affixes"));
        if affixes.is_empty() && !had {
            return false;
        }
        item.ext.affixes = affixes;
        true
    }

    fn weapon(&mut self, item: &mut Item) {
        let name = item.def.name.clone();
        let kind = item.def.loot_type;
        let damage = item.numbers("damage");
        let base_damage = list(item.base("damage"));
        let total = |damage: &[f64]| damage.iter().take(7).sum::<f64>();

        let mut old_flag = item.def.flags;
        if let Some(flags) = item.changed_number("flags") {
            // 2.1 rows carry the game's own flags.
            item.def.flags = flags as i32;
            old_flag = item.def.flags;
        }
        if let Some(special) = item.changed_number("special") {
            item.def.special = special as i32;
        }

        let has_base = item.base.is_some();
        if is_caster(kind) {
            if let Some(power) = item.row.get("spell_damage").and_then(number) {
                let base = item.base("spell_damage").and_then(number);
                item.scale(0, power, base, power / SCALING);
            }
        } else if damage.len() == 8 {
            let divisor = if kind == FLINTLOCK {
                FLINTLOCK_DAMAGE
            } else {
                1.0
            };
            let base = has_base.then(|| total(&base_damage));
            item.scale(0, total(&damage), base, total(&damage) / divisor);
            if let Some(power) = item.changed_number("spell_damage")
                && power > 0.0
            {
                item.ext.fields.insert(
                    "weaponSpellDamage".into(),
                    json!((power / SCALING * 1000.0).round() / 1000.0),
                );
            }
        }

        let mut replaced_effect = false;
        if damage.len() == 8 && !is_caster(kind) {
            let (flag, share) = element(&damage);
            let (base_flag, base_share) = if has_base {
                element(&base_damage)
            } else {
                (0, 0.0)
            };
            if flag != base_flag || (share - base_share).abs() > 0.01 {
                if flag != 0 {
                    replaced_effect = !matches!(old_flag, 0..=6);
                    item.def.flags = flag;
                } else if matches!(old_flag, 1..=6) {
                    item.def.flags = 0;
                }
                item.def.values[7] = if (share - 0.5).abs() < 0.01 {
                    0.0
                } else {
                    share as f32
                };
            }
            if damage[2..7].iter().filter(|value| **value > 0.0).count() > 1 {
                self.summary
                    .skipped("Damage of several elements became one element", &name);
            }
            if physical_special(&damage) != physical_special(&base_damage_or(&damage, &base_damage))
                || !has_base
            {
                let split = physical_special(&damage);
                if matches!(item.def.special, 0 | 3 | 4 | 11 | 12) {
                    item.def.special = split;
                }
            }
        }

        let scaling = item.numbers("scaling");
        let base_scaling = list(item.base("scaling"));
        if scaling.len() == 4 {
            // The game keeps wisdom in slot 3 and magic in slot 4.
            for stat in 0..4 {
                let base = base_scaling.get(stat).copied();
                item.scale(stat + 1, scaling[stat], base, scaling[stat] / SCALING);
            }
        }
        let scaling = item.numbers("element_scaling");
        let base_scaling = list(item.base("element_scaling"));
        if scaling.len() == 4 {
            let stat = match item.def.flags {
                5 => 2,
                1 | 2 | 6 => 3,
                _ => 4,
            };
            if stat < 4 {
                let base = base_scaling.get(stat).copied();
                item.scale(9, scaling[stat], base, scaling[stat] / SCALING);
            }
            let lost = (0..4).any(|other| {
                other != stat
                    && scaling[other] > 0.0
                    && base_scaling.get(other) != Some(&scaling[other])
            });
            if lost {
                self.summary.skipped(
                    "Element scaling with a stat the element does not use was left out",
                    &name,
                );
            }
        }

        self.weapon_requirements(item);

        if let Some(colors) = item.changed("swoosh") {
            let colors = list(Some(colors));
            for (slot, value) in item.def.values[10..].iter_mut().zip(colors) {
                *slot = value as f32;
            }
        }

        if self.affixes(item) || replaced_effect {
            if item.ext.affixes.is_empty() {
                item.ext.affixes = item.row.get("affixes").map(affix_list).unwrap_or_default();
            }
            // The affixes take over the effects the game ties to these flags and specials.
            if !matches!(item.def.flags, 0..=6 | 10 | 11) {
                item.def.flags = 0;
            }
            if matches!(item.def.special, 5 | 6 | 7 | 13 | 14) {
                item.def.special = if damage.len() == 8 {
                    physical_special(&damage)
                } else {
                    0
                };
            }
        }
        match item.changed("charm_move").and_then(Value::as_str) {
            Some("CHARM_MOVE1") if matches!(item.def.flags, 0 | 10 | 11) => item.def.flags = 10,
            Some("CHARM_MOVE1") => item.def.special = 8,
            Some("CHARM_MOVE2") if matches!(item.def.flags, 0 | 10 | 11) => item.def.flags = 11,
            Some("CHARM_MOVE2") => {
                self.summary.skipped(
                    "The second charm move does not fit next to an element",
                    &name,
                );
            }
            Some(_) if matches!(item.def.flags, 10 | 11) => item.def.flags = 0,
            Some(_) if item.def.special == 8 => item.def.special = 0,
            _ => {}
        }
        let stagger =
            damage.get(7).copied().unwrap_or(0.0) - base_damage.get(7).copied().unwrap_or(0.0);
        if stagger != 0.0 {
            item.ext.affixes.push(AffixDef {
                eid: "ADD_STAGGER_ATK".into(),
                value: stagger.to_string(),
                duration: "0".into(),
                property: "0".into(),
            });
        }
        if let Some(link) = item.changed("shield_link").map(text)
            && !link.is_empty()
            && !link.ends_with("_Base")
        {
            item.ext
                .fields
                .insert("weaponShieldLink".into(), json!(link));
        }
    }

    fn weapon_requirements(&mut self, item: &mut Item) {
        self.ranks(item, 5);
        let Some(skills) = item.changed("skills").cloned() else {
            return;
        };
        let (one, two) = (
            skills[0].as_str().unwrap_or(""),
            skills[1].as_str().unwrap_or(""),
        );
        let kind = item.def.loot_type;
        let two_handed = is_two_handed(kind);
        let class = class_of(kind);
        let two_rank = skill_rank(two).or_else(|| skill_rank(one));
        let word = match (skill_rank(one), two_rank) {
            _ if one.eq_ignore_ascii_case("never") => {
                // Rank 5 two handed weapons have no higher rank to ask for, so the game never lets go of them.
                (!two_handed || two_rank.unwrap_or(0) < 5).then_some("never")
            }
            (Some(one), Some(two)) if two_handed && one == two => Some("twohand"),
            (Some(one), Some(two)) if !two_handed && one > two => {
                self.summary.skipped(
                    "A higher rank for one handed use was left out",
                    &item.def.name,
                );
                None
            }
            _ => None,
        };
        if let Some(word) = word {
            item.ext
                .fields
                .insert("requirements".into(), json!({ "requiredSkill": word }));
        }
        if !class.is_empty()
            && let Some((used, _)) = two.split_once("_class_")
            && used != class
        {
            self.summary.skipped(
                "The game picks the class from the weapon type, so these need that class instead of the mod's",
                &item.def.name,
            );
        }
    }

    /// Class ranks into the value slots `first` and `first + 1`.
    fn ranks(&mut self, item: &mut Item, first: usize) {
        if let Some(ranks) = item.changed("ranks") {
            let ranks = list(Some(ranks));
            item.def.values[first] = ranks[0] as f32;
            if first + 1 < item.def.values.len() {
                item.def.values[first + 1] = ranks[1] as f32;
            }
        }
    }

    fn shield(&mut self, item: &mut Item) {
        if let Some(defense) = item.changed("defense") {
            // Slots by the order of `DAMAGE`.
            let defense = list(Some(defense));
            for (value, slot) in defense.iter().zip([2, 5, 6, 3, 4, 7, 8, 0]) {
                item.def.values[slot] = *value as f32;
            }
        }
        self.ranks(item, 9);
        if self.affixes(item) {
            item.def.special = 0;
        }
        // A new shield parries like the game's own shields of its type.
        let usual = match item.def.loot_type {
            0 => (0.3, "parry"),
            3 => (0.0, "shieldsmash"),
            _ => (0.2, "parry"),
        };
        let time = item
            .row
            .get("parry_time")
            .and_then(number)
            .unwrap_or(usual.0);
        let animation = item.row.get("parry_animation").map(text).unwrap_or(usual.1);
        let edited =
            item.changed("parry_time").is_some() || item.changed("parry_animation").is_some();
        if edited && (item.known || (time, animation) != usual) && !animation.is_empty() {
            item.ext.fields.insert("parryTime".into(), json!(time));
            item.ext.fields.insert("parryAnim".into(), json!(animation));
        }
        if let Some(bash) = item.changed("bash_damage") {
            let bash = list(Some(bash));
            if bash.iter().any(|value| *value != 0.0) {
                let table: serde_json::Map<_, _> = DAMAGE
                    .iter()
                    .zip(&bash)
                    .map(|(key, value)| (format!("{key}MinMax"), json!(format!("{value},{value}"))))
                    .collect();
                item.ext
                    .fields
                    .insert("bashDamage".into(), Value::Object(table));
                let scaling = item.numbers("bash_scaling");
                if scaling.iter().any(|value| *value != 0.0) {
                    let table: serde_json::Map<_, _> = STATS
                        .iter()
                        .zip(&scaling)
                        .map(|(key, value)| (key.to_string(), json!(value)))
                        .collect();
                    item.ext
                        .fields
                        .insert("bashScaling".into(), Value::Object(table));
                }
            }
        }
    }

    fn armor(&mut self, item: &mut Item) {
        if let Some(defense) = item.changed("defense") {
            let defense = list(Some(defense));
            for (index, slot) in [0, 3, 4, 1, 2, 5, 6].into_iter().enumerate() {
                item.def.values[slot] = defense[index] as f32;
            }
            item.def.values[7] = (defense[7] * 2.0) as f32;
        }
        if let Some(looks) = item.changed_number("looks") {
            item.def.flags = looks as i32;
        }
        self.ranks(item, 8);
        if self.affixes(item) {
            item.def.special = 0;
        }
    }

    fn ring(&mut self, item: &mut Item) {
        if let Some(icon) = item.changed_number("icon") {
            item.def.values[0] = icon as f32;
        }
        if self.affixes(item) {
            item.def.flags = 0;
        }
    }

    /// An item or spell of the game that runs the same Desalinated effect.
    fn same_effect(&self, category: usize, item: &Item) -> Option<&'a LootDef> {
        let effect = item
            .row
            .get("effect")
            .map(text)
            .filter(|effect| !effect.is_empty())?;
        let matching = |same_type: bool| {
            Baseline::get()
                .rows(canonical::FILES[category])
                .filter(|(_, row)| {
                    row.get("effect")
                        .is_some_and(|other| text(other).eq_ignore_ascii_case(effect))
                })
                .filter(|(_, row)| {
                    !same_type
                        || row.get("type").and_then(number) == Some(f64::from(item.def.loot_type))
                })
                .find_map(|(name, _)| self.game_item(category, name))
        };
        matching(true).or_else(|| matching(false))
    }

    /// Give the item the effect the mod asks for. Returns the game item whose behaviour it took over.
    fn effect(&mut self, category: usize, item: &mut Item) -> Option<&'a LootDef> {
        if item.row.contains_key("flags") {
            if let Some(flags) = item.changed_number("flags") {
                item.def.flags = flags as i32;
            }
            return None;
        }
        item.changed("effect")?;
        let Some(source) = self.same_effect(category, item) else {
            if item.known || !item.row.get("effect").map(text).unwrap_or("").is_empty() {
                self.summary.skipped(
                    "The effect is unknown, so the item keeps the game's effect",
                    &item.def.name,
                );
            }
            return None;
        };
        item.def.flags = source.flags;
        Some(source)
    }

    /// Damage, element and speed of a projectile. Items the game knows change their own, new ones get a custom projectile.
    fn projectile(&mut self, category: usize, item: &mut Item, source: Option<&LootDef>) {
        let owner = source
            .map(|source| source.name.as_str())
            .unwrap_or(&item.def.name)
            .to_string();
        let file = canonical::FILES[category];
        let owner_row = Baseline::get().row(file, &owner);
        let base = |key: &str| owner_row.and_then(|row| row.get(key));
        let damage = item.numbers("damage");
        let base_damage = list(base("damage"));
        let speed = item.row.get("speed").and_then(number).unwrap_or(0.0);
        let base_speed = base("speed").and_then(number).unwrap_or(0.0);
        let total = |damage: &[f64]| damage.iter().take(7).sum::<f64>();
        let (now, before) = (total(&damage), total(&base_damage));
        let main = |damage: &[f64]| {
            let most = damage.iter().take(7).copied().fold(0.0, f64::max);
            damage
                .iter()
                .take(7)
                .position(|value| *value == most && most > 0.0)
        };
        let new_damage = damage.len() == 8 && (now - before).abs() > 0.001;
        let new_element = (now > 0.0 && main(&damage) != main(&base_damage))
            .then(|| main(&damage))
            .flatten();
        let new_speed = speed > 0.0 && base_speed > 0.0 && (speed - base_speed).abs() > 0.001;
        if !new_damage && new_element.is_none() && !new_speed {
            return;
        }
        let builtin: Option<&Builtin> = BUILTINS
            .iter()
            .find(|entry| entry.player && entry.icon == Icon::Item(item_name(&owner)));
        let Some(builtin) = builtin else {
            self.summary
                .skipped("Its damage or speed is fixed in the game", &item.def.name);
            return;
        };
        let custom = source.is_some();
        let mut settings = if custom && builtin.clone_blocked().is_none() {
            builtin.clone_settings(None)
        } else if custom {
            self.summary
                .skipped("Its damage or speed is fixed in the game", &item.def.name);
            return;
        } else {
            builtin.settings()
        };
        if new_damage && before > 0.0 {
            settings.damage = Some(ratio(now, before));
        }
        if let Some(element) = new_element {
            settings.element = DAMAGE[element].to_string();
        }
        if new_speed && builtin.blocked(Field::Speed).is_some() {
            self.summary
                .skipped("Its projectile speed is fixed in the game", &item.def.name);
        } else if new_speed {
            settings.speed = Some(ratio(speed, base_speed));
        }
        if damage.len() == 8 && damage.get(7) != base_damage.get(7) {
            self.summary
                .skipped("The stagger of projectiles was left out", &item.def.name);
        }
        if !settings.has_changes() {
            return;
        }
        if custom {
            let id = item.def.name.clone();
            self.out.projectiles.custom.insert(id.clone(), settings);
            if category == MAGIC {
                self.out
                    .spells
                    .spells
                    .entry(id.clone())
                    .or_default()
                    .action_effect
                    .clone_from(&id);
            } else {
                item.ext.fields.insert("actionEffect".into(), json!(id));
            }
        } else {
            self.out
                .projectiles
                .projectiles
                .insert(builtin.id.to_string(), settings);
        }
    }

    fn consumable(&mut self, item: &mut Item) {
        if let Some(icon) = item.changed_number("icon") {
            item.def.values[0] = icon as f32;
        }
        let source = self.effect(CONSUMABLE, item);
        self.projectile(CONSUMABLE, item, source);
        if self.affixes(item) {
            item.ext
                .fields
                .insert("affixesReplaceEffect".into(), json!(true));
        }
        if item.changed("depletes").and_then(Value::as_bool) == Some(false) {
            item.ext
                .fields
                .insert("consumeDepletes".into(), json!(false));
        }
        // Desalinated lists 20 stamina for every item, but the game does not charge any.
        if let Some(stamina) = item.changed_number("stamina")
            && stamina > 0.0
            && (item.known || stamina != 20.0)
        {
            item.ext.fields.insert("staminaCost".into(), json!(stamina));
        }
        if let Some(focus) = item.changed_number("focus")
            && focus > 0.0
        {
            item.ext.fields.insert("focusCost".into(), json!(focus));
        }
        self.unused_scaling(item);
    }

    fn unused_scaling(&mut self, item: &Item) {
        if item.known
            && let Some(scaling) = item.changed("scaling")
            && list(Some(scaling)).iter().any(|value| *value != 0.0)
        {
            self.summary
                .skipped("Its stat scaling is fixed in the game", &item.def.name);
        }
    }

    fn magic(&mut self, item: &mut Item) {
        let name = item.def.name.clone();
        if let Some(focus) = item.row.get("focus").and_then(number) {
            let base = item.base("focus").and_then(number);
            item.scale(2, focus, base, focus * 2.0);
        }
        self.ranks(item, 0);
        let source = self.effect(MAGIC, item);
        self.projectile(MAGIC, item, source);
        let mut spell = SpellDef::default();
        if let Some(stamina) = item.changed_number("stamina") {
            // The game asks for as much stamina as mana, and Desalinated lists 10 more than that.
            let usual = item.row.get("focus").and_then(number).unwrap_or(0.0) * 2.0 + 10.0;
            if (stamina - usual).abs() > 0.01 {
                spell.stamina_cost = Some((stamina - 10.0).max(0.0) as f32);
            }
        }
        if let Some(balance) = item.changed_number("balance") {
            // The game moves the balance less for barrages, and twice as far for Enhanced incantations.
            let factor = match (item.def.loot_type, item.def.flags) {
                (0, 28..=30) => 0.5,
                (1, _) if !self.classic => 2.0,
                _ => 1.0,
            };
            spell.balance_value = Some((balance * factor) as f32);
        }
        if let Some(kind) = item.changed("balance_type").map(text) {
            spell.balance_type = if kind.is_empty() {
                "none".into()
            } else {
                kind.to_ascii_lowercase()
            };
        }
        if let Some(source) = source
            && let Some(row) = Baseline::get().row(canonical::FILES[MAGIC], &source.name)
        {
            // A new spell only stores what differs from the spell it behaves like.
            if row.get("balance").and_then(number) == item.changed_number("balance") {
                spell.balance_value = None;
            }
            if row
                .get("balance_type")
                .is_some_and(|kind| text(kind).eq_ignore_ascii_case(&spell.balance_type))
            {
                spell.balance_type.clear();
            }
        }
        if spell != SpellDef::default() {
            let entry = self.out.spells.spells.entry(name).or_default();
            spell.action_effect = std::mem::take(&mut entry.action_effect);
            *entry = spell;
        }
        if self.affixes(item) {
            item.ext
                .fields
                .insert("affixesReplaceEffect".into(), json!(true));
        }
        self.unused_scaling(item);
    }
}

fn base_damage_or(damage: &[f64], base: &[f64]) -> Vec<f64> {
    if base.len() == 8 {
        base.to_vec()
    } else {
        damage.to_vec()
    }
}

fn list_is_empty(value: Option<&Value>) -> bool {
    value.and_then(Value::as_array).is_none_or(Vec::is_empty)
}

fn ratio(now: f64, before: f64) -> f32 {
    ((now / before * 1000.0).round() / 1000.0) as f32
}

/// The projectile table holds static names, so look the item up in it.
fn item_name(name: &str) -> &'static str {
    BUILTINS
        .iter()
        .find_map(|entry| match entry.icon {
            Icon::Item(item) if item == name => Some(item),
            _ => None,
        })
        .unwrap_or("")
}
