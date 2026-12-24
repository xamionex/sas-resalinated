using System.Collections.Generic;
using System;
using HarmonyLib;
using ProjectMage.character;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Keyword values of one player, reused between calls to avoid allocations.</summary>
internal static class BoostContext
{
    private static readonly string[] Stats = { "str", "dex", "vit", "will", "end", "mag", "wis", null, "luck" };
    private static readonly Dictionary<string, double> Values = new();

    private static readonly Func<Player, Character> CharacterOf =
        AccessTools.MethodDelegate<Func<Player, Character>>(AccessTools.Method(typeof(Player), "GetCharacter"));

    private static readonly Func<Player> Main =
        AccessTools.MethodDelegate<Func<Player>>(AccessTools.Method(typeof(PlayerMgr), "GetMainPlayer"));

    /// <summary>For tooltips, which have no owning player.</summary>
    public static Dictionary<string, double> ForMainPlayer() => For(Main());

    public static Dictionary<string, double> For(Player player)
    {
        var stats = player?.stats;
        if (stats?.stat == null) return null;
        Values["lvl"] = stats.level;
        Values["gold"] = stats.silver;
        Values["salt"] = stats.xp;
        for (var i = 0; i < Stats.Length && i < stats.stat.Length; i++)
        {
            if (Stats[i] != null) Values[Stats[i]] = stats.stat[i];
        }
        var character = CharacterOf(player);
        Values["hp"] = character?.hp ?? 0f;
        Values["mp"] = character?.mp ?? 0f;
        Values["sp"] = character?.stamina ?? 0f;
        return Values;
    }
}
