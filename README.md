# sas-resalinated

Mod editor for Salt and Sanctuary and Salt and Sacrifice.

It works like the Minecraft resource packs screen, except you can also edit what's in the packs
(here called presets). Your game files are never modified. The editor writes to the loader's
folder in `BepInEx/config`, and the loader applies the changes when the game runs.

You need BepInEx for [Salt and Sanctuary](https://www.nexusmods.com/saltandsanctuary/mods/109) or
[Salt and Sacrifice](https://www.nexusmods.com/saltandsacrifice/mods/43).
The loader mods, SaS1Resalter and SaS2Resalter, are inside the editor.

## Getting started

1. The editor finds your Steam games by itself. If it doesn't, pick the folder in the Game Paths menu.
2. Press Install mod at the top. When you start a newer editor, it updates the mods in both games by itself.
3. Change something in any of the tabs.
4. In Preset Info, name your preset and save it.
5. In Manager, enable the preset and click Apply Now.
6. Start the game, or return to the main menu if it's already running.

The version from GitHub can also check for a newer version, which makes 1 call to GitHub at every start,
and install it by itself. It asks you first. To change your answers, use Settings -> Configure -> General.
The version on Nexus Mods never goes online.
After an update it shows what changed, and the Changelog button at the top shows it again.

A newly enabled preset goes to the top of the list. When two presets change the same thing, the
lower one wins.

Manager can also import preset zips, and Desalinated mods as a folder or zip.

One program edits both games. If you have both, it asks which one to open, and you can switch in the
Game Paths menu.

## What you can edit

Both games:

- Items, shops, item icons, letter scaling and upgrade materials
- Monsters, animations and textures
- Skill tree, starting classes and player stats
- Spells, with a node graph for scripting your own
- Projectiles
- Maps and map sprites, including new ones
- Global combat values

Only Salt and Sanctuary has Creed Items and Hit Table. Only Salt and Sacrifice has Talisman Boosts,
Artifact Boosts, Weapon Classes, Hazeburnt Spawns and Mage Spawns.

To make your own mage for Salt and Sacrifice, clone one in the Monsters tab, then choose where it
appears in Mage Spawns.

The files written for the loader are described in [docs/sidecars.md](docs/sidecars.md).

## Controls

Texture cells, hitboxes, animation parts, map sprites and skill tree backgrounds have handles:

| Input | Action |
| --- | --- |
| Drag an edge or corner | Resize. Shift keeps the proportions, Alt resizes from the center |
| Drag the inside | Move. Press Shift after you start to stay on one axis |
| Drag just outside a corner | Rotate. Shift snaps to 15 degrees |
| Arrow keys | Move by 1, or by 10 with Shift |
| Esc | Cancel the drag |
| Ctrl+Z | Undo |

Hitboxes can only be resized, and texture cells can't be rotated.

In the Map tab:

| Input | Action |
| --- | --- |
| Click | Select on the current layer. Click again for the object below |
| Ctrl+click | Select on any visible layer |
| Shift+click | Place the selected sprite |
| Right drag | Rotate, or scale with Shift |

The Map Sprites tab shows every sprite the maps can use.
You can replace a sprite's image, move its pivot, copy it or add your own images.
Changing a sprite of the game changes it everywhere on the map, so make a copy if you only want it in some places.
"Place on map" picks the sprite in the Map tab.
Everyone in an online game needs the same preset.

If a zoomed out map is slow, lower "Max sprites" in Settings -> Configure -> Display.

## Salt and Sanctuary

### Enhanced and Classic

The editor opens the Enhanced data, which is what the current game uses. Classic is the balance from
before patch 1.0.1.0, kept for old characters. To edit it, turn on "Show the Classic/Enhanced switch"
in Settings -> Configure -> General. Switching discards unsaved edits.

### Randomizer

Preset Info can shuffle items, enemies and bosses from a seed. Keys, boss drops and story items stay
where they are. Start a new character after changing the seed or options.

Enemies aren't rescaled, so with "Keep difficulty tiers" off you can meet late game enemies at the
start.

### Templates

"New preset from template" in Manager builds a preset from your own game files. You pick a base and
a skill tree:

- **Three class ranks** turns class 4 and 5 nodes into stat nodes and lowers item requirements to
  match.
- **Stats only** leaves six stats with 99 ranks each and removes class requirements from items.

Existing saves load with both trees. With Stats only, points you spent in other nodes do nothing
while the preset is on, heavy weapons need two hands, and you get three red flasks and no blue
ones. The ranks you buy stay in the save after you turn the preset off, so use a separate character.

If another enabled preset changes items, put the template below it. Otherwise the old item
requirements come back.

The **Dreamers Vision** base is a port of Zephyrus Greene's demo mod for Desalinated, included with
their permission. See [what's different](#dreamers-vision).

## Salt and Sacrifice

Preset Info can replace single maps and shuffle one time pickups between all maps. Keys, tomes and
traversal tools stay where they are, and enemies aren't randomized. Everyone in an online game
needs the same preset.

## Differences from Salt Tools / Desalinated

Salt Tools' SkillTreeEdit and MapEdit save straight to the file you have open. Here your edits go into a
preset, so you can turn them off again. The skill tree editor also has undo.

These parts of Salt Tools aren't in the editor:

- The ragdoll test, pixelizer and batch repair tools of CharEdit
- Machine translation and the star map export of SkillTreeEdit
- The lighting, water and particle preview of MapEdit, and its minimap export

Desalinated 3.0 and 2.1 mods can be imported. The report in Manager lists anything that couldn't be
converted. Desalinated's Salt2 and RPG templates aren't included, since Salt2 is disabled there and RPG is
marked as work in progress.

### Dreamers Vision

The template changes:

- Stagger, arcane, poison, charge attack, bow, block, equip load, enemy variance and dual stat scaling
  rules
- The level cap, which is now 600
- Weapon numbers, and doubled shield defenses, because shields add to your defense
- Weapon and armor affixes
- Spears need no higher class to be used in one hand, and great weapons always need two
- Two new items: Mjöllnir with its lightning pistol, and the Battle Staff, which has a parry shield and
  attacks on parry

With Three class ranks, item classes 1 to 5 become 1, 2, 2, 3, 3, as in the mod.

You can edit all of it in the preset afterwards. It differs from the mod on Desalinated in a few ways:

- Only the mod's own changes are included, not the rest of Desalinated's combat system.
- The damage of Mjöllnir's lightning shot and the Tooth Fairy's gas doesn't come from the weapon.
- Damage blocked with stamina costs one stamina per point, without the block stagger multiplier.
- Three class ranks converts your own skill tree. Desalinated's 3 Tier tree isn't included.

## Files

Settings, presets and crash logs are in `~/.config/sas-resalinated`, or `%APPDATA%\sas-resalinated`
on Windows. Presets are in `sas1/presets` and `sas2/presets`.

On Wayland, turn on "Force XWayland on Wayland" in Settings if the window position isn't remembered.

## Command line

- `--import <path>` imports a preset zip, or a Desalinated folder or zip.
- `--game-folder <path>` uses that game folder for this run only.
- `--hide-lootdef-logging` and `--hide-monster-logging` hide the catalog logs.
- `--help` lists the options.

## Build

    cargo build --release

`./build_and_zip.sh` makes the Linux and Windows release zips in `out/`, and `./build_and_zip.sh nexus` the ones for
Nexus Mods. Those are built with `--no-default-features`, which leaves out everything about updates.

`./local_build.sh` builds with the `sas-parser` folder next to this repo instead of the one on
GitHub. Arguments go to cargo, for example `./local_build.sh test`.

Add the changes of a new version to the top of `CHANGELOG.md`. The popup, the GitHub release and the Nexus changelog all use it, and the build fails without an entry.
Start a line with `GitHub version: ` to leave it out of the Nexus version and the Nexus changelog.

### Mods

The loaders are in `mods/SaS1Resalter` and `mods/SaS2Resalter`. Code that both use is in `mods/shared`.

1. Put the game and BepInEx dlls in `lib` of the mod.
2. Write the path of your game folder in `.gamelocation` to copy the mod there after every build.
   `-p:GamePath=folder` uses another folder.
3. Run `dotnet build -c Release` in the folder of the mod.

This also copies the mod to `mods/dist`, which the editor has built in, so build the mods before the
editor and commit that folder. The editor and the mods share the version in `Cargo.toml`.

`mods/run_tests.sh` runs the tests that don't need a game.

## Credits

- [Salt and Sanctuary: Desalinated](https://www.nexusmods.com/saltandsanctuary/mods/9) by
  ZephyrusGreene for the data format, the affix and action effect reference, and the recompiled
  tools that informed this editor.
- Zephyrus Greene for the Dreamers Vision demo mod.
- Jamezila (Ska Studios) for sharing the original Skill Tree Editor, Character Animator and Map
  Editor.
