# Sidecar files

Sidecar JSON files carry data that the game's binary catalogs cannot hold. They are stored in
presets, merged by Apply in enabled-preset order (top to bottom, later presets win, newly
enabled presets go to the top), and written under the loader override root:

- Salt and Sanctuary: `BepInEx/config/amione.SaS1Resalter/`
- Salt and Sacrifice: `BepInEx/config/amione.SaS2Resalter/`

Game files are never modified. Every sidecar has a top-level `schema_version`. Missing or
invalid files fall back to vanilla or the loader's previous valid data.

## spell_defs.json (schema version 1)

Extended spell definitions keyed by the loot item's internal name.

```json
{
  "schema_version": 1,
  "spells": {
    "lit_bolt": {
      "script_id": "lit_bolt_script",
      "action_effect": "LitBolt",
      "focus_cost": 8.0,
      "stamina_cost": 0.0,
      "balance_type": "lit",
      "balance_value": 0.1,
      "spell_damage": 12.0,
      "missile_speed": 600.0,
      "scale_stat": "magic",
      "damage": { "lightning": [10.0, 20.0] },
      "stagger": [4.0, 6.0],
      "affixes": [
        { "eid": "MULT_ALL_MAGIC_ATK", "value": "0.1", "duration": "0", "property": "0" }
      ],
      "notes": ""
    }
  }
}
```

Every field is optional. A preset can override only the fields it sets; an empty object removes
the entry from the merged result. `script_id` is the key in `spell_scripts.json`. When it is set
and exists, the loader runs the script for that spell. When it is empty, the loader uses a
built-in action effect when `action_effect` matches one of LitBolt, LitBoltSingle, LitArc,
FlashFire, FireBall, DarkCoil, DarkCoilSingle, DarkSwarm, DarkSwarmSingle, PoisonGas,
PoisonGasInstant, HolyRay, Revive, LitBall, LitBarrage, LitStorm, DragonFire, WildFire,
FlameBarrage, DarkReach, FlameGuardian, FlameOrbiters, HolyOrbiters, GuardianBlade or
StaticGeist. Built-in effects run through the same ScriptVm cast host and cost path as custom
scripts. Item `actionEffect` values support built-ins for Sip, Crush, Eat, Rub, Enchant,
Expunge_Enchant, Stomp, CallingHorn, WillHorn, CoopBell, Torch, EggWrath, CrystalSphere,
BellReturn, BOTTLE_MSG, BloodPot, WaterPot, FirePot, Grenado, LitPod, FireDagger,
PoisonDagger, CreedPoisonDagger, Dagger, FlyingAxe, FireStar and Potato, plus ammo effects
Arrow, ArrowFire, ArrowPoison, ArrowSteel, Bolt, BoltFire, BoltPoison, DarkArrows,
FlintShot, FlintShotLit and FlintShotPoison. Ammo action effects consume the ammo slot and
spawn the vanilla arrow particle with the ammo flags. Thrown items run through the thrown
item hook and spawn the vanilla lobbed firepot, grenado, waterpot and dagger particles at the
release frame. BLOCK_LIGHT_ART and BLOCK_STRONG_ART weapon affix properties trigger weapon arts on
block plus light/strong and play the light/strong attack animation, and
ON_CHARGE_RELEASE_THROW_PROJECTILE triggers on bow charge release. Icon_1 through Icon_28 run
the sanctuary claim overlay effect so custom items can use icon action effects. Ammo built-ins
pass their elemental flag through the ammo flag helper, bow charge scales arrow speed, and
WEAPON_MISSILE_EFFECT_OVERRIDE and GUNBLADE_RANGED_OVERRIDE replace the ranged shot projectile.
Unknown names or missing files fall back to the vanilla behavior and log once.

### Salt and Sacrifice consumable scripts

An entry named after a consumable with a `script_id` runs that script when the item takes
effect. Edit these in Scaling & Upgrades -> Consumable Scripts. `replace_effect` skips the game's effect,
pays the item's use cost as usual, uses one item up and runs the script. `keep_item` with
`replace_effect` keeps the item. Without `replace_effect` the game's effect happens first and
the script runs after it; an item with no effect of its own is then not used up.

SaS2Resalter patches `CharUpdateAnim.UseItem`, the effect frame of eating, drinking, crushing
and similar animations. Thrown items, ammunition and effects played by other animation
triggers do not reach it. Focus and stamina cost fields are not applied, and `cast_x()`,
`cast_y()` and `aim_angle()` refer to the user's body and facing. Missing scripts leave the
item unchanged. Bindings and option changes are picked up while a menu is open outside a
mission. Only item counts reach the save.

## spell_scripts.json (schema version 2)

Scripts are stored as node graphs keyed by script id. Schema version 2 replaces the removed
linear script format; schema version 1 files are migrated to graphs on load. The editor's Node
Editor and Custom Functions tabs both edit this data. Loaders execute the graph directly.
Schema version 1 linear scripts are still executed by the loaders for old config files.

```json
{
  "schema_version": 2,
  "scripts": {
    "lit_bolt_script": {
      "schema_version": 2,
      "id": "lit_bolt_script",
      "name": "lit_bolt script",
      "graph": {
        "nodes": {
          "n0001": { "kind": "event_cast", "pos": [40.0, 40.0], "inputs": {} },
          "n0002": {
            "kind": "call",
            "pos": [360.0, 40.0],
            "function": "spawn_projectile",
            "call_kind": "api",
            "inputs": {
              "arg0": { "kind": "str", "value": "fire_orb" },
              "arg1": { "kind": "call", "name": "cast_x", "args": [] },
              "arg2": { "kind": "call", "name": "cast_y", "args": [] },
              "arg3": { "kind": "call", "name": "aim_angle", "args": [] },
              "arg4": { "kind": "number", "value": 600 },
              "arg5": { "kind": "number", "value": 10 },
              "arg6": { "kind": "str", "value": "fire" }
            }
          }
        },
        "links": [
          { "from": "n0001", "from_port": "exec_out", "to": "n0002", "to_port": "exec_in" }
        ],
        "next_id": 2
      },
      "functions": {}
    }
  }
}
```

### Graph model

- `nodes` is a map of node id to node. Node ids are generated as `n0001`, `n0002` and sorted
  lexicographically for deterministic execution. Node positions are stored in `pos` so graph
  layout runs through presets and Apply.
- `links` list output-to-input connections. Outputs can fan out to many links. Each input has at
  most one incoming link; connecting a new link replaces the old one. Links cannot create cycles.
  Exec outputs must connect to exec inputs; value outputs to value inputs.
- Node `kind` values:
  - Events (any number allowed in the main graph): `event_cast`, `event_tick`, `event_hit`,
    `event_expire`. Every matching event node runs when that event fires.
  - Functions: `function_entry` (one per function graph, exposes value outputs `param0`,
    `param1`, ... and `exec_out`), `return`.
  - Flow: `call`, `let`, `set`, `change`, `if` (branches count + `cond0`..`condN` inputs and
    `then0`..`thenN` / `else` outputs), `repeat`, `while`, `for_each`, `wait`, `break`,
    `continue`.
  - Values (no exec pins): `const_number`, `const_bool`, `const_string`, `var`, `unary`,
    `binary`, `ternary`, `query`, `value_call`.
- `inputs` maps value input port ids to inline default expressions. Value port ids are `arg0`,
  `arg1`, ... for call/query/value_call nodes (named from the API signature or function params),
  and `cond`, `cond0`..., `value`, `left`, `right`, `then`, `else`, `count`, `list`, `seconds`.
  A linked input uses its source; an unlinked input evaluates its inline expression.
- `functions` maps function id to `{ id, name, params, graph }`. Call nodes use
  `call_kind: "function"` and `function: <function id>`. Custom functions are also callable from
  inline expressions by function name.
- Execution order: per event trigger, every matching event node runs in node id order with a
  fresh scope, step budget 100000 and call depth 64. Fan-out runs outgoing links in link order.
  Loop bodies execute their `body` links per iteration and handle break/continue/return.
- Unreachable or disconnected nodes are kept in JSON and never executed.

## Script API

Names are identical in the editor registry (`src/script/api.rs`) and both loaders (`GraphVm.cs`,
`ScriptVm.cs` and the per-game host). Argument labels in nodes use the names from the API
signature or the custom function parameter list.

Queries: `self_x()`, `self_y()`, `cast_x()`, `cast_y()`, `self_hp()`, `self_mp()`, `self_sp()`,
`self_facing()`, `aim_angle()`, `time()`, `hit_target()`, `rand(min, max)`, `rand_int(min, max)`,
`abs(x)`, `clamp(x, lo, hi)`, `min(a, b)`, `max(a, b)`, `sin(deg)`, `cos(deg)`, `sqrt(x)`,
`dist(x1, y1, x2, y2)`, `angle_to(x1, y1, x2, y2)`, `enemy_list()`, `enemy_alive(id)`,
`enemy_x(id)`, `enemy_y(id)`, `enemy_hp(id)`, `enemy_distance(id)`, `list_len(list)`,
`list_get(list, index)`.

`cast_x()` and `cast_y()` return the spell cast trigger point (hand or cast origin) so
projectiles do not spawn inside terrain at the caster's feet.

Commands: `spawn_projectile(kind, x, y, angle, speed, damage, element)`,
`spawn_effect(kind, x, y, angle, scale)`, `damage_area(x, y, radius, damage, element)`,
`damage_enemy(id, damage, element)`, `heal(amount)`, `apply_buff(id, duration)`,
`teleport(x, y)`, `dash(angle, speed)`, `set_cooldown(seconds)`, `cancel_spell()`,
`play_sound(name)`, `debug(value)`.

Elements are `blunt`, `slash`, `poison`, `fire`, `lightning`, `holy` and `arcane`. Angles are in
degrees.

Event firing in the loaders: `cast` runs synchronously when the spell is cast. Active cast
instances run `tick` each game update, `expire` once when the caster dies or disappears, and
`hit` once per cast and enemy when a cast-owned projectile, particle effect or direct damage
command (`damage_area` or `damage_enemy`) damages that enemy. `hit_target()` returns that enemy
id during `hit` and `-1` in other events. Hit events may spawn further cast-owned projectiles and
direct damage, which re-enter the hit pipeline under the per-event step and depth budgets and a
loader hit chain limit. Repeated damage ticks from the same projectile on an already hit enemy do
not fire `hit` again for that cast.

## skilltree_ext.json (schema version 1)

Salt and Sanctuary skill tree extensions keyed by node name or `name@index`, stored in the preset
root next to the binary `skilltree/data/<variant>/skilltree.zsx` overrides (those live in the
preset `assets` folder and deploy under the loader override root). Duplicate node names use
`name@index` keys so each node can be extended individually; the loader resolves `name@index`
before falling back to a plain `name` key. Plain `name` keys still apply to every node with that
name. The editor writes `name@index` automatically for nodes whose name is not unique.

```json
{
  "schema_version": 1,
  "nodes": {
    "sword_1": {
      "max_level": 3,
      "affixes": [
        { "rank": 2, "eid": "ADD_MAX_HP", "value": "25", "duration": "0", "property": "0" }
      ]
    }
  }
}
```

- `max_level` is optional. When set and positive it replaces the game's computed max unlock rank
  for that node. Vitality (node type 33) and Luck (node type 34) default to max rank 5 in the
  loader when `cost <= 1` and no override is set.
- `affixes` is optional. Each entry applies at `rank` (1-based unlock rank) and carries the affix
  `eid`, `value` expression, `duration` and `property` fields. Empty or invalid entries are
  skipped by the loader. The loader parses and caches these entries for the affix phase.
- Later enabled presets replace earlier entries for the same key. An empty node object removes an
  earlier extension during merge. Node operations that rename a node migrate its extension key,
  and deleting a node leaves its extension for validation to flag.
- Node types 29-32 (Creed 1-4), 33 (Vitality) and 34 (Luck) are stored and validated by the
  editor. The loader applies max levels and tracks Vitality/Luck in the runtime stat array.
  The charsheet fields `healthPerVit` and `dropratePerLuck` turn them into health and drop rate. CREED 1-4 item increases are limited by
  the save's 4-entry creed unlock table; see Findings section 40.

The binary override `skilltree/data/<variant>/skilltree.zsx` keeps its own background image
layers in the trailing `imgs` block for both variants. SaS1Resalter captures both arrays during
`SkillTree.ReadTree` and swaps `SkillTree.imgs` on mode changes, so Enhanced and Classic
background edits stay independent in game.

### Salt and Sacrifice max rank

SaS2 uses the same file name and schema in `BepInEx/config/amione.SaS2Resalter/`. `max_level`
(1 to 99) is used for stat nodes, types 0 to 8, and `affixes` give bonuses per rank. Keys are the
node name or `name@index`. Set it in the Skill Tree inspector under max rank. SaS2Resalter
replaces the limit of 5 in `SkillTree.GetCanUnlock` and adjusts the rank pips; nodes without an
entry keep the game's behavior.

A node whose value is above 1 gives that value once in the game. With a `max_level` entry every
rank adds it. Ranks are
stored in the save as the game's own integers: without the mod, a save with a higher rank still
loads, keeps the stat points and can refund them, but cannot add ranks past 5.

## map/data/<variant>/fortress.zax (binary, SaS1)

The Map tab stores the edited map in the preset assets as `map/data/enhanced/fortress.zax` or
`map/data/classic/fortress.zax` and Apply copies it to the SaS1Resalter override root; a later
enabled preset replaces an earlier one. The file uses the game's `.zax` layout (19 visual layers,
entity layer 19, collision and area run-length grids, sequences, no flip byte). SaS1Resalter
redirects `FileMgr.Open` for the map; if the override fails to load, the loader logs the error,
reads the game map instead and skips that override until a new file is written.

## rules/charclass.json (schema version 1)

Salt and Sanctuary starting class overrides keyed by the stable class key:

`knight`, `mage`, `paladin`, `thief`, `chef`, `cleric`, `pauper`, `hunter`.

Only classes that differ from vanilla are stored in `classes`. New classes are appended after
the eight vanilla classes from the ordered `custom_classes` list. The preset keeps the file at
`rules/charclass.json` and Apply writes it to
`BepInEx/config/amione.SaS1Resalter/rules/charclass.json`.

```json
{
  "schema_version": 1,
  "classes": {
    "knight": {
      "titles": ["Knight", "", "", "", "", "", "", "", "", "", "", "", ""],
      "helm": "",
      "armor": "stag_armor",
      "gloves": "stag_gloves",
      "boots": "stag_boots",
      "loadout": [
        ["sword", "shield_banner", ""],
        ["sword", "", ""]
      ],
      "consumables": ["", "", "", "", "", ""],
      "incantations": ["", "", "", "", "", ""],
      "rings": ["", "", "", ""],
      "starting_skills": [0, 50],
      "starting_level": 3
    }
  },
  "custom_classes": [
    {
      "key": "hero",
      "titles": ["Hero", "", "", "", "", "", "", "", "", "", "", "", ""],
      "helm": "",
      "armor": "stag_armor",
      "gloves": "",
      "boots": "",
      "loadout": [["sword", "", ""], ["", "", ""]],
      "consumables": ["", "", "", "", "", ""],
      "incantations": ["", "", "", "", "", ""],
      "rings": ["", "", "", ""],
      "starting_skills": [0, 50],
      "starting_level": 1
    }
  ]
}
```

- `titles` has 13 language slots. An empty slot keeps the game's vanilla localized
  title for that language.
- `loadout` is two rows of mainhand, offhand and charm.
- `consumables` and `incantations` each have 6 hotbar slots. Entries are loot item names
  with an optional `/count` suffix such as `waterpot/5`.
- `rings` has 4 starting ring slots.
- `starting_skills` stores two skill node ids; `-1` is an empty slot. The save format only
  has room for two class unlocks, so extra starting skills cannot be persisted.
- `starting_level` is applied to new characters created with the class.
- Later enabled presets replace earlier entries for the same class key or custom class key.
  An empty class object removes an earlier vanilla override or custom class during merge.
  Custom classes keep their list order and are appended after the eight vanilla classes.
- The loader applies the file after `ClassCatalog.Init`, appends `custom_classes` after the
  eight vanilla classes, falls back to vanilla when the file is missing or invalid, and
  reloads it from the main menu. With more than 8 classes the SelectClass menu draws one vertical
  list with up to 10 visible rows and mouse wheel scrolling.
- Salt and Sacrifice uses the same file name and keys from its own loader root:
  `BepInEx/config/amione.SaS2Resalter/rules/charclass.json`. Its class entries use the SaS2
  fields: `titles` (13 slots, empty keeps the vanilla localized name), `helm`, `armor`,
  `gloves`, `boots`, `weapon`, `ranged`, `ammunition`, `ring1`, `ring2`, `amulet`, `dagger`
  (11 loot item names), `consumables` (5 slots, item names), `stats` (9 starting stats in
  order str, dex, vit, will, end, arcana, conviction, resolve, luck) and `starting_skills`
  (3 class skill node ids, `-1` for empty). The eight vanilla keys are `assassin`, `cleric`,
  `fighter`, `duelist`, `highblade`, `paladin`, `ranger`, `sage`. Custom classes use the same
  `custom_classes` list with a stable `key` and are appended after index 7. The loader resolves
  item names through `LootCatalog.GetLootIdxOrNegative`, clamps skill ids to the loaded tree,
  keeps the previous valid data on invalid JSON, and hot-reloads from the main menu.

## spell_assets.json and rules/texturelist.json (schema version 1)

`rules/texturelist.json` registers custom texture names. Each entry has an optional `file` (PNG
stem under `textures/`, defaulting to the entry name), `description` and `sprite_reference`.
When `sprite_reference` names a vanilla texture, SaS1Resalter registers the new name in the game
texture dictionary at startup and clones the reference texture's sprite cells and type, with
the custom PNG as the image. That lets weapons, armor, shields, monsters and scripts use the
new texture name. Entries without a `sprite_reference` remain script VFX textures only.

```json
{
  "schema_version": 1,
  "textures": {
    "serrated_sword": {
      "file": "serrated_sword",
      "description": "Custom sword texture",
      "sprite_reference": "sword_katana"
    },
    "spell_fire": { "file": "spell_fire", "description": "Fire sheet" }
  }
}
```

`spell_assets.json` defines script VFX sprite sheets. `texture` names a `rules/texturelist.json`
entry or a vanilla texture name overridden by `textures/<name>.png`. `spawn_effect(kind, x, y,
angle, scale)` plays a matching sheet in order at `fps`; `looping` repeats it, otherwise it ends
after the last cell. Unknown sheet names fall back to the vanilla particle effect. Cell
`origin_x` and `origin_y` are the pivot inside the cell.

```json
{
  "schema_version": 1,
  "sheets": {
    "fire_burst": {
      "texture": "spell_fire",
      "fps": 12.0,
      "looping": false,
      "cells": [
        { "name": "0", "x": 0, "y": 0, "width": 64, "height": 64, "origin_x": 32.0, "origin_y": 32.0 }
      ]
    }
  }
}
```

Later enabled presets replace earlier entries; an empty object removes an earlier entry. Empty
files are removed from the loader config on Apply. Loaders parse and cache both files, load PNGs
from `textures/`, redraw active sheets in the additive particle pass, and keep previous valid
data on parse errors.

### New texture names in Salt and Sacrifice

SaS2Resalter registers `sprite_reference` entries after `Textures.Init`, so the new name can be
used as the Texture of an item, monster or cosmetic. The entry needs
`textures/<file>.png`, laid out like the referenced sheet; without it the name is not
registered and the game draws its fallback texture. A name the game already has is never
replaced this way, and a reference may be another custom entry. The sheet is loaded on first
use. Entries added while the game runs register when a menu is open outside a mission; changed
or removed ones need a restart. In the editor, add them in Spells -> Spell Assets. Names live
only in mod data, never in saves.

## rules/creeditems.json (schema version 1)

Salt and Sanctuary creed definitions keyed by creed id (`"1"` through `"9"`). The save stores
only four creed unlock rows per creed, so `consumables` keeps four entries; Desalinated
six-slot files keep the first four.

```json
{
  "schema_version": 1,
  "creeds": {
    "1": {
      "id": 1,
      "alt_monster_str": "_iron",
      "consumables": ["roll", "mana_crystal", "buff_sanclit", "horn_sanc_will"]
    }
  }
}
```

Later enabled presets replace earlier entries for the same key. An empty object removes an
earlier entry during merge. The loader applies the file in a `Creeds.Init` postfix, keeps
vanilla values for missing or invalid entries, keeps the previous valid file on parse errors,
and hot reloads from the main menu by re-running `Creeds.Init`.

## rules/letterscaling.json (schema version 1)

Stat scaling letter thresholds for the item tooltip letter. Keys are `S_Tier`, `A_Tier`,
`B_Tier`, `C_Tier`, `D_Tier` and `E_Tier`; a scaling value at or above a threshold shows that
letter. The sidecar uses the Desalinated tier keys and values.

```json
{
  "schema_version": 1,
  "entries": {
    "S_Tier": 3.75,
    "A_Tier": 3.125,
    "B_Tier": 2.5,
    "C_Tier": 1.875,
    "D_Tier": 1.25,
    "E_Tier": 0.001
  }
}
```

Missing keys keep the vanilla thresholds (3.0, 2.5, 2.0, 1.5, 1.0, 0.0). An entry with a
value of zero or less removes an earlier preset entry during merge. The loader replaces the
inline letter formula in `InvPicker.DrawItemInfo` with the configured thresholds, falls back to
vanilla when the file is missing or invalid, and hot reloads from the main menu.

Salt and Sacrifice uses the same file under `BepInEx/config/amione.SaS2Resalter/`. Its vanilla
thresholds are S 4.2, A 3.5, B 2.8, C 2.1, D 1.4 and E above 0. SaS2Resalter replaces
`PlayerItem.ScalingToString`, reads the file at startup and re-checks it while a menu is open
outside a mission.

## rules/lootupgrades.json (schema version 1)

Named upgrade groups, matching the Desalinated `lootupgrades.sjson` shape. Each group has an
arbitrary list of material levels and an optional `items` list. When `items` is empty the group
applies to every upgradeable item in the material family of its materials; when it is set the
group applies only to those item names.

```json
{
  "schema_version": 1,
  "groups": {
    "soldier": {
      "materials": [
        { "name": "white_spark", "req_count": 1, "salt_cost": 250 },
        { "name": "white_nova", "req_count": 1, "salt_cost": 10000 }
      ],
      "items": []
    }
  }
}
```

A group with no materials removes an earlier group during merge. Explicit per-item rules from
the Shop editor (`upgrade_rules.txt`) take precedence; group rules are the fallback for items
without an explicit rule. The number of levels sets the item's maximum upgrade rank;
`upgrade_rules.txt` levels are no longer limited to seven. The loader reads both files, keeps
the previous valid data on parse errors, resolves named groups against the loaded material
catalog, and patches upgrade max rank, upgrade material lookup, item names above +VII and the
upgrade compare preview.

### Salt and Sacrifice

SaS2 uses the same file under `BepInEx/config/amione.SaS2Resalter/` with its own meaning. `materials[n]`
is the upgrade from +n to +n+1. The game stops at +10. A group with more than ten entries raises the
limit of its items to the number of entries. Above +10 a blank entry repeats the material and count
of +9 to +10. Saves stay valid without the loader, which then counts such an item as +10. Online,
both players need the same loader and preset. A blank `name` keeps the game's material, `req_count` 0
keeps the game's count, and an omitted `req_count` is 1. `salt_cost` is ignored because SaS2
upgrades take materials only. A group that lists an item wins over groups with no items, which
apply to every weapon, armor and ranged item. Among matching groups the first name in ordinal
order is used. An unknown material name keeps the vanilla material and logs once.

```json
{
  "schema_version": 1,
  "groups": {
    "swords": {
      "materials": [{ "name": "", "req_count": 3 }],
      "items": ["some_sword"]
    }
  }
}
```

SaS2Resalter patches `LevelEnhance.GetLootStr` for the material. Counts are applied by rewriting
the four callers of `LevelEnhance.GetMatCount`; if any of them cannot be patched, all counts
stay vanilla.

## rules/projectiles.json (schema version 1)

Changes to built in projectiles under `projectiles`, keyed by catalog id, and clones under `custom`, keyed by the name weapons select.
An entry names its particle with `side`, `particle` and `flags`, and stores only changed values: `speed`, `gravity` (with the game's `base_gravity`), `lifetime`, `size`, `damage`, `element`, `pierce` (`pierce` or `never`), `pierce_kept`, `on_hit` and `on_expire`.
A custom entry also has `base`, `spawn_flags`, `base_speed`, `layer` and `script_id`, which points into spell_scripts.json.
A ranged weapon or throwable fires a custom projectile through `fields.shoots` in item_ext.json.

On Salt and Sacrifice `flags` is the particle's aux value, which picks the kind of a ranged shot, the elements are physical, fire, cold, poison, light and dark, and an `effect` effect names a custom projectile.
A projectile's Pierce or Never overrides magic_pierce.json.

## Desalinated importer

Manager -> Import Desalinated Folder reads a Desalinated 3.0 or 2.1 gamedata folder and creates
a new available SaS1 preset. It maps the SJSON files into the sidecars documented here,
converts loot and skill tree data to their binary formats, and writes unsupported keys into an
import report shown in Manager. Credentials are not read; only the local mod data folder is
used.

## item_ext.json (schema version 1)

Extended item fields and affix lists keyed by the loot item's internal name. The `fields` map
uses Desalinated names for data the binary loot catalog cannot hold:

- Weapons: `weaponSpellDamage`, `weaponShieldLink`, `StatScalingPhysical`,
  `StatScalingElemental`, `requirements`, `transmutePath`, `swooshColors`
- Shields: `parryTime`, `parryAnim`, `equipReqs`, `transmutePath`
- Armor: `cosmeticFlag`, `requirements`, `transmutePath`
- Rings and charms: `charmTexture`
- Consumables: `type`, `actionEffect`, `missileSpeed`, `focusCost`, `staminaCost`,
  `consumeDepletes`, `itemDamage`, `statScaling`, `equipReqs`
- Magic: `actionEffect`, `missileSpeed`, `focusCost`, `staminaCost`, `balanceType`,
  `balanceValue`, `spellDamage`, `statScaling`, `equipReqs`

`affixes` holds the item affix list (`eid`, `value`, `duration`, `property`). The editor offers
an eid picker with Desalinated descriptions, a value expression field validated by the shared
evaluator, keyword reference, resets and modified markers.

```json
{
  "schema_version": 1,
  "items": {
    "sword": {
      "fields": {
        "weaponSpellDamage": 2.0,
        "weaponShieldLink": "WeaponBlockHeavy_Base",
        "StatScalingPhysical": { "strength": 0.5, "dexterity": 2.0, "wisdom": 0.0, "magic": 0.0 }
      },
      "affixes": [
        { "eid": "MULT_ALL_TYPE_ATK", "value": "0.1", "duration": "0", "property": "0" }
      ]
    }
  }
}
```

Later enabled presets merge item fields field by field (nested objects by key, `null` removes
a field), replace the affix list when provided and remove the item entry when both fields and
affixes are empty. SaS1Resalter reads item affixes into the affix runtime and reads
`fields.actionEffect` into the action effect runtime. Items without item_ext affixes stay on
the vanilla flag and special path, so unmodified items behave identically and nothing is
applied twice. Affix hooks cover stats, HP/MP/SP pools and regen, run speed, defense types,
physical and magic attack damage, stagger attack and knockback, on-hit attack and spell
HP/MP/SP/salt/poison/projectile/elemental balance triggers, block/parry/get-hit/kill
triggers, parry duration, thorns, potion and buff effects on item use, charge damage and
stamina cost, global stamina cost, spell focus cost, item find, gold, salt and fall damage
reduction. Attack speed, cast speed, roll and charge animation speed, reach, charge reach,
attack slide, melee/ranged/spell crits, stagger recovery and defense, ON_FALL_NO_DEATH, wound
and fatigue bars and cost reductions, body-part damage multipliers, elemental balance, barrage
hits, piercing projectiles, item drop chance, gore, extra light, thorns, projectile reflection,
weapon missile and gunblade overrides, ally potion effects, mana-hit, fountain and the ICON_*
HUD status overlays are also wired. Projectile triggers resolve their property through built-in
action effects. Active potion and enchant buffs are tracked with their affix duration and
merged into affix totals while active. Item fields other than actionEffect still need
dedicated game hooks.

### Salt and Sacrifice

SaS2Resalter reads only `affixes`, and only their `eid` and `value`. Bonuses come from worn
items: armor, the melee weapon in hand, the ranged weapon, talismans and artifacts. The same item
worn twice counts once, and passive stat bonuses add to talisman and artifact stats. Besides the
passive stats, pools, run speed, parry window and fall damage, it supports regeneration per
second (`ADD_HP_REGEN`, `ADD_MP_REGEN`, `ADD_SP_REGEN`) and event bonuses ending in `_HIT`,
`_KILL`, `_PARRY`, `_BLOCK` and `_GETHIT`: `ADD_HP_`, `ADD_MP_`, `ADD_SP_`, `ADD_SALT_` and
`ADD_GOLD_` (silver) for each, the `ADD_*_HIT_PERCENT` shares of damage dealt, poison on the
enemy (`ADD_POISON_BUILDUP_HIT`, `ADD_POISON_PARRY`, `_BLOCK`, `_GETHIT`), poison on yourself
(`ADD_PLAYER_POISON_HIT`, `_KILL`, `_BLOCK`) and `MULT_THORNS_BLOCK` and `_GETHIT`. Melee and
spell hits are not told apart, unlike Sanctuary's `_ATK` and `_SPELL` ids. Lingering damage does
not count as a hit. In co-op every machine grants its own player, so both need the same loader
version and preset.

The same ids work in three more places. A consumable's rows apply to whoever uses it, for
`duration` seconds (a number or formula, 30 when empty or 0), and using it again restarts the
time. `rules/charactersheet.json` `groups.charAffixes` applies to every character.
`skilltree_ext.json` node `affixes` apply from the row's `rank` on.

The passive ids are:

| Group | Ids |
|---|---|
| Pools | `ADD_MAX_HP`, `ADD_MAX_MP`, `ADD_MAX_SP`, `MULT_MAX_HP`, `MULT_MAX_MP`, `MULT_MAX_SP`, `ADD_EQUIP_LOAD` |
| Attack | `MULT_ALL_TYPE_ATK`, `MULT_MELEE_ATK_DAM`, `MULT_RANGED_ATK_DAM`, `MULT_RUNIC_ATK_DAM`, `MULT_ALCHEMY_DAM`, `MULT_ATK_SPEED`, `MULT_ATK_SLIDE` (1 adds 300 speed as an attack starts), `MULT_STAGGER_ATK`, `MULT_MELEE_ATK_REACH`, `MULT_STAM_COST` (negative is cheaper), `MULT_RAGE_GAIN`, `CHANCE_FREE_AMMO` |
| Damage against | `MULT_DAM_VS_MAGES`, `_MINIONS`, `_UNDEAD`, `_MOBS`, `_GUARDIANS`, `_HAZEBURNT`, `_PLAYERS`. The game ignores these when the sum is a penalty. |
| Defense | `ADD_PHYS_DEF`, `ADD_FIRE_DEF`, `ADD_COLD_DEF`, `ADD_POISON_DEF`, `ADD_LIGHT_DEF`, `ADD_DARK_DEF`, `ADD_ELEM_DEF`, `ADD_ALL_DEF`, `ADD_STAGGER_DEF` (poise), `MULT_DAM_REDUCTION` |
| Recovery | `MULT_SP_REGEN`, `MULT_POISE_REGEN` |
| Loot | `ADD_MORE_ITEMS`, `MULT_MORE_GOLD` (silver), `MULT_MORE_SALT`, `MULT_SILVER_SAVE`, `MULT_SALT_SAVE` |

### Damage variation (both games)

The affixes `MULT_DAM_VAR_PLUS` and `MULT_DAM_VAR_MINUS` (fractions) and `ADD_DAM_VAR_PLUS` and `ADD_DAM_VAR_MINUS` (damage points) set how far one hit may roll above and below its damage.
Each value takes a number or an expression, and values from several items add up.
The roll happens once per hit and target, before the target's defense, and not on lingering damage ticks.
On Salt and Sanctuary an item with variation replaces the global weapon variance for that hit.

### Salt and Sacrifice weapon stats

`fields` of a melee or ranged weapon may also hold `stamina_cost` and `poise_damage` (absolute values that win over `rules/weaponclasses.json`), `attack_speed`, `reach` and `cast_speed` (multipliers from 0.25 to 3) and `attack_on_parry` (true starts the weapon's light attack after a parry).
Ranged weapons use only `stamina_cost` and `attack_speed`.
An absent field keeps the game's value.

## rules/charactersheet.json (schema version 1)

Desalinated character sheet groups keyed by group name. The editor includes `charStats`,
`scalingRules`, `sanctuary`, `items`, `upgrades`, `skillTree`, `blockRules`, `stamina`,
`mobility`, `chargeAttacks`, `WoundsAndFatigue`, `stagger`, `deathRespawn` and `fallDamage`
from the Desalinated 3.0 Vanilla data set, plus `charAffixes` and a legacy `formulas` group.

```json
{
  "schema_version": 1,
  "groups": {
    "charStats": { "health": 125.0, "maxLevel": 549.0 },
    "deathRespawn": {
      "Respawn_StartingLocation": { "X": 3377.0, "Y": 4951.0 }
    },
    "charAffixes": [
      { "eid": "ADD_MAX_HP", "value": "10", "duration": "0", "property": "0" }
    ],
    "formulas": {
      "CharHealthPool_Formula": "lvl > 40 ? (2 * (40 + 0.5 * (lvl-40)) + 100) : lvl*2 + 100"
    }
  }
}
```

Later enabled presets merge groups field by field and nested coordinate objects by axis; later
values win, `null` removes a field, an empty object/array removes a group or nested object, and
arrays such as `charAffixes` replace earlier arrays. Only values that differ from vanilla are
stored. Legacy `formulas` strings from 2.1 mods are parsed and evaluated with the shared value
expression evaluator; identifier keywords include `vala` and `valb`.

Runtime consumption in SaS1Resalter reads the file at startup and reloads it at the main menu.
Every hook is a pass-through when its fields are absent. Wired fields are base stats, health,
focus, stamina, drop rate, equip load, softcap and softercap ratios, CustomDualStatsOn
softcaps, heathPerLevel, healthPerVit, defensePerLevel, focusPerWill, staminaPerWill,
dropratePerWill, dropratePerLuck, loadPerEnd, maxLevel, upgrade toggles and MaxItemRank,
Wounds_DamageRatio, Wounds_MaximumHP, Fatigue_StaminaRatio, Fatigue_MaxSP,
StaminaCanGoNegative, run speed and roll thresholds, Melee_DamageRatio, Death_GoldLossRatio,
respawn coordinates, the fall_Pain/fall_LedgePain/fall_GreaterPain ratios,
items.DisableTwohandStaggerBoost, items.DisableTwohandStrengthBoost,
blockRules.BlockStaggerStaminaMultiplier and BlockBaseStaminaCost, the stamina regen and
dodge/jump/blockjump/dart brand cost fields, charge Melee_StaggerRatio, Melee_StaggerBonus
and Melee_ShieldBreakerPoiseBonus, Bow_BowsUseChargeup and Bow_DamageRatio,
stagger.Stagger_KnockbackRatio and sanctuary RedPotions, BluePotions, CreedItemOne through
CreedItemFour and NPCSanctuaryMultiplier. charAffixes feed the affix runtime and the three
multiplicative flags select the affix stacking mode. Also wired: skillTree.ClassSkillsGiveStats,
BlockDamageAbsorbedByStamina, BlockStaminaDamageOverflowRatio, ShieldAddsDefense,
BlockIsDirectional, ArmorBenefitsBlock, BlockStaminaRegenPause, Bow_ArrowDistanceRatio,
Bow_BowAimDurationRatio, Melee_StaminaRatio, Stagger_DurationRatio, Stagger_BigHitPoiseRatio,
Stagger_BigHitWeightRatio, stagger monster decay and duration rules and fall_DeathAltPain
(used with ON_FALL_NO_DEATH).

### Salt and Sacrifice

SaS2 uses the same file under `BepInEx/config/amione.SaS2Resalter/` with its own field table.
There are no affixes or formulas. A missing field keeps the game's value and a negative or out
of range value is ignored.

| Group | Field | Vanilla | Meaning |
|---|---|---|---|
| charStats | health | 83 | Base health |
| charStats | stamina | 62 | Base stamina |
| charStats | focus | 10 | Base focus |
| charStats | equipload | 14 | Base carry capacity |
| scalingRules | Stats_Softcap | 40 | Stat value where scaling slows |
| scalingRules | Stats_SoftcapRatio | 0.25 | Value of each point past the softcap, also for weapon softcaps |
| scalingRules | healthPerVit | 2 | Health per softcapped vitality point |
| stamina | Regen | 35 | Base stamina per second |
| mobility | RunSpeed_BaseSpeed | 450 | Run speed |
| parry | Parry_Window | 0.15 | Parry window in seconds |
| deathRespawn | Death_XPLossRatio | 1.0 | Share of the vanilla experience loss, 0 to 1 |
| deathRespawn | Death_SilverLossRatio | 0.5 | Share of silver lost, 0 to 1 |
| shop | SellRatio | 0.5 | Sell price as a share of cost; fixed trade-in items are unchanged |
| fallDamage | fall_Threshold | 800 | Fall height without damage |
| fallDamage | fall_Divisor | 3000 | Health share lost is (height - threshold) / divisor, above 0 |

Stamina regen, run speed, parry window and fall damage only change player characters. The
weapon softcap overload keeps each weapon's own cap; only the ratio applies.

## rules/globals.json (schema version 1)

Global combat rules grouped by Desalinated group name. The editor covers `damageRules`,
`defenseRules`, `staggerMonsterRules`, `defiledFlaskRules`, `poisonDamageRules`,
`fireDamageRules`, `lightningDamageRules` and `arcaneDamageRules`. Values may be booleans or
numbers and are merged field by field across enabled presets; later values win, `null` removes
a field, and an empty group object removes the group.

```json
{
  "schema_version": 1,
  "groups": {
    "damageRules": {
      "UsePlayerWeaponVariance": false,
      "EnemyAtkVariance_Val": 0.25
    }
  }
}
```

Runtime consumption in SaS1Resalter reloads at the main menu. Wired fields:
defenseRules.ArmorDefenseDivisor for armor damage reduction, ArmorPoiseDivisor for shield
poise, UseEnemyEvade and MaxEvadeChance, damageRules UsePlayerWeaponVariance (±10 percent
assumption), UseEnemyDamageVariance and EnemyAtkVariance_Val, defiledFlaskRules
DefiledBonusDamageRatio and DefiledResistFactor, fireDamageRules FireBurstDamRatio_Val and
FireDotRatio_Val, lightningDamageRules LitBurstDamRatio_Val, LitDotRatio_Val and
LitDrainStaminaRatio_Val, poisonDamageRules.PoisonDotRatio_Val,
PoisonBaseBuildup_Val, PoisonBurstDamRatio_Val and PoisonDuration_Val, fireDamageRules
FireDotDuration_Val and FireBonusWoundsRatio_Val, lightningDamageRules LitDotDuration_Val,
arcaneDamageRules ArcaneBurstDamRatio, ArcaneDotRatio, ArcaneDotDuration and
ArcaneAddFatigueRatio, damageRules.BuffsIgnoreBlock and staggerMonsterRules
Stagger_EnemyPoiseBreakResetRatio, Stagger_EnemyKnockbackRatio, Stagger_EnemyPoiseResetDecayTime
and Stagger_EnemyDurationRatio.

### Salt and Sacrifice

SaS2 uses the same file under `BepInEx/config/amione.SaS2Resalter/` with its own groups. The
rules apply to players and monsters. `defenseRules.ArmorDefenseDivisor` (vanilla 100, at least
1) is the divisor in `HitManager.GetAdjustedDamage`: damage is multiplied by
`divisor / (divisor + defense)`, so a higher value weakens armor.

The other groups hold ratios on the game's numbers, 1.0 being vanilla:

| Group | Status | Fields |
|---|---|---|
| poisonRules, frozenRules, fungusRules, shockedRules, cursedRules | Built up damage over time | DamageRatio, DurationRatio, BuildupRatio, ThresholdRatio |
| burningRules, electrifiedRules, chilledRules | Immediate damage over time | DamageRatio, DurationRatio |
| confusedRules | Built up confusion | DurationRatio, BuildupRatio, ThresholdRatio |

`DamageRatio` scales the total damage of the effect, `DurationRatio` (at least 0.05) spreads it
over more or less time, `BuildupRatio` scales how fast the bar fills and `ThresholdRatio` how
much is needed. SaS2Resalter patches `CharBuff.SetBuff` and `CharBuff.GetBuildThresh`.

## rules/hitstable.json (schema version 1)

Per-trigger hit values keyed by trigger name. `damage_percent` is stored as percent points
(100.0 means 100%, matching the P0 contract fixture); the other fields are Desalinated
`staggerAdd`, `staminaCost`, `staminaCostOneHand` and `staminaRegenFreeze` values. A stamina
cost of -1 disables the stamina cost.

```json
{
  "schema_version": 1,
  "triggers": {
    "TRIGGER_SLASH_LIGHT": {
      "damage_percent": 150.0,
      "stagger_add": 20.0,
      "stamina_cost": 12.0,
      "stamina_cost_one_hand": 10.0,
      "stamina_regen_freeze": 1.5
    }
  }
}
```

Later enabled presets replace rows for the same trigger name. A default/empty row removes an
earlier row during merge. Missing fields in a partial row default to a neutral 100 percent
damage row. SaS1Resalter embeds the vanilla trigger rows and reloads the file at the main
menu. damagePercent and staggerAdd scale the vanilla melee result by the ratio between the
configured value and the vanilla trigger default. staminaCost, staminaCostOneHand and
staminaRegenFreeze replace the trigger switch values in CharTrigs.UpdateTrigs before the
vanilla modifiers run. A missing or invalid file keeps the vanilla values exactly.

## rules/weaponclasses.json (schema version 1)

Salt and Sacrifice stamina cost and poise damage per weapon class, edited in the Weapon Classes
tab. `weapons` is keyed by the weapon subtype number (`"0"` to `"22"`) or `"unarmed"`,
`ranged` by the ranged subtype number (`"0"` to `"8"`). Ranged classes take `stamina_cost`
only. A missing field keeps the game's value.

```json
{
  "schema_version": 1,
  "weapons": {
    "9": { "stamina_cost": 8.0, "poise_damage": 12.0 },
    "unarmed": { "poise_damage": 10.0 }
  },
  "ranged": { "3": { "stamina_cost": 6.0 } }
}
```

Later enabled presets replace earlier values field by field; an empty entry object removes an
earlier entry. SaS2Resalter patches `PlayerEquipment.GetEquipmentStamina`,
`GetMeleeAtkPoise` and `GetRangedStamina`. Artifact, weapon flag and stamina multipliers still
apply on top of the configured value.

## rules/magespawns.json (schema version 1)

Salt and Sacrifice only. Replaces the mages of roaming areas, hunts and bounty templates.

```json
{
  "schema_version": 1,
  "missions": {
    "w_village": {
      "targets": {
        "0": { "mage": "my_mage", "tier": 3, "ambush_rage": true },
        "4": { "off": true }
      }
    },
    "m_pyro": {
      "title": "Devour My Mage",
      "description": "A new threat.",
      "targets": { "0": { "mage": "my_mage", "objective": "My Mage Devoured" } }
    }
  },
  "minions_from": { "my_mage": "pyromancer" },
  "gauntlet": {
    "pool": { "pyromancer": { "mage": "my_mage" }, "cryomancer": { "off": true }, "umbramancer": { "always": true } },
    "extra": ["my_other_mage"],
    "tiers": { "5": { "0": "my_mage", "4": "umbramancer" } }
  }
}
```

`missions` is keyed by the mission names of `Missions/data/missions.zms`, and `targets` by the
position of the mage in that mission, starting at 0. Every field is optional and keeps the
game's value when missing. `mage` must be a monster with the Mage flag, otherwise the loader
logs it and keeps the vanilla mage. `tier` is 0 to 255. `off` leaves a slot empty and is ignored
for a mage the hunt needs. `ambush_summon`, `ambush_rage`, `eye_seeker` and `heart_seeker` turn
the matching target flags on or off. Texts replace every language.

Progress follows the vanilla mage of a slot: a replacement starts roaming, and opens its fated
hunt, once the mage it replaces was hunted. A mage without minions of its own summons those of
the mage it replaces or of a mage with the same character model, and `minions_from` sets another source. The path of a slot does not change.

`gauntlet` changes the mages of a gauntlet run. `pool` is keyed by the vanilla mage: `mage`
replaces it, `off` removes it and `always` adds it without its named hunt. `extra` mages are in the
pool from the start. `tiers` fixes the mages of single rounds, keyed by the start tier (0, 5, 10
and so on, one less than the game shows) and the round from 0 to 4. The vanilla pool is used when
fewer than 3 mages are left. The tier of a round cannot change, because the game tracks progress by it.

Merging replaces whole target and pool entries, merges fixed rounds one by one and joins the extra
mages, while `title` and `description` merge separately. Changes
load outside missions. Daily bounties that were already rolled keep their mages until the next
roll. In online co-op the host decides which mages
spawn, and custom mages need the same monster catalog for every player.

## charm_boosts.json and artifact_boosts.json expressions

Salt and Sacrifice talisman boosts (keyed by charm flag) and artifact boosts (keyed by artifact
field) sit in the loader config root. An entry may carry an `expression` that replaces its
`min`, `max` and static values. It uses the same unit as those values and is re-evaluated for
the wearing player, only while the flag or field is actually equipped.

```json
{
  "14": { "min": 10.0, "max": 10.0, "static_boost": false, "static_value": 10.0,
          "expression": "min(10 + lvl * 0.2, 30)" }
}
```

Keywords: `lvl`, `str`, `dex`, `vit`, `will`, `end`, `mag` (Arcana), `wis` (Conviction),
`luck`, `hp`, `mp`, `sp` (current pools), `gold` (silver) and `salt` (experience). Maximum
health, focus and stamina are not available because they read the boosts themselves and would
recurse. An expression that does not parse or uses another keyword leaves the game's own value
and logs once when the file is loaded. Negative results count as 0. Tooltips show the value for
the main player. Expression changes are picked up while a menu is open outside a mission.

## Shared value expression evaluator

The expression grammar and evaluator used by Desalinated affix and rule fields live in
`sas-parser/src/value_expr.rs` and in `ValueExpr.cs` in both loaders. Both implementations accept
numbers, keywords, arithmetic, comparisons, `and`/`or`/`not`, ternary expressions, parentheses
and `min`, `max`, `abs`, `sqrt`, `floor`, `ceil`, `round`, `clamp`, `pow`. Unknown keywords are
errors. The shared fixture `sas-parser/tests/fixtures/value_expr_vectors.json` is tested by the
Rust unit test and by both loader vector runners.

## Shared sidecar contract (P0)

Sidecars use `schema_version` 1 (`spell_scripts.json` uses 2), deterministic key ordering, tolerant parsing, per-file
error logging, previous-valid fallback and main-menu hot reload. `sas-parser::sidecars` holds the
shared serde models and frozen fixture `tests/fixtures/sidecar_contract.json` for `value_expr`,
`item_ext`, `charactersheet` (group map), `globals`, `hitstable` (trigger rows),
`creeditems`, `letterscaling`, `lootupgrades`, `randomizer` and map sidecar metadata.
Preset and Apply plumbing uses a shared ordered registry: later enabled presets merge per key,
empty objects remove earlier entries, disabled presets are excluded, stale deployed files are
removed, and sidecars without a dedicated editor are round-tripped through presets unchanged.

## randomizer.json (schema version 1)

`{"schema_version":1,"seed":0,"items":false,"enemies":false,"bosses":false,"keep_tiers":true}`.
A preset only carries the file when one of the three toggles is on. The loader does not use it:
Apply shuffles the deployed preset map, or the game map, and writes the result under the loader
override root. When several enabled presets carry the file, the later one wins.

### Salt and Sacrifice

Only `seed` and `items` are used. Apply shuffles the `drop` lines of map entities that also have a
`flag` line, over all maps in name order, and writes the changed maps to `Map/data/*.zax` in the
loader folder. Entities that share a flag get the same items. Key items, tools and names that are not
items stay.

Custom maps are part of the preset assets, in `assets/Map/data/<name>.zax`. The Map tab and Preset Info write them. The last enabled preset
with a map wins, and the randomizer shuffles the custom map. `applied_maps.json` in the loader folder
lists the maps Apply wrote, so the next Apply can remove them. Apply stops with an error when a map it
wants to write already has an override that is not on that list.

## Template presets (SaS1)

A template preset is an ordinary preset with no extra schema. It holds `loot.zlx`,
`monsters.zox` and, depending on the choices, `assets/skilltree/data/<variant>/skilltree.zsx`,
`skilltree_ext.json` (stats only, `max_level` 99 by `name@index`), `rules/globals.json`
(`damageRules.UsePlayerWeaponVariance`), `assets/map/data/<variant>/fortress.zax` and
`randomizer.json`. The content is derived from the game files by `src/templates.rs`.
