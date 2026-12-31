# SaS1Resalter

Note: AI was used for writing some of the code in this mod

Loader for Salt and Sanctuary catalog, shop and asset overrides written by the Resalinated
editor.

This mod is part of the Salt and Sacrifice mod port for Salt and Sanctuary. It requires
[SaltedBepInEx](https://github.com/xamionex/SaltedBepInEx).

## What it does

The game reads its data from `loot`, `monsters`, `dialog`, `texturesheet` and `character`
folders. SaS1Resalter looks for a matching override under:

    BepInEx/config/amione.SaS1Resalter/

If an override is missing, the original game file is used. Game files are never replaced.

- Maps: `map/data/enhanced/fortress.zax` and `map/data/classic/fortress.zax` replace the
  game map when present. If an override map fails to load, the loader logs the error, reads the
  game map instead and skips that file until Apply writes a new one. Randomized maps from the
  editor use the same files, so the loader does not read `randomizer.json`.
- Loot, monster, dialog, texture sheet, character and skill tree overrides use the same
  relative paths: `skilltree/data/classic/skilltree.zsx` and
  `skilltree/data/enhanced/skilltree.zsx`.
- Skill tree background image layers are kept per variant. The loader captures the trailing
  image blocks from both `skilltree.zsx` files and applies the active mode's array when the
  game switches between Enhanced and Classic.
- `skilltree_ext.json` stores per-node max level overrides and per-rank skill affixes keyed by
  node name or `name@index` for duplicate names. A `name@index` key targets one node and wins
  over a plain name key. Max level overrides (including the extended Vitality and Luck max of 5)
  are applied to the loaded tree; per-rank affixes are validated and cached for the affix engine.
- Extended skill node types 33 (Vitality) and 34 (Luck) update runtime stats without changing
  the save format. 4 starting class skills and 6 creed item slots are not stored because the
  save has 2 class unlock slots and 4 creed unlock rows per creed.
- `rules/charclass.json` overrides the 8 starting classes and can append `custom_classes`
  (localized titles, armor, two loadouts, 6 consumable and incantation slots, 4 rings, two
  starting skills and starting level). The loader applies it after `ClassCatalog.Init`, keeps
  vanilla classes when the file is missing or invalid, reloads it from the main menu, and
  extends the SelectClass menu for custom entries.
- `upgrade_rules.txt` overrides per-level upgrade materials, counts and salt costs. Rules can
  have any number of levels; the level count sets the item's maximum upgrade rank. The loader
  also supports item names above +VII and patches the upgrade compare preview.
- `rules/lootupgrades.json` defines named upgrade groups with arbitrary material levels and an
  optional item list. Groups are used for items without explicit `upgrade_rules.txt` entries.
- `rules/creeditems.json` overrides creed `altMonsterStr` and the four save-safe consumable
  slots per creed after `Creeds.Init`.
- `rules/letterscaling.json` overrides the stat scaling letter thresholds shown in item
  tooltips. Missing entries keep the vanilla thresholds.
- `rules/charactersheet.json` overrides the Desalinated character sheet groups. Wired runtime
  fields: base stats, health, focus, stamina, drop rate, equip load, softcap and softercap
  ratios, CustomDualStatsOn softcaps, heathPerLevel, healthPerVit, defensePerLevel,
  focusPerWill, staminaPerWill, dropratePerWill, dropratePerLuck, loadPerEnd, maxLevel (level
  cap checks and salt table), upgrade toggles and MaxItemRank, Wounds_DamageRatio,
  Wounds_MaximumHP, Fatigue_StaminaRatio, Fatigue_MaxSP, StaminaCanGoNegative, run speed base
  and equip factor, roll weight thresholds, Melee_DamageRatio, Death_GoldLossRatio, respawn
  starting/default locations, fall_Pain/fall_LedgePain/fall_GreaterPain,
  items.DisableTwohandStaggerBoost, items.DisableTwohandStrengthBoost,
  blockRules.BlockStaggerStaminaMultiplier and BlockBaseStaminaCost, stamina Regen,
  Regen_EquipFactor, Regen_BlockMultiplier, Regen_PauseFactor and Cost_DodgeRoll,
  Cost_Jump, Cost_BlockJump, Cost_DartBrand, charge Melee_StaggerRatio, Melee_StaggerBonus
  and Melee_ShieldBreakerPoiseBonus, Bow_BowsUseChargeup and Bow_DamageRatio,
  stagger.Stagger_KnockbackRatio, sanctuary RedPotions, BluePotions, CreedItemOne through
  CreedItemFour and NPCSanctuaryMultiplier, skillTree.ClassSkillsGiveStats,
  blockRules.BlockDamageAbsorbedByStamina, BlockStaminaDamageOverflowRatio,
  ShieldAddsDefense, BlockIsDirectional, ArmorBenefitsBlock and BlockStaminaRegenPause,
  chargeAttacks.Bow_ArrowDistanceRatio and Bow_BowAimDurationRatio, Melee_StaminaRatio,
  stagger.Stagger_DurationRatio, Stagger_BigHitPoiseRatio and Stagger_BigHitWeightRatio,
  stagger monster duration and poise break reset decay rules and
  fallDamage.fall_DeathAltPain (paired with ON_FALL_NO_DEATH).
- `rules/globals.json` overrides global combat rules. Wired runtime fields:
  defenseRules.ArmorDefenseDivisor (damage reduction), defenseRules.ArmorPoiseDivisor
  (shield poise), UseEnemyEvade/MaxEvadeChance (enemy damage skip), damageRules
  UsePlayerWeaponVariance (+/-10 percent assumption), UseEnemyDamageVariance,
  EnemyAtkVariance_Val, defiledFlaskRules DefiledBonusDamageRatio and DefiledResistFactor,
  fireDamageRules FireBurstDamRatio_Val and FireDotRatio_Val, lightningDamageRules
  LitBurstDamRatio_Val, LitDotRatio_Val and LitDrainStaminaRatio_Val, and
  poisonDamageRules.PoisonDotRatio_Val. Also wired: BuffsIgnoreBlock, poison base buildup,
  burst damage and duration, fire duration and bonus wounds, lightning duration, arcane
  burst, DoT, duration and fatigue rules, and stagger monster duration and reset decay.
- `rules/hitstable.json` overrides per-trigger hit rows keyed by trigger name. Wired values:
  damagePercent (melee damage scale correction), staggerAdd (melee poise scale correction),
  staminaCost, staminaCostOneHand and staminaRegenFreeze (CharTrigs trigger values). The
  vanilla defaults are embedded in `RulesLibrary.cs` so a missing or invalid file leaves the
  vanilla behavior unchanged.
- Affix runtime: `AffixRules.cs` evaluates affix value expressions with `ValueExpr.cs` and
  stacks item, skill and char affixes with the charsheet multiplicative flags.
  `AffixLibrary.cs` collects affixes from `item_ext.json`, `skilltree_ext.json` and
  `charactersheet.json` charAffixes, and `AffixPatch.cs`/`AffixExtraPatch.cs` hook stats,
  HP/MP/SP pools and regen, run speed, defense types, physical and magic attack damage,
  stagger attack and knockback, on-hit HP/MP/SP/salt/poison/projectile/elemental balance
  attack and spell triggers, block/parry/get-hit/kill triggers, parry duration, thorns,
  potion and buff affixes on item use, charge damage and stamina cost, global stamina cost,
  spell focus cost, item find, gold, salt and fall damage reduction. Attack speed, cast
  speed, roll animation speed, charge animation speed, reach, charge reach, attack slide,
  melee/ranged/spell crits, stagger recovery, stagger defense, ON_FALL_NO_DEATH, wound and
  fatigue bar modifiers, body-part damage multipliers, cost categories, elemental balance,
  barrage hits, piercing projectiles, item drop chance, gore, extra light, thorns on hit,
  projectile reflection, weapon missile and gunblade overrides, additional potion buffs and
  the ICON_* HUD status overlays are also wired. Items without item_ext affixes stay on the
  vanilla flag/special path with no double application. Active potion buffs are tracked with
  their affix duration and merged into affix totals while active.
- Action effects: `ActionEffectLibrary.cs` reads `action_effect` from `spell_defs.json` and
  `fields.actionEffect` from `item_ext.json` and maps built-in names to script definitions run
  by the existing cast ScriptVm host. Magic built-ins: LitBolt, LitBoltSingle, LitArc,
  FlashFire, FireBall, DarkCoil, DarkCoilSingle, DarkSwarm, DarkSwarmSingle, PoisonGas,
  PoisonGasInstant, HolyRay, Revive, LitBall, LitBarrage, LitStorm, DragonFire, WildFire,
  FlameBarrage, DarkReach, FlameGuardian, FlameOrbiters, HolyOrbiters, GuardianBlade,
  StaticGeist. Consumable and thrown built-ins: Sip, Crush, Eat, Rub, Enchant, Expunge_Enchant,
  Stomp, CallingHorn, WillHorn, CoopBell, Torch, EggWrath, CrystalSphere, BellReturn,
  BOTTLE_MSG, BloodPot, WaterPot, FirePot, Grenado, LitPod, FireDagger, PoisonDagger,
  CreedPoisonDagger, Dagger, FlyingAxe, FireStar, Potato. Ammo action effects (Arrow,
  ArrowFire, ArrowPoison, ArrowSteel, Bolt, BoltFire, BoltPoison, DarkArrows, FlintShot,
  FlintShotLit, FlintShotPoison) run from `ActionEffectHooks.cs`, consume the ammo slot like
  vanilla and spawn the arrow with the ammo flags. Thrown items use the void FireUseItem hook.
  Weapon arts trigger from BLOCK_LIGHT_ART and BLOCK_STRONG_ART affix properties on
  block plus light/strong with a 400 ms cooldown and plays the light/strong attack animation
  instead of the parry animation. Bow charge release triggers ON_CHARGE_RELEASE_THROW_PROJECTILE
  through the same affix property path. Thrown built-ins spawn the vanilla lobbed projectile
  particles (firepot, grenado, waterpot and dagger variants) at the release-frame FireUseItem
  call. Ammo built-ins pass their element through the ammo flag helper, bow charge scales arrow
  speed, Icon_1 through Icon_28 run sanctuary claim overlay effects, and weapon override affixes
  replace the ranged shot projectile. Unknown names or missing files fall back to vanilla
  spell/item behavior and log once.
- Item behaviour (`ItemBehaviourPatch.cs`): `item_ext.json` shield fields `parryAnim` and
  `parryTime`, and the weapon field `weaponShieldLink`, which parries with that shield while no
  real shield is held. A weapon's `requirements.requiredSkill` of `never` keeps it two handed and
  `twohand` lets it be held in one hand as soon as it can be held in two.
  Weapons with `weaponSpellDamage` use it instead of their attack to power spells. `bashDamage` and
  `bashScaling` replace a shield's bash damage. Consumables take `consumeDepletes`, `staminaCost`,
  `focusCost` and `affixesReplaceEffect`.
  `items.InactiveLoadoutCostsEquipLoad` adds the other loadout's weapons to the equip load,
  counting an item held in both once. With `blockRules.ShieldAddsDefense` and
  `ArmorBenefitsBlock` off, armor still reduces blocked damage and shield stability counts
  against `defenseRules.ArmorPoiseDivisor`. Weapon missile and gunblade overrides spend the
  loaded ammunition.
- Spell costs (`SpellRulesPatch.cs`): `focus_cost`, `stamina_cost`, `balance_type` and `balance_value` in
  `spell_defs.json` replace the game's for spells, incantations and prayers. Scripted spells pay the
  same costs. `affixesReplaceEffect` in `item_ext.json` casts a spell with only its affixes.
- `rules/projectiles.json` changes built in projectiles and defines custom ones. `projectiles`
  entries match a spawned particle by owner side, particle type and spawn flags, so player and
  enemy projectiles are separate. `speed`, `lifetime`, `size` and `damage` are multipliers,
  `gravity` is absolute (with `base_gravity` naming the value it replaces), `element` moves all
  damage to one element, `pierce` is `pierce` or `never` and overrides the piercing affixes, and
  `pierce_kept` scales damage per extra target. `on_hit` and `on_expire` list `area`, `effect`,
  `sound` and `heal` effects. `custom` entries also give `spawn_flags`, `base_speed`, `layer` and
  `script_id` (a graph script in `spell_scripts.json`), and their names work wherever an action
  effect name does. Changes apply to particles spawned after the file is read again. Code is in
  `ProjectileRules.cs` and `ProjectilePatch.cs`.
- `ValueExpr.cs` implements the shared Desalinated value expression parser and evaluator used
  by both loaders and verified against the shared JSON fixture.
- `mods/tests/SaS1Rules` runs the affix stacking fixture and the rules library checks on net8.
- `rules/texturelist.json` and `textures/<file>.png` register custom textures at startup.
  Entries with `sprite_reference` clone that vanilla sheet's sprite cells and type and add the
  new texture name to the game texture dictionary before loot and monster catalogs load, so
  weapons, armor, shields, monsters and scripts can draw custom PNG textures. Entries without
  `sprite_reference` stay script-VFX textures.
- `textures/<name>.png` overrides a texture by name.
- Weapon, armor, shield and monster sheets that a preset adds to `texturesheet/data/master.zcm` load
  from `textures/<name>.png` too. They need no entry in `rules/texturelist.json`.
- Map sheets that a preset adds to `texturesheet/data/master.zcm` load from `textures/<name>.png`. Without
  that image their sprites are invisible and the loader logs a warning.
- `textures/custom_items.png` provides icons for custom items. It is a 32-column atlas of 128
  pixel cells.
- `spell_defs.json` and `spell_scripts.json` bind custom or edited spells to scripts. The cast
  hook runs `CharTrigSpells.TryTrigs` script events and keeps the vanilla path for unbound spells.
  Cast scripts run `cast` synchronously, schedule `tick` and `expire` while the caster is alive,
  and run `hit` once per cast and enemy when a cast-owned projectile, effect or direct damage
  command hits an enemy (`hit_target()` returns that enemy id). Invalid files are logged and the
  previous valid data is kept.
- PNG overrides and the custom atlas use the managed PNG decoder and keep straight alpha like the
  game's own textures, so semi-transparent edges look the same as in the game.
- The texture hook is a postfix on FNA `Texture2DReader.Read`. The vanilla read consumes the XNB
  stream first; the override then replaces the result and disposes the vanilla texture. A missing
  or invalid PNG falls back to the vanilla texture.

## Install

1. Install SaltedBepInEx and check that the game starts through `run_bepinex.sh`.
2. Press Install mod in Resalinated, or copy `mods/dist/amione.SaS1Resalter.dll` into
   `BepInEx/plugins/SaS1Resalter/`.
3. Apply a preset in Resalinated, then start the game.

## Hot reload

- Loot, monster, dialog and skill tree overrides reload when the game reaches the main menu.
- A failed catalog parse restores the previous catalog instead of leaving an empty one.
- Upgrade rules reload immediately.
- Map overrides are read by the game at startup and again when a save loads.
- The manual check of skill tree hot reload did not pass. Restart the game if an applied tree does
  not show.
- `rules/creeditems.json`, `rules/letterscaling.json` and `rules/lootupgrades.json` reload at the
  main menu.
- `rules/charactersheet.json`, `rules/globals.json` and `rules/hitstable.json` reload at the
  main menu; affix caches are invalidated on rules and skill tree reloads.
- Applying overrides while a save is loaded is not supported. Return to the main menu or restart.

## Build and tests

See Mods in the [main README](../../README.md#mods). `mods/run_tests.sh` runs the tests.

## Credits

- Zephyrus Greene for the Dreamers Vision demo mod. It is the Dreamers Vision preset template in
  Resalinated, which this loader applies, with Zephyrus Greene's permission.
- [Salt and Sanctuary: Desalinated](https://www.nexusmods.com/saltandsanctuary/mods/9) by
  ZephyrusGreene for the data format, affix and action effect reference, and the recompiled
  tools that informed this loader.
- Jamezila (Ska Studios) for sharing the original Skill Tree Editor, Character Animator and Map
  Editor tools used as reference.
