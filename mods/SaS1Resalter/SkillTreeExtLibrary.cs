using System;
using System.Collections.Generic;
using System.IO;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    /// <summary>One per-rank skill affix from skilltree_ext.json.</summary>
    internal sealed class SkillAffixDef
    {
        public int Rank;
        public string Eid;
        public string Value;
        public string Duration;
        public string Property;
    }

    /// <summary>Extras for one skill node, keyed by node name.</summary>
    internal sealed class SkillNodeExtDef
    {
        public int? MaxLevel;
        public readonly List<SkillAffixDef> Affixes = new List<SkillAffixDef>();
    }

    /// <summary>
    /// Loads BepInEx/config/amione.SaS1Resalter/skilltree_ext.json. Invalid files are logged and
    /// the previous valid data is kept. Max level overrides and the extended stat type caps are
    /// applied directly to the loaded SkillNode arrays. Per-rank affixes are parsed and cached for
    /// the affix engine; gameplay application happens in the later affix phase.
    /// </summary>
    internal static class SkillTreeExtLibrary
    {
        public const int SchemaVersion = 1;
        private const int TypeVit = 33;
        private const int TypeLuck = 34;

        private static readonly object Gate = new object();
        private static readonly List<SkillAffixDef> EmptyAffixes = new List<SkillAffixDef>();
        private static string _root;
        private static Action<string> _log;
        private static long _stamp = -1;
        private static Dictionary<string, SkillNodeExtDef> _nodes =
            new Dictionary<string, SkillNodeExtDef>(StringComparer.Ordinal);
        private static volatile bool _hasAnyAffixes;
        private static volatile int _revision;

        public static bool HasAnyAffixes
        {
            get { return _hasAnyAffixes; }
        }

        public static int Revision
        {
            get { return _revision; }
        }

        public static void Configure(string root, Action<string> log)
        {
            _root = root;
            _log = log;
            _stamp = -1;
            RefreshIfChanged();
        }

        public static void Reset()
        {
            _stamp = -1;
            RefreshIfChanged();
        }

        public static void Refresh()
        {
            RefreshIfChanged();
        }

        public static bool TryGet(string key, out SkillNodeExtDef def)
        {
            lock (Gate)
            {
                return _nodes.TryGetValue(key ?? "", out def);
            }
        }

        public static bool TryGetForNode(SkillNode node, out SkillNodeExtDef def)
        {
            lock (Gate)
            {
                return TryFind(_nodes, node, out def);
            }
        }

        public static IReadOnlyList<SkillAffixDef> GetAffixes(SkillNode node)
        {
            SkillNodeExtDef def;
            return TryGetForNode(node, out def)
                ? (IReadOnlyList<SkillAffixDef>)def.Affixes
                : EmptyAffixes;
        }

        private static bool TryFind(
            Dictionary<string, SkillNodeExtDef> nodes,
            SkillNode node,
            out SkillNodeExtDef def
        )
        {
            def = null;
            if (node == null) return false;
            var name = node.name ?? "";
            var specific = name + "@" + node.ID;
            if (nodes.TryGetValue(specific, out def)) return true;
            return nodes.TryGetValue(name, out def);
        }

        public static void ApplyToTree()
        {
            RefreshIfChanged();
            Dictionary<string, SkillNodeExtDef> snapshot;
            lock (Gate)
            {
                snapshot = _nodes;
            }
            ApplyArray(SkillTree.classicNodes, snapshot);
            ApplyArray(SkillTree.enhancedNodes, snapshot);
        }

        private static void ApplyArray(SkillNode[] nodes, Dictionary<string, SkillNodeExtDef> snapshot)
        {
            if (nodes == null) return;
            foreach (var node in nodes)
            {
                if (node == null) continue;
                SkillNodeExtDef def;
                if (TryFind(snapshot, node, out def) && def.MaxLevel.HasValue && def.MaxLevel.Value > 0)
                {
                    node.max = def.MaxLevel.Value;
                    continue;
                }
                if ((node.type == TypeVit || node.type == TypeLuck) && node.max < 5 && node.cost <= 1)
                {
                    node.max = 5;
                }
            }
        }

        private static void RefreshIfChanged()
        {
            if (string.IsNullOrEmpty(_root)) return;
            var path = Path.Combine(_root, "skilltree_ext.json");
            long stamp = 0;
            try
            {
                if (File.Exists(path)) stamp = File.GetLastWriteTimeUtc(path).Ticks;
            }
            catch
            {
                return;
            }
            if (stamp == _stamp) return;
            _stamp = stamp;
            try
            {
                var parsed = new Dictionary<string, SkillNodeExtDef>(StringComparer.Ordinal);
                if (File.Exists(path))
                {
                    var text = File.ReadAllText(path);
                    if (!string.IsNullOrWhiteSpace(text))
                    {
                        var root = MiniJson.AsObject(MiniJson.Parse(text));
                        int version = (int)MiniJson.Num(MiniJson.Field(root, "schema_version"), SchemaVersion);
                        if (version > SchemaVersion)
                            throw new Exception("unsupported schema_version " + version);
                        var nodes = MiniJson.AsObject(MiniJson.Field(root, "nodes"));
                        if (nodes != null)
                        {
                            foreach (var pair in nodes)
                            {
                                var obj = MiniJson.AsObject(pair.Value);
                                if (obj == null) continue;
                                var def = new SkillNodeExtDef();
                                var maxField = MiniJson.Field(obj, "max_level");
                                if (maxField != null)
                                {
                                    int max = (int)MiniJson.Num(maxField, 0);
                                    if (max > 0) def.MaxLevel = max;
                                }
                                var affixes = MiniJson.AsArray(MiniJson.Field(obj, "affixes"));
                                if (affixes != null)
                                {
                                    foreach (var entry in affixes)
                                    {
                                        var affixObj = MiniJson.AsObject(entry);
                                        if (affixObj == null) continue;
                                        var affix = new SkillAffixDef
                                        {
                                            Rank = (int)MiniJson.Num(MiniJson.Field(affixObj, "rank"), 1),
                                            Eid = MiniJson.Str(MiniJson.Field(affixObj, "eid")),
                                            Value = MiniJson.Str(MiniJson.Field(affixObj, "value")),
                                            Duration = MiniJson.Str(MiniJson.Field(affixObj, "duration")),
                                            Property = MiniJson.Str(MiniJson.Field(affixObj, "property")),
                                        };
                                        if (affix.Rank > 0 && !string.IsNullOrWhiteSpace(affix.Eid))
                                            def.Affixes.Add(affix);
                                    }
                                }
                                if (def.MaxLevel.HasValue || def.Affixes.Count > 0) parsed[pair.Key] = def;
                            }
                        }
                    }
                }
                bool hasAffixes = false;
                foreach (var pair in parsed)
                {
                    if (pair.Value != null && pair.Value.Affixes.Count > 0)
                    {
                        hasAffixes = true;
                        break;
                    }
                }
                lock (Gate)
                {
                    _nodes = parsed;
                    _hasAnyAffixes = hasAffixes;
                    _revision++;
                }
                if (_log != null && parsed.Count > 0)
                    _log("[SkillTreeExt] Loaded extensions for " + parsed.Count + " node(s).");
            }
            catch (Exception ex)
            {
                if (_log != null)
                    _log("[SkillTreeExt] Failed to parse skilltree_ext.json, keeping previous data: " + ex.Message);
            }
        }
    }
}
