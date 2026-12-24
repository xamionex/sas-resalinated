using System;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using System.Text;
using Common;
using HarmonyLib;
using Menumancer.hud;
using Menumancer.UIFormat;
using Menumancer.UIFormat.UIDefs;
using ProjectMage;
using ProjectMage.config;
using ProjectMage.player.menu;
using ProjectMage.player.menu.levels;

namespace SaS2Resalter;

/// <summary>
/// Fixes the character creator dropdown (classes and the other character options). The vanilla
/// list caps at 8 rows and lets the mouse wheel move the selection. This keeps expanding the
/// list down to the buttons at the bottom of the screen, then makes the rows scrollable with
/// the wheel and a scrollbar once they no longer fit.
/// </summary>
[HarmonyPatch]
public static class DropdownListQolPatch
{
    private sealed class DropdownState
    {
        public int LastSel = -1;
        public Rectangle ListRect;
        public bool HasRect;
    }

    private static readonly ConditionalWeakTable<LevelBase, DropdownState> States =
        new ConditionalWeakTable<LevelBase, DropdownState>();

    /// <summary>
    /// Maximum rows that fit between the active dropdown row and the Confirm/Cancel button row.
    /// Only the character creator is changed; every other dropdown keeps the vanilla 8 rows.
    /// </summary>
    internal static int MaxVisibleRows(LevelBase level, UIComponent dropdown)
    {
        const int vanillaRows = 8;
        if (!(level is LevelCharacterCreator)) return vanillaRows;
        if (level.screen == null || dropdown == null) return vanillaRows;
        int confirmIdx = level.GetComponentIdx("Confirm");
        if (confirmIdx < 0 || confirmIdx >= level.screen.uiComponent.Count) return vanillaRows;
        float line = dropdown.GetFloatData(3);
        if (line <= 0f) return vanillaRows;
        int selectedRow = level.IsActiveComponent(dropdown) ? level.selY : 0;
        if (selectedRow < 0) selectedRow = 0;
        float top = dropdown.GetFloatData(1) + line * selectedRow + 5f;
        float bottom = level.screen.uiComponent[confirmIdx].GetFloatData(1) - 4f;
        int fit = (int)Math.Floor((bottom - top) / line);
        return fit < 1 ? 1 : fit;
    }

    [HarmonyPatch(typeof(UIDefDropdownList), "Draw")]
    [HarmonyPrefix]
    private static bool DrawPrefix(
        UIDefDropdownList __instance,
        Texture2D interfaceTex,
        Vector2 loc,
        float scale,
        UIComponent uiComponent,
        float alpha
    )
    {
        float floatData = uiComponent.GetFloatData(2);
        float floatData2 = uiComponent.GetFloatData(9);
        float floatData3 = uiComponent.GetFloatData(3);
        Vector2 vector = new Vector2(
            loc.X + uiComponent.GetFloatData(0) * scale,
            loc.Y + uiComponent.GetFloatData(1) * scale
        );
        float num = floatData * scale;
        float num2 = 0f;
        float num3 = 8f;
        int intData = uiComponent.GetIntData(4);
        if (intData == 1)
        {
            num2 = 0.5f;
            num3 = 0f;
        }
        if (intData == 2)
        {
            num2 = 1f;
            num3 = -num3;
        }
        int num4 = uiComponent.GetIntData(6);
        int num5 = num4 / 2;
        int intData2 = uiComponent.GetIntData(7);
        num4 = 0;
        LevelBase level = uiComponent.screen.level;
        if (level.blockText != null
            && level.blockText.Count > intData2
            && level.blockText[intData2] != null)
        {
            num4 = level.blockText[intData2].Length / 2;
        }
        int num6 = level.IsActiveComponent(uiComponent) ? level.selY : -1;
        int selDropDown = level.selDropDown;
        if (level.selDropDown > -1 && level.dropText != null)
        {
            num5 = level.dropText.Count;
        }
        float dropdownScroll = level.dropdownScroll;
        for (int i = 0; i < num4; i++)
        {
            Vector2 vector2 =
                vector
                + new Vector2(num2 * num, 0f)
                + new Vector2(num3, 32f + floatData3 * (float)i) * scale;
            UIRender.DrawRect(
                new Rectangle(
                    (int)vector.X,
                    (int)(vector.Y + floatData3 * (float)i * scale),
                    (int)(floatData2 * scale),
                    (int)(floatData3 * scale)
                ),
                alpha * uiComponent.GetFloatData(11),
                uiComponent.GetIntData(10),
                1f,
                scale,
                interfaceTex
            );
            UIRender.DrawRect(
                new Rectangle(
                    (int)(vector.X + floatData2 * scale),
                    (int)(vector.Y + floatData3 * (float)i * scale),
                    (int)((floatData - floatData2) * scale),
                    (int)(floatData3 * scale)
                ),
                alpha * uiComponent.GetFloatData(15),
                uiComponent.GetIntData(14),
                1f,
                scale,
                interfaceTex
            );
            StringBuilder stringBuilder = level.blockText[intData2][i];
            StringBuilder stringBuilder2 =
                (
                    level.blockText[intData2] != null
                    && level.blockText[intData2].Length > i + num4
                )
                    ? level.blockText[intData2][i + num4]
                    : null;
            if (num6 == i)
            {
                UIRender.DrawRect(
                    new Rectangle(
                        (int)vector.X,
                        (int)(vector.Y + floatData3 * (float)i * scale),
                        (int)(floatData * scale),
                        (int)(floatData3 * scale)
                    ),
                    alpha * uiComponent.GetFloatData(13),
                    uiComponent.GetIntData(12),
                    1f,
                    scale,
                    interfaceTex
                );
            }
            float num7 = num6 == i ? 1f : 0.5f;
            Text.DrawText(
                stringBuilder,
                vector2 + new Vector2(-4f, -8f) * scale,
                new Color(1f, 1f, 1f, alpha * num7),
                0.6f * scale,
                intData,
                scale * (floatData2 - 16f),
                false,
                false
            );
            Vector2 vector3 = vector2;
            vector3.X += scale * floatData2;
            if (stringBuilder2 != null)
            {
                Text.DrawText(
                    stringBuilder2,
                    vector3 + new Vector2(-4f, -8f) * scale,
                    new Color(1f, 1f, 1f, alpha * num7),
                    0.6f * scale,
                    0,
                    scale * (floatData - floatData2 - 16f),
                    false,
                    false
                );
            }
            if (selDropDown == -1)
            {
                uiComponent.screen.level.CheckMouseHover(
                    uiComponent,
                    vector + new Vector2(0f, floatData3 * (float)i * scale),
                    floatData * scale,
                    floatData3 * scale,
                    -1,
                    i,
                    -1
                );
            }
        }
        var state = States.GetValue(level, _ => new DropdownState());
        if (selDropDown > -1)
        {
            int maxVisible = MaxVisibleRows(level, uiComponent);
            int num8 = num5;
            if (num8 > maxVisible)
            {
                num8 = maxVisible;
            }
            Vector2 vector4 = new Vector2(5f, 5f) * scale;
            float num9 = vector.Y + floatData3 * (float)num6 * scale + (float)num8 * floatData3 * scale;
            float num10 = ScrollManager.screenSize.Y * 0.9f;
            float num11 = num9 - num10;
            if (num11 > 0f)
            {
                vector4.Y -= num11;
            }
            Rectangle backdrop = new Rectangle(
                (int)(vector.X + floatData2 * scale + vector4.X),
                (int)(vector.Y + floatData3 * (float)num6 * scale + vector4.Y),
                (int)((floatData - floatData2) * scale),
                (int)((float)num8 * floatData3 * scale)
            );
            state.ListRect = backdrop;
            state.HasRect = true;
            UIRender.DrawRect(
                backdrop,
                alpha * uiComponent.GetFloatData(17),
                uiComponent.GetIntData(16),
                1f,
                scale,
                interfaceTex
            );
            for (int j = 0; j < num5; j++)
            {
                Vector2 vector5 =
                    vector
                    + new Vector2(num2 * num + floatData2 * scale, 0f)
                    + new Vector2(num3, 32f + floatData3 * (float)(j + num6) - dropdownScroll) * scale
                    + vector4;
                float num12 = 1f;
                if (dropdownScroll > floatData3 * (float)j)
                {
                    num12 -= (dropdownScroll - floatData3 * (float)j) * 0.1f;
                    if (num12 < 0f)
                    {
                        num12 = 0f;
                    }
                }
                if ((float)j * floatData3 > dropdownScroll + (float)(num8 - 1) * floatData3)
                {
                    num12 -=
                        ((float)j * floatData3 - (dropdownScroll + (float)(num8 - 1) * floatData3))
                        * 0.1f;
                    if (num12 < 0f)
                    {
                        num12 = 0f;
                    }
                }
                if (num12 > 0f)
                {
                    Rectangle rowRect = new Rectangle(
                        (int)(vector.X + floatData2 * scale + vector4.X),
                        (int)(vector.Y + floatData3 * (float)(j + num6) * scale - dropdownScroll * scale + vector4.Y),
                        (int)((floatData - floatData2) * scale),
                        (int)(floatData3 * scale)
                    );
                    UIRender.DrawRect(
                        rowRect,
                        alpha * uiComponent.GetFloatData(11) * num12,
                        uiComponent.GetIntData(10),
                        1f,
                        scale,
                        interfaceTex
                    );
                    StringBuilder stringBuilder3 =
                        (level.dropText != null && level.dropText.Count > j)
                            ? level.dropText[j]
                            : null;
                    if (stringBuilder3 != null)
                    {
                        Text.DrawText(
                            stringBuilder3,
                            vector5,
                            new Color(1f, 1f, 1f, alpha * num12),
                            0.6f * scale,
                            intData
                        );
                    }
                    if (selDropDown == j)
                    {
                        UIRender.DrawRect(
                            rowRect,
                            alpha * uiComponent.GetFloatData(13) * num12,
                            uiComponent.GetIntData(12),
                            1f,
                            scale,
                            interfaceTex
                        );
                    }
                    uiComponent.screen.level.CheckMouseHover(
                        uiComponent,
                        vector + new Vector2(floatData2 * scale + vector4.X, floatData3 * (float)(j + num6) * scale - dropdownScroll * scale + vector4.Y),
                        (floatData - floatData2) * scale,
                        floatData3 * scale,
                        -1,
                        -1,
                        j
                    );
                }
            }
            if (num5 > num8)
            {
                float maxScroll = (float)(num5 - num8) * floatData3;
                float trackTop = backdrop.Y + 4f * scale;
                float trackHeight = Math.Max(1f, backdrop.Height - 8f * scale);
                float thumbHeight = Math.Max(16f * scale, trackHeight * (float)num8 / (float)num5);
                float t = maxScroll > 0f ? Math.Max(0f, Math.Min(1f, dropdownScroll / maxScroll)) : 0f;
                float thumbY = trackTop + (trackHeight - thumbHeight) * t;
                int trackX = backdrop.X + backdrop.Width - (int)(10f * scale);
                SpriteTools.sprite.Draw(
                    Game1.nullTex,
                    new Rectangle(
                        trackX,
                        (int)thumbY,
                        Math.Max(3, (int)(4f * scale)),
                        Math.Max(8, (int)thumbHeight)
                    ),
                    new Color(1f, 1f, 1f, alpha * 0.35f)
                );
            }
        }
        else
        {
            state.HasRect = false;
        }
        return false;
    }

    [HarmonyPatch(typeof(UIDefDropdownList), "GetMaxScroll")]
    [HarmonyPrefix]
    private static bool GetMaxScrollPrefix(UIComponent uiComponent, ref float __result)
    {
        int count = 1;
        LevelBase level = uiComponent.screen.level;
        if (level.dropText != null && level.dropText.Count > 0)
        {
            count = level.dropText.Count;
        }
        float line = uiComponent.GetFloatData(3);
        int visible = MaxVisibleRows(level, uiComponent);
        __result = count > visible ? line * (count - visible) : 0f;
        return false;
    }

    [HarmonyPatch(typeof(LevelBase), "UpdateDropdownScroll")]
    [HarmonyPrefix]
    private static bool UpdateDropdownScrollPrefix(
        LevelBase __instance,
        float frameTime,
        int dropComponentIdx,
        int textDataIdx
    )
    {
        if (!(__instance is LevelCharacterCreator)) return true;
        if (__instance.screen == null) return true;
        if (dropComponentIdx < 0 || dropComponentIdx >= __instance.screen.uiComponent.Count)
        {
            return true;
        }
        UIComponent component = __instance.screen.uiComponent[dropComponentIdx];
        float line = component.GetFloatData(3);
        if (line <= 0f) return true;
        int count = __instance.dropText != null ? __instance.dropText.Count : 0;
        int visible = MaxVisibleRows(__instance, component);
        float maxScroll = count > visible ? line * (count - visible) : 0f;
        var state = States.GetValue(__instance, _ => new DropdownState());
        if (__instance.selDropDown < 0)
        {
            __instance.dropdownScroll = 0f;
            state.LastSel = -1;
            state.HasRect = false;
            return false;
        }
        if (maxScroll <= 0f)
        {
            __instance.dropdownScroll = 0f;
            state.LastSel = __instance.selDropDown;
            return false;
        }
        if (state.HasRect && (MouseMgr.isScrollUp || MouseMgr.isScrollDown))
        {
            Vector2 mouse = MouseMgr.mLoc;
            if (
                mouse.X >= state.ListRect.X
                && mouse.X <= state.ListRect.Right
                && mouse.Y >= state.ListRect.Y
                && mouse.Y <= state.ListRect.Bottom
            )
            {
                bool up = MouseMgr.isScrollUp;
                MouseMgr.isScrollUp = false;
                MouseMgr.isScrollDown = false;
                __instance.dropdownScroll += (up ? -line : line);
            }
        }
        if (state.LastSel != __instance.selDropDown)
        {
            float itemTop = __instance.selDropDown * line;
            if (itemTop < __instance.dropdownScroll)
            {
                __instance.dropdownScroll = itemTop;
            }
            else if (itemTop + line > __instance.dropdownScroll + visible * line)
            {
                __instance.dropdownScroll = itemTop - (visible - 1) * line;
            }
            state.LastSel = __instance.selDropDown;
        }
        if (__instance.dropdownScroll < 0f)
        {
            __instance.dropdownScroll = 0f;
        }
        if (__instance.dropdownScroll > maxScroll)
        {
            __instance.dropdownScroll = maxScroll;
        }
        return false;
    }
}
