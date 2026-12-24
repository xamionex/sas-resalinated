using System;
using System.Collections.Generic;

namespace SaS2Resalter;

/// <summary>
/// Entries of rules/texturelist.json with a sprite_reference: new texture names that reuse the
/// sprite cells of a vanilla sheet with their own PNG.
/// </summary>
public sealed class CustomTextureRules
{
    public sealed class Entry
    {
        public string Name;
        public string File;
        public string Reference;
    }

    public List<Entry> Entries { get; } = new();

    public static CustomTextureRules Parse(Dictionary<string, object> data)
    {
        var textures = RuleJson.RequireObject(data, "textures");
        var rules = new CustomTextureRules();
        var names = new List<string>(textures.Keys);
        names.Sort(StringComparer.Ordinal);
        foreach (var key in names)
        {
            var obj = MiniJson.AsObject(textures[key]);
            var name = key.Trim();
            var reference = MiniJson.Str(MiniJson.Field(obj, "sprite_reference")).Trim();
            var file = MiniJson.Str(MiniJson.Field(obj, "file")).Trim();
            if (file.Length == 0) file = name;
            // The file is a stem inside the textures folder, never a path.
            if (name.Length == 0 || reference.Length == 0 || file.IndexOfAny(new[] { '/', '\\' }) >= 0) continue;
            rules.Entries.Add(new Entry { Name = name, File = file, Reference = reference });
        }
        return rules;
    }
}
