using System;
using System.Collections.Generic;
using System.Text;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using Microsoft.Xna.Framework;
using ProjectTower.character;
using ProjectTower.player;

namespace SaS1Resalter
{
    /// <summary>
    /// Resolves Desalinated action effect names from spell_defs.json and item_ext.json and maps
    /// them to built-in script definitions executed by the existing ScriptVm cast host. Unknown
    /// or missing effect names return null so the vanilla spell or item path stays active.
    /// </summary>
    internal static class ActionEffectLibrary
    {
        private static readonly HashSet<string> Warned = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        private static readonly Dictionary<string, SpellScriptDef> Builtins = BuildBuiltins();

        public static void Configure(string root, Action<string> log)
        {
            lock (Warned) Warned.Clear();
        }

        public static SpellScriptDef GetSpellScript(string lootName)
        {
            string effect = ReadEffect("spell_defs.json", "spells", "action_effect", lootName);
            if (string.IsNullOrEmpty(effect)) return null;
            SpellScriptDef script;
            if (TryBuiltin(effect, out script)) return script;
            return null;
        }

        public static SpellScriptDef GetItemScript(string itemName)
        {
            string effect = ReadEffect("item_ext.json", "items", "actionEffect", itemName);
            if (string.IsNullOrEmpty(effect)) return null;
            SpellScriptDef script;
            if (TryBuiltin(effect, out script)) return script;
            return null;
        }

        public static SpellScriptDef GetBuiltinScript(string effectName)
        {
            SpellScriptDef script;
            return TryBuiltin(effectName, out script) ? script : null;
        }

        public static bool HasBuiltin(string effectName)
        {
            return TryBuiltin(effectName, out _);
        }

        private static string ReadEffect(string file, string rootKey, string fieldKey, string name)
        {
            if (string.IsNullOrEmpty(name)) return null;
            Dictionary<string, object> root;
            try
            {
                root = SidecarConfigLoader.ReadObject(file, 1);
            }
            catch
            {
                return null;
            }
            if (root == null) return null;
            var entries = MiniJson.AsObject(MiniJson.Field(root, rootKey));
            if (entries == null) return null;
            var entry = MiniJson.AsObject(MiniJson.Field(entries, name));
            if (entry == null) return null;
            if (file == "item_ext.json")
            {
                var fields = MiniJson.AsObject(MiniJson.Field(entry, "fields"));
                return MiniJson.Str(MiniJson.Field(fields, fieldKey));
            }
            return MiniJson.Str(MiniJson.Field(entry, fieldKey));
        }

        private static bool TryBuiltin(string effect, out SpellScriptDef script)
        {
            script = null;
            string key = Normalize(effect);
            if (key.Length == 0) return false;
            if (Builtins.TryGetValue(key, out script)) return true;
            var custom = ProjectileRuntime.Set.FindCustom(effect);
            if (custom != null)
            {
                script = Script("custom_projectile_" + key, Call("spawn_custom", Str(custom.Id)));
                return true;
            }
            lock (Warned)
            {
                if (Warned.Add(key))
                {
                    Plugin.Instance?.Log.LogWarning(
                        "[ActionEffect] No built-in definition for '" + effect + "', using vanilla behavior."
                    );
                }
            }
            return false;
        }

        private static string Normalize(string name)
        {
            var builder = new StringBuilder();
            if (string.IsNullOrEmpty(name)) return "";
            foreach (char c in name)
            {
                if (char.IsLetterOrDigit(c)) builder.Append(char.ToLowerInvariant(c));
            }
            return builder.ToString();
        }

        private static ScriptExpr Num(double value)
        {
            return new ScriptExpr { Kind = "number", NumberValue = value };
        }

        private static ScriptExpr Str(string value)
        {
            return new ScriptExpr { Kind = "str", Text = value };
        }

        private static ScriptExpr HostCall(string name, params ScriptExpr[] args)
        {
            var expr = new ScriptExpr { Kind = "call", Text = name };
            if (args != null) expr.Args.AddRange(args);
            return expr;
        }

        private static ScriptStmt Call(string name, params ScriptExpr[] args)
        {
            var stmt = new ScriptStmt { Kind = "call", Name = name };
            if (args != null) stmt.Args.AddRange(args);
            return stmt;
        }

        private static SpellScriptDef Script(string id, params ScriptStmt[] cast)
        {
            var script = new SpellScriptDef { Id = id, Name = id };
            script.Cast.AddRange(cast);
            return script;
        }

        private static ScriptStmt Projectile(string kind, double speed)
        {
            return Call(
                "spawn_projectile",
                Str(kind),
                HostCall("cast_x"),
                HostCall("cast_y"),
                HostCall("aim_angle"),
                Num(speed)
            );
        }

        private static ScriptStmt Area(double radius, double damage, string element)
        {
            return Call(
                "damage_area",
                HostCall("cast_x"),
                HostCall("cast_y"),
                Num(radius),
                Num(damage),
                Str(element)
            );
        }

        private static Dictionary<string, SpellScriptDef> BuildBuiltins()
        {
            var map = new Dictionary<string, SpellScriptDef>(StringComparer.Ordinal);
            map["litbolt"] = Script("builtin_lit_bolt", Projectile("bolt", 1200));
            map["litboltsingle"] = Script("builtin_lit_bolt_single", Projectile("bolt", 1400));
            map["litarc"] = Script(
                "builtin_lit_arc",
                Projectile("lit_storm", 700),
                Area(80, 8, "lightning")
            );
            map["flashfire"] = Script(
                "builtin_flash_fire",
                Projectile("fireball", 1000),
                Call("spawn_effect", Str("fire_explosion"), HostCall("cast_x"), HostCall("cast_y"), Num(0), Num(1))
            );
            map["fireball"] = Script("builtin_fireball", Projectile("fireball", 900));
            map["darkcoil"] = Script("builtin_dark_coil", Projectile("seeker", 900));
            map["darkcoilsingle"] = Script("builtin_dark_coil_single", Projectile("seeker", 1100));
            map["darkswarm"] = Script(
                "builtin_dark_swarm",
                Projectile("bolt", 900),
                Area(90, 6, "arcane")
            );
            map["darkswarmsingle"] = Script("builtin_dark_swarm_single", Projectile("bolt", 1100));
            map["poisongas"] = Script("builtin_poison_gas", Projectile("poison_gas", 500));
            map["poisongasinstant"] = Script(
                "builtin_poison_gas_instant",
                Projectile("poison_gas_instant", 0),
                Area(120, 10, "poison")
            );
            map["holyray"] = Script(
                "builtin_holy_ray",
                Call("spawn_effect", Str("holy_ray"), HostCall("cast_x"), HostCall("cast_y"), HostCall("aim_angle"), Num(1)),
                Area(100, 20, "holy")
            );
            map["revive"] = Script("builtin_revive", Call("heal", Num(100)));

            // Consumable and item action effects from item_ext.json fields.actionEffect.
            map["sip"] = Script("builtin_item_sip", Call("apply_buff", Num(15), Num(100)));
            map["crush"] = Script(
                "builtin_item_crush",
                Call("apply_buff", Num(15), Num(100)),
                Call("heal", Num(10))
            );
            map["eat"] = Script("builtin_item_eat", Call("apply_buff", Num(15), Num(80)));
            map["rub"] = Script("builtin_item_rub", Call("apply_buff", Num(8), Num(100)));
            map["enchant"] = Script("builtin_item_enchant", Call("apply_buff", Num(8), Num(100)));
            map["stomp"] = Script(
                "builtin_item_stomp",
                Area(140, 20, "blunt"),
                Call("spawn_effect", Str("stomp"), HostCall("cast_x"), HostCall("cast_y"), Num(0), Num(1))
            );
            map["callinghorn"] = Script("builtin_item_calling_horn", Call("play_sound", Str("horn")));
            map["willhorn"] = Script(
                "builtin_item_will_horn",
                Call("play_sound", Str("horn")),
                Call("apply_buff", Num(16), Num(30))
            );
            map["coopbell"] = Script("builtin_item_coop_bell", Call("play_sound", Str("bell")));
            map["torch"] = Script("builtin_item_torch", Call("apply_buff", Num(19), Num(1)));
            map["eggwrath"] = Script("builtin_item_egg_wrath", Projectile("fireball", 900));
            map["crystalsphere"] = Script(
                "builtin_item_crystal_sphere",
                Projectile("starfall", 400),
                Area(150, 15, "arcane")
            );
            map["bellreturn"] = Script(
                "builtin_item_bell_return",
                Call("play_sound", Str("bell")),
                Call("teleport", HostCall("respawn_x"), HostCall("respawn_y"))
            );
            map["bottlemsg"] = Script("builtin_item_bottle_msg", Call("play_sound", Str("bottle")));
            map["bloodpot"] = Script(
                "builtin_item_blood_pot",
                Call(
                    "damage_area",
                    HostCall("cast_x"),
                    HostCall("cast_y"),
                    Num(140),
                    Num(10),
                    Str("arcane")
                ),
                Call(
                    "apply_defiled",
                    HostCall("cast_x"),
                    HostCall("cast_y"),
                    Num(140),
                    Num(30)
                )
            );
            map["waterpot"] = Script(
                "builtin_item_water_pot",
                Call("throw_projectile", Str("waterpot"))
            );
            map["firepot"] = Script(
                "builtin_item_fire_pot",
                Call("throw_projectile", Str("firepot"))
            );
            map["grenado"] = Script(
                "builtin_item_grenado",
                Call("throw_projectile", Str("grenado"))
            );
            map["litpod"] = Script(
                "builtin_item_lit_pod",
                Projectile("lit_storm", 700),
                Area(80, 8, "lightning")
            );
            map["firedagger"] = Script(
                "builtin_item_fire_dagger",
                Call("throw_projectile", Str("firedagger"))
            );
            map["poisondagger"] = Script(
                "builtin_item_poison_dagger",
                Call("throw_projectile", Str("poisondagger"))
            );
            map["creedpoisondagger"] = Script(
                "builtin_item_creed_poison_dagger",
                Call("throw_projectile", Str("creedpoisondagger"))
            );
            map["dagger"] = Script(
                "builtin_item_dagger",
                Call("throw_projectile", Str("dagger"))
            );
            map["flyingaxe"] = Script(
                "builtin_item_flying_axe",
                Call("throw_projectile", Str("flyingaxe"))
            );
            map["firestar"] = Script("builtin_item_fire_star", Projectile("fireball", 900));
            map["potato"] = Script(
                "builtin_item_potato",
                Call("throw_projectile", Str("potato"))
            );
            map["expungeenchant"] = Script("builtin_item_expunge_enchant", Call("expunge_enchant"));
            foreach (var ammoEntry in new[]
            {
                new[] { "arrow", "10" }, new[] { "arrowfire", "12" },
                new[] { "arrowpoison", "14" }, new[] { "arrowsteel", "10" },
                new[] { "bolt", "10" }, new[] { "boltfire", "12" },
                new[] { "boltpoison", "14" }, new[] { "darkarrows", "17" },
                new[] { "flintshot", "10" }, new[] { "flintshotlit", "13" },
                new[] { "flintshotpoison", "14" },
            })
            {
                string ammoName = ammoEntry[0];
                int elementFlag = int.Parse(ammoEntry[1]);
                map[ammoName] = Script(
                    "builtin_ammo_" + ammoName,
                    Call(
                        "spawn_arrow",
                        HostCall("cast_x"),
                        HostCall("cast_y"),
                        HostCall("aim_angle"),
                        Num(1200),
                        HostCall("ammo_flags_with", Num(elementFlag))
                    )
                );
            }
            for (int icon = 1; icon <= 28; icon++)
            {
                map["icon_" + icon] = Script(
                    "builtin_icon_" + icon,
                    Call("claim_sanctuary", Num(icon)),
                    Call(
                        "spawn_effect",
                        Str("sanctuary_claim"),
                        HostCall("cast_x"),
                        HostCall("cast_y"),
                        Num(0),
                        Num(1)
                    )
                );
            }
            map["dragonfire"] = Script("builtin_dragon_fire", Projectile("great_fireball", 800));
            map["wildfire"] = Script("builtin_wild_fire", Projectile("great_fireball", 800));
            map["litball"] = Script("builtin_lit_ball", Projectile("lit_storm", 700));
            map["litbarrage"] = Script("builtin_lit_barrage", Projectile("lit_storm", 800));
            map["litstorm"] = Script("builtin_lit_storm", Projectile("great_storm", 600));
            map["flamebarrage"] = Script("builtin_flame_barrage", Projectile("fireball", 900));
            map["darkreach"] = Script("builtin_dark_reach", Projectile("seeker", 800));
            map["flameguardian"] = Script("builtin_flame_guardian", Projectile("fireball", 700));
            map["flameorbiters"] = Script("builtin_flame_orbiters", Projectile("fireball", 500));
            map["holyorbiters"] = Script("builtin_holy_orbiters", Projectile("bolt", 500));
            map["guardianblade"] = Script("builtin_guardian_blade", Projectile("bolt", 800));
            map["staticgeist"] = Script("builtin_static_geist", Projectile("lit_storm", 600));
            return map;
        }
    }

    /// <summary>Runs built-in item action effects in the same ScriptVm host as spell casts.</summary>
    [HarmonyPatch]
    public static class ItemActionEffectPatch
    {
        [HarmonyPatch(typeof(PlayerInv), "FireUseItem", new[] { typeof(Character), typeof(LootDef) })]
        [HarmonyPrefix]
        private static bool FireUseItemPrefix(PlayerInv __instance, Character c, LootDef lDef, ref bool __result)
        {
            if (c == null || lDef == null) return true;
            SpellScriptDef script = ActionEffectLibrary.GetItemScript(lDef.name);
            if (script == null) return true;
            AffixEffects.ApplyPotionAffixes(c, lDef.name);
            try
            {
                var host = new SaS1SpellHost(c, c.loc, default(Vector2), -1);
                SpellEventPatch.RunEvent(-1, () => new ScriptVm(script, host).RunEvent("cast"));
                __result = true;
            }
            catch (Exception ex)
            {
                Plugin.Instance?.Log.LogError("[ActionEffect] Item effect failed for " + lDef.name + ": " + ex);
                __result = false;
            }
            return false;
        }
    }
}
