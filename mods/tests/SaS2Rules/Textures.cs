using SaS2Resalter;

internal static partial class Program
{
    private static void TextureTests()
    {
        var rules = CustomTextureRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"textures\":{\"b\":{\"sprite_reference\":\"v\",\"file\":\"png\"},\"a\":{\"sprite_reference\":\"v\"}," +
            "\"vfx\":{\"file\":\"x\"},\"bad\":{\"sprite_reference\":\"v\",\"file\":\"../x\"}}}")));
        Check(rules.Entries.Count == 2, "only safe entries with a reference");
        Check(rules.Entries[0].Name == "a" && rules.Entries[0].File == "a", "file defaults to the name");
        Check(rules.Entries[1].File == "png", "explicit file");
    }
}
