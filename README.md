# sas-resalinated

Game data editor for Salt and Sanctuary and Salt and Sacrifice.


## Editions

Two binaries are built from the same code:

- `sas1-resalinated` for Salt and Sanctuary
- `sas2-resalinated` for Salt and Sacrifice

The edition picks the default game and its own config folder:

    ~/.config/sas1-resalinated/config.json
    ~/.config/sas2-resalinated/config.json

Both editions can edit either game. The game is detected from the selected folder. The SaS1 edition
starts on Salt and Sanctuary and the SaS2 edition starts on Salt and Sacrifice. Use File -> Set Game
Folder to switch. The two configs are independent. The old shared config is copied into the edition
config on first run.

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
- Custom icons: the Images tab imports PNG icons into a separate custom atlas. An item uses a
  custom icon with Image = 1024 + local index. Apply composites the merged icon set into
  `BepInEx/config/amione.SaS1Resalter/textures/custom_items.png`; SaS1Resalter redirects those draws.
- Shops: the Shop tab edits per-merchant dialog nodes and their item shelves, with gates, plus All
  Shops, All Transmutes and All Upgrades. Transmute and upgrade menu nodes link to the matching
  editor. Command entries stay read-only.
- Textures: browse `texturesheet/data/master.zcm`, view the sheet, select a cell and edit its
  rectangle, origin, char_ref and flags. Add Cell (both games) fills the first empty cell slot or
  appends a new blank cell and selects it. Import a PNG override for a texture and open the override
  in an external editor. Preset Info saves the cell metadata and PNGs with the preset assets, and
  Manager Apply writes them to the loader. Export any sheet to PNG.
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
  collision or area overlay. Layers 0 to 18 hold sprite segs and layer 19 holds entities; click
  selects on the selected layer, Ctrl+click picks from any visible layer, drag moves, right drag
  rotates (Shift scales). Segs and entities can be placed from the sheet palette or monster list,
  replaced, duplicated, deleted and reordered; sequence seg IDs follow deletes and reorders.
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
- Manager and Preset Info: the same preset flow as Salt and Sacrifice. Apply writes every merged
  catalog to `BepInEx/config/amione.SaS1Resalter`, mirroring the game's relative layout. Game data
  files are never replaced or modified.
- SaS1Resalter handles the loader side. Install `amione.SaS1Resalter.dll` in `BepInEx/plugins`;
  see its README for override paths, custom icons, upgrade rules and main-menu hot reload.

### Enhanced and Classic

Salt and Sanctuary ships two data sets. Enhanced is the current mode added in patch 1.0.1.0: it
has the rebalanced stats, new items and every later balance change. Classic is the legacy
pre-patch balance, kept only for old characters.

The editor opens Enhanced by default. Settings -> Configure UI has a "Show the Classic/Enhanced
switch" option (off by default) that adds the switch to the Salt and Sanctuary tab bar. If an old
install has no Enhanced files, the editor falls back to Classic automatically.

Switching modes asks for confirmation. On OK, the editor reloads the selected data set, keeps
Preset Info (including unsaved fields) and reapplies a loaded preset on the new data set.
Unsaved data edits are discarded.

Background image layers are stored separately per mode in the trailing `imgs` block of each
`skilltree.zsx`. SaS1Resalter keeps both image arrays and applies the active mode's array when
the game switches mode, so Enhanced and Classic backgrounds are independent.

## Presets

Presets are game-specific. Salt and Sacrifice uses:

    ~/.config/sas-resalinated/presets

Salt and Sanctuary uses:

    ~/.config/sas-resalinated/sas1-presets

A Salt and Sanctuary preset stores full loot and monster catalogs (`loot.zlx`, `monsters.zox`), a
shop edit delta (`shop_edits.zdx`), disabled items, upgrade rules, and the working assets snapshot
(custom icons, texture metadata, texture PNGs and character definitions), so it is also a complete
restore point. The enabled order is stored in `enabled.json` in the same folder. Salt and Sacrifice
keeps using the loader's enabled list in `BepInEx/config/amione.SaS2Resalter.cfg`.

Manager can import a preset zip or a Desalinated mod folder or zip (3.0 Vanilla layout and 2.1
mods such as Sodium Enriched, including legacy 2.1 `charclass/charclass.sjson`) into a new
available preset and show a mapped/unmapped summary report. `--import <path>` does the same at
startup.

## Tab parity

Shared by both games: Manager, Preset Info, Items, Monsters, Textures, Animations, Skill Tree,
Character Classes, Images (custom icons), Shop and Spells, plus the common settings and UI theme
editor. Spells edits
magic items and extended spell definitions, adds custom spells, and includes a full-screen node
graph script editor with value wires, custom functions, validation and dry-run. Spell scripts
deploy as `spell_defs.json` and `spell_scripts.json` in the loader config folder; see
`docs/sidecars.md`.

Salt and Sacrifice only: Talisman Boosts, Artifact Boosts, Projectiles and Hazeburnt Spawns. Those
systems have no equivalent in Salt and Sanctuary.

Salt and Sanctuary only: Map, Creed Items, Helpers, Globals, Hit Table and Character Sheet.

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
-> Configure UI has a "Show unused language slots" option to reveal every slot.

The top tab bar wraps onto extra lines when needed. "Use dropdown tabs" (on by default in
Configure UI) groups related tabs under hover or click dropdowns: Equipment (Items, Talisman
Boosts, Artifact Boosts) and Characters (Monsters, Animations, Character Classes, Hazeburnt
Spawns). Turning it off shows every tab inline in the same grouped order, wrapping across lines.
Groups with only one available tab in the current game show that tab directly. The save editor tab
bars also wrap onto extra lines.


## Build

    cargo build --release

For Linux and Windows release zips:

    ./build_and_zip.sh

The `Cargo.toml` uses git dependencies on `sas-parser` and `sas-ui` with local `[patch]`
blocks pointing at `../sas-parser` and `../sas-ui` for development. Comment out the patches
when building a standalone checkout.

## Run

    ./target/release/sas1-resalinated
    ./target/release/sas2-resalinated

Choose the game folder in Settings. Apply writes loader overrides; the game reads them at startup
or when it returns to the main menu. Restart the game or return to the main menu after Apply.

CLI options:

- `--import <path>` imports a preset zip or a Desalinated folder or zip at startup and shows the
  result in the Manager tab.
- `--game-folder <path>` uses that game folder for this run without saving it to the config.
- `--hide-lootdef-logging` and `--hide-monster-logging` silence catalog parse logs.
- `--help` prints usage.

## Notes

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
- Jamezila (Ska Studios) for sharing the original Skill Tree Editor, Character Animator and Map
  Editor tools used as reference.
