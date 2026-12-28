use super::*;

fn rows(text: &str) -> Result<HeldItemRows, Vec<HeldItemProblem>> {
    HeldItemRows::lower(&ron::from_str(text).unwrap_or_else(|error| panic!("{text}: {error}")))
}

fn refusals(text: &str) -> String {
    rows(text).expect_err(text).iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
}

#[test]
fn an_empty_row_is_a_thing_to_throw_and_like_keeps_what_a_row_does_not_state() {
    let rows = rows(
        r#"{
            "stone": (),
            "pepperbox": (like: "engine.gun", ranged: Some((speed: 620.0, visual: Some("pepper")))),
            "musket": (like: "pistol", melee: Some(Swipe((windup_s: 0.1, active_s: 0.1, recover_s: 0.1, damage: 2, reach_px: 30.0)))),
            "pistol": (ranged: Some((speed: 500.0, damage: 4)), rebinds: {"attack_up": "aim_high"}),
            "club": (like: "pistol", ranged: None),
        }"#,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    let catalog = {
        let mut catalog = HeldItemCatalog::default();
        catalog.state("game", rows).unwrap();
        catalog
    };
    assert!(catalog.get("stone").unwrap().throws_on_plain_attack());
    let gun = engine_base("engine.gun").unwrap().ranged.clone().unwrap();
    let pepperbox = catalog.get("pepperbox").unwrap().ranged.clone().unwrap();
    assert_eq!(pepperbox, RangedActionSpec { speed: 620.0, visual: Some("pepper".into()), ..gun });
    let musket = catalog.get("musket").unwrap();
    assert_eq!((musket.id.as_str(), musket.ranged.as_ref().unwrap().damage, musket.melee.unwrap().damage()), ("musket", 4, 2));
    assert_eq!(musket.rebinds["attack_up"], "aim_high");
    assert!(catalog.get("club").unwrap().ranged.is_none());
    assert!(catalog.get("engine.gun").is_none(), "a base is not an item");
}

#[test]
fn a_row_that_the_simulation_cannot_use_is_named() {
    for (text, says) in [
        (r#"{"a": (like: "b"), "b": (like: "engine.gun")}"#, "`b`, which has a `like` too"),
        (r#"{"a": (like: "engine.gnu")}"#, "`engine.gnu`, which is no row of this pack"),
        (r#"{"engine.mine": ()}"#, "does not start with `engine.`"),
        (r#"{"a": (ranged: Some((speed: 1.0)))}"#, "has no `damage`"),
        (r#"{"a": (like: "engine.gun", ranged: Some((speed: -1.0)))}"#, "`ranged.speed` is -1"),
        (r#"{"a": (melee: Some(Bite((windup_s: 0.1, active_s: 0.0, recover_s: 0.1, damage: 1, reach_px: 9.0))))}"#, "never hits"),
        (r#"{"a": (rebinds: {"atack": "x"})}"#, "`atack`, which is no verb"),
    ] {
        let refused = refusals(text);
        assert!(refused.contains("the held item `") && refused.contains(says), "{text}: {refused}");
    }
}

/// An item changes the simulation, so two games cannot both say what one id
/// is. A provider's next statement replaces its own rows only.
#[test]
fn two_providers_cannot_state_one_item() {
    let sword = |damage| HeldItemSpec {
        id: "sword".into(),
        ranged: Some(RangedActionSpec::bolt(1.0, damage)),
        ..Default::default()
    };
    let damage = |catalog: &HeldItemCatalog| catalog.get("sword").and_then(|spec| spec.ranged.as_ref()).map(|shot| shot.damage);
    let mut catalog = HeldItemCatalog::default();
    catalog.state("host", [sword(1)].into_iter().collect()).unwrap();
    let before = catalog.clone();
    let refused = catalog.state("guest", [sword(9)].into_iter().collect()).unwrap_err();
    assert!(refused.contains("`sword`") && refused.contains("`host`") && refused.contains("`guest`"), "{refused}");
    assert_eq!(catalog, before);
    catalog.state("guest", [HeldItemSpec { id: "spoon".into(), ..Default::default() }].into_iter().collect()).unwrap();
    catalog.state("host", [sword(2)].into_iter().collect()).unwrap();
    assert_eq!(damage(&catalog), Some(2));
    catalog.state("host", HeldItemRows::default()).unwrap();
    assert_eq!(catalog.ids().collect::<Vec<_>>(), ["spoon"]);
}
