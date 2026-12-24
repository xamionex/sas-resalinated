using System;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectMage;
using ProjectMage.gamestate;

namespace SaS2Resalter;

/// <summary>
/// Holds the parsed rule sidecars. They are read at startup and re-checked only while a menu is
/// open outside a mission, so game getters never touch the file system.
/// </summary>
[HarmonyPatch]
public static class RuleStore
{
    private const int CheckIntervalMs = 1000;
    private const int StateGame = 1;

    private static readonly RuleSlot<LetterRules> LetterSlot = new("rules/letterscaling.json", LetterRules.Parse);

    private static readonly RuleSlot<UpgradeRules> UpgradeSlot = new("rules/lootupgrades.json", UpgradeRules.Parse);

    private static readonly RuleSlot<WeaponClassRules> WeaponSlot = new("rules/weaponclasses.json", WeaponClassRules.Parse);

    private static readonly RuleSlot<CharacterSheetRules> SheetSlot = new("rules/charactersheet.json", ParseSheet);

    private static readonly RuleSlot<GlobalRules> GlobalSlot = new("rules/globals.json", GlobalRules.Parse);

    private static readonly RuleSlot<BoostExpressions> CharmSlot = new("charm_boosts.json", ParseBoosts);
    private static readonly RuleSlot<BoostExpressions> ArtifactSlot = new("artifact_boosts.json", ParseBoosts);

    private static readonly RuleSlot<CustomTextureRules> TextureSlot = new("rules/texturelist.json", CustomTextureRules.Parse);

    private static readonly RuleSlot<SkillRankRules> RankSlot = new("skilltree_ext.json", ParseSkills);

    private static readonly RuleSlot<ConsumableScriptRules> ConsumableSlot = new("spell_defs.json", ConsumableScriptRules.Parse);

    private static readonly RuleSlot<ItemBonusRules> ItemBonusSlot = new("item_ext.json", ParseItemBonuses);

    private static readonly RuleSlot<MageSpawnRules> MageSpawnSlot = new("rules/magespawns.json", ParseMageSpawns);

    private static int _lastCheck;

    public static Action<string> Log;

    public static LetterRules Letters => LetterSlot.Value;

    public static UpgradeRules Upgrades => UpgradeSlot.Value;

    public static WeaponClassRules WeaponClasses => WeaponSlot.Value;

    public static CharacterSheetRules Sheet => SheetSlot.Value;

    public static float SheetValue(string key, float vanilla) => SheetSlot.Value?.Get(key) ?? vanilla;

    public static GlobalRules Globals => GlobalSlot.Value;

    public static BoostExpressions CharmExpressions => CharmSlot.Value;

    public static BoostExpressions ArtifactExpressions => ArtifactSlot.Value;

    private static BoostExpressions ParseBoosts(System.Collections.Generic.Dictionary<string, object> data)
    {
        var parsed = BoostExpressions.Parse(data);
        foreach (var error in parsed.Errors) Log?.Invoke("[Rules] " + error + " (keeping vanilla)");
        return parsed;
    }

    private static CharacterSheetRules ParseSheet(System.Collections.Generic.Dictionary<string, object> data)
    {
        var parsed = CharacterSheetRules.Parse(data);
        foreach (var error in parsed.Errors) Log?.Invoke("[Rules] " + error + " (ignored)");
        return parsed;
    }

    private static SkillRankRules ParseSkills(System.Collections.Generic.Dictionary<string, object> data)
    {
        var parsed = SkillRankRules.Parse(data);
        foreach (var error in parsed.Errors) Log?.Invoke("[Rules] " + error + " (ignored)");
        return parsed;
    }

    private static readonly RuleSlot<ProjectileSet> ProjectileSlot = new(ProjectileSet.File, ProjectileSet.Parse);

    public static ProjectileSet Projectiles => ProjectileSlot.Value;

    public static ItemBonusRules ItemBonuses => ItemBonusSlot.Value;

    private static ItemBonusRules ParseItemBonuses(System.Collections.Generic.Dictionary<string, object> data)
    {
        var parsed = ItemBonusRules.Parse(data);
        foreach (var error in parsed.Errors) Log?.Invoke("[Rules] " + error + " (ignored)");
        return parsed;
    }

    public static MageSpawnRules MageSpawns => MageSpawnSlot.Value;

    private static MageSpawnRules ParseMageSpawns(System.Collections.Generic.Dictionary<string, object> data)
    {
        var parsed = MageSpawnRules.Parse(data);
        foreach (var error in parsed.Errors) Log?.Invoke("[Rules] " + error + " (ignored)");
        return parsed;
    }

    public static CustomTextureRules Textures => TextureSlot.Value;

    public static SkillRankRules SkillRanks => RankSlot.Value;

    public static ConsumableScriptRules Consumables => ConsumableSlot.Value;

    public static void Refresh()
    {
        LetterSlot.Refresh(Log);
        UpgradeSlot.Refresh(Log);
        WeaponSlot.Refresh(Log);
        SheetSlot.Refresh(Log);
        GlobalSlot.Refresh(Log);
        CharmSlot.Refresh(Log);
        ArtifactSlot.Refresh(Log);
        TextureSlot.Refresh(Log);
        RankSlot.Refresh(Log);
        ConsumableSlot.Refresh(Log);
        ItemBonusSlot.Refresh(Log);
        ProjectileSlot.Refresh(Log);
        var mageSpawns = MageSpawns;
        MageSpawnSlot.Refresh(Log);
        if (!ReferenceEquals(mageSpawns, MageSpawns)) MageSpawnPatch.Apply();
    }

    [HarmonyPatch(typeof(Game1), "Update", typeof(GameTime))]
    [HarmonyPostfix]
    private static void Game1UpdatePostfix()
    {
        if (GameState.state == StateGame) return;
        ItemBuffs.Clear();
        var now = Environment.TickCount;
        if (unchecked(now - _lastCheck) < CheckIntervalMs) return;
        _lastCheck = now;
        if (GameSessionMgr.gameSession is { activeMission: >= 0 }) return;
        Refresh();
        CustomTextureRegistry.Refresh(Textures);
    }
}
