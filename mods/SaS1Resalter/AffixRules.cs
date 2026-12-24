using System;
using System.Collections.Generic;

namespace SaS1Resalter
{
    internal sealed class AffixSource
    {
        public string Group = "item";
        public string Origin = "";
        public readonly List<AffixRow> Rows = new List<AffixRow>();
    }

    /// <summary>
    /// Pure affix evaluator shared with the vector runner. Values are evaluated with ValueExpr
    /// against the supplied keyword context. Duplicate eids combine per source group: additive
    /// groups sum their values, groups marked multiplicative multiply (1 + value) and combine
    /// multiplicatively with the running total.
    /// </summary>
    internal static class AffixRules
    {
        public const string GroupItem = "item";
        public const string GroupSkill = "skill";
        public const string GroupChar = "char";
        public const string GroupBuff = "buff";

        public static double EvaluateValue(
            string expression,
            IDictionary<string, double> context,
            Action<string> warn
        )
        {
            if (string.IsNullOrWhiteSpace(expression)) return 0.0;
            try
            {
                return ValueExpr.EvaluateText(expression, context);
            }
            catch (Exception ex)
            {
                if (warn != null) warn("[Affix] expression '" + expression + "': " + ex.Message);
                return 0.0;
            }
        }

        public static Dictionary<string, double> Stack(
            IEnumerable<AffixSource> sources,
            IDictionary<string, double> context,
            IDictionary<string, bool> multiplicativeGroups,
            Action<string> warn
        )
        {
            var perGroup = new Dictionary<string, Dictionary<string, double>>(StringComparer.Ordinal);
            var groupOrder = new List<string>();
            if (sources != null)
            {
                foreach (var source in sources)
                {
                    if (source == null || source.Rows == null) continue;
                    string group = source.Group ?? GroupItem;
                    foreach (var row in source.Rows)
                    {
                        if (row == null) continue;
                        string eid = (row.Eid ?? "").Trim().ToUpperInvariant();
                        if (eid.Length == 0 || eid == "NONE") continue;
                        double value = EvaluateValue(row.Value, context, warn);
                        if (value == 0.0) continue;
                        Dictionary<string, double> groupTotals;
                        if (!perGroup.TryGetValue(group, out groupTotals))
                        {
                            groupTotals = new Dictionary<string, double>(StringComparer.Ordinal);
                            perGroup[group] = groupTotals;
                            groupOrder.Add(group);
                        }
                        double current;
                        groupTotals.TryGetValue(eid, out current);
                        bool multiplicative =
                            multiplicativeGroups != null
                            && multiplicativeGroups.ContainsKey(group)
                            && multiplicativeGroups[group];
                        groupTotals[eid] = multiplicative
                            ? (1.0 + current) * (1.0 + value) - 1.0
                            : current + value;
                    }
                }
            }

            var totals = new Dictionary<string, double>(StringComparer.Ordinal);
            foreach (var pair in perGroup)
            {
                bool multiplicative =
                    multiplicativeGroups != null
                    && multiplicativeGroups.ContainsKey(pair.Key)
                    && multiplicativeGroups[pair.Key];
                foreach (var entry in pair.Value)
                {
                    double current;
                    totals.TryGetValue(entry.Key, out current);
                    totals[entry.Key] = multiplicative
                        ? (1.0 + current) * (1.0 + entry.Value) - 1.0
                        : current + entry.Value;
                }
            }
            return totals;
        }

        public static double Get(IDictionary<string, double> totals, string eid)
        {
            if (totals == null || string.IsNullOrEmpty(eid)) return 0.0;
            double value;
            return totals.TryGetValue(eid, out value) ? value : 0.0;
        }

        public static double Additive(IDictionary<string, double> totals, params string[] eids)
        {
            double sum = 0.0;
            if (eids == null) return sum;
            foreach (var eid in eids) sum += Get(totals, eid);
            return sum;
        }

        public static Dictionary<string, double> DefaultContext()
        {
            var context = new Dictionary<string, double>(StringComparer.Ordinal);
            foreach (var keyword in ValueExpr.KnownKeywords)
            {
                if (!context.ContainsKey(keyword)) context[keyword] = 0.0;
            }
            return context;
        }
    }
}
