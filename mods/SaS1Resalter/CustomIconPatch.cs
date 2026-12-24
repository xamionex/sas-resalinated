using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using ProjectTower;
using ProjectTower.hud;

namespace SaS1Resalter
{
    /// <summary>
    /// Draws item icons whose img index is at or beyond the vanilla atlas capacity from a separate
    /// custom atlas. The editor writes the atlas to
    /// BepInEx/config/amione.SaS1Resalter/textures/custom_items.png as a 32-column, 128px-tile grid.
    ///
    /// Every item icon goes through SpriteBatch.Draw with InterfaceRender.itemsTex as the texture, so
    /// one prefix catches the inventory, pickups, shops, the bestiary and the held consumable draw.
    /// </summary>
    [HarmonyPatch]
    public static class CustomIconPatch
    {
        private const int Tile = 128;
        private const int Cols = 32;

        private static Texture2D _atlas;
        private static long _lastWrite;
        private static bool _logged;

        private static string AtlasPath
        {
            get { return Path.Combine(Plugin.OverrideRoot, "textures", "custom_items.png"); }
        }

        private static Texture2D GetAtlas()
        {
            try
            {
                if (!File.Exists(AtlasPath))
                {
                    _atlas = null;
                    return null;
                }

                var mtime = File.GetLastWriteTimeUtc(AtlasPath).Ticks;
                if (_atlas != null && mtime == _lastWrite) return _atlas;

                _atlas = TextureOverridePatch.LoadTextureFromPng(AtlasPath, "[CustomIcon]");
                if (_atlas == null)
                {
                    Plugin.Instance.Log.LogWarning("[CustomIcon] Failed to load custom atlas.");
                    return null;
                }

                _lastWrite = mtime;
                Plugin.Instance.Log.LogInfo(
                    "[CustomIcon] Loaded custom icon atlas " + _atlas.Width + "x" + _atlas.Height + "."
                );
                return _atlas;
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogWarning("[CustomIcon] Failed to load custom atlas: " + ex.Message);
                return _atlas;
            }
        }

        private static int Capacity(Texture2D items)
        {
            var blocks = (items.Width + 2047) / 2048;
            var rows = items.Height / Tile;
            return blocks * rows * 16;
        }

        private static bool TryRedirect(ref Texture2D texture, ref Rectangle? sourceRectangle)
        {
            try
            {
                var items = InterfaceRender.itemsTex;
                if (texture == null || items == null || !ReferenceEquals(texture, items)) return false;
                if (!sourceRectangle.HasValue) return false;

                var rect = sourceRectangle.Value;
                var block = rect.X / 2048;
                var col = rect.X % 2048 / Tile;
                var row = rect.Y / Tile;
                var img = block * 512 + row * 16 + col;
                var capacity = Capacity(items);
                if (img < capacity) return false;

                var atlas = GetAtlas();
                if (atlas == null) return false;

                var local = img - capacity;
                var cx = local % Cols * Tile;
                var cy = local / Cols * Tile;
                if (cx + Tile > atlas.Width || cy + Tile > atlas.Height) return false;

                texture = atlas;
                sourceRectangle = new Rectangle(cx, cy, Tile, Tile);

                if (!_logged)
                {
                    _logged = true;
                    Plugin.Instance.Log.LogInfo("[CustomIcon] Redirecting custom item icon draws.");
                }

                return true;
            }
            catch
            {
                return false;
            }
        }

        private static IEnumerable<MethodBase> TargetMethods()
        {
            foreach (
                var method in typeof(SpriteBatch).GetMethods(
                    BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic
                )
            )
            {
                if (method.Name != "Draw") continue;
                var parameters = method.GetParameters();
                if (
                    parameters.Length == 9
                    && parameters[0].ParameterType == typeof(Texture2D)
                    && parameters[2].ParameterType == typeof(Rectangle?)
                    && (
                        parameters[6].ParameterType == typeof(float)
                        || parameters[6].ParameterType == typeof(Vector2)
                    )
                )
                {
                    yield return method;
                }
            }
        }

        [HarmonyPrefix]
        private static void Prefix(ref Texture2D __0, ref Rectangle? __2)
        {
            TryRedirect(ref __0, ref __2);
        }
    }
}
