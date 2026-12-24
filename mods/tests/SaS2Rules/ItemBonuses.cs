using System.Collections.Generic;
using SaS2Resalter;

internal static partial class Program
{
    private static void ItemBonusTests()
    {
        var rules = ItemBonusRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"items\":{\"ring\":{\"affixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"lvl * 2\"},{\"eid\":\"MULT_ALL_TYPE_ATK\",\"value\":\"0.1\"}," +
            "{\"eid\":\"MULT_STAM_COST\",\"value\":\"-0.25\"},{\"eid\":\"NONE\",\"value\":\"1\"},{\"eid\":\"MULT_NOT_A_BONUS\",\"value\":\"1\"}," +
            "{\"eid\":\"ADD_MAX_SP\",\"value\":\"xhp\"}]},\"helm\":{\"affixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"5\"}," +
            "{\"eid\":\"ADD_ELEM_DEF\",\"value\":\"3\"}]},\"plain\":{\"fields\":{\"x\":1}}}}")));
        var context = new Dictionary<string, double> { { "lvl", 10 } };
        var worn = new List<string> { "ring", "helm" };
        Check(rules.Has("ring") && !rules.Has("plain") && !rules.Has(null), "items with bonuses");
        Check(rules.Total(worn, 13, context) == 25f, "items add up and expressions evaluate");
        Check(rules.Total(worn, 0, context) == 10f && rules.Total(worn, 26, context) == 10f && rules.Total(worn, 34, context) == 10f, "all damage");
        Check(rules.Total(worn, 3, context) == 25f, "negative stamina cost is a reduction");
        Check(rules.Total(worn, 19, context) == 3f && rules.Total(worn, 21, context) == 0f, "elemental defense");
        Check(rules.Total(worn, 15, context) == 0f, "derived keyword rejected");
        Check(rules.Errors.Count == 2, "unsupported id and keyword reported");
        var triggers = ItemBonusRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"items\":{\"ring\":{\"affixes\":[{\"eid\":\"ADD_HP_KILL\",\"value\":\"3\"},{\"eid\":\"ADD_SP_HIT_PERCENT\",\"value\":\"0.5\"}," +
            "{\"eid\":\"ADD_POISON_GETHIT\",\"value\":\"2\"},{\"eid\":\"ADD_GOLD_PARRY\",\"value\":\"1\"}]}}}")));
        var ring = new List<string> { "ring" };
        Check(triggers.Errors.Count == 0, "trigger ids are known");
        Check(triggers.Total(ring, ItemBonusRules.Field(ItemBonusRules.Trigger.Kill, ItemBonusRules.Gain.Health), context) == 3f, "kill heal");
        Check(triggers.Total(ring, ItemBonusRules.Field(ItemBonusRules.Trigger.Hit, ItemBonusRules.Gain.StaminaPercent), context) == 0.5f, "hit percent");
        Check(triggers.Uses(ItemBonusRules.Field(ItemBonusRules.Trigger.GetHit, ItemBonusRules.Gain.EnemyPoison)) &&
            triggers.Uses(ItemBonusRules.Field(ItemBonusRules.Trigger.Parry, ItemBonusRules.Gain.Silver)) &&
            !triggers.Uses(ItemBonusRules.Field(ItemBonusRules.Trigger.Block, ItemBonusRules.Gain.Health)), "used triggers");
        var sheet = CharacterSheetRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"groups\":{\"charAffixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"4\"},{\"eid\":\"NONE\",\"value\":\"0\"}]}}")));
        var total = 0.0;
        sheet.Bonuses.Sum(13, context, ref total);
        Check(total == 4.0 && sheet.Errors.Count == 0, "character bonuses");
        var skills = SkillRankRules.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"nodes\":{\"str\":{\"affixes\":[{\"rank\":2,\"eid\":\"ADD_MAX_HP\",\"value\":\"10\"},{\"rank\":1,\"eid\":\"ADD_MAX_HP\",\"value\":\"1\"}]}," +
            "\"str@7\":{\"max_level\":8,\"affixes\":[{\"eid\":\"ADD_MAX_HP\",\"value\":\"100\"}]}}}")));
        double Skill(int index, int rank)
        {
            var sum = 0.0;
            skills.Sum("str", index, rank, 13, context, ref sum);
            return sum;
        }

        Check(Skill(3, 0) == 0.0 && Skill(3, 1) == 1.0 && Skill(3, 2) == 11.0, "rows start at their rank");
        Check(Skill(7, 1) == 100.0 && skills.Max("str", 7) == 8, "an indexed node entry wins");
        var potion = BonusTable.Parse(MiniJson.AsArray(MiniJson.Parse(
            "[{\"eid\":\"ADD_MAX_HP\",\"value\":\"1\",\"duration\":\"lvl * 2\"},{\"eid\":\"ADD_MAX_MP\",\"value\":\"1\",\"duration\":\"0\"}]")), "p", new List<string>());
        Check(potion.Duration(context) == BonusTable.DefaultDuration, "a row without a duration lasts the default");
        context["lvl"] = 40;
        Check(potion.Duration(context) == 80f, "the longest row sets the duration");
        context["lvl"] = 10;
        var shots = ProjectileSet.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"projectiles\":{\"player:arrow\":{\"side\":\"player\",\"particle\":17,\"flags\":0,\"damage\":2,\"element\":\"fire\",\"pierce\":\"pierce\",\"pierce_kept\":0.5}}," +
            "\"custom\":{\"Frost Bolt\":{\"particle\":17,\"flags\":2}}}")));
        Check(shots.Match(true, 17, 0) != null && shots.Match(true, 17, 2) == null && shots.Match(false, 17, 0) == null, "projectile match by side and kind");
        var grouped = ProjectileSet.Parse(MiniJson.AsObject(MiniJson.Parse(
            "{\"projectiles\":{\"player:blast\":{\"side\":\"player\",\"particle\":30,\"damage\":2,\"element\":\"fire\"}}," +
            "\"members\":{\"player:blast/item:rune\":{\"side\":\"player\",\"particle\":30,\"base\":\"player:blast\",\"source\":\"item:rune\",\"damage\":5}," +
            "\"enemy:arrow/monster:archer\":{\"side\":\"enemy\",\"particle\":17,\"flags\":0,\"base\":\"enemy:arrow\",\"source\":\"monster:archer\",\"speed\":3}}}")));
        var rune = grouped.Match(true, 30, 7, "item:rune");
        Check(rune.Damage == 5f && rune.Element == "fire", "a member keeps what it does not change from its group");
        Check(grouped.Match(true, 30, 7, "item:other").Damage == 2f && grouped.Match(true, 30, 7).Damage == 2f, "other items use the group");
        Check(grouped.Match(false, 17, 0, "monster:archer").Speed == 3f && grouped.Match(false, 17, 0, "monster:other") == null, "a member works without a group rule");
        Check(shots.FindCustom("frost_bolt") != null, "custom projectile names ignore punctuation");
        var values = new[] { 10f, 0f, 6f, 0f, 0f, 0f };
        ProjectileSet.ApplyDamage(values, shots.Match(true, 17, 0), 1);
        Check(values[1] == 16f && values[0] == 0f && values[2] == 0f, "damage moves to the element and scales, halved on the second target");
        var withShot = ItemBonusRules.Parse(MiniJson.AsObject(MiniJson.Parse("{\"items\":{\"bow\":{\"fields\":{\"shoots\":\"Frost Bolt\"}}}}")));
        Check(withShot.Shoots("bow") == "Frost Bolt" && withShot.Shoots("other") == null, "shoots field");
        Check(ItemBonusRules.Apply(16, 30f, 90f) == 100f, "reduction cap");
        Check(ItemBonusRules.Apply(0, 0f, -500f) == -100f, "multiplier floor");
        Check(ItemBonusRules.Apply(18, 5f, -500f) == -495f && ItemBonusRules.Apply(16, 30f, 0f) == 30f, "flat and unchanged");
    }
}
