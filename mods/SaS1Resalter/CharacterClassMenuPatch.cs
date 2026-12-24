using System;
using System.Runtime.CompilerServices;
using HarmonyLib;
using MapEdit;
using Microsoft.Xna.Framework;
using ProjectTower.gamestate;
using ProjectTower.hud;
using ProjectTower.menu.levels;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>
    /// Keeps the SelectClass menu list in sync with ClassCatalog.startingClass when custom
    /// classes are appended, including a vertical scrolling draw for lists beyond 8 entries.
    /// </summary>
    [HarmonyPatch]
    public static class CharacterClassMenuPatch
    {
        private const int MaxVisibleRows = 10;

        private sealed class ScrollState
        {
            public int ScrollIndex;
            public int LastSelected = -1;
            public bool Initialized;
        }

        private static readonly ConditionalWeakTable<SelectClass, ScrollState> States =
            new ConditionalWeakTable<SelectClass, ScrollState>();

        private static int Clamp(int value, int min, int max) =>
            value < min ? min : value > max ? max : value;

        [HarmonyPatch(typeof(SelectClass), MethodType.Constructor)]
        [HarmonyPostfix]
        private static void ConstructorPostfix(SelectClass __instance)
        {
            RebuildItems(__instance);
        }

        internal static void RebuildItems(MenuLevel menu)
        {
            var classes = ClassCatalog.startingClass;
            if (menu == null || classes == null) return;
            var items = new MenuItem[classes.Length];
            for (int i = 0; i < classes.Length; i++)
            {
                items[i] = new MenuItem(i, classes[i].name.ToString());
            }
            menu.item = items;
            if (menu.selected < 0 || menu.selected >= items.Length)
            {
                menu.selected = items.Length > 0 ? items.Length - 1 : 0;
            }
        }

        internal static void RefreshMenuItems()
        {
            var players = PlayerMgr.player;
            if (players == null || players.Length == 0) return;
            int index = GameStateManager.mainPlayerIdx;
            var player =
                index >= 0 && index < players.Length ? players[index] : players[0];
            var menu = player != null ? player.menuMgr : null;
            if (menu == null || menu.menuLevel == null || menu.menuLevel.Length <= 4) return;
            var select = menu.menuLevel[4];
            if (select == null) return;
            RebuildItems(select);
        }

        [HarmonyPatch(typeof(SelectClass), nameof(SelectClass.SelectedDraw))]
        [HarmonyPrefix]
        private static bool SelectedDrawPrefix(
            SelectClass __instance,
            Player p,
            float alpha,
            float scale,
            Rectangle dRect
        )
        {
            var items = __instance.item;
            if (items == null || items.Length <= 8) return true;
            try
            {
                DrawDynamic(__instance, p, alpha);
                return false;
            }
            catch
            {
                return true;
            }
        }


        private static bool IsClick(Player p)
        {
            return p.ID == GameStateManager.mainPlayerIdx
                && MouseMgr.isActive
                && MouseMgr.isClick;
        }

        private static bool MouseInRect(Player p, Rectangle rect)
        {
            return p.ID == GameStateManager.mainPlayerIdx
                && MouseMgr.isActive
                && MouseMgr.mLoc.X > (float)rect.X
                && MouseMgr.mLoc.X < (float)rect.Right
                && MouseMgr.mLoc.Y > (float)rect.Y
                && MouseMgr.mLoc.Y < (float)rect.Bottom;
        }

        private static void DrawDynamic(SelectClass menu, Player p, float alpha)
        {
            var items = menu.item;
            float hdFactor = ScrollManager.GetHdFactor();
            float rowHeight = 36f * hdFactor;
            int panelWidth = (int)(200f * hdFactor);
            int total = items.Length;
            int visibleRows = Math.Min(total, MaxVisibleRows);
            int height = visibleRows * (int)rowHeight;
            int baseX = (int)(
                ScrollManager.screenSize.X / 2f
                - (float)(panelWidth / 2)
                - 164f * hdFactor
                - 24f * hdFactor
            );
            int baseY = (int)(
                ScrollManager.screenSize.Y / 2f
                - 134f * hdFactor
                + (float)((int)CreateCharacter.LINE * 3) * hdFactor
            );
            var panel = new Rectangle(
                baseX,
                baseY,
                panelWidth + (int)(2f * hdFactor),
                height
            );
            var state = States.GetValue(menu, _ => new ScrollState());
            var maxScroll = Math.Max(0, total - visibleRows);
            if (!state.Initialized)
            {
                state.Initialized = true;
                state.LastSelected = menu.selected;
            }
            if (MouseInRect(p, panel) && (MouseMgr.isScrollUp > 0f || MouseMgr.isScrollDown > 0f))
            {
                var dir = MouseMgr.isScrollUp > 0f ? -1 : 1;
                MouseMgr.isScrollUp = 0f;
                MouseMgr.isScrollDown = 0f;
                state.ScrollIndex = Clamp(state.ScrollIndex + dir, 0, maxScroll);
            }
            if (menu.selected != state.LastSelected)
            {
                state.LastSelected = menu.selected;
                if (menu.selected < state.ScrollIndex)
                    state.ScrollIndex = menu.selected;
                else if (menu.selected >= state.ScrollIndex + visibleRows)
                    state.ScrollIndex = menu.selected - visibleRows + 1;
            }
            state.ScrollIndex = Clamp(state.ScrollIndex, 0, maxScroll);

            InterfaceRender.DrawRect(panel, alpha * 0.95f);
            bool overItem = false;
            for (int row = 0; row < visibleRows; row++)
            {
                int index = state.ScrollIndex + row;
                if (index >= total) break;
                Rectangle rowRect = new Rectangle(
                    panel.X,
                    panel.Y + row * (int)rowHeight,
                    panelWidth,
                    (int)rowHeight
                );
                if (MouseInRect(p, rowRect))
                {
                    overItem = true;
                    if (menu.selected != index)
                    {
                        menu.selected = index;
                        state.LastSelected = index;
                        var creator = p.menuMgr.menuLevel[3] as CreateCharacter;
                        if (creator != null) creator.needsEquipmentUpdate = true;
                    }
                    if (IsClick(p)) p.keyQueueAccept = true;
                }
                InterfaceRender.DrawRect(
                    rowRect,
                    alpha * (0.5f + items[index].sel * 0.5f),
                    1
                );
                Text.DrawText(
                    items[index].str[0],
                    new Vector2(panel.X + 4f * hdFactor, rowRect.Y + 17f * hdFactor),
                    new Color(1f, 1f, 1f, alpha * (items[index].sel * 0.5f + 0.5f)),
                    0.55f * hdFactor,
                    0
                );
            }
            if (maxScroll > 0)
            {
                var trackX = panel.Right - Math.Max(2, (int)(4f * hdFactor));
                var trackY = panel.Y + (int)(2f * hdFactor);
                var trackH = height - (int)(4f * hdFactor);
                var thumbH = Math.Max((int)(8f * hdFactor), trackH * visibleRows / total);
                var thumbY = trackY + (trackH - thumbH) * state.ScrollIndex / maxScroll;
                InterfaceRender.DrawRect(
                    new Rectangle(trackX, thumbY, Math.Max(2, (int)(3f * hdFactor)), thumbH),
                    alpha * 0.6f,
                    1
                );
            }
            if (IsClick(p) && !overItem)
            {
                p.keyQueueCancel = true;
            }
        }
    }
}
