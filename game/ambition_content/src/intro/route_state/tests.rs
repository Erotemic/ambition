use super::*;

/// The chains are the pack's rows: the game reads the file, an edit is the
/// next start's chain, and a table the chains cannot run is refused at
/// admission with the row named.
#[test]
fn the_flag_chains_are_the_packs_rows() {
    use ambition_content_schemas::flag_chains::{lowered_flag_chains, FlagChain};
    let shipped = lowered_flag_chains(crate::pack::shipped()).expect("Ambition's pack states its chains");
    assert!(
        shipped.contains(&FlagChain { when: "switch_gate_official_report_used".into(), set: "alice_route_note_reported".into() }),
        "{shipped:?}"
    );

    let row = r#"(when: "intro_p5_route_memory_received", set: "route_memory_received"),"#;
    let with = |replacement: &'static str| {
        crate::pack::compile_pack_with(move |path, text| {
            if path != "data/flag_chains.ron" {
                return text;
            }
            assert_eq!(text.matches(row).count(), 1, "the probe edits one row");
            text.replace(row, replacement)
        })
    };
    let edited = with(r#"(when: "intro_p5_route_memory_received", set: "route_memory_kept"),"#).expect("an edited row compiles");
    let chains = lowered_flag_chains(&edited).expect("the edited pack lowers its chains");
    assert!(chains.iter().any(|chain| chain.set == "route_memory_kept"), "{chains:?}");

    let refused = format!(
        "{:?}",
        with(r#"(when: "switch_gate_official_report_used", set: "route_memory_received"),"#).expect_err("two rows with one trigger")
    );
    assert!(refused.contains("is the trigger of an earlier row"), "{refused}");
    let refused = format!(
        "{:?}",
        with(r#"(when: "intro_p5_route_memory_received", set: "intro_p5_route_memory_received"),"#).expect_err("a row that sets its trigger")
    );
    assert!(refused.contains("is its own `when`"), "{refused}");
}

/// Setting `switch_gate_official_report_used` should cause the
/// emit_intro_flag_chains system to write `alice_route_note_reported` to the
/// save via the bus, and that link's target on the next tick: a chain of
/// chains takes one tick a link.
#[test]
fn emit_chains_follows_the_report_through_both_links() {
    use crate::quest::QuestRegistry;
    use ambition_combat::SetFlagsRequested;
    use ambition_persistence::save::AmbitionGameSave;
    use ambition_platformer2d_runtime::effect_bus::apply_flag_effects;
    use bevy::app::{App, Update};

    let mut app = App::new();
    app.insert_resource(super::FlagChains(
        ambition_content_schemas::flag_chains::lowered_flag_chains(crate::pack::shipped()).cloned().unwrap_or_default(),
    ));
    app.insert_resource(AmbitionGameSave::default());
    app.insert_resource(QuestRegistry::default());
    app.add_message::<SetFlagsRequested>();
    app.add_systems(
        Update,
        (super::emit_intro_flag_chains, apply_flag_effects).chain(),
    );

    // Pre-condition: trigger flag set, target flag clear.
    app.world_mut()
        .resource_mut::<AmbitionGameSave>()
        .data_mut()
        .set_flag("switch_gate_official_report_used", true);

    // First tick: emit_intro_flag_chains writes a SetFlag effect for
    // `alice_route_note_reported`; apply_flag_effects reads it the same
    // frame because of `.chain()` ordering.
    app.update();
    let save = app.world().resource::<AmbitionGameSave>();
    assert!(save.data().flag("alice_route_note_reported"), "the first link is set after one update");
    // Second tick: the first link's target is the second link's trigger.
    app.update();
    let save = app.world().resource::<AmbitionGameSave>();
    assert!(save.data().flag("private_routes_compromised"), "the second link is set after the next update");
    // Idempotency: a further tick must not emit a redundant SetFlag.
    app.update();
    let save = app.world().resource::<AmbitionGameSave>();
    assert!(save.data().flag("private_routes_compromised"));
}

/// Setting `intro_p5_route_memory_received` should chain to
/// `route_memory_received` and quest steps watching the target
/// flag should see the FlagSet event through apply_flag_effects.
#[test]
fn emit_chains_promotes_p5_to_route_memory() {
    use crate::quest::QuestRegistry;
    use ambition_combat::SetFlagsRequested;
    use ambition_persistence::save::AmbitionGameSave;
    use ambition_platformer2d_runtime::effect_bus::apply_flag_effects;
    use bevy::app::{App, Update};

    let mut app = App::new();
    app.insert_resource(super::FlagChains(
        ambition_content_schemas::flag_chains::lowered_flag_chains(crate::pack::shipped()).cloned().unwrap_or_default(),
    ));
    app.insert_resource(AmbitionGameSave::default());
    app.insert_resource(QuestRegistry::default());
    app.add_message::<SetFlagsRequested>();
    app.add_systems(
        Update,
        (super::emit_intro_flag_chains, apply_flag_effects).chain(),
    );

    app.world_mut()
        .resource_mut::<AmbitionGameSave>()
        .data_mut()
        .set_flag("intro_p5_route_memory_received", true);
    app.update();

    let save = app.world().resource::<AmbitionGameSave>();
    assert!(save.data().flag("route_memory_received"));
}

/// THE INTRO WORLD SAYS WHICH FLAG OPENS WHICH WALL — in the level, not in
/// Rust.
///
/// the engine tests pin the FUNCTION; this pins the WIRING, and that
/// distinction has cost this project a session before: enemy facing was plumbed,
/// tested and green the entire time enemies walked the wrong way, because
/// nothing asserted the authored world ever *said* which way.
///
/// Here the equivalent failure is silent and total: `gated_by` is optional by
/// design (an encounter's walls carry none), so a world that lost the field
/// would produce walls that simply never appear. No error, no warning — the
/// player just walks through a door that was supposed to be locked.
///
/// this reads the shipped `.ldtk` rather than a fixture, on purpose. A
/// regenerate, an editor session, or a careless merge is exactly what this
/// defends against, and none of those touch a fixture.
#[test]
fn the_intro_world_authors_the_flag_that_opens_each_gated_wall() {
    let text = include_str!("../../../assets/worlds/fantasy.ldtk");
    let project: serde_json::Value = serde_json::from_str(text).expect("fantasy.ldtk parses");

    let mut gated: std::collections::BTreeMap<String, String> = Default::default();
    let mut lock_walls = 0usize;
    for level in project["levels"].as_array().into_iter().flatten() {
        for layer in level["layerInstances"].as_array().into_iter().flatten() {
            for entity in layer["entityInstances"].as_array().into_iter().flatten() {
                if entity["__identifier"] != "LockWall" {
                    continue;
                }
                lock_walls += 1;
                let fields: std::collections::BTreeMap<&str, &serde_json::Value> = entity
                    ["fieldInstances"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| Some((f["__identifier"].as_str()?, &f["__value"])))
                    .collect();
                let (Some(id), Some(flag)) = (
                    fields.get("id").and_then(|v| v.as_str()),
                    fields.get("gated_by").and_then(|v| v.as_str()),
                ) else {
                    continue;
                };
                if !flag.trim().is_empty() {
                    gated.insert(id.to_string(), flag.to_string());
                }
            }
        }
    }

    // the non-vacuity guard: a world that lost its LockWalls entirely would
    // satisfy every assertion below by having nothing to check.
    assert!(
        lock_walls >= 2,
        "fantasy.ldtk authors only {lock_walls} LockWall(s); this test is about them"
    );
    assert_eq!(
        gated
            .iter()
            .map(|(id, flag)| (id.as_str(), flag.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("barrow_bronze_seal", "inventory.holds barrowwardkey"),
            ("barrow_crown_seal", "inventory.holds barrowcrownkey"),
            ("bob_cage_door", "world.flag_set bob_cage_unlocked"),
            ("cistern_royal_grille", "boss.cleared intro_barrow_king_vigil"),
            ("high_pass_gallery_east", "world.flag_set high_pass_gallery_open"),
            ("high_pass_gallery_west", "world.flag_set high_pass_gallery_open"),
            ("hobford_barrier", "world.flag_set hobford_barrier_lifted or world.flag_set hobford_ga_survey_pass"),
            // Shut on purpose: no chapter opens the eastern pass yet.
            ("hobford_eastern_pass_rockfall", "world.flag_set hobford_eastern_pass_open"),
            ("hobford_freight_barrier", "world.flag_set hobford_barrier_lifted or world.flag_set hobford_ga_survey_pass"),
            ("reliquary_screen", "encounter.cleared intro_barrow_reliquary_watch"),
            ("royal_treasury_grille", "boss.cleared intro_barrow_king_vigil"),
            ("royal_way_in", "boss.at_rest intro_barrow_king_vigil"),
            ("wheel_lower_gate", "world.switch_on barrow_counterweight"),
            ("wheel_sluice_bolt", "world.switch_on barrow_sluice"),
            ("wheel_sluice_recess", "world.switch_on barrow_counterweight"),
            ("wheel_upper_gate", "not world.switch_on barrow_counterweight"),
            ("wheel_weight_bolt", "not world.switch_on barrow_counterweight"),
        ],
        "the level says which fact opens each gated wall, and losing it there is \
         silent"
    );
}
