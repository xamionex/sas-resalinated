using HarmonyLib;
using ProjectMage.character;
using ProjectMage.player;

namespace SaS2Resalter;

/// <summary>Pushes the player forward when an attack animation starts.</summary>
[HarmonyPatch(typeof(CharAnim), "SetAnim")]
public static class AttackSlidePatch
{
    private const float SpeedPerPoint = 300f;

    private static readonly AccessTools.FieldRef<CharAnim, Character> CharacterRef =
        AccessTools.FieldRefAccess<CharAnim, Character>("character");

    private static void Prefix(CharAnim __instance, out string __state) => __state = __instance.animName;

    // Positions are sent over the network, so only the player's own machine moves them.
    private static void Postfix(CharAnim __instance, bool overRide, string __state)
    {
        if (!ItemBonusPatch.Uses(ItemBonusRules.AttackSlide)) return;
        if (!overRide && __instance.animName == __state) return;
        var c = CharacterRef(__instance);
        if (c == null || c.playerIdx < 0) return;
        var player = PlayerMgr.player[c.playerIdx];
        if (player?.equipment?.anim == null || !player.isLocal || !player.equipment.anim.IsAttacking(c)) return;
        var slide = ItemBonusPatch.Bonus(player, ItemBonusRules.AttackSlide);
        if (slide != 0f) c.traj.X += (c.face == 1 ? 1f : -1f) * SpeedPerPoint * slide;
    }
}
