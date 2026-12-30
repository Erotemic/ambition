//! ⛔⛔ THE ARMS STRADDLE THE RADIUS AND THE DIRECTION. A ledge assist tested
//! only against a ledge it should catch agrees with an implementation that snaps
//! to the nearest surface in the world, which would drag a fighter off the stage
//! and onto the wrong platform. Every "it helps" arm below is paired with a
//! "and it refuses" one.

use super::*;

/// The world's own gravity, for the arms written before the assist knew there
/// was more than one. ⚠ Every arm in this file used to be THIS and only this —
/// which is how the assist kept searching `+y` faces while the teleport aimed in
/// the resolved frame.
const DOWN: ae::Vec2 = ae::Vec2::new(0.0, 1.0);

/// A solid named by its centre and half-extents. `Block::solid` takes min +
/// size, so this is the conversion in one place rather than at seven call sites.
fn solid(name: &str, center: ae::Vec2, half: ae::Vec2) -> ae::Block {
    ae::Block::solid(name, center - half, half * 2.0)
}

fn world_with(blocks: Vec<ae::Block>) -> ae::World {
    ae::World::new(
        "teleport_test",
        ae::Vec2::new(2000.0, 2000.0),
        ae::Vec2::ZERO,
        blocks,
    )
}

/// The fighter's half-extents throughout: a 32x64 body.
const HALF: ae::Vec2 = ae::Vec2::new(16.0, 32.0);

/// A platform whose top face is at y = 0, spanning x in [-100, 100].
fn stage() -> ae::World {
    world_with(vec![solid(
        "stage",
        ae::Vec2::new(0.0, 50.0),
        ae::Vec2::new(100.0, 50.0),
    )])
}

#[test]
fn an_arrival_just_under_a_ledge_is_placed_standing_on_it() {
    let world = stage();
    // The arrival's CENTRE 20px below the platform's top face — the miss a few
    // degrees of stick angle makes.
    let assisted = ledge_assisted_arrival(&world, ae::Vec2::new(0.0, 20.0), HALF, 40.0, DOWN);
    assert!(
        assisted.y < 20.0,
        "the arrival must be lifted onto the ledge, and it stayed at {}",
        assisted.y
    );
    assert!(
        (assisted.y - (0.0 - HALF.y)).abs() < 1e-3,
        "…standing exactly on the top face, and it is at {}",
        assisted.y
    );
}

/// ⛔ THE PAIRED ARM: the same miss, outside the authored radius, is left alone.
#[test]
fn an_arrival_far_below_a_ledge_is_left_where_it_landed() {
    let world = stage();
    let assisted = ledge_assisted_arrival(&world, ae::Vec2::new(0.0, 200.0), HALF, 40.0, DOWN);
    assert_eq!(
        assisted,
        ae::Vec2::new(0.0, 200.0),
        "a ledge 200px away is not a ledge this teleport was aimed at"
    );
}

/// ⛔ A DISABLED ASSIST IS DISABLED. `0.0` is what a teleport that is not a
/// recovery authors, and it must not quietly acquire the behaviour anyway.
#[test]
fn a_zero_radius_never_moves_an_arrival() {
    let world = stage();
    let at = ae::Vec2::new(0.0, 20.0);
    assert_eq!(ledge_assisted_arrival(&world, at, HALF, 0.0, DOWN), at);
}

/// ⛔⛔ IT ONLY EVER LIFTS. `+y` is gravity-down, so a ledge BELOW the arrival
/// has a LARGER y and is one the fighter CLEARED; dragging them down onto it
/// would end a recovery that had already worked. A naive "nearest surface" rule
/// does exactly that, and so did the first version of this function.
#[test]
fn a_ledge_the_fighter_already_cleared_never_drags_them_back_down() {
    // Two platforms: the one at y = 0 the fighter cleared, and nothing above.
    let world = stage();
    // Well ABOVE the platform's top face (smaller y) and unsupported — a
    // successful recovery, mid-air, with the surface within the radius.
    let cleared = ae::Vec2::new(0.0, -60.0);
    assert_eq!(
        ledge_assisted_arrival(&world, cleared, HALF, 200.0, DOWN),
        cleared,
        "a surface the fighter is already above is not a ledge to be pulled onto"
    );
}

/// ⛔ AN ARRIVAL THAT ALREADY HAD SUPPORT IS NOT MOVED, or the assist would
/// choose a different platform than the player did.
#[test]
fn an_arrival_already_standing_on_something_is_left_alone() {
    let world = stage();
    let standing = ae::Vec2::new(0.0, 0.0 - HALF.y);
    assert_eq!(
        ledge_assisted_arrival(&world, standing, HALF, 80.0, DOWN),
        standing
    );
}

/// ⛔ AND IT NEVER PLACES A BODY INSIDE GEOMETRY. A ledge with a wall sitting on
/// it has no room to stand, and the miss is better than the embed.
#[test]
fn a_ledge_with_no_room_to_stand_is_refused() {
    let world = world_with(vec![
        solid(
            "stage",
            ae::Vec2::new(0.0, 50.0),
            ae::Vec2::new(100.0, 50.0),
        ),
        // A wall occupying exactly where a body standing on that ledge would be.
        solid(
            "wall",
            ae::Vec2::new(0.0, -HALF.y),
            ae::Vec2::new(20.0, HALF.y),
        ),
    ]);
    let at = ae::Vec2::new(0.0, 20.0);
    assert_eq!(
        ledge_assisted_arrival(&world, at, HALF, 60.0, DOWN),
        at,
        "a placement that would embed the body is worse than the miss"
    );
}

/// ⛔ THE NEAREST QUALIFYING LEDGE WINS, so a teleport near two platforms lands
/// on the one it was aimed at rather than on whichever the scan reached first.
#[test]
fn the_nearest_qualifying_ledge_wins() {
    let world = world_with(vec![
        // ⛔ `Aabb::top()` IS THE MIN Y, because `+y` is gravity-down. A centre
        // of `c` with half-height `h` has its top face at `c - h`, and the first
        // version of this test placed both platforms 100px lower than it meant
        // to — then asserted the number it had meant, and failed against correct
        // code.
        //
        // Far above: top face at y = -200.
        solid(
            "far",
            ae::Vec2::new(0.0, -150.0),
            ae::Vec2::new(100.0, 50.0),
        ),
        // Near above: top face at y = -20.
        solid("near", ae::Vec2::new(0.0, 30.0), ae::Vec2::new(100.0, 50.0)),
    ]);
    let assisted = ledge_assisted_arrival(&world, ae::Vec2::new(0.0, 20.0), HALF, 400.0, DOWN);
    assert!(
        (assisted.y - (-20.0 - HALF.y)).abs() < 1e-3,
        "the NEAR ledge decides, and the arrival went to {}",
        assisted.y
    );
}

/// A body with every cluster the movement kernel reads, at `pos`, plus the two
/// non-cluster facts `apply_authored_teleports` queries beside them.
///
/// ⛔ SPELLED OUT rather than borrowed from a spawn helper: the actor spawners
/// live behind `pub(super)` in `features::ecs`, and a fixture that reached for
/// one would drag a character catalog into a test about a ledger entry.
fn spawn_teleporting_body(app: &mut bevy::prelude::App, pos: ae::Vec2) -> bevy::prelude::Entity {
    app.world_mut()
        .spawn((
            ae::BodyAbilities::default(),
            ae::BodyKinematics {
                pos,
                canonical_size: ae::Vec2::new(24.0, 48.0),
                ..Default::default()
            },
            ae::BodyBaseSize::default(),
            ae::BodyGroundState::default(),
            ae::BodyWallState::default(),
            ae::BodyJumpState::default(),
            ae::BodyDashState::default(),
            ae::BodyFlightState::default(),
            ae::BodyBlinkState::default(),
            ae::BodyLedgeState::default(),
        ))
        .insert((
            ae::BodyDodgeState::default(),
            ae::BodyShieldState::default(),
            ae::BodyModeState::default(),
            ae::BodyEnvironmentContact::default(),
            ae::BodyActionBuffer::default(),
            ae::BodyRestartLatch::default(),
        ))
        .insert((
            ae::movement::MotionModel::default(),
            ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
            ambition_characters::control::ActorControl::default(),
        ))
        .id()
}

/// The teleport records itself in the Class-B ledger, exactly once.
///
/// ⛔⛔ A BODY THAT MOVES DISCONTINUOUSLY WITHOUT AN ENTRY IS A BUG TO THE
/// INSTRUMENTS. The collision oracle uses that ledger for two things — exempting
/// a legal warp from its clipping probe, and catching two Class-B authorities
/// remapping one body in a single frame. `blink` has always recorded at its
/// `transit_body`; this road was added without it, so an
/// authored Smash teleport read as unexplained clipping and could collide with
/// another remap unseen.
///
/// ⭐ EXACTLY ONE, not "at least one": the count is the half that would catch a
/// record placed in a loop or duplicated across the two arrival paths.
#[test]
fn an_authored_teleport_records_one_scripted_remap() {
    use ambition_platformer2d_shared_tangle::class_b::{ClassBRemap, ClassBRemapLog};

    let mut app = bevy::prelude::App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(stage()),
    );
    app.init_resource::<ClassBRemapLog>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    app.add_systems(bevy::prelude::Update, apply_authored_teleports);

    let body = spawn_teleporting_body(&mut app, ae::Vec2::new(200.0, 200.0));

    app.world_mut().write_message(ActorActionMessage { action_interval: None,
        actor: body,
        request: ActionRequest::Special {
            spec: SpecialActionSpec::Special(TELEPORT.to_string()),
            params: ambition_entity_catalog::ParamValue::from_typed(&TeleportParams {
                native_blink: false,
                // AIMED, not an ambush: this arm is about the ledger, and
                // an empty stage has nobody to get behind.
                behind_nearest_foe: false,
                behind_gap: 0.0,
        else_forward: 0.0,
        side_by_stick: false,
                distance: 250.0,
                // No assist: this arm is about the LEDGER, and a ledge catch
                // would move the arrival for a second reason.
                ledge_assist: 0.0,
                aim_assist_degrees: 0.0,
                // Nor i-frames, for the same reason: this arm asks what the
                // teleport SPENT, and intangibility is a different question.
                intangible_s: 0.0,
                depart_vfx: "blink".to_string(),
                arrive_vfx: "blink".to_string(),
                vfx_scale: 0.0,
            })
            .expect("teleport params serialize"),
        },
        move_instance: None,
    });
    app.update();

    let log = app.world().resource::<ClassBRemapLog>();
    let kinds: Vec<ClassBRemap> = log.kinds_for(body).collect();
    assert_eq!(
        kinds,
        vec![ClassBRemap::ScriptedTeleport],
        "the teleport moved the body and told the ledger {kinds:?} — a warp with \
         no entry reads to the collision oracle as unexplained clipping, and a \
         second Class-B author on the same frame becomes invisible",
    );
}

// ---------------------------------------------------------------------------
// The ambush chooser.
//
// ⛔⛔ EVERY RULE HERE STRADDLES ITS BOUNDARY. `reach` is a magnitude, so it
// needs an arm inside it and an arm outside; "nearest" needs two foes and an
// assertion about which; "foe" needs a body that is one and a body that is not.
// A chooser tested only on the case it was written for agrees with a chooser
// that snaps to whoever happens to be first in the query.
// ---------------------------------------------------------------------------

/// A body at `pos` with a `32x64` frame, on `team`, tracked as player `slot`.
fn body(id: u32, slot: u8, team: &str, pos: ae::Vec2) -> FoeCandidate {
    sized_body(id, slot, team, pos, HALF)
}

fn sized_body(id: u32, slot: u8, team: &str, pos: ae::Vec2, half: ae::Vec2) -> FoeCandidate {
    FoeCandidate {
        entity: Entity::from_raw_u32(id).expect("a valid test entity id"),
        pos,
        half,
        faction: Default::default(),
        team: Some(ambition_combat::targeting::MatchTeam::new(team)),
        driving: None,
        sim: Some(ambition_platformer2d_shared_tangle::sim_id::SimId::player_slot(slot)),
    }
}

/// Reach and gap wide enough that neither is what the arm under test is about.
const REACH: f32 = 400.0;
const GAP: f32 = 18.0;

#[test]
fn an_ambush_arrives_on_the_far_side_of_the_foe_facing_back_at_him() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let foe = body(2, 1, "blue", ae::Vec2::new(120.0, 0.0));
    let stage = vec![me, foe];
    let ambush = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    // Past him, by his half-width plus hers plus the authored gap.
    assert_eq!(ambush.arrival.x, 120.0 + HALF.x + HALF.x + GAP);
    // ⛔ AND SHE LOOKS BACK. She travelled +x, so she must end up facing -x.
    assert_eq!(ambush.facing, -1.0);
}

/// ⛔ THE MIRRORED ARM. A foe on her LEFT puts the arrival further left, and a
/// sign error that reads as "behind" in one direction reads as "in front of" in
/// the other.
#[test]
fn a_foe_on_the_other_side_puts_the_arrival_on_the_other_side() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let foe = body(2, 1, "blue", ae::Vec2::new(-120.0, 0.0));
    let stage = vec![me, foe];
    let ambush = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    assert_eq!(ambush.arrival.x, -120.0 - HALF.x - HALF.x - GAP);
    assert_eq!(ambush.facing, 1.0);
}

/// ⛔⛔ THE GAP IS BETWEEN EDGES, so a foe twice her width pushes the arrival
/// twice as far out — the same authored number reading the same behind bodies of
/// any size is the entire reason it is not a centre offset.
#[test]
fn a_wider_foe_pushes_the_arrival_further_out_by_exactly_its_edge() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let wide = sized_body(
        2,
        1,
        "blue",
        ae::Vec2::new(120.0, 0.0),
        ae::Vec2::new(48.0, 32.0),
    );
    let stage = vec![me, wide];
    let ambush = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    assert_eq!(ambush.arrival.x, 120.0 + 48.0 + HALF.x + GAP);
}

/// ⛔⛔ FEET TO FEET, NOT CENTRE TO CENTRE. `+y` is gravity-down. A foe twice her
/// height standing on the same floor has his centre 32px higher than hers; a
/// centre-matched arrival would leave her floating at his waist.
#[test]
fn the_arrival_stands_where_the_foe_stands() {
    // Both on a floor at y = 0: her centre is 32 above it, his is 64 above it.
    let me = body(1, 0, "red", ae::Vec2::new(0.0, -32.0));
    let tall = sized_body(
        2,
        1,
        "blue",
        ae::Vec2::new(120.0, -64.0),
        ae::Vec2::new(16.0, 64.0),
    );
    let stage = vec![me, tall];
    let ambush = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    assert_eq!(
        ambush.arrival.y, -32.0,
        "her feet belong on the floor he is standing on, not at his centre"
    );
}

#[test]
fn the_nearest_foe_is_the_one_ambushed() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let far = body(2, 1, "blue", ae::Vec2::new(300.0, 0.0));
    let near = body(3, 2, "blue", ae::Vec2::new(-90.0, 0.0));
    let stage = vec![me, far, near];
    let ambush = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    assert!(
        ambush.arrival.x < -90.0,
        "the foe 90px away is nearer than the one 300px away, and the arrival \
         landed at {}",
        ambush.arrival.x
    );
}

/// ⛔⛔ `reach` IS A RANGE AND THE MOVE REFUSES OUTSIDE IT. The version this
/// replaced clamped the TRAVEL instead, which put her 320px along the line to a
/// foe 900px away — in front of him, mid-stage, with the move spent.
#[test]
fn a_foe_beyond_the_reach_is_not_a_target_at_all() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let distant = body(2, 1, "blue", ae::Vec2::new(900.0, 0.0));
    let stage = vec![me, distant];
    assert!(
        ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).is_none(),
        "a foe 900px away is out of a 400px reach, so the move must refuse \
         rather than deposit her partway"
    );
}

/// ⛔ THE PAIRED ARM: the same foe, one pixel INSIDE the reach, is taken.
#[test]
fn a_foe_just_inside_the_reach_is_taken() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let edge = body(2, 1, "blue", ae::Vec2::new(REACH - 1.0, 0.0));
    let stage = vec![me, edge];
    assert!(ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).is_some());
}

#[test]
fn an_empty_stage_has_nobody_to_get_behind() {
    let me = body(1, 0, "red", ae::Vec2::ZERO);
    let stage = vec![me];
    assert!(ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).is_none());
}

/// ⛔⛔ A TEAMMATE IS NOT A FOE, and this is the arm that separates "the nearest
/// body" from "the nearest foe". A chooser that took whoever was closest would
/// pass every other test in this file.
#[test]
fn a_teammate_standing_closer_is_never_the_target() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, 0.0));
    let ally = body(2, 1, "red", ae::Vec2::new(40.0, 0.0));
    let foe = body(3, 2, "blue", ae::Vec2::new(200.0, 0.0));
    let stage = vec![me, ally, foe];
    let ambush = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    assert!(
        ambush.arrival.x > 200.0,
        "the ally 40px away must be skipped for the foe 200px away, and the \
         arrival landed at {}",
        ambush.arrival.x
    );
}

/// ⛔ AND SHE NEVER AMBUSHES HERSELF, which is the degenerate case of the above
/// — she is in her own candidate list by construction.
#[test]
fn the_teleporter_is_not_its_own_target() {
    let me = body(1, 0, "red", ae::Vec2::ZERO);
    let stage = vec![me];
    assert!(ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).is_none());
}

/// ⛔⛔ AN EXACT TIE RESOLVES BY `SimId`, NOT BY LIST ORDER. Two foes equidistant
/// on opposite sides is the state a rollback rewind can re-present with the
/// query in the other order; if the answer moved with it the match desyncs.
#[test]
fn an_exact_distance_tie_is_broken_by_sim_id_and_not_by_query_order() {
    let me = || body(1, 0, "red", ae::Vec2::ZERO);
    let left = || body(2, 9, "blue", ae::Vec2::new(-150.0, 0.0));
    let right = || body(3, 4, "blue", ae::Vec2::new(150.0, 0.0));

    let one = vec![me(), left(), right()];
    let other = vec![me(), right(), left()];
    let a = ambush_arrival(&one[0], &one, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    let b = ambush_arrival(&other[0], &other, REACH, GAP, 1.0, GRAVITY, false).expect("a foe in reach");
    assert_eq!(
        a.arrival, b.arrival,
        "the two foes are exactly equidistant, so reversing the candidate list \
         must not change who gets ambushed"
    );
    assert!(
        a.arrival.x > 150.0,
        "player slot 4 sorts before slot 9, so the RIGHT foe wins the tie and \
         the arrival landed at {}",
        a.arrival.x
    );
}

/// ⛔ DIRECTLY ABOVE HIM THERE IS NO "BEHIND", so the tiebreak is where she is
/// LOOKING — and it must actually depend on that, or the move silently always
/// picks +x for a foe on the same column.
#[test]
fn a_foe_on_the_same_column_is_passed_the_way_she_faces() {
    let me = body(1, 0, "red", ae::Vec2::new(0.0, -200.0));
    let below = body(2, 1, "blue", ae::Vec2::new(0.0, 0.0));
    let stage = vec![me, below];
    let facing_right = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("in reach");
    let facing_left = ambush_arrival(&stage[0], &stage, REACH, GAP, -1.0, GRAVITY, false).expect("in reach");
    assert!(facing_right.arrival.x > 0.0);
    assert!(facing_left.arrival.x < 0.0);
}

/// The assist catches the ledge in WHATEVER frame the fighter is falling in.
///
/// ⛔⛔ IT SEARCHED THE WORLD'S `+y` FACES. The teleport itself has always aimed
/// in the resolved frame — `apply_authored_teleports` derives `gravity_dir` from
/// `ResolvedMotionFrame` and rotates both the aim and the no-stick "up" fallback
/// with it — while `ledge_assisted_arrival` defined a ledge as `Block::top()`,
/// compared world `y`, and landed at `top() - half.y`. Under flipped or sideways
/// gravity that is a SPLIT ABILITY: the teleport goes where the player pointed
/// and the recovery assist looks at the wrong face of the world
///.
///
/// ⭐ ONE FIXTURE, FOUR FRAMES, built by rotating the geometry rather than by
/// hand-writing four cases — a hand-written `-Y` arm is a second chance to make
/// the same sign error. Each frame asserts BOTH terms: the ledge on the
/// anti-gravity side is caught, and the one the fighter already cleared is
/// refused.
#[test]
fn the_ledge_assist_follows_gravity_into_every_frame() {
    // A platform 100 wide and 50 deep whose SUPPORT face is the origin plane,
    // expressed in a frame where `down` is the gravity direction.
    let frames = [
        ("down (+Y)", ae::Vec2::new(0.0, 1.0)),
        ("up (-Y)", ae::Vec2::new(0.0, -1.0)),
        ("right (+X)", ae::Vec2::new(1.0, 0.0)),
        ("left (-X)", ae::Vec2::new(-1.0, 0.0)),
    ];
    for (name, down) in frames {
        let across = ae::Vec2::new(-down.y, down.x);
        // Body half-extents in this frame: 16 across, 32 along gravity.
        let half = (across * 16.0 + down * 32.0).abs();
        // The slab sits BEHIND the origin plane along gravity, so its head face
        // (the one a falling body lands on) is at the origin.
        let block_centre = down * 50.0;
        let block_half = (across * 100.0 + down * 50.0).abs();
        let world = world_with(vec![solid("stage", block_centre, block_half)]);

        // SHORT of the lip: 20px further along gravity than the support face.
        let short = down * 20.0;
        let caught = ledge_assisted_arrival(&world, short, half, 40.0, down);
        assert!(
            caught.dot(down) < short.dot(down),
            "[{name}] a fighter hanging under the lip was not lifted onto it: \
             {short:?} -> {caught:?}"
        );
        assert!(
            (caught.dot(down) - (-32.0)).abs() < 0.01,
            "[{name}] the catch must stand the body ON the face (feet at 0, so \
             centre at -32 along gravity), and it landed at {}",
            caught.dot(down),
        );

        // CLEARED it: 200px toward anti-gravity, well past the face.
        let cleared = down * -200.0;
        assert_eq!(
            ledge_assisted_arrival(&world, cleared, half, 400.0, down),
            cleared,
            "[{name}] a surface the fighter had already cleared pulled them back \
             down onto it — the assist taking the stage away",
        );
    }
}

// ---------------------------------------------------------------------------
// WHERE AN AIMED TELEPORT GOES.
//
// ⭐⭐ THE STYLE THESE ARMS PIN is the genre's aimed teleport — Mewtwo's, and
// what Jon asked the Director's up-B to be: *"a small window to input any
// direction and the user can aim the teleport like that but it defaults to
// up."* They are written against the TECHNIQUE and not against a fighter: every
// authored `smash.teleport` gets this, so a second fighter authoring one cannot
// end up with a different recovery than the first.
//
// ⛔⛔ AND THE DEFAULT IS THE ARM THAT MATTERS. The shipped bug was not a wrong
// angle, it was a wrong FALLBACK: the aim came back through a helper whose
// neutral answer is the body's FACING, so a fighter who asked for nothing was
// fired horizontally off the side of the stage — and, on stage, dragged onto
// the nearest ledge by the assist. Every arm below that asserts "up" is paired
// with one that asserts the aim still works, because a technique that ignored
// its aim entirely would pass the first alone.
// ---------------------------------------------------------------------------

/// A move whose timeline is the shape every aimed special has, carrying the aim
/// latch the technique reads. `None` is a player who asked for nothing.
fn playback_aimed(local: Option<ae::Vec2>) -> ambition_combat::moveset::MovePlayback {
    ambition_combat::moveset::MovePlayback::new(
        ambition_entity_catalog::authoring::hitless_special(
            "committed",
            "special_up",
            0.18,
            0.48,
        ),
        1.0,
    )
    .with_aimed_stick(local)
}

/// How far every arm below teleports. Large enough that an arrival on the wrong
/// axis is unmistakable, and the world these arms run in is EMPTY so nothing
/// clamps it.
const REACH_PX: f32 = 250.0;

/// Fire one authored teleport at `from` and report where the body ended up.
///
/// ⛔ THROUGH THE REAL SYSTEM AND THE REAL MESSAGE. The aim resolution is three
/// lines; what was wrong was which authority those lines asked, and only the
/// wired system asks the real one.
fn teleport_from(
    from: ae::Vec2,
    facing: f32,
    gravity_dir: ae::Vec2,
    aimed: Option<ae::Vec2>,
) -> ae::Vec2 {
    // No assist: these arms are about the DIRECTION, and a ledge catch would
    // move the arrival for a second reason.
    teleport_in(Vec::new(), from, facing, gravity_dir, aimed, 0.0)
}

/// [`teleport_from`] in a room with `blocks`, with the ledge assist
/// `ledge_assist`.
fn teleport_in(
    blocks: Vec<ae::Block>,
    from: ae::Vec2,
    facing: f32,
    gravity_dir: ae::Vec2,
    aimed: Option<ae::Vec2>,
    ledge_assist: f32,
) -> ae::Vec2 {
    let mut app = bevy::prelude::App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(world_with(blocks)),
    );
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    app.add_systems(bevy::prelude::Update, apply_authored_teleports);

    let body = spawn_teleporting_body(&mut app, from);
    {
        let mut entity = app.world_mut().entity_mut(body);
        let basis = ae::AccelerationFrame::new(gravity_dir);
        let mut kin = entity.get_mut::<ae::BodyKinematics>().unwrap();
        kin.facing = facing;
        kin.material = ae::frame::BodyMaterial::new(1.0, bevy::math::Mat2::from_cols(basis.side, basis.down)).unwrap();
        drop(kin);
        let mut frame = entity
            .get_mut::<ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>()
            .unwrap();
        frame.publish_resolved_frame(ambition_platformer2d_core::MotionFrame::from_direction(
            gravity_dir,
            0.0,
        ));
    }
    app.world_mut()
        .entity_mut(body)
        .insert(playback_aimed(aimed));

    app.world_mut().write_message(ActorActionMessage { action_interval: None,
        actor: body,
        request: ActionRequest::Special {
            spec: SpecialActionSpec::Special(TELEPORT.to_string()),
            params: ambition_entity_catalog::ParamValue::from_typed(&TeleportParams {
                native_blink: false,
                behind_nearest_foe: false,
                behind_gap: 0.0,
        else_forward: 0.0,
        side_by_stick: false,
                distance: REACH_PX,
                ledge_assist,
                aim_assist_degrees: 0.0,
                intangible_s: 0.0,
                depart_vfx: "four_point_glint".to_string(),
                arrive_vfx: "four_point_glint".to_string(),
                vfx_scale: 0.0,
            })
            .expect("teleport params serialize"),
        },
        move_instance: None,
    });
    app.update();
    app.world()
        .get::<ae::BodyKinematics>(body)
        .expect("the body survived its own teleport")
        .pos
}

/// The world's own down, for the arms that are not about the frame.
const GRAVITY: ae::Vec2 = ae::Vec2::new(0.0, 1.0);

/// ⛔⛔ THE BUG, AND THE ARMS STRADDLE THE THING THAT CAUSED IT. A teleport
/// nobody aimed goes UP — and it goes the SAME way whichever direction the
/// fighter happens to be facing, which is the half that catches a facing
/// fallback. Reported from play: *"it seems to just blink me to the side or to
/// the ledge when I'm on the stage."*
#[test]
fn an_unaimed_teleport_rises_whichever_way_the_fighter_faces() {
    let from = ae::Vec2::new(40.0, 300.0);
    let right = teleport_from(from, 1.0, GRAVITY, None);
    let left = teleport_from(from, -1.0, GRAVITY, None);
    assert_eq!(
        right, left,
        "the fighter's FACING decided where an unaimed teleport went — which is \
         a recovery that fires you off whichever side of the stage you happen \
         to be looking at"
    );
    assert_eq!(
        right,
        from - GRAVITY * REACH_PX,
        "an unaimed teleport must rise its full distance straight up"
    );
}

/// ⛔ THE PAIRED ARM: it is a DEFAULT, not a constant. A direction given inside
/// the window is where the teleport goes, or the assertion above is satisfied by
/// a technique that has forgotten how to aim.
#[test]
fn a_teleport_goes_where_the_window_aimed_it() {
    let from = ae::Vec2::new(40.0, 300.0);
    // Local `+x` is the body's side axis; under world gravity it is world `+x`.
    let sideways = teleport_from(from, -1.0, GRAVITY, Some(ae::Vec2::new(1.0, 0.0)));
    assert_eq!(
        sideways,
        from + ae::Vec2::new(REACH_PX, 0.0),
        "a teleport aimed along the stick went somewhere else"
    );
    // ⛔ AND DOWN IS REACHABLE TOO. An implementation that clamped its aim to
    // the upward half — a plausible reading of "it is a recovery" — would pass
    // every arm above.
    let down = teleport_from(from, 1.0, GRAVITY, Some(ae::Vec2::new(0.0, 1.0)));
    assert_eq!(
        down,
        from + GRAVITY * REACH_PX,
        "a teleport aimed DOWN refused to go down"
    );
}

/// ⛔⛔ THE UP IT DEFAULTS TO IS THE BODY'S OWN, not the world's. Under rotated
/// gravity a fighter's up is a world lateral, and a default written as `-y`
/// would fire her into the floor she is standing on — the same class of defect
/// the ledge assist had before it learned to search the resolved frame.
#[test]
fn the_default_rise_and_the_aim_are_both_in_the_bodys_own_frame() {
    // Gravity pulls toward world `+x`: the fighter's up is world `-x`, and her
    // side axis is world `-y` (`side = (down.y, -down.x)`).
    let down = ae::Vec2::new(1.0, 0.0);
    let from = ae::Vec2::new(300.0, 300.0);
    assert_eq!(
        teleport_from(from, 1.0, down, None),
        from - down * REACH_PX,
        "the unaimed rise was taken against the world's gravity rather than \
         against the one this body is actually standing in"
    );
    assert_eq!(
        teleport_from(from, 1.0, down, Some(ae::Vec2::new(1.0, 0.0))),
        from + ae::Vec2::new(0.0, -REACH_PX),
        "the aim was read as a world vector; a stick pushed along the body's \
         side axis must travel along THAT axis"
    );
}

/// OW1 cut 7o: a teleport arrives against the walls of its own live room. With
/// two rooms live, it once read the sole live room, found none, and went the
/// full distance through the ceiling over it.
#[test]
fn a_teleport_stops_under_a_ceiling_of_its_own_live_room() {
    let mut app = bevy::prelude::App::new();
    // #0: open. #1: a ceiling whose lower side is at y = 75, over the body.
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(world_with(Vec::new())),
    );
    let second = ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION.next();
    ambition_platformer2d_shared_tangle::lifecycle::spawn_live_room(
        app.world_mut(),
        second,
        ambition_platformer2d_core::RoomGeometry(world_with(vec![solid(
            "ceiling",
            ae::Vec2::new(200.0, 50.0),
            ae::Vec2::new(200.0, 25.0),
        )])),
    );
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    app.add_systems(bevy::prelude::Update, apply_authored_teleports);
    let body = spawn_teleporting_body(&mut app, ae::Vec2::new(200.0, 200.0));
    app.world_mut()
        .entity_mut(body)
        .insert(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(second));
    app.world_mut().write_message(ActorActionMessage { action_interval: None,
        actor: body,
        request: ActionRequest::Special {
            spec: SpecialActionSpec::Special(TELEPORT.to_string()),
            params: ambition_entity_catalog::ParamValue::from_typed(&TeleportParams {
                native_blink: false,
                // No aim, so it goes up, into the ceiling.
                behind_nearest_foe: false,
                behind_gap: 0.0,
        else_forward: 0.0,
        side_by_stick: false,
                distance: 250.0,
                ledge_assist: 0.0,
                aim_assist_degrees: 0.0,
                intangible_s: 0.0,
                depart_vfx: "blink".to_string(),
                arrive_vfx: "blink".to_string(),
                vfx_scale: 0.0,
            })
            .expect("teleport params serialize"),
        },
        move_instance: None,
    });
    app.update();
    let pos = app.world().get::<ae::BodyKinematics>(body).unwrap().pos;
    assert!(pos.y < 200.0, "the body did not teleport up: {pos:?}");
    assert!(
        pos.y - 24.0 >= 75.0 - 1e-3,
        "the body teleported to {pos:?}, through #1's ceiling whose lower side is at y = 75"
    );
}

/// Gravity toward world `+x`. The 24x48 body of these arms lies along its
/// floor: its box is 48 on x and 24 on y.
const SIDEWAYS: ae::Vec2 = ae::Vec2::new(1.0, 0.0);
/// The half of the 24x48 body, turned to [`SIDEWAYS`].
const TURNED_HALF: ae::Vec2 = ae::Vec2::new(24.0, 12.0);

/// The unaimed rise is toward world `-x`. The body is 24 deep on that axis,
/// not 12: the pull-back from a ceiling must use the half of the box the body
/// has.
#[test]
fn in_sideways_gravity_a_teleport_stops_under_a_ceiling_with_its_own_box() {
    // The ceiling: its face toward the body is at x = 100.
    let ceiling = solid("ceiling", ae::Vec2::new(75.0, 300.0), ae::Vec2::new(25.0, 300.0));
    let pos = teleport_in(vec![ceiling], ae::Vec2::new(300.0, 300.0), 1.0, SIDEWAYS, None, 0.0);
    assert!(pos.x < 300.0, "the body did not rise: {pos:?}");
    assert!(
        pos.x - TURNED_HALF.x >= 100.0 - 1e-3,
        "the teleport put the body in the ceiling: its box starts at x = {}, the ceiling ends at x = 100",
        pos.x - TURNED_HALF.x
    );
}

/// The ledge assist stands the box of the body on the face of the ledge. The
/// body is 24 deep toward the ledge, not 12.
#[test]
fn in_sideways_gravity_the_ledge_assist_stands_the_bodys_own_box_on_the_ledge() {
    // A ledge whose face against gravity is at x = 200, and whose lip is at
    // y = 100.
    let ledge = solid("ledge", ae::Vec2::new(250.0, 50.0), ae::Vec2::new(50.0, 50.0));
    // Aimed along the side axis of the body (world -y), the teleport ends at
    // (220, 130): past the face of the ledge, and beside its lip.
    let from = ae::Vec2::new(220.0, 130.0 + REACH_PX);
    let aim = Some(ae::Vec2::new(1.0, 0.0));
    let unassisted = teleport_in(vec![ledge.clone()], from, 1.0, SIDEWAYS, aim, 0.0);
    assert_eq!(unassisted, ae::Vec2::new(220.0, 130.0), "premise: the arrival with no assist");
    let pos = teleport_in(vec![ledge], from, 1.0, SIDEWAYS, aim, 60.0);
    assert!((pos.y - 100.0).abs() < 1e-3, "the assist puts the body over the lip: {pos:?}");
    assert!(
        (pos.x - (200.0 - TURNED_HALF.x)).abs() < 1e-3,
        "the body lies along the ledge, so its centre is {} from the face; it is at x = {}",
        TURNED_HALF.x,
        pos.x
    );
}

/// Fire one ambush teleport through the real system, in an empty room: a
/// 24x48 teleporter at `me` on team red, one 24x48 foe at `foe` on team blue.
/// Answer where the teleporter is after it, and which way it faces.
fn ambush_through_the_system(me: ae::Vec2, foe: ae::Vec2, gravity_dir: ae::Vec2) -> (ae::Vec2, f32) {
    let mut app = bevy::prelude::App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(world_with(Vec::new())),
    );
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<ActorActionMessage>();
    app.add_systems(bevy::prelude::Update, apply_authored_teleports);

    let body = spawn_teleporting_body(&mut app, me);
    {
        let mut entity = app.world_mut().entity_mut(body);
        entity.insert(ambition_combat::targeting::MatchTeam::new("red"));
        entity.get_mut::<ae::BodyKinematics>().unwrap().facing = 1.0;
        entity
            .get_mut::<ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>()
            .unwrap()
            .publish_resolved_frame(ambition_platformer2d_core::MotionFrame::from_direction(gravity_dir, 0.0));
    }
    app.world_mut().spawn((
        ae::BodyKinematics {
            pos: foe,
            canonical_size: ae::Vec2::new(24.0, 48.0),
            ..Default::default()
        },
        ambition_combat::targeting::MatchTeam::new("blue"),
    ));
    app.world_mut().write_message(ActorActionMessage { action_interval: None,
        actor: body,
        request: ActionRequest::Special {
            spec: SpecialActionSpec::Special(TELEPORT.to_string()),
            params: ambition_entity_catalog::ParamValue::from_typed(&TeleportParams {
                native_blink: false,
                behind_nearest_foe: true,
                behind_gap: GAP,
                else_forward: 0.0,
                side_by_stick: false,
                distance: REACH,
                ledge_assist: 0.0,
                aim_assist_degrees: 0.0,
                intangible_s: 0.0,
                depart_vfx: "four_point_glint".to_string(),
                arrive_vfx: "four_point_glint".to_string(),
                vfx_scale: 0.0,
            })
            .expect("teleport params serialize"),
        },
        move_instance: None,
    });
    app.update();
    let kin = app.world().get::<ae::BodyKinematics>(body).expect("the teleporter");
    (kin.pos, kin.facing)
}

/// The control of the arm below, and the first arm of the ambush through the
/// real system: in normal gravity she arrives past him on world x, at his
/// height, and looks back.
#[test]
fn in_normal_gravity_an_ambush_through_the_system_arrives_behind_the_foe() {
    let (pos, facing) = ambush_through_the_system(ae::Vec2::new(300.0, 300.0), ae::Vec2::new(420.0, 300.0), GRAVITY);
    assert_eq!(pos, ae::Vec2::new(420.0 + 12.0 + 12.0 + GAP, 300.0));
    assert_eq!(facing, -1.0);
}

/// "Behind" is on the side axis of the teleporter and the feet are on her
/// DOWN. Gravity is toward +x, so her side axis is world -y: a foe 120 toward
/// world -y is beside her on her floor. She arrives 42 past him on that axis,
/// with her feet on his floor, and looks back.
#[test]
fn in_turned_gravity_an_ambush_arrives_behind_the_foe_on_the_floor_they_share() {
    let down = ae::Vec2::new(1.0, 0.0);
    let (pos, facing) = ambush_through_the_system(ae::Vec2::new(300.0, 300.0), ae::Vec2::new(300.0, 180.0), down);
    assert_eq!(
        pos,
        ae::Vec2::new(300.0, 180.0 - 12.0 - 12.0 - GAP),
        "she must arrive past him along the floor, not toward the floor from him"
    );
    assert_eq!(facing, -1.0, "she faced +1, travelled along her side axis, and must look back");
}

/// The authored numbers of an aimed recovery, as the shipped ones have them.
fn recovery() -> TeleportParams {
    TeleportParams {
        native_blink: false,
        behind_nearest_foe: false,
        behind_gap: 0.0,
        else_forward: 0.0,
        side_by_stick: false,
        distance: REACH_PX,
        ledge_assist: 44.0,
        aim_assist_degrees: 12.0,
        intangible_s: 0.0,
        depart_vfx: String::new(),
        arrive_vfx: String::new(),
        vfx_scale: 0.0,
    }
}

/// The nearest miss of all: the middle of the body is over the lip, and the
/// feet are under it. The assist refused each of these.
#[test]
fn feet_a_little_under_a_lip_are_lifted_onto_it() {
    for (under, beside) in [(1.0, 0.0), (10.0, 0.0), (20.0, 0.0), (10.0, 25.0)] {
        // Beside the stage and not inside it: its edge is at x = 100.
        let short = ae::Vec2::new(100.0 + HALF.x + beside, under - HALF.y);
        let at = ledge_assisted_arrival(&stage(), short, HALF, 44.0, DOWN);
        assert_eq!(at, ae::Vec2::new(100.0, -HALF.y), "feet {under} under the lip, {beside} beside it");
    }
    let clear = ae::Vec2::new(100.0 + HALF.x, -HALF.y - 1.0);
    assert_eq!(ledge_assisted_arrival(&stage(), clear, HALF, 44.0, DOWN), clear, "feet over the lip cleared it");
}

/// The way of the middle misses the corner and the body does not. The body
/// stops at the corner. It does not come back to the start.
#[test]
fn a_corner_that_only_the_body_touches_does_not_cost_the_move() {
    let world = stage();
    let from = ae::Vec2::new(118.0, 200.0);
    let params = TeleportParams { ledge_assist: 0.0, aim_assist_degrees: 0.0, ..recovery() };
    let way = ae::Vec2::new(-0.08, -1.0).normalize();
    let at = resolve_teleport_destination(Some(&world), from, HALF, way, params.distance, &params, DOWN);
    assert!(at.distance(from) > 20.0, "the body stayed where it was: {at:?}");
    let box_at = ae::Aabb::new(at, HALF);
    assert!(!world.blocks.iter().any(|block| box_at.strict_intersects(block.aabb)));
}

#[test]
fn an_aim_near_a_straight_way_is_exact_and_another_is_kept() {
    let turned = |degrees: f32| ae::Vec2::from_angle(degrees.to_radians());
    assert_eq!(exact_aim(turned(-90.0 + 7.0)), ae::Vec2::new(0.0, -1.0));
    assert_eq!(exact_aim(turned(-45.0 - 7.0)), ae::Vec2::new(1.0, -1.0));
    assert_eq!(exact_aim(turned(3.0)), ae::Vec2::new(1.0, 0.0));
    let between = turned(-90.0 + 20.0);
    assert_eq!(exact_aim(between), between);
}

/// A tap that would go past the lip is turned to it, by 12 degrees at most.
/// One that already has ground under it is left alone.
#[test]
fn a_tap_is_turned_to_a_lip_that_it_would_just_miss() {
    let world = stage();
    let params = recovery();
    let land = |from: ae::Vec2, way: ae::Vec2, params: &TeleportParams| {
        tapped_arrival(&world, from, HALF, way.normalize(), params, DOWN)
    };
    let from = ae::Vec2::new(170.0, 170.0);
    let up = ae::Vec2::new(0.0, -1.0);
    let straight = TeleportParams { aim_assist_degrees: 0.0, ..recovery() };
    assert!(!stands(&world, land(from, up, &straight), HALF, DOWN), "this start does not test the turn");
    let turned = land(from, up, &params);
    let angle = (turned - from).normalize().dot(up).acos().to_degrees();
    if stands(&world, turned, HALF, DOWN) {
        assert!(angle < 40.0, "turned by {angle}");
    } else {
        assert_eq!(turned, land(from, up, &straight));
    }
    let far = ae::Vec2::new(500.0, 170.0);
    assert_eq!(land(far, up, &params), land(far, up, &straight), "a turn of 12 degrees reaches no lip from here");
    let over = ae::Vec2::new(0.0, -100.0);
    assert_eq!(land(over, up, &params), land(over, up, &straight), "there is ground under this one");
}

/// What the mark shows is what happens, in each frame of gravity.
#[test]
fn the_mark_of_a_held_aim_is_where_the_body_arrives() {
    let world = stage();
    let params = recovery();
    let mut seed = 7_u32;
    let mut next = |span: f32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        ((seed >> 16) as f32 / 65_535.0 - 0.5) * span
    };
    for turn in 0..200 {
        let down = [DOWN, -DOWN, ae::Vec2::X, -ae::Vec2::X][turn % 4];
        let from = ae::Vec2::new(next(700.0), next(700.0));
        if world.blocks.iter().any(|block| ae::Aabb::new(from, HALF).strict_intersects(block.aabb)) {
            continue;
        }
        let point = ae::Vec2::new(next(500.0), next(500.0)).clamp_length_max(params.distance);
        let mark = held_arrival(Some(&world), from, HALF, point, &params, down);
        let mut playback = playback_with_teleport(&params);
        playback.held_aim = Some(ambition_combat::moveset::HeldAim { point, arrival: mark - from });
        let body = ae::BodyKinematics { material: Default::default(), pos: from, vel: ae::Vec2::ZERO, canonical_size: HALF * 2.0, facing: 1.0 };
        let forecast = forecast_directional_teleport(&playback, &body, down, || Some(std::borrow::Cow::Borrowed(&world)));
        assert_eq!(forecast, Some(mark), "from {from:?} to {point:?}");
        let box_at = ae::Aabb::new(mark, HALF);
        assert!(!world.blocks.iter().any(|block| box_at.strict_intersects(block.aabb)), "{mark:?} is inside the stage");
    }
}

fn playback_with_teleport(params: &TeleportParams) -> ambition_combat::moveset::MovePlayback {
    let spec = ambition_entity_catalog::authoring::hitless_special("held", "special_up", 0.18, 0.48);
    ambition_combat::moveset::MovePlayback::new(
        ambition_entity_catalog::smash_teleport::author_teleport(spec, 0.18, params.clone()), 1.0,
    )
}

/// The stick held back brings her to the near side of him, turned to him.
#[test]
fn an_ambush_can_come_out_in_front() {
    let me = ae::Vec2::new(0.0, 0.0);
    let foe = ae::Vec2::new(120.0, 0.0);
    let stage = [body(1, 0, "a", me), body(2, 1, "b", foe)];
    let behind = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, false).expect("in reach");
    let front = ambush_arrival(&stage[0], &stage, REACH, GAP, 1.0, GRAVITY, true).expect("in reach");
    assert!(behind.arrival.x > foe.x && behind.facing < 0.0);
    assert!(front.arrival.x < foe.x && front.facing > 0.0);
    assert!((behind.arrival.x + front.arrival.x - 2.0 * foe.x).abs() < 1e-3);
}
