using System.Collections.Generic;
using System.IO;
using Cartographer.TextureSheet;
using HarmonyLib;
using SaS2Resalter;
using GameTextures = ProjectMage.texturesheet.Textures;

internal static partial class Program
{
    private static void TextureCases(Harmony harmony)
    {
        Patch(harmony, typeof(CustomTextureRegistry));
        var names = new Dictionary<string, int> { { "vanilla", 0 } };
        AccessTools.Field(typeof(GameTextures), "textures").SetValue(null, names);
        var vanilla = new XTexture { name = "vanilla", type = 1 };
        GameTextures.tex = new[] { vanilla, null };

        var dir = Path.Combine(_root, "textures");
        Directory.CreateDirectory(dir);
        File.WriteAllBytes(Path.Combine(dir, "one.png"), new byte[0]);
        File.WriteAllBytes(Path.Combine(dir, "two.png"), new byte[0]);
        AccessTools.Field(typeof(CustomTextureRegistry), "TexturesDir").SetValue(null, dir);
        Write("rules/texturelist.json", "{\"textures\":{\"a_chain\":{\"sprite_reference\":\"b_first\",\"file\":\"two\"}," +
            "\"b_first\":{\"sprite_reference\":\"vanilla\",\"file\":\"one\"},\"vanilla\":{\"sprite_reference\":\"vanilla\"}," +
            "\"no_png\":{\"sprite_reference\":\"vanilla\"}}}");
        // The menu reload path needs a finished loader, so call the registration itself.
        AccessTools.Method(typeof(CustomTextureRegistry), "Register").Invoke(null, new object[] { RuleStore.Textures });

        Check(GameTextures.GetTextureIdx("b_first") == 2 && GameTextures.GetTextureIdx("a_chain") == 3, "custom names appended");
        Check(GameTextures.tex.Length == 4 && GameTextures.tex[1] == null, "table grown after the vanilla slots");
        var clone = GameTextures.tex[3];
        Check(clone.name == "a_chain" && clone.type == 1 && clone.cell == vanilla.cell, "clone reuses reference cells");
        Check(GameTextures.GetTextureIdx("vanilla") == 0 && !names.ContainsKey("no_png"), "vanilla and missing PNG untouched");
        Check(CustomTextureRegistry.TryGetFile("a_chain", out var file) && file == "two", "file stem resolved");
        Delete("rules/texturelist.json");
    }
}
