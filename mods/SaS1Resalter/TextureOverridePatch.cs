using System;
using System.IO;
using System.Reflection;
using HarmonyLib;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Content;
using Microsoft.Xna.Framework.Graphics;
using ProjectTower;

namespace SaS1Resalter
{
    /// <summary>
    /// Replaces any texture asset with a PNG override from
    /// BepInEx/config/amione.SaS1Resalter/textures/&lt;name&gt;.png when one exists.
    ///
    /// The hook is a postfix on FNA's Texture2DReader.Read, not ContentManager.Load&lt;T&gt;.
    /// ContentManager.Load is a shared generic method, so patching a closed Texture2D instantiation
    /// also intercepts Effect loads and breaks the raw .fxb path for Content/fx/main.
    /// Texture2DReader only runs for texture content, so effects and every other asset type keep
    /// their vanilla loader. The postfix lets the vanilla reader consume the XNB stream first, then
    /// replaces the result. Everything is fail-safe: a missing override, a bad PNG or an unavailable
    /// graphics device keeps the vanilla texture.
    /// </summary>
    [HarmonyPatch]
    public static class TextureOverridePatch
    {
        private static string TexturesDir
        {
            get { return Path.Combine(Plugin.OverrideRoot, "textures"); }
        }

        private static MethodBase TargetMethod()
        {
            var readerType = AccessTools.TypeByName(
                "Microsoft.Xna.Framework.Content.Texture2DReader"
            );
            return readerType == null
                ? null
                : AccessTools.Method(
                    readerType,
                    "Read",
                    new[] { typeof(ContentReader), typeof(Texture2D) }
                );
        }

        private static void Postfix(ContentReader reader, ref Texture2D __result)
        {
            var assetName = reader == null ? null : reader.AssetName;

            try
            {
                var pngPath = ResolveOverridePath(assetName);
                if (pngPath == null) return;

                var texture = LoadTextureFromPng(pngPath);
                if (texture == null) return;

                var vanilla = __result;
                __result = texture;
                vanilla?.Dispose();
                Plugin.Instance.Log.LogInfo("[TextureOverride] " + assetName + " -> " + pngPath);
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogWarning(
                    "[TextureOverride] Override failed for '" + assetName + "', using vanilla: " + ex.Message
                );
            }
        }

        internal static string ResolveOverridePath(string assetName)
        {
            if (string.IsNullOrEmpty(assetName)) return null;
            var name = assetName.Replace('\\', '/');
            var slash = name.LastIndexOf('/');
            if (slash >= 0) name = name.Substring(slash + 1);
            if (name.EndsWith(".xnb", StringComparison.OrdinalIgnoreCase))
                name = name.Substring(0, name.Length - 4);
            if (name.Length == 0) return null;

            var path = Path.Combine(TexturesDir, name + ".png");
            return File.Exists(path) ? path : null;
        }

        internal static Texture2D LoadTextureFromPng(string pngPath, string logTag = "[TextureOverride]")
        {
            var device = SpriteTools.sprite == null ? null : SpriteTools.sprite.GraphicsDevice;
            if (device == null)
            {
                Plugin.Instance.Log.LogWarning(logTag + " No GraphicsDevice yet, using vanilla.");
                return null;
            }

            var image = PngDecoder.Decode(File.ReadAllBytes(pngPath));
            var texture = new Texture2D(device, image.Width, image.Height);
            var pixels = new Color[image.Width * image.Height];
            for (var i = 0; i < pixels.Length; i++)
            {
                var offset = i * 4;
                // The game's own textures have straight alpha, so multiplying here would darken every soft edge.
                pixels[i].R = image.Rgba[offset];
                pixels[i].G = image.Rgba[offset + 1];
                pixels[i].B = image.Rgba[offset + 2];
                pixels[i].A = image.Rgba[offset + 3];
            }
            texture.SetData(pixels);
            return texture;
        }
    }
}
