# sas-resalinated

Game data editor for Salt and Sanctuary and Salt and Sacrifice.


## Editions

Two binaries are built from the same code:

- `sas1-resalinated` for Salt and Sanctuary
- `sas2-resalinated` for Salt and Sacrifice

The edition picks the default game. Both editions share one config folder:

    ~/.config/sas-resalinated/config.json
    ~/.config/sas-resalinated/sas1/
    ~/.config/sas-resalinated/sas2/

Both editions can edit either game. The game is detected from the selected folder. The SaS1 edition
starts on Salt and Sanctuary and the SaS2 edition starts on Salt and Sacrifice. Use File -> Set Game
Folder to switch. The config keeps a separate game path for each game. Older config folders are
migrated on first run.

Release packages are split the same way:

    out/sas1-resalinated-linux.zip
    out/sas1-resalinated-windows.zip
    out/sas2-resalinated-linux.zip
    out/sas2-resalinated-windows.zip

The game is detected from the selected folder. Salt and Sanctuary uses the lowercase
`loot/data/{classic,enhanced}` layout; Salt and Sacrifice uses `Loot/data/loot.zls` and
`Monsters/data/monsters.zms`.

## Salt and Sanctuary

- Items: all eight loot categories in one grid grouped by category and subtype, with icon grids,
  search, every serialized field, all 13 languages, category moves and upgrade paths. New items can
  be added, cloned, reset to vanilla and deleted, and multi-selected items can be edited together.
  Missing icons draw a framed placeholder. Pick icon opens the vanilla atlas grouped by item type;
  Pick custom icon opens the imported custom icons grouped by atlas row.
  In Salt and Sanctuary, equipment has a Bonus section for gold, salt and item find, gains per hit
  and kill, and combat multipliers. Ranged weapons and consumables have a Shoots field, and ranged
  weapons can be set to pierce enemies. These are stored in item_ext.json.
- Projectiles: arrows, bolts, shot, thrown items and spells of the player, and the enemy
  projectiles, each side set separately. Editable per projectile: speed, gravity, lifetime, size,
  damage, element, pierce (Follow weapon, Pierce or Never pierce, with damage kept per extra
  target) and effects on hit and on expiry. A field the game cannot honour is disabled with the
  reason. A projectile can be cloned into a custom one, given node editor behavior (on spawn, in
  flight, on hit, on expiry) and picked under Shoots. Presets store only changed values in
  `rules/projectiles.json`, and Apply merges the enabled presets field by field.
- Custom icons: the Item Icons tab imports PNG icons into a separate custom atlas. An item uses a
  custom icon with Image = 1024 + local index. Apply composites the merged icon set into
  `BepInEx/config/amione.SaS1Resalter/textures/custom_items.png`; SaS1Resalter redirects those draws.
- Shops: the Shop tab edits per-merchant dialog nodes and their item shelves, with gates, plus All
  Shops, All Transmutes and All Upgrades. Transmute and upgrade menu nodes link to the matching
  editor. Command entries stay read-only.
- Textures: browse the sheet metadata on a pan and zoom canvas. The wheel zooms, middle drag pans,
  click selects a cell, left drag moves it, right drag resizes it, Shift+click sets its origin and
  Ctrl+Z undoes cell edits. Its edges and corners can be dragged too, see Transform handles. The cell list adds and removes cells and edits their fields. A new cell
  goes into free space, growing the sheet downward when there is none. A single cell or the whole
  sheet can be edited in an external image editor, and PNGs can be imported or exported. Preset
  Info saves the cell metadata and PNGs with the preset assets, and Manager Apply writes them to
  the loader.
- Animations: the same three-panel editor as Salt and Sacrifice: character list, animation list,
  timeline, preview with part bounds, keyframe scripts and per-part resets. The part picker
  shows the character's sprite sheet with zoom and fit, clickable cell outlines and hover
  labels, the cell and trigger lists, and an actor frame picker for indices 2000+ that lists
  another character def's frames with the animations that use them. Preset Info saves changed
  `.zsx` files with the preset assets, and Manager Apply writes them to the loader.
- Skill Tree: node list, canvas pan/zoom/box select/drag, Ctrl-click parent linking, copy and
  soft delete, background `logosegs` image layers per mode, all 13 languages in the inspector or
  the 13-language table window, localization JSON export/import with file save/load, per-node
  max level and per-rank affix extensions (`skilltree_ext.json` with `name@index` keys for
  duplicate names), validation and undo/redo. Node image IDs pick from the interface icon sheet
  and background cells pick from the sheet cells. Localization JSON stores each node's index,
  name, titles, descriptions and base_descriptions for all 13 languages and matches imports by
  unique node name or by index and name for duplicates. Preset Info stores
  `skilltree/data/<variant>/skilltree.zsx` and `skilltree_ext.json`; Apply writes them under
  the SaS1Resalter override root.
- Map: edits `map/data/<variant>/fortress.zax` (the only map the game loads). Canvas with pan,
  wheel zoom, optional parallax preview, culled sprite drawing from the real sheets and a
  collision or area overlay. Shift+click places the selected palette cell. Layers 0 to 18 hold sprite segs and layer 19 holds entities; click
  selects on the selected layer, Ctrl+click picks from any visible layer, clicking the same spot
  again goes to the object below, drag moves, right drag
  rotates (Shift scales). The selected seg also has transform handles. Segs and entities can be placed from the sheet palette or monster list,
  replaced, duplicated, deleted and reordered; sequence seg IDs follow deletes and reorders.
  Show underground view draws the inside layers in front instead of the outside ones, and Dim
  other view (on by default) fades the rest.
  Collision and area brushes paint with a radius or a rectangle. Sequences can be renamed,
  scripted, cleared and recorded as off/on node pairs. Maps can be resized, replaced by a blank
  map or imported from a `.zax` file (for example the Sodium Enriched map). Undo/redo and a
  validation panel cover sequence IDs, seg flag layouts and entity monster names. Preset Info
  stores the map with the preset assets and Apply writes it under the SaS1Resalter override root.
- Character Classes: edit the 8 starting classes and add new custom classes. SaS1 uses
  13-language titles, armor slots, two loadouts, 6 consumable slots, 6 incantation slots,
  4 ring slots, two starting skills and starting level. SaS2 uses 13-language titles, 11 gear
  slots, 5 consumables, 9 starting stats and 3 class skill unlocks. Gear, loadout, consumable,
  incantation, ring and starting skill fields have Pick buttons. Item pickers search the
  working catalog with icons and insert the internal item name (preserving a `/count` suffix
  on consumables). Skill pickers draw the active skill tree; selecting a node inserts its ID,
  and Clear sets `-1`. Presets store `rules/charclass.json`; Apply writes it under the active
  game's loader override root.
- Monsters: the same section layout as Salt and Sacrifice: Identity, Localization, Stats, Defenses,
  Behavior, Hitbox and Render, Equipment and cosmetics, Animations, Sounds, Drops, Flags and Fields.
  Equipment, animation and sound values use pickers instead of raw ids. Every field has a reset
  button against vanilla, and props such as chests, switches and traps render their first animation
  when they have no idle animation.
- Transform handles (both games): texture cells, monster hitboxes, animation parts, map segs and
  skill tree backgrounds share the same controls. Drag an edge or corner to resize while the
  opposite side stays put, with Shift to keep the proportions of a corner drag and Alt to resize from the center.
  Drag the inside to move, holding Shift after the press to lock one axis. Drag just outside a corner to rotate
  parts, segs and backgrounds around their origin, with Shift to snap to 15 degrees. Arrow keys nudge by 1, or by 10 with
  Shift. Esc cancels a drag and Ctrl+Z undoes it in one step. Hitboxes only resize: their width is
  always centered, and the bottom edge only moves in Salt and Sacrifice.
- Manager and Preset Info: the same preset flow as Salt and Sacrifice. Apply writes every merged
  catalog to `BepInEx/config/amione.SaS1Resalter`, mirroring the game's relative layout. Game data
  files are never replaced or modified.
- SaS1Resalter handles the loader side. Install `amione.SaS1Resalter.dll` in `BepInEx/plugins`;
  see its README for override paths, custom icons, upgrade rules and main-menu hot reload.

### Enhanced and Classic

Salt and Sanctuary ships two data sets. Enhanced is the current mode added in patch 1.0.1.0: it
has the rebalanced stats, new items and every later balance change. Classic is the legacy
pre-patch balance, kept only for old characters.

The editor opens Enhanced by default. Settings -> Configure -> General has a "Show the Classic/Enhanced
switch" option (off by default) that adds the switch to the Salt and Sanctuary tab bar. If an old
install has no Enhanced files, the editor falls back to Classic automatically.

Switching modes asks for confirmation. On OK, the editor reloads the selected data set, keeps
Preset Info (including unsaved fields) and reapplies a loaded preset on the new data set.
Unsaved data edits are discarded.

Background image layers are stored separately per mode in the trailing `imgs` block of each
`skilltree.zsx`. SaS1Resalter keeps both image arrays and applies the active mode's array when
the game switches mode, so Enhanced and Classic backgrounds are independent.

### Randomizer

Preset Info has a seeded randomizer with separate Items, Enemies and Bosses toggles and a
"Keep difficulty tiers" option. The preset stores only the seed and toggles in `randomizer.json`,
so exporting the preset shares the world. Apply shuffles the map deployed by the enabled presets
(or the game map) and writes it under the SaS1Resalter override root for both modes. The same
seed, options and inputs always give the same files. Start a new character after changing them.

- Items: `chest` and `drop` lines of one time pickups trade places. Keys, boss drops and story
  items stay.
- Enemies: normal monsters trade places with others of the same movement, size and tier. NPCs,
  traps, mimics, Sailors, FrostGel, guardians and every monster tied to a script or sequence stay.
- Bosses: bosses trade places between arenas of the same size. Boss flags and drops stay with the
  arena. Story, multi boss and terrain bound fights stay.

Moved monsters are not rescaled, so turning off "Keep difficulty tiers" can put late game enemies
at the start. The full exclusion rules are in `src/randomizer.rs`.

### Custom maps

Preset Info shows whether the edited preset has a custom map and can copy one from another
installed preset, load a `.zax` file, or return to the game map. A file that does not parse as a
map is refused. Save the preset to keep the change. Manager shows which enabled preset supplies
the map and the randomizer: the last enabled one wins, and the randomizer shuffles that map.

### Templates

Manager, "New preset from template", creates a new preset from your own game files for the data
set that is loaded (Enhanced or Classic). The templates are rules built into the app, the only mod
content among them is the Dreamers Vision base, and the game folder is only read. The preset is not enabled automatically. It can
also carry a custom map and randomizer settings. Picking a base template selects its recommended
skill tree and weapon variance, which you can then change.

| Base | Selects |
| --- | --- |
| Vanilla base | Vanilla skill tree, no variance |
| Dreamers Vision | Three class ranks, weapon variance |

| Skill tree | What it does |
| --- | --- |
| Vanilla skill tree | No override |
| Three class ranks | Class 4 and 5 nodes become stat nodes with the same bonus and cost. Item rank requirements 1-5 become 1, 1, 2, 2, 3, so no item gets harder to equip. |
| Stats only | Six stat nodes (Strength, Dexterity, Magic, Wisdom, Endurance, Will) with 99 ranks. No item class requirements. |

"Add weapon variance" sets `UsePlayerWeaponVariance`, which SaS1Resalter applies as 90 to 110
percent on each player weapon hit. The other templates that change the tree need SaS1Resalter too.

Both changed trees keep every node slot, so existing saves load. Under Stats only, points an
existing character spent in other nodes do nothing until the preset is disabled, heavy weapons
can only be used two handed (as at the exact required rank in the game), and there are no flask
nodes: three red flasks and no blue ones. Ranks bought in a stat node stay in the save after
disabling the preset, so use a separate character for it.

A SaS1 preset holds a full item catalog, so a later enabled preset with its own catalog puts the
vanilla item requirements back. Keep a template preset below such presets, or edit the template
preset itself.

#### Dreamers Vision

The Dreamers Vision base is the Dreamers Vision demo mod from Desalinated by Zephyrus Greene,
included with their permission. It is rebuilt from your own game files and needs SaS1Resalter.
Everything it changes is in fields you can see and edit in the preset afterwards:

- `rules/globals.json` and `rules/charactersheet.json`: stagger, arcane, poison, charge attack,
  bow, block, equip load, enemy variance and dual stat scaling rules, and a level cap of 600.
- `loot.zlx`: weapon numbers, dual stat scaling, doubled shield defenses (the mod's shields add
  to defense) and the custom items: Mjöllnir with its lightning pistol, and the Battle Staff with
  its parry shield.
- `item_ext.json`: weapon and armor affixes, the Battle Staff's attack on parry, spears that need
  no higher class to be used in one hand and great weapons that are never one handed.

With Three class ranks, this base lowers item tiers as the mod does: ranks 1 to 5 become
1, 2, 2, 3, 3, and second ranks 2 and 3 become 1 and 2.

Where it differs from the mod on Desalinated:

- Only the demo mod's own changes are ported, not the rest of Desalinated's combat system.
- Mjöllnir's lightning shot and the Tooth Fairy's gas use the loader's built in effects, whose
  damage does not come from the weapon's numbers. The lightning pistol has no `actionEffect`,
  since the loader reads none on weapons.
- Damage blocked into stamina costs one stamina per point, not the block stagger multiplier.
- The Desalinated 3 Tier tree is not copied. Three class ranks converts your own tree.

Not included from Desalinated: the Salt2 template (disabled there) and the RPG template with its
Adv. Stats Only tree (marked work in progress there).

### Salt and Sacrifice

Preset Info has custom maps and an item randomizer. **Custom maps** replaces single game maps with
your own `.zax` files or with the maps of another preset. **Randomizer** shuffles the items of one
time pickups between all maps from a seed. Keys, tomes and traversal tools stay in place, and the
number of each item in the world is unchanged. Enemies and bosses are not randomized. Both are
written on Apply, and everyone online needs the same preset.

The **Map** tab edits any of the game's maps with the same tools as the Salt and Sanctuary one.
Pick a map at the top. Edits stay with the preset when you switch to another map, and saving the
preset stores every changed map. Sprites can also be mirrored here.

## Presets

Presets are game-specific. Salt and Sacrifice uses:

    ~/.config/sas-resalinated/sas2/presets

Salt and Sanctuary uses:

    ~/.config/sas-resalinated/sas1/presets

A Salt and Sanctuary preset stores full loot and monster catalogs (`loot.zlx`, `monsters.zox`), a
shop edit delta (`shop_edits.zdx`), disabled items, upgrade rules, and the working assets snapshot
(custom icons, texture metadata, texture PNGs and character definitions), so it is also a complete
restore point. For both games the enabled order is stored in `enabled.json` in the presets folder.
Salt and Sacrifice also mirrors that order into `BepInEx/config/amione.SaS2Resalter.cfg`.

Enabling a preset puts it at the top of the enabled list. Apply merges from top to bottom and later
entries win, so move a preset down to let it override the ones above it. The generated
`Vanilla (Base)` entry is skipped by the merge. Importing a preset zip normally leaves it available.
Only an older zip whose folder has to be renamed is enabled automatically.

Manager can import a preset zip or a Desalinated mod folder or zip (3.0 Vanilla layout and 2.1
mods such as Sodium Enriched, including legacy 2.1 `charclass/charclass.sjson`) into a new
available preset and show a mapped/unmapped summary report. `--import <path>` does the same at
startup.

## Tab parity

Shared by both games: Manager, Preset Info, Items, Monsters, Textures, Animations, Skill Tree,
Character Classes, Item Icons, Shop and Spells, plus the common settings and UI theme
editor. Spells edits
magic items and extended spell definitions, adds custom spells, and includes a full-screen node
graph script editor with value wires, custom functions, validation and dry-run. Spell scripts
deploy as `spell_defs.json` and `spell_scripts.json` in the loader config folder; see
`docs/sidecars.md`.

Salt and Sacrifice only: Talisman Boosts, Artifact Boosts, Weapon Classes, Projectiles,
Hazeburnt Spawns and Mage Spawns. Mage Spawns picks the mage of every roaming, hunt and bounty
slot, with its tier, behavior and hunt texts, and the pool and rounds of the gauntlet, in `rules/magespawns.json`. Mages cloned in the
Monsters tab can be used too. Weapon Classes sets stamina cost and poise damage per weapon and ranged
subtype in `rules/weaponclasses.json`. Talisman and artifact boosts can also take an expression
of the player's level, stats, current pools, silver and experience instead of a numeric range.

Character Sheet is in both games. SaS2 has its own field table (base stats, softcap, stamina
regen, run speed, parry window, death losses, sell ratio and fall damage) in
`rules/charactersheet.json`.

Globals is in both games. SaS2 has the armor defense divisor and status effect ratios for
damage, duration, buildup and threshold.

Both Items tabs have a Bonus section stored in `item_ext.json`. In SaS2 it covers passive pool,
damage, defense, recovery and loot bonuses of armor, weapons, ranged weapons, talismans and
artifacts.
Each value is a number until its Formula button switches it to an expression, and Formula help
lists the variables.

Salt and Sanctuary only: Creed Items and Hit Table.

Scaling & Upgrades is in both games. Both edit letter scaling thresholds, with each game's own vanilla
values, saved in `rules/letterscaling.json`. In SaS2 it also binds spell scripts to
consumables. It edits upgrade material groups saved in
`rules/lootupgrades.json`. SaS2 groups set the material and count for each level from +0 to +10,
and Add level lets their items go higher.

Both Character Classes editors load the deployed `rules/charclass.json` override when a game
folder is opened, and the loads clear when the preset is loaded. Custom classes are appended
after the eight vanilla classes in both games. The save formats limit starting class skills to
two in Salt and Sanctuary and three in Salt and Sacrifice; the editors expose exactly those
slots.

Salt and Sacrifice Skill Tree edits `SkillTree/data/skilltree.zsx` with node fields, 13 languages,
background image layers from `logos.xnb` and `logos.zsx`, custom nodes using existing node types
0-31, validation and undo/redo. Preset Info stores it in the preset assets and Apply writes it to
`BepInEx/config/amione.SaS2Resalter/SkillTree/data/skilltree.zsx`; the trailing 2536 bytes of the
installed file are preserved across round trips. Background cells pick from the logos sheet.
Stat nodes can override their max rank, saved in `skilltree_ext.json`.

Both skill tree editors have a localization table for the selected node and a JSON export and
import for every node, with the same exchange shape: `schema` 1 and `nodes` entries of `index`,
`name`, `titles`, `descriptions` and `base_descriptions`. Import matches by unique name, or by
index and name for duplicates, and empty vectors keep the existing text. The text is stored in
the skill tree file, so no loader sidecar is involved.

Numeric reference fields use Pick buttons next to the normal inputs. Pick popups share a
searchable modal style based on the Add Items tile grid: SaS1 item type and upgrade material,
cast flags and SaS2 spell class, SaS2 monster type/subtype/held icon and SaS1 monster type, and
animation frame references and part tile indices. Animation `specTex` stays numeric: the game
reads and writes it but does not use it as a reference. Existing direct inputs remain editable.

Editor tabs other than Manager and Preset Info show a warning when no preset is loaded or saved,
or when Preset Info has no name. The warning reads
`You haven't loaded or saved a preset, this might discard your changes` and offers Okay, Go to
preset info (which focuses the Name field) and Ignore (which proceeds and stops showing the
warning for the rest of the session). Saving a new preset or loading one clears the guard.

Loot, monsters, dialog, shops, textures, animations and custom assets flow through presets for both
games. Salt and Sanctuary Apply writes only to `BepInEx/config/amione.SaS1Resalter`; no game file is
replaced. Texture metadata, texture PNGs and character definitions are applied as loader overrides
(`texturesheet/data/master.zcm`, `textures/<name>.png` and `character/data/<name>.zsx`). The Items
and Monsters tabs provide the same add, clone, delete, reset-to-vanilla, multi-edit and
show-modified workflow as Salt and Sacrifice.

Language selectors use short labels (EN, RU, and so on) and hide unused slots by default. Settings
-> Configure -> Display has a "Show unused language slots" option to reveal every slot.

"Max sprites" in the same place limits how many sprites the Map tab draws at once (25000 by
default, 0 for no limit). Lower it if a zoomed out map is slow.

The top tab bar wraps onto extra lines when needed. "Use dropdown tabs" (on by default in
Settings -> Configure -> Display) groups related tabs under hover or click dropdowns: Items (Items, Weapon Classes,
Talisman Boosts, Artifact Boosts, Creed Items, Shop, Scaling & Upgrades, Item Icons), Player (Character Sheet,
Character Classes, Skill Tree), Creatures (Monsters, Animations, Hazeburnt Spawns, Mage Spawns) and Combat
(Spells, Projectiles, Hit Table, Globals). Each game lists only the tabs it has. Manager, Preset
Info, Map and Textures stay direct buttons. Turning it off shows every tab inline in the same
grouped order, wrapping across lines.
Groups with only one available tab in the current game show that tab directly. The save editor tab
bars also wrap onto extra lines.


## Build

    cargo build --release

For Linux and Windows release zips:

    ./build_and_zip.sh

To build against a `sas-parser` checkout next to this repo, before its changes are pushed:

    ./local_build.sh

It passes its arguments to cargo, for example `./local_build.sh test`.

The `Cargo.toml` uses git dependencies on `sas-parser` and `sas-ui` with local `[patch]`
blocks pointing at `../sas-parser` and `../sas-ui` for development. Comment out the patches
when building a standalone checkout.

## Run

    ./target/release/sas1-resalinated
    ./target/release/sas2-resalinated

Choose the game folders in the Game Paths menu, which shows the current path under each button.
The same menu switches between the two games and has "Pick game on startup", which asks which
game to edit when the app starts. Ticking "Remember" there always starts that game and turns the
question off. `--game-folder` skips it and opens that folder's game.
Apply writes loader overrides; the game reads them at startup
or when it returns to the main menu. Restart the game or return to the main menu after Apply.

CLI options:

- `--import <path>` imports a preset zip or a Desalinated folder or zip at startup and shows the
  result in the Manager tab.
- `--game-folder <path>` uses that game folder for this run without saving it to the config.
- `--hide-lootdef-logging` and `--hide-monster-logging` silence catalog parse logs.
- `--help` prints usage.

## Notes

- Windows release builds open no console. Output still reaches the terminal when the app is
  started from one.
- Crash logs are written to the `logs` folder in the config folder, and only the newest three are
  kept.
- UI Theme has a Node Editor tab, which follows the UI theme unless you turn that off.

- SaS1 loot and monster catalogs are written in the same binary layout the game reads.
- Moving a SaS1 loot item between categories resizes its value and upgrade path arrays to the
  counts required by the new category.
- SaS1 `master.zcm` uses the simpler cell format without subflags; SaS2 keeps its subflag format.
- XNB loading supports DXT1, DXT3 and DXT5 textures.
- On Wayland, enable `Force XWayland on Wayland` in Settings if the saved window position is not
  restored. Native Wayland cannot query the window position with the current UI library.

## Credits

- [Salt and Sanctuary: Desalinated](https://www.nexusmods.com/saltandsanctuary/mods/9) by
  ZephyrusGreene for the data format, affix and action effect reference, and the recompiled
  tools that informed this editor.
- Zephyrus Greene for the Dreamers Vision demo mod, included as a preset template with their
  permission.
- Jamezila (Ska Studios) for sharing the original Skill Tree Editor, Character Animator and Map
  Editor tools used as reference.
