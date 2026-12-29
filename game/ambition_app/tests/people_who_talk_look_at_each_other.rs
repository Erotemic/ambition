#![cfg(feature = "rl_sim")]
//! People who talk look at each other (`overheard/talks.rs`, `body/attention.rs`):
//! before anybody hears them, and then at the one who speaks.

use ambition_app::rl_sim::AmbitionSim as _;
use ambition_app::Platformer2dSimHarness;
use ambition_content::overheard::{OverheardScenes, RoomTalks};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::lifecycle::LiveRooms;
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::time::{DayClock, DayCycle};
use bevy::ecs::system::SystemState;
use bevy::prelude::*;

use crate::common::{base, fixed_60hz_room_options};

fn room(name: &str) -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(name)).expect("the room boots");
    sim.step_n(base(), 10);
    sim
}

/// The body of `character` nearest to `x`.
fn who(sim: &mut Platformer2dSimHarness, character: &str, x: f32) -> Entity {
    let world = sim.world_mut();
    world.query::<(Entity, &CharacterForm, &BodyKinematics)>().iter(world)
        .filter(|(_, form, _)| form.id() == character)
        .min_by(|a, b| (a.2.pos.x - x).abs().total_cmp(&(b.2.pos.x - x).abs()))
        .map(|(body, ..)| body)
        .unwrap_or_else(|| panic!("no body of {character}"))
}

fn facing(sim: &Platformer2dSimHarness, body: Entity) -> f32 {
    sim.world().get::<BodyKinematics>(body).unwrap().facing
}

fn turn_away(sim: &mut Platformer2dSimHarness, body: Entity) {
    let mut kin = sim.world_mut().get_mut::<BodyKinematics>(body).unwrap();
    kin.facing = -kin.facing;
}

/// With no player near, the clerk and the librarian look at each other, whichever
/// way they were. On the day that Clause visits, the clerk looks at Clause.
#[test]
fn a_pair_looks_at_each_other_before_anybody_hears_it() {
    let mut sim = room("mara_town");
    let at_noon_on = |sim: &mut Platformer2dSimHarness, day: u32| {
        let world = sim.world_mut();
        let mut clock = DayClock::at_hour(world.resource::<DayCycle>(), 12.0);
        clock.day = day;
        *world.resource_mut::<DayClock>() = clock;
        sim.step_n(base(), 120);
    };
    at_noon_on(&mut sim, 2);
    let (clerk, librarian) = (who(&mut sim, "npc_mara_subclause", 976.0), who(&mut sim, "npc_mara_vance", 1060.0));
    turn_away(&mut sim, clerk);
    turn_away(&mut sim, librarian);
    sim.step_n(base(), 3);
    assert_eq!((facing(&sim, clerk), facing(&sim, librarian)), (1.0, -1.0));

    at_noon_on(&mut sim, 8);
    let clause = who(&mut sim, "npc_clause", 888.0);
    assert_eq!((facing(&sim, clause), facing(&sim, clerk)), (1.0, -1.0), "the clerk turns to the visitor");
}

/// In the Copper Cog each listener looks at the one who speaks, and the two of Mara
/// Voss have a line each.
#[test]
fn listeners_turn_to_the_speaker() {
    let mut sim = room("mara_tavern");
    let mut spoke = std::collections::BTreeSet::new();
    for tick in 0..9000 {
        if tick % 600 == 0 {
            sim.teleport_player((470.0, 480.0));
        }
        sim.step(base());
        let world = sim.world_mut();
        let mut state = SystemState::<(Res<RoomTalks>, Res<OverheardScenes>, Res<ambition_platformer2d::time::SimTick>, LiveRooms, Query<(Entity, &SimId, &BodyKinematics, &CharacterForm)>)>::new(world);
        let (talks, scenes, now, rooms, bodies) = state.get(world).expect("the talks run");
        let elara = bodies.iter().find(|(.., form)| form.id() == "npc_mara_elara").expect("Elara").0;
        let Some(talk) = rooms.of(elara).and_then(|room| talks.in_room(room)) else { continue };
        // Each head has turned within half a second of the line.
        if now.0 < talk.began + 30 {
            continue;
        }
        let scene = &scenes.0[talk.scene];
        let place = scene.speakers.iter().position(|name| *name == scene.lines[talk.line].0).unwrap();
        let at = |id: &SimId| bodies.iter().find(|(_, other, ..)| *other == id).map(|(_, _, kin, _)| *kin).expect("the cast is here");
        let speaker = at(&talk.cast[place]);
        for listener in talk.cast.iter().filter(|id| **id != talk.cast[place]) {
            let kin = at(listener);
            assert_eq!(kin.facing, (speaker.pos.x - kin.pos.x).signum(), "{listener:?} in `{}`, line {}", scene.id, talk.line);
        }
        if scene.id == "mara_competence_of_two_vosses" {
            spoke.insert(talk.cast[place].clone());
        }
        if spoke.len() == 3 {
            return;
        }
    }
    panic!("the three of the scene did not each speak: {spoke:?}");
}

/// Each tick is done again from 8 ticks before: the talk repeats no line and skips
/// none, and each body faces the same way.
#[test]
fn a_rewind_repeats_no_line() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options("mara_tavern").with_sync_test_rollback_settings(8, 10),
    ).expect("the room boots");
    sim.step_n(base(), 60);
    sim.teleport_player((470.0, 480.0));
    let mut lines = Vec::new();
    for _ in 0..330 {
        sim.step(base());
        let talks = sim.world().resource::<RoomTalks>();
        let line = talks.playing().map(|(_, talk)| (talk.scene, talk.line)).next();
        if line.is_some() && lines.last() != Some(&line) {
            lines.push(line);
        }
    }
    sim.rollback_health().unwrap_or_else(|error| panic!("the replay differs: {error}"));
    let lines: Vec<_> = lines.into_iter().flatten().collect();
    assert!(lines.len() >= 2 && lines.windows(2).all(|pair| pair[1] == (pair[0].0, pair[0].1 + 1)), "{lines:?}");
}

/// Stand Scout at `x` on the floor of `body` and press Interact until the talk with it
/// is open and Scout stands still.
fn talk_to(sim: &mut Platformer2dSimHarness, body: Entity, x: f32) {
    use ambition_platformer2d::conversation::ActiveConversation;
    let y = sim.world().get::<BodyKinematics>(body).unwrap().pos.y;
    sim.teleport_player((x, y));
    sim.step_n(base(), 30);
    sim.step(ambition_app::AgentAction { interact: true, interact_held: true, ..base() });
    sim.step_n(base(), 90);
    assert!(sim.world().resource::<ActiveConversation>().holds(body), "the talk is open");
}

/// A person who stands turns to the player who talks to them, and back after it. The
/// ship's computer is a panel with one front, and keeps its side. Each tick is done
/// again from 8 ticks before.
#[test]
fn a_person_turns_to_the_player_and_back() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options("art_picture_palace").with_sync_test_rollback_settings(8, 10),
    ).expect("the room boots");
    sim.step_n(base(), 10);
    let (gale, panel) = (who(&mut sim, "npc_art_gale_anne_herd", 470.0), who(&mut sim, "npc_art_mal9000", 1840.0));
    let (at, before) = (sim.world().get::<BodyKinematics>(gale).unwrap().pos.x, facing(&sim, gale));
    talk_to(&mut sim, gale, at - before * 34.0);
    assert_eq!(facing(&sim, gale), -before, "it looks at Scout");
    let panel_at = sim.world().get::<BodyKinematics>(panel).unwrap().pos.x;
    let side = facing(&sim, panel);
    // On the same side, out of reach.
    let y = sim.world().get::<BodyKinematics>(gale).unwrap().pos.y;
    sim.teleport_player((at - before * 260.0, y));
    sim.step_n(base(), 60);
    assert_eq!(facing(&sim, gale), -before, "it looks on for a moment");
    sim.step_n(base(), 60);
    assert_eq!(facing(&sim, gale), before, "it turned back");
    talk_to(&mut sim, panel, panel_at - side * 30.0);
    assert_eq!(facing(&sim, panel), side);
    sim.rollback_health().unwrap_or_else(|error| panic!("the replay differs: {error}"));
}

#[test]
fn a_guest_sees_the_same_turns_at_the_tavern_table() {
    use ambition_hosted_world::bevy_replicon::{prelude::ConnectedClient, test_app::ServerTestAppExt as _};
    use ambition_hosted_world::{GuestSeat, HostedRole, InputFromSeat, LocalSeat};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use crate::a_hosted_guest_shows_the_hosts_bodies::booted_in;
    use crate::hosted_world::{bodies, simulate_nothing};

    let mut host = booted_in("mara_tavern", HostedRole::Host, |_| {});
    let mut guest = booted_in("mara_tavern", HostedRole::Guest, |_| {});
    simulate_nothing(&mut guest);
    guest.world_mut().insert_resource(LocalSeat(PlayerSlot(1)));
    guest.world_mut().insert_resource(InputFromSeat(PlayerSlot(0)));
    host.app_mut().connect_client(guest.app_mut());
    let world = host.world_mut();
    let client = world.query_filtered::<Entity, With<ConnectedClient>>().single(world).unwrap();
    world.entity_mut(client).insert(GuestSeat(PlayerSlot(1)));
    host.teleport_player((470.0, 480.0));
    let mut speakers = std::collections::BTreeSet::new();
    for _ in 0..900 {
        host.app_mut().update();
        host.app_mut().exchange_with_client(guest.app_mut());
        guest.app_mut().update();
        let world = host.world();
        let Some((_, talk)) = world.resource::<RoomTalks>().playing().next() else { continue };
        if world.resource::<ambition_platformer2d::time::SimTick>().0 != talk.began + 30 { continue; }
        let scene = &world.resource::<OverheardScenes>().0[talk.scene];
        let speaker = scene.speakers.iter().position(|name| *name == scene.lines[talk.line].0).unwrap();
        let cast = talk.cast.clone();
        let local = bodies(&mut host, None);
        let remote = bodies(&mut guest, None);
        for id in &cast {
            assert_eq!(remote[id][4], local[id][4], "{id:?}");
        }
        speakers.insert(cast[speaker].clone());
        if speakers.len() >= 2 { return; }
    }
    panic!("the talk did not change speakers");
}
