using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection.Emit;
using System.Runtime.CompilerServices;
using Bestiary.monsters;
using Chronicler.missions;
using HarmonyLib;
using ProjectMage.character;
using ProjectMage.character.script;
using ProjectMage.gamestate.arenastate;
using ProjectMage.gamestate.mage;

namespace SaS2Resalter;

/// <summary>
/// Applies rules/magespawns.json to the mission catalog.
/// The vanilla values are kept, so every apply starts from them and removing the file restores the game's own mages.
/// Hunt progress keeps following the vanilla mage of a slot: a replacement unlocks when the mage it replaces was hunted.
/// </summary>
[HarmonyPatch]
public static class MageSpawnPatch
{
    private const int Languages = 13;
    private const int TypeBounty = 3;
    private const int FlagHidden = 19;
    private const int FlagOptional = 20;

    private sealed class TargetState
    {
        public string Monster;
        public string[] Title;
        public int Tier;
        public List<int> Flags;
    }

    private sealed class MissionState
    {
        public Mission Mission;
        public string[] Title;
        public string[] Description;
        public List<TargetState> Targets;
    }

    private static List<MissionState> _vanilla = new();

    /// <summary>Vanilla monster name of every mission target, carried over to copies such as bounties.</summary>
    private static ConditionalWeakTable<MissionTarget, string> _originals = new();

    /// <summary>The target CreateMages is working on, null outside of it.</summary>
    private static MissionTarget _current;

    [HarmonyPatch(typeof(MissionCatalog), nameof(MissionCatalog.Read), typeof(BinaryReader))]
    [HarmonyPostfix]
    private static void MissionsRead_Postfix()
    {
        _originals = new ConditionalWeakTable<MissionTarget, string>();
        _vanilla = MissionCatalog.mission.Where(m => m.GetMissionType() != TypeBounty).Select(Capture).ToList();
        Apply();
    }

    [HarmonyPatch(typeof(MonsterCatalog), nameof(MonsterCatalog.Read), typeof(BinaryReader))]
    [HarmonyPostfix]
    private static void MonstersRead_Postfix() => Apply();

    private static MissionState Capture(Mission mission)
    {
        foreach (var target in mission.target) _originals.Add(target, target.target);
        return new MissionState
        {
            Mission = mission,
            Title = Enumerable.Range(0, Languages).Select(mission.GetTitle).ToArray(),
            Description = Enumerable.Range(0, Languages).Select(mission.GetDescription).ToArray(),
            Targets = mission.target.Select(t => new TargetState
            {
                Monster = t.target,
                Title = (string[])t.title.Clone(),
                Tier = t.targetChallengeAdjust,
                Flags = new List<int>(t.targetFlags),
            }).ToList(),
        };
    }

    /// <summary>Restore the vanilla mission values and put the configured replacements on top.</summary>
    public static void Apply()
    {
        // The missions load before the monsters, so the first call has nothing to check names against.
        if (MonsterCatalog.indexLookup == null || MonsterCatalog.indexLookup.Count == 0) return;
        var rules = RuleStore.MageSpawns;
        var changed = 0;
        foreach (var state in _vanilla)
        {
            MageSpawnRules.MissionEntry entry = null;
            rules?.Missions.TryGetValue(state.Mission.name, out entry);
            for (var i = 0; i < Languages; i++)
            {
                state.Mission.SetTitle(entry?.Title ?? state.Title[i], i);
                state.Mission.SetDescription(entry?.Description ?? state.Description[i], i);
            }
            for (var i = 0; i < state.Targets.Count && i < state.Mission.target.Count; i++)
            {
                MageSpawnRules.Slot slot = null;
                entry?.Slots.TryGetValue(i, out slot);
                ApplySlot(state.Mission, state.Mission.target[i], state.Targets[i], slot);
                if (slot != null) changed++;
            }
        }
        if (rules != null) RuleStore.Log?.Invoke("[MageSpawns] Applied " + changed + " changed mage slot(s).");
    }

    private static void ApplySlot(Mission mission, MissionTarget target, TargetState vanilla, MageSpawnRules.Slot slot)
    {
        target.target = vanilla.Monster;
        target.targetChallengeAdjust = slot?.Tier ?? vanilla.Tier;
        target.targetFlags = new List<int>(vanilla.Flags);
        for (var i = 0; i < target.title.Length; i++) target.title[i] = slot?.Objective ?? vanilla.Title[i];
        if (slot == null) return;

        foreach (var flag in slot.Flags)
        {
            target.targetFlags.RemoveAll(f => f == flag.Key);
            if (flag.Value) target.targetFlags.Add(flag.Key);
        }
        if (slot.Off)
        {
            // A hunt waits for its main target, so only the extra mages can be left out.
            if (vanilla.Flags.Contains(FlagHidden) || vanilla.Flags.Contains(FlagOptional)) target.target = "";
            else RuleStore.Log?.Invoke("[MageSpawns] " + mission.name + ": the main target cannot be turned off.");
            return;
        }
        if (slot.Mage == null) return;
        if (IsMage(slot.Mage)) target.target = slot.Mage;
        else RuleStore.Log?.Invoke("[MageSpawns] " + mission.name + ": " + slot.Mage + " is missing or has no Mage flag, keeping " + vanilla.Monster + ".");
    }

    internal static bool IsMage(string name)
    {
        if (!MonsterCatalog.indexLookup.TryGetValue(name, out var index)) return false;
        var def = MonsterCatalog.monsterDef[index];
        return def.type == 1 && def.gameMonster != null && def.gameMonster.mage;
    }

    [HarmonyPatch(typeof(MissionTarget), MethodType.Constructor, typeof(MissionTarget))]
    [HarmonyPostfix]
    private static void TargetCopy_Postfix(MissionTarget __instance, MissionTarget copyTarget)
    {
        if (_originals.TryGetValue(copyTarget, out var original)) _originals.Add(__instance, original);
    }

    private static string Original(MissionTarget target)
    {
        return _originals.TryGetValue(target, out var original) ? original : target.target;
    }

    private static string BeginTarget(MissionTarget target)
    {
        _current = target;
        return target.target;
    }

    private static bool HuntedCurrent(string hunted, string spawning)
    {
        return hunted == (_current != null ? Original(_current) : spawning);
    }

    /// <summary>
    /// CreateMages reads the target name twice: for the mage to spawn, then for every completed hunt it compares with that mage.
    /// The comparison is moved to the vanilla names of both slots.
    /// </summary>
    [HarmonyPatch(typeof(MageMgr), "CreateMages")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> CreateMages_Transpiler(IEnumerable<CodeInstruction> instructions)
    {
        var code = instructions.ToList();
        var reads = code.Where(IsTargetRead).ToList();
        var compares = code.Where(IsStringEquals).ToList();
        if (reads.Count != 2 || compares.Count != 1) return Unexpected(code, "MageMgr.CreateMages");
        Replace(reads[0], nameof(BeginTarget));
        Replace(reads[1], nameof(Original));
        Replace(compares[0], nameof(HuntedCurrent));
        return code;
    }

    [HarmonyPatch(typeof(MageMgr), "CreateMages")]
    [HarmonyFinalizer]
    private static void CreateMages_Finalizer() => _current = null;

    /// <summary>A side hunt opens once its mage was hunted. Both names are the vanilla ones here too.</summary>
    [HarmonyPatch(typeof(CharHarvest), "DoHarvest")]
    [HarmonyTranspiler]
    private static IEnumerable<CodeInstruction> DoHarvest_Transpiler(IEnumerable<CodeInstruction> instructions)
    {
        var code = instructions.ToList();
        var reads = code.Where(IsTargetRead).ToList();
        if (reads.Count != 2) return Unexpected(code, "CharHarvest.DoHarvest");
        foreach (var read in reads) Replace(read, nameof(Original));
        return code;
    }

    private static bool IsTargetRead(CodeInstruction instruction)
    {
        return instruction.LoadsField(AccessTools.Field(typeof(MissionTarget), nameof(MissionTarget.target)));
    }

    private static bool IsStringEquals(CodeInstruction instruction)
    {
        return instruction.Calls(AccessTools.Method(typeof(string), "op_Equality"));
    }

    private static void Replace(CodeInstruction instruction, string method)
    {
        instruction.opcode = OpCodes.Call;
        instruction.operand = AccessTools.Method(typeof(MageSpawnPatch), method);
    }

    private static List<CodeInstruction> Unexpected(List<CodeInstruction> code, string method)
    {
        RuleStore.Log?.Invoke("[MageSpawns] " + method + " looks different than expected. Replaced mages follow their own hunts.");
        return code;
    }

    /// <summary>
    /// Minions name the one mage that summons them, so a custom mage has none of its own.
    /// It uses the configured mage's minions, those of the mage it replaces, or those of a mage with the same character model.
    /// </summary>
    [HarmonyPatch(typeof(Mage), nameof(Mage.Activate))]
    [HarmonyPostfix]
    private static void Activate_Postfix(Mage __instance)
    {
        var name = MonsterCatalog.monsterDef[CharMgr.character[__instance.charIdx].monsterIdx].name;
        var source = MinionSource(name, __instance.minion.Count + __instance.eliteMinion.Count + __instance.specialMinion.Count > 0);
        if (source != null) FillMinions(__instance, source);
    }

    private static string MinionSource(string mage, bool hasMinions)
    {
        if (RuleStore.MageSpawns != null && RuleStore.MageSpawns.MinionsFrom.TryGetValue(mage, out var source)) return source;
        if (hasMinions) return null;
        if (_current != null) return Original(_current);
        return (GauntletMgr.IsActive ? GauntletSpawnPatch.Replaced(mage) : null) ?? SameModel(mage);
    }

    private static string SameModel(string mage)
    {
        var model = MonsterCatalog.monsterDef[MonsterCatalog.indexLookup[mage]].def;
        return MonsterCatalog.monsterDef.FirstOrDefault(d => d.name != mage && d.def == model && IsMage(d.name) && HasMinions(d.name))?.name;
    }

    private static bool HasMinions(string mage)
    {
        return MonsterCatalog.monsterDef.Any(d => d.type == 1 && d.monsterField[FieldSummoner].strData == mage);
    }

    private static void FillMinions(Mage mage, string summoner)
    {
        mage.minion.Clear();
        mage.eliteMinion.Clear();
        mage.specialMinion.Clear();
        foreach (var def in MonsterCatalog.monsterDef)
        {
            if (def.type != 1 || def.monsterField[FieldSummoner].strData != summoner) continue;
            var pool = def.flags.Contains(FlagEliteMinion) ? mage.eliteMinion
                : def.flags.Contains(FlagSpecialMinion) ? mage.specialMinion
                : mage.minion;
            pool.Add(def.name);
        }
    }

    private const int FieldSummoner = 44;
    private const int FlagEliteMinion = 26;
    private const int FlagSpecialMinion = 27;
}
