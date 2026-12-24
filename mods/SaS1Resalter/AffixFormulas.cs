using System;

namespace SaS1Resalter
{
    /// <summary>
    /// Pure calculation helpers for the remaining affix and rule hooks. Kept free of game types
    /// so the RulesVectors test runner can verify the formulas without loading the game.
    /// </summary>
    internal static class AffixFormulas
    {
        public static double AttackDamageMultiplier(
            bool melee,
            bool ranged,
            bool thrown,
            double allType,
            double typeBonus,
            double meleeBonus,
            double rangedBonus,
            double throwBonus
        )
        {
            double mult = allType + typeBonus;
            if (melee) mult += meleeBonus;
            else if (ranged) mult += rangedBonus;
            else if (thrown) mult += throwBonus;
            return 1.0 + mult;
        }

        public static double CritChance(double affixChance)
        {
            if (affixChance <= 0.0) return 0.0;
            return affixChance > 1.0 ? 1.0 : affixChance;
        }

        public static double CritDamageMultiplier(double critDamage, bool crit)
        {
            if (!crit) return 1.0;
            return 1.0 + critDamage;
        }

        public static float ChargeRatio(float value, float charge, float ratio)
        {
            float clamped = charge < 0f ? 0f : charge > 1f ? 1f : charge;
            if (clamped <= 0f) return value;
            return value * (1f + clamped * (ratio - 1f));
        }

        public static float BowArrowSpeed(float baseSpeed, float charge, float distanceRatio)
        {
            float clamped = charge < 0f ? 0f : charge > 1f ? 1f : charge;
            if (clamped <= 0f) return baseSpeed;
            return baseSpeed * (1f + clamped * (distanceRatio - 1f));
        }

        public static float BigHitReduction(
            float poiseFactor,
            float weightFactor,
            float poiseRatio,
            float weightRatio
        )
        {
            float poise = Clamp01(poiseFactor) * Math.Max(0f, poiseRatio);
            float weight = Clamp01(weightFactor) * Math.Max(0f, weightRatio);
            float reduction = poise > weight ? poise : weight;
            return reduction > 1f ? 1f : reduction;
        }

        public static float WoundOrFatigueLimit(float baseLossRatio, float barMultiplier)
        {
            float remaining = (1f - Clamp01(baseLossRatio)) * Math.Max(0f, barMultiplier);
            if (remaining > 1f) remaining = 1f;
            return 1f - remaining;
        }

        public static float DiminishingRatio(float baseRatio, float dimCost)
        {
            if (dimCost <= 0f) return baseRatio;
            return baseRatio / (1f + dimCost);
        }

        public static int BarrageLimit(int baseLimit, double multiplier)
        {
            if (multiplier <= 0.0) return baseLimit;
            int limit = (int)Math.Round(baseLimit * (1.0 + multiplier), MidpointRounding.AwayFromZero);
            return limit < 1 ? 1 : limit;
        }

        public static float BlockStaminaOverflowDamage(
            float damage,
            float stamina,
            float overflowRatio,
            out float newStamina
        )
        {
            if (damage <= 0f)
            {
                newStamina = stamina;
                return 0f;
            }
            float available = stamina < 0f ? 0f : stamina;
            if (available >= damage)
            {
                newStamina = available - damage;
                return 0f;
            }
            float overflow = damage - available;
            newStamina = 0f;
            if (overflowRatio < 0f) overflowRatio = 0f;
            return overflow * overflowRatio;
        }

        public static float BlockStaminaCost(float poiseCost, float multiplier, float baseCost)
        {
            return poiseCost * (multiplier * 0.5f) + baseCost;
        }

        /// <summary>
        /// Share of a blocked hit's stagger a shield absorbs. With shields adding to defense the stability is a defense value against the poise divisor, otherwise a percentage.
        /// </summary>
        public static float ShieldStability(float stability, bool addsDefense, float divisor)
        {
            if (stability <= 0f) return 0f;
            if (addsDefense) return stability / (stability + Math.Max(0f, divisor));
            return Clamp01(stability / 100f);
        }

        /// <summary>
        /// Equippable result (0 no, 1 two handed only, 2 either) after an item_ext one handed requirement of "never" or "twohand".
        /// </summary>
        public static int OneHandedRequirement(int equippable, string requiredSkill)
        {
            if (equippable == 0) return 0;
            if (string.Equals(requiredSkill, "never", StringComparison.OrdinalIgnoreCase)) return 1;
            if (string.Equals(requiredSkill, "twohand", StringComparison.OrdinalIgnoreCase)) return 2;
            return equippable;
        }

        private static float Clamp01(float value)
        {
            if (value < 0f) return 0f;
            if (value > 1f) return 1f;
            return value;
        }

        /// <summary>The middle of a "min,max" text, or a plain number.</summary>
        public static float RangeMiddle(object value)
        {
            var text = value as string;
            if (text == null) return (float)MiniJson.Num(value, 0.0);
            float total = 0f;
            int count = 0;
            foreach (var part in text.Split(','))
            {
                float number;
                if (!float.TryParse(part.Trim(), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out number))
                    continue;
                total += number;
                count++;
            }
            return count == 0 ? 0f : total / count;
        }
    }
}
