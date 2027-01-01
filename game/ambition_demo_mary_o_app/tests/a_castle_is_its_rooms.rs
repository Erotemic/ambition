//! O5: the end of a castle is its own live room's.
//!
//! One switch ends one castle: its boss dies once and its rescue scene plays
//! in its room. A second castle in another live room keeps its sequence, its
//! boss and its gate. The first seat that takes an idle switch is its taker,
//! whoever that is, and a second player cannot take over an ending that has
//! one. And the ending resimulates identically under GGRS.

use bevy::prelude::*;

use ambition_demo_mary_o::castle_end::{room_switch, CastleBeat, GOAL_GATE, RESCUE_CUTSCENE};
use ambition_demo_mary_o::flag::FlagSequence;
use ambition_platformer2d::actor::BodyHealth;
use ambition_platformer2d::{character::{ControlHold, ControlHolds}, sim::{DrivingParticipant, PlayerSlot}};
use ambition_platformer2d::actor::ActorConfig;
use ambition_platformer2d as ae;
use ambition_platformer2d::world::ResolvedMotionFrame;
use ambition_platformer2d::session::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot, SessionScopedEntity};
use ambition_platformer2d::actor::{PlayerEntity, PrimaryPlayer};
use ambition_platformer2d::observation::SimId;

const CASTLE: &str = "mary_o_1_4";
const BOB: PlayerSlot = PlayerSlot(1);

/// The demo in the castle with her seated and settled.
fn seated_in_the_castle() -> App {
    let mut app = ambition_demo_mary_o_app::build_demo_app();
    app.insert_resource(ambition_demo_mary_o::provider::MaryOEntryRoom(CASTLE.to_string()));
    let seated = (0..600).any(|_| {
        app.update();
        let world = app.world_mut();
        world.query_filtered::<(), With<PrimaryPlayer>>().iter(world).next().is_some()
    });
    assert!(seated, "Mary-O never took a seat in the castle");
    for _ in 0..30 {
        app.update();
    }
    app
}

fn her(app: &mut App) -> Entity {
    let world = app.world_mut();
    world.query_filtered::<Entity, With<PrimaryPlayer>>().iter(world).next().expect("her body")
}

/// Her live room's root and instance, and its switch.
fn her_castle(app: &mut App) -> (Entity, LiveRoomInstance, ae::observation::Aabb) {
    let body = her(app);
    let room = app.world().get::<InRoomInstance>(body).expect("her body has its live room").0;
    let world = app.world_mut();
    let root = world
        .query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>()
        .iter(world)
        .find(|(_, live)| **live == room)
        .map(|(root, _)| root)
        .expect("her live room has a root");
    let spec = ambition_platformer2d::world::rooms::sole_live_room_spec(app.world()).expect("the castle is live");
    assert_eq!(spec.id, CASTLE);
    let switch = room_switch(spec).expect("the castle authors its switch");
    (root, room, switch)
}

fn sequence_in(app: &mut App, room: LiveRoomInstance) -> Option<FlagSequence> {
    let world = app.world_mut();
    world.query::<(&LiveRoomInstance, &FlagSequence)>().iter(world).find(|(live, _)| **live == room).map(|(_, sequence)| *sequence)
}

fn beat_in(app: &mut App, room: LiveRoomInstance) -> Option<CastleBeat> {
    sequence_in(app, room).and_then(|sequence| sequence.castle_beat()).map(|(beat, _)| beat)
}

fn alive(app: &App, body: Entity) -> bool {
    app.world().get::<BodyHealth>(body).is_some_and(|health| health.alive())
}

/// The castle's own Void Lizard.
fn the_lizard(app: &mut App, room: LiveRoomInstance) -> Entity {
    let world = app.world_mut();
    world
        .query::<(Entity, &ActorConfig, &InRoomInstance)>()
        .iter(world)
        .find(|(_, config, at)| ambition_demo_mary_o::void_lizard::is_void_lizard_brain(&config.brain) && at.0 == room)
        .map(|(lizard, ..)| lizard)
        .expect("the castle has its Void Lizard")
}

/// A second live room of the same castle beside hers, with a Void Lizard of
/// its own (a copy of hers: its brain, its health and its place). Its ordinal
/// is far from any the session mints.
fn a_second_live_castle(app: &mut App, root: Entity, lizard: Entity) -> (LiveRoomInstance, Entity) {
    let definition = app
        .world()
        .get::<ambition_platformer2d::world::rooms::LiveRoomDefinition>(root)
        .cloned()
        .expect("her room's root names its definition");
    let session = *app.world().get::<SessionScopedEntity>(root).expect("her room is the session's");
    let other = LiveRoomInstance::from_ordinal(1000);
    app.world_mut().spawn((RoomInstanceRoot, other, definition, session));
    let config = app.world().get::<ActorConfig>(lizard).cloned().expect("a lizard has its config");
    let health = *app.world().get::<BodyHealth>(lizard).expect("a lizard has its health");
    let kin = *app.world().get::<ae::actor::BodyKinematics>(lizard).expect("a lizard has its body");
    let copy = app.world_mut().spawn((config, health, kin, InRoomInstance(other))).id();
    (other, copy)
}

/// A second player's body standing at `at` in live room `room`, driven by
/// seat `BOB`. It has no motion of its own, so only a sequence that drives it
/// moves it.
fn a_second_player(app: &mut App, room: LiveRoomInstance, at: ae::movement::Vec2) -> Entity {
    let body = her(app);
    let session = *app.world().get::<SessionScopedEntity>(body).expect("her body is the session's");
    app.world_mut()
        .spawn((
            ae::actor::BodyKinematics {
                material: Default::default(),
                pos: at,
                vel: ae::movement::Vec2::ZERO,
                canonical_size: ae::movement::Vec2::new(24.0, 32.0),
                facing: 1.0,
            },
            ae::actor::BodyGroundState { on_ground: true, ..Default::default() },
            PlayerEntity,
            DrivingParticipant(BOB),
            SimId::placement("fixture_second_player"),
            session,
            ResolvedMotionFrame::default(),
            InRoomInstance(room),
        ))
        .id()
}

/// Where a 32 px tall body stands on the switch.
fn on_the_switch(switch: ae::observation::Aabb) -> ae::movement::Vec2 {
    ae::movement::Vec2::new((switch.min.x + switch.max.x) * 0.5, switch.min.y - 16.0)
}

fn held_by_the_sequence(app: &App, body: Entity) -> bool {
    app.world().get::<ControlHolds>(body).is_some_and(|holds| holds.holds(ControlHold::Sequence))
}

/// ⛔ THE CONTROL: a player who is not the first takes an idle switch. So the
/// second arm's "Bob does not take it" is the taker rule, not a Bob who
/// could never press it.
#[test]
fn a_player_who_is_not_the_first_takes_an_idle_switch() {
    let mut app = seated_in_the_castle();
    let (_, room, switch) = her_castle(&mut app);
    let bob = a_second_player(&mut app, room, on_the_switch(switch));
    for _ in 0..10 {
        app.update();
    }
    let sequence = sequence_in(&mut app, room).expect("the castle has its sequence");
    assert_eq!(sequence.taker, Some(BOB), "Bob stood on an idle switch and did not take it: {sequence:?}");
    assert!(sequence.castle_beat().is_some(), "Bob's press did not start the castle's ending");
    assert!(held_by_the_sequence(&app, bob), "the ending does not hold its taker");
    let body = her(&mut app);
    assert!(!held_by_the_sequence(&app, body), "the ending holds her, who did not take it");
}

/// ⭐ One switch ends one castle: its lizard dies, its rescue scene plays in its
/// room, and its taker keeps it while Bob stands on the switch. A second live
/// castle keeps its idle sequence, its living lizard and its closed gate.
#[test]
fn one_switch_ends_its_own_castle_and_no_other() {
    let mut app = seated_in_the_castle();
    let (root, room, switch) = her_castle(&mut app);
    let lizard = the_lizard(&mut app, room);
    let (other, other_lizard) = a_second_live_castle(&mut app, root, lizard);
    let bob_waits = ae::movement::Vec2::new(switch.min.x - 160.0, switch.min.y - 16.0);
    let bob = a_second_player(&mut app, room, bob_waits);

    // She comes down on the switch.
    let body = her(&mut app);
    let her_half = app.world().get::<ae::actor::BodyKinematics>(body).expect("her body").size().y * 0.5;
    let over = ae::movement::Vec2::new((switch.min.x + switch.max.x) * 0.5, switch.min.y - her_half - 40.0);
    {
        let body = her(&mut app);
        let mut kin = app.world_mut().get_mut::<ae::actor::BodyKinematics>(body).expect("her body");
        kin.pos = over;
        kin.vel = ae::movement::Vec2::ZERO;
    }
    let pressed = (0..240).any(|_| {
        app.update();
        beat_in(&mut app, room).is_some()
    });
    assert!(pressed, "she came down on the switch and its castle did not begin to end");
    assert_eq!(sequence_in(&mut app, room).and_then(|sequence| sequence.taker), Some(PlayerSlot::PRIMARY));

    // Bob stands on the switch now, and the ending plays to its victory.
    {
        let mut kin = app.world_mut().get_mut::<ae::actor::BodyKinematics>(bob).expect("Bob's body");
        kin.pos = on_the_switch(switch);
    }
    let mut scene_here = false;
    let mut seen = Vec::new();
    for frame in 0..2400 {
        app.update();
        let sequence = sequence_in(&mut app, room).expect("the castle keeps its sequence");
        assert_eq!(sequence.taker, Some(PlayerSlot::PRIMARY), "frame {frame}: Bob took over her ending: {sequence:?}");
        assert_eq!(
            app.world().get::<ae::actor::BodyKinematics>(bob).map(|kin| kin.pos),
            Some(on_the_switch(switch)),
            "frame {frame}: her ending moved Bob"
        );
        assert!(!held_by_the_sequence(&app, bob), "frame {frame}: her ending holds Bob");
        let active = app.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
        assert!(!active.plays_in(RESCUE_CUTSCENE, Some(other.ordinal())), "frame {frame}: the rescue plays in the other castle");
        scene_here |= active.plays_in(RESCUE_CUTSCENE, Some(room.ordinal()));
        let other_sequence = sequence_in(&mut app, other).unwrap_or_default();
        assert_eq!(other_sequence, FlagSequence::default(), "frame {frame}: the other castle's ending moved");
        let beat = sequence.castle_beat().map(|(beat, _)| beat);
        if beat.is_some() && seen.last() != beat.as_ref() {
            seen.extend(beat);
        }
        if beat == Some(CastleBeat::Victory) {
            break;
        }
    }
    use CastleBeat::*;
    assert_eq!(seen, [Pressed, Charges, BridgeFalls, BossFalls, Aftermath, GateOpens, Walks, Thanks, Victory]);
    assert!(scene_here, "the rescue scene did not play in her castle");
    assert!(!alive(&app, lizard), "her castle's lizard lives");
    assert!(alive(&app, other_lizard), "the other castle's lizard died with hers");
    let broken = app.world().resource::<ambition_demo_mary_o::bricks::BrokenBricks>();
    assert!(broken.is_broken(room, GOAL_GATE), "her castle's gate did not open");
    assert!(!broken.is_broken(other, GOAL_GATE), "the other castle's gate opened");
}

/// ⭐ The trip out of a castle is its room's, with whoever ended it. Bob takes
/// her castle's idle switch and plays its ending to the tally: the castle's
/// own departure asks to move Bob, from Bob's room. Her body stays where it
/// is, and the mode owner's departure (her warp pipes') is not asked.
#[test]
fn a_castle_bob_ends_sends_bob_on_and_leaves_her_be() {
    use ambition_platformer2d::session::Departure;
    let mut app = seated_in_the_castle();
    let (root, room, switch) = her_castle(&mut app);
    let _bob = a_second_player(&mut app, room, on_the_switch(switch));
    let body = her(&mut app);
    let asked = (0..4800).any(|_| {
        app.update();
        app.world().get::<Departure>(root).is_some_and(Departure::is_leaving)
    });
    let sequence = sequence_in(&mut app, room).expect("the castle keeps its sequence");
    assert!(asked, "Bob's castle ending never asked to leave: {sequence:?}");
    let departure = app.world().get::<Departure>(root).cloned().expect("the castle's root carries its departure");
    assert_eq!(departure.body, Some(SimId::placement("fixture_second_player")), "the castle's trip does not move its taker: {departure:?}");
    assert_eq!(app.world().get::<InRoomInstance>(body).map(|at| at.0), Some(room), "she left a castle Bob ended");
    let world = app.world_mut();
    let owners: Vec<Departure> = world
        .query_filtered::<&Departure, With<ambition_demo_mary_o::MaryOLevelState>>()
        .iter(world)
        .cloned()
        .collect();
    assert_eq!(owners.len(), 1, "one mode owner");
    assert!(!owners[0].is_leaving(), "Bob's castle asked the mode owner's departure: {:?}", owners[0]);
}
