use super::*;
use ambition_characters::actor::BodyCombat;
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_core::{BodyBaseSize, BodyMotionFacts, BodyShieldState};
use ambition_platformer2d_shared_tangle::markers::PlayerEntity;
use bevy::prelude::{App, MessageReader, ResMut, Resource, Update, With};

#[derive(Resource, Default)]
struct HitLog(Vec<HitSource>);

fn record_hits(mut reader: MessageReader<HitEvent>, mut log: ResMut<HitLog>) {
    for e in reader.read() {
        log.0.push(e.source.clone());
    }
}

fn spawn_player(app: &mut App, pos: ae::Vec2) {
    app.world_mut().spawn((
        PlayerEntity,
        BodyKinematics {
            pos,
            canonical_size: ae::Vec2::new(28.0, 46.0),
            facing: 1.0,
            ..Default::default()
        },
        // The published combat footprint every body carries (§A6).
        ae::CenteredAabb::from_center_size(pos, ae::Vec2::new(28.0, 46.0)),
        BodyBaseSize {
            base_size: ae::Vec2::new(28.0, 46.0),
        },
        ambition_characters::actor::BodyHealth::new(
            ambition_characters::actor::Health::new(10),
        ),
        BodyMotionFacts::default(),
        BodyShieldState::default(),
        BodyCombat::default(),
        ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
    ));
}

fn spawn_hazard(app: &mut App, id: &str, pos: ae::Vec2) {
    let aabb = ae::Aabb::new(pos, ae::Vec2::new(16.0, 16.0));
    let hazard = HazardRuntime::new(id, id, aabb, crate::DamageVolume::new(id, aabb, 1)).unwrap();
    app.world_mut().spawn((
        FeatureSimEntity,
        FeatureName::new(id),
        CenteredAabb::from_center_size(pos, ae::Vec2::new(32.0, 32.0)),
        HazardFeature::new(hazard),
    ));
}

fn app_with_hazard_system() -> App {
    let mut app = App::new();
    app.insert_resource(ambition_time::WorldTime::default());
    app.init_resource::<HitLog>();
    app.add_message::<HitEvent>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<DebrisBurstMessage>();
    app.add_systems(Update, (advance_hazards, apply_hazard_contacts, record_hits).chain());
    app
}

#[test]
fn player_touching_a_hazard_emits_a_hazard_hit() {
    let mut app = app_with_hazard_system();
    let pos = ae::Vec2::new(100.0, 100.0);
    spawn_player(&mut app, pos);
    spawn_hazard(&mut app, "spikes", pos);
    app.update();
    assert!(
        app.world()
            .resource::<HitLog>()
            .0
            .iter()
            .any(|s| matches!(s, HitSource::Hazard)),
        "overlapping a hazard should emit a HitSource::Hazard hit"
    );
}

#[test]
fn player_clear_of_a_hazard_takes_no_hit() {
    let mut app = app_with_hazard_system();
    spawn_player(&mut app, ae::Vec2::new(100.0, 100.0));
    spawn_hazard(&mut app, "spikes", ae::Vec2::new(900.0, 900.0));
    app.update();
    assert!(
        app.world().resource::<HitLog>().0.is_empty(),
        "a hazard the player is clear of should not emit a hit"
    );
}

#[test]
fn a_non_player_body_touching_a_hazard_takes_the_hit_too() {
    let mut app = app_with_hazard_system();
    // A player far away (the system requires at least one player to run
    // its damage pass).
    spawn_player(&mut app, ae::Vec2::new(900.0, 900.0));
    let pos = ae::Vec2::new(100.0, 100.0);
    let victim = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity,
            ae::CenteredAabb::from_center_size(pos, ae::Vec2::new(24.0, 40.0)),
            BodyMotionFacts::default(),
            BodyShieldState::default(),
            BodyCombat::default(),
            ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(5)),
        ))
        .id();
    spawn_hazard(&mut app, "spikes", pos);
    app.update();
    let world = app.world_mut();
    let mut reader = world
        .resource_mut::<bevy::prelude::Messages<HitEvent>>()
        .get_cursor();
    let world = app.world();
    let hits: Vec<_> = reader
        .read(world.resource::<bevy::prelude::Messages<HitEvent>>())
        .collect();
    assert!(
        hits.iter().any(|e| matches!(e.source, HitSource::Hazard)
            && matches!(e.target, HitTarget::Body(v) if v == victim)),
        "an overlapping non-player body should take a pre-resolved hazard hit; got {hits:?}"
    );
}

/// CC2 (the sweep law): a body leaps ACROSS a hazard in one frame, ending
/// CLEAR of it. The old discrete endpoint overlap missed the tunnel; the
/// swept path catches it. This is the tunneling class §7.6 retires.
///
/// The frame is COLLISION-SHORTENED on purpose: the body crossed the spikes and
/// then hit the wall behind them, so its velocity is zero by the time hazards
/// run. `vel · dt` describes no movement at all here, and the only record of
/// the 200 px it walked is the kernel's `SweepSample`. A fixture whose velocity
/// still reproduces its own path cannot tell the two apart and passes whichever
/// one the reader picks.
#[test]
fn a_fast_body_cannot_tunnel_through_a_hazard_between_frames() {
    let mut app = app_with_hazard_system();
    let end = ae::Vec2::new(160.0, 100.0);
    let start = end - ae::Vec2::new(200.0, 0.0);
    app.world_mut().spawn((
        PlayerEntity,
        BodyKinematics {
            pos: end,
            // ZERO: the wall took it at time-of-impact, as `zero_axis_vel` does.
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(28.0, 46.0),
            facing: 1.0,
            ..Default::default()
        },
        // The path opened at x = -40, crossed the hazard at x = 100 and ENDED
        // clear at x = 160. The kernel's record is the whole of what is known
        // about it; the reader rebuilds nothing.
        ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, material: Default::default(), travel: Default::default(), time: [0.0, 1.0],
            prev: start,
            curr: end,
            vel: ae::Vec2::new(2000.0, 0.0),
            half: ae::Vec2::new(14.0, 23.0),
            down: ae::Vec2::new(0.0, 1.0),
        },
        ae::CenteredAabb::from_center_size(end, ae::Vec2::new(28.0, 46.0)),
        BodyBaseSize {
            base_size: ae::Vec2::new(28.0, 46.0),
        },
        ambition_characters::actor::BodyHealth::new(
            ambition_characters::actor::Health::new(10),
        ),
        BodyMotionFacts::default(),
        BodyShieldState::default(),
        BodyCombat::default(),
        ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
    ));
    spawn_hazard(&mut app, "spikes", ae::Vec2::new(100.0, 100.0));
    // Sanity: at the END position the player is CLEAR of the hazard, so a
    // discrete check would emit nothing — any hit here is the swept catch.
    assert!(
        !ae::Aabb::new(end, ae::Vec2::new(14.0, 23.0)).strict_intersects(ae::Aabb::new(
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(16.0, 16.0)
        )),
        "test setup: the end position must be clear of the hazard"
    );
    app.update();
    assert!(
        app.world()
            .resource::<HitLog>()
            .0
            .iter()
            .any(|s| matches!(s, HitSource::Hazard)),
        "a body whose path crossed the hazard should take the hit (no tunneling)"
    );
}

/// One hazard tick for a player whose ledge window is open, with the given
/// ledge state. True when the hazard hit landed.
fn hazard_hits_a_ledge_body(ledge: Option<ambition_platformer2d_core::LedgeFacts>) -> bool {
    let mut app = app_with_hazard_system();
    let pos = ae::Vec2::new(100.0, 100.0);
    spawn_player(&mut app, pos);
    spawn_hazard(&mut app, "spikes", pos);
    let mut players = app.world_mut().query_filtered::<&mut BodyMotionFacts, With<PlayerEntity>>();
    for mut facts in players.iter_mut(app.world_mut()) {
        facts.ledge_intangible = true;
        facts.ledge = ledge;
        assert!(facts.evading(), "premise — the ledge window makes an attack miss");
    }
    app.update();
    app.world().resource::<HitLog>().0.iter().any(|s| matches!(s, HitSource::Hazard))
}

/// ⭐ Q43: A LEDGE HANG IS NOT IMMUNE TO A HAZARD. The ledge window is open in
/// both arms, so an attack misses in both (the premise in the helper). Only
/// the hang differs: the hanging body takes the hazard hit, and a body in a
/// ledge roll keeps its window against the hazard.
#[test]
fn a_hazard_hits_a_body_that_hangs_inside_its_ledge_window() {
    use ambition_platformer2d_core::{LedgeFacts, LedgeGetupKind};
    assert!(
        !hazard_hits_a_ledge_body(Some(LedgeFacts {
            climbing: true,
            getup_kind: LedgeGetupKind::Roll,
            progress: 0.0,
        })),
        "control — a ledge roll keeps its window against a hazard",
    );
    assert!(
        hazard_hits_a_ledge_body(Some(LedgeFacts {
            climbing: false,
            getup_kind: LedgeGetupKind::Climb,
            progress: 0.0,
        })),
        "Q43: a body that hangs over spikes takes the hazard hit",
    );
}

/// A hazard that strikes hits while it is on. Turned off, it holds no volume:
/// the one it had could hit until its time ran out.
#[test]
fn a_striking_hazard_that_turns_off_takes_its_volume_away() {
    use bevy::prelude::With;
    let mut app = App::new();
    app.add_systems(Update, strike_with_hazards);
    let pos = ae::Vec2::new(100.0, 100.0);
    spawn_hazard(&mut app, "saw", pos);
    let world = app.world_mut();
    let hazard = world.query_filtered::<bevy::prelude::Entity, With<HazardFeature>>().single(world).unwrap();
    world.get_mut::<HazardFeature>(hazard).unwrap().hazard.volume.strike = Some(ambition_entity_catalog::placements::HazardStrike {
        knockback: 100.0,
        knockback_growth: None,
        launch_dir: (1.0, -1.0),
        rehit_seconds: 5.0,
        round: false,
    });
    let volumes = |app: &mut App| app.world_mut().query::<&crate::strike::Hitbox>().iter(app.world()).count();
    app.update();
    app.update();
    assert_eq!(volumes(&mut app), 1, "control: it strikes while it is on");
    app.world_mut().get_mut::<HazardFeature>(hazard).unwrap().hazard.volume.enabled = false;
    app.update();
    assert_eq!(volumes(&mut app), 0);
}
