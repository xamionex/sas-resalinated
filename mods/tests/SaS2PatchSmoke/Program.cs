// Applies the rule patches to the real ProjectMage.exe and calls patched methods without starting the game.
// Usage: build the loader in Release first, then `dotnet build -c Release` here and run
// `MONO_PATH="<game folder>" mono bin/Release/net452/SaS2PatchSmoke.exe` (the game folder is only read, for NetworkingCommon.dll).
using System;
using System.IO;
using System.Reflection;
using System.Runtime.Serialization;
using HarmonyLib;
using SaS2Resalter;

internal static partial class Program
{
    private const BindingFlags All = BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;

    private static int _failures;
    private static int _stamp;
    private static string _root;

    private static void Check(bool ok, string name)
    {
        Console.WriteLine((ok ? "ok   " : "FAIL ") + name);
        if (!ok) _failures++;
    }

    private static void Write(string relative, string text)
    {
        var path = Path.Combine(_root, relative);
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        File.WriteAllText(path, text);
        File.SetLastWriteTimeUtc(path, new DateTime(2020, 1, 1).AddSeconds(++_stamp));
        RuleStore.Refresh();
    }

    private static void Delete(string relative)
    {
        File.Delete(Path.Combine(_root, relative));
        RuleStore.Refresh();
    }

    private static T Blank<T>() => (T)FormatterServices.GetUninitializedObject(typeof(T));

    private static object Call(object target, Type type, string method, params object[] args)
    {
        // Overloads are told apart by argument types.
        var types = Array.ConvertAll(args, a => a.GetType());
        return type.GetMethod(method, All, null, types, null).Invoke(target, args);
    }

    private static int Main()
    {
        _root = Path.Combine(Path.GetTempPath(), "sas2-smoke-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(_root);
        SidecarConfigLoader.Configure(_root, Console.WriteLine);
        RuleStore.Log = Console.WriteLine;
        try
        {
            var harmony = new Harmony("sas2resalter.smoke");
            Run(harmony);
        }
        finally
        {
            Directory.Delete(_root, true);
        }
        Console.WriteLine(_failures == 0 ? "Smoke test passed." : _failures + " failure(s).");
        return _failures == 0 ? 0 : 1;
    }

    private static void Patch(Harmony harmony, Type type)
    {
        try
        {
            var count = harmony.CreateClassProcessor(type).Patch()?.Count ?? 0;
            Check(count > 0, "patched " + type.Name);
        }
        catch (Exception ex)
        {
            Check(false, "patched " + type.Name + ": " + ex);
        }
    }
}
