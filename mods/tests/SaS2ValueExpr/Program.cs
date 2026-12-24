using System;
using System.Collections.Generic;
using System.IO;

namespace SaS2Resalter.ValueExprVectors
{
    internal static class Program
    {
        private static int Main(string[] args)
        {
            if (args.Length < 1)
            {
                Console.Error.WriteLine("usage: ValueExprVectors <value_expr_vectors.json>");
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
                string expr = "case";
                try
                {
                    var caseObj = MiniJson.AsObject(caseValue);
                    expr = MiniJson.Str(MiniJson.Field(caseObj, "expr"), expr);
                    var context = new Dictionary<string, double>();
                    var map = MiniJson.AsObject(MiniJson.Field(caseObj, "context"));
                    if (map != null)
                    {
                        foreach (var pair in map) context[pair.Key] = MiniJson.Num(pair.Value);
                    }
                    string expectedError = MiniJson.Field(caseObj, "error_contains") as string;
                    string error = null;
                    double value = 0.0;
                    try
                    {
                        value = ValueExpr.EvaluateText(expr, context);
                    }
                    catch (Exception ex)
                    {
                        error = ex.Message;
                    }
                    if (expectedError != null)
                    {
                        if (error == null) throw new Exception("expected error containing '" + expectedError + "'");
                        if (!error.Contains(expectedError))
                            throw new Exception("error '" + error + "' does not contain '" + expectedError + "'");
                        Console.WriteLine("ok " + expr);
                    }
                    else
                    {
                        if (error != null) throw new Exception(error);
                        double expected = MiniJson.Num(MiniJson.Field(caseObj, "expected"));
                        if (Math.Abs(value - expected) > 1e-9)
                            throw new Exception("got " + value + ", expected " + expected);
                        Console.WriteLine("ok " + expr);
                    }
                }
                catch (Exception ex)
                {
                    failed++;
                    Console.WriteLine("FAIL " + expr + ": " + ex.Message);
                }
            }
            Console.WriteLine((cases.Count - failed) + "/" + cases.Count + " value expression cases passed");
            return failed == 0 ? 0 : 1;
        }
    }
}
