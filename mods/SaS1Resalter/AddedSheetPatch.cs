using System;
using System.IO;
using HarmonyLib;
using Microsoft.Xna.Framework.Content;

namespace SaS1Resalter
{
    /// <summary>
    /// Loads the sheets a preset adds for weapons, armor, shields and monsters.
    ///
    /// The game streams these from their XNB on first use, and an added sheet only has textures/&lt;name&gt;.png.
    /// A blank XNB takes the place of the missing file, and TextureOverridePatch then replaces it with the PNG.
    /// This is below XTexture on purpose, because SaS1Fixes replaces the loader thread of XTexture with its own.
    /// </summary>
    [HarmonyPatch(typeof(ContentManager), "OpenStream", typeof(string))]
    public static class AddedSheetPatch
    {
        private static readonly byte[] BlankSheet = CreateBlankSheet();

        private static Exception Finalizer(Exception __exception, string assetName, ref Stream __result)
        {
            if (__exception == null) return null;
            // Shaders need this exception, the game only looks for their .fxb file after it.
            if (assetName == null || !assetName.Replace('\\', '/').StartsWith("gfx/")) return __exception;
            if (TextureOverridePatch.ResolveOverridePath(assetName) == null) return __exception;
            __result = new MemoryStream(BlankSheet, false);
            return null;
        }

        /// <summary>
        /// An uncompressed XNB with one transparent pixel. It stays invisible when the PNG can't be read.
        /// </summary>
        private static byte[] CreateBlankSheet()
        {
            using (var stream = new MemoryStream())
            using (var writer = new BinaryWriter(stream))
            {
                writer.Write(new[] { (byte)'X', (byte)'N', (byte)'B', (byte)'w', (byte)5, (byte)0 });
                writer.Write(0); // File size, filled in below.
                writer.Write((byte)1); // Number of readers.
                writer.Write("Microsoft.Xna.Framework.Content.Texture2DReader");
                writer.Write(0); // Reader version.
                writer.Write((byte)0); // Number of shared resources.
                writer.Write((byte)1); // The first reader reads the texture.
                writer.Write(0); // SurfaceFormat.Color
                writer.Write(1); // Width.
                writer.Write(1); // Height.
                writer.Write(1); // Mip levels.
                writer.Write(4); // Bytes of pixel data.
                writer.Write(0); // One transparent pixel.
                writer.Seek(6, SeekOrigin.Begin);
                writer.Write((int)stream.Length);
                writer.Flush();
                return stream.ToArray();
            }
        }
    }
}
