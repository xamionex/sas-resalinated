# SaS2Resalter

Loader for custom edits for Salt and Sacrifice, to be used with Resalinated

Made with https://github.com/xamionex/SaltAndSacrificeBepInExTemplate

## Spell scripts

Cast scripts are read from `spell_defs.json` and `spell_scripts.json` in the loader config folder.
The editor writes both files on Apply. Invalid files are logged and ignored. Cast scripts run the
`cast` event synchronously, schedule `tick` and `expire` events while the caster is alive, and run
`hit` once per cast and enemy when a cast-owned projectile, effect or direct damage command hits
an enemy. `hit_target()` returns the hit enemy id.

## Value expressions

`ValueExpr.cs` contains the shared Desalinated expression parser and evaluator for numbers,
keywords, arithmetic, comparisons, `and`/`or`/`not`, ternary expressions, parentheses and the
`min`, `max`, `abs`, `sqrt`, `floor`, `ceil`, `round`, `clamp` and `pow` functions. It matches
the Rust implementation and runs the shared `value_expr_vectors.json` fixture.

## Skill tree override

A custom skill tree at `SkillTree/data/skilltree.zsx` in the loader config folder is loaded at
startup instead of the game file and hot-reloaded when the game is not on a mission. A missing or
invalid override falls back to the game file. Trees over 500 nodes are rejected because the save
format stores only 500 unlock slots; disabled nodes (type -1) are skipped and guarded in
`SkillTree.GetCanUnlock`.

## Character class override

`rules/charclass.json` in the loader config folder overrides the 8 starting classes and can
append custom classes after them. Each class carries 13 localized titles, 11 loot item names,
5 consumable slots, 9 starting stats and 3 class skill unlocks. The loader applies the file
after `ClassCatalog.Init`, resolves item names through the loot catalog, clamps skill ids to
the loaded skill tree, keeps the previous valid data on invalid files, and hot-reloads from
the main menu.

## Rule sidecars

Rule files live under `rules/` in the loader config folder. They are read at startup and
re-checked while a menu is open outside a mission. A missing file keeps vanilla behavior and an
invalid file keeps the previous valid data. The schemas are in [docs/sidecars.md](../../docs/sidecars.md).

- `rules/letterscaling.json`: stat scaling letter thresholds.
- `rules/lootupgrades.json`: upgrade material and count per item and level. More than ten levels let an item go above +10.
- `rules/weaponclasses.json`: stamina cost and poise damage per weapon subtype.
- `rules/magespawns.json`: mage, tier, behavior and texts of every roaming, hunt and bounty slot, the pool and fixed rounds of the gauntlet, and whose minions a custom mage summons.
- `rules/charactersheet.json`: player base stats, softcap, stamina regen and dodge, sprint and block costs, run speed, roll weight thresholds, parry window, death losses, sell ratio, fall damage and bonuses every character has.
- `rules/globals.json`: armor defense divisor, enemy poise reset, poise recovery and knockback, and status effect damage, duration, buildup and threshold ratios.
- `item_ext.json`: item bonuses, including event and consumable timed bonuses, and `fields.shoots`.
- `skilltree_ext.json`: `max_level` of stat skill nodes and rank bonuses.
- `spell_defs.json` entries named after a consumable run their script when the item is used.
- `expression` entries in `charm_boosts.json` and `artifact_boosts.json`: boost values computed
  from player level, stats, current pools, silver and experience.
- `rules/texturelist.json`: entries with a `sprite_reference` become new game texture names.
- `item_ext.json`: bonuses of armor, weapons, ranged weapons, talismans and artifacts, both passive stats and effects on hit, kill, parry, block and getting hit, plus regeneration, run speed, parry window and fall damage. They count while the item is worn, and for melee weapons only for the one in hand. Both players need the same loader version and preset in online co-op.
  Consumables with rows give them for a time after use, and `skilltree_ext.json` rank bonuses and `charactersheet.json` `charAffixes` take the same ids.

- `rules/projectiles.json`: speed, gravity, lifetime, size, damage, element and pierce of the built in ranged and thrown projectiles, effects on hit and expiry, and custom projectiles with node graphs. A ranged weapon or throwable fires a custom one through `fields.shoots` in `item_ext.json`.

## Tests

- `mods/run_tests.sh` checks the sidecar parsers, expressions and scripts.
- `mods/tests/SaS2PatchSmoke` applies the patches to `lib/ProjectMage.exe` under mono without starting
  the game. See the header of its `Program.cs`.

## Credits

- [Salt and Sanctuary: Desalinated](https://www.nexusmods.com/saltandsanctuary/mods/9) by
  ZephyrusGreene for the data format, affix and action effect reference, and the recompiled
  tools that informed this loader.
- Jamezila (Ska Studios) for sharing the original Skill Tree Editor, Character Animator and Map
  Editor tools used as reference.
