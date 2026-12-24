//! A player takes an instrument at the inn while the band plays.
#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::actors::body::{performance::{PlayingItem, SittingIn}, seating::FurnitureUse};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::engine_core::{ActivityPress, BodyKinematics, ControlButton, ControlButtons, ControlFrame};
use ambition_platformer2d::held_items::{GroundItem, ItemCustody};
use ambition_platformer2d::interaction_runtime::{InteractOperation, InteractSelection};
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::time::{DayClock, DayCycle};
use ambition_tables::band::{rules::RunEvent, Ask, BandPlayer, BandSong, BandSongs};
use ambition_tables::claim::AtActivity;
use bevy::prelude::{Entity, Vec2, World};

use crate::common::{base, fixed_60hz_room_options, walk::the_player};
use crate::two_players_two_live_rooms::{bob_beside_alice, put_bob_at};

pub(crate) const INN: &str = "hobford_plough";
/// The hour of the evening set.
pub(crate) const SET: f32 = 16.0;
const PIANO: &str = "inn_stage_piano";

fn who(world: &mut World, character: &str) -> Entity {
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == character).unwrap().0
}

fn the_inn() -> Platformer2dSimHarness {
    Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(INN).with_start_hour(SET)).expect("the inn boots")
}

/// In a day that began at [`SET`], the inn's band has started its evening set.
fn the_band_plays(sim: &mut Platformer2dSimHarness) -> Entity {
    sim.step(base());
    let mara = who(sim.world_mut(), "npc_hobford_bard_mara");
    for _ in 0..2400 {
        if has_the_piano(sim.world(), mara) {
            return mara;
        }
        sim.step(base());
    }
    panic!("Mara did not sit down at the piano");
}

fn has_the_piano(world: &World, body: Entity) -> bool {
    world.get::<FurnitureUse>(body).and_then(FurnitureUse::performance).is_some_and(|(slot, _)| slot == PIANO)
}

/// Where a body stands to play the piano.
fn at_the_piano(sim: &mut Platformer2dSimHarness, body: Entity) -> Vec2 {
    let scout = the_player(sim.world_mut());
    let (floor, _) = crate::hobford_table_gathering::stool_points(sim.world(), scout, PIANO);
    floor - Vec2::new(0.0, sim.world().get::<BodyKinematics>(body).unwrap().size().y * 0.5)
}

fn scout_sits_in(sim: &mut Platformer2dSimHarness) -> Entity {
    let scout = the_player(sim.world_mut());
    let at = at_the_piano(sim, scout);
    sim.teleport_player((at.x, at.y));
    sim.step_n(base(), 8);
    assert!(
        matches!(sim.world().resource::<InteractSelection>().of(scout).map(|on| on.operation), Some(InteractOperation::Play(_))),
        "{:?}", sim.world().resource::<InteractSelection>().of(scout),
    );
    sim.step(AgentAction { interact: true, ..base() });
    sim.step_n(base(), 2);
    assert_eq!(sim.world().get::<SittingIn>(scout).map(SittingIn::slot), Some(PIANO));
    scout
}

fn bob_joins(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    let bob = world.query::<(Entity, &FeatureId)>().iter(world).find(|(_, id)| id.0 == "ow1_bob").unwrap().0;
    let at = at_the_piano(sim, bob);
    put_bob_at(sim, at);
    sim.rebase_rollback_history().unwrap();
    sim.step_n(base(), 8);
    sim.drive_seat(1, ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::INTERACT).hold(ControlButton::INTERACT),
        ..Default::default()
    });
    sim.step(base());
    sim.step_n(base(), 2);
    assert_eq!(sim.world().get::<SittingIn>(bob).map(SittingIn::slot), Some(PIANO), "a second player doubles the piano");
    bob
}

fn song(sim: &Platformer2dSimHarness) -> Option<&BandSong> {
    ambition_tables::claim::games_everywhere::<BandSongs>(sim.world()).into_iter().find_map(|songs| songs.0.get("hobford_inn")).map(|song| &**song)
}

/// The lanes that a player with perfect hands holds in the next tick.
fn hands(song: &BandSong, player: &BandPlayer) -> ActivityPress {
    let at = song.now() + 1.0 / 60.0;
    let chart = player.run.chart();
    let near = chart.notes.iter().filter(|note| note.time <= at && at < note.end().max(note.time + 0.06));
    Ask::Hands(near.fold(0, |down, note| down | note.lanes)).press()
}

fn facts(sim: &Platformer2dSimHarness) -> Vec<String> {
    let mut facts: Vec<_> = sim.world().resource::<AmbitionGameSave>().data().flags().iter()
        .filter(|flag| flag.on).filter_map(|flag| flag.id.strip_prefix("song.hobford_inn.")).map(str::to_owned).collect();
    facts.sort();
    facts
}

/// The musician gives the piano up, Scout sits at it, and the song starts.
/// When Scout leaves, the musician comes back.
#[test]
fn a_musician_gives_scout_the_piano_and_takes_it_back() {
    let mut sim = the_inn();
    let mara = the_band_plays(&mut sim);
    let scout = scout_sits_in(&mut sim);
    sim.step_n(base(), 60);
    let world = sim.world();
    assert!(!has_the_piano(world, mara), "two bodies are on one bench");
    assert!(world.get::<FurnitureUse>(scout).is_some(), "Scout sits at the piano");
    let playing = song(&sim).expect("the song has started");
    assert_eq!((playing.players.len(), playing.players[0].slot.as_str()), (1, PIANO));
    sim.step(AgentAction { activity: ActivityPress::LEAVE, ..base() });
    sim.step_n(base(), 60);
    assert!(song(&sim).is_none());
    assert!(sim.world().get::<SittingIn>(scout).is_none() && sim.world().get::<AtActivity>(scout).is_none());
    assert!(sim.world().get::<FurnitureUse>(scout).is_none(), "Scout stands up");
    assert_eq!(facts(&sim), ["left", "played"]);
    let at = at_the_piano(&mut sim, scout);
    sim.teleport_player((at.x - 160.0, at.y));
    for _ in 0..2400 {
        if has_the_piano(sim.world(), mara) {
            return;
        }
        sim.step(base());
    }
    panic!("Mara did not come back to the piano");
}

/// Scout takes the guitar off its stand and puts it down again.
#[test]
fn scout_borrows_the_guitar_and_puts_it_down() {
    let mut sim = the_inn();
    the_band_plays(&mut sim);
    let sable = who(sim.world_mut(), "npc_hobford_bard_sable");
    for _ in 0..2400 {
        if sim.world().get::<PlayingItem>(sable).is_some_and(|item| item.playing_at() == Some("inn_stage_guitar")) {
            break;
        }
        sim.step(base());
    }
    let scout = the_player(sim.world_mut());
    let at = {
        let world = sim.world();
        let half = |body| world.get::<BodyKinematics>(body).unwrap().size().y * 0.5;
        let at = world.get::<BodyKinematics>(sable).unwrap().pos;
        (at.x, at.y + half(sable) - half(scout))
    };
    sim.teleport_player(at);
    sim.step_n(base(), 8);
    sim.step(AgentAction { interact: true, ..base() });
    sim.step_n(base(), 60);
    assert_eq!(sim.world().get::<SittingIn>(scout).map(SittingIn::slot), Some("inn_stage_guitar"));
    let world = sim.world_mut();
    let guitar = world.query::<(Entity, &GroundItem)>().iter(world).find(|(_, item)| item.spec.id.as_str() == "band_guitar").unwrap().0;
    assert!(sim.world().get::<PlayingItem>(sable).is_none());
    assert!(sim.world().get::<ItemCustody>(guitar).unwrap().held_by(scout));
    sim.step(AgentAction { activity: ActivityPress::LEAVE, ..base() });
    sim.step_n(base(), 10);
    assert!(!sim.world().get::<ItemCustody>(guitar).unwrap().held_by(scout), "the guitar stays at the inn");
}

/// Two players finish one song on the same instrument. The second starts at a
/// bar. A note that one of them hits and the other misses is a hit and a miss.
#[test]
fn two_players_finish_one_song_on_one_piano() {
    let mut sim = the_inn();
    bob_beside_alice(&mut sim, INN, Some(PlayerSlot(1)));
    the_band_plays(&mut sim);
    let scout = scout_sits_in(&mut sim);
    sim.step_n(base(), 600);
    let bob = bob_joins(&mut sim);
    let joined = song(&sim).unwrap();
    assert_eq!(joined.players.len(), 2);
    let from = joined.players[1].from;
    let chart = joined.players[0].run.chart().clone();
    assert!(from > joined.now() && joined.players[1].run.chart().beats.iter().any(|beat| beat.bar && beat.time == from));

    let (mut hits, mut misses) = (Vec::new(), Vec::new());
    let mut told = [0; 2];
    for _ in 0..60 * 150 {
        let Some(now) = song(&sim) else { break };
        for (player, told) in now.players.iter().zip(&mut told) {
            let from = *told;
            for (serial, event) in player.events.iter().filter(|(serial, _)| *serial >= from) {
                *told = serial + 1;
                match (player.seat, event) {
                    (1, RunEvent::Hit { note }) => hits.push(*note),
                    (0, RunEvent::Missed { note, .. }) => misses.push(*note),
                    _ => {}
                }
            }
        }
        let press = |seat: u8| now.players.iter().find(|player| player.seat == seat).map_or(ActivityPress::NONE, |player| hands(now, player));
        // Scout rests from second 40 to second 44.
        let scouts = if (40.0..44.0).contains(&now.now()) { Ask::Hands(0).press() } else { press(0) };
        let bobs = press(1);
        sim.drive_seat(1, ControlFrame { activity: bobs, ..Default::default() });
        sim.step(AgentAction { activity: scouts, ..base() });
    }
    // What Scout missed alone, before the other player came in, is no answer.
    misses.retain(|note| chart.notes[*note as usize].time >= from);
    assert!(!misses.is_empty() && misses.iter().all(|note| hits.contains(note)), "{misses:?} are also hits of the other player");
    assert!(song(&sim).is_none(), "the song is over and the stage is free");
    assert_eq!(facts(&sim), ["great", "played", "players.more", "players.played"]);
    for body in [scout, bob] {
        assert!(sim.world().get::<SittingIn>(body).is_none() && sim.world().get::<AtActivity>(body).is_none());
    }
}

/// Two peers play in one song and agree on every row at every confirmed frame.
#[test]
fn two_peers_play_in_one_song() {
    use crate::two_peers::{two_prepared_peers, Poison};
    let play = |frame: i32, period: i32| ControlFrame {
        activity: if frame % period == 0 { Ask::Hands((frame / period % 32) as u8).press() } else { ActivityPress::NONE },
        ..Default::default()
    };
    static PLAY: std::sync::OnceLock<fn(i32, i32) -> ControlFrame> = std::sync::OnceLock::new();
    let _ = PLAY.set(play);
    let (mut outcome, alice) = two_prepared_peers(
        INN,
        |frame| PLAY.get().unwrap()(frame, 7),
        |frame| PLAY.get().unwrap()(frame, 11),
        Poison::None,
        300,
        |sim| {
            the_band_plays(sim);
            scout_sits_in(sim);
            bob_joins(sim);
        },
    );
    assert!(outcome.rollbacks > 0, "control: no peer rolled back, so no press was predicted wrong");
    // Each peer draws the track of its own player.
    for drawn in ["transform::Transform", "global_transform::GlobalTransform"] {
        outcome.differing.retain(|row, _| !row.ends_with(drawn));
    }
    assert_eq!((outcome.healths, outcome.differing), ((Ok(()), Ok(())), Default::default()));
    let song = song(&alice).expect("the song goes on");
    assert_eq!(song.players.len(), 2);
    assert!(song.players.iter().any(|player| player.run.hits() + player.run.misses() > 0), "nobody came to a note");
}

#[test]
#[ignore = "needs a wgpu adapter; captures two players on the piano, each with a track"]
fn each_players_track_is_drawn_in_its_view() {
    use crate::alices_reading_reaches_bob::put_body_at;
    use crate::local_play_modes::{capture_frame, gpu_app, seat_one_bodies, split_session, tap, the_primary};
    use crate::neighbor_prefetch_prepares_rooms::cross;
    use bevy::prelude::{GamepadButton, PostUpdate};
    let mut host = gpu_app("ambition-two-on-one-piano.png");
    host.add_systems(PostUpdate, crate::tables_in_the_world::photograph_the_activities);
    let (mut app, pads) = split_session(host);
    let bodies = [the_primary(&mut app), seat_one_bodies(&mut app)[0]];
    for (slot, body) in bodies.into_iter().enumerate() {
        cross(&mut app, body, PlayerSlot(slot as u8), INN);
    }
    let cycle = *app.world().resource::<DayCycle>();
    *app.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, SET);
    let mara = who(app.world_mut(), "npc_hobford_bard_mara");
    for _ in 0..2400 {
        if has_the_piano(app.world(), mara) { break; }
        app.update();
    }
    assert!(has_the_piano(app.world(), mara), "Mara did not sit down at the piano");
    for (body, pad) in bodies.into_iter().zip(&pads) {
        let (floor, _) = crate::hobford_table_gathering::stool_points(app.world(), body, PIANO);
        let half = app.world().get::<BodyKinematics>(body).unwrap().size().y * 0.5;
        put_body_at(&mut app, body, floor - Vec2::new(0.0, half));
        for _ in 0..10 { app.update(); }
        tap(&mut app, *pad, GamepadButton::RightTrigger);
        for _ in 0..10 { app.update(); }
        assert_eq!(app.world().get::<SittingIn>(body).map(SittingIn::slot), Some(PIANO));
    }
    for _ in 0..900 { app.update(); }
    assert_eq!(ambition_tables::claim::games_everywhere::<BandSongs>(app.world()).into_iter().find_map(|songs| songs.0.get("hobford_inn")).map(|song| song.players.len()), Some(2));
    capture_frame(&mut app);
}
