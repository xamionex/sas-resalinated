using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace SaS1Resalter
{
    /// <summary>
    /// Shared Desalinated value/affix expression parser and evaluator. Mirrors
    /// sas-parser/src/value_expr.rs so both loaders and the editor agree on grammar and errors.
    /// </summary>
    public static class ValueExpr
    {
        public static readonly string[] KnownKeywords =
        {
            "lvl", "str", "end", "dex", "will", "mag", "wis", "scalem", "scalew", "eqp", "xhp", "hp",
            "xmp", "mp", "xsp", "sp", "fat", "wds", "cpt", "salt", "gold", "weapon", "mainrank",
            "element", "brand", "nobal", "corrupt", "softcap", "vit", "luck", "vala", "valb",
            "stamina", "twohanded", "fists", "fire", "light", "poison", "holy", "arcane", "dagger",
            "sword", "hammer", "axe", "spear", "halberd", "greatsword", "greathammer", "bow", "crossbow",
            "staff", "whip", "greataxe", "poleaxe", "flintlock", "torch", "wand", "greatscissor",
            "gunblade", "whipsword", "longsword", "chainwhip",
            "shield", "pistol", "scissor", "greatweap", "sword_class", "berserk_class", "macefighter_class",
            "spear_class", "whip_class", "marksman_class",
            "true", "false",
        };

        public abstract class Node
        {
        }

        public sealed class NumberNode : Node
        {
            public double Value;
        }

        public sealed class BoolNode : Node
        {
            public bool Value;
        }

        public sealed class StringNode : Node
        {
            public string Value;
        }

        public sealed class IdentNode : Node
        {
            public string Name;
        }

        public sealed class UnaryNode : Node
        {
            public string Op;
            public Node Expr;
        }

        public sealed class BinaryNode : Node
        {
            public string Op;
            public Node Left;
            public Node Right;
        }

        public sealed class TernaryNode : Node
        {
            public Node Cond;
            public Node Then;
            public Node Else;
        }

        public sealed class CallNode : Node
        {
            public string Name;
            public List<Node> Args = new List<Node>();
        }

        private sealed class Token
        {
            public string Kind;
            public double Number;
            public string Text;

            public string Describe()
            {
                if (Kind == "num") return "Number(" + Number.ToString(CultureInfo.InvariantCulture) + ")";
                if (Kind == "end") return "End";
                if (Kind == "op") return "Op(\"" + Text + "\")";
                if (Kind == "ident") return "Ident(\"" + Text + "\")";
                return Kind;
            }
        }

        private static List<Token> Tokenize(string input)
        {
            var tokens = new List<Token>();
            int i = 0;
            while (i < input.Length)
            {
                char c = input[i];
                if (char.IsWhiteSpace(c))
                {
                    i++;
                    continue;
                }
                if ((c >= '0' && c <= '9') || (c == '.' && i + 1 < input.Length && input[i + 1] >= '0' && input[i + 1] <= '9'))
                {
                    int start = i;
                    while (i < input.Length && ((input[i] >= '0' && input[i] <= '9') || input[i] == '.')) i++;
                    string text = input.Substring(start, i - start);
                    double value;
                    if (!double.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out value))
                        throw new FormatException("invalid number '" + text + "'");
                    tokens.Add(new Token { Kind = "num", Number = value });
                    continue;
                }
                if (char.IsLetter(c) || c == '_')
                {
                    int start = i;
                    while (i < input.Length && (char.IsLetterOrDigit(input[i]) || input[i] == '_')) i++;
                    string word = input.Substring(start, i - start);
                    if (word == "and" || word == "or")
                        tokens.Add(new Token { Kind = "op", Text = word });
                    else
                        tokens.Add(new Token { Kind = "ident", Text = word });
                    continue;
                }
                if (i + 1 < input.Length)
                {
                    char a = input[i];
                    char b = input[i + 1];
                    string op = null;
                    if (a == '=' && b == '=') op = "==";
                    else if (a == '!' && b == '=') op = "!=";
                    else if (a == '<' && b == '=') op = "<=";
                    else if (a == '>' && b == '=') op = ">=";
                    else if (a == '&' && b == '&') op = "and";
                    else if (a == '|' && b == '|') op = "or";
                    if (op != null)
                    {
                        tokens.Add(new Token { Kind = "op", Text = op });
                        i += 2;
                        continue;
                    }
                }
                switch (c)
                {
                    case '+':
                    case '-':
                    case '*':
                    case '/':
                    case '%':
                    case '<':
                    case '>':
                    case '!':
                        tokens.Add(new Token { Kind = "op", Text = c.ToString() });
                        i++;
                        continue;
                    case '(':
                        tokens.Add(new Token { Kind = "lparen" });
                        i++;
                        continue;
                    case ')':
                        tokens.Add(new Token { Kind = "rparen" });
                        i++;
                        continue;
                    case ',':
                        tokens.Add(new Token { Kind = "comma" });
                        i++;
                        continue;
                    case '?':
                        tokens.Add(new Token { Kind = "question" });
                        i++;
                        continue;
                    case ':':
                        tokens.Add(new Token { Kind = "colon" });
                        i++;
                        continue;
                    default:
                        throw new FormatException("unexpected character '" + c + "'");
                }
            }
            tokens.Add(new Token { Kind = "end" });
            return tokens;
        }

        private sealed class Parser
        {
            private readonly List<Token> _tokens;
            private int _pos;

            public Parser(List<Token> tokens)
            {
                _tokens = tokens;
            }

            private Token Peek()
            {
                return _tokens[_pos];
            }

            public bool AtEnd()
            {
                return Peek().Kind == "end";
            }

            public string PeekDescription()
            {
                return Peek().Describe();
            }

            private bool PeekOp(string op)
            {
                return Peek().Kind == "op" && Peek().Text == op;
            }

            private Token Next()
            {
                Token token = _tokens[_pos];
                if (_pos + 1 < _tokens.Count) _pos++;
                return token;
            }

            public Node ParseExpr()
            {
                return ParseTernary();
            }

            private Node ParseTernary()
            {
                Node cond = ParseOr();
                if (Peek().Kind == "question")
                {
                    Next();
                    Node thenExpr = ParseExpr();
                    if (Next().Kind != "colon") throw new FormatException("expected ':' in ternary");
                    Node elseExpr = ParseExpr();
                    return new TernaryNode { Cond = cond, Then = thenExpr, Else = elseExpr };
                }
                return cond;
            }

            private Node ParseOr()
            {
                Node left = ParseAnd();
                while (PeekOp("or"))
                {
                    Next();
                    left = new BinaryNode { Op = "or", Left = left, Right = ParseAnd() };
                }
                return left;
            }

            private Node ParseAnd()
            {
                Node left = ParseComparison();
                while (PeekOp("and"))
                {
                    Next();
                    left = new BinaryNode { Op = "and", Left = left, Right = ParseComparison() };
                }
                return left;
            }

            private Node ParseComparison()
            {
                Node left = ParseAdd();
                string[] ops = { "==", "!=", "<=", ">=", "<", ">" };
                for (int i = 0; i < ops.Length; i++)
                {
                    if (PeekOp(ops[i]))
                    {
                        Next();
                        left = new BinaryNode { Op = ops[i], Left = left, Right = ParseAdd() };
                        break;
                    }
                }
                return left;
            }

            private Node ParseAdd()
            {
                Node left = ParseMul();
                while (PeekOp("+") || PeekOp("-"))
                {
                    string op = Next().Text;
                    left = new BinaryNode { Op = op, Left = left, Right = ParseMul() };
                }
                return left;
            }

            private Node ParseMul()
            {
                Node left = ParseUnary();
                while (PeekOp("*") || PeekOp("/") || PeekOp("%"))
                {
                    string op = Next().Text;
                    left = new BinaryNode { Op = op, Left = left, Right = ParseUnary() };
                }
                return left;
            }

            private Node ParseUnary()
            {
                if (PeekOp("-") || PeekOp("!"))
                {
                    string op = Next().Text;
                    return new UnaryNode { Op = op, Expr = ParseUnary() };
                }
                if (Peek().Kind == "ident" && Peek().Text == "not")
                {
                    Next();
                    return new UnaryNode { Op = "!", Expr = ParseUnary() };
                }
                return ParsePrimary();
            }

            private Node ParsePrimary()
            {
                Token token = Next();
                if (token.Kind == "num") return new NumberNode { Value = token.Number };
                if (token.Kind == "ident" && (token.Text == "true" || token.Text == "false"))
                    return new BoolNode { Value = token.Text == "true" };
                if (token.Kind == "ident")
                {
                    if (Peek().Kind == "lparen")
                    {
                        Next();
                        var args = new List<Node>();
                        if (Peek().Kind != "rparen")
                        {
                            while (true)
                            {
                                args.Add(ParseExpr());
                                Token next = Next();
                                if (next.Kind == "comma") continue;
                                if (next.Kind == "rparen") break;
                                throw new FormatException("expected ',' or ')'");
                            }
                        }
                        else
                        {
                            Next();
                        }
                        return new CallNode { Name = token.Text, Args = args };
                    }
                    return new IdentNode { Name = token.Text };
                }
                if (token.Kind == "lparen")
                {
                    Node expr = ParseExpr();
                    if (Next().Kind != "rparen") throw new FormatException("expected ')'");
                    return expr;
                }
                throw new FormatException("unexpected token " + token.Describe());
            }
        }

        public static Node Parse(string text)
        {
            var tokens = Tokenize(text ?? string.Empty);
            var parser = new Parser(tokens);
            Node expr = parser.ParseExpr();
            if (!parser.AtEnd()) throw new FormatException("unexpected token " + parser.PeekDescription());
            return expr;
        }

        private static bool Truthy(double value)
        {
            return value != 0.0;
        }

        public static double Evaluate(Node expr, IDictionary<string, double> context)
        {
            if (expr is NumberNode) return ((NumberNode)expr).Value;
            if (expr is BoolNode) return ((BoolNode)expr).Value ? 1.0 : 0.0;
            if (expr is StringNode) throw new FormatException("strings are not numeric: '" + ((StringNode)expr).Value + "'");
            if (expr is IdentNode)
            {
                string name = ((IdentNode)expr).Name;
                double value;
                if (context != null && context.TryGetValue(name, out value)) return value;
                throw new FormatException("unknown keyword '" + name + "'");
            }
            if (expr is UnaryNode)
            {
                var unary = (UnaryNode)expr;
                double value = Evaluate(unary.Expr, context);
                if (unary.Op == "-") return -value;
                if (unary.Op == "!") return Truthy(value) ? 0.0 : 1.0;
                throw new FormatException("unknown unary operator '" + unary.Op + "'");
            }
            if (expr is BinaryNode)
            {
                var binary = (BinaryNode)expr;
                if (binary.Op == "and")
                {
                    double l = Evaluate(binary.Left, context);
                    if (!Truthy(l)) return 0.0;
                    return Truthy(Evaluate(binary.Right, context)) ? 1.0 : 0.0;
                }
                if (binary.Op == "or")
                {
                    double l = Evaluate(binary.Left, context);
                    if (Truthy(l)) return 1.0;
                    return Truthy(Evaluate(binary.Right, context)) ? 1.0 : 0.0;
                }
                double left = Evaluate(binary.Left, context);
                double right = Evaluate(binary.Right, context);
                switch (binary.Op)
                {
                    case "+": return left + right;
                    case "-": return left - right;
                    case "*": return left * right;
                    case "/":
                        if (right == 0.0) throw new FormatException("division by zero");
                        return left / right;
                    case "%":
                        if (right == 0.0) throw new FormatException("division by zero");
                        return left % right;
                    case "==": return left == right ? 1.0 : 0.0;
                    case "!=": return left != right ? 1.0 : 0.0;
                    case "<": return left < right ? 1.0 : 0.0;
                    case "<=": return left <= right ? 1.0 : 0.0;
                    case ">": return left > right ? 1.0 : 0.0;
                    case ">=": return left >= right ? 1.0 : 0.0;
                    default: throw new FormatException("unknown operator '" + binary.Op + "'");
                }
            }
            if (expr is TernaryNode)
            {
                var ternary = (TernaryNode)expr;
                if (Truthy(Evaluate(ternary.Cond, context))) return Evaluate(ternary.Then, context);
                return Evaluate(ternary.Else, context);
            }
            if (expr is CallNode)
            {
                var call = (CallNode)expr;
                var values = new List<double>();
                for (int i = 0; i < call.Args.Count; i++) values.Add(Evaluate(call.Args[i], context));
                switch (call.Name)
                {
                    case "min": return Math.Min(Arg(values, call.Name, 0), Arg(values, call.Name, 1));
                    case "max": return Math.Max(Arg(values, call.Name, 0), Arg(values, call.Name, 1));
                    case "abs": return Math.Abs(Arg(values, call.Name, 0));
                    case "sqrt": return Math.Sqrt(Math.Max(0.0, Arg(values, call.Name, 0)));
                    case "floor": return Math.Floor(Arg(values, call.Name, 0));
                    case "ceil": return Math.Ceiling(Arg(values, call.Name, 0));
                    case "round": return Math.Round(Arg(values, call.Name, 0), MidpointRounding.AwayFromZero);
                    case "clamp":
                        return Math.Min(
                            Math.Max(Arg(values, call.Name, 0), Arg(values, call.Name, 1)),
                            Arg(values, call.Name, 2)
                        );
                    case "pow": return Math.Pow(Arg(values, call.Name, 0), Arg(values, call.Name, 1));
                    default: throw new FormatException("unknown function '" + call.Name + "'");
                }
            }
            throw new FormatException("invalid expression node");
        }

        private static double Arg(List<double> values, string name, int index)
        {
            if (index >= values.Count) throw new FormatException(name + ": missing argument");
            return values[index];
        }

        public static double EvaluateText(string text, IDictionary<string, double> context)
        {
            return Evaluate(Parse(text), context);
        }
    }
}
