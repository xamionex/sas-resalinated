using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;

namespace Resalter
{
    public sealed class GraphLinkDef
    {
        public string From;
        public string FromPort;
        public string To;
        public string ToPort;
    }

    public sealed class GraphNodeDef
    {
        public string Id;
        public string Kind = "event_cast";
        public string Function = "";
        public string CallKind = "api";
        public string Variable = "";
        public string OpBinary;
        public string OpUnary;
        public int Branches;
        public Dictionary<string, ScriptExpr> Inputs = new Dictionary<string, ScriptExpr>();

        public int BranchCount => Branches < 1 ? 1 : Branches;
        public bool CallIsFunction => CallKind == "function";
    }

    public sealed class NodeGraphDef
    {
        public Dictionary<string, GraphNodeDef> Nodes = new Dictionary<string, GraphNodeDef>();
        public List<GraphLinkDef> Links = new List<GraphLinkDef>();
        private Dictionary<string, GraphLinkDef> _incoming;
        private Dictionary<string, List<GraphLinkDef>> _outgoing;

        public void BuildIndex()
        {
            _incoming = new Dictionary<string, GraphLinkDef>();
            _outgoing = new Dictionary<string, List<GraphLinkDef>>();
            foreach (var link in Links)
            {
                _incoming[link.To + "\u0001" + link.ToPort] = link;
                string key = link.From + "\u0001" + link.FromPort;
                List<GraphLinkDef> list;
                if (!_outgoing.TryGetValue(key, out list))
                {
                    list = new List<GraphLinkDef>();
                    _outgoing[key] = list;
                }
                list.Add(link);
            }
        }

        public GraphLinkDef Incoming(string node, string port)
        {
            if (_incoming == null) BuildIndex();
            GraphLinkDef link;
            return _incoming.TryGetValue(node + "\u0001" + port, out link) ? link : null;
        }

        public List<GraphLinkDef> Outgoing(string node, string port)
        {
            if (_outgoing == null) BuildIndex();
            List<GraphLinkDef> list;
            if (_outgoing.TryGetValue(node + "\u0001" + port, out list)) return list;
            return _emptyLinks;
        }

        private static readonly List<GraphLinkDef> _emptyLinks = new List<GraphLinkDef>();
    }

    public sealed class GraphFunctionDef
    {
        public string Id = "";
        public string Name = "";
        public List<string> Params = new List<string>();
        public NodeGraphDef Graph = new NodeGraphDef();
    }

    public sealed class GraphScriptDef
    {
        public string Id = "";
        public string Name = "";
        public NodeGraphDef Graph = new NodeGraphDef();
        public Dictionary<string, GraphFunctionDef> Functions = new Dictionary<string, GraphFunctionDef>();

        public GraphFunctionDef FunctionByKey(string key)
        {
            GraphFunctionDef f;
            if (Functions.TryGetValue(key, out f)) return f;
            foreach (var pair in Functions)
                if (pair.Value.Name == key) return pair.Value;
            return null;
        }
    }

    public static class GraphLoader
    {
        public static Dictionary<string, GraphScriptDef> ParseScripts(string json)
        {
            var result = new Dictionary<string, GraphScriptDef>();
            var root = MiniJson.AsObject(MiniJson.Parse(json));
            var scripts = MiniJson.AsObject(MiniJson.Field(root, "scripts"));
            if (scripts == null) return result;
            foreach (var pair in scripts)
            {
                result[pair.Key] = ParseScript(pair.Key, MiniJson.AsObject(pair.Value));
            }
            return result;
        }

        public static GraphScriptDef ParseScript(string id, Dictionary<string, object> obj)
        {
            var script = new GraphScriptDef
            {
                Id = id,
                Name = MiniJson.Str(MiniJson.Field(obj, "name"), id),
                Graph = ParseGraph(MiniJson.AsObject(MiniJson.Field(obj, "graph"))),
            };
            var functions = MiniJson.AsObject(MiniJson.Field(obj, "functions"));
            if (functions != null)
            {
                foreach (var pair in functions)
                {
                    var fobj = MiniJson.AsObject(pair.Value);
                    var func = new GraphFunctionDef
                    {
                        Id = MiniJson.Str(MiniJson.Field(fobj, "id"), pair.Key),
                        Name = MiniJson.Str(MiniJson.Field(fobj, "name"), pair.Key),
                        Graph = ParseGraph(MiniJson.AsObject(MiniJson.Field(fobj, "graph"))),
                    };
                    var paramsList = MiniJson.AsArray(MiniJson.Field(fobj, "params"));
                    if (paramsList != null)
                        foreach (var p in paramsList) func.Params.Add(MiniJson.Str(p));
                    script.Functions[pair.Key] = func;
                }
            }
            return script;
        }

        public static NodeGraphDef ParseGraph(Dictionary<string, object> obj)
        {
            var graph = new NodeGraphDef();
            if (obj == null) return graph;
            var nodes = MiniJson.AsObject(MiniJson.Field(obj, "nodes"));
            if (nodes != null)
            {
                foreach (var pair in nodes)
                {
                    graph.Nodes[pair.Key] = ParseNode(pair.Key, MiniJson.AsObject(pair.Value));
                }
            }
            var links = MiniJson.AsArray(MiniJson.Field(obj, "links"));
            if (links != null)
            {
                foreach (var linkObj in links)
                {
                    var l = MiniJson.AsObject(linkObj);
                    if (l == null) continue;
                    graph.Links.Add(new GraphLinkDef
                    {
                        From = MiniJson.Str(MiniJson.Field(l, "from")),
                        FromPort = MiniJson.Str(MiniJson.Field(l, "from_port")),
                        To = MiniJson.Str(MiniJson.Field(l, "to")),
                        ToPort = MiniJson.Str(MiniJson.Field(l, "to_port")),
                    });
                }
            }
            graph.BuildIndex();
            return graph;
        }

        public static GraphNodeDef ParseNode(string id, Dictionary<string, object> obj)
        {
            var node = new GraphNodeDef { Id = id };
            if (obj == null) return node;
            node.Kind = MiniJson.Str(MiniJson.Field(obj, "kind"), "event_cast");
            node.Function = MiniJson.Str(MiniJson.Field(obj, "function"));
            node.CallKind = MiniJson.Str(MiniJson.Field(obj, "call_kind"), "api");
            node.Variable = MiniJson.Str(MiniJson.Field(obj, "variable"));
            var opB = MiniJson.Field(obj, "op_binary");
            if (opB is string) node.OpBinary = (string)opB;
            var opU = MiniJson.Field(obj, "op_unary");
            if (opU is string) node.OpUnary = (string)opU;
            node.Branches = (int)MiniJson.Num(MiniJson.Field(obj, "branches"), 0);
            var inputs = MiniJson.AsObject(MiniJson.Field(obj, "inputs"));
            if (inputs != null)
            {
                foreach (var pair in inputs)
                {
                    var expr = ScriptLoader.ParseExpr(pair.Value);
                    if (expr != null) node.Inputs[pair.Key] = expr;
                }
            }
            return node;
        }
    }

    public sealed class ApiParamInfo
    {
        public readonly string[] Names;
        public readonly bool ReturnsValue;
        public ApiParamInfo(string[] names, bool returnsValue)
        {
            Names = names;
            ReturnsValue = returnsValue;
        }
    }

    public static class GraphApiInfo
    {
        public static readonly Dictionary<string, ApiParamInfo> Api = new Dictionary<string, ApiParamInfo>
        {
            { "self_x", new ApiParamInfo(new string[] {  }, true) },
            { "self_y", new ApiParamInfo(new string[] {  }, true) },
            { "cast_x", new ApiParamInfo(new string[] {  }, true) },
            { "cast_y", new ApiParamInfo(new string[] {  }, true) },
            { "self_hp", new ApiParamInfo(new string[] {  }, true) },
            { "self_mp", new ApiParamInfo(new string[] {  }, true) },
            { "self_sp", new ApiParamInfo(new string[] {  }, true) },
            { "self_facing", new ApiParamInfo(new string[] {  }, true) },
            { "aim_angle", new ApiParamInfo(new string[] {  }, true) },
            { "time", new ApiParamInfo(new string[] {  }, true) },
            { "hit_target", new ApiParamInfo(new string[] {  }, true) },
            { "rand", new ApiParamInfo(new string[] { "min", "max" }, true) },
            { "rand_int", new ApiParamInfo(new string[] { "min", "max" }, true) },
            { "abs", new ApiParamInfo(new string[] { "x" }, true) },
            { "clamp", new ApiParamInfo(new string[] { "x", "lo", "hi" }, true) },
            { "min", new ApiParamInfo(new string[] { "a", "b" }, true) },
            { "max", new ApiParamInfo(new string[] { "a", "b" }, true) },
            { "sin", new ApiParamInfo(new string[] { "degrees" }, true) },
            { "cos", new ApiParamInfo(new string[] { "degrees" }, true) },
            { "sqrt", new ApiParamInfo(new string[] { "x" }, true) },
            { "dist", new ApiParamInfo(new string[] { "x1", "y1", "x2", "y2" }, true) },
            { "angle_to", new ApiParamInfo(new string[] { "x1", "y1", "x2", "y2" }, true) },
            { "enemy_list", new ApiParamInfo(new string[] {  }, true) },
            { "enemy_alive", new ApiParamInfo(new string[] { "id" }, true) },
            { "enemy_x", new ApiParamInfo(new string[] { "id" }, true) },
            { "enemy_y", new ApiParamInfo(new string[] { "id" }, true) },
            { "enemy_hp", new ApiParamInfo(new string[] { "id" }, true) },
            { "enemy_distance", new ApiParamInfo(new string[] { "id" }, true) },
            { "list_len", new ApiParamInfo(new string[] { "list" }, true) },
            { "list_get", new ApiParamInfo(new string[] { "list", "index" }, true) },
            { "spawn_projectile", new ApiParamInfo(new string[] { "kind", "x", "y", "angle", "speed", "damage", "element" }, false) },
            { "spawn_effect", new ApiParamInfo(new string[] { "kind", "x", "y", "angle", "scale" }, false) },
            { "damage_area", new ApiParamInfo(new string[] { "x", "y", "radius", "damage", "element" }, false) },
            { "damage_enemy", new ApiParamInfo(new string[] { "id", "damage", "element" }, false) },
            { "heal", new ApiParamInfo(new string[] { "amount" }, false) },
            { "apply_buff", new ApiParamInfo(new string[] { "id", "duration" }, false) },
            { "teleport", new ApiParamInfo(new string[] { "x", "y" }, false) },
            { "dash", new ApiParamInfo(new string[] { "angle", "speed" }, false) },
            { "set_cooldown", new ApiParamInfo(new string[] { "seconds" }, false) },
            { "cancel_spell", new ApiParamInfo(new string[] {  }, false) },
            { "play_sound", new ApiParamInfo(new string[] { "name" }, false) },
            { "debug", new ApiParamInfo(new string[] { "value" }, false) },
        };
    }

    public sealed class GraphVm
    {
        private sealed class Flow
        {
            public int Kind; // 0 normal, 1 break, 2 continue, 3 return
            public Val Value;
            public static readonly Flow Normal = new Flow { Kind = 0 };
            public static readonly Flow Break = new Flow { Kind = 1 };
            public static readonly Flow Continue = new Flow { Kind = 2 };
        }

        private readonly GraphScriptDef _script;
        private readonly IScriptHost _host;
        private readonly int _maxSteps;
        private readonly int _maxDepth;
        private readonly List<Dictionary<string, Val>> _scopes = new List<Dictionary<string, Val>>();
        private int _steps;
        private int _depth;

        public GraphVm(GraphScriptDef script, IScriptHost host, int maxSteps = 100000, int maxDepth = 64)
        {
            _script = script;
            _host = host;
            _maxSteps = maxSteps;
            _maxDepth = maxDepth;
            script.Graph.BuildIndex();
            foreach (var f in script.Functions.Values) f.Graph.BuildIndex();
        }

        public void RunEvent(string eventName)
        {
            string kind = "event_" + eventName;
            var ids = _script.Graph.Nodes.Keys.ToList();
            ids.Sort(StringComparer.Ordinal);
            foreach (var id in ids)
            {
                GraphNodeDef node;
                if (!_script.Graph.Nodes.TryGetValue(id, out node)) continue;
                if (node.Kind != kind) continue;
                _scopes.Clear();
                _scopes.Add(new Dictionary<string, Val>());
                _steps = 0;
                _depth = 0;
                ExecLinks(_script.Graph, id, "exec_out", new List<string>());
            }
        }

        private ScriptException Error(string message)
        {
            return new ScriptException(message);
        }

        private void Step()
        {
            _steps++;
            if (_steps > _maxSteps) throw Error("script exceeded step limit of " + _maxSteps);
        }

        private Val Lookup(string name)
        {
            for (int i = _scopes.Count - 1; i >= 0; i--)
            {
                Val value;
                if (_scopes[i].TryGetValue(name, out value)) return value;
            }
            return null;
        }

        private void Define(string name, Val value)
        {
            _scopes[_scopes.Count - 1][name] = value;
        }

        private void Assign(string name, Val value)
        {
            for (int i = _scopes.Count - 1; i >= 0; i--)
            {
                if (_scopes[i].ContainsKey(name))
                {
                    _scopes[i][name] = value;
                    return;
                }
            }
            throw Error("unknown variable '" + name + "'");
        }

        private int ParamCount(GraphNodeDef node)
        {
            if (node.Kind == "value_call" || (node.Kind == "call" && node.CallIsFunction))
            {
                var f = _script.FunctionByKey(node.Function);
                return f != null ? f.Params.Count : 0;
            }
            ApiParamInfo info;
            if (GraphApiInfo.Api.TryGetValue(node.Function, out info)) return info.Names.Length;
            return 0;
        }

        private string ParamName(GraphNodeDef node, int index)
        {
            if (node.Kind == "value_call" || (node.Kind == "call" && node.CallIsFunction))
            {
                var f = _script.FunctionByKey(node.Function);
                if (f != null && index < f.Params.Count) return f.Params[index];
                return "";
            }
            ApiParamInfo info;
            if (GraphApiInfo.Api.TryGetValue(node.Function, out info) && index < info.Names.Length)
                return info.Names[index];
            return "";
        }

        private static ScriptExpr Num(double v) { return new ScriptExpr { Kind = "number", NumberValue = v }; }
        private static ScriptExpr BoolVal(bool v) { return new ScriptExpr { Kind = "bool", BoolValue = v }; }
        private static ScriptExpr StrVal(string v) { return new ScriptExpr { Kind = "str", Text = v }; }

        private ScriptExpr DefaultInputExpr(GraphNodeDef node, string port)
        {
            ScriptExpr existing;
            if (node.Inputs.TryGetValue(port, out existing)) return existing;
            switch (node.Kind)
            {
                case "call":
                case "query":
                case "value_call":
                    if (port.StartsWith("arg", StringComparison.Ordinal))
                    {
                        int idx;
                        if (int.TryParse(port.Substring(3), NumberStyles.Integer, CultureInfo.InvariantCulture, out idx))
                        {
                            var pname = ParamName(node, idx);
                            if (pname == "kind" || pname == "element" || pname == "sound" || pname == "name")
                                return StrVal("");
                        }
                    }
                    return Num(0);
                case "const_number":
                case "unary":
                case "let":
                case "set":
                case "change":
                case "return":
                    return Num(0);
                case "const_bool":
                    return BoolVal(false);
                case "const_string":
                    return StrVal("");
                case "binary":
                    return Num(0);
                case "ternary":
                    return port == "cond" ? BoolVal(true) : Num(0);
                case "if":
                    return BoolVal(true);
                case "repeat":
                    return Num(3);
                case "while":
                    return BoolVal(true);
                case "for_each":
                    return new ScriptExpr
                    {
                        Kind = "call",
                        Text = "enemy_list",
                        Args = new List<ScriptExpr>(),
                    };
                case "wait":
                    return Num(1);
            }
            return Num(0);
        }

        private Val EvalInput(NodeGraphDef graph, string nodeId, GraphNodeDef node, string port, List<string> functionParams)
        {
            Step();
            var link = graph.Incoming(nodeId, port);
            if (link != null) return EvalOutput(graph, link.From, link.FromPort, functionParams);
            return EvalExpr(DefaultInputExpr(node, port));
        }

        private Val EvalOutput(NodeGraphDef graph, string nodeId, string portId, List<string> functionParams)
        {
            Step();
            GraphNodeDef node;
            if (!graph.Nodes.TryGetValue(nodeId, out node)) throw Error("node '" + nodeId + "' not found");
            switch (node.Kind)
            {
                case "function_entry":
                    {
                        if (!portId.StartsWith("param", StringComparison.Ordinal)) throw Error("unknown Function Entry port '" + portId + "'");
                        int index;
                        if (!int.TryParse(portId.Substring(5), NumberStyles.Integer, CultureInfo.InvariantCulture, out index)
                            || index < 0 || index >= functionParams.Count)
                            throw Error("unknown parameter output '" + portId + "'");
                        var name = functionParams[index];
                        var value = Lookup(name);
                        if (value == null) throw Error("unknown variable '" + name + "'");
                        return value;
                    }
                case "const_number":
                case "const_bool":
                case "const_string":
                    return EvalExpr(DefaultInputExpr(node, "value"));
                case "var":
                    {
                        var value = Lookup(node.Variable);
                        if (value == null) throw Error("unknown variable '" + node.Variable + "'");
                        return value;
                    }
                case "unary":
                    {
                        var value = EvalInput(graph, nodeId, node, "value", functionParams);
                        var op = node.OpUnary ?? "neg";
                        if (op == "neg") return Val.Number(-value.AsNumber());
                        if (op == "not") return Val.Bool(!value.Truthy());
                        throw Error("unknown unary operator '" + op + "'");
                    }
                case "binary":
                    {
                        var op = node.OpBinary ?? "add";
                        if (op == "and" || op == "or")
                        {
                            var left = EvalInput(graph, nodeId, node, "left", functionParams);
                            if (op == "and")
                            {
                                if (!left.Truthy()) return Val.Bool(false);
                                return Val.Bool(EvalInput(graph, nodeId, node, "right", functionParams).Truthy());
                            }
                            if (left.Truthy()) return Val.Bool(true);
                            return Val.Bool(EvalInput(graph, nodeId, node, "right", functionParams).Truthy());
                        }
                        var l = EvalInput(graph, nodeId, node, "left", functionParams);
                        var r = EvalInput(graph, nodeId, node, "right", functionParams);
                        return EvalBinaryValues(op, l, r);
                    }
                case "ternary":
                    {
                        var cond = EvalInput(graph, nodeId, node, "cond", functionParams);
                        if (cond.Truthy()) return EvalInput(graph, nodeId, node, "then", functionParams);
                        return EvalInput(graph, nodeId, node, "else", functionParams);
                    }
                case "query":
                    {
                        int count = ParamCount(node);
                        var args = new Val[count];
                        for (int i = 0; i < count; i++)
                            args[i] = EvalInput(graph, nodeId, node, "arg" + i, functionParams);
                        return InvokeApi(node.Function, args, true);
                    }
                case "value_call":
                    {
                        int count = ParamCount(node);
                        var args = new Val[count];
                        for (int i = 0; i < count; i++)
                            args[i] = EvalInput(graph, nodeId, node, "arg" + i, functionParams);
                        return CallFunction(node.Function, args);
                    }
            }
            throw Error("node '" + nodeId + "' (" + node.Kind + ") is not a value node");
        }

        private Val EvalBinaryValues(string op, Val left, Val right)
        {
            switch (op)
            {
                case "add": return Val.Number(left.AsNumber() + right.AsNumber());
                case "sub": return Val.Number(left.AsNumber() - right.AsNumber());
                case "mul": return Val.Number(left.AsNumber() * right.AsNumber());
                case "div":
                    {
                        var divisor = right.AsNumber();
                        if (divisor == 0.0) throw Error("division by zero");
                        return Val.Number(left.AsNumber() / divisor);
                    }
                case "mod":
                    {
                        var divisor = right.AsNumber();
                        if (divisor == 0.0) throw Error("modulo by zero");
                        return Val.Number(left.AsNumber() % divisor);
                    }
                case "eq": return Val.Bool(ValuesEqual(left, right));
                case "ne": return Val.Bool(!ValuesEqual(left, right));
                case "lt": return Val.Bool(left.AsNumber() < right.AsNumber());
                case "le": return Val.Bool(left.AsNumber() <= right.AsNumber());
                case "gt": return Val.Bool(left.AsNumber() > right.AsNumber());
                case "ge": return Val.Bool(left.AsNumber() >= right.AsNumber());
                case "and": return Val.Bool(left.Truthy() && right.Truthy());
                case "or": return Val.Bool(left.Truthy() || right.Truthy());
            }
            throw Error("unknown binary operator '" + op + "'");
        }

        private static bool ValuesEqual(Val a, Val b)
        {
            if (a.Kind != b.Kind) return false;
            switch (a.Kind)
            {
                case ValKind.Number: return a.NumberValue == b.NumberValue;
                case ValKind.Bool: return a.BoolValue == b.BoolValue;
                case ValKind.Str: return a.StrValue == b.StrValue;
                case ValKind.List:
                    if (a.Items.Count != b.Items.Count) return false;
                    for (int i = 0; i < a.Items.Count; i++)
                        if (!ValuesEqual(a.Items[i], b.Items[i])) return false;
                    return true;
            }
            return false;
        }

        private Val EvalExpr(ScriptExpr expr)
        {
            Step();
            if (expr == null) throw Error("missing expression");
            switch (expr.Kind)
            {
                case "number": return Val.Number(expr.NumberValue);
                case "bool": return Val.Bool(expr.BoolValue);
                case "str": return Val.Str(expr.Text);
                case "ident":
                    {
                        var value = Lookup(expr.Text);
                        if (value == null) throw Error("unknown variable '" + expr.Text + "'");
                        return value;
                    }
                case "list":
                    {
                        var items = new List<Val>();
                        foreach (var item in expr.Items) items.Add(EvalExpr(item));
                        return Val.List(items);
                    }
                case "unary":
                    {
                        var value = EvalExpr(expr.A);
                        if (expr.Op == "neg") return Val.Number(-value.AsNumber());
                        if (expr.Op == "not") return Val.Bool(!value.Truthy());
                        throw Error("unknown unary operator '" + expr.Op + "'");
                    }
                case "binary":
                    {
                        if (expr.Op == "and")
                        {
                            var l = EvalExpr(expr.A);
                            if (!l.Truthy()) return Val.Bool(false);
                            return Val.Bool(EvalExpr(expr.B).Truthy());
                        }
                        if (expr.Op == "or")
                        {
                            var l = EvalExpr(expr.A);
                            if (l.Truthy()) return Val.Bool(true);
                            return Val.Bool(EvalExpr(expr.B).Truthy());
                        }
                        var left = EvalExpr(expr.A);
                        var right = EvalExpr(expr.B);
                        return EvalBinaryValues(expr.Op, left, right);
                    }
                case "ternary":
                    return EvalExpr(expr.A).Truthy() ? EvalExpr(expr.B) : EvalExpr(expr.C);
                case "call":
                    {
                        var args = new List<Val>();
                        foreach (var arg in expr.Args) args.Add(EvalExpr(arg));
                        ApiParamInfo info;
                        if (GraphApiInfo.Api.TryGetValue(expr.Text, out info))
                        {
                            if (!info.ReturnsValue)
                                throw Error("'" + expr.Text + "' is a command and cannot be used in an expression");
                            return InvokeApi(expr.Text, args.ToArray(), true);
                        }
                        if (_script.FunctionByKey(expr.Text) != null)
                            return CallFunction(expr.Text, args.ToArray());
                        throw Error("unknown function '" + expr.Text + "'");
                    }
            }
            throw Error("unknown expression kind '" + expr.Kind + "'");
        }

        private Val InvokeApi(string name, Val[] args, bool wantValue)
        {
            double A(int i)
            {
                if (i >= args.Length) throw Error("missing argument for '" + name + "'");
                return args[i].AsNumber();
            }
            switch (name)
            {
                case "debug":
                    if (args.Length < 1) throw Error("debug expects 1 argument");
                    _host.Log(args[0].Display());
                    return Val.Bool(true);
                case "rand": return Val.Number(A(0) + _host.NextRandom() * (A(1) - A(0)));
                case "rand_int":
                    {
                        var lo = Math.Min(A(0), A(1));
                        var hi = Math.Max(A(0), A(1));
                        var span = Math.Max(1.0, Math.Floor(hi - lo + 1.0));
                        return Val.Number(lo + Math.Floor(_host.NextRandom() * span));
                    }
                case "abs": return Val.Number(Math.Abs(A(0)));
                case "clamp": return Val.Number(Math.Max(A(1), Math.Min(A(2), A(0))));
                case "min": return Val.Number(Math.Min(A(0), A(1)));
                case "max": return Val.Number(Math.Max(A(0), A(1)));
                case "sin": return Val.Number(Math.Sin(A(0) * Math.PI / 180.0));
                case "cos": return Val.Number(Math.Cos(A(0) * Math.PI / 180.0));
                case "sqrt": return Val.Number(Math.Sqrt(Math.Max(0.0, A(0))));
                case "dist":
                    {
                        var dx = A(2) - A(0);
                        var dy = A(3) - A(1);
                        return Val.Number(Math.Sqrt(dx * dx + dy * dy));
                    }
                case "angle_to":
                    {
                        var dx = A(2) - A(0);
                        var dy = A(3) - A(1);
                        return Val.Number(Math.Atan2(dy, dx) * 180.0 / Math.PI);
                    }
                case "list_len":
                    if (args.Length < 1 || args[0].Kind != ValKind.List) throw Error("list_len expects a list");
                    return Val.Number(args[0].Items.Count);
                case "list_get":
                    {
                        if (args.Length < 2 || args[0].Kind != ValKind.List) throw Error("list_get expects a list and an index");
                        var index = (int)args[1].AsNumber();
                        if (index < 0 || index >= args[0].Items.Count) throw Error("list index out of range");
                        return args[0].Items[index];
                    }
                default:
                    return _host.CallGame(name, args);
            }
        }

        private Val CallFunction(string functionKey, Val[] args)
        {
            var func = _script.FunctionByKey(functionKey);
            if (func == null) throw Error("unknown custom function '" + functionKey + "'");
            if (args.Length != func.Params.Count)
                throw Error("function '" + func.Name + "' expects " + func.Params.Count + " argument(s)");
            if (_depth >= _maxDepth) throw Error("call depth limit exceeded");
            GraphNodeDef entry = null;
            string entryId = null;
            foreach (var pair in func.Graph.Nodes)
            {
                if (pair.Value.Kind == "function_entry")
                {
                    entry = pair.Value;
                    entryId = pair.Key;
                    break;
                }
            }
            if (entry == null) throw Error("function '" + func.Name + "' has no Function Entry node");
            var scope = new Dictionary<string, Val>();
            for (int i = 0; i < func.Params.Count; i++) scope[func.Params[i]] = args[i];
            _scopes.Add(scope);
            _depth++;
            Flow flow;
            try { flow = ExecLinks(func.Graph, entryId, "exec_out", func.Params); }
            finally { _depth--; _scopes.RemoveAt(_scopes.Count - 1); }
            if (flow.Kind == 3 && flow.Value != null) return flow.Value;
            throw Error("function '" + func.Name + "' did not return a value");
        }

        private Flow ExecLinks(NodeGraphDef graph, string fromId, string fromPort, List<string> functionParams)
        {
            var links = graph.Outgoing(fromId, fromPort);
            if (links == null || links.Count == 0) return Flow.Normal;
            // Copy because executing may not mutate links, but keeps loop safe.
            var targets = new List<string>(links.Count);
            foreach (var link in links) targets.Add(link.To);
            foreach (var target in targets)
            {
                var flow = ExecNode(graph, target, functionParams);
                if (flow.Kind != 0) return flow;
            }
            return Flow.Normal;
        }

        private Flow ExecNode(NodeGraphDef graph, string nodeId, List<string> functionParams)
        {
            Step();
            GraphNodeDef node;
            if (!graph.Nodes.TryGetValue(nodeId, out node)) throw Error("node '" + nodeId + "' not found");
            switch (node.Kind)
            {
                case "event_cast":
                case "event_tick":
                case "event_hit":
                case "event_expire":
                case "function_entry":
                    return ExecLinks(graph, nodeId, "exec_out", functionParams);
                case "call":
                    {
                        int count = ParamCount(node);
                        var args = new Val[count];
                        for (int i = 0; i < count; i++)
                            args[i] = EvalInput(graph, nodeId, node, "arg" + i, functionParams);
                        if (node.CallIsFunction)
                        {
                            CallFunction(node.Function, args);
                        }
                        else
                        {
                            ApiParamInfo info;
                            if (GraphApiInfo.Api.TryGetValue(node.Function, out info) && info.ReturnsValue)
                                throw Error("'" + node.Function + "' is a query; use a Query node");
                            InvokeApi(node.Function, args, false);
                        }
                        return ExecLinks(graph, nodeId, "exec_out", functionParams);
                    }
                case "let":
                    Define(node.Variable, EvalInput(graph, nodeId, node, "value", functionParams));
                    return ExecLinks(graph, nodeId, "exec_out", functionParams);
                case "set":
                    Assign(node.Variable, EvalInput(graph, nodeId, node, "value", functionParams));
                    return ExecLinks(graph, nodeId, "exec_out", functionParams);
                case "change":
                    {
                        var delta = EvalInput(graph, nodeId, node, "value", functionParams).AsNumber();
                        var current = Lookup(node.Variable);
                        if (current == null) throw Error("unknown variable '" + node.Variable + "'");
                        Assign(node.Variable, Val.Number(current.AsNumber() + delta));
                        return ExecLinks(graph, nodeId, "exec_out", functionParams);
                    }
                case "if":
                    {
                        bool matched = false;
                        int count = node.BranchCount;
                        for (int i = 0; i < count; i++)
                        {
                            var cond = EvalInput(graph, nodeId, node, "cond" + i, functionParams);
                            if (cond.Truthy())
                            {
                                matched = true;
                                var flow = ExecLinks(graph, nodeId, "then" + i, functionParams);
                                if (flow.Kind != 0) return flow;
                                break;
                            }
                        }
                        if (!matched)
                        {
                            var flow = ExecLinks(graph, nodeId, "else", functionParams);
                            if (flow.Kind != 0) return flow;
                        }
                        return ExecLinks(graph, nodeId, "exec_out", functionParams);
                    }
                case "repeat":
                    {
                        var countVal = EvalInput(graph, nodeId, node, "count", functionParams).AsNumber();
                        var count = (long)Math.Truncate(Math.Max(0.0, countVal));
                        for (long i = 0; i < count; i++)
                        {
                            _scopes.Add(new Dictionary<string, Val>());
                            Flow flow;
                            try { flow = ExecLinks(graph, nodeId, "body", functionParams); }
                            finally { _scopes.RemoveAt(_scopes.Count - 1); }
                            if (flow.Kind == 0 || flow.Kind == 2) continue;
                            if (flow.Kind == 1) break;
                            return flow;
                        }
                        return ExecLinks(graph, nodeId, "exec_out", functionParams);
                    }
                case "while":
                    while (EvalInput(graph, nodeId, node, "cond", functionParams).Truthy())
                    {
                        _scopes.Add(new Dictionary<string, Val>());
                        Flow flow;
                        try { flow = ExecLinks(graph, nodeId, "body", functionParams); }
                        finally { _scopes.RemoveAt(_scopes.Count - 1); }
                        if (flow.Kind == 0 || flow.Kind == 2) continue;
                        if (flow.Kind == 1) break;
                        return flow;
                    }
                    return ExecLinks(graph, nodeId, "exec_out", functionParams);
                case "for_each":
                    {
                        var list = EvalInput(graph, nodeId, node, "list", functionParams);
                        if (list.Kind != ValKind.List) throw Error("for each expects a list");
                        foreach (var item in list.Items)
                        {
                            _scopes.Add(new Dictionary<string, Val>());
                            Define(node.Variable, item);
                            Flow flow;
                            try { flow = ExecLinks(graph, nodeId, "body", functionParams); }
                            finally { _scopes.RemoveAt(_scopes.Count - 1); }
                            if (flow.Kind == 0 || flow.Kind == 2) continue;
                            if (flow.Kind == 1) break;
                            return flow;
                        }
                        return ExecLinks(graph, nodeId, "exec_out", functionParams);
                    }
                case "wait":
                    _host.Wait(EvalInput(graph, nodeId, node, "seconds", functionParams).AsNumber());
                    return ExecLinks(graph, nodeId, "exec_out", functionParams);
                case "break":
                    return Flow.Break;
                case "continue":
                    return Flow.Continue;
                case "return":
                    return new Flow { Kind = 3, Value = EvalInput(graph, nodeId, node, "value", functionParams) };
            }
            throw Error("node '" + nodeId + "' (" + node.Kind + ") cannot be executed as a flow node");
        }
    }
}
