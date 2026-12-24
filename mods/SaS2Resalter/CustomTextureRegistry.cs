using System;
using System.Collections.Generic;
using System.IO;
using Cartographer.TextureSheet;
using HarmonyLib;
using ProjectMage.loader;
using ProjectMage.texturesheet;

namespace SaS2Resalter;

/// <summary>
/// Appends the custom texture names to the game's texture table. Each clone stays unloaded, so the
/// game streams it on first use like a vanilla sheet and TextureOverridePatch supplies the PNG.
/// Textures.InitChars is not handled because the game never calls it.
/// </summary>
[HarmonyPatch]
public static class CustomTextureRegistry
{
    /// <summary>Registered name to PNG file stem.</summary>
    private static readonly Dictionary<string, string> Files = new();

    private static CustomTextureRules _registered;

    internal static string TexturesDir;

    public static bool TryGetFile(string name, out string file) => Files.TryGetValue(name, out file);

    [HarmonyPatch(typeof(Textures), nameof(Textures.Init))]
    [HarmonyPostfix]
    private static void InitPostfix()
    {
        // Init builds a fresh table, so everything has to be added again.
        Files.Clear();
        _registered = null;
        Register(RuleStore.Textures);
    }

    /// <summary>Menu reload: adds new names. Removed names stay until the game restarts.</summary>
    internal static void Refresh(CustomTextureRules rules)
    {
        if (Loader.isLoadComplete && !ReferenceEquals(rules, _registered)) Register(rules);
    }

    private static void Register(CustomTextureRules rules)
    {
        _registered = rules;
        if (rules == null || Textures.tex == null) return;
        try
        {
            var names = (Dictionary<string, int>)AccessTools.Field(typeof(Textures), "textures").GetValue(null);
            if (names == null) return;
            var pending = new List<CustomTextureRules.Entry>(rules.Entries);
            // A reference may itself be a custom name listed later.
            for (var progress = true; progress;)
            {
                progress = false;
                for (var i = 0; i < pending.Count; i++)
                {
                    var entry = pending[i];
                    if (Files.ContainsKey(entry.Name))
                    {
                        Files[entry.Name] = entry.File;
                    }
                    else if (names.ContainsKey(entry.Name))
                    {
                        RuleStore.Log?.Invoke("[Textures] '" + entry.Name + "' is a game texture, not registered.");
                    }
                    else if (!names.TryGetValue(entry.Reference, out var index) || Textures.tex[index] == null)
                    {
                        continue;
                    }
                    else if (!File.Exists(Path.Combine(TexturesDir, entry.File + ".png")))
                    {
                        RuleStore.Log?.Invoke("[Textures] Missing PNG for '" + entry.Name + "', not registered.");
                    }
                    else
                    {
                        Add(names, entry, Textures.tex[index]);
                    }
                    pending.RemoveAt(i--);
                    progress = true;
                }
            }
            foreach (var entry in pending)
                RuleStore.Log?.Invoke("[Textures] Unknown sprite_reference '" + entry.Reference + "' for '" + entry.Name + "'.");
        }
        catch (Exception ex)
        {
            RuleStore.Log?.Invoke("[Textures] Registration failed: " + ex.Message);
        }
    }

    private static void Add(Dictionary<string, int> names, CustomTextureRules.Entry entry, XTexture reference)
    {
        var clone = new XTexture { name = entry.Name, cell = reference.cell, type = reference.type };
        var index = Textures.tex.Length;
        var expanded = new XTexture[index + 1];
        Array.Copy(Textures.tex, expanded, index);
        expanded[index] = clone;
        Files[entry.Name] = entry.File;
        // Grow the table before publishing the name so no lookup can point past the end.
        Textures.tex = expanded;
        names[entry.Name] = index;
        RuleStore.Log?.Invoke("[Textures] Registered '" + entry.Name + "' from '" + entry.Reference + "'.");
    }
}
