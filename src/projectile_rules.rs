//! Projectile rules of both games: the `rules/projectiles.json` sidecar and the tables of built in projectiles.
//!
//! The games hardcode each particle's behavior, so the tables record which fields the loader can apply to each one.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const PROJECTILES_FILE: &str = "rules/projectiles.json";
pub const PROJECTILES_SCHEMA_VERSION: u32 = 1;

pub const ELEMENTS: [&str; 7] = [
    "blunt",
    "slash",
    "poison",
    "fire",
    "lightning",
    "holy",
    "arcane",
];

/// Action effect names SaS1Resalter already defines, normalized. A custom projectile cannot reuse one.
pub const RESERVED_EFFECT_NAMES: &[&str] = &[
    "litbolt", "litboltsingle", "litarc", "flashfire", "fireball", "darkcoil", "darkcoilsingle",
    "darkswarm", "darkswarmsingle", "poisongas", "poisongasinstant", "holyray", "revive", "sip",
    "crush", "eat", "rub", "enchant", "stomp", "callinghorn", "willhorn", "coopbell", "torch",
    "eggwrath", "crystalsphere", "bellreturn", "bottlemsg", "bloodpot", "waterpot", "firepot",
    "grenado", "litpod", "firedagger", "poisondagger", "creedpoisondagger", "dagger", "flyingaxe",
    "firestar", "potato", "expungeenchant", "arrow", "arrowfire", "arrowpoison", "arrowsteel",
    "bolt", "boltfire", "boltpoison", "darkarrows", "flintshot", "flintshotlit",
    "flintshotpoison", "dragonfire", "wildfire", "litball", "litbarrage", "litstorm",
    "flamebarrage", "darkreach", "flameguardian", "flameorbiters", "holyorbiters",
    "guardianblade", "staticgeist",
];

pub fn normalize_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pierce {
    #[default]
    Follow,
    Pierce,
    Never,
}

impl Pierce {
    pub fn is_follow(&self) -> bool {
        *self == Pierce::Follow
    }

    /// `sas2` has a Pierce tab, which decides unless the projectile has its own setting.
    pub fn label(self, sas2: bool) -> &'static str {
        match self {
            Pierce::Follow if sas2 => "Use Pierce tab",
            Pierce::Follow => "Follow weapon",
            Pierce::Pierce => "Pierce",
            Pierce::Never => "Never pierce",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    /// Damage every enemy of the shooter inside a circle.
    Area {
        radius: f32,
        damage: f32,
        element: String,
    },
    /// Run a built in action effect or a custom projectile at the point.
    Effect { name: String },
    Sound { name: String },
    /// Heal the shooter.
    Heal { amount: f32 },
}

/// One entry of the sidecar. Every gameplay field is optional so only changes are stored.
/// The first fields tell the loader which particle the entry is about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub side: String,
    pub particle: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<i32>,
    /// The item or monster a member entry is about, as "item:name" or "monster:name".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Id of the built in projectile a custom one was cloned from or a member belongs to.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn_flags: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_speed: Option<f32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub script_id: String,
    /// The game's own gravity, which the loader needs to replace it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_gravity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gravity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<f32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub element: String,
    #[serde(skip_serializing_if = "Pierce::is_follow")]
    pub pierce: Pierce,
    /// Damage kept for each extra target of a piercing projectile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pierce_kept: Option<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on_hit: Vec<Effect>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on_expire: Vec<Effect>,
}

impl Settings {
    /// True when the entry changes something about its projectile.
    pub fn has_changes(&self) -> bool {
        self.speed.is_some()
            || self.gravity.is_some()
            || self.lifetime.is_some()
            || self.size.is_some()
            || self.damage.is_some()
            || !self.element.is_empty()
            || !self.pierce.is_follow()
            || !self.on_hit.is_empty()
            || !self.on_expire.is_empty()
    }

    fn overlay(&mut self, over: &Settings) {
        self.side = over.side.clone();
        self.particle = over.particle;
        self.flags = over.flags;
        self.source = over.source.clone();
        self.base = over.base.clone();
        macro_rules! take {
            ($($field:ident),*) => { $( if over.$field.is_some() { self.$field = over.$field; } )* };
        }
        take!(base_gravity, speed, gravity, lifetime, size, damage, pierce_kept);
        if !over.element.is_empty() {
            self.element = over.element.clone();
        }
        if !over.pierce.is_follow() {
            self.pierce = over.pierce;
        }
        if !over.on_hit.is_empty() {
            self.on_hit = over.on_hit.clone();
        }
        if !over.on_expire.is_empty() {
            self.on_expire = over.on_expire.clone();
        }
    }
}

/// Key of one item or monster of a built in projectile.
pub fn member_key(group: &str, source: &str) -> String {
    format!("{group}/{source}")
}

fn schema() -> u32 {
    PROJECTILES_SCHEMA_VERSION
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectilesFile {
    #[serde(default = "schema")]
    pub schema_version: u32,
    /// Changed built in projectiles, keyed by catalog id.
    #[serde(default)]
    pub projectiles: BTreeMap<String, Settings>,
    /// Changes for one item or monster of a built in projectile, keyed by `member_key`. Unset fields follow the built in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub members: BTreeMap<String, Settings>,
    /// Custom projectiles, keyed by the name weapons and consumables select.
    #[serde(default)]
    pub custom: BTreeMap<String, Settings>,
}

impl Default for ProjectilesFile {
    fn default() -> Self {
        Self {
            schema_version: PROJECTILES_SCHEMA_VERSION,
            projectiles: BTreeMap::new(),
            members: BTreeMap::new(),
            custom: BTreeMap::new(),
        }
    }
}

impl ProjectilesFile {
    pub fn is_empty(&self) -> bool {
        self.projectiles.is_empty() && self.members.is_empty() && self.custom.is_empty()
    }

    /// Drop built in entries that no longer change anything.
    pub fn prune(&mut self) {
        self.projectiles.retain(|_, settings| settings.has_changes());
        self.members.retain(|_, settings| settings.has_changes());
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.iter().all(u8::is_ascii_whitespace) {
            return Ok(Self::default());
        }
        let file: Self = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        if file.schema_version > PROJECTILES_SCHEMA_VERSION {
            return Err(format!(
                "schema version {} is newer than supported version {}",
                file.schema_version, PROJECTILES_SCHEMA_VERSION
            ));
        }
        Ok(file)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut pruned = self.clone();
        pruned.prune();
        serde_json::to_vec_pretty(&pruned).map_err(|e| e.to_string())
    }

    /// Later presets win field by field for built ins and as a whole for custom projectiles.
    pub fn merge(&mut self, over: &ProjectilesFile) {
        for (own, over) in [
            (&mut self.projectiles, &over.projectiles),
            (&mut self.members, &over.members),
        ] {
            for (id, settings) in over {
                own.entry(id.clone()).or_default().overlay(settings);
            }
        }
        for (name, settings) in &over.custom {
            self.custom.insert(name.clone(), settings.clone());
        }
        self.prune();
    }
}

/// Write the merged rules under the loader config folder, removing a stale file when nothing is changed.
pub fn write(config_dir: &Path, file: &ProjectilesFile) -> Result<(), String> {
    let path = config_dir.join(PROJECTILES_FILE);
    if file.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        };
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, file.to_bytes()?).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Speed,
    Gravity,
    Lifetime,
    Size,
    Damage,
    Element,
    Pierce,
    OnHit,
    OnExpire,
}

pub const FIELDS: [Field; 9] = [
    Field::Speed,
    Field::Gravity,
    Field::Lifetime,
    Field::Size,
    Field::Damage,
    Field::Element,
    Field::Pierce,
    Field::OnHit,
    Field::OnExpire,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// The icon of the loot item with this name.
    Item(&'static str),
    /// A cell of the sprites sheet with a tint.
    Sprite(usize, [u8; 3]),
}

#[derive(Debug)]
pub struct Builtin {
    pub id: &'static str,
    /// Shown for entries without an item. Items use their own title.
    pub name: &'static str,
    pub group: &'static str,
    pub player: bool,
    pub particle: i32,
    pub flags: Option<i32>,
    pub spawn_flags: i32,
    pub layer: &'static str,
    pub speed: f32,
    pub gravity: f32,
    pub icon: Icon,
    /// Salt and Sacrifice entries have their own particle numbers and limits.
    pub sas2: bool,
}

/// The built in projectiles and damage elements of one game.
pub struct Catalog {
    pub builtins: &'static [Builtin],
    pub elements: &'static [&'static str],
}

pub const SAS1: Catalog = Catalog {
    builtins: BUILTINS,
    elements: &ELEMENTS,
};

impl Catalog {
    pub fn builtin(&self, id: &str) -> Option<&'static Builtin> {
        self.builtins.iter().find(|b| b.id == id)
    }
}

const fn item(id: &'static str, item: &'static str, group: &'static str, particle: i32, flags: i32, speed: f32, gravity: f32) -> Builtin {
    Builtin {
        id,
        name: item,
        group,
        player: true,
        particle,
        flags: Some(flags),
        spawn_flags: flags,
        layer: "normal",
        speed,
        gravity,
        icon: Icon::Item(item),
        sas2: false,
    }
}

/// A thrown item whose particle ignores the spawn flags.
const fn pot(id: &'static str, item: &'static str, particle: i32, speed: f32) -> Builtin {
    Builtin {
        id,
        name: item,
        group: "Thrown items",
        player: true,
        particle,
        flags: None,
        spawn_flags: 0,
        layer: "normal",
        speed,
        gravity: 2500.0,
        icon: Icon::Item(item),
        sas2: false,
    }
}

const fn spell(id: &'static str, item: &'static str, particle: i32, flags: Option<i32>, layer: &'static str, speed: f32) -> Builtin {
    Builtin {
        id,
        name: item,
        group: "Spells",
        player: true,
        particle,
        flags,
        spawn_flags: match flags {
            Some(flags) => flags,
            None => -1,
        },
        layer,
        speed,
        gravity: 0.0,
        icon: Icon::Item(item),
        sas2: false,
    }
}

#[allow(clippy::too_many_arguments)]
const fn enemy(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    particle: i32,
    flags: Option<i32>,
    spawn_flags: i32,
    speed: f32,
    gravity: f32,
    cell: usize,
    tint: [u8; 3],
) -> Builtin {
    Builtin {
        id,
        name,
        group,
        player: false,
        particle,
        flags,
        spawn_flags,
        layer: match particle {
            24 | 44 | 70 | 78 | 116 | 151 | 159 => "additive",
            115 => "subtractive",
            _ => "normal",
        },
        speed,
        gravity,
        icon: Icon::Sprite(cell, tint),
        sas2: false,
    }
}

const WHITE: [u8; 3] = [255, 255, 255];
const FIRE: [u8; 3] = [255, 140, 40];
const LIT: [u8; 3] = [120, 170, 255];
const DARK: [u8; 3] = [170, 90, 220];
const POISON: [u8; 3] = [120, 200, 70];

pub const BUILTINS: &[Builtin] = &[
    item("player:arrow", "arrow", "Arrows and bolts", 11, 10, 1200.0, 500.0),
    item("player:arrow_big", "arrow_big", "Arrows and bolts", 11, 11, 1200.0, 500.0),
    item("player:arrow_flame", "arrow_flame", "Arrows and bolts", 11, 12, 1200.0, 500.0),
    item("player:arrow_poison", "arrow_poison", "Arrows and bolts", 11, 14, 1200.0, 500.0),
    item("player:bolt", "bolt", "Arrows and bolts", 117, 10, 1200.0, 500.0),
    item("player:bolt_flame", "bolt_flame", "Arrows and bolts", 117, 12, 1200.0, 500.0),
    item("player:bolt_poison", "bolt_poison", "Arrows and bolts", 117, 14, 1200.0, 500.0),
    item("player:flintshot", "flintshot", "Shot", 126, 10, 1200.0, 0.0),
    item("player:flintshot_lit", "flintshot_lit", "Shot", 126, 13, 1200.0, 0.0),
    item("player:flintshot_poison", "flintshot_poison", "Shot", 126, 14, 1200.0, 0.0),
    pot("player:firepot", "firepot", 53, 1000.0),
    pot("player:grenado", "grenado", 55, 800.0),
    item("player:throw_dagger", "throw_dagger", "Thrown items", 61, 61, 1600.0, 2500.0),
    item("player:throw_p_dagger", "throw_p_dagger", "Thrown items", 61, 62, 1600.0, 2500.0),
    item("player:throw_f_dagger", "throw_f_dagger", "Thrown items", 61, 63, 1600.0, 2500.0),
    item("player:throw_w_dagger", "throw_w_dagger", "Thrown items", 61, 69, 1600.0, 2500.0),
    item("player:throw_potato", "throw_potato", "Thrown items", 61, 94, 1600.0, 2500.0),
    pot("player:waterpot", "waterpot", 62, 1000.0),
    pot("player:blood_pot", "blood_pot", 174, 1000.0),
    spell("player:lit_bolt", "lit_bolt", 24, Some(0), "additive", 500.0),
    spell("player:lit_bolt2", "lit_bolt2", 24, Some(1), "additive", 500.0),
    spell("player:lit_ball", "lit_ball", 24, Some(19), "additive", 500.0),
    spell("player:flashfire", "fire", 24, Some(31), "additive", 500.0),
    spell("player:fireball", "fire2", 24, Some(8), "additive", 500.0),
    spell("player:wildfire", "flame_storm", 24, Some(9), "additive", 500.0),
    spell("player:lit_storm", "lit_storm", 24, Some(10), "additive", 500.0),
    spell("player:rapid_lit", "rapid_lit", 24, Some(28), "additive", 500.0),
    spell("player:rapid_fire", "rapid_fire", 24, Some(29), "additive", 500.0),
    spell("player:dragonfire", "mag_dragon_fire", 78, None, "additive", 1000.0),
    spell("player:firestar", "mag_firestar", 24, Some(38), "additive", 500.0),
    spell("player:poison_gas", "mag_poison_gas", 24, Some(39), "additive", 500.0),
    spell("player:dark_coil", "dark_coil", 25, Some(0), "subtractive", 500.0),
    spell("player:dark_reach", "dark_coil2", 25, Some(1), "subtractive", 500.0),
    spell("player:dark_arrows", "mag_witch_laser", 24, Some(41), "additive", 500.0),
    enemy("enemy:arrow", "Arrow", "Weapons", 11, Some(10), 10, 1200.0, 500.0, 22, WHITE),
    enemy("enemy:arrow_flame", "Flame arrow", "Weapons", 11, Some(12), 12, 1200.0, 500.0, 22, FIRE),
    enemy("enemy:arrow_poison", "Poison arrow", "Weapons", 11, Some(14), 14, 1200.0, 500.0, 22, POISON),
    enemy("enemy:arrow_spectral", "Spectral arrow", "Weapons", 11, Some(6), 6, 1600.0, 500.0, 132, WHITE),
    enemy("enemy:bolt", "Crossbow bolt", "Weapons", 117, None, 10, 1200.0, 500.0, 119, WHITE),
    enemy("enemy:shot", "Gun shot", "Weapons", 126, None, 10, 1200.0, 0.0, 0, FIRE),
    enemy("enemy:blunder_shot", "Blunderbuss shot", "Weapons", 108, None, 0, 1500.0, 0.0, 0, FIRE),
    enemy("enemy:dagger", "Thrown dagger", "Thrown", 61, None, 62, 1200.0, 2500.0, 77, WHITE),
    enemy("enemy:axe", "Lobbed axe", "Thrown", 52, Some(69), 69, 1000.0, 2500.0, 69, WHITE),
    enemy("enemy:gore", "Lobbed gore", "Thrown", 52, Some(143), 143, 1000.0, 2500.0, 143, WHITE),
    enemy("enemy:gas", "Lobbed gas", "Thrown", 52, Some(96), 96, 600.0, 2500.0, 96, WHITE),
    enemy("enemy:flask", "Flask of defilement", "Thrown", 174, None, 0, 1000.0, 2500.0, 162, WHITE),
    enemy("enemy:hook", "Hook", "Thrown", 99, None, 0, 1200.0, 2500.0, 106, WHITE),
    enemy("enemy:egg", "Egg", "Thrown", 123, None, 0, 1000.0, 2500.0, 120, WHITE),
    enemy("enemy:fire_pot", "Burning pot", "Thrown", 94, None, -1, 600.0, 2500.0, 99, WHITE),
    enemy("enemy:poison_pot", "Blob pot", "Thrown", 95, None, -1, 600.0, 2500.0, 98, WHITE),
    enemy("enemy:gas_pot", "Gas pot", "Thrown", 97, None, -1, 500.0, 2500.0, 100, WHITE),
    enemy("enemy:lava", "Lava spit", "Breath", 116, None, -1, 1000.0, 2500.0, 5, FIRE),
    enemy("enemy:poison_breath", "Poison breath", "Breath", 51, None, 0, 500.0, -10.0, 0, POISON),
    enemy("enemy:dragon_fire", "Dragon fire", "Breath", 78, None, 0, 1000.0, 0.0, 59, FIRE),
    enemy("enemy:poison_fire", "Poison fire", "Breath", 115, None, -1, 1000.0, 0.0, 41, POISON),
    enemy("enemy:lit_bolt", "Lightning bolt", "Magic", 24, Some(0), 0, 1000.0, 0.0, 0, LIT),
    enemy("enemy:lit_ball", "Lightning ball", "Magic", 24, Some(19), 19, 100.0, 0.0, 0, LIT),
    enemy("enemy:fireball", "Fireball", "Magic", 24, Some(8), 8, 800.0, 0.0, 0, FIRE),
    enemy("enemy:wildfire", "Wildfire", "Magic", 24, Some(9), 9, 1600.0, 0.0, 0, FIRE),
    enemy("enemy:dark_arrows", "Dark arrows", "Magic", 24, Some(41), 41, 800.0, 0.0, 0, DARK),
    enemy("enemy:sorcerer_bolt", "Sorcerer bolt", "Magic", 70, None, 0, 500.0, 0.0, 56, DARK),
    enemy("enemy:nova_bolt", "Nova bolt", "Magic", 44, None, 0, 800.0, 0.0, 65, LIT),
    enemy("enemy:blue_nova", "Blue nova", "Magic", 151, None, 1, 800.0, 0.0, 0, LIT),
    enemy("enemy:void_zap", "Void zap", "Magic", 159, None, -1, 2500.0, 0.0, 65, DARK),
    enemy("enemy:scythe", "Orbiting scythe", "Bosses", 92, None, 0, 800.0, 0.0, 80, WHITE),
    enemy("enemy:name_blade", "Falling blade", "Bosses", 156, None, 0, 100.0, 0.0, 151, WHITE),
    enemy("enemy:cloak_blade", "Cloak blade", "Bosses", 161, None, -1, 0.0, 0.0, 155, WHITE),
    enemy("enemy:flame_trap", "Blade trap", "Bosses", 119, None, 0, 0.0, 0.0, 0, FIRE),
];

#[cfg(test)]
pub fn builtin(id: &str) -> Option<&'static Builtin> {
    SAS1.builtin(id)
}

impl Builtin {
    /// A fresh sidecar entry that only identifies this projectile.
    pub fn settings(&self) -> Settings {
        Settings {
            side: if self.player { "player" } else { "enemy" }.to_string(),
            particle: self.particle,
            flags: self.flags,
            ..Default::default()
        }
    }

    /// A fresh sidecar entry for one item or monster that fires this projectile.
    pub fn member_settings(&self, source: &str) -> Settings {
        Settings {
            source: source.to_string(),
            base: self.id.to_string(),
            ..self.settings()
        }
    }

    /// A custom projectile cloned from this one, carrying over its current changes.
    pub fn clone_settings(&self, changed: Option<&Settings>) -> Settings {
        let mut settings = changed.cloned().unwrap_or_else(|| self.settings());
        settings.side = "player".to_string();
        settings.flags = None;
        settings.base = self.id.to_string();
        settings.spawn_flags = Some(self.spawn_flags);
        settings.base_speed = Some(self.speed);
        settings.layer = self.layer.to_string();
        settings.base_gravity = settings.gravity.is_some().then_some(self.gravity);
        settings
    }

    /// Why a custom projectile cannot be made from this one.
    pub fn clone_blocked(&self) -> Option<&'static str> {
        if self.sas2 {
            return crate::projectile_rules_sas2::clone_blocked(self);
        }
        match self.particle {
            92 | 156 | 161 | 119 | 159 => {
                Some("it only works as part of the boss attack that creates it")
            }
            _ => None,
        }
    }

    /// Why the loader cannot apply a field to this projectile, or None when it can.
    pub fn blocked(&self, field: Field) -> Option<&'static str> {
        if self.sas2 {
            return crate::projectile_rules_sas2::blocked(self, field);
        }
        let p = self.particle;
        let magic = p == 24;
        let flags = self.flags.unwrap_or(-1);
        let chain = magic && (flags == 0 || flags == 1);
        let scripted = matches!(p, 92 | 156 | 161 | 119);
        let no_damage = match p {
            51 => Some("the breath builds up poison directly without a hit"),
            95 => Some("it only spawns a blob"),
            _ => None,
        };
        match field {
            Field::Speed => match p {
                70 => Some("the game sets its speed again every frame"),
                25 if flags == 0 => Some("it homes at a fixed speed"),
                24 if chain => Some("it moves in fixed random jumps"),
                92 | 156 => Some("the attack animation sets its movement"),
                161 | 119 => Some("it does not travel"),
                159 => Some("it picks a new speed when it turns to its target"),
                _ => None,
            },
            Field::Gravity => match p {
                70 => Some("the game sets its direction again every frame"),
                25 if flags == 0 => Some("it homes at a fixed speed"),
                24 if chain => Some("it moves in fixed random jumps"),
                24 if flags == 38 => Some("it stops where it is placed"),
                92 | 156 => Some("the attack animation sets its movement"),
                161 | 119 => Some("it does not travel"),
                159 => Some("it picks a new direction when it turns to its target"),
                _ => None,
            },
            Field::Lifetime => scripted.then_some("its attack is timed by the countdown"),
            Field::Size => (p == 119).then_some("it has no sprite of its own"),
            Field::Damage | Field::Element | Field::OnHit => no_damage,
            Field::Pierce => no_damage.or(match p {
                55 => Some("it explodes on a timer and never stops on a hit"),
                94 | 97 => Some("it bursts on the ground and passes through enemies"),
                151 => Some("it only explodes on terrain or when it runs out"),
                161 | 119 | 156 => Some("it strikes an area and never stops on a hit"),
                24 if matches!(flags, 9 | 10 | 39) => Some("it is an area that does not stop on a hit"),
                24 if matches!(flags, 19 | 41) => {
                    Some("it has no hit of its own, only the sparks it releases")
                }
                24 if flags == 38 => Some("it is placed and releases flames, it does not hit"),
                _ => None,
            }),
            Field::OnExpire => None,
        }
    }

    /// Extra note on how a field behaves.
    pub fn note(&self) -> Option<&'static str> {
        if self.sas2 {
            return crate::projectile_rules_sas2::note(self);
        }
        match self.particle {
            53 => Some("Damage and element change the pot's own hit. The flames it leaves burn at the game's value."),
            55 => Some("Lifetime is the fuse."),
            117 => Some(
                "A bolt normally flies until it hits something. With a lifetime set it also expires in mid air, after 5 seconds times the multiplier.",
            ),
            _ => None,
        }
    }
}

/// Names of the custom projectiles that can be selected as a shot.
pub fn custom_names(file: &ProjectilesFile) -> Vec<String> {
    file.custom.keys().cloned().collect()
}

/// Why `name` cannot be used for a new custom projectile.
pub fn name_problem(file: &ProjectilesFile, name: &str) -> Option<&'static str> {
    let key = normalize_name(name);
    if key.is_empty() {
        Some("Enter a name")
    } else if RESERVED_EFFECT_NAMES.contains(&key.as_str()) || key.starts_with("icon") {
        Some("That name is a built in effect")
    } else if file.custom.keys().any(|other| normalize_name(other) == key) {
        Some("A custom projectile already has that name")
    } else {
        None
    }
}

#[cfg(test)]
#[path = "projectile_rules_tests.rs"]
mod tests;
