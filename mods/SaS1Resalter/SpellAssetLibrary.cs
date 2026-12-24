using System;
using System.Collections.Generic;
using System.IO;
using HarmonyLib;
using MapEdit;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using ProjectTower;
using ProjectTower.particles;

namespace SaS1Resalter
{
    /// <summary>
    /// Loads rules/texturelist.json and spell_assets.json for script-spawned custom sheet VFX.
    /// Also draws active custom VFX in the particle pass and logs unknown asset names once.
    /// </summary>
    [HarmonyPatch]
    public static class SpellAssetLibrary
    {
        private sealed class SheetCell
        {
            public string Name = "";
            public int X, Y, Width, Height;
            public float OriginX, OriginY;
        }

        private sealed class Sheet
        {
            public string Texture = "";
            public float Fps = 12f;
            public bool Looping;
            public List<SheetCell> Cells = new List<SheetCell>();
        }

        private sealed class Vfx
        {
            public string SheetName;
            public Vector2 Loc;
            public float Angle;
            public float Scale;
            public float Age;
            public int Owner;
        }

        private sealed class CachedTexture
        {
            public long Mtime;
            public Texture2D Texture;
        }

        private static readonly Dictionary<string, Sheet> Sheets = new Dictionary<string, Sheet>();
        private static readonly Dictionary<string, string> Textures = new Dictionary<string, string>();
        private static readonly Dictionary<string, CachedTexture> TextureCache = new Dictionary<string, CachedTexture>();
        private static readonly List<Vfx> Active = new List<Vfx>();
        private static readonly HashSet<string> Warned = new HashSet<string>();
        private static string _root;
        private static Action<string> _log;
        private static long _stamp = -1;

        public static void Configure(string root, Action<string> log)
        {
            _root = root;
            _log = log;
            _stamp = -1;
        }

        public static void Reset()
        {
            _stamp = -1;
        }

        public static void WarnOnce(string key, string message)
        {
            if (string.IsNullOrEmpty(key) || !Warned.Add(key)) return;
            if (_log != null) _log(message);
        }

        public static bool TrySpawnEffect(string name, float x, float y, float angle, float scale, int owner)
        {
            if (string.IsNullOrEmpty(_root) || string.IsNullOrEmpty(name)) return false;
            RefreshIfChanged();
            Sheet sheet;
            if (!Sheets.TryGetValue(name, out sheet)) return false;
            if (sheet.Cells.Count == 0) return false;
            if (Active.Count >= 128) Active.RemoveAt(0);
            Active.Add(new Vfx { SheetName = name, Loc = new Vector2(x, y), Angle = angle, Scale = scale <= 0f ? 1f : scale, Owner = owner });
            return true;
        }

        private static void RefreshIfChanged()
        {
            if (string.IsNullOrEmpty(_root)) return;
            var assetsPath = Path.Combine(_root, "spell_assets.json");
            var listPath = Path.Combine(_root, "rules", "texturelist.json");
            long stamp = 0;
            if (File.Exists(assetsPath)) stamp = unchecked(stamp * 31 + File.GetLastWriteTimeUtc(assetsPath).Ticks);
            if (File.Exists(listPath)) stamp = unchecked(stamp * 31 + File.GetLastWriteTimeUtc(listPath).Ticks);
            if (stamp == _stamp) return;
            try
            {
                var textures = new Dictionary<string, string>();
                if (File.Exists(listPath))
                {
                    var text = File.ReadAllText(listPath);
                    if (!string.IsNullOrWhiteSpace(text))
                    {
                        var root = MiniJson.AsObject(MiniJson.Parse(text));
                        var map = MiniJson.AsObject(MiniJson.Field(root, "textures"));
                        if (map != null)
                        {
                            foreach (var pair in map)
                            {
                                var obj = MiniJson.AsObject(pair.Value);
                                var file = obj == null ? "" : MiniJson.Str(MiniJson.Field(obj, "file"));
                                textures[pair.Key] = file;
                            }
                        }
                    }
                }
                var sheets = new Dictionary<string, Sheet>();
                if (File.Exists(assetsPath))
                {
                    var text = File.ReadAllText(assetsPath);
                    if (!string.IsNullOrWhiteSpace(text))
                    {
                        var root = MiniJson.AsObject(MiniJson.Parse(text));
                        int version = (int)MiniJson.Num(MiniJson.Field(root, "schema_version"), 1);
                        if (version > 1) throw new Exception("spell_assets.json schema version " + version + " is newer than supported");
                        var map = MiniJson.AsObject(MiniJson.Field(root, "sheets"));
                        if (map != null)
                        {
                            foreach (var pair in map)
                            {
                                var obj = MiniJson.AsObject(pair.Value);
                                if (obj == null) continue;
                                var sheet = new Sheet
                                {
                                    Texture = MiniJson.Str(MiniJson.Field(obj, "texture")),
                                    Fps = (float)MiniJson.Num(MiniJson.Field(obj, "fps"), 12.0),
                                    Looping = MiniJson.Field(obj, "looping") is bool b && b,
                                };
                                var cells = MiniJson.AsArray(MiniJson.Field(obj, "cells"));
                                if (cells != null)
                                {
                                    foreach (var cellValue in cells)
                                    {
                                        var cellObj = MiniJson.AsObject(cellValue);
                                        if (cellObj == null) continue;
                                        sheet.Cells.Add(new SheetCell
                                        {
                                            Name = MiniJson.Str(MiniJson.Field(cellObj, "name")),
                                            X = (int)MiniJson.Num(MiniJson.Field(cellObj, "x"), 0),
                                            Y = (int)MiniJson.Num(MiniJson.Field(cellObj, "y"), 0),
                                            Width = (int)MiniJson.Num(MiniJson.Field(cellObj, "width"), 0),
                                            Height = (int)MiniJson.Num(MiniJson.Field(cellObj, "height"), 0),
                                            OriginX = (float)MiniJson.Num(MiniJson.Field(cellObj, "origin_x"), 0),
                                            OriginY = (float)MiniJson.Num(MiniJson.Field(cellObj, "origin_y"), 0),
                                        });
                                    }
                                }
                                sheets[pair.Key] = sheet;
                            }
                        }
                    }
                }
                Textures.Clear();
                foreach (var pair in textures) Textures[pair.Key] = pair.Value;
                Sheets.Clear();
                foreach (var pair in sheets) Sheets[pair.Key] = pair.Value;
                Active.Clear();
                Warned.Clear();
                _stamp = stamp;
            }
            catch (Exception ex)
            {
                _stamp = stamp;
                if (_log != null) _log("[SpellAssets] Failed to parse asset sidecars, keeping previous data: " + ex.Message);
            }
        }

        private static Texture2D TextureFor(Sheet sheet)
        {
            if (sheet == null || string.IsNullOrEmpty(sheet.Texture)) return null;
            string file;
            if (!Textures.TryGetValue(sheet.Texture, out file) || string.IsNullOrEmpty(file)) file = sheet.Texture;
            var path = Path.Combine(_root, "textures", file + ".png");
            if (!File.Exists(path))
            {
                path = Path.Combine(_root, "textures", sheet.Texture + ".png");
                if (!File.Exists(path))
                {
                    WarnOnce("tex:" + sheet.Texture, "[SpellAssets] Missing texture PNG for '" + sheet.Texture + "'");
                    return null;
                }
            }
            try
            {
                long mtime = File.GetLastWriteTimeUtc(path).Ticks;
                CachedTexture cached;
                if (TextureCache.TryGetValue(path, out cached) && cached.Mtime == mtime) return cached.Texture;
                var tex = TextureOverridePatch.LoadTextureFromPng(path, "[SpellAssets]");
                if (tex == null) return null;
                TextureCache[path] = new CachedTexture { Mtime = mtime, Texture = tex };
                return tex;
            }
            catch (Exception ex)
            {
                WarnOnce("texerr:" + path, "[SpellAssets] Failed to load '" + path + "': " + ex.Message);
                return null;
            }
        }

        [HarmonyPatch(typeof(ParticleManager), "Draw")]
        [HarmonyPostfix]
        private static void DrawPostfix(int type)
        {
            if (type != 5 || Active.Count == 0 || SpriteTools.sprite == null) return;
            RefreshIfChanged();
            var snapshot = Active.ToArray();
            foreach (var vfx in snapshot)
            {
                try
                {
                    Sheet sheet;
                    if (!Sheets.TryGetValue(vfx.SheetName, out sheet) || sheet.Cells.Count == 0) continue;
                    var tex = TextureFor(sheet);
                    if (tex == null) continue;
                    int frame = sheet.Looping ? (int)(vfx.Age * sheet.Fps) % sheet.Cells.Count : (int)(vfx.Age * sheet.Fps);
                    if (frame >= sheet.Cells.Count) continue;
                    var cell = sheet.Cells[frame];
                    var screen = ScrollManager.GetScreenLoc(vfx.Loc, 0);
                    var scale = vfx.Scale * ScrollManager.cannedDepth[0];
                    SpriteTools.sprite.Draw(
                        tex,
                        screen,
                        new Rectangle?(new Rectangle(cell.X, cell.Y, cell.Width, cell.Height)),
                        Color.White,
                        vfx.Angle * (float)Math.PI / 180f,
                        new Vector2(cell.OriginX, cell.OriginY),
                        scale,
                        SpriteEffects.None,
                        0f
                    );
                }
                catch { }
            }
        }

        [HarmonyPatch(typeof(Game1), "Update", typeof(GameTime))]
        [HarmonyPostfix]
        private static void UpdatePostfix()
        {
            if (Active.Count == 0) return;
            RefreshIfChanged();
            float dt = Game1.frameTime;
            for (int i = Active.Count - 1; i >= 0; i--)
            {
                var vfx = Active[i];
                vfx.Age += dt;
                Sheet sheet;
                if (!Sheets.TryGetValue(vfx.SheetName, out sheet) || sheet.Cells.Count == 0)
                {
                    Active.RemoveAt(i);
                    continue;
                }
                if (!sheet.Looping && vfx.Age * sheet.Fps >= sheet.Cells.Count) Active.RemoveAt(i);
            }
        }
    }
}
