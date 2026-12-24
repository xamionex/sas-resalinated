using System;
using System.IO;
using System.Reflection;
using HarmonyLib;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    /// <summary>
    /// Reads skilltree.zsx from the loader override folder when present and applies the
    /// skilltree_ext.json extensions after the tree loads. The game opens the tree files directly
    /// with File.Open (not FileMgr), so this patches SkillTree.ReadTree instead of FileOverridePatch.
    /// Missing or invalid overrides fall back to the game files.
    /// </summary>
    [HarmonyPatch]
    public static class SkillTreeOverridePatch
    {
        private static readonly MethodInfo ReadMethod = typeof(SkillTree).GetMethod(
            "Read",
            BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public,
            null,
            new[] { typeof(BinaryReader), typeof(bool) },
            null
        );

        private static string ClassicOverride
        {
            get { return Path.Combine(Plugin.OverrideRoot, "skilltree/data/classic/skilltree.zsx"); }
        }

        private static string EnhancedOverride
        {
            get { return Path.Combine(Plugin.OverrideRoot, "skilltree/data/enhanced/skilltree.zsx"); }
        }

        [HarmonyPatch(typeof(SkillTree), nameof(SkillTree.ReadTree))]
        [HarmonyPrefix]
        private static bool ReadTreePrefix()
        {
            SkillTreeImageLibrary.BeginReadTree();
            try
            {
                bool hasClassic = File.Exists(ClassicOverride);
                bool hasEnhanced = File.Exists(EnhancedOverride);
                if (!hasClassic && !hasEnhanced) return true;
                if (ReadMethod == null)
                {
                    Plugin.Instance.Log.LogWarning("[SkillTreeOverride] SkillTree.Read not found; using game files.");
                    return true;
                }

                ReadVariant(
                    hasClassic ? ClassicOverride : "skilltree/data/classic/skilltree.zsx",
                    false
                );
                ReadVariant(
                    hasEnhanced ? EnhancedOverride : "skilltree/data/enhanced/skilltree.zsx",
                    true
                );
                SkillTreeImageLibrary.CommitReadTree();
                SkillTreeExtLibrary.ApplyToTree();
                Plugin.Instance.Log.LogInfo("[SkillTreeOverride] skill tree override loaded.");
                return false;
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogError(
                    "[SkillTreeOverride] Failed, using game files: " + ex
                );
                return true;
            }
        }

        [HarmonyPatch(typeof(SkillTree), nameof(SkillTree.ReadTree))]
        [HarmonyPostfix]
        private static void ReadTreePostfix()
        {
            try
            {
                SkillTreeImageLibrary.CommitReadTree();
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogWarning(
                    "[SkillTreeOverride] Background image apply failed: " + ex.Message
                );
            }
            try
            {
                SkillTreeExtLibrary.ApplyToTree();
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogWarning(
                    "[SkillTreeOverride] Extension apply failed: " + ex.Message
                );
            }
        }

        private static void ReadVariant(string path, bool enhanced)
        {
            using (var stream = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
            using (var reader = new BinaryReader(stream))
            {
                ReadMethod.Invoke(null, new object[] { reader, enhanced });
            }
        }
    }
}
