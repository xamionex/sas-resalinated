using System;
using System.Collections.Generic;
using HarmonyLib;
using ProjectTower.sanctuary;

namespace SaS1Resalter
{
    /// <summary>
    /// Applies rules/creeditems.json after Creeds.Init. The save format stores four creed
    /// consumable unlock rows per creed, so only four consumable slots are applied.
    /// </summary>
    [HarmonyPatch]
    public static class CreedItemsPatch
    {
        private const int MaxConsumables = 4;

        [HarmonyPatch(typeof(Creeds), nameof(Creeds.Init))]
        [HarmonyPostfix]
        private static void InitPostfix()
        {
            Apply();
        }

        public static void Apply()
        {
            var root = SidecarConfigLoader.ReadObject("rules/creeditems.json", 1);
            var creeds = MiniJson.AsObject(MiniJson.Field(root, "creeds"));
            var defs = Creeds.creedDef;
            if (creeds == null || defs == null) return;
            foreach (var pair in creeds)
            {
                var entry = MiniJson.AsObject(pair.Value);
                if (entry == null) continue;
                int id = (int)MiniJson.Num(MiniJson.Field(entry, "id"), 0);
                if (id <= 0)
                {
                    int parsed;
                    if (int.TryParse(pair.Key, out parsed)) id = parsed;
                }
                if (id <= 0 || id >= defs.Length) continue;
                var current = defs[id];
                if (current.consumable == null || current.ID <= 0) continue;

                var altMonsterStr = MiniJson.Field(entry, "alt_monster_str") as string;
                if (altMonsterStr != null) current.altMonsterStr = altMonsterStr;

                var consumables = MiniJson.AsArray(MiniJson.Field(entry, "consumables"));
                if (consumables != null)
                {
                    var updated = new string[MaxConsumables];
                    for (int i = 0; i < MaxConsumables; i++)
                    {
                        updated[i] = i < current.consumable.Length
                            ? current.consumable[i]
                            : string.Empty;
                    }
                    int count = Math.Min(MaxConsumables, consumables.Count);
                    for (int i = 0; i < count; i++)
                    {
                        var value = consumables[i] as string;
                        if (value != null) updated[i] = value;
                    }
                    current.consumable = updated;
                }
                defs[id] = current;
            }
        }
    }
}
