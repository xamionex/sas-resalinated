using System;
using System.Collections.Generic;
using Bestiary.monsters;
using Common;
using HarmonyLib;
using LootHero.loot;
using ProjectMage.character;
using ProjectMage.particles;
using ProjectMage.particles.particles;
using ProjectMage.player;
using SaS2Resalter;

internal static partial class Program
{
    /// <summary>Stands in for the game's particles, which need textures and sounds. It can spawn another one like they do.</summary>
    private sealed class StubParticle : BaseParticle
    {
        public Action<Particle> OnInit, OnUpdate;

        public override void Init(Particle p, Vector2 loc, Vector2 traj, float size, float rotation, int flags, int aux, int owner)
        {
            p.exists = true;
            p.size = size;
            p.aux = aux;
            p.owner = owner;
            OnInit?.Invoke(p);
        }

        public override void Update(Particle p, float frameTime) => OnUpdate?.Invoke(p);
    }

    private static void ProjectileMemberCases()
    {
        var loot = LootCatalog.lootDef;
        var players = PlayerMgr.player;
        var characters = CharMgr.character;
        var particles = ParticleCatalog.particle;
        var monsters = MonsterCatalog.monsterDef;
        LootCatalog.lootDef = new List<LootDef>();
        foreach (var name in new[] { "rune", "other_rune", "bow" })
        {
            var def = Blank<LootDef>();
            def.name = name;
            LootCatalog.lootDef.Add(def);
        }
        MonsterCatalog.monsterDef = new List<MonsterDef>();
        foreach (var name in new[] { "archer", "goblin" })
        {
            var def = Blank<MonsterDef>();
            def.name = name;
            MonsterCatalog.monsterDef.Add(def);
        }

        var player = Blank<Player>();
        var equipment = Blank<PlayerEquipment>();
        AccessTools.Field(typeof(PlayerEquipment), "p").SetValue(equipment, player);
        player.equipment = equipment;
        player.upgrades = Blank<PlayerUpgrades>();
        var item = Blank<PlayerItem>();
        item.lootIdx = 2;
        equipment.invItem = new List<PlayerItem> { item };
        equipment.equippedItem = new int[31];
        for (var i = 0; i < 31; i++) equipment.equippedItem[i] = i == 6 ? 0 : -1;
        PlayerMgr.player = new[] { player };
        var hero = Blank<Character>();
        hero.exists = true;
        hero.playerIdx = 0;
        hero.monsterIdx = -1;
        var foe = Blank<Character>();
        foe.exists = true;
        foe.playerIdx = -1;
        foe.ID = 1;
        CharMgr.character = new[] { hero, foe };

        var area = new Particle(0, 4);
        var stream = new Particle(1, 4);
        void Spawn(Particle p, int type, int aux, int owner) =>
            p.Init(type, default(Vector2), default(Vector2), 1f, 0f, 0, aux, owner);
        ParticleCatalog.particle = new BaseParticle[126];
        for (var i = 0; i < ParticleCatalog.particle.Length; i++) ParticleCatalog.particle[i] = new StubParticle();
        // A runic art spawns its projectile at once, and some go through a source that fires later.
        ParticleCatalog.particle[48] = new StubParticle { OnInit = p => { Spawn(area, 26, 0, p.owner); Spawn(stream, 114, 0, p.owner); } };
        var streamed = new Particle(2, 4);
        ParticleCatalog.particle[114] = new StubParticle { OnUpdate = p => Spawn(streamed, 22, 0, p.owner) };

        var runtime = AccessTools.TypeByName("SaS2Resalter.ProjectileRuntime");
        float? Damage(Particle p)
        {
            var tag = AccessTools.Method(runtime, "Get").Invoke(null, new object[] { p });
            return tag == null ? null : ((ProjectileEntry)AccessTools.Field(tag.GetType(), "Entry").GetValue(tag)).Damage;
        }
        float? Shot(int owner, int aux = 0)
        {
            var p = new Particle(3, 4);
            Spawn(p, 17, aux, owner);
            return Damage(p);
        }

        string Member(string side, int particle, string group, string source, int damage) =>
            $"\"{group}/{source}\":{{\"side\":\"{side}\",\"particle\":{particle},\"base\":\"{group}\",\"source\":\"{source}\",\"damage\":{damage}}}";
        Write("rules/projectiles.json",
            "{\"schema_version\":1,\"projectiles\":{\"player:area\":{\"side\":\"player\",\"particle\":26,\"damage\":2,\"size\":3}," +
            "\"enemy:arrow\":{\"side\":\"enemy\",\"particle\":17,\"damage\":2}},\"members\":{" +
            Member("player", 26, "player:area", "item:rune", 5) + "," + Member("player", 22, "player:stream", "item:rune", 7) + "," +
            Member("player", 17, "player:arrow", "item:bow", 4) + "," + Member("enemy", 17, "enemy:arrow", "monster:archer", 9) + "}}");

        hero.chargeLootIdx = 0;
        Spawn(new Particle(4, 4), 48, 0, 0);
        // The rune can change before the source particle fires.
        hero.chargeLootIdx = 1;
        stream.Update(0.1f);
        Check(Damage(area) == 5f && area.size == 3f, "a rune uses its own rule and the rest of the shared one");
        Check(Damage(streamed) == 7f, "a stream still belongs to the rune that started it");
        Spawn(new Particle(4, 4), 48, 0, 0);
        stream.Update(0.1f);
        Check(Damage(area) == 2f && Damage(streamed) == null, "another rune uses only the shared rule");
        Check(Shot(0) == 4f, "a bow uses its own rule");
        item.lootIdx = 0;
        Check(Shot(0) == null, "another bow does not");
        foe.monsterIdx = 0;
        Check(Shot(1) == 9f, "a monster uses its own rule");
        foe.monsterIdx = 1;
        Check(Shot(1) == 2f, "another monster uses the shared rule");
        Delete("rules/projectiles.json");
        Check(Shot(1) == null, "projectiles are untouched without the file");

        LootCatalog.lootDef = loot;
        PlayerMgr.player = players;
        CharMgr.character = characters;
        ParticleCatalog.particle = particles;
        MonsterCatalog.monsterDef = monsters;
    }
}
