using System;
using System.IO;
using HarmonyLib;
using MapEdit.map;
using ProjectTower.io;

namespace SaS1Resalter
{
    /// <summary>
    /// Redirects the loot, monster, dialog, sheet and character-definition opens to a mirrored file
    /// under BepInEx/config/amione.SaS1Resalter when one exists. The mirrored path keeps the game's
    /// relative layout, for example loot/data/enhanced/loot.zlx, texturesheet/data/master.zcm or
    /// map/data/enhanced/fortress.zax.
    /// </summary>
    [HarmonyPatch]
    public static class FileOverridePatch
    {
        [HarmonyPatch(typeof(FileMgr), nameof(FileMgr.Open), typeof(string))]
        [HarmonyPrefix]
        private static void OpenPrefix(ref string path)
        {
            try
            {
                if (string.IsNullOrEmpty(path) || Path.IsPathRooted(path)) return;

                var relative = path.Replace('\\', '/').TrimStart('/');
                while (relative.Contains("//")) relative = relative.Replace("//", "/");
                if (!IsCatalogPath(relative)) return;

                var candidate = Path.Combine(Plugin.OverrideRoot, relative);
                if (!File.Exists(candidate)) return;
                if (IsMapPath(relative))
                {
                    var stamp = MapStamp(candidate);
                    if (stamp == failedMapStamp) return;
                    openedMapStamp = stamp;
                }

                path = candidate;
                Plugin.Instance.Log.LogInfo("[FileOverride] " + relative + " -> override");
            }
            catch
            {
                // Keep the original path on any error so vanilla loading continues.
            }
        }

        private static bool IsCatalogPath(string relative)
        {
            if (relative.StartsWith("loot/data/") && relative.EndsWith(".zlx")) return true;
            if (relative.StartsWith("monsters/data/") && relative.EndsWith(".zox")) return true;
            if (relative == "texturesheet/data/master.zcm") return true;
            if (relative.StartsWith("character/data/") && relative.EndsWith(".zsx")) return true;
            if (IsMapPath(relative)) return true;
            return false;
        }

        private static bool IsMapPath(string relative)
        {
            return relative.StartsWith("map/data/") && relative.EndsWith(".zax");
        }

        // Path and write time of the override map opened by the current Map.Read, if any.
        private static string openedMapStamp;
        // Path and write time of an override map that failed to load. It stays skipped until Apply
        // writes a new file, which changes the write time.
        private static string failedMapStamp;

        private static string MapStamp(string file)
        {
            return file + "|" + File.GetLastWriteTimeUtc(file).Ticks;
        }

        [HarmonyPatch(typeof(Map), nameof(Map.Read), typeof(string))]
        [HarmonyPrefix]
        private static void MapReadPrefix()
        {
            openedMapStamp = null;
        }

        /// <summary>
        /// An override map that fails to parse would leave the world half loaded. Log the error,
        /// close the reader and read the game's own map instead.
        /// </summary>
        [HarmonyPatch(typeof(Map), nameof(Map.Read), typeof(string))]
        [HarmonyFinalizer]
        private static Exception MapReadFinalizer(Exception __exception, Map __instance, string path)
        {
            if (__exception == null || openedMapStamp == null) return __exception;
            failedMapStamp = openedMapStamp;
            openedMapStamp = null;
            Plugin.Instance.Log.LogError("[FileOverride] Override map " + path + " failed to load, using the game map: " + __exception);
            try { FileMgr.Close(); } catch { }
            try
            {
                __instance.Read(path);
                return null;
            }
            catch (Exception retry)
            {
                return retry;
            }
        }
    }
}
