using System;
using System.Collections.Generic;
using System.IO;

namespace SaS2Resalter.ScriptVectors
{
    /// <summary>
    /// Runs the shared script language vectors against the loader GraphVm. The same JSON file is
    /// verified by the Rust dry-run simulator in sas-resalinated tests/script_vectors.rs.
    /// Usage: dotnet run --project mods/tests/Scripts -- [path/to/script_vectors.json]
    /// </summary>
    internal static class Program
    {
        private static int Main(string[] args)
        {
            if (args.Length < 1)
            {
                Console.Error.WriteLine("usage: ScriptVectors <script_vectors.json>");
                return 2;
            }
            var root = MiniJson.AsObject(MiniJson.Parse(File.ReadAllText(args[0])));
            var cases = MiniJson.AsArray(MiniJson.Field(root, "cases"));
            if (cases == null)
            {
                Console.Error.WriteLine("fixture has no cases");
                return 2;
            }
            int failed = 0;
            foreach (var caseValue in cases)
            {
                string name = "case";
                try
                {
                    var caseObj = MiniJson.AsObject(caseValue);
                    name = MiniJson.Str(MiniJson.Field(caseObj, "name"), name);
                    RunCase(caseObj);
                    Console.WriteLine("ok " + name);
                }
                catch (Exception ex)
                {
                    failed++;
                    Console.WriteLine("FAIL " + name + ": " + ex.Message);
                }
            }
            Console.WriteLine((cases.Count - failed) + "/" + cases.Count + " script vector cases passed");
            return failed == 0 ? 0 : 1;
        }

        private static void RunCase(Dictionary<string, object> caseObj)
        {
            string name = MiniJson.Str(MiniJson.Field(caseObj, "name"), "case");
            string eventName = MiniJson.Str(MiniJson.Field(caseObj, "event"), "cast");
            var scriptObj = MiniJson.AsObject(MiniJson.Field(caseObj, "script"));
            if (scriptObj == null) throw new Exception("missing script object");
            var script = GraphLoader.ParseScript(name, scriptObj);
            int maxSteps = (int)MiniJson.Num(MiniJson.Field(caseObj, "max_steps"), 100000);
            int maxDepth = (int)MiniJson.Num(MiniJson.Field(caseObj, "max_depth"), 64);

            var host = new VectorHost();
            string error = null;
            try
            {
                new GraphVm(script, host, maxSteps, maxDepth).RunEvent(eventName);
            }
            catch (ScriptException ex)
            {
                error = ex.Message;
            }

            var expectedError = MiniJson.Field(caseObj, "error_contains") as string;
            if (expectedError != null)
            {
                if (error == null) throw new Exception("expected error containing '" + expectedError + "'");
                if (!error.Contains(expectedError))
                    throw new Exception("error '" + error + "' does not contain '" + expectedError + "'");
                return;
            }
            if (error != null) throw new Exception("unexpected error: " + error);

            var expectedTrace = MiniJson.AsArray(MiniJson.Field(caseObj, "expected_trace")) ?? new List<object>();
            if (expectedTrace.Count != host.Trace.Count)
                throw new Exception("trace length " + host.Trace.Count + " != expected " + expectedTrace.Count);
            for (int i = 0; i < expectedTrace.Count; i++)
            {
                string want = MiniJson.Str(expectedTrace[i]);
                if (host.Trace[i] != want)
                    throw new Exception("trace[" + i + "] = '" + host.Trace[i] + "', expected '" + want + "'");
            }

            var expectedActions = MiniJson.AsArray(MiniJson.Field(caseObj, "expected_actions")) ?? new List<object>();
            if (expectedActions.Count != host.Actions.Count)
                throw new Exception("action count " + host.Actions.Count + " != expected " + expectedActions.Count);
            for (int i = 0; i < expectedActions.Count; i++)
            {
                var want = MiniJson.AsObject(expectedActions[i]);
                string wantName = MiniJson.Str(MiniJson.Field(want, "name"));
                if (host.Actions[i].Name != wantName)
                    throw new Exception("action[" + i + "] name '" + host.Actions[i].Name + "', expected '" + wantName + "'");
                var wantArgs = MiniJson.AsArray(MiniJson.Field(want, "args")) ?? new List<object>();
                var gotArgs = host.Actions[i].Args;
                if (wantArgs.Count != gotArgs.Length)
                    throw new Exception("action '" + wantName + "' arg count " + gotArgs.Length + " != expected " + wantArgs.Count);
                for (int j = 0; j < wantArgs.Count; j++)
                {
                    if (!ValMatches(gotArgs[j], wantArgs[j]))
                    {
                        throw new Exception("action '" + wantName + "' arg " + j + " = " + gotArgs[j].Display() + ", expected " + wantArgs[j]);
                    }
                }
            }
        }

        private static bool ValMatches(Val actual, object expected)
        {
            if (expected is double number)
                return actual.Kind == ValKind.Number && actual.NumberValue == number;
            if (expected is bool flag)
                return actual.Kind == ValKind.Bool && actual.BoolValue == flag;
            if (expected is string text)
                return actual.Kind == ValKind.Str && actual.StrValue == text;
            if (expected is List<object> list)
            {
                if (actual.Kind != ValKind.List || actual.Items == null || actual.Items.Count != list.Count)
                    return false;
                for (int i = 0; i < list.Count; i++)
                    if (!ValMatches(actual.Items[i], list[i])) return false;
                return true;
            }
            return false;
        }

        private sealed class RecordedAction
        {
            public string Name;
            public Val[] Args;
        }

        private sealed class VectorHost : IScriptHost
        {
            public readonly List<string> Trace = new List<string>();
            public readonly List<RecordedAction> Actions = new List<RecordedAction>();
            private double _time;
            private const double X = 0.0;
            private const double Y = 0.0;
            private ulong _rng = 0x9E3779B97F4A7C15UL;

            public void Log(string message)
            {
                Trace.Add(message);
            }

            public void Wait(double seconds)
            {
                double clamped = Math.Max(0.0, seconds);
                _time += clamped;
                Actions.Add(new RecordedAction
                {
                    Name = "wait",
                    Args = new[] { Val.Number(clamped) }
                });
            }

            public double NextRandom()
            {
                unchecked
                {
                    _rng = _rng * 6364136223846793005UL + 1442695040888963407UL;
                }
                return (double)(_rng >> 11) / (double)(1UL << 53);
            }

            public Val CallGame(string name, Val[] args)
            {
                switch (name)
                {
                    case "self_x":
                    case "cast_x":
                        return Val.Number(X);
                    case "self_y":
                        return Val.Number(Y);
                    case "cast_y":
                        return Val.Number(Y - 40.0);
                    case "self_hp":
                        return Val.Number(100.0);
                    case "self_mp":
                    case "self_sp":
                        return Val.Number(50.0);
                    case "self_facing":
                        return Val.Number(1.0);
                    case "aim_angle":
                        return Val.Number(0.0);
                    case "time":
                        return Val.Number(_time);
                    case "hit_target":
                        return Val.Number(-1.0);
                    case "enemy_list":
                        return Val.List(new List<Val> { Val.Number(1.0), Val.Number(2.0) });
                    case "enemy_alive":
                        return Val.Bool(EnemyId(args) == 1 || EnemyId(args) == 2);
                    case "enemy_x":
                        return Val.Number(EnemyId(args) == 1 ? 100.0 : -60.0);
                    case "enemy_y":
                        return Val.Number(EnemyId(args) == 1 ? 0.0 : 20.0);
                    case "enemy_hp":
                        return Val.Number(EnemyId(args) == 1 ? 100.0 : 50.0);
                    case "enemy_distance":
                        {
                            int id = EnemyId(args);
                            double ex = id == 1 ? 100.0 : -60.0;
                            double ey = id == 1 ? 0.0 : 20.0;
                            return Val.Number(Math.Sqrt((ex - X) * (ex - X) + (ey - Y) * (ey - Y)));
                        }
                    case "spawn_projectile":
                    case "spawn_effect":
                    case "damage_area":
                    case "damage_enemy":
                    case "heal":
                    case "apply_buff":
                    case "teleport":
                    case "dash":
                    case "set_cooldown":
                    case "cancel_spell":
                    case "play_sound":
                        Actions.Add(new RecordedAction { Name = name, Args = args });
                        return Val.Bool(true);
                }
                if (name.StartsWith("enemy_", StringComparison.Ordinal))
                    throw new ScriptException("unknown enemy id " + EnemyId(args));
                throw new ScriptException("unknown query '" + name + "'");
            }

            private static int EnemyId(Val[] args)
            {
                if (args == null || args.Length < 1) throw new ScriptException("missing enemy id");
                return (int)args[0].AsNumber();
            }
        }
    }
}
