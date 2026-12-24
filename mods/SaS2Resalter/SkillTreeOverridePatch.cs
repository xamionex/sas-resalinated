using System;
using System.IO;
using System.Reflection;
using BepInEx;
using Chronicler.skilltree;
using HarmonyLib;

namespace SaS2Resalter;

/// <summary>
/// Reads SkillTree/data/skilltree.zsx from the loader override folder when present and falls
/// back to the game file otherwise. The game opens the tree with File.Open (not FileMgr), so
/// SkillTree.Init is patched instead of FileOverridePatch.
/// </summary>
[HarmonyPatch]
public static class SkillTreeOverridePatch
{
    private const int MaxUnlockSlots = 500;

    private static readonly MethodInfo ReadMethod = typeof(SkillTree).GetMethod(
        "Read",
        BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public,
        null,
        new[] { typeof(BinaryReader) },
        null
    );

    internal static string OverridePath =>
        Path.Combine(Paths.ConfigPath, "amione.SaS2Resalter", "SkillTree", "data", "skilltree.zsx");

    private static string GamePath => "Skilltree/data/skilltree.zsx";

    [HarmonyPatch(typeof(SkillTree), nameof(SkillTree.Init))]
    [HarmonyPrefix]
    private static bool InitPrefix()
    {
        if (!File.Exists(OverridePath)) return true;

        var previousNodes = SkillTree.nodes;
        var previousImgs = SkillTree.imgs;
        try
        {
            LoadTreeFile(OverridePath);
            Plugin.Instance.Log.LogInfo("[SkillTreeOverride] Custom skill tree loaded.");
            return false;
        }
        catch (Exception ex)
        {
            SkillTree.nodes = previousNodes;
            SkillTree.imgs = previousImgs;
            Plugin.Instance.Log.LogWarning(
                "[SkillTreeOverride] Failed to load custom skill tree, using the game file: " + ex
            );
            return true;
        }
    }

    /// <summary>Reload the override (or the game file when the override was removed).</summary>
    internal static void Reload()
    {
        var previousNodes = SkillTree.nodes;
        var previousImgs = SkillTree.imgs;
        try
        {
            var path = File.Exists(OverridePath) ? OverridePath : GamePath;
            LoadTreeFile(path);
            Plugin.Instance.Log.LogInfo(
                File.Exists(OverridePath)
                    ? "[SkillTreeOverride] Custom skill tree hot-reloaded."
                    : "[SkillTreeOverride] Skill tree override removed; restored the game file."
            );
        }
        catch (Exception ex)
        {
            SkillTree.nodes = previousNodes;
            SkillTree.imgs = previousImgs;
            Plugin.Instance.Log.LogWarning(
                "[SkillTreeOverride] Hot reload failed; keeping the previous tree: " + ex
            );
        }
    }

    private static void LoadTreeFile(string path)
    {
        if (ReadMethod == null)
            throw new InvalidOperationException("SkillTree.Read was not found.");

        using (var stream = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
        using (var reader = new BinaryReader(stream))
        {
            ReadMethod.Invoke(null, new object[] { reader });
        }

        var nodes = SkillTree.nodes;
        if (nodes == null || nodes.Length > MaxUnlockSlots)
        {
            throw new InvalidDataException(
                $"Skill tree has {(nodes == null ? 0 : nodes.Length)} nodes; the save format supports {MaxUnlockSlots}."
            );
        }
    }

    [HarmonyPatch(typeof(SkillTree), nameof(SkillTree.GetCanUnlock))]
    [HarmonyPrefix]
    private static bool GetCanUnlockPrefix(SkillNode node, ref bool __result)
    {
        if (node == null || node.type <= -1)
        {
            __result = false;
            return false;
        }

        var nodes = SkillTree.nodes;
        if (nodes == null || node.ID < 0 || node.ID >= nodes.Length)
        {
            __result = false;
            return false;
        }

        return true;
    }
}
