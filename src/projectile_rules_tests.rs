use super::*;

/// The same file is parsed by the loader's RulesVectors checks.
const FIXTURE: &str = include_str!("../tests/fixtures/projectile_rules.json");

fn sample() -> ProjectilesFile {
    let mut file = ProjectilesFile::default();
    let arrow = builtin("player:arrow_flame").unwrap();
    let mut settings = arrow.settings();
    settings.speed = Some(1.5);
    settings.gravity = Some(100.0);
    settings.base_gravity = Some(arrow.gravity);
    settings.lifetime = Some(2.0);
    settings.size = Some(1.5);
    settings.damage = Some(2.0);
    settings.element = "lightning".into();
    settings.pierce = Pierce::Pierce;
    settings.pierce_kept = Some(0.5);
    settings.on_hit = vec![
        Effect::Area {
            radius: 100.0,
            damage: 10.0,
            element: "fire".into(),
        },
        Effect::Sound {
            name: "explode".into(),
        },
    ];
    settings.on_expire = vec![
        Effect::Effect {
            name: "frost_bolt".into(),
        },
        Effect::Heal { amount: 5.0 },
    ];
    file.projectiles.insert(arrow.id.into(), settings);

    let mut never = builtin("enemy:bolt").unwrap().settings();
    never.pierce = Pierce::Never;
    file.projectiles.insert("enemy:bolt".into(), never);

    let mut custom = builtin("player:bolt").unwrap().clone_settings(None);
    custom.speed = Some(0.5);
    custom.script_id = "projectile_frost_bolt".into();
    file.custom.insert("frost_bolt".into(), custom);
    file
}

#[test]
fn sidecar_matches_the_fixture_the_loader_reads() {
    let written: serde_json::Value = serde_json::from_slice(&sample().to_bytes().unwrap()).unwrap();
    let expected: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(written, expected);
    assert_eq!(ProjectilesFile::from_bytes(FIXTURE.as_bytes()).unwrap(), sample());
}

#[test]
fn only_changed_values_are_written() {
    let mut file = ProjectilesFile::default();
    let arrow = builtin("player:arrow").unwrap();
    file.projectiles.insert(arrow.id.into(), arrow.settings());
    let text = String::from_utf8(file.to_bytes().unwrap()).unwrap();
    assert!(!text.contains("player:arrow"), "{text}");

    file.projectiles.get_mut(arrow.id).unwrap().pierce = Pierce::Pierce;
    let value: serde_json::Value = serde_json::from_slice(&file.to_bytes().unwrap()).unwrap();
    assert_eq!(
        value["projectiles"]["player:arrow"],
        serde_json::json!({"side": "player", "particle": 11, "flags": 10, "pierce": "pierce"})
    );
}

#[test]
fn later_presets_win_field_by_field() {
    let arrow = builtin("player:arrow").unwrap();
    let mut first = ProjectilesFile::default();
    let mut settings = arrow.settings();
    settings.speed = Some(2.0);
    settings.damage = Some(3.0);
    first.projectiles.insert(arrow.id.into(), settings);
    let mut second = ProjectilesFile::default();
    let mut settings = arrow.settings();
    settings.damage = Some(0.5);
    second.projectiles.insert(arrow.id.into(), settings);

    let mut merged = ProjectilesFile::default();
    merged.merge(&first);
    merged.merge(&second);
    assert_eq!(merged.projectiles[arrow.id].speed, Some(2.0));
    assert_eq!(merged.projectiles[arrow.id].damage, Some(0.5));
}

#[test]
fn writing_an_empty_file_removes_the_old_one() {
    let dir = std::env::temp_dir().join(format!("resalinated-projectiles-{}", std::process::id()));
    write(&dir, &sample()).unwrap();
    assert!(dir.join(PROJECTILES_FILE).exists());
    write(&dir, &ProjectilesFile::default()).unwrap();
    assert!(!dir.join(PROJECTILES_FILE).exists());
    write(&dir, &ProjectilesFile::default()).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn catalog_entries_are_unique_per_side() {
    let mut ids = std::collections::HashSet::new();
    let mut keys = std::collections::HashSet::new();
    for b in BUILTINS {
        assert!(ids.insert(b.id), "{}", b.id);
        assert!(keys.insert((b.player, b.particle, b.flags)), "{}", b.id);
        assert_eq!(b.id.starts_with("player:"), b.player, "{}", b.id);
    }
}

#[test]
fn clones_keep_changes_and_fire_as_the_player() {
    let base = builtin("enemy:dagger").unwrap();
    let mut changed = base.settings();
    changed.gravity = Some(0.0);
    changed.base_gravity = Some(base.gravity);
    let custom = base.clone_settings(Some(&changed));
    assert_eq!(custom.side, "player");
    assert_eq!(custom.base, "enemy:dagger");
    assert_eq!(custom.spawn_flags, Some(62));
    assert_eq!(custom.gravity, Some(0.0));
    assert_eq!(custom.base_gravity, Some(2500.0));
}

#[test]
fn custom_names_cannot_shadow_built_in_effects() {
    let file = sample();
    assert!(name_problem(&file, "Fire Ball").is_some());
    assert!(name_problem(&file, "FROST-BOLT").is_some());
    assert!(name_problem(&file, "  ").is_some());
    assert!(name_problem(&file, "ice_bolt").is_none());
    for name in crate::tabs::item_bonus::SHOT_EFFECTS {
        assert!(name_problem(&file, name).is_some(), "{name}");
    }
}

#[test]
fn custom_clones_come_from_built_ins_or_other_customs() {
    use crate::tabs::projectile_rules::add_custom;
    let mut file = sample();
    assert!(add_custom(&SAS1, &mut file, "hot_arrow", "player:arrow_flame", false));
    assert_eq!(file.custom["hot_arrow"].damage, Some(2.0));
    assert!(add_custom(&SAS1, &mut file, "frost_two", "frost_bolt", true));
    assert_eq!(file.custom["frost_two"].speed, Some(0.5));
    assert!(file.custom["frost_two"].script_id.is_empty());
    assert!(!add_custom(&SAS1, &mut file, "scythe", "enemy:scythe", false));
    assert!(!add_custom(&SAS1, &mut file, "fireball", "player:arrow", false));
}

#[test]
fn bolts_explain_how_lifetime_works() {
    let bolt = builtin("player:bolt").unwrap();
    assert!(bolt.note().is_some_and(|note| note.contains("mid air")));
    assert!(bolt.blocked(Field::Lifetime).is_none());
}

#[test]
fn newer_schema_versions_are_rejected() {
    assert!(ProjectilesFile::from_bytes(br#"{"schema_version": 2}"#).is_err());
    assert!(ProjectilesFile::from_bytes(b"  ").unwrap().is_empty());
}

#[test]
fn members_merge_field_by_field_and_drop_empty_entries() {
    use crate::projectile_rules_sas2::SAS2;
    let blast = SAS2.builtin("player:blast").unwrap();
    let key = member_key(blast.id, "item:rune");
    let member = |damage, speed| ProjectilesFile {
        members: [(key.clone(), Settings { damage, speed, ..blast.member_settings("item:rune") })].into(),
        ..Default::default()
    };
    let mut file = member(Some(2.0), None);
    file.merge(&member(None, Some(3.0)));
    let read = ProjectilesFile::from_bytes(&file.to_bytes().unwrap()).unwrap();
    assert_eq!(read, file);
    let merged = &read.members[&key];
    assert_eq!((merged.damage, merged.speed, merged.particle), (Some(2.0), Some(3.0), 30));
    assert_eq!((merged.source.as_str(), merged.base.as_str()), ("item:rune", "player:blast"));
    assert!(!read.is_empty());

    let mut unchanged = member(None, None);
    unchanged.prune();
    assert!(unchanged.is_empty());
}
