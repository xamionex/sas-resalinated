//! Desalinated 3.0's own Vanilla data, which every mod starts from. Texts are stored as hashes.
//!
//! `assets/desalinated_vanilla.zip` is written by the ignored test at the end of this file.

use super::canonical;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::OnceLock;

static ARCHIVE: &[u8] = include_bytes!("../assets/desalinated_vanilla.zip");

const TEXT_KEYS: [&str; 6] = [
    "title",
    "desc",
    "descript",
    "text",
    "skillDesc",
    "flavorDesc",
];

/// Files besides loot. Lists are keyed by the named field, objects are kept whole.
#[cfg(test)]
const OTHERS: [(&str, &str); 9] = [
    ("monsters/monsters.sjson", "name"),
    ("dialog/dialog.sjson", "name"),
    ("skilltree/skilltree.sjson", ""),
    ("characters/charclass.sjson", ""),
    ("characters/charactersheet.sjson", ""),
    ("characters/globals.sjson", ""),
    ("creeds/creeditems.sjson", "ID"),
    ("hits/hitstable.sjson", "name"),
    ("loot/helpers/lootupgrades.sjson", "name"),
];

pub type Row = Map<String, Value>;

pub struct Baseline {
    files: BTreeMap<String, Value>,
}

fn hash(text: &str) -> u32 {
    text.trim().bytes().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// Replace the localized texts of a value with their hashes.
pub fn squash(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| {
                    let value = match value {
                        Value::Array(lines) if TEXT_KEYS.contains(&key.as_str()) => Value::Array(
                            lines
                                .iter()
                                .map(|line| match line.as_str() {
                                    Some(line) => hash(line).into(),
                                    None => hash(&line.to_string()).into(),
                                })
                                .collect(),
                        ),
                        value => squash(value),
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.iter().map(squash).collect()),
        other => other.clone(),
    }
}

/// Equality that ignores rounding, number formatting and the different ways to write "nothing".
/// A key only one side has counts as equal, because the game's value is used for it.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => a
            .iter()
            .all(|(key, value)| b.get(key).is_none_or(|other| same(value, other))),
        (Value::Array(a), Value::Array(b)) => {
            let nothing = |value: &Value| canonical::text(value).is_empty() && value.is_string();
            a.iter().zip(b).all(|(a, b)| same(a, b))
                && a.iter()
                    .skip(b.len())
                    .chain(b.iter().skip(a.len()))
                    .all(nothing)
        }
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Null, Value::Null) => true,
        _ => match (canonical::number(a), canonical::number(b)) {
            (Some(a), Some(b)) => (a - b).abs() <= 0.0001 * a.abs().max(1.0),
            (None, None) => {
                let text = |value: &Value| match value {
                    Value::Bool(value) => value.to_string(),
                    value => canonical::text(value).to_string(),
                };
                text(a) == text(b)
            }
            _ => false,
        },
    }
}

#[cfg(test)]
fn keyed(rows: impl IntoIterator<Item = Row>, key: &str) -> Value {
    Value::Object(
        rows.into_iter()
            .filter_map(|row| {
                let name = match row.get(key)? {
                    Value::String(name) => name.trim().to_string(),
                    id => (canonical::number(id)? as i64).to_string(),
                };
                Some((name, Value::Object(row)))
            })
            .collect(),
    )
}

impl Baseline {
    pub fn get() -> &'static Baseline {
        static BASELINE: OnceLock<Baseline> = OnceLock::new();
        BASELINE.get_or_init(|| Self::read().expect("the embedded Desalinated data is valid"))
    }

    fn read() -> Result<Self, String> {
        let mut archive =
            zip::ZipArchive::new(std::io::Cursor::new(ARCHIVE)).map_err(|e| e.to_string())?;
        let mut text = String::new();
        archive
            .by_index(0)
            .map_err(|e| e.to_string())?
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        let files = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(Self { files })
    }

    /// Row of a list file by name.
    pub fn row(&self, file: &str, name: &str) -> Option<&Row> {
        self.files.get(file)?.get(name)?.as_object()
    }

    /// Every row of a list file.
    pub fn rows(&self, file: &str) -> impl Iterator<Item = (&String, &Row)> {
        self.files
            .get(file)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(name, row)| Some((name, row.as_object()?)))
    }

    /// A file that is kept whole.
    pub fn file(&self, file: &str) -> Option<&Value> {
        self.files.get(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sas_parser::sjson::parse_sjson;
    use serde_json::json;
    use std::io::Write;

    #[test]
    fn compares_loosely() {
        assert!(same(&json!("null"), &json!("")));
        assert!(same(&json!("5.0"), &json!(5)));
        assert!(same(&json!(["a", ""]), &json!(["a"])));
        assert!(!same(&json!(["a", "b"]), &json!(["a"])));
        assert!(!same(&json!([1, 2]), &json!([1])));
        assert!(same(&json!({"a": 1}), &json!({"b": 2})));
        assert!(!same(&json!("never"), &json!("")));
    }

    #[test]
    fn has_the_vanilla_items() {
        let baseline = Baseline::get();
        assert_eq!(
            baseline.row("loot/weapons.sjson", "sword_flame").unwrap()["type"],
            20
        );
        assert!(baseline.rows("monsters/monsters.sjson").count() > 180);
    }

    /// Run with `DESALINATED_VANILLA=<gamedata/3.0> cargo test --lib write_baseline -- --ignored`.
    #[test]
    #[ignore = "rewrites src/assets/desalinated_vanilla.zip"]
    fn write_baseline() {
        let root = std::path::PathBuf::from(std::env::var("DESALINATED_VANILLA").unwrap());
        let load =
            |file: &str| parse_sjson(&std::fs::read_to_string(root.join(file)).unwrap()).unwrap();
        let rows = |value: Value| -> Vec<Row> {
            value
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|row| row.as_object().cloned())
                .collect()
        };
        let mut files = BTreeMap::new();
        for (category, file) in canonical::FILES.into_iter().enumerate() {
            let list = rows(load(file))
                .iter()
                .map(|row| canonical::loot_row(category, false, row))
                .collect::<Vec<_>>();
            files.insert(file, squash(&keyed(list, "name")));
        }
        for (file, key) in OTHERS {
            let value = squash(&load(file));
            files.insert(
                file,
                if key.is_empty() {
                    value
                } else {
                    keyed(rows(value), key)
                },
            );
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/assets/desalinated_vanilla.zip"
        );
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(9))
            .last_modified_time(zip::DateTime::default());
        zip.start_file("vanilla.json", options).unwrap();
        zip.write_all(&serde_json::to_vec(&files).unwrap()).unwrap();
        zip.finish().unwrap();
    }
}
