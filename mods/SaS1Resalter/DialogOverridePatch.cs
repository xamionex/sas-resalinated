using System.IO;
using DialogEdit.dialog;
using HarmonyLib;

namespace SaS1Resalter
{
    /// <summary>
    /// Reads the dialog catalog from the override folder when it exists. The game loads both the
    /// classic and enhanced dialog files at startup, so each mode is redirected independently.
    /// </summary>
    [HarmonyPatch]
    public static class DialogOverridePatch
    {
        [HarmonyPatch(typeof(DialogMgr), nameof(DialogMgr.ReadMaster))]
        [HarmonyPrefix]
        private static bool ReadMasterPrefix()
        {
            try
            {
                var classicOverride = Path.Combine(
                    Plugin.OverrideRoot,
                    "dialog/data/classic/dialog.zdx"
                );
                var enhancedOverride = Path.Combine(
                    Plugin.OverrideRoot,
                    "dialog/data/enhanced/dialog.zdx"
                );
                if (!File.Exists(classicOverride) && !File.Exists(enhancedOverride)) return true;

                ReadOne(
                    File.Exists(classicOverride)
                        ? classicOverride
                        : "dialog/data/classic/dialog.zdx",
                    false
                );
                ReadOne(
                    File.Exists(enhancedOverride)
                        ? enhancedOverride
                        : "dialog/data/enhanced/dialog.zdx",
                    true
                );
                Plugin.Instance.Log.LogInfo("[DialogOverride] dialog.zdx override loaded.");
                return false;
            }
            catch (System.Exception ex)
            {
                Plugin.Instance.Log.LogError("[DialogOverride] Failed: " + ex);
                return true;
            }
        }

        internal static void ReadOne(string path, bool enhanced)
        {
            using (var stream = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
            using (var reader = new BinaryReader(stream))
            {
                DialogMgr.Read(reader, enhanced);
            }
        }
    }
}
