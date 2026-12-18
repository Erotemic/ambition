//! The render draws bosses from a separate `FeatureVisual` mirror entity that is
//! synced by id — it never carries the sim's `BossAnimFrame` component. So the
//! frame cursor has to cross the sim→render boundary through the by-id read-model
//! (`BossFrameIndex`), like every other presentation fact. When `animate_bosses`
//! instead required a `&BossAnimFrame` component on that mirror entity, the query
//! matched ZERO bosses and every boss froze on frame 0 while still drawing its
//! correct sheet (the "static mockingbird" report).
//!
//! This test spawns the mockingbird and pins BOTH halves the render depends on:
//!   1. the SIM cursor (`BossAnimFrame`) advances (Rest loops), and
//!   2. the READ-MODEL (`BossFrameIndex::cursor_frame`) mirrors that advancing
//!      cursor by id — the value `animate_bosses` now reads to pick the atlas cell.
//!
//! Run: `cargo test -p ambition_app --features rl_sim --test mockingbird_anim_diag -- --nocapture`

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::sprite_sheet::boss::BossAnimFrame;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::entity_catalog::placements::BossBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::World;

fn read_player_pos(world: &mut World) -> ae::Vec2 {
    let mut q = world.query_filtered::<&BodyKinematics, PrimaryPlayerOnly>();
    q.single(world).expect("primary player exists").pos
}

/// The SIM-owned cursor, straight off the boss entity's `BossAnimFrame` component.
fn read_sim_cursor(world: &mut World) -> Option<usize> {
    let mut q = world.query::<&BossAnimFrame>();
    q.iter(world).next().map(|f| f.frame)
}

/// The cursor as PUBLISHED in the by-id read-model — this is exactly what
/// `animate_bosses` mirrors into its draw-only `BossAnimator`.
fn read_published_cursor(world: &mut World, id: &str) -> Option<usize> {
    let idx = world.get_resource::<ambition_platformer2d::sim_view::BossFrameIndex>()?;
    idx.get(id).map(|v| v.cursor_frame)
}

#[test]
fn boss_draw_cursor_is_published_and_advances() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");

    let start = read_player_pos(sim.world_mut());
    sim.spawn_boss_at(
        "diag_mockingbird",
        "mockingbird",
        (start.x, start.y - 60.0),
        (30.0, 30.0),
        BossBrain::PhaseScript {
            script_id: "mockingbird".to_string(),
        },
    );

    let mut sim_frames_seen = std::collections::BTreeSet::new();
    let mut published_frames_seen = std::collections::BTreeSet::new();
    let mut published_ever_present = false;
    let mut disagreements = 0usize;

    for i in 0..180 {
        sim.step(AgentAction::default());
        let sim_cursor = read_sim_cursor(sim.world_mut());
        let published = read_published_cursor(sim.world_mut(), "diag_mockingbird");
        if let Some(f) = sim_cursor {
            sim_frames_seen.insert(f);
        }
        if let Some(f) = published {
            published_ever_present = true;
            published_frames_seen.insert(f);
        }
        // The rebuild reads the component in the SAME tick the driver advanced it,
        // so the published cursor must equal the component cursor exactly.
        if let (Some(a), Some(b)) = (sim_cursor, published) {
            if a != b {
                disagreements += 1;
            }
        }
        if i < 40 || i % 20 == 0 {
            eprintln!("step {i:3}: sim_cursor={sim_cursor:?} published={published:?}");
        }
    }

    eprintln!(
        "SUMMARY: sim_frames={sim_frames_seen:?} published_frames={published_frames_seen:?} disagreements={disagreements}"
    );

    assert!(
        sim_frames_seen.len() > 1,
        "sim cursor never advanced past {sim_frames_seen:?} — the boss animation driver is frozen"
    );
    assert!(
        published_ever_present,
        "BossFrameIndex never carried an entry for the boss — the render would have nothing to mirror"
    );
    assert!(
        published_frames_seen.len() > 1,
        "the PUBLISHED draw cursor never advanced past {published_frames_seen:?} — the render mirrors this, so the boss would render STATIC even though the sim cursor advances"
    );
    assert_eq!(
        disagreements, 0,
        "the published cursor diverged from the sim cursor {disagreements} times — the read-model must mirror the same-tick component value the geometry sample uses"
    );
}

#[test]
fn two_live_copies_publish_and_retire_their_own_boss_frames() {
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::platformer::lifecycle::{spawn_live_room, InRoomInstance, LiveRoomInstance};
    use ambition_platformer2d::boss_encounter::view_rows::rebuild_boss_frame_index;
    use ambition_platformer2d::sim_view::BossFrameIndex;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::{Entity, Name};

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()),
    )
    .expect("sandbox sim builds");

    let player = read_player_pos(sim.world_mut());
    let ids = ["east_mockingbird", "west_mockingbird"];
    for (i, id) in ids.into_iter().enumerate() {
        sim.spawn_boss_at(
            id,
            "mockingbird",
            (player.x + 80.0 * i as f32, player.y - 60.0),
            (30.0, 30.0),
            BossBrain::PhaseScript { script_id: "mockingbird".to_owned() },
        );
    }
    sim.step(AgentAction::default());
    let world = sim.world_mut();
    let mut bosses = world.query_filtered::<(Entity, &FeatureId), bevy::prelude::With<BossAnimFrame>>();
    let bodies = ids.map(|id| {
        bosses.iter(world).find(|(_, feature)| feature.as_str() == id).expect("boss with a draw cursor").0
    });
    let first = LiveRoomInstance::ACTIVATION;
    let second = first.next();
    spawn_live_room(world, second, Name::new("Second boss room"));
    let same_id = "mockingbird_placement";
    for (body, room, frame) in [(bodies[0], first, 1), (bodies[1], second, 3)] {
        world.entity_mut(body).insert((FeatureId(same_id.to_owned()), InRoomInstance(room)));
        world.get_mut::<BossAnimFrame>(body).unwrap().frame = frame;
    }

    world.run_system_once(rebuild_boss_frame_index).unwrap();
    let frames = world.resource::<BossFrameIndex>();
    assert!(frames.get(same_id).is_none());
    assert_eq!(frames.get_in(same_id, Some(first)).unwrap().cursor_frame, 1);
    assert_eq!(frames.get_in(same_id, Some(second)).unwrap().cursor_frame, 3);

    world.despawn(bodies[0]);
    world.run_system_once(rebuild_boss_frame_index).unwrap();
    let frames = world.resource::<BossFrameIndex>();
    assert!(frames.get_in(same_id, Some(first)).is_none());
    assert_eq!(frames.get(same_id).unwrap().cursor_frame, 3);
}
