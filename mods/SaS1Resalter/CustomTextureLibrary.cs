using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using HarmonyLib;
using ProjectTower.texturesheet;
using SheetEdit.TextureSheet;

namespace SaS1Resalter
{
    /// <summary>
    /// Registers custom textures from rules/texturelist.json after Textures.Init. Entries with a
    /// sprite_reference clone the sprite cells and texture type from that vanilla sheet and use
    /// the PNG from textures/&lt;file&gt;.png. New names are added to the texture dictionary and
    /// array before loot and monster catalogs resolve their texture indices.
    /// </summary>
    [HarmonyPatch]
    public static class CustomTextureLibrary
    {
        private const int SchemaVersion = 1;

        private sealed class Entry
        {
            public string Name;
            public string File;
            public string SpriteReference;
        }

        private static readonly FieldInfo TexturesDictField =
            AccessTools.Field(typeof(Textures), "textures");
        private static readonly FieldInfo IsLoadedField =
            AccessTools.Field(typeof(XTexture), "isLoaded");
        private static readonly FieldInfo IsLoadingField =
            AccessTools.Field(typeof(XTexture), "isLoading");

        [HarmonyPatch(typeof(Textures), nameof(Textures.Init))]
        [HarmonyPostfix]
        private static void InitPostfix()
        {
            Apply();
        }

        public static void Apply()
        {
            try
            {
                var root = SidecarConfigLoader.ReadObject("rules/texturelist.json", SchemaVersion);
                var entries = MiniJson.AsObject(MiniJson.Field(root, "textures"));
                if (entries == null || entries.Count == 0 || Textures.tex == null) return;
                var dictionary = TexturesDictField == null
                    ? null
                    : TexturesDictField.GetValue(null) as Dictionary<string, int>;
                if (dictionary == null) return;

                var pending = new List<Entry>();
                foreach (var pair in entries)
                {
                    var name = (pair.Key ?? string.Empty).Trim();
                    if (name.Length == 0 || dictionary.ContainsKey(name)) continue;
                    var obj = MiniJson.AsObject(pair.Value);
                    if (obj == null) continue;
                    var spriteReference =
                        MiniJson.Str(MiniJson.Field(obj, "sprite_reference")).Trim();
                    if (spriteReference.Length == 0) continue;
                    var file = MiniJson.Str(MiniJson.Field(obj, "file")).Trim();
                    if (file.Length == 0) file = name;
                    pending.Add(new Entry
                    {
                        Name = name,
                        File = file,
                        SpriteReference = spriteReference,
                    });
                }

                bool progress = true;
                while (pending.Count > 0 && progress)
                {
                    progress = false;
                    for (int i = pending.Count - 1; i >= 0; i--)
                    {
                        var entry = pending[i];
                        int referenceIdx;
                        if (!dictionary.TryGetValue(entry.SpriteReference, out referenceIdx)) continue;
                        if (referenceIdx < 0 || referenceIdx >= Textures.tex.Length)
                        {
                            pending.RemoveAt(i);
                            continue;
                        }
                        var reference = Textures.tex[referenceIdx];
                        if (reference == null)
                        {
                            pending.RemoveAt(i);
                            continue;
                        }
                        var pngPath = Path.Combine(
                            Plugin.OverrideRoot,
                            "textures",
                            entry.File + ".png"
                        );
                        if (!File.Exists(pngPath))
                        {
                            LogWarning(
                                "Missing PNG for custom texture '"
                                    + entry.Name
                                    + "': "
                                    + pngPath
                            );
                            pending.RemoveAt(i);
                            continue;
                        }
                        var texture = TextureOverridePatch.LoadTextureFromPng(
                            pngPath,
                            "[CustomTextures]"
                        );
                        if (texture == null)
                        {
                            pending.RemoveAt(i);
                            continue;
                        }
                        var clone = new XTexture();
                        clone.name = entry.Name;
                        clone.texture = texture;
                        clone.cell = reference.cell;
                        clone.type = reference.type;
                        if (IsLoadedField != null) IsLoadedField.SetValue(clone, true);
                        if (IsLoadingField != null) IsLoadingField.SetValue(clone, false);
                        int newIndex = Textures.tex.Length;
                        var expanded = new XTexture[newIndex + 1];
                        Array.Copy(Textures.tex, expanded, newIndex);
                        expanded[newIndex] = clone;
                        Textures.tex = expanded;
                        dictionary[entry.Name] = newIndex;
                        LogInfo(
                            "Registered custom texture '"
                                + entry.Name
                                + "' from '"
                                + entry.SpriteReference
                                + "' using "
                                + pngPath
                        );
                        pending.RemoveAt(i);
                        progress = true;
                    }
                }
                foreach (var entry in pending)
                {
                    LogWarning(
                        "Could not resolve sprite_reference '"
                            + entry.SpriteReference
                            + "' for custom texture '"
                            + entry.Name
                            + "'."
                    );
                }
            }
            catch (Exception ex)
            {
                LogWarning("Custom texture registration failed: " + ex.Message);
            }
        }

        private static void LogInfo(string message)
        {
            if (Plugin.Instance != null) Plugin.Instance.Log.LogInfo("[CustomTextures] " + message);
        }

        private static void LogWarning(string message)
        {
            if (Plugin.Instance != null)
                Plugin.Instance.Log.LogWarning("[CustomTextures] " + message);
        }
    }
}
