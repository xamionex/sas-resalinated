using System;
using System.IO;

namespace SaS1Resalter.RulesVectors
{
    /// <summary>Checks the projectile rules against the sidecar the editor writes.</summary>
    internal static class ProjectileChecks
    {
        private static int _failures;

        private static void Check(bool ok, string what)
        {
            if (ok) return;
            _failures++;
            Console.WriteLine("FAIL projectiles: " + what);
        }

        private static bool Near(float a, float b)
        {
            return Math.Abs(a - b) < 0.001f;
        }

        public static int Run(string path)
        {
            _failures = 0;
            var set = ProjectileSet.Parse(MiniJson.AsObject(MiniJson.Parse(File.ReadAllText(path))));
            Check(set.Builtins.Count == 2 && set.Custom.Count == 1, "entry counts");

            var arrow = set.Match(true, 11, 12);
            Check(arrow != null && Near(arrow.Speed.Value, 1.5f) && Near(arrow.Gravity.Value, 100f)
                && Near(arrow.BaseGravity, 500f) && Near(arrow.Lifetime.Value, 2f) && Near(arrow.Size.Value, 1.5f),
                "player flame arrow values");
            Check(arrow.Pierce == PierceMode.Pierce && Near(arrow.PierceKept, 0.5f), "pierce");
            Check(arrow.OnHit.Count == 2 && arrow.OnHit[0].Type == "area" && Near(arrow.OnHit[0].Radius, 100f)
                && arrow.OnExpire.Count == 2 && arrow.OnExpire[0].Name == "frost_bolt", "effects");
            Check(set.Match(false, 11, 12) == null, "sides are separate");
            Check(set.Match(true, 11, 10) == null, "flags must match");

            var bolt = set.Match(false, 117, 3);
            Check(bolt != null && bolt.Pierce == PierceMode.Never && !bolt.Speed.HasValue, "any flags entry");

            var custom = set.FindCustom("Frost Bolt");
            Check(custom != null && custom.Id == "frost_bolt" && custom.SpawnFlags == 10
                && Near(custom.BaseSpeed, 1200f) && custom.ScriptId == "projectile_frost_bolt", "custom projectile");
            Check(set.FindCustom("fireball") == null && set.FindCustom("") == null, "unknown custom");

            var values = new float[10];
            values[0] = 10f;
            values[6] = 30f;
            ProjectileSet.ApplyDamage(values, arrow, 0);
            Check(Near(values[3], 80f) && Near(values[0], 0f) && Near(values[6], 0f), "element and damage");
            values = new float[10];
            values[0] = 10f;
            ProjectileSet.ApplyDamage(values, arrow, 2);
            Check(Near(values[3], 5f), "damage kept per extra target");

            Check(ProjectileSet.ElementIndex("fire") == 2 && ProjectileSet.ElementIndex("lightning") == 3
                && ProjectileSet.ElementIndex("poison") == 5 && ProjectileSet.ElementIndex("holy") == 8
                && ProjectileSet.ElementIndex("") == -1, "element indices");

            // Doubling a lifetime halves how much of the countdown each update really takes.
            float frame = 1f, step = 0.1f;
            frame += ProjectileSet.LifetimeCorrection(step, 2f);
            frame -= step;
            Check(Near(frame, 0.95f), "lifetime correction");

            Check(ProjectileSet.Parse(null).IsEmpty, "missing file");
            if (_failures == 0) Console.WriteLine("Projectile checks passed");
            return _failures;
        }
    }
}
