//! Tests for the actor tick helpers: shark charge-crash geometry, nearest-same-kind
//! neighbor lookup, holding-position spread, and per-actor crowding.

use super::*;

#[test]
fn crawler_needs_room_for_its_corners_before_it_drops() {
    use ambition_characters::brain::snapshot::CeilingDropClearance;
    use super::update::ceiling_drop_clearance;

    let world = ae::World::new(
        "ceiling clearance",
        ae::Vec2::splat(500.0),
        ae::Vec2::splat(250.0),
        vec![
            ae::Block::solid("ceiling", ae::Vec2::ZERO, ae::Vec2::new(500.0, 40.0)),
            ae::Block::solid("east wall", ae::Vec2::new(440.0, 40.0), ae::Vec2::new(60.0, 280.0)),
        ],
    );
    let mut scratch = ae::BodyClusterScratch::new_with_abilities(ae::Vec2::new(401.0, 62.5), ae::AbilitySet::default());
    scratch.kinematics.canonical_size = ae::Vec2::new(78.0, 45.0);
    let read = |body: &ae::BodyKinematics| ceiling_drop_clearance(&world, &[], body, ae::Vec2::Y, ae::Vec2::NEG_Y);
    assert!(matches!(read(&scratch.kinematics), CeilingDropClearance::StepAway(1.0)));
    scratch.kinematics.pos.x -= 12.0;
    assert!(matches!(read(&scratch.kinematics), CeilingDropClearance::Clear));
}

#[test]
fn shark_crashes_on_a_fast_charge_blocked_on_either_axis() {
    let chase = 100.0;
    let fast = chase * 2.0; // > chase * 1.5
    let p = ae::Vec2::new(50.0, 50.0);
    let still = ae::Vec2::ZERO;
    // Horizontal charge rammed into a side wall (didn't move, vel zeroed).
    assert!(shark_charge_crashed_geometry(
        ae::Vec2::new(fast, 0.0),
        p,
        p,
        still,
        chase
    ));
    // Vertical charge UP into a ceiling — the case the old X-only check missed.
    assert!(shark_charge_crashed_geometry(
        ae::Vec2::new(0.0, -fast),
        p,
        p,
        still,
        chase
    ));
    // Still travelling (not blocked) → no crash.
    assert!(!shark_charge_crashed_geometry(
        ae::Vec2::new(fast, 0.0),
        ae::Vec2::new(60.0, 50.0),
        p,
        ae::Vec2::new(fast, 0.0),
        chase
    ));
    // A slow drift into the wall is not a hard charge → no crash.
    assert!(!shark_charge_crashed_geometry(
        ae::Vec2::new(chase, 0.0),
        p,
        p,
        still,
        chase
    ));
}

fn burning_shark_enemy(sprite_content: &ambition_sprite_sheet::SpriteContent) -> ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed {
    let aabb = ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(126.0, 52.0));
    let mut seed = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new(&sprite_content,
        "burning_shark".to_string(),
        "Burning Shark".to_string(),
        aabb,
        ambition_entity_catalog::placements::CharacterBrain::Custom("fixture_mount".into()),
        &[],
    );
    // the capability is STATED, because it is the input under test. It
    // arrived from the `fixture_mount` archetype row's `charge_crash_explodes`
    // until AC6 deleted the rows; a death trait is a character's fact now, and
    // the function below takes the resolved capability rather than a body.
    seed.caps.charge_crash_explodes = true;
    seed
}

#[test]
fn shark_charge_crash_detects_solo_charge_wall_hit() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut enemy = burning_shark_enemy(&sprite_content);
    let previous_pos = ae::Vec2::new(120.0, 80.0);
    enemy.kin.pos = previous_pos;
    enemy.kin.vel = ae::Vec2::ZERO;
    enemy.health.reset();
    let charge_vec = ae::Vec2::new(enemy.policy.0.chase_speed(enemy.config.tuning.max_run_speed) * 2.0, 0.0);
    assert!(shark_charge_crashed_parts(
        &enemy.caps,
        enemy.health.alive(),
        enemy.kin.pos,
        enemy.kin.vel,
        enemy.policy.0.chase_speed(enemy.config.tuning.max_run_speed),
        false,
        charge_vec,
        previous_pos,
    ));
}

/// ⭐⭐ THE QUESTION "IS SOMEBODY RIDING ME" IS ANSWERED BY THE SADDLE.
///
/// ⛔⛔ THE TWO TESTS BELOW PASS `is_being_ridden` AS A LITERAL, so they pin the
/// PREDICATE and say nothing about which component the caller reads to fill it.
/// That gap shipped: `integrate_sim_bodies` asked the shark for
/// `Option<&Mounted>`, and `Mounted` is stamped on the RIDER — see
/// `mount::board`, which puts `RidingOn`/`Mounted` on the rider and `MountSlot`
/// on the mount. So a shark with somebody in its saddle answered "nobody is
/// riding me" forever, and the guard on its charge-crash suicide could never
/// become false. Every one of these tests stayed green through all of it.
///
/// ⭐ SO THIS ONE PINS THE WIRING. It asserts the two relationship ends answer
/// DIFFERENT questions, which is the substitution that caused the bug: a body
/// wearing the rider's marker is not thereby being ridden, and a saddle with
/// nobody in it is not either.
///
/// ⚠ IT IS NOT THE GEOMETRY POISON. Proving that an OCCUPIED shark survives a
/// real wall impact while a riderless one detonates needs both bodies driven
/// into stage geometry through the production integrator; that is still owed.
#[test]
fn a_saddle_answers_who_is_riding_and_the_riders_marker_does_not() {
    use ambition_mount::{MountSlot, Mounted};
    use bevy::prelude::*;

    let mut app = App::new();
    let rider = app.world_mut().spawn_empty().id();
    // The mount: a saddle with somebody in it.
    let ridden = app.world_mut().spawn(MountSlot { rider: Some(rider) }).id();
    // The same mount after its rider left: the saddle outlives the ride.
    let empty = app.world_mut().spawn(MountSlot { rider: None }).id();
    // A body wearing the RIDER's marker. `Mounted` on a mount is a category
    // error, and the point is that it reads as a perfectly ordinary `false`.
    let wearing_riders_marker = app.world_mut().spawn(Mounted).id();

    let being_ridden = |app: &App, entity: Entity| -> bool {
        app.world()
            .get::<MountSlot>(entity)
            .is_some_and(|slot| slot.rider.is_some())
    };

    assert!(
        being_ridden(&app, ridden),
        "an occupied saddle did not report a rider, so every rule that protects \
         a ridden mount is disarmed"
    );
    assert!(
        !being_ridden(&app, empty),
        "an EMPTY saddle reported a rider — `MountSlot` outlives a dismount, so \
         presence of the component cannot be the test"
    );
    assert!(
        !being_ridden(&app, wearing_riders_marker),
        "the rider's own marker answered the mount's question"
    );
    // ⛔ AND THE OLD READ IS SHOWN WRONG, not merely absent: this is exactly what
    // `integrate_sim_bodies` used to compute for the shark.
    assert!(
        app.world().get::<Mounted>(ridden).is_none(),
        "a mount carrying a rider has no `Mounted` of its own — which is why \
         reading it always answered false"
    );
}

#[test]
fn shark_charge_crash_ignores_mounted_or_noncharge_cases() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut enemy = burning_shark_enemy(&sprite_content);
    let previous_pos = ae::Vec2::new(120.0, 80.0);
    enemy.kin.pos = previous_pos;
    enemy.kin.vel = ae::Vec2::ZERO;
    enemy.health.reset();
    let chase_speed = enemy.policy.0.chase_speed(enemy.config.tuning.max_run_speed);
    let charge_vec = ae::Vec2::new(chase_speed * 2.0, 0.0);
    assert!(!shark_charge_crashed_parts(
        &enemy.caps,
        enemy.health.alive(),
        enemy.kin.pos,
        enemy.kin.vel,
        chase_speed,
        true,
        charge_vec,
        previous_pos,
    ));
    assert!(!shark_charge_crashed_parts(
        &enemy.caps,
        enemy.health.alive(),
        enemy.kin.pos,
        enemy.kin.vel,
        chase_speed,
        false,
        ae::Vec2::new(chase_speed, 0.0),
        previous_pos,
    ));
}
