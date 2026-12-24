using System;
using System.Collections.Generic;
using System.IO;
using LootEdit;
using LootEdit.loot;
using ProjectTower.character;
using ProjectTower.player;
using SkillTreeEdit.skilltree;

namespace SaS1Resalter
{
    /// <summary>
    /// Runtime affix collector for rules/charactersheet.json charAffixes, item_ext.json item
    /// affixes and skilltree_ext.json per-rank skill affixes. Sources are cached per character
    /// by equipment and skill unlock state, and evaluated totals are cached by dynamic context
    /// values so per-frame hooks do not rebuild rows, parse expressions or touch the filesystem
    /// when nothing changes.
    /// </summary>
    internal static class AffixLibrary
    {
        private static readonly object Gate = new object();
        private static string _root;
        private static Action<string> _log;
        private static Dictionary<string, List<AffixRow>> _itemAffixes =
            new Dictionary<string, List<AffixRow>>(StringComparer.OrdinalIgnoreCase);
        private static bool _hasItemAffixes;
        private static long _itemExtStamp = -1;
        private static int _lastStampCheck = -10000;
        private static int _generation;
        private static volatile bool _hasAnyDataCached;
        private static int _lastDataCheck = -10000;

        private sealed class CachedState
        {
            public int SourceSignature;
            public int SourceGeneration;
            public bool HasRows;
            public List<AffixRow> ItemRows = new List<AffixRow>();
            public List<AffixRow> SkillRows = new List<AffixRow>();
            public List<AffixRow> CharRows = new List<AffixRow>();
            public Dictionary<string, string> Properties = new Dictionary<string, string>(StringComparer.Ordinal);
            public int TotalsSignature;
            public int TotalsGeneration = -1;
            public Dictionary<string, double> Totals;
        }

        private static readonly Dictionary<int, CachedState> Cache = new Dictionary<int, CachedState>();
        private static readonly Dictionary<string, double> Empty = new Dictionary<string, double>();

        public static void Configure(string root, Action<string> log)
        {
            _root = root;
            _log = log;
            Invalidate();
        }

        public static void Invalidate()
        {
            lock (Gate)
            {
                _generation++;
                _itemExtStamp = -1;
                _lastStampCheck = -10000;
                _lastDataCheck = -10000;
                _hasAnyDataCached = false;
                Cache.Clear();
            }
        }

        /// <summary>
        /// Cheap source presence check with a short throttle. When no item, skill or character
        /// sheet affix rows exist, every affix hook returns the shared empty table without doing
        /// any per-character work.
        /// </summary>
        public static bool MayHaveAffixes()
        {
            int now = Environment.TickCount;
            if (unchecked(now - _lastDataCheck) < 500) return _hasAnyDataCached;
            RefreshItemAffixes();
            bool items;
            lock (Gate)
            {
                items = _hasItemAffixes;
            }
            bool any =
                items
                || SkillTreeExtLibrary.HasAnyAffixes
                || RulesLibrary.CharacterSheet.HasNonNoneAffix("charAffixes");
            _hasAnyDataCached = any;
            _lastDataCheck = now;
            return any;
        }

        public static Dictionary<string, double> Totals(Character c)
        {
            if (c == null || c.playerIdx < 0 || c.stats == null) return Empty;
            if (!MayHaveAffixes()) return Empty;
            var player = c.GetPlayer();
            if (player == null || player.stats == null) return Empty;

            int sourceSignature = ComputeSourceSignature(c, player);
            CachedState state;
            bool rebuild = false;
            lock (Gate)
            {
                if (!Cache.TryGetValue(c.ID, out state) || state == null)
                {
                    if (Cache.Count > 256) Cache.Clear();
                    state = new CachedState();
                    Cache[c.ID] = state;
                    rebuild = true;
                }
                else if (state.SourceGeneration != _generation || state.SourceSignature != sourceSignature)
                {
                    rebuild = true;
                }
            }
            if (rebuild)
            {
                var itemRows = GatherItemAffixes(c);
                var skillRows = GatherSkillAffixes(player);
                var charRows = GatherCharAffixes();
                var properties = new Dictionary<string, string>(StringComparer.Ordinal);
                CollectProperties(properties, itemRows);
                CollectProperties(properties, skillRows);
                CollectProperties(properties, charRows);
                bool hasRows =
                    HasMeaningfulRows(itemRows)
                    || HasMeaningfulRows(skillRows)
                    || HasMeaningfulRows(charRows);
                lock (Gate)
                {
                    state.ItemRows = itemRows;
                    state.SkillRows = skillRows;
                    state.CharRows = charRows;
                    state.Properties = properties;
                    state.HasRows = hasRows;
                    state.SourceSignature = sourceSignature;
                    state.SourceGeneration = _generation;
                    state.Totals = null;
                    state.TotalsGeneration = -1;
                }
            }
            if (!state.HasRows) return Empty;

            var context = BuildContext(c, player);
            int contextSignature = ComputeContextSignature(context);
            lock (Gate)
            {
                if (
                    state.Totals != null
                    && state.TotalsGeneration == _generation
                    && state.TotalsSignature == contextSignature
                )
                    return state.Totals;
            }

            var sources = new List<AffixSource>();
            if (state.ItemRows.Count > 0)
            {
                var source = new AffixSource { Group = AffixRules.GroupItem, Origin = "item" };
                source.Rows.AddRange(state.ItemRows);
                sources.Add(source);
            }
            if (state.SkillRows.Count > 0)
            {
                var source = new AffixSource { Group = AffixRules.GroupSkill, Origin = "skill" };
                source.Rows.AddRange(state.SkillRows);
                sources.Add(source);
            }
            if (state.CharRows.Count > 0)
            {
                var source = new AffixSource { Group = AffixRules.GroupChar, Origin = "char" };
                source.Rows.AddRange(state.CharRows);
                sources.Add(source);
            }
            var sheet = RulesLibrary.CharacterSheet;
            var multiplicative = new Dictionary<string, bool>(StringComparer.Ordinal)
            {
                { AffixRules.GroupSkill, sheet.Bool("scalingRules", "SkillAffixBonusesAreMultiplicative", true) },
                { AffixRules.GroupChar, sheet.Bool("scalingRules", "CharAffixBonusesAreMultiplicative", false) },
                { AffixRules.GroupBuff, sheet.Bool("scalingRules", "BuffAffixBonusesAreMultiplicative", false) },
            };
            var totals = AffixRules.Stack(sources, context, multiplicative, _log);
            lock (Gate)
            {
                state.Totals = totals;
                state.TotalsSignature = contextSignature;
                state.TotalsGeneration = _generation;
            }
            return totals;
        }

        private static bool HasMeaningfulRows(List<AffixRow> rows)
        {
            if (rows == null) return false;
            foreach (var row in rows)
            {
                if (row == null) continue;
                string eid = (row.Eid ?? "").Trim();
                if (eid.Length > 0 && !string.Equals(eid, "NONE", StringComparison.OrdinalIgnoreCase))
                    return true;
            }
            return false;
        }

        private static void CollectProperties(Dictionary<string, string> map, List<AffixRow> rows)
        {
            foreach (var row in rows)
            {
                if (row == null || string.IsNullOrEmpty(row.Eid)) continue;
                string property = row.Property;
                if (string.IsNullOrWhiteSpace(property) || property == "0") continue;
                string key = row.Eid.Trim().ToUpperInvariant();
                if (string.Equals(key, "NONE", StringComparison.Ordinal)) continue;
                if (!map.ContainsKey(key)) map[key] = property;
            }
        }

        public static string Property(Character c, string eid)
        {
            if (c == null || string.IsNullOrEmpty(eid) || c.playerIdx < 0) return null;
            if (!MayHaveAffixes()) return null;
            Totals(c);
            lock (Gate)
            {
                CachedState cached;
                if (!Cache.TryGetValue(c.ID, out cached) || cached == null || cached.Properties == null)
                    return null;
                string property;
                return cached.Properties.TryGetValue(eid.Trim().ToUpperInvariant(), out property)
                    ? property
                    : null;
            }
        }

        public static string ItemProperty(string itemName, string eid)
        {
            if (string.IsNullOrEmpty(itemName) || string.IsNullOrEmpty(eid)) return null;
            RefreshItemAffixes();
            List<AffixRow> rows;
            lock (Gate)
            {
                if (!_itemAffixes.TryGetValue(itemName, out rows) || rows == null) return null;
            }
            foreach (var row in rows)
            {
                if (row == null) continue;
                if (
                    string.Equals(row.Eid, eid, StringComparison.OrdinalIgnoreCase)
                    && !string.IsNullOrWhiteSpace(row.Property)
                    && row.Property != "0"
                )
                    return row.Property;
            }
            return null;
        }

        public static Dictionary<string, double> ItemTotals(string itemName, Character c)
        {
            if (string.IsNullOrEmpty(itemName)) return Empty;
            RefreshItemAffixes();
            List<AffixRow> rows;
            lock (Gate)
            {
                if (!_itemAffixes.TryGetValue(itemName, out rows) || rows == null || rows.Count == 0)
                    return Empty;
            }
            var player = c != null ? c.GetPlayer() : null;
            var context = BuildContext(c, player);
            var source = new AffixSource { Group = AffixRules.GroupItem, Origin = itemName };
            source.Rows.AddRange(rows);
            var multiplicative = new Dictionary<string, bool>(StringComparer.Ordinal);
            return AffixRules.Stack(new[] { source }, context, multiplicative, _log);
        }

        public static List<AffixRow> ItemRows(string itemName)
        {
            var result = new List<AffixRow>();
            if (string.IsNullOrEmpty(itemName)) return result;
            RefreshItemAffixes();
            lock (Gate)
            {
                List<AffixRow> rows;
                if (_itemAffixes.TryGetValue(itemName, out rows) && rows != null)
                    result.AddRange(rows);
            }
            return result;
        }

        public static Dictionary<string, double> ContextFor(Character c)
        {
            var player = c != null ? c.GetPlayer() : null;
            return BuildContext(c, player);
        }

        private static int ComputeSourceSignature(Character c, Player player)
        {
            unchecked
            {
                int hash = 17;
                hash = hash * 31 + _generation;
                hash = hash * 31 + SkillTreeExtLibrary.Revision;
                if (player != null && player.stats != null)
                {
                    hash = hash * 31 + player.stats.level;
                    var unlocks = player.stats.treeUnlocks;
                    if (unlocks != null)
                    {
                        for (int i = 0; i < unlocks.Length; i++) hash = hash * 31 + unlocks[i];
                    }
                    var classUnlocks = player.stats.classUnlocks;
                    if (classUnlocks != null)
                    {
                        for (int i = 0; i < classUnlocks.Length; i++) hash = hash * 31 + classUnlocks[i];
                    }
                }
                var equipment = c.equipment;
                if (equipment != null)
                {
                    hash = hash * 31 + (equipment.active ? 1 : 0);
                    hash = hash * 31 + equipment.loadoutIdx;
                    hash = HashSlot(hash, equipment.helm);
                    hash = HashSlot(hash, equipment.armor);
                    hash = HashSlot(hash, equipment.gloves);
                    hash = HashSlot(hash, equipment.boots);
                    if (equipment.loadout != null && equipment.loadout.GetLength(0) > 0 && equipment.loadout.GetLength(1) > 0)
                    {
                        int loadout = equipment.loadoutIdx;
                        if (loadout >= 0 && loadout < equipment.loadout.GetLength(0))
                        {
                            for (int slot = 0; slot < equipment.loadout.GetLength(1); slot++)
                                hash = HashSlot(hash, equipment.loadout[loadout, slot]);
                        }
                    }
                    if (equipment.ring != null)
                    {
                        foreach (var slot in equipment.ring) hash = HashSlot(hash, slot);
                    }
                }
                return hash;
            }
        }

        private static int HashSlot(int hash, CharEquipment.EquippedLoot slot)
        {
            unchecked
            {
                hash = hash * 31 + slot.category;
                hash = hash * 31 + slot.catalogIdx;
                hash = hash * 31 + slot.invIdx;
                return hash;
            }
        }

        private static int ComputeContextSignature(Dictionary<string, double> context)
        {
            unchecked
            {
                int hash = 17;
                foreach (var pair in context)
                {
                    hash = hash * 31 + pair.Key.GetHashCode();
                    hash = hash * 31 + pair.Value.GetHashCode();
                }
                return hash;
            }
        }

        private static Dictionary<string, double> BuildContext(Character c, Player player)
        {
            var context = AffixRules.DefaultContext();
            if (player == null || player.stats == null) return context;
            var stats = player.stats;
            context["lvl"] = stats.level;
            int[] indices = { 0, 1, 2, 3, 4, 5, 6, 7 };
            string[] names = { "str", "end", "dex", "will", "mag", "wis", "vit", "luck" };
            for (int i = 0; i < names.Length; i++)
            {
                int index = indices[i];
                context[names[i]] = index < stats.stat.Length
                    ? stats.GetEquipAdjustedStat(index, null)
                    : 0;
            }
            context["hp"] = c.hp;
            context["xhp"] = RulesAccess.GetHP(stats);
            context["mp"] = c.mp;
            context["sp"] = c.stamina;
            context["xmp"] = RulesAccess.GetMP(stats);
            context["xsp"] = context["stamina"] = RulesAccess.GetSP(stats);
            context["wds"] = c.hpCapDmg;
            context["fat"] = c.spCapDmg;
            context["cpt"] = context["corrupt"] = player.corruption;
            context["eqp"] = RulesAccess.GetWeightPerc(c, null);
            context["nobal"] = c.stats.GetRingFlag(34) ? 1 : 0;
            AddWeaponKeywords(context, c, player);
            context["salt"] = player.salt;
            context["gold"] = player.gold;
            try
            {
                context["scalem"] = stats.GetCappedStat40(4, 40f) / 50.0;
                context["scalew"] = stats.GetCappedStat40(5, 40f) / 50.0;
            }
            catch
            {
            }
            return context;
        }

        /// <summary>Keywords by weapon type, then by the weapon's element flag.</summary>
        private static readonly string[] WeaponKinds =
        {
            "dagger", "sword", "hammer", "axe", "spear", "halberd", "greatsword", "greathammer", "bow", "crossbow",
            "staff", "whip", "greataxe", "poleaxe", "flintlock", "torch", "wand", "greatscissor", "gunblade",
            "whipsword", "longsword", "chainwhip",
        };
        private static readonly string[] WeaponElements = { null, "fire", "light", "poison", null, "holy", "arcane" };

        private static void AddWeaponKeywords(Dictionary<string, double> context, Character c, Player player)
        {
            var equipment = c.equipment;
            if (equipment == null || equipment.loadout == null) return;
            int loadout = equipment.loadoutIdx;
            if (loadout < 0 || loadout >= equipment.loadout.GetLength(0)) return;
            var weapons = LootCatalog.category[0].loot;
            var held = equipment.loadout[loadout, 0];
            var weapon = held.category == 0 && held.catalogIdx > -1 && held.catalogIdx < weapons.Length ? weapons[held.catalogIdx] : null;
            bool gripped = equipment.twoHanded != null && loadout < equipment.twoHanded.Length && equipment.twoHanded[loadout];
            if (gripped && (weapon == null || weapon.type != 8)) context["twohanded"] = 1;
            if (held.catalogIdx < 0) context["fists"] = 1;

            // As in Desalinated, wands, pistols and crossbows count in the off hand and all other weapons in the main hand.
            var off = equipment.loadout[loadout, 1];
            int offIdx = off.catalogIdx - 128;
            if (off.category == 1 && off.catalogIdx > -1) context["shield"] = 1;
            if (off.category == 0 && offIdx > -1 && offIdx < weapons.Length)
            {
                int kind = weapons[offIdx].type;
                if (kind == 16) context["wand"] = 1;
                if (kind == 14) context["pistol"] = context["flintlock"] = 1;
                if (kind == 9) context["crossbow"] = 1;
                if (kind == 14 || kind == 9) context["marksman_class"] = 1;
            }
            if (weapon == null) return;
            if (weapon.type >= 0 && weapon.type < WeaponKinds.Length && weapon.type != 9 && weapon.type != 14 && weapon.type != 16)
                context[WeaponKinds[weapon.type]] = 1;
            switch (weapon.type)
            {
                case 17: context["scissor"] = context["greatweap"] = context["sword_class"] = 1; break;
                case 6: context["greatweap"] = context["sword_class"] = 1; break;
                case 1: case 19: case 20: context["sword_class"] = 1; break;
                case 2: case 3: context["berserk_class"] = 1; break;
                case 7: case 12: context["greatweap"] = context["macefighter_class"] = 1; break;
                case 4: case 5: case 13: context["spear_class"] = 1; break;
                case 11: case 21: context["whip_class"] = 1; break;
            }
            if (weapon.flags >= 0 && weapon.flags < WeaponElements.Length && WeaponElements[weapon.flags] != null)
                context[WeaponElements[weapon.flags]] = 1;
            var owned = held.invIdx > -1 ? player.playerInv.inventory[held.invIdx] : null;
            if (owned != null) context["mainrank"] = owned.upgrade;
        }

        private static List<AffixRow> GatherItemAffixes(Character c)
        {
            var rows = new List<AffixRow>();
            var equipment = c.equipment;
            if (equipment == null || !equipment.active) return rows;
            var names = new List<string>();
            AddSlot(equipment.helm, names);
            AddSlot(equipment.armor, names);
            AddSlot(equipment.gloves, names);
            AddSlot(equipment.boots, names);
            if (equipment.loadout != null && equipment.loadout.GetLength(0) > 0 && equipment.loadout.GetLength(1) > 0)
            {
                int loadout = equipment.loadoutIdx;
                for (int slot = 0; slot < equipment.loadout.GetLength(1); slot++)
                {
                    if (loadout >= 0 && loadout < equipment.loadout.GetLength(0))
                        AddSlot(equipment.loadout[loadout, slot], names);
                }
            }
            if (equipment.ring != null)
            {
                foreach (var slot in equipment.ring) AddSlot(slot, names);
            }
            lock (Gate)
            {
                var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                foreach (var name in names)
                {
                    if (string.IsNullOrEmpty(name) || !seen.Add(name)) continue;
                    List<AffixRow> itemRows;
                    if (_itemAffixes.TryGetValue(name, out itemRows)) rows.AddRange(itemRows);
                }
            }
            return rows;
        }

        private static void AddSlot(
            CharEquipment.EquippedLoot slot,
            List<string> names
        )
        {
            if (slot.catalogIdx < 0) return;
            if (slot.category < 0) return;
            var categories = LootCatalog.category;
            if (categories == null || slot.category >= categories.Length) return;
            var category = categories[slot.category];
            if (category == null || category.loot == null) return;
            if (slot.catalogIdx >= category.loot.Length) return;
            var def = category.loot[slot.catalogIdx];
            if (def != null && !string.IsNullOrEmpty(def.name)) names.Add(def.name);
        }

        private static List<AffixRow> GatherSkillAffixes(Player player)
        {
            var rows = new List<AffixRow>();
            if (player == null || player.stats == null) return rows;
            if (!SkillTreeExtLibrary.HasAnyAffixes) return rows;
            var nodes = SkillTree.nodes;
            var unlocks = player.stats.treeUnlocks;
            var classUnlocks = player.stats.classUnlocks;
            if (nodes == null) return rows;
            int count = nodes.Length;
            if (unlocks != null && unlocks.Length < count) count = unlocks.Length;
            for (int i = 0; i < count; i++)
            {
                int rank = unlocks != null && i < unlocks.Length ? unlocks[i] : 0;
                bool classUnlock =
                    classUnlocks != null
                    && classUnlocks.Length > 0
                    && (classUnlocks[0] == i || (classUnlocks.Length > 1 && classUnlocks[1] == i));
                if (rank <= 0 && !classUnlock) continue;
                var node = nodes[i];
                if (node == null || node.img < 0) continue;
                int effectiveRank = Math.Max(rank, classUnlock ? 1 : 0);
                foreach (var affix in SkillTreeExtLibrary.GetAffixes(node))
                {
                    if (affix.Rank > effectiveRank) continue;
                    rows.Add(new AffixRow
                    {
                        Eid = affix.Eid,
                        Value = affix.Value,
                        Duration = affix.Duration,
                        Property = affix.Property,
                    });
                }
            }
            return rows;
        }

        private static List<AffixRow> GatherCharAffixes()
        {
            var rows = RulesLibrary.CharacterSheet.Affixes("charAffixes");
            rows.RemoveAll(row =>
                row == null
                || string.IsNullOrWhiteSpace(row.Eid)
                || string.Equals(row.Eid.Trim(), "NONE", StringComparison.OrdinalIgnoreCase)
            );
            return rows;
        }

        private static void RefreshItemAffixes()
        {
            if (string.IsNullOrEmpty(_root)) return;
            int now = Environment.TickCount;
            lock (Gate)
            {
                if (unchecked(now - _lastStampCheck) < 500) return;
                _lastStampCheck = now;
            }
            var path = Path.Combine(_root, "item_ext.json");
            long stamp = 0;
            try
            {
                if (File.Exists(path)) stamp = File.GetLastWriteTimeUtc(path).Ticks;
            }
            catch
            {
                return;
            }
            if (stamp == _itemExtStamp) return;
            try
            {
                var parsed = new Dictionary<string, List<AffixRow>>(StringComparer.OrdinalIgnoreCase);
                if (stamp != 0)
                {
                    var text = File.ReadAllText(path);
                    if (!string.IsNullOrWhiteSpace(text))
                    {
                        var root = MiniJson.AsObject(MiniJson.Parse(text));
                        var items = MiniJson.AsObject(MiniJson.Field(root, "items"));
                        if (items != null)
                        {
                            foreach (var pair in items)
                            {
                                var entry = MiniJson.AsObject(pair.Value);
                                if (entry == null) continue;
                                var affixes = MiniJson.AsArray(MiniJson.Field(entry, "affixes"));
                                if (affixes == null) continue;
                                var list = new List<AffixRow>();
                                foreach (var item in affixes)
                                {
                                    var obj = MiniJson.AsObject(item);
                                    if (obj == null) continue;
                                    list.Add(new AffixRow
                                    {
                                        Eid = MiniJson.Str(MiniJson.Field(obj, "eid"), "NONE"),
                                        Value = MiniJson.Str(MiniJson.Field(obj, "value"), "0"),
                                        Duration = MiniJson.Str(MiniJson.Field(obj, "duration"), "0"),
                                        Property = MiniJson.Str(MiniJson.Field(obj, "property"), "0"),
                                    });
                                }
                                if (list.Count > 0) parsed[pair.Key] = list;
                            }
                        }
                    }
                }
                bool hasAny = false;
                foreach (var pair in parsed)
                {
                    if (pair.Value != null && pair.Value.Count > 0)
                    {
                        hasAny = true;
                        break;
                    }
                }
                lock (Gate)
                {
                    _itemAffixes = parsed;
                    _hasItemAffixes = hasAny;
                    _itemExtStamp = stamp;
                    _generation++;
                    _lastDataCheck = -10000;
                    _hasAnyDataCached = false;
                    Cache.Clear();
                }
                if (_log != null && parsed.Count > 0)
                    _log("[Affix] Loaded item affixes for " + parsed.Count + " item(s).");
            }
            catch (Exception ex)
            {
                if (_log != null)
                    _log("[Affix] Failed to parse item_ext.json, keeping previous data: " + ex.Message);
            }
        }
    }
}
