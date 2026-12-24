using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using HarmonyLib;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    /// <summary>
    /// Keeps separate background image arrays for the Classic and Enhanced trees.
    /// The game's SkillTree.Read returns before the Enhanced trailing image block, and SkillTree.ReadTree leaves the Classic array in SkillTree.imgs for both modes.
    /// This library captures both arrays while the files are read and swaps SkillTree.imgs when GameModeMgr switches mode.
    /// </summary>
    internal static class SkillTreeImageLibrary
    {
        private static readonly Type GameModeMgrType = AccessTools.TypeByName(
            "ProjectTower.config.GameModeMgr"
        );
        private static readonly FieldInfo CurrentModeField =
            GameModeMgrType == null ? null : AccessTools.Field(GameModeMgrType, "currentMode");

        private static SkillImg[] _classicImgs;
        private static SkillImg[] _enhancedImgs;
        private static SkillImg[] _pendingClassicImgs;
        private static SkillImg[] _pendingEnhancedImgs;

        public static void BeginReadTree()
        {
            _pendingClassicImgs = null;
            _pendingEnhancedImgs = null;
        }

        public static void StageClassic()
        {
            _pendingClassicImgs = CloneImages(SkillTree.imgs);
        }

        public static void StageEnhanced(BinaryReader reader)
        {
            if (reader == null) return;
            int count = reader.ReadInt32();
            if (count < 0 || count > 100000)
            {
                throw new InvalidDataException("invalid skill image count " + count);
            }
            var imgs = new SkillImg[count];
            for (int i = 0; i < count; i++)
            {
                imgs[i] = new SkillImg(reader);
            }
            _pendingEnhancedImgs = imgs;
        }

        public static void CommitReadTree()
        {
            if (_pendingClassicImgs != null) _classicImgs = _pendingClassicImgs;
            if (_pendingEnhancedImgs != null) _enhancedImgs = _pendingEnhancedImgs;
            _pendingClassicImgs = null;
            _pendingEnhancedImgs = null;
            ApplyActive();
        }

        public static void ApplyActive()
        {
            bool classic = CurrentMode() == 0;
            SkillImg[] imgs = classic ? _classicImgs : _enhancedImgs;
            if (imgs == null)
            {
                imgs = classic ? _enhancedImgs : _classicImgs;
            }
            if (imgs == null) return;
            SkillTree.imgs = imgs;
        }

        private static int CurrentMode()
        {
            if (CurrentModeField == null) return 1;
            try
            {
                return (int)CurrentModeField.GetValue(null);
            }
            catch
            {
                return 1;
            }
        }

        private static SkillImg[] CloneImages(SkillImg[] source)
        {
            if (source == null) return null;
            var copy = new SkillImg[source.Length];
            for (int i = 0; i < source.Length; i++)
            {
                var img = source[i];
                if (img == null) continue;
                copy[i] = new SkillImg(img.img)
                {
                    loc = img.loc,
                    rotation = img.rotation,
                    scale = img.scale,
                };
            }
            return copy;
        }
    }

    /// <summary>
    /// Captures the image block read by SkillTree.Read for each variant.
    /// Classic is already in SkillTree.imgs after the game call.
    /// Enhanced returns before its trailing image block, so the postfix reads the count and SkillImg entries still left in the reader.
    /// </summary>
    [HarmonyPatch(typeof(SkillTree), "Read", new[] { typeof(BinaryReader), typeof(bool) })]
    internal static class SkillTreeImageReadPatch
    {
        [HarmonyPostfix]
        private static void ReadPostfix(BinaryReader __0, bool __1)
        {
            try
            {
                if (__1)
                {
                    SkillTreeImageLibrary.StageEnhanced(__0);
                }
                else
                {
                    SkillTreeImageLibrary.StageClassic();
                }
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log?.LogWarning(
                    "[SkillTreeImage] Failed to capture "
                        + (__1 ? "Enhanced" : "Classic")
                        + " background images: "
                        + ex.Message
                );
            }
        }
    }

    /// <summary>
    /// Applies the active mode's background image array after GameModeMgr switches modes.
    /// </summary>
    [HarmonyPatch]
    internal static class SkillTreeImageModePatch
    {
        private static IEnumerable<MethodBase> TargetMethods()
        {
            var type = AccessTools.TypeByName("ProjectTower.config.GameModeMgr");
            if (type == null) yield break;
            var enhanced = AccessTools.Method(type, "SetEnhanced");
            if (enhanced != null) yield return enhanced;
            var classic = AccessTools.Method(type, "SetClassic");
            if (classic != null) yield return classic;
        }

        [HarmonyPostfix]
        private static void ModePostfix()
        {
            SkillTreeImageLibrary.ApplyActive();
        }
    }
}
