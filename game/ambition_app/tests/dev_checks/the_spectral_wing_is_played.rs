//! The spectral wing of Hylbert's Hotel, played by keys from the lobby to the
//! treasury (`common::play`). Watch it with
//! `scripts/dev/film_play.sh spectral_wing`.
//!
//! The way is the one that has no walk back: up the stair to the suites, down
//! the chute, back over the gap, and down the stair to the Reaper. Each lens
//! is solved, and the Reaper is opened, with blows of the sword.

use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::components::{ActorDisposition, EncounterMob};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};
use bevy::prelude::{Entity, World};

use super::hylberts_hotel::reaper_basis;
use crate::common::play::{From, Part, Play};
use crate::common::walk::Press;

const LOBBY: &str = "math_hotel_lobby";
const LANDING: &str = "math_hotel_spectral_landing";
const GALLERY: &str = "math_hotel_eigen_gallery";
const STAIR: &str = "math_hotel_grand_stair";
const GAP: &str = "math_hotel_spectral_gap";
const SUITES: &str = "math_hotel_shifted_suites";
const CHUTE: &str = "math_hotel_laundry_chute";
const SERVICE: &str = "math_hotel_service_landing";
const HALL: &str = "math_hotel_gram_reaper";
const TREASURY: &str = "math_hotel_spectral_treasury";
const REAPER: &str = "hylbert_hotel.gram_reaper";

const GALLERY_LIT: &str = "spectral_lens_gallery";
const GAP_LIT: &str = "spectral_lens_gap";
const SUITES_LIT: &str = "spectral_lens_suites";

const CRYSTAL: &str = "hylbert_basis_crystal";
const LEVEL: &str = "hylbert_basis_crystal_level";
const RISE: &str = "hylbert_basis_crystal_rise";
const FREE: &str = "hylbert_basis_crystal_free";

fn a_ghost(world: &World, body: Entity) -> bool {
    world.get::<ActorDisposition>(body).is_some_and(|d| d.is_hostile())
        && world.get::<CharacterForm>(body).is_some_and(|worn| !worn.id().starts_with(CRYSTAL))
}

fn flag(play: &Play, name: &str) -> bool {
    crate::alices_reading_reaches_bob::flag(&play.app, name)
}

/// The crystal of exactly this kind that is nearest to `x`.
fn crystal(play: &mut Play, kind: &str, x: f32) -> Entity {
    let mut found = play.bodies(kind);
    found.sort_by(|a, b| (a.1.x - x).abs().total_cmp(&(b.1.x - x).abs()));
    let world = play.app.world();
    found.iter().map(|(entity, _)| *entity)
        .find(|entity| world.get::<CharacterForm>(*entity).is_some_and(|worn| worn.id() == kind))
        .unwrap_or_else(|| panic!("no live {kind} in {found:?}"))
}

/// Strike the `kind` near `x` from `from` until its middle is at `to` on the
/// axis that the blow moves.
fn slide(play: &mut Play, kind: &str, x: f32, from: From, to: f32) {
    let body = crystal(play, kind, x);
    for _ in 0..8 {
        let at = play.at(body).expect("the crystal stands");
        let now = if from == From::Below { at.y } else { at.x };
        if (now - to).abs() < 3.0 { return; }
        play.strike(body, from, 5).unwrap_or_else(|why| panic!("{kind} to {to}: {why}"));
        play.wait(30);
    }
    panic!("{kind} is at {:?}, not at {to}", play.at(body));
}

/// Fight the ghosts of this room that are near, for a time at most.
fn clear_the_way(play: &mut Play, near: f32, seconds: usize) {
    let me = play.player().pos;
    let near_me = move |world: &World, body: Entity| {
        a_ghost(world, body) && world.get::<ae::BodyKinematics>(body).is_some_and(|b| b.pos.distance(me) < near)
    };
    let done = |world: &World| {
        let mut all = world.try_query::<(Entity, &BodyHealth)>().expect("bodies are registered");
        !all.iter(world).any(|(body, health)| health.alive() && near_me(world, body))
    };
    if let Err(why) = play.fight(near_me, done, me, seconds) {
        eprintln!("[play] went on past a ghost: {}", &why[..why.len().min(160)]);
    }
    play.land();
}

#[test]
#[ignore = "dev check: change the spectral wing, or to watch it"]
fn the_spectral_wing_is_played_from_the_lobby_to_the_treasury() {
    let mut play = Play::open("spectral_wing", LOBBY);
    crate::common::walk::the_designed_kit(&mut crate::common::walk::Keys::new(&mut play.app));
    play.part(Part { name: "landing", room: LOBBY, at: None, flags: &[] }, landing)
        .part(Part { name: "gallery", room: GALLERY, at: None, flags: &[] }, gallery)
        .part(Part { name: "suites", room: STAIR, at: None, flags: &[GALLERY_LIT] }, suites)
        .part(Part { name: "gap", room: GAP, at: Some(ae::Vec2::new(2190.0, 680.0)), flags: &[GALLERY_LIT, SUITES_LIT] }, gap)
        .part(Part { name: "well", room: STAIR, at: None, flags: &[GALLERY_LIT, SUITES_LIT, GAP_LIT] }, well)
        .part(Part { name: "reaper", room: HALL, at: None, flags: &[GALLERY_LIT, SUITES_LIT, GAP_LIT] }, reaper)
        .wrap();
}

fn landing(play: &mut Play) {
    play.chapter("Hylbert's Hotel: the spectral wing");
    play.cheat_no_damage();
    play.go(LANDING, Some("math_hotel_lobby_spectral"));
    play.chapter("The spectral landing");
    play.say("The service lift is locked from below. It is the shortcut for later.");
    clear_the_way(play, 1200.0, 12);
    play.go(GALLERY, None);
}

fn lit(play: &mut Play, name: &str) {
    assert!(play.until(120, |play| flag(play, name)), "{name} is lit (crystals {:?})", play.bodies(CRYSTAL));
    play.wait(60);
}

fn gallery(play: &mut Play) {
    play.chapter("The Eigen Gallery");
    play.cheat_no_damage();
    clear_the_way(play, 1000.0, 25);
    play.say("The first lens: strike a crystal to slide it. The line must go through the lens.");
    slide(play, LEVEL, 1520.0, From::West, 1584.0);
    lit(play, GALLERY_LIT);
    play.go(STAIR, None);
}

fn suites(play: &mut Play) {
    play.chapter("The Grand Stair");
    play.cheat_no_damage();
    play.say("The hub. Up to the suites first.");
    play.go(SUITES, None);
    play.chapter("The Shifted Suites");
    play.say("The turndown service: three waves of ghosts.");
    suites_fight(play);
    play.say("One of these crystals is off the line for good. Break it.");
    break_it(play);
    play.say("Then slide the other two onto the line.");
    slide(play, LEVEL, 1592.0, From::West, 1656.0);
    slide(play, FREE, 1832.0, From::West, 1896.0);
    slide(play, FREE, 1896.0, From::Below, 576.0);
    lit(play, SUITES_LIT);
    play.go(CHUTE, None);
    play.chapter("The Laundry Chute");
    play.say("The way between the two branches.");
    play.go(GAP, None);
}

fn gap(play: &mut Play) {
    play.chapter("The Spectral Gap");
    play.cheat_no_damage();
    play.say("This lens has a crystal that rises: strike it from below.");
    slide(play, LEVEL, 1624.0, From::East, 1560.0);
    slide(play, RISE, 1848.0, From::Below, 568.0);
    lit(play, GAP_LIT);
    cross_the_gap(play);
    play.go(STAIR, None);
}

fn well(play: &mut Play) {
    play.chapter("Down the well");
    play.cheat_no_damage();
    play.say("Both lenses are lit, so the Reaper's seal is open.");
    play.go(SERVICE, None);
    play.say("The breaker opens the lift, the shortcut back to the entrance.");
    play.go_to(ae::Vec2::new(332.0, 552.0), "the breaker");
    play.interact();
    play.go(HALL, None);
}

fn reaper(play: &mut Play) {
    play.cheat_no_damage();
    the_reaper(play);
    play.go(TREASURY, None);
    play.chapter("The treasury");
    play.wait(180);
}

fn suites_fight(play: &mut Play) {
    const FIGHT: &str = "spectral_turndown";
    let cleared = |world: &World| world.resource::<AmbitionGameSave>().data().encounter(FIGHT) == PersistedEncounterState::Cleared;
    play.go_to(ae::Vec2::new(400.0, 700.0), "the middle of the suites");
    play.fight(|world, body| world.get::<EncounterMob>(body).is_some(), cleared, ae::Vec2::new(700.0, 680.0), 150)
        .unwrap_or_else(|why| panic!("the turndown service: {why}"));
    play.land();
    play.wait(60);
}

/// The crystal that breaks hangs over a ledge.
fn break_it(play: &mut Play) {
    let body = crystal(play, CRYSTAL, 1720.0);
    play.go_to(ae::Vec2::new(1700.0, 608.0), "the ledge under the crystal");
    for _ in 0..4 {
        if play.health(body).is_none() { return; }
        play.strike(body, From::Below, 6).unwrap_or_else(|why| panic!("the crystal that breaks: {why}"));
    }
    assert!(play.health(body).is_none(), "the crystal broke");
}

/// From the east: over the loose ledges, then on the carrier.
fn cross_the_gap(play: &mut Play) {
    play.chapter("Over the gap");
    play.say("Loose ledges fall under you.");
    play.go_to(ae::Vec2::new(1424.0, 704.0), "the edge of the second hole");
    for x in [1264.0, 1120.0, 990.0] {
        assert!(play.leap(x), "a leap to {x} landed at {:?}", play.feet());
    }
    assert!(play.feet().y < 720.0, "over the loose ledges, not under them: {:?}", play.feet());
    play.say("Then a carrier.");
    play.go_to(ae::Vec2::new(812.0, 704.0), "the edge of the first hole");
    // It is near when its middle is in the last part of its way.
    for _ in 0..900 {
        let (at, size) = play.platform("gap_carrier");
        if at.x + size.x > 760.0 { break; }
        play.wait(1);
    }
    let landed = play.leap_onto(|play| { let (at, size) = play.platform("gap_carrier"); at.x + size.x * 0.5 });
    assert!(landed && play.feet().y < 700.0, "on the carrier: {:?}", play.feet());
    for _ in 0..900 {
        if play.platform("gap_carrier").0.x < 440.0 { break; }
        play.wait(1);
    }
    assert!(play.leap(380.0) && play.feet().y < 720.0, "off the carrier: {:?}", play.feet());
}

/// The Reaper's rule, played: break crystals until those left are on one line,
/// lure him over the line, and strike him while he is open. Each turn reads
/// the live hall, so a crystal that a stray blow moved is no surprise.
fn the_reaper(play: &mut Play) {
    use reaper_basis::*;
    play.chapter("The Gram Reaper");
    play.say("His crystals guard him while they span the plane.");
    play.go_to(ae::Vec2::new(680.0, 704.0), "the hall");
    let fallen = |play: &Play| play.app.world().resource::<AmbitionGameSave>().data().boss(REAPER) == PersistedEncounterState::Cleared;
    let mut said = std::collections::BTreeSet::new();
    let mut tell = |play: &mut Play, what: &'static str| if said.insert(what) { play.say(what) };
    for turn in 0..400 {
        if fallen(play) { break; }
        let Some((boss, hp)) = reaper_hp(&mut play.app) else { play.wait(10); continue };
        if hp <= 0 { play.wait(10); continue; }
        let nodes = crystals(&mut play.app);
        if !guarded(&mut play.app) && !nodes.is_empty() || !guarded(&mut play.app) && !reaper(&mut play.app).2 {
            tell(play, "They are on one line with his heart: he is open.");
            beat(play, boss);
            continue;
        }
        if nodes.is_empty() || reaper(&mut play.app).2 { play.wait(10); continue; }
        let held = anchors(&mut play.app);
        let is_held = |node: Entity| held.iter().any(|(e, _)| *e == node);
        // A crystal that breaks is on the anchors' line, or in the way.
        let loose: Vec<(Entity, ae::Vec2)> = nodes.iter().copied()
            .filter(|(e, at)| !is_held(*e) && !(held.len() == 2 && distance_from_line(held[0].1, held[1].1, *at) < 6.0))
            .collect();
        eprintln!("[play] turn {turn}: hp {hp}, {} crystals, {} held, {} loose", nodes.len(), held.len(), loose.len());
        if (held.is_empty() && nodes.len() > 2) || (held.len() == 2 && !loose.is_empty()) {
            tell(play, if held.is_empty() { "Break one crystal: the two that are left make a line." }
                else { "Break the ones with no arrows. The others only slide." });
            let me = play.player().pos;
            let (node, at) = *loose.iter().min_by(|a, b| a.1.distance(me).total_cmp(&b.1.distance(me))).unwrap();
            let from = if me.x < at.x { From::West } else { From::East };
            if let Err(why) = play.strike(node, from, 2) { eprintln!("[play] {}", &why[..why.len().min(200)]); }
            continue;
        }
        let (a, b) = if held.len() == 2 { (held[0].1, held[1].1) } else { (nodes[0].1, nodes[nodes.len() - 1].1) };
        let x = crossing(a, b, core(&mut play.app).y);
        if (300.0..1280.0).contains(&x) && (x - a.x).abs() > 40.0 && (x - b.x).abs() > 40.0 || held.is_empty() {
            tell(play, "Now stand where he will cross the line to reach you.");
            lure(play, boss);
        } else {
            tell(play, "Their line does not reach him. Strike one from below to tilt it.");
            let node = held.iter().map(|(e, _)| *e)
                .find(|e| play.app.world().get::<CharacterForm>(*e).is_some_and(|worn| !worn.id().ends_with("basis_anchor")))
                .expect("a crystal that goes up");
            if let Err(why) = play.strike(node, From::Below, 3) { eprintln!("[play] {}", &why[..why.len().min(200)]); }
        }
    }
    assert!(play.until(900, |play| fallen(play)), "the Reaper fell (he has {:?})", reaper_hp(&mut play.app));
    play.say("The treasury opens when he falls.");
    play.land();
    play.wait(240);
}

/// Swing at the open Reaper until he is shut again.
fn beat(play: &mut Play, boss: Entity) {
    use reaper_basis::*;
    let mut since = 0;
    for _ in 0..600 {
        if guarded(&mut play.app) || play.health(boss).is_none() || reaper(&mut play.app).2 { break; }
        let (at, me) = (play.at(boss).unwrap(), play.player());
        let off = at.x - me.pos.x;
        since += 1;
        let press = if off.abs() > 70.0 {
            Press { axis: off.signum(), ..Press::default() }
        } else if me.facing * off < 0.0 {
            Press { axis: off.signum(), ..Press::default() }
        } else if since > 17 {
            since = 0;
            Press { attack: true, ..Press::default() }
        } else {
            Press::default()
        };
        play.step(press);
    }
    play.step(Press::default());
}

/// Lead him over the line of the crystals by walking. He keeps 118 px from
/// the player, on the side he is on.
fn lure(play: &mut Play, boss: Entity) {
    use reaper_basis::*;
    for _ in 0..600 {
        if !guarded(&mut play.app) || reaper(&mut play.app).2 { break; }
        let mut nodes = anchors(&mut play.app);
        if nodes.len() < 2 { nodes = crystals(&mut play.app); }
        if nodes.len() < 2 { break; }
        let (centre, heart) = (play.at(boss).unwrap(), core(&mut play.app));
        let x = crossing(nodes[0].1, nodes[nodes.len() - 1].1, heart.y) - (heart.x - centre.x);
        let stand = (x + 118.0 * (x - centre.x).signum()).clamp(120.0, 1380.0);
        let off = stand - play.player().pos.x;
        play.step(Press { axis: if off.abs() < 8.0 { 0.0 } else { off.signum() }, ..Press::default() });
    }
    play.step(Press::default());
}
