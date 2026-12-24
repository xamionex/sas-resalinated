using System;
using System.IO;
using SaS2Resalter;

internal static partial class Program
{
    private static int _failures;
    private static string _root;

    private static void VariationTests()
    {
        Check(SaS2Resalter.ItemBonusRules.Vary(100, 0, 0, 0, 0, 0.7, 0.2) == 100, "no variation keeps the damage");
        Check(Math.Abs(SaS2Resalter.ItemBonusRules.Vary(100, 0.5, 0.2, 0, 0, 0, 0) - 80) < 1e-9, "variation lower limit");
        Check(Math.Abs(SaS2Resalter.ItemBonusRules.Vary(100, 0.5, 0.2, 0, 0, 1, 0) - 150) < 1e-9, "variation upper limit");
        Check(Math.Abs(SaS2Resalter.ItemBonusRules.Vary(100, 0, 0, 10, 30, 0.5, 0) - 70) < 1e-9, "flat variation");
        Check(SaS2Resalter.ItemBonusRules.Vary(10, 0, 0, 0, 50, 0, 0) == 0, "variation never heals");
    }

    private static void Check(bool ok, string name)
    {
        if (ok) return;
        _failures++;
        Console.WriteLine("FAIL " + name);
    }

    private static void Write(string relative, string text, int stamp)
    {
        var path = Path.Combine(_root, relative);
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        File.WriteAllText(path, text);
        File.SetLastWriteTimeUtc(path, new DateTime(2020, 1, 1).AddSeconds(stamp));
    }

    private static int Main()
    {
        _root = Path.Combine(Path.GetTempPath(), "sas2-rules-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(_root);
        SidecarConfigLoader.Configure(_root, _ => { });
        try
        {
            SlotTests();
            LetterTests();
            UpgradeTests();
            WeaponClassTests();
            SheetTests();
            GlobalTests();
            BoostTests();
            TextureTests();
            SkillRankTests();
            ConsumableTests();
            ItemBonusTests();
            VariationTests();
        }
        finally
        {
            Directory.Delete(_root, true);
        }
        Console.WriteLine(_failures == 0 ? "All rule vectors passed." : _failures + " failure(s).");
        return _failures == 0 ? 0 : 1;
    }

    private static void SlotTests()
    {
        const string path = "rules/letterscaling.json";
        var slot = new RuleSlot<LetterRules>(path, LetterRules.Parse);
        slot.Refresh(null);
        Check(slot.Value == null, "missing file is vanilla");
        Write(path, "{ broken", 1);
        slot.Refresh(null);
        Check(slot.Value == null, "invalid first file is vanilla");
        Write(path, "{\"entries\":{\"S_Tier\":9}}", 2);
        slot.Refresh(null);
        var valid = slot.Value;
        Check(valid != null, "valid file loads");
        Write(path, "{ broken", 3);
        slot.Refresh(null);
        Check(slot.Value == valid, "invalid file keeps previous");
        Write(path, "{\"entries\":5}", 4);
        slot.Refresh(null);
        Check(slot.Value == valid, "wrong shape keeps previous");
        Write(path, "{\"schema_version\":9,\"entries\":{}}", 5);
        slot.Refresh(null);
        Check(slot.Value == valid, "newer schema keeps previous");
        File.Delete(Path.Combine(_root, path));
        slot.Refresh(null);
        Check(slot.Value == null, "removed file is vanilla");
    }

    private static void LetterTests()
    {
        var rules = LetterRules.Parse(MiniJson.AsObject(MiniJson.Parse("{\"entries\":{\"S_Tier\":9,\"E_Tier\":0.5}}")));
        Check(rules.Letter(9f, 1) == "S", "custom S");
        Check(rules.Letter(8f, 1) == "A", "vanilla A fallback");
        Check(rules.Letter(3f, 3) == "S", "scale count multiplies");
        Check(rules.Letter(1.5f, 1) == "D", "vanilla D");
        Check(rules.Letter(0.5f, 1) == "E", "custom E");
        Check(rules.Letter(0.4f, 1) == "-", "below custom E");
        var none = LetterRules.Parse(MiniJson.AsObject(MiniJson.Parse("{}")));
        Check(none.Letter(4.3f, 1) == "S" && none.Letter(0.1f, 1) == "E" && none.Letter(0f, 1) == "-", "vanilla letters");
    }
}
