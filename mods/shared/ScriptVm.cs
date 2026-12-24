using System;
using System.Collections.Generic;
using System.Globalization;

namespace Resalter
{
    /// <summary>
    /// Interpreter for the AST stored in spell_scripts.json. Keep this file identical in both
    /// loaders apart from the namespace. The editor owns parsing and validation; this class
    /// executes already validated AST JSON with a step budget and no reflection or IO access.
    /// </summary>
    public sealed class ScriptException : Exception
    {
        public ScriptException(string message) : base(message) { }
    }

    public enum ValKind
    {
        Number,
        Bool,
        Str,
        List
    }

    public sealed class Val
    {
        public ValKind Kind;
        public double NumberValue;
        public bool BoolValue;
        public string StrValue;
        public List<Val> Items;

        public static Val Number(double value)
        {
            return new Val { Kind = ValKind.Number, NumberValue = value };
        }

        public static Val Bool(bool value)
        {
            return new Val { Kind = ValKind.Bool, BoolValue = value };
        }

        public static Val Str(string value)
        {
            return new Val { Kind = ValKind.Str, StrValue = value ?? "" };
        }

        public static Val List(List<Val> items)
        {
            return new Val { Kind = ValKind.List, Items = items ?? new List<Val>() };
        }

        public double AsNumber()
        {
            if (Kind != ValKind.Number)
                throw new ScriptException("expected a number, got " + Display());
            return NumberValue;
        }

        public string AsString()
        {
            if (Kind == ValKind.Str) return StrValue;
            if (Kind == ValKind.Number) return FormatNumber(NumberValue);
            if (Kind == ValKind.Bool) return BoolValue ? "true" : "false";
            return Display();
        }

        public bool Truthy()
        {
            switch (Kind)
            {
                case ValKind.Bool: return BoolValue;
                case ValKind.Number: return NumberValue != 0.0;
                case ValKind.Str: return !string.IsNullOrEmpty(StrValue);
                case ValKind.List: return Items != null && Items.Count > 0;
            }
            return false;
        }

        public string Display()
        {
            switch (Kind)
            {
                case ValKind.Number: return FormatNumber(NumberValue);
                case ValKind.Bool: return BoolValue ? "true" : "false";
                case ValKind.Str: return "\"" + StrValue + "\"";
                case ValKind.List:
                    var parts = new List<string>();
                    if (Items != null) foreach (var item in Items) parts.Add(item.Display());
                    return "[" + string.Join(", ", parts.ToArray()) + "]";
            }
            return "";
        }

        public static string FormatNumber(double value)
        {
            if (value == 0.0) return "0";
            if (Math.Floor(value) == value && Math.Abs(value) < 1e15)
                return ((long)value).ToString(CultureInfo.InvariantCulture);
            return value.ToString("R", CultureInfo.InvariantCulture);
        }
    }

    public sealed class ScriptExpr
    {
        public string Kind;
        public double NumberValue;
        public bool BoolValue;
        public string Text; // string value, identifier name or call name
        public string Op;
        public List<ScriptExpr> Items = new List<ScriptExpr>();
        public List<ScriptExpr> Args = new List<ScriptExpr>();
        public ScriptExpr A;
        public ScriptExpr B;
        public ScriptExpr C;
    }

    public sealed class ScriptBranch
    {
        public ScriptExpr Cond;
        public List<ScriptStmt> Body = new List<ScriptStmt>();
    }

    public sealed class ScriptStmt
    {
        public string Kind;
        public string Name;
        public ScriptExpr Value;
        public List<ScriptExpr> Args = new List<ScriptExpr>();
        public List<ScriptBranch> Branches = new List<ScriptBranch>();
        public List<ScriptStmt> ElseBody = new List<ScriptStmt>();
        public List<ScriptStmt> Body = new List<ScriptStmt>();
        public bool HasValue;
    }

    public sealed class ScriptFunction
    {
        public List<string> Params = new List<string>();
        public List<ScriptStmt> Body = new List<ScriptStmt>();
    }

    public sealed class SpellScriptDef
    {
        public string Id;
        public string Name;
        public List<ScriptStmt> Cast = new List<ScriptStmt>();
        public List<ScriptStmt> Tick = new List<ScriptStmt>();
        public List<ScriptStmt> Hit = new List<ScriptStmt>();
        public List<ScriptStmt> Expire = new List<ScriptStmt>();
        public Dictionary<string, ScriptFunction> Functions = new Dictionary<string, ScriptFunction>();

        public List<ScriptStmt> Event(string eventName)
        {
            switch (eventName)
            {
                case "cast": return Cast;
                case "tick": return Tick;
                case "hit": return Hit;
                case "expire": return Expire;
                default: return null;
            }
        }
    }

    public static class ScriptLoader
    {
        /// <summary>Parse spell_defs.json into loot name -> script id (only bound spells).</summary>
        public static Dictionary<string, string> ParseSpellBindings(string json)
        {
            var result = new Dictionary<string, string>();
            var root = MiniJson.AsObject(MiniJson.Parse(json));
            var spells = MiniJson.AsObject(MiniJson.Field(root, "spells"));
            if (spells == null) return result;
            foreach (var pair in spells)
            {
                var def = MiniJson.AsObject(pair.Value);
                var scriptId = MiniJson.Str(MiniJson.Field(def, "script_id"));
                if (!string.IsNullOrEmpty(scriptId)) result[pair.Key] = scriptId;
            }
            return result;
        }

        /// <summary>Parse spell_scripts.json into script id -> script definition.</summary>
        public static Dictionary<string, SpellScriptDef> ParseScripts(string json)
        {
            var result = new Dictionary<string, SpellScriptDef>();
            var root = MiniJson.AsObject(MiniJson.Parse(json));
            var scripts = MiniJson.AsObject(MiniJson.Field(root, "scripts"));
            if (scripts == null) return result;
            foreach (var pair in scripts)
            {
                var obj = MiniJson.AsObject(pair.Value);
                var script = new SpellScriptDef
                {
                    Id = pair.Key,
                    Name = MiniJson.Str(MiniJson.Field(obj, "name"), pair.Key),
                    Cast = ParseStmtList(MiniJson.Field(obj, "cast")),
                    Tick = ParseStmtList(MiniJson.Field(obj, "tick")),
                    Hit = ParseStmtList(MiniJson.Field(obj, "hit")),
                    Expire = ParseStmtList(MiniJson.Field(obj, "expire"))
                };
                var functions = MiniJson.AsObject(MiniJson.Field(obj, "functions"));
                if (functions != null)
                {
                    foreach (var fnPair in functions)
                    {
                        var fnObj = MiniJson.AsObject(fnPair.Value);
                        var fn = new ScriptFunction
                        {
                            Body = ParseStmtList(MiniJson.Field(fnObj, "body"))
                        };
                        var paramList = MiniJson.AsArray(MiniJson.Field(fnObj, "params"));
                        if (paramList != null)
                            foreach (var p in paramList) fn.Params.Add(MiniJson.Str(p));
                        script.Functions[fnPair.Key] = fn;
                    }
                }
                result[pair.Key] = script;
            }
            return result;
        }

        public static List<ScriptStmt> ParseStmtList(object node)
        {
            var result = new List<ScriptStmt>();
            var arr = MiniJson.AsArray(node);
            if (arr == null) return result;
            foreach (var item in arr)
            {
                var stmt = ParseStmt(item);
                if (stmt != null) result.Add(stmt);
            }
            return result;
        }

        public static ScriptStmt ParseStmt(object node)
        {
            var obj = MiniJson.AsObject(node);
            if (obj == null) return null;
            var kind = MiniJson.Str(MiniJson.Field(obj, "kind"));
            var stmt = new ScriptStmt { Kind = kind };
            switch (kind)
            {
                case "let":
                case "set":
                case "change":
                    stmt.Name = MiniJson.Str(MiniJson.Field(obj, "name"));
                    stmt.Value = ParseExpr(MiniJson.Field(obj, "value"));
                    break;
                case "call":
                    stmt.Name = MiniJson.Str(MiniJson.Field(obj, "name"));
                    var callArgs = MiniJson.AsArray(MiniJson.Field(obj, "args"));
                    if (callArgs != null)
                        foreach (var arg in callArgs) stmt.Args.Add(ParseExpr(arg));
                    break;
                case "if":
                    var branches = MiniJson.AsArray(MiniJson.Field(obj, "branches"));
                    if (branches != null)
                    {
                        foreach (var branchNode in branches)
                        {
                            var branchObj = MiniJson.AsObject(branchNode);
                            stmt.Branches.Add(new ScriptBranch
                            {
                                Cond = ParseExpr(MiniJson.Field(branchObj, "cond")),
                                Body = ParseStmtList(MiniJson.Field(branchObj, "body"))
                            });
                        }
                    }
                    stmt.ElseBody = ParseStmtList(MiniJson.Field(obj, "else_body"));
                    break;
                case "repeat":
                    stmt.Value = ParseExpr(MiniJson.Field(obj, "count"));
                    stmt.Body = ParseStmtList(MiniJson.Field(obj, "body"));
                    break;
                case "while":
                    stmt.Value = ParseExpr(MiniJson.Field(obj, "cond"));
                    stmt.Body = ParseStmtList(MiniJson.Field(obj, "body"));
                    break;
                case "for_each":
                    stmt.Name = MiniJson.Str(MiniJson.Field(obj, "var"));
                    stmt.Value = ParseExpr(MiniJson.Field(obj, "list"));
                    stmt.Body = ParseStmtList(MiniJson.Field(obj, "body"));
                    break;
                case "wait":
                    stmt.Value = ParseExpr(MiniJson.Field(obj, "seconds"));
                    break;
                case "break":
                case "continue":
                    break;
                case "return":
                    stmt.Value = ParseExpr(MiniJson.Field(obj, "value"));
                    stmt.HasValue = stmt.Value != null;
                    break;
            }
            return stmt;
        }

        public static ScriptExpr ParseExpr(object node)
        {
            if (node == null) return null;
            var obj = MiniJson.AsObject(node);
            if (obj == null) return null;
            var kind = MiniJson.Str(MiniJson.Field(obj, "kind"));
            var expr = new ScriptExpr { Kind = kind };
            switch (kind)
            {
                case "number":
                    expr.NumberValue = MiniJson.Num(MiniJson.Field(obj, "value"));
                    break;
                case "bool":
                    expr.BoolValue = MiniJson.Bool(MiniJson.Field(obj, "value"));
                    break;
                case "str":
                    expr.Text = MiniJson.Str(MiniJson.Field(obj, "value"));
                    break;
                case "ident":
                    expr.Text = MiniJson.Str(MiniJson.Field(obj, "name"));
                    break;
                case "list":
                    var items = MiniJson.AsArray(MiniJson.Field(obj, "items"));
                    if (items != null) foreach (var item in items) expr.Items.Add(ParseExpr(item));
                    break;
                case "unary":
                    expr.Op = MiniJson.Str(MiniJson.Field(obj, "op"));
                    expr.A = ParseExpr(MiniJson.Field(obj, "expr"));
                    break;
                case "binary":
                    expr.Op = MiniJson.Str(MiniJson.Field(obj, "op"));
                    expr.A = ParseExpr(MiniJson.Field(obj, "left"));
                    expr.B = ParseExpr(MiniJson.Field(obj, "right"));
                    break;
                case "ternary":
                    expr.A = ParseExpr(MiniJson.Field(obj, "cond"));
                    expr.B = ParseExpr(MiniJson.Field(obj, "then_expr"));
                    expr.C = ParseExpr(MiniJson.Field(obj, "else_expr"));
                    break;
                case "call":
                    expr.Text = MiniJson.Str(MiniJson.Field(obj, "name"));
                    var args = MiniJson.AsArray(MiniJson.Field(obj, "args"));
                    if (args != null) foreach (var arg in args) expr.Args.Add(ParseExpr(arg));
                    break;
            }
            return expr;
        }
    }

    public interface IScriptHost
    {
        Val CallGame(string name, Val[] args);
        void Wait(double seconds);
        void Log(string message);
        double NextRandom();
    }

    public sealed class ScriptVm
    {
        public const int DefaultMaxSteps = 100000;
        public const int DefaultMaxDepth = 64;

        private sealed class Flow
        {
            public int Kind; // 0 normal, 1 break, 2 continue, 3 return
            public Val Value;
            public static readonly Flow Normal = new Flow { Kind = 0 };
            public static readonly Flow Break = new Flow { Kind = 1 };
            public static readonly Flow Continue = new Flow { Kind = 2 };
        }

        private readonly SpellScriptDef _script;
        private readonly IScriptHost _host;
        private readonly int _maxSteps;
        private readonly int _maxDepth;
        private readonly List<Dictionary<string, Val>> _scopes = new List<Dictionary<string, Val>>();
        private int _steps;
        private int _depth;

        public ScriptVm(SpellScriptDef script, IScriptHost host, int maxSteps = DefaultMaxSteps, int maxDepth = DefaultMaxDepth)
        {
            _script = script;
            _host = host;
            _maxSteps = maxSteps;
            _maxDepth = maxDepth;
        }

        public void RunEvent(string eventName)
        {
            var stmts = _script.Event(eventName);
            if (stmts == null) return;
            _scopes.Clear();
            _scopes.Add(new Dictionary<string, Val>());
            _steps = 0;
            _depth = 0;
            ExecBlock(stmts);
        }

        private void Step()
        {
            _steps++;
            if (_steps > _maxSteps)
                throw new ScriptException("script exceeded the step limit of " + _maxSteps);
        }

        private Flow ExecBlock(List<ScriptStmt> stmts)
        {
            foreach (var stmt in stmts)
            {
                Step();
                switch (stmt.Kind)
                {
                    case "let":
                        _scopes[_scopes.Count - 1][stmt.Name] = Eval(stmt.Value);
                        break;
                    case "set":
                        Assign(stmt.Name, Eval(stmt.Value));
                        break;
                    case "change":
                        {
                            var delta = Eval(stmt.Value).AsNumber();
                            var current = Lookup(stmt.Name);
                            if (current == null) throw new ScriptException("unknown variable '" + stmt.Name + "'");
                            Assign(stmt.Name, Val.Number(current.AsNumber() + delta));
                            break;
                        }
                    case "call":
                        Invoke(stmt.Name, EvalArgs(stmt.Args), false);
                        break;
                    case "if":
                        {
                            bool matched = false;
                            foreach (var branch in stmt.Branches)
                            {
                                if (Eval(branch.Cond).Truthy())
                                {
                                    matched = true;
                                    var flow = ExecScoped(branch.Body);
                                    if (flow.Kind != 0) return flow;
                                    break;
                                }
                            }
                            if (!matched && stmt.ElseBody.Count > 0)
                            {
                                var flow = ExecScoped(stmt.ElseBody);
                                if (flow.Kind != 0) return flow;
                            }
                            break;
                        }
                    case "repeat":
                        {
                            var count = (int)Math.Truncate(Math.Max(0.0, Eval(stmt.Value).AsNumber()));
                            for (int i = 0; i < count; i++)
                            {
                                var flow = ExecScoped(stmt.Body);
                                if (flow.Kind == 0 || flow.Kind == 2) continue;
                                if (flow.Kind == 1) break;
                                return flow;
                            }
                            break;
                        }
                    case "while":
                        while (Eval(stmt.Value).Truthy())
                        {
                            var flow = ExecScoped(stmt.Body);
                            if (flow.Kind == 0 || flow.Kind == 2) continue;
                            if (flow.Kind == 1) break;
                            return flow;
                        }
                        break;
                    case "for_each":
                        {
                            var list = Eval(stmt.Value);
                            if (list.Kind != ValKind.List) throw new ScriptException("for each expects a list");
                            foreach (var item in list.Items)
                            {
                                _scopes.Add(new Dictionary<string, Val> { { stmt.Name, item } });
                                Flow flow;
                                try { flow = ExecBlock(stmt.Body); }
                                finally { _scopes.RemoveAt(_scopes.Count - 1); }
                                if (flow.Kind == 0 || flow.Kind == 2) continue;
                                if (flow.Kind == 1) break;
                                return flow;
                            }
                            break;
                        }
                    case "wait":
                        _host.Wait(Eval(stmt.Value).AsNumber());
                        break;
                    case "break":
                        return Flow.Break;
                    case "continue":
                        return Flow.Continue;
                    case "return":
                        return new Flow { Kind = 3, Value = stmt.HasValue ? Eval(stmt.Value) : null };
                }
            }
            return Flow.Normal;
        }

        private Flow ExecScoped(List<ScriptStmt> stmts)
        {
            _scopes.Add(new Dictionary<string, Val>());
            try { return ExecBlock(stmts); }
            finally { _scopes.RemoveAt(_scopes.Count - 1); }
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
            throw new ScriptException("unknown variable '" + name + "'");
        }

        private Val[] EvalArgs(List<ScriptExpr> args)
        {
            var values = new Val[args.Count];
            for (int i = 0; i < args.Count; i++) values[i] = Eval(args[i]);
            return values;
        }

        private Val Invoke(string name, Val[] args, bool wantValue)
        {
            ScriptFunction fn;
            if (_script.Functions.TryGetValue(name, out fn))
            {
                if (_depth >= _maxDepth) throw new ScriptException("call depth limit exceeded");
                if (args.Length != fn.Params.Count)
                    throw new ScriptException("func '" + name + "' expects " + fn.Params.Count + " argument(s)");
                if (wantValue) { /* still allowed, checked below */ }
                _depth++;
                var scope = new Dictionary<string, Val>();
                for (int i = 0; i < fn.Params.Count; i++) scope[fn.Params[i]] = args[i];
                _scopes.Add(scope);
                Flow result;
                try { result = ExecBlock(fn.Body); }
                finally { _scopes.RemoveAt(_scopes.Count - 1); _depth--; }
                if (result.Kind == 3)
                {
                    if (result.Value != null) return result.Value;
                    if (wantValue) throw new ScriptException("func '" + name + "' returned no value");
                    return Val.Bool(true);
                }
                if (wantValue) throw new ScriptException("func '" + name + "' did not return a value");
                return Val.Bool(true);
            }
            return CallHost(name, args, wantValue);
        }

        private Val CallHost(string name, Val[] args, bool wantValue)
        {
            double a(int index)
            {
                if (index >= args.Length) throw new ScriptException("missing argument for '" + name + "'");
                return args[index].AsNumber();
            }
            switch (name)
            {
                case "debug":
                    if (args.Length < 1) throw new ScriptException("debug expects 1 argument");
                    _host.Log(args[0].Display());
                    return Val.Bool(true);
                case "rand":
                    return Val.Number(a(0) + _host.NextRandom() * (a(1) - a(0)));
                case "rand_int":
                    {
                        var lo = Math.Min(a(0), a(1));
                        var hi = Math.Max(a(0), a(1));
                        var span = Math.Max(1.0, Math.Floor(hi - lo + 1.0));
                        return Val.Number(lo + Math.Floor(_host.NextRandom() * span));
                    }
                case "abs": return Val.Number(Math.Abs(a(0)));
                case "clamp": return Val.Number(Math.Max(a(1), Math.Min(a(2), a(0))));
                case "min": return Val.Number(Math.Min(a(0), a(1)));
                case "max": return Val.Number(Math.Max(a(0), a(1)));
                case "sin": return Val.Number(Math.Sin(a(0) * Math.PI / 180.0));
                case "cos": return Val.Number(Math.Cos(a(0) * Math.PI / 180.0));
                case "sqrt": return Val.Number(Math.Sqrt(Math.Max(0.0, a(0))));
                case "dist":
                    {
                        var dx = a(2) - a(0);
                        var dy = a(3) - a(1);
                        return Val.Number(Math.Sqrt(dx * dx + dy * dy));
                    }
                case "angle_to":
                    {
                        var dx = a(2) - a(0);
                        var dy = a(3) - a(1);
                        return Val.Number(Math.Atan2(dy, dx) * 180.0 / Math.PI);
                    }
                case "list_len":
                    if (args.Length < 1 || args[0].Kind != ValKind.List) throw new ScriptException("list_len expects a list");
                    return Val.Number(args[0].Items.Count);
                case "list_get":
                    {
                        if (args.Length < 2 || args[0].Kind != ValKind.List) throw new ScriptException("list_get expects a list and an index");
                        var index = (int)args[1].AsNumber();
                        if (index < 0 || index >= args[0].Items.Count) throw new ScriptException("list index out of range");
                        return args[0].Items[index];
                    }
                default:
                    return _host.CallGame(name, args);
            }
        }

        private Val Eval(ScriptExpr expr)
        {
            Step();
            if (expr == null) throw new ScriptException("missing expression");
            switch (expr.Kind)
            {
                case "number": return Val.Number(expr.NumberValue);
                case "bool": return Val.Bool(expr.BoolValue);
                case "str": return Val.Str(expr.Text);
                case "ident":
                    {
                        var value = Lookup(expr.Text);
                        if (value == null) throw new ScriptException("unknown variable '" + expr.Text + "'");
                        return value;
                    }
                case "list":
                    {
                        var items = new List<Val>();
                        foreach (var item in expr.Items) items.Add(Eval(item));
                        return Val.List(items);
                    }
                case "unary":
                    {
                        var value = Eval(expr.A);
                        if (expr.Op == "neg") return Val.Number(-value.AsNumber());
                        if (expr.Op == "not") return Val.Bool(!value.Truthy());
                        throw new ScriptException("unknown unary operator '" + expr.Op + "'");
                    }
                case "binary": return EvalBinary(expr);
                case "ternary": return Eval(expr.A).Truthy() ? Eval(expr.B) : Eval(expr.C);
                case "call": return Invoke(expr.Text, EvalArgs(expr.Args), true);
            }
            throw new ScriptException("unknown expression kind '" + expr.Kind + "'");
        }

        private Val EvalBinary(ScriptExpr expr)
        {
            if (expr.Op == "and")
            {
                var l = Eval(expr.A);
                if (!l.Truthy()) return Val.Bool(false);
                return Val.Bool(Eval(expr.B).Truthy());
            }
            if (expr.Op == "or")
            {
                var l = Eval(expr.A);
                if (l.Truthy()) return Val.Bool(true);
                return Val.Bool(Eval(expr.B).Truthy());
            }
            var left = Eval(expr.A);
            var right = Eval(expr.B);
            switch (expr.Op)
            {
                case "add": return Val.Number(left.AsNumber() + right.AsNumber());
                case "sub": return Val.Number(left.AsNumber() - right.AsNumber());
                case "mul": return Val.Number(left.AsNumber() * right.AsNumber());
                case "div":
                    {
                        var divisor = right.AsNumber();
                        if (divisor == 0.0) throw new ScriptException("division by zero");
                        return Val.Number(left.AsNumber() / divisor);
                    }
                case "mod":
                    {
                        var divisor = right.AsNumber();
                        if (divisor == 0.0) throw new ScriptException("modulo by zero");
                        return Val.Number(left.AsNumber() % divisor);
                    }
                case "eq": return Val.Bool(ValuesEqual(left, right));
                case "ne": return Val.Bool(!ValuesEqual(left, right));
                case "lt": return Val.Bool(left.AsNumber() < right.AsNumber());
                case "le": return Val.Bool(left.AsNumber() <= right.AsNumber());
                case "gt": return Val.Bool(left.AsNumber() > right.AsNumber());
                case "ge": return Val.Bool(left.AsNumber() >= right.AsNumber());
            }
            throw new ScriptException("unknown binary operator '" + expr.Op + "'");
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
    }
}
