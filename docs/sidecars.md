# Sidecar files

Sidecars are JSON files for data the game's own files can't hold. Presets carry them, and Apply
merges the enabled presets and writes the result to the loader's folder:

- Salt and Sanctuary (SaS1): `BepInEx/config/amione.SaS1Resalter/`
- Salt and Sacrifice (SaS2): `BepInEx/config/amione.SaS2Resalter/`

Unless a section says otherwise:

- `schema_version` is 1.
- Presets merge per entry, and the lower one in the enabled list wins. An empty entry removes the one
  from an earlier preset.
- A missing field keeps the game's value.
- If a file is missing the loader uses vanilla values. If it can't be parsed, the loader logs an error
  and keeps the last valid data.
- SaS1 reloads changed files at the main menu. SaS2 reloads them while a menu is open outside a mission.

## Spells

### spell_defs.json

Keyed by the item's internal name.

```json
{
  "schema_version": 1,
  "spells": {
    "lit_bolt": {
      "script_id": "lit_bolt_script",
      "action_effect": "LitBolt",
      "focus_cost": 8.0,
      "stamina_cost": 18.0,
      "balance_type": "lit",
      "balance_value": 2.0,
      "notes": ""
    }
  }
}
```

Every field is optional, but a later preset replaces the whole entry.

- `focus_cost` replaces the spell's cost in the item. Weight, charms and affixes still change it.
- `stamina_cost` is the stamina a cast uses.
- `balance_type` is `fire`, `lit`, `blood` or `none`. Leave it out to keep the game's.
- `balance_value` is how far a cast moves the balance, which runs from 10 for fire to 10 for lightning. For
  `blood` it's the length of the buff in seconds.

Damage, speed and element are in [`rules/projectiles.json`](#rulesprojectilesjson). Old files can also hold
`spell_damage`, `missile_speed`, `scale_stat`, `damage`, `stagger` and `affixes`. Nothing reads those.

`script_id` is a key in `spell_scripts.json`. If it's empty, `action_effect` picks a built-in effect:

- **Spells:** LitBolt, LitBoltSingle, LitArc, FlashFire, FireBall, DarkCoil, DarkCoilSingle, DarkSwarm,
  DarkSwarmSingle, PoisonGas, PoisonGasInstant, HolyRay, Revive, LitBall, LitBarrage, LitStorm,
  DragonFire, WildFire, FlameBarrage, DarkReach, FlameGuardian, FlameOrbiters, HolyOrbiters,
  GuardianBlade, StaticGeist

The `actionEffect` field in `item_ext.json` takes these:

- **Consumables:** Sip, Crush, Eat, Rub, Enchant, Expunge_Enchant, Stomp, CallingHorn, WillHorn,
  CoopBell, Torch, EggWrath, CrystalSphere, BellReturn, BOTTLE_MSG, BloodPot, WaterPot, FirePot,
  Grenado, LitPod, FireDagger, PoisonDagger, CreedPoisonDagger, Dagger, FlyingAxe, FireStar, Potato
- **Ammo:** Arrow, ArrowFire, ArrowPoison, ArrowSteel, Bolt, BoltFire, BoltPoison, DarkArrows,
  FlintShot, FlintShotLit, FlintShotPoison. These use up the ammo slot.
- **Sanctuary claim effect:** Icon_1 to Icon_28

An unknown name keeps the vanilla behavior and logs once.

These weapon affixes also start effects:

- `BLOCK_LIGHT_ART` and `BLOCK_STRONG_ART` trigger the weapon art and the light or strong attack on
  block.
- `ON_CHARGE_RELEASE_THROW_PROJECTILE` triggers when a charged bow is released.
- `WEAPON_MISSILE_EFFECT_OVERRIDE` and `GUNBLADE_RANGED_OVERRIDE` replace the ranged shot.

#### SaS2 consumable scripts

An entry named after a consumable runs its `script_id` when the item takes effect. Edit these in
Scaling & Upgrades -> Consumable Scripts.

- By default the game's effect happens first, then the script. An item with no effect of its own isn't
  used up.
- `replace_effect` runs the script instead of the game's effect. The item is still paid for and used up.
- `keep_item` together with `replace_effect` keeps the item.

This works for eating, drinking, crushing and similar animations (`CharUpdateAnim.UseItem`), but not for
thrown items or ammo. Focus and stamina costs are ignored. `cast_x()`, `cast_y()` and `aim_angle()` use
the user's body and facing. Nothing but item counts reaches the save.

### spell_scripts.json (schema version 2)

Scripts are node graphs, keyed by script id. The editor converts version 1 linear scripts to graphs when
it loads them, and the loaders can still run them.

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

#### Nodes

| Type | Kinds |
|---|---|
| Events | `event_cast`, `event_tick`, `event_hit`, `event_expire` |
| Functions | `function_entry` (one per function, outputs `param0`, `param1`... and `exec_out`), `return` |
| Flow | `call`, `let`, `set`, `change`, `if`, `repeat`, `while`, `for_each`, `wait`, `break`, `continue` |
| Values | `const_number`, `const_bool`, `const_string`, `var`, `unary`, `binary`, `ternary`, `query`, `value_call` |

- `if` has a branch count, inputs `cond0` to `condN`, and outputs `then0` to `thenN` and `else`.
- Value nodes have no exec pins.
- `pos` is the position in the editor.
- `inputs` holds the value of each input that has no link. Call, query and value_call nodes name theirs
  `arg0`, `arg1` and so on. Other nodes use `cond`, `cond0`..., `value`, `left`, `right`, `then`,
  `else`, `count`, `list` and `seconds`.
- `functions` maps a function id to `{ id, name, params, graph }`. Call one with
  `call_kind: "function"` and `function: <function id>`, or by name in an inline expression.

#### Links

An output can have many links, an input only one. Exec outputs connect to exec inputs and value outputs
to value inputs. Links can't form a cycle.

#### Execution

When an event fires, every node of that event runs in node id order, each with its own variables. Several
links from one output run in the order they're listed. An event can take 100000 steps and nest calls 64
deep. Nodes that aren't connected are saved but never run.

| Event | Fires |
|---|---|
| `cast` | When the spell is cast |
| `tick` | Every game update while the cast is active |
| `hit` | Once per cast and enemy, when a projectile, effect, `damage_area` or `damage_enemy` of the cast damages that enemy |
| `expire` | Once, when the caster dies or disappears |

A `hit` event can spawn projectiles and deal damage that cause more hits, up to a limit in the loader.

#### Script API

The editor's list is in `src/script/api.rs`. The loaders implement it in `GraphVm.cs`, `ScriptVm.cs` and
a host per game.

Queries:

- Caster: `self_x()`, `self_y()`, `self_hp()`, `self_mp()`, `self_sp()`, `self_facing()`, `aim_angle()`
- Cast: `cast_x()`, `cast_y()`, `time()`, `hit_target()`
- Enemies: `enemy_list()`, `enemy_alive(id)`, `enemy_x(id)`, `enemy_y(id)`, `enemy_hp(id)`,
  `enemy_distance(id)`
- Lists: `list_len(list)`, `list_get(list, index)`
- Math: `rand(min, max)`, `rand_int(min, max)`, `abs(x)`, `clamp(x, lo, hi)`, `min(a, b)`, `max(a, b)`,
  `sin(deg)`, `cos(deg)`, `sqrt(x)`, `dist(x1, y1, x2, y2)`, `angle_to(x1, y1, x2, y2)`

`cast_x()` and `cast_y()` are the hand or cast origin. Spawn projectiles there, because at the caster's
feet they can end up inside the terrain. `hit_target()` is the enemy id during `hit` and -1 otherwise.

Commands:

- `spawn_projectile(kind, x, y, angle, speed, damage, element)`
- `spawn_effect(kind, x, y, angle, scale)`
- `damage_area(x, y, radius, damage, element)`
- `damage_enemy(id, damage, element)`
- `heal(amount)`
- `apply_buff(id, duration)`
- `teleport(x, y)`
- `dash(angle, speed)`
- `set_cooldown(seconds)`
- `cancel_spell()`
- `play_sound(name)`
- `debug(value)`

Elements are `blunt`, `slash`, `poison`, `fire`, `lightning`, `holy` and `arcane`. Angles are in degrees.

### rules/texturelist.json

Registers new texture names.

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

`file` is the PNG name under `textures/` and defaults to the entry name. With a `sprite_reference`, the
new texture copies the cells and type of that vanilla texture, so items, monsters and scripts can use it.
Without one, only script effects can.

On SaS2:

- The entry needs `textures/<file>.png`, laid out like the referenced sheet. Without it the name isn't
  registered and the game draws its fallback texture.
- A reference can be another custom entry. Names the game already has are never replaced.
- New entries load while the game runs. Changed or removed ones need a restart.
- Add them in Spells -> Spell Assets. The names never reach a save.

### spell_assets.json

Animated sprite sheets for `spawn_effect`.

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

`texture` is an entry of `rules/texturelist.json`, or a vanilla texture replaced by
`textures/<name>.png`. The cells play in order at `fps`, once or `looping`. `origin_x` and `origin_y` are
the pivot inside the cell. An unknown sheet name plays the vanilla particle effect.

## Items

### item_ext.json

Extra item fields and affixes, keyed by the item's internal name.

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

Presets merge `fields` one by one, and `null` removes a field. A later affix list replaces the earlier
one.

#### SaS1

The names come from Desalinated. SaS1Resalter reads these:

| Item | Field | Effect |
|---|---|---|
| Weapons | `weaponSpellDamage` | Replaces the weapon's attack when it powers a spell. Staves and wands have 10 to 28. |
| Weapons | `weaponShieldLink` | Parries with this shield while no real shield is held. |
| Weapons | `requirements.requiredSkill` | `never` keeps it two handed. `twohand` allows one hand as soon as you can hold it in two. |
| Shields | `parryAnim`, `parryTime` | The parry animation, and its length when the animation is set. |
| Shields | `bashDamage`, `bashScaling` | Damage by type and scaling by stat for shields with the `shieldsmash` animation. |
| Consumables, ammo | `actionEffect` | One of the effects listed under `spell_defs.json`. |
| Consumables | `consumeDepletes` | `false` keeps the item after use. |
| Consumables | `staminaCost`, `focusCost` | Charged on use. |
| Consumables, magic | `affixesReplaceEffect` | `true` runs only the item's affixes and leaves out the game's own effect. |

The importer converts everything else to the item itself: damage, scaling, defense, class ranks, upgrade
paths and looks. Files from older imports can hold more fields. They do nothing, and the Items tab can
remove them.

An affix has an `eid`, a `value` (number or [expression](#expressions)), a `duration` and a `property`.
The editor's picker lists every `eid` with a description. Affixes work for:

- Stats, HP, MP and SP pools, regeneration, run speed and defense
- Attack damage, stagger, knockback, crits, reach, attack slide and body part damage
- Attack, cast, roll and charge animation speed
- Charge damage and reach, stamina and focus costs
- Hit, block, parry, get hit, kill, mana hit and fountain triggers
- Parry duration, thorns, projectile reflection, piercing and barrage hits
- Weapon missile and gunblade overrides
- Potions and buffs, including on allies, which last for the affix's `duration`
- Elemental balance, stagger recovery and defense, wound and fatigue
- Item find, drop chance, gold, salt and fall damage, and `ON_FALL_NO_DEATH`
- Gore, extra light and the `ICON_*` status overlays

An item without affixes here keeps using its vanilla flags.

#### SaS2 affixes

Only `eid` and `value` are read. Bonuses come from worn armor, the melee weapon in hand, the ranged
weapon, talismans and artifacts, and add to talisman and artifact stats. Wearing the same item twice
counts once.

| Group | Ids |
|---|---|
| Pools | `ADD_MAX_HP`, `ADD_MAX_MP`, `ADD_MAX_SP`, `MULT_MAX_HP`, `MULT_MAX_MP`, `MULT_MAX_SP`, `ADD_EQUIP_LOAD` |
| Attack | `MULT_ALL_TYPE_ATK`, `MULT_MELEE_ATK_DAM`, `MULT_RANGED_ATK_DAM`, `MULT_RUNIC_ATK_DAM`, `MULT_ALCHEMY_DAM`, `MULT_ATK_SPEED`, `MULT_ATK_SLIDE` (1 adds 300 speed as an attack starts), `MULT_STAGGER_ATK`, `MULT_MELEE_ATK_REACH`, `MULT_STAM_COST` (negative is cheaper), `MULT_RAGE_GAIN`, `CHANCE_FREE_AMMO` |
| Damage against | `MULT_DAM_VS_MAGES`, `_MINIONS`, `_UNDEAD`, `_MOBS`, `_GUARDIANS`, `_HAZEBURNT`, `_PLAYERS`. The game ignores these when the sum is a penalty. |
| Defense | `ADD_PHYS_DEF`, `ADD_FIRE_DEF`, `ADD_COLD_DEF`, `ADD_POISON_DEF`, `ADD_LIGHT_DEF`, `ADD_DARK_DEF`, `ADD_ELEM_DEF`, `ADD_ALL_DEF`, `ADD_STAGGER_DEF` (poise), `MULT_DAM_REDUCTION` |
| Recovery | `MULT_SP_REGEN`, `MULT_POISE_REGEN` |
| Loot | `ADD_MORE_ITEMS`, `MULT_MORE_GOLD` (silver), `MULT_MORE_SALT`, `MULT_SILVER_SAVE`, `MULT_SALT_SAVE` |

`ADD_HP_REGEN`, `ADD_MP_REGEN` and `ADD_SP_REGEN` regenerate per second. Parry window and fall damage
bonuses work too.

Event bonuses:

- `ADD_HP_`, `ADD_MP_`, `ADD_SP_`, `ADD_SALT_` and `ADD_GOLD_` (silver), each followed by `HIT`, `KILL`,
  `PARRY`, `BLOCK` or `GETHIT`
- `ADD_*_HIT_PERCENT` for a share of the damage dealt
- `ADD_POISON_BUILDUP_HIT`, `ADD_POISON_PARRY`, `ADD_POISON_BLOCK` and `ADD_POISON_GETHIT` poison the
  enemy
- `ADD_PLAYER_POISON_HIT`, `ADD_PLAYER_POISON_KILL` and `ADD_PLAYER_POISON_BLOCK` poison yourself
- `MULT_THORNS_BLOCK` and `MULT_THORNS_GETHIT`

Melee and spell hits count the same, unlike SaS1's `_ATK` and `_SPELL` ids. Lingering damage isn't a hit.
In co-op, both players need the same loader version and preset.

The same ids also work in these places:

- On a consumable, for whoever uses it. They last `duration` seconds, or 30 when it's empty or 0, and
  using the item again restarts the time.
- In `groups.charAffixes` of `rules/charactersheet.json`, for every character.
- In the node `affixes` of `skilltree_ext.json`, from the row's `rank` on.

#### SaS2 weapon fields

| Field | Value |
|---|---|
| `stamina_cost`, `poise_damage` | Absolute value, wins over `rules/weaponclasses.json` |
| `attack_speed`, `reach`, `cast_speed` | Multiplier from 0.25 to 3 |
| `attack_on_parry` | `true` starts the light attack after a parry |

Ranged weapons only use `stamina_cost` and `attack_speed`.

#### Damage variation

Works in both games. `MULT_DAM_VAR_PLUS` and `MULT_DAM_VAR_MINUS` (fractions), and `ADD_DAM_VAR_PLUS` and
`ADD_DAM_VAR_MINUS` (damage points), set how far a hit can roll above and below its damage. Values from
several items add up. The roll happens once per hit and target, before defense, and not on lingering
damage. On SaS1 it replaces the global weapon variance for that hit.

### rules/letterscaling.json

The lowest scaling value for each letter in the item tooltip.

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

| Game | S | A | B | C | D | E |
|---|---|---|---|---|---|---|
| SaS1 vanilla | 3.0 | 2.5 | 2.0 | 1.5 | 1.0 | 0.0 |
| SaS2 vanilla | 4.2 | 3.5 | 2.8 | 2.1 | 1.4 | above 0 |

Zero or less removes the entry of an earlier preset.

### rules/lootupgrades.json

Upgrade materials, in named groups. A group without `items` applies to every item it can. A group without
`materials` removes the one from an earlier preset.

#### SaS1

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

Without `items`, a group applies to every upgradeable item in the same material family. The number of
levels is the item's highest upgrade and can go past seven. Item rules from the Shop tab
(`upgrade_rules.txt`) win over groups.

#### SaS2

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

`materials[n]` is the upgrade from +n to +n+1. A blank `name` keeps the game's material and a `req_count`
of 0 keeps its count. Leaving `req_count` out means 1. `salt_cost` is ignored. An unknown material keeps
the vanilla one and logs once.

A group that lists the item wins over one without `items`, which applies to all weapons, armor and ranged
items. If several match, the first name in ordinal order is used.

More than ten entries raise the limit past +10. A blank entry above +10 repeats the material and count of
the +9 to +10 upgrade. Without the loader the save still works and the item counts as +10. Online, both
players need the same loader and preset.

If the loader can't patch every place that reads the counts (`LevelEnhance.GetMatCount`), all counts stay
vanilla.

### rules/weaponclasses.json (SaS2)

Stamina cost and poise damage per weapon class, from the Weapon Classes tab.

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

`weapons` is keyed by weapon subtype (`"0"` to `"22"`) or `"unarmed"`, `ranged` by ranged subtype (`"0"`
to `"8"`). Ranged classes only take `stamina_cost`. Presets merge field by field. Artifacts, weapon flags
and stamina multipliers still apply on top.

### charm_boosts.json and artifact_boosts.json expressions (SaS2)

Talisman boosts are keyed by charm flag, artifact boosts by artifact field. An `expression` replaces
`min`, `max` and the static value, in the same unit.

```json
{
  "14": { "min": 10.0, "max": 10.0, "static_boost": false, "static_value": 10.0,
          "expression": "min(10 + lvl * 0.2, 30)" }
}
```

It's recalculated for the player wearing the item, and the tooltip shows the main player's value.
Negative results count as 0.

| Keyword | Value |
|---|---|
| `lvl` | Level |
| `str`, `dex`, `vit`, `will`, `end`, `luck` | Stats |
| `mag` | Arcana |
| `wis` | Conviction |
| `hp`, `mp`, `sp` | Current health, focus and stamina |
| `gold` | Silver |
| `salt` | Experience |

Maximum health, focus and stamina aren't available, because they depend on the boosts. An invalid
expression keeps the game's value and logs once.

## Characters

### skilltree_ext.json

Extra settings for skill tree nodes, keyed by node name. When several nodes share a name, use
`name@index` for a single one. It wins over the plain name, which applies to all of them.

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

- `max_level` is the highest rank of the node.
- `affixes` are bonuses from `rank` on, counted from 1. Invalid ones are skipped.

The tree itself is a binary file next to it, `skilltree/data/<variant>/skilltree.zsx`. Enhanced and
Classic have separate trees and background images.

On SaS1, Vitality (type 33) and Luck (type 34) default to 5 ranks when their cost is 1 or less.
`healthPerVit` and `dropratePerLuck` in the character sheet turn them into health and drop rate. Types 29
to 32 are Creed 1 to 4. The save only has room for 4 creed unlocks, which limits the items they add.

On SaS2, `max_level` goes from 1 to 99 and only works on stat nodes (types 0 to 8). In the game a node
with a value above 1 gives it once, but with a `max_level` every rank adds it. Without the mod, a save
with more ranks still loads, keeps its points and can refund them, but can't add ranks past 5.

### rules/charclass.json

Changes to the starting classes, and new ones.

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

`classes` only needs the vanilla classes you change. `custom_classes` come after the eight vanilla ones,
in the order of the list.

- `titles` has 13 languages. An empty one keeps the vanilla name.
- `loadout` has two rows of mainhand, offhand and charm.
- `consumables` and `incantations` have 6 slots each. Add a count like `waterpot/5`.
- `rings` has 4 slots.
- `starting_skills` are two node ids, -1 for none. The save has no room for more.

The SaS1 classes are `knight`, `mage`, `paladin`, `thief`, `chef`, `cleric`, `pauper` and `hunter`. With
more than 8 classes the menu becomes a scrolling list.

The SaS2 classes are `assassin`, `cleric`, `fighter`, `duelist`, `highblade`, `paladin`, `ranger` and
`sage`. They have different fields:

- `titles`, as above
- `helm`, `armor`, `gloves`, `boots`, `weapon`, `ranged`, `ammunition`, `ring1`, `ring2`, `amulet`,
  `dagger`
- `consumables` with 5 slots
- `stats` in the order str, dex, vit, will, end, arcana, conviction, resolve, luck
- `starting_skills` with three node ids, -1 for none

### rules/creeditems.json (SaS1)

Creeds, keyed by id from `"1"` to `"9"`.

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

`consumables` has four entries because the save only has room for four unlocks per creed. Desalinated
files with six keep the first four.

### rules/charactersheet.json

Character rules in groups. The file only holds values that differ from vanilla.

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

Presets merge field by field, and `null` removes a field. A later array, such as `charAffixes`, replaces
the earlier one.

#### SaS1

The groups are Desalinated's: `charStats`, `scalingRules`, `sanctuary`, `items`, `upgrades`, `skillTree`,
`blockRules`, `stamina`, `mobility`, `chargeAttacks`, `WoundsAndFatigue`, `stagger`, `deathRespawn` and
`fallDamage`. There's also `charAffixes`, and `formulas` for [expressions](#expressions) from 2.1 mods.
Those can also use `vala` and `valb`.

SaS1Resalter uses these:

- **Stats:** base stats, health, focus, stamina, drop rate, equip load, the softcap and softercap ratios,
  `CustomDualStatsOn` softcaps, `heathPerLevel` (spelled that way), `healthPerVit`, `defensePerLevel`,
  `focusPerWill`, `staminaPerWill`, `dropratePerWill`, `dropratePerLuck`, `loadPerEnd`, `maxLevel`,
  `skillTree.ClassSkillsGiveStats`
- **Upgrades and items:** the upgrade toggles, `MaxItemRank`, `items.DisableTwohandStaggerBoost`,
  `items.DisableTwohandStrengthBoost`
- **Wounds and fatigue:** `Wounds_DamageRatio`, `Wounds_MaximumHP`, `Fatigue_StaminaRatio`,
  `Fatigue_MaxSP`
- **Movement and stamina:** `StaminaCanGoNegative`, run speed, roll thresholds, stamina regeneration, and
  the dodge, jump, block jump and dart brand costs
- **Blocking:** `BlockStaggerStaminaMultiplier`, `BlockBaseStaminaCost`, `BlockDamageAbsorbedByStamina`,
  `BlockStaminaDamageOverflowRatio`, `ShieldAddsDefense`, `BlockIsDirectional`, `ArmorBenefitsBlock`,
  `BlockStaminaRegenPause`
- **Charged attacks and bows:** `Melee_DamageRatio`, `Melee_StaggerRatio`, `Melee_StaggerBonus`,
  `Melee_ShieldBreakerPoiseBonus`, `Melee_StaminaRatio`, `Bow_BowsUseChargeup`, `Bow_DamageRatio`,
  `Bow_ArrowDistanceRatio`, `Bow_BowAimDurationRatio`
- **Stagger:** `Stagger_KnockbackRatio`, `Stagger_DurationRatio`, `Stagger_BigHitPoiseRatio`,
  `Stagger_BigHitWeightRatio`, and the monster decay and duration rules
- **Death and falling:** `Death_GoldLossRatio`, the respawn coordinates, `fall_Pain`, `fall_LedgePain`,
  `fall_GreaterPain`, `fall_DeathAltPain` (with `ON_FALL_NO_DEATH`)
- **Sanctuary:** `RedPotions`, `BluePotions`, `CreedItemOne` to `CreedItemFour`, `NPCSanctuaryMultiplier`
- **Affixes:** `charAffixes`, and the three multiplicative flags that set how affixes stack

#### SaS2

SaS2 has its own fields and no formulas. Negative and out of range values are ignored.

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

Stamina regeneration, run speed, parry window and fall damage only change for players.

## Combat rules

### rules/globals.json

Combat rules for players and monsters, in groups. Presets merge field by field, and `null` removes a
field.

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

#### SaS1

| Group | Fields |
|---|---|
| `damageRules` | `UsePlayerWeaponVariance` (90 to 110 percent per hit), `UseEnemyDamageVariance`, `EnemyAtkVariance_Val`, `BuffsIgnoreBlock` |
| `defenseRules` | `ArmorDefenseDivisor` (damage reduction), `ArmorPoiseDivisor` (shield poise), `UseEnemyEvade`, `MaxEvadeChance` |
| `staggerMonsterRules` | `Stagger_EnemyPoiseBreakResetRatio`, `Stagger_EnemyKnockbackRatio`, `Stagger_EnemyPoiseResetDecayTime`, `Stagger_EnemyDurationRatio` |
| `defiledFlaskRules` | `DefiledBonusDamageRatio`, `DefiledResistFactor` |
| `poisonDamageRules` | `PoisonDotRatio_Val`, `PoisonBaseBuildup_Val`, `PoisonBurstDamRatio_Val`, `PoisonDuration_Val` |
| `fireDamageRules` | `FireBurstDamRatio_Val`, `FireDotRatio_Val`, `FireDotDuration_Val`, `FireBonusWoundsRatio_Val` |
| `lightningDamageRules` | `LitBurstDamRatio_Val`, `LitDotRatio_Val`, `LitDotDuration_Val`, `LitDrainStaminaRatio_Val` |
| `arcaneDamageRules` | `ArcaneBurstDamRatio`, `ArcaneDotRatio`, `ArcaneDotDuration`, `ArcaneAddFatigueRatio` |

#### SaS2

`defenseRules.ArmorDefenseDivisor` is 100 in vanilla and at least 1. Damage is multiplied by
`divisor / (divisor + defense)`, so a higher value makes armor weaker.

The other groups are ratios of the game's values, with 1.0 as vanilla:

| Group | Status | Fields |
|---|---|---|
| poisonRules, frozenRules, fungusRules, shockedRules, cursedRules | Built up damage over time | DamageRatio, DurationRatio, BuildupRatio, ThresholdRatio |
| burningRules, electrifiedRules, chilledRules | Immediate damage over time | DamageRatio, DurationRatio |
| confusedRules | Built up confusion | DurationRatio, BuildupRatio, ThresholdRatio |

`DamageRatio` scales the total damage and `DurationRatio` (at least 0.05) how long it takes.
`BuildupRatio` scales how fast the bar fills and `ThresholdRatio` how much is needed.

### rules/hitstable.json (SaS1)

Damage, stagger and stamina per attack trigger.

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

A `damage_percent` of 100.0 is normal damage. A stamina cost of -1 turns the cost off. Damage and stagger
scale the vanilla result by your value relative to the trigger's default. The stamina fields replace the
vanilla values. A row without `damage_percent` uses 100.

### rules/projectiles.json

`projectiles` holds changes to built-in projectiles, keyed by catalog id. `custom` holds clones, keyed by
the name that weapons pick.

An entry finds its particle with `side`, `particle` and `flags`, and stores only what changed: `speed`,
`gravity` (with the game's `base_gravity`), `lifetime`, `size`, `damage`, `element`, `pierce` (`pierce` or
`never`), `pierce_kept`, `on_hit` and `on_expire`.

Clones also have `base`, `spawn_flags`, `base_speed`, `layer` and `script_id`, a key in
`spell_scripts.json`.

On SaS2:

- `fields.shoots` in `item_ext.json` makes a ranged weapon or throwable fire a clone.
- `flags` is the particle's aux value, which picks the kind of a ranged shot.
- Elements are physical, fire, cold, poison, light and dark.
- An `effect` effect names a custom projectile.
- `members` holds changes for one spell, weapon or monster of a built-in projectile.
  The key is `<projectile id>/<source>`, `base` is the projectile id and `source` is `item:<name>` or `monster:<name>`.
  Anything a member doesn't set comes from its projectile in `projectiles`.
- `pierce` wins over the Pierce tab, which is stored in `magic_pierce.json`.

## World

### rules/magespawns.json (SaS2)

Changes which mages appear in roaming areas, hunts, bounties and the gauntlet.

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

`missions` is keyed by the mission names in `Missions/data/missions.zms`, and `targets` by the mage's
position in that mission, starting at 0.

- `mage` has to be a monster with the Mage flag. Otherwise the vanilla mage stays and the loader logs it.
- `tier` is 0 to 255.
- `off` leaves the slot empty. It's ignored for a mage the hunt needs.
- `ambush_summon`, `ambush_rage`, `eye_seeker` and `heart_seeker` turn those flags on or off.
- `title`, `description` and `objective` replace the text in every language.

A replacement starts roaming, and opens its fated hunt, once the vanilla mage of that slot has been
hunted. It also takes that mage's path.

A mage without minions uses those of the mage it replaces, or of a mage with the same character model.
`minions_from` picks a different one.

`gauntlet`:

- `pool` is keyed by the vanilla mage. `mage` replaces it, `off` removes it, and `always` adds it without
  its named hunt.
- `extra` mages are in the pool from the start.
- `tiers` sets the mage of single rounds. The first key is the start tier (0, 5, 10 and so on, one less
  than the game shows), the second the round from 0 to 4.

With fewer than 3 mages left the gauntlet uses the vanilla pool. You can't change the tier of a round,
because the game tracks progress by it.

Presets merge per target, pool mage and round. Extra mages are joined, and `title` and `description` merge
on their own.

Daily bounties that were already rolled keep their mages until the next roll. Online, the host decides
which mages spawn, and custom mages need the same monster catalog for every player.

### Maps

Custom maps are part of the preset's `assets` folder. The lowest enabled preset with a map wins.

- SaS1: `map/data/enhanced/fortress.zax` or `map/data/classic/fortress.zax`. If it fails to load, the
  loader logs the error and uses the game's map until the file changes.
- SaS2: `Map/data/<name>.zax`. `applied_maps.json` in the loader's folder lists the maps Apply wrote, so
  the next Apply can remove them. Apply stops with an error if a map it needs to write already has an
  override that isn't on that list.

### Texture sheets

Texture edits are part of the preset's `assets` folder too.

- SaS1: `texturesheet/data/master.zcm` holds the cells and `textures/<name>.png` the images.
- SaS2: `Content/gfx/master.zcm` holds the cells and `textures/<name>.png` the images.

Apply merges the enabled presets sheet by sheet. If two presets change the same sheet the lower one wins,
and the Manager lists the sheet after Apply.
Its cells always go with its own image, so an image of an earlier preset is left out even if the lower
preset only moved a pivot.

The PNG has straight alpha, like the game's own textures. Older loaders multiplied it, which darkened soft
edges.

New map sprites go in a sheet of their own, named `sprites_` and eight random characters, with texture
type 2. Maps store the sheet name and the cell index, so don't rename the sheet or reorder its cells.
SaS1 needs SaS1Resalter 1.2.0 or newer for these sheets, or the game stops at startup.

### randomizer.json

`{"schema_version":1,"seed":0,"items":false,"enemies":false,"bosses":false,"keep_tiers":true}`

Only Apply reads this. It shuffles the preset's map, or the game's, and writes the result to the loader's
folder. The file is only saved when one of the three toggles is on, and the lowest enabled preset with one
wins.

SaS2 only uses `seed` and `items`. It shuffles the `drop` lines of map entities that also have a `flag`
line, across all maps in name order. Entities that share a flag get the same items. Key items, tools and
names that aren't items stay.

## Expressions

Affixes, rules and boosts can use numbers, keywords, arithmetic, comparisons, `and`, `or`, `not`,
`a ? b : c`, parentheses, and `min`, `max`, `abs`, `sqrt`, `floor`, `ceil`, `round`, `clamp` and `pow`. An
unknown keyword is an error.

Item and skill affixes in SaS1 know these keywords:

| Keyword | Value |
|---|---|
| `lvl`, `str`, `end`, `dex`, `will`, `mag`, `wis`, `vit`, `luck` | Level and stats |
| `scalem`, `scalew` | Magic and wisdom scaling |
| `hp`, `mp`, `sp` | Current health, focus and stamina |
| `xhp`, `xmp`, `xsp` | Maximum health, focus and stamina |
| `wds`, `fat` | Wounds and fatigue |
| `gold`, `salt`, `cpt` | Gold, salt and corruption |
| `mainrank` | Upgrade level of the weapon |
| `eqp` | Share of the equip load in use |
| `twohanded`, `fists`, `nobal` | 1 with a two handed grip (not for bows), without a weapon, or with a ring that stops the balance |
| `fire`, `light`, `poison`, `holy`, `arcane` | 1 when the weapon has that element |
| `dagger`, `sword`, `greatsword` and the other weapon types | 1 when the weapon in the main hand is of that type |
| `wand`, `pistol`, `crossbow`, `shield` | 1 when it is in the off hand |
| `greatweap`, `sword_class`, `berserk_class`, `macefighter_class`, `spear_class`, `whip_class`, `marksman_class` | 1 when the weapon belongs to that group |

In Desalinated `hp` is the maximum and `xhp` the current value. The importer swaps them.

The code is in `sas-parser/src/value_expr.rs` and in `ValueExpr.cs` of both loaders. All three are tested
against `sas-parser/tests/fixtures/value_expr_vectors.json`.

## Desalinated importer

Manager makes a SaS1 preset from a Desalinated 3.0 or 2.1 mod, given as a folder or zip. It also takes raw
game files (`loot.zlx`, `monsters.zox`, `dialog.zdx`) and textures.

Desalinated loads a mod as the complete game data, so its mods contain every item, changed or not. The
importer compares them with Desalinated's vanilla data and applies only the differences to the game's own
items. An item can hold one element, so mixed element damage becomes one attack value and the strongest
element. Skill requirements become class ranks.

The report in Manager lists what couldn't be converted. A mod that changes nothing isn't imported.

## Template presets (SaS1)

These are normal presets, built from the game files by `src/templates.rs`. Depending on what you pick they
hold:

- `loot.zlx` and `monsters.zox`
- `assets/skilltree/data/<variant>/skilltree.zsx`
- `skilltree_ext.json`, for Stats only (`max_level` 99)
- `rules/globals.json`, for weapon variance
- `assets/map/data/<variant>/fortress.zax` and `randomizer.json`

## Adding a sidecar

The models are in `sas-parser/src/sidecars.rs`, with a shared fixture in
`tests/fixtures/sidecar_contract.json`. Keys are written in a fixed order. Apply deletes files that no
enabled preset needs anymore, and presets keep sidecars the editor has no tab for.
