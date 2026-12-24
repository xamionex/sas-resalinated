using System;
using System.Collections.Generic;
using System.IO;

namespace SaS1Resalter
{
    /// <summary>
    /// Loads spell_defs.json and spell_scripts.json from the loader config folder and caches them by
    /// file timestamp. Invalid files are logged and the previous valid data is kept. Keep this file
    /// identical in both loaders apart from the namespace.
    /// </summary>
    public static class SpellScriptLibrary
    {
        private static string _root;
        private static Action<string> _log;
        private static long _stamp = -1;
        private static Dictionary<string, string> _bindings = new Dictionary<string, string>();
        private static Dictionary<string, SpellScriptDef> _scripts = new Dictionary<string, SpellScriptDef>();
        private static Dictionary<string, GraphScriptDef> _graphScripts = new Dictionary<string, GraphScriptDef>();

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

        public static SpellScriptDef GetScript(string lootName)
        {
            if (string.IsNullOrEmpty(_root) || string.IsNullOrEmpty(lootName)) return null;
            RefreshIfChanged();
            string scriptId;
            if (!_bindings.TryGetValue(lootName, out scriptId)) return null;
            SpellScriptDef script;
            if (_scripts.TryGetValue(scriptId, out script)) return script;
            if (_graphScripts.ContainsKey(scriptId)) return null;
            if (_log != null)
                _log("[SpellScript] spell '" + lootName + "' references missing script '" + scriptId + "'");
            return null;
        }

        public static GraphScriptDef GetGraphScript(string lootName)
        {
            if (string.IsNullOrEmpty(_root) || string.IsNullOrEmpty(lootName)) return null;
            RefreshIfChanged();
            string scriptId;
            if (!_bindings.TryGetValue(lootName, out scriptId)) return null;
            GraphScriptDef script;
            if (_graphScripts.TryGetValue(scriptId, out script)) return script;
            if (_scripts.ContainsKey(scriptId)) return null;
            if (_log != null)
                _log("[SpellScript] spell '" + lootName + "' references missing script '" + scriptId + "'");
            return null;
        }

        public static GraphScriptDef GetGraphById(string scriptId)
        {
            if (string.IsNullOrEmpty(_root) || string.IsNullOrEmpty(scriptId)) return null;
            RefreshIfChanged();
            GraphScriptDef script;
            return _graphScripts.TryGetValue(scriptId, out script) ? script : null;
        }

        public static bool HasBinding(string lootName)
        {
            if (string.IsNullOrEmpty(_root) || string.IsNullOrEmpty(lootName)) return false;
            RefreshIfChanged();
            return _bindings.ContainsKey(lootName);
        }

        private static void RefreshIfChanged()
        {
            var defPath = Path.Combine(_root, "spell_defs.json");
            var scriptsPath = Path.Combine(_root, "spell_scripts.json");
            long stamp = 0;
            if (File.Exists(defPath)) stamp = unchecked(stamp * 31 + File.GetLastWriteTimeUtc(defPath).Ticks);
            if (File.Exists(scriptsPath)) stamp = unchecked(stamp * 31 + File.GetLastWriteTimeUtc(scriptsPath).Ticks);
            if (stamp == _stamp) return;
            _stamp = stamp;
            try
            {
                var bindings = new Dictionary<string, string>();
                var scripts = new Dictionary<string, SpellScriptDef>();
                var graphScripts = new Dictionary<string, GraphScriptDef>();
                if (File.Exists(defPath))
                {
                    var defsText = File.ReadAllText(defPath);
                    if (!string.IsNullOrWhiteSpace(defsText))
                        bindings = ScriptLoader.ParseSpellBindings(defsText);
                }
                if (File.Exists(scriptsPath))
                {
                    var scriptsText = File.ReadAllText(scriptsPath);
                    if (!string.IsNullOrWhiteSpace(scriptsText))
                    {
                        var root = MiniJson.AsObject(MiniJson.Parse(scriptsText));
                        int version = (int)MiniJson.Num(MiniJson.Field(root, "schema_version"), 1);
                        if (version >= 2)
                            graphScripts = GraphLoader.ParseScripts(scriptsText);
                        else
                            scripts = ScriptLoader.ParseScripts(scriptsText);
                    }
                }
                _bindings = bindings;
                _scripts = scripts;
                _graphScripts = graphScripts;
                if (_log != null && (bindings.Count > 0 || scripts.Count > 0 || graphScripts.Count > 0))
                    _log("[SpellScript] Loaded " + bindings.Count + " spell binding(s), " + scripts.Count + " legacy script(s), " + graphScripts.Count + " graph script(s).");
            }
            catch (Exception ex)
            {
                if (_log != null)
                    _log("[SpellScript] Failed to parse spell sidecars, keeping previous data: " + ex.Message);
            }
        }
    }
}
