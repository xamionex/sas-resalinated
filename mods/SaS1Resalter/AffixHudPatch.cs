using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using Microsoft.Xna.Framework;
using ProjectTower.character;

namespace SaS1Resalter
{
    /// <summary>
    /// Draws the ICON_* affix overlays in the vanilla status icon row. The mapping uses the
    /// existing HUD status icon indices because the game has no separate icon definitions for
    /// the Desalinated affix names.
    /// </summary>
    [HarmonyPatch]
    public static class AffixHudIconPatch
    {
        private delegate int DrawStatusIconDelegate(
            Vector2 loc,
            int statIdx,
            int idx,
            float scale,
            int spriteImg,
            float spriteR,
            float spriteG,
            float spriteB,
            float spriteScale,
            bool flip
        );

        private sealed class IconDef
        {
            public string Eid;
            public int Idx;
            public int Sprite;
            public float R;
            public float G;
            public float B;
            public float SpriteScale;
        }

        private static readonly IconDef[] Icons =
        {
            new IconDef { Eid = "ICON_HEAL", Idx = 5, Sprite = -1, R = 1f, G = 1f, B = 1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_HEAL_REDGLOW", Idx = 5, Sprite = 24, R = 1f, G = 0.2f, B = 0.2f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SALT", Idx = 0, Sprite = -1, R = 1f, G = 1f, B = 1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_GOLD", Idx = 8, Sprite = -1, R = 1f, G = 0.9f, B = 0.4f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_LOOT", Idx = 10, Sprite = 0, R = 1f, G = 1f, B = 1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_WINGS", Idx = 7, Sprite = -1, R = 1f, G = 1f, B = 1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_MAGIC", Idx = 6, Sprite = 1, R = 0.7f, G = 0.2f, B = 0.7f, SpriteScale = 0.9f },
            new IconDef { Eid = "ICON_DEX", Idx = 6, Sprite = 8, R = 1f, G = 1f, B = 1f, SpriteScale = 0.8f },
            new IconDef { Eid = "ICON_SPELLCOST", Idx = 4, Sprite = -1, R = 0.6f, G = 0.8f, B = 1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_PRAYERCOST", Idx = 11, Sprite = -1, R = 1f, G = 0.9f, B = 0.6f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_LOWHP", Idx = 5, Sprite = 24, R = 1f, G = 0f, B = 0f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SWORD", Idx = 4, Sprite = 0, R = 1f, G = 0.1f, B = 0.1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SHIELD", Idx = 3, Sprite = -1, R = 1f, G = 1f, B = 1f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SHIELD_POISON", Idx = 3, Sprite = 0, R = 0.2f, G = 1f, B = 0.2f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SHIELD_FIRE", Idx = 3, Sprite = 1, R = 1f, G = 0.5f, B = 0f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SHIELD_LIT", Idx = 3, Sprite = 2, R = 1f, G = 0.9f, B = 0.2f, SpriteScale = 1f },
            new IconDef { Eid = "ICON_SHIELD_HOLY", Idx = 3, Sprite = 56, R = 1f, G = 1f, B = 1f, SpriteScale = 0.9f },
            new IconDef { Eid = "ICON_SHIELD_ARCANE", Idx = 3, Sprite = 1, R = 0.7f, G = 0.3f, B = 1f, SpriteScale = 1f },
        };

        private static readonly DrawStatusIconDelegate DrawStatusIcon = CreateDelegate();

        private static DrawStatusIconDelegate CreateDelegate()
        {
            try
            {
                var type = AccessTools.TypeByName("ProjectTower.hud.InterfaceRender");
                if (type == null) return null;
                var method = AccessTools.Method(
                    type,
                    "DrawStatusIcon",
                    new[]
                    {
                        typeof(Vector2),
                        typeof(int),
                        typeof(int),
                        typeof(float),
                        typeof(int),
                        typeof(float),
                        typeof(float),
                        typeof(float),
                        typeof(float),
                        typeof(bool),
                    }
                );
                if (method == null) return null;
                return Delegate.CreateDelegate(typeof(DrawStatusIconDelegate), method) as DrawStatusIconDelegate;
            }
            catch
            {
                return null;
            }
        }

        [HarmonyPatch(typeof(ProjectTower.player.PlayerDraw), "DrawMods")]
        [HarmonyPostfix]
        private static void DrawModsPostfix(
            float scale,
            Character c,
            Vector2 tL,
            Vector2 bR,
            float xAdd,
            float w,
            float iconY,
            float yAdd,
            bool flip
        )
        {
            if (c == null || c.playerIdx < 0 || DrawStatusIcon == null) return;
            var totals = AffixValues.For(c);
            if (totals.Count == 0) return;
            int num = VanillaIconCount(c);
            Vector2 origin = new Vector2(tL.X + 156f * scale, bR.Y - 244f * scale);
            origin.X += 16f * scale;
            Vector2 offset = new Vector2(xAdd + w, w + iconY + yAdd) * scale;
            foreach (var icon in Icons)
            {
                if (AffixRules.Get(totals, icon.Eid) <= 0.0) continue;
                num = DrawStatusIcon(
                    origin + offset,
                    num,
                    icon.Idx,
                    scale,
                    icon.Sprite,
                    icon.R,
                    icon.G,
                    icon.B,
                    icon.SpriteScale * scale,
                    flip
                );
            }
        }

        private static int VanillaIconCount(Character c)
        {
            int count = 0;
            var stats = c.stats;
            if (stats == null) return 0;
            if (stats.GetCharmFlag(13) && c.hp <= stats.GetMaxHP() * 0.25f) count++;
            if (stats.GetRingFlag(19)) count++;
            if (stats.GetRingFlag(0)) count++;
            if (stats.GetRingFlag(2)) count++;
            if (stats.GetRingFlag(1)) count++;
            if (stats.GetRingFlag(3)) count++;
            if (stats.GetRingFlag(4)) count++;
            if (stats.GetRingFlag(5)) count++;
            if (stats.GetRingFlag(6)) count++;
            if (stats.GetRingFlag(10)) count++;
            if (stats.GetRingFlag(11)) count++;
            if (stats.GetRingFlag(7)) count++;
            if (stats.GetRingFlag(9)) count++;
            if (stats.GetRingFlag(8)) count++;
            if (stats.GetRingFlag(12)) count++;
            if (stats.GetRingFlag(21)) count++;
            if (stats.GetRingFlag(26)) count++;
            if (stats.GetRingFlag(27)) count++;
            return count;
        }
    }
}
