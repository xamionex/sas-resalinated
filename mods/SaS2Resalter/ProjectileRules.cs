using System;
using System.Collections.Generic;

namespace SaS2Resalter
{
    public enum PierceMode
    {
        FollowWeapon,
        Pierce,
        Never
    }

    public sealed class ProjectileEffect
    {
        /// <summary>area, effect, sound or heal.</summary>
        public string Type = "";
        public string Name = "";
        public string Element = "fire";
        public float Radius;
        public float Damage;
        public float Amount;
    }

    public sealed class ProjectileEntry
    {
        public string Id = "";
        public bool Custom;
        public bool PlayerSide = true;
        public int Particle = -1;
        /// <summary>The particle's aux value this entry matches, which picks the kind of a ranged shot. Null matches any.</summary>
        public int? Flags;
        /// <summary>The one item or monster a member entry is about, as "item:name" or "monster:name".</summary>
        public string Source = "";
        public float? Speed;
        public float? Gravity;
        public float BaseGravity;
        public float? Lifetime;
        public float? Size;
        public float? Damage;
        public string Element = "";
        public PierceMode Pierce = PierceMode.FollowWeapon;
        public float PierceKept = 1f;
        public List<ProjectileEffect> OnHit = new List<ProjectileEffect>();
        public List<ProjectileEffect> OnExpire = new List<ProjectileEffect>();

        // Custom projectiles only.
        public int SpawnFlags;
        public float BaseSpeed = 1000f;
        public string Layer = "normal";
        public string ScriptId = "";
    }

    /// <summary>Parsed rules/projectiles.json and the math applied to live projectiles. No game types.</summary>
    public sealed class ProjectileSet
    {
        public const string File = "rules/projectiles.json";

        public readonly List<ProjectileEntry> Builtins = new List<ProjectileEntry>();
        public readonly Dictionary<string, ProjectileEntry> Custom =
            new Dictionary<string, ProjectileEntry>(StringComparer.OrdinalIgnoreCase);

        /// <summary>Rules for one item or monster of a built in, already filled up with the rule of the built in.</summary>
        public readonly List<ProjectileEntry> Members = new List<ProjectileEntry>();

        public bool IsEmpty => Builtins.Count == 0 && Custom.Count == 0 && Members.Count == 0;

        /// <summary>The override for a spawned particle. The rule of its item or monster wins over the shared one.</summary>
        public ProjectileEntry Match(bool playerSide, int particle, int flags, string source = null)
        {
            if (!string.IsNullOrEmpty(source))
            {
                var member = Match(Members, playerSide, particle, flags, source);
                if (member != null) return member;
            }
            return Match(Builtins, playerSide, particle, flags, "");
        }

        // Exact flags win over any flags.
        private static ProjectileEntry Match(List<ProjectileEntry> entries, bool playerSide, int particle, int flags, string source)
        {
            ProjectileEntry any = null;
            foreach (var entry in entries)
            {
                if (entry.Source != source) continue;
                if (entry.PlayerSide != playerSide || entry.Particle != particle) continue;
                if (!entry.Flags.HasValue) any = entry;
                else if (entry.Flags.Value == flags) return entry;
            }
            return any;
        }

        /// <summary>A custom projectile by name, ignoring case and punctuation like action effect names.</summary>
        public ProjectileEntry FindCustom(string name)
        {
            string key = Normalize(name);
            if (key.Length == 0) return null;
            foreach (var pair in Custom)
                if (Normalize(pair.Key) == key) return pair.Value;
            return null;
        }

        public static string Normalize(string name)
        {
            if (string.IsNullOrEmpty(name)) return "";
            var chars = new List<char>(name.Length);
            foreach (char c in name)
                if (char.IsLetterOrDigit(c)) chars.Add(char.ToLowerInvariant(c));
            return new string(chars.ToArray());
        }

        public static ProjectileSet Parse(Dictionary<string, object> root)
        {
            var set = new ProjectileSet();
            if (root == null) return set;
            var builtins = MiniJson.AsObject(MiniJson.Field(root, "projectiles"));
            if (builtins != null)
                foreach (var pair in builtins)
                {
                    var entry = ParseEntry(pair.Key, MiniJson.AsObject(pair.Value), false);
                    if (entry != null) set.Builtins.Add(entry);
                }
            var members = MiniJson.AsObject(MiniJson.Field(root, "members"));
            if (members != null)
                foreach (var pair in members)
                {
                    var own = MiniJson.AsObject(pair.Value);
                    string source = MiniJson.Str(MiniJson.Field(own, "source"), "");
                    if (own == null || source.Length == 0) continue;
                    // Fields the member does not set come from its built in.
                    var shared = builtins == null ? null : MiniJson.AsObject(MiniJson.Field(builtins, MiniJson.Str(MiniJson.Field(own, "base"), "")));
                    var merged = shared == null ? new Dictionary<string, object>() : new Dictionary<string, object>(shared);
                    foreach (var field in own) merged[field.Key] = field.Value;
                    var entry = ParseEntry(pair.Key, merged, false);
                    if (entry == null) continue;
                    entry.Source = source;
                    set.Members.Add(entry);
                }
            var custom = MiniJson.AsObject(MiniJson.Field(root, "custom"));
            if (custom != null)
                foreach (var pair in custom)
                {
                    var entry = ParseEntry(pair.Key, MiniJson.AsObject(pair.Value), true);
                    if (entry != null) set.Custom[pair.Key] = entry;
                }
            return set;
        }

        private static float? Optional(Dictionary<string, object> obj, string key)
        {
            object value = MiniJson.Field(obj, key);
            if (value == null) return null;
            return (float)MiniJson.Num(value);
        }

        private static ProjectileEntry ParseEntry(string id, Dictionary<string, object> obj, bool custom)
        {
            if (obj == null) return null;
            int particle = (int)MiniJson.Num(MiniJson.Field(obj, "particle"), -1);
            if (particle < 0) return null;
            var entry = new ProjectileEntry
            {
                Id = id,
                Custom = custom,
                PlayerSide = MiniJson.Str(MiniJson.Field(obj, "side"), "player") != "enemy",
                Particle = particle,
                Speed = Optional(obj, "speed"),
                Gravity = Optional(obj, "gravity"),
                BaseGravity = Optional(obj, "base_gravity") ?? 0f,
                Lifetime = Optional(obj, "lifetime"),
                Size = Optional(obj, "size"),
                Damage = Optional(obj, "damage"),
                Element = MiniJson.Str(MiniJson.Field(obj, "element"), ""),
                PierceKept = Optional(obj, "pierce_kept") ?? 1f,
                SpawnFlags = (int)MiniJson.Num(MiniJson.Field(obj, "spawn_flags"), 0),
                BaseSpeed = Optional(obj, "base_speed") ?? 1000f,
                Layer = MiniJson.Str(MiniJson.Field(obj, "layer"), "normal"),
                ScriptId = MiniJson.Str(MiniJson.Field(obj, "script_id"), ""),
                OnHit = ParseEffects(MiniJson.Field(obj, "on_hit")),
                OnExpire = ParseEffects(MiniJson.Field(obj, "on_expire")),
            };
            float? flags = Optional(obj, "flags");
            if (flags.HasValue) entry.Flags = (int)flags.Value;
            string pierce = MiniJson.Str(MiniJson.Field(obj, "pierce"), "");
            if (pierce == "pierce") entry.Pierce = PierceMode.Pierce;
            else if (pierce == "never") entry.Pierce = PierceMode.Never;
            if (entry.Lifetime.HasValue && entry.Lifetime.Value <= 0f) entry.Lifetime = null;
            return entry;
        }

        private static List<ProjectileEffect> ParseEffects(object value)
        {
            var list = new List<ProjectileEffect>();
            var array = MiniJson.AsArray(value);
            if (array == null) return list;
            foreach (var item in array)
            {
                var obj = MiniJson.AsObject(item);
                if (obj == null) continue;
                list.Add(new ProjectileEffect
                {
                    Type = MiniJson.Str(MiniJson.Field(obj, "type"), ""),
                    Name = MiniJson.Str(MiniJson.Field(obj, "name"), ""),
                    Element = MiniJson.Str(MiniJson.Field(obj, "element"), "fire"),
                    Radius = Optional(obj, "radius") ?? 0f,
                    Damage = Optional(obj, "damage") ?? 0f,
                    Amount = Optional(obj, "amount") ?? 0f,
                });
            }
            return list;
        }

        /// <summary>Index into the game's HitManager.hVals, which follow the defense order, or -1.</summary>
        public static int ElementIndex(string element)
        {
            switch ((element ?? "").ToLowerInvariant())
            {
                case "physical": return 0;
                case "fire": return 1;
                case "cold": return 2;
                case "poison": return 3;
                case "light": return 4;
                case "dark": return 5;
                default: return -1;
            }
        }

        /// <summary>
        /// Scale a hit's damage values and optionally move all of them to one element. pass is the
        /// number of targets this projectile damaged before, used only when it is set to pierce.
        /// </summary>
        public static void ApplyDamage(float[] values, ProjectileEntry entry, int pass)
        {
            float factor = entry.Damage ?? 1f;
            if (entry.Pierce == PierceMode.Pierce && pass > 0) factor *= (float)Math.Pow(entry.PierceKept, pass);
            int element = ElementIndex(entry.Element);
            if (element >= 0 && element < values.Length)
            {
                float total = 0f;
                for (int i = 0; i < values.Length; i++)
                {
                    total += Math.Max(0f, values[i]);
                    values[i] = 0f;
                }
                values[element] = total;
            }
            for (int i = 0; i < values.Length; i++) values[i] *= factor;
        }
    }
}
