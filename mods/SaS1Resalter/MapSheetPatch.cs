using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using Microsoft.Xna.Framework.Content;
using Microsoft.Xna.Framework.Graphics;
using SheetEdit.TextureSheet;

namespace SaS1Resalter
{
    /// <summary>
    /// Loads the sprite sheets a preset adds to the maps.
    ///
    /// The game loads map sheets from their XNB while it reads master.zcm, and stops when one is missing.
    /// An added sheet only has textures/&lt;name&gt;.png, so that is used when the game has no file for it.
    /// Without a readable PNG the sheet is blank and its sprites are invisible.
    /// </summary>
    [HarmonyPatch]
    public static class MapSheetPatch
    {
        private static MethodBase TargetMethod()
        {
            return AccessTools.Constructor(
                typeof(XTexture),
                new[] { typeof(BinaryReader), typeof(ContentManager) }
            );
        }

        private static IEnumerable<CodeInstruction> Transpiler(IEnumerable<CodeInstruction> instructions)
        {
            var replacement = AccessTools.Method(typeof(MapSheetPatch), nameof(Load));
            var replaced = 0;
            foreach (var instruction in instructions)
            {
                var method = instruction.operand as MethodInfo;
                if (method != null
                    && method.Name == "Load"
                    && method.IsGenericMethod
                    && method.ReturnType == typeof(Texture2D))
                {
                    instruction.opcode = OpCodes.Call;
                    instruction.operand = replacement;
                    replaced++;
                }
                yield return instruction;
            }
            if (replaced == 0)
                Plugin.Instance.Log.LogWarning("[MapSheet] Sheet loading was not found, added map sprites will not work.");
        }

        private static Texture2D Load(ContentManager content, string asset)
        {
            try
            {
                return content.Load<Texture2D>(asset);
            }
            // The FNA facade of the MonoGame build has no ContentLoadException. Naming the type here would stop every map sheet from loading there.
            catch (Exception ex) when (ex.GetType().Name == "ContentLoadException")
            {
                return LoadAdded(asset);
            }
        }

        private static Texture2D LoadAdded(string asset)
        {
            var name = Path.GetFileName(asset);
            var png = Path.Combine(Plugin.OverrideRoot, "textures", name + ".png");
            try
            {
                if (File.Exists(png))
                {
                    var texture = TextureOverridePatch.LoadTextureFromPng(png, "[MapSheet]");
                    if (texture != null)
                    {
                        Plugin.Instance.Log.LogInfo("[MapSheet] " + name + " -> " + png);
                        return texture;
                    }
                }
                else
                {
                    Plugin.Instance.Log.LogWarning("[MapSheet] '" + name + "' has no image at " + png);
                }
            }
            catch (Exception ex)
            {
                Plugin.Instance.Log.LogWarning("[MapSheet] Failed to load " + png + ": " + ex.Message);
            }
            return new Texture2D(ProjectTower.Game1.graphics.GraphicsDevice, 1, 1);
        }
    }
}
