using System;
using System.Collections.Generic;
using System.IO;

namespace SaS1Resalter.RulesVectors
{
    internal static class Program
    {
        private static int Main(string[] args)
        {
            if (args.Length < 1)
            {
                Console.Error.WriteLine("usage: RulesVectors <affix_vectors.json>");
                return 2;
            }
            int failures = 0;
            try
            {
                failures += RunAffixVectors(args[0]);
                failures += RunRulesLibraryChecks();
                failures += RunFormulaChecks();
                failures += RunItemBehaviourChecks();
                failures += ProjectileChecks.Run(Path.Combine(Path.GetDirectoryName(args[0]), "projectiles.json"));
            }
            catch (Exception ex)
            {
                Console.Error.WriteLine("error: " + ex);
                return 2;
            }
            if (failures == 0) Console.WriteLine("RulesVectors: all checks passed");
            return failures == 0 ? 0 : 1;
        }

        private static int RunItemBehaviourChecks()
        {
            int failed = 0;
            void Check(bool ok, string what)
            {
                if (ok) return;
                failed++;
                Console.WriteLine("FAIL items: " + what);
            }

            Check(AffixFormulas.ShieldStability(70f, false, 30f) == 0.7f, "stability as a percentage");
            Check(AffixFormulas.ShieldStability(130f, false, 30f) == 1f, "percentage is capped");
            Check(Math.Abs(AffixFormulas.ShieldStability(120f, true, 30f) - 0.8f) < 0.001f, "stability against the poise divisor");
            Check(AffixFormulas.ShieldStability(0f, true, 0f) == 0f, "no stability");
            Check(AffixFormulas.OneHandedRequirement(2, "never") == 1, "never one handed");
            Check(AffixFormulas.OneHandedRequirement(1, "twohand") == 2, "one handed like two handed");
            Check(AffixFormulas.OneHandedRequirement(0, "twohand") == 0, "unmet class stays unequippable");
            Check(AffixFormulas.OneHandedRequirement(1, "class_sword3") == 1, "other skills are left alone");
            return failed;
        }

        private static int RunAffixVectors(string path)
        {
            var root = MiniJson.AsObject(MiniJson.Parse(File.ReadAllText(path)));
            var cases = MiniJson.AsArray(MiniJson.Field(root, "cases"));
            if (cases == null)
            {
                Console.Error.WriteLine("fixture has no cases");
                return 1;
            }
            int failed = 0;
            foreach (var caseValue in cases)
            {
                var caseObj = MiniJson.AsObject(caseValue);
                string name = MiniJson.Str(MiniJson.Field(caseObj, "name"), "case");
                var context = new Dictionary<string, double>();
                var contextObj = MiniJson.AsObject(MiniJson.Field(caseObj, "context"));
                if (contextObj != null)
                    foreach (var pair in contextObj) context[pair.Key] = MiniJson.Num(pair.Value);
                var multiplicative = new Dictionary<string, bool>();
                var multObj = MiniJson.AsObject(MiniJson.Field(caseObj, "multiplicative"));
                if (multObj != null)
                    foreach (var pair in multObj) multiplicative[pair.Key] = MiniJson.Bool(pair.Value);
                var sources = new List<AffixSource>();
                var sourceList = MiniJson.AsArray(MiniJson.Field(caseObj, "sources"));
                if (sourceList != null)
                {
                    foreach (var sourceValue in sourceList)
                    {
                        var sourceObj = MiniJson.AsObject(sourceValue);
                        var source = new AffixSource
                        {
                            Group = MiniJson.Str(MiniJson.Field(sourceObj, "group"), "item"),
                        };
                        var rows = MiniJson.AsArray(MiniJson.Field(sourceObj, "rows"));
                        if (rows != null)
                        {
                            foreach (var rowValue in rows)
                            {
                                var rowObj = MiniJson.AsObject(rowValue);
                                source.Rows.Add(new AffixRow
                                {
                                    Eid = MiniJson.Str(MiniJson.Field(rowObj, "eid")),
                                    Value = MiniJson.Str(MiniJson.Field(rowObj, "value"), "0"),
                                });
                            }
                        }
                        sources.Add(source);
                    }
                }
                var totals = AffixRules.Stack(sources, context, multiplicative, _ => { });
                var expected = MiniJson.AsObject(MiniJson.Field(caseObj, "expected"));
                bool ok = true;
                if (expected != null)
                {
                    foreach (var pair in expected)
                    {
                        double actual = AffixRules.Get(totals, pair.Key);
                        double wanted = MiniJson.Num(pair.Value);
                        if (Math.Abs(actual - wanted) > 0.0001)
                        {
                            Console.Error.WriteLine(
                                "FAIL " + name + ": " + pair.Key + " expected " + wanted + " got " + actual
                            );
                            ok = false;
                        }
                    }
                    foreach (var pair in totals)
                    {
                        if (!expected.ContainsKey(pair.Key) && Math.Abs(pair.Value) > 0.0001)
                        {
                            Console.Error.WriteLine("FAIL " + name + ": unexpected key " + pair.Key);
                            ok = false;
                        }
                    }
                }
                if (!ok) failed++;
            }
            Console.WriteLine("AffixRules vectors: " + (cases.Count - failed) + "/" + cases.Count + " passed");
            return failed;
        }

        private static int RunRulesLibraryChecks()
        {
            int failures = 0;
            var table = HitTableRules.Default;
            Check(ref failures, table.Row(0) != null, "default hit row 0 exists");
            Check(ref failures, Math.Abs(table.DamagePercent(40) - 150f) < 0.001f, "strong sword damage 150");
            Check(ref failures, Math.Abs(table.StaggerAdd(40) - 30f) < 0.001f, "strong sword stagger 30");
            Check(ref failures, table.NameOf(230) == "TRIGGER_DAGGER_SPIN", "trigger 230 name");
            int id;
            Check(ref failures, table.TryGetId("TRIGGER_SLASH_LIGHT", out id) && id == 0, "trigger lookup");

            var overridden = new HitTableRules();
            var triggers = new Dictionary<string, object>
            {
                {
                    "TRIGGER_SLASH_LIGHT",
                    new Dictionary<string, object>
                    {
                        { "damage_percent", 150.0 },
                        { "stagger_add", 20.0 },
                        { "stamina_cost", 15.0 },
                        { "stamina_cost_one_hand", 12.0 },
                        { "stamina_regen_freeze", 1.5 },
                    }
                },
                {
                    "TRIGGER_SLASH_UPPER",
                    new Dictionary<string, object>
                    {
                        { "stamina_cost", 5.0 },
                        { "stamina_cost_one_hand", 5.0 },
                    }
                },
            };
            var warnings = new List<string>();
            overridden.ApplyOverrides(triggers, warnings.Add);
            Check(ref failures, overridden.HasOverrides, "overrides active");
            Check(ref failures, Math.Abs(overridden.DamageScale(0) - 1.5f) < 0.001f, "damage scale 1.5");
            Check(ref failures, Math.Abs(overridden.StaggerScale(0) - 2f) < 0.001f, "stagger scale 2");
            Check(ref failures, Math.Abs(overridden.Freeze(0, 1f) - 1.5f) < 0.001f, "freeze scale");
            float cost = overridden.StaminaBurn(0, false, 10f);
            Check(ref failures, Math.Abs(cost - 15f) < 0.001f, "stamina two hand");
            float oneHand = overridden.StaminaBurn(0, true, 10f);
            Check(ref failures, Math.Abs(oneHand - 12f) < 0.001f, "stamina one hand");
            float enabled = overridden.StaminaBurn(3, false, -1f);
            Check(ref failures, Math.Abs(enabled - 5f) < 0.001f, "vanilla free trigger enabled");
            var disabledTriggers = new Dictionary<string, object>
            {
                {
                    "TRIGGER_SLASH_LIGHT",
                    new Dictionary<string, object> { { "stamina_cost", -1.0 }, { "stamina_cost_one_hand", -1.0 } }
                }
            };
            var disabled = new HitTableRules();
            disabled.ApplyOverrides(disabledTriggers, null);
            Check(ref failures, disabled.StaminaBurn(0, false, 10f) == 0f, "disabled stamina cost");

            string dir = Path.Combine(Path.GetTempPath(), "rulesvectors-" + Environment.ProcessId);
            try
            {
                var rulesDir = Path.Combine(dir, "rules");
                Directory.CreateDirectory(rulesDir);
                File.WriteAllText(
                    Path.Combine(rulesDir, "charactersheet.json"),
                    "{\"schema_version\":1,\"groups\":{\"charStats\":{\"health\":125.0},\"scalingRules\":{\"CustomDualStatsOn\":true,\"Stats_TriWeaponSoftcap\":24.0},\"blockRules\":{\"BlockStaggerStaminaMultiplier\":2.5,\"BlockBaseStaminaCost\":2.0},\"stamina\":{\"Cost_DodgeRoll\":45.0,\"Regen\":200.0},\"chargeAttacks\":{\"Bow_BowsUseChargeup\":true,\"Bow_DamageRatio\":2.5},\"stagger\":{\"Stagger_KnockbackRatio\":0.75},\"sanctuary\":{\"RedPotions\":4.0,\"NPCSanctuaryMultiplier\":0.2},\"items\":{\"DisableTwohandStrengthBoost\":true},\"deathRespawn\":{\"Respawn_StartingLocation\":{\"X\":10.0,\"Y\":20.0}},\"charAffixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"7\",\"duration\":\"0\",\"property\":\"0\"}],\"formulas\":{\"CharFocusPool_Formula\":\"5*will + 20\"}}}"
                );
                File.WriteAllText(
                    Path.Combine(rulesDir, "globals.json"),
                    "{\"schema_version\":1,\"groups\":{\"defenseRules\":{\"ArmorDefenseDivisor\":250.0,\"UseEnemyEvade\":true},\"damageRules\":{\"UsePlayerWeaponVariance\":true,\"EnemyAtkVariance_Val\":0.2},\"defiledFlaskRules\":{\"DefiledBonusDamageRatio\":0.3},\"fireDamageRules\":{\"FireBurstDamRatio_Val\":0.8},\"poisonDamageRules\":{\"PoisonDotRatio_Val\":2.5}}}"
                );
                File.WriteAllText(
                    Path.Combine(rulesDir, "hitstable.json"),
                    "{\"schema_version\":1,\"triggers\":{\"TRIGGER_SLASH_LIGHT\":{\"damage_percent\":150.0,\"stagger_add\":20.0,\"stamina_cost\":15.0,\"stamina_cost_one_hand\":12.0,\"stamina_regen_freeze\":1.5}}}"
                );
                SidecarConfigLoader.Configure(dir, _ => { });
                RulesLibrary.Configure(dir, _ => { });
                var sheet = RulesLibrary.CharacterSheet;
                Check(ref failures, Math.Abs(sheet.Number("charStats", "health", 100f) - 125f) < 0.001f, "charactersheet number");
                Check(ref failures, sheet.Bool("scalingRules", "CustomDualStatsOn", false), "charactersheet bool");
                float px, py;
                Check(ref failures, sheet.Point("deathRespawn", "Respawn_StartingLocation", 0f, 0f, out px, out py) && Math.Abs(px - 10f) < 0.001f && Math.Abs(py - 20f) < 0.001f, "charactersheet point");
                Check(ref failures, sheet.Affixes("charAffixes").Count == 1 && sheet.Affixes("charAffixes")[0].Eid == "ADD_MAX_HP", "charactersheet affix rows");
                var context = new Dictionary<string, double> { { "will", 7 } };
                Check(ref failures, Math.Abs(sheet.EvaluateFormula("CharFocusPool_Formula", context, 0) - 55) < 0.001, "formula evaluation");
                Check(ref failures, Math.Abs(RulesLibrary.Globals.Number("defenseRules", "ArmorDefenseDivisor", 200f) - 250f) < 0.001f, "globals number");
                Check(ref failures, Math.Abs(sheet.Number("blockRules", "BlockStaggerStaminaMultiplier", 2f) - 2.5f) < 0.001f, "block rule number");
                Check(ref failures, Math.Abs(sheet.Number("stamina", "Cost_DodgeRoll", 40f) - 45f) < 0.001f, "stamina cost number");
                Check(ref failures, sheet.Bool("chargeAttacks", "Bow_BowsUseChargeup", false), "bow charge bool");
                Check(ref failures, Math.Abs(sheet.Number("sanctuary", "NPCSanctuaryMultiplier", 0.1f) - 0.2f) < 0.001f, "sanctuary multiplier");
                Check(ref failures, sheet.Bool("items", "DisableTwohandStrengthBoost", false), "two hand toggle");
                Check(ref failures, RulesLibrary.Globals.Bool("defenseRules", "UseEnemyEvade", false), "evade bool");
                Check(ref failures, Math.Abs(RulesLibrary.Globals.Number("fireDamageRules", "FireBurstDamRatio_Val", 0.75f) - 0.8f) < 0.001f, "fire burst ratio");
                Check(ref failures, Math.Abs(RulesLibrary.Globals.Number("poisonDamageRules", "PoisonDotRatio_Val", 2f) - 2.5f) < 0.001f, "poison dot ratio");
                Check(ref failures, RulesLibrary.HitTable.HasOverrides && Math.Abs(RulesLibrary.HitTable.DamagePercent(0) - 150f) < 0.001f, "hit table reload");

                File.WriteAllText(Path.Combine(rulesDir, "charactersheet.json"), "{ not json");
                RulesLibrary.ReloadCharacterSheet();
                Check(ref failures, Math.Abs(RulesLibrary.CharacterSheet.Number("charStats", "health", 100f) - 125f) < 0.001f, "invalid charactersheet keeps previous valid");
            }
            finally
            {
                try { Directory.Delete(dir, true); } catch { }
            }
            Console.WriteLine("RulesLibrary checks: " + (failures == 0 ? "passed" : failures + " failed"));
            return failures;
        }

        private static int RunFormulaChecks()
        {
            int failures = 0;
            Check(
                ref failures,
                Math.Abs(AffixFormulas.AttackDamageMultiplier(true, false, false, 0.1, 0.2, 0.3, 0.4, 0.5) - 1.6) < 0.0001,
                "melee damage multiplier"
            );
            Check(
                ref failures,
                Math.Abs(AffixFormulas.AttackDamageMultiplier(false, true, false, 0.1, 0.2, 0.3, 0.4, 0.5) - 1.7) < 0.0001,
                "ranged damage multiplier"
            );
            Check(
                ref failures,
                Math.Abs(AffixFormulas.AttackDamageMultiplier(false, false, true, 0.1, 0.0, 0.3, 0.4, 0.5) - 1.6) < 0.0001,
                "throw damage multiplier"
            );
            Check(ref failures, Math.Abs(AffixFormulas.CritChance(1.5) - 1.0) < 0.0001, "crit chance clamp");
            Check(ref failures, Math.Abs(AffixFormulas.CritChance(-0.2) - 0.0) < 0.0001, "crit chance negative");
            Check(ref failures, Math.Abs(AffixFormulas.CritDamageMultiplier(0.5, true) - 1.5) < 0.0001, "crit damage");
            Check(ref failures, Math.Abs(AffixFormulas.CritDamageMultiplier(0.5, false) - 1.0) < 0.0001, "no crit damage");
            Check(ref failures, Math.Abs(AffixFormulas.ChargeRatio(10f, 1f, 1.25f) - 12.5f) < 0.001f, "charge ratio");
            Check(ref failures, Math.Abs(AffixFormulas.ChargeRatio(10f, 0f, 1.25f) - 10f) < 0.001f, "charge ratio zero");
            Check(ref failures, Math.Abs(AffixFormulas.BowArrowSpeed(1200f, 1f, 1.5f) - 1800f) < 0.001f, "bow distance");
            Check(ref failures, Math.Abs(AffixFormulas.BigHitReduction(0.5f, 0.25f, 0.4f, 0.8f) - 0.2f) < 0.0001f, "big hit best value");
            Check(ref failures, Math.Abs(AffixFormulas.WoundOrFatigueLimit(0.5f, 0.5f) - 0.75f) < 0.0001f, "wound bar limit");
            Check(ref failures, Math.Abs(AffixFormulas.WoundOrFatigueLimit(0.5f, 1f) - 0.5f) < 0.0001f, "wound bar default");
            Check(ref failures, Math.Abs(AffixFormulas.DiminishingRatio(0.1f, 1f) - 0.05f) < 0.0001f, "diminishing wound ratio");
            Check(ref failures, AffixFormulas.BarrageLimit(11, 0.0) == 11, "barrage limit default");
            Check(ref failures, AffixFormulas.BarrageLimit(11, 0.5) == 17, "barrage limit boosted");
            float stamina;
            float overflow = AffixFormulas.BlockStaminaOverflowDamage(50f, 20f, 0.5f, out stamina);
            Check(ref failures, Math.Abs(stamina) < 0.001f && Math.Abs(overflow - 15f) < 0.001f, "stamina block overflow");
            overflow = AffixFormulas.BlockStaminaOverflowDamage(20f, 50f, 0.5f, out stamina);
            Check(ref failures, Math.Abs(stamina - 30f) < 0.001f && Math.Abs(overflow) < 0.001f, "stamina block absorb");
            Check(ref failures, Math.Abs(AffixFormulas.BlockStaminaCost(10f, 2.5f, 2f) - 14.5f) < 0.001f, "block stamina cost");
            Console.WriteLine("AffixFormulas checks: " + (failures == 0 ? "passed" : failures + " failed"));
            return failures;
        }

        private static void Check(ref int failures, bool condition, string name)
        {
            if (!condition)
            {
                Console.Error.WriteLine("FAIL " + name);
                failures++;
            }
        }
    }
}
