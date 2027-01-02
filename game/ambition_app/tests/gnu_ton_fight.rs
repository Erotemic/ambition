//! GNU-ton's fight, played headlessly in the real arena: the authored room, the
//! authored pair, the scripted pattern, and the conductor module that performs
//! it (`ambition_content_modules::gnu_ton::conductor`).

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode,
};
use ambition_content::bosses::gnu_ton::{GNU_TON_ID, conductor_of};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::{
    BodyHealth, Invulnerability, Limb, LimbRig, LimbSlot,
};
use ambition_platformer2d::characters::brain::{BossAttackProfile, BossAttackState};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::mount::BackLedge;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::sim_view::ActorAnimIndex;
use bevy::prelude::*;

const ARENA: &str = "gnu_ton_arena";

fn arena() -> Platformer2dSimHarness {
    arena_in(ARENA)
}

fn arena_in(room: &str) -> Platformer2dSimHarness {
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        // ⚠ REQUIRED: the tolerant road falls back to the start room, which has
        // no GNU-ton, and every assertion below would be vacuous.
        .with_required_start_room(room);
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the gnu-ton arena builds headlessly");
    // The hall wakes with the room, and he arrives: from the ledge by its top
    // door he leaps onto the giant's shoulders (`ch::arrival`, 2.6 s, in the
    // intro). The fight starts with him in the saddle.
    for _ in 0..ARRIVED {
        sim.step(AgentAction::default());
    }
    sim
}

/// The near line of the punch's pair: the end of the pair with its first
/// look (the conductor asks for `looks: [24, 25]`, near then far). Its
/// normal says nothing: a line of the left arm faces down (round 3).
fn is_near_line(look: &ambition_platformer2d::portal::PortalLook) -> bool {
    use ambition_platformer2d::portal::{PortalChannel, PortalChannelColor};
    look.0 == PortalChannel::Authored(PortalChannelColor::Indexed(24))
}

/// The frames from the build of the hall until he is in his saddle.
const ARRIVED: usize = 30 + 160; // `choreography::arrival::LEN` (2.6 s) at 60 Hz, and a little more.

/// A fist of the giant: its two hands, not its hoof (a limb that is always
/// on its leg).
fn is_fist(limb: &Limb) -> bool {
    limb.slot == LimbSlot::HAND_LEFT || limb.slot == LimbSlot::HAND_RIGHT
}

/// The giant GNU-ton fights beside (the arena authors it as his partner; he
/// does not ride it).
fn scholar_mount(world: &mut World) -> Entity {
    let scholar = world.query::<(Entity, &BossConfig)>().iter(world)
        .find_map(|(body, boss)| (boss.behavior.id == GNU_TON_ID).then_some(body))
        .expect("GNU-ton");
    let (giant, rides) = ambition_platformer2d::boss_encounter::conduct::conducted_host(world, scholar).expect("GNU-ton fights beside a giant");
    assert!(!rides, "GNU-ton rides his giant: the arena authors them as partners");
    giant
}

fn place_player(sim: &mut Platformer2dSimHarness, at: ae::Vec2) {
    arrive(sim, at, ae::movement::TransitVelocity::Zero);
}

fn arrive(sim: &mut Platformer2dSimHarness, at: ae::Vec2, velocity: ae::movement::TransitVelocity) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel), PrimaryPlayerOnly>();
    let (mut clusters, mut model) = q.iter_mut(world).next().expect("the player");
    let mut clusters = clusters.as_clusters_mut();
    ae::movement::transit_body(&mut model, &mut clusters, at, velocity);
}

fn player(sim: &mut Platformer2dSimHarness) -> (ae::BodyKinematics, i32) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<(&ae::BodyKinematics, &BodyHealth), PrimaryPlayerOnly>();
    let (kin, health) = q.iter(world).next().expect("the player");
    (kin.clone(), health.current())
}

fn untouchable_player(sim: &mut Platformer2dSimHarness) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&mut BodyHealth, PrimaryPlayerOnly>();
    for mut health in q.iter_mut(world) {
        health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
    }
}

/// Lift [`untouchable_player`]: the buck's throw is a hit, and an untouchable
/// body refuses it.
fn touchable_player(sim: &mut Platformer2dSimHarness) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&mut BodyHealth, PrimaryPlayerOnly>();
    for mut health in q.iter_mut(world) {
        health.health.invulnerable.set(Invulnerability::SCRIPTED, false);
    }
}

/// The buck THROWS: within a few frames of its strike the player flies away
/// from him, and comes down OFF the gnu's back — below its top or clear of its
/// ends, not popped up to land back where they stood.
fn thrown_off_the_back(sim: &mut Platformer2dSimHarness, back: ae::Aabb, within: usize) {
    let away = {
        let (kin, _) = player(sim);
        (kin.pos.x - (back.min.x + back.max.x) * 0.5).signum()
    };
    let mut seen = Vec::new();
    for _ in 0..within {
        sim.step(AgentAction::default());
        let (kin, _) = player(sim);
        let now = scene(sim);
        let under: Vec<Option<f32>> = shoulder_lines(&now).into_iter().map(|line| top_under(line, &kin).map(f32::round)).collect();
        seen.push((
            kin.pos.x.round(),
            (kin.pos.y + kin.size().y * 0.5).round(),
            kin.vel.x.round(),
            kin.vel.y.round(),
            now.giant.pos.y.round(),
            under,
            giant_pin(sim).map(|p| p.0[0].clone()),
        ));
        if kin.vel.x * away > 300.0 {
            break;
        }
    }
    let (kin, _) = player(sim);
    assert!(kin.vel.x * away > 300.0, "the buck did not throw the player away ({away}) from him: {seen:?}; {:?}", scene(sim).scholar.pos);
    let mut trail = Vec::new();
    for _ in 0..90 {
        sim.step(AgentAction::default());
        let (kin, _) = player(sim);
        let feet = kin.pos.y + kin.size().y * 0.5;
        trail.push((kin.pos.x.round(), feet.round()));
        if feet > back.min.y + 40.0 || kin.pos.x < back.min.x - 20.0 || kin.pos.x > back.max.x + 20.0 {
            return;
        }
    }
    panic!("the thrown player did not come down off the gnu's back {back:?}: feet {trail:?}");
}

#[derive(Debug)]
struct Scene {
    scholar: ae::BodyKinematics,
    scholar_hp: i32,
    /// The move he performs, by the `Special` key his pattern names it with,
    /// and whether it strikes.
    performing: Option<(&'static str, bool)>,
    floor: f32,
    giant: ae::BodyKinematics,
    giant_unmirrored: bool,
    /// The gnu's back, as its character authors it.
    giant_back: BackLedge,
    /// The scholar's seat on the gnu, from its centre, as the gnu has it now
    /// (it rises and falls with the drawn shoulder it is on).
    seat: ae::Vec2,
    /// The side the gnu is drawn toward, from the presentation read-model.
    giant_drawn_side: f32,
    /// Left fist first: body, health, max health.
    fists: Vec<(ae::BodyKinematics, i32, i32)>,
}

fn scene(sim: &mut Platformer2dSimHarness) -> Scene {
    let world = sim.world_mut();
    let (entity, scholar, scholar_hp) = world
        .query::<(Entity, &BossConfig, &ae::BodyKinematics, &BodyHealth)>()
        .iter(world)
        .find(|(_, config, ..)| config.behavior.id == GNU_TON_ID)
        .map(|(entity, _, kin, health)| (entity, kin.clone(), health.current()))
        .expect("GNU-ton is in the arena");
    // His conductor is the `gnu_ton` module; its memory is the module's record.
    let view = conductor_of(world, entity).expect("GNU-ton, conducted");
    let performing = view.performing.map(|(mv, striking)| (mv.key(), striking));
    let floor = view.hall.expect("the conductor measured the hall").floor;
    let (giant, rig, giant_unmirrored, giant_id, giant_back, seat) = world
        .query_filtered::<(
            &ae::BodyKinematics,
            &LimbRig,
            Has<ae::Unmirrored>,
            &FeatureId,
            &BackLedge,
            &ambition_platformer2d::mount::Mountable,
        ), Without<Limb>>()
        .iter(world)
        .next()
        .map(|(kin, rig, unmirrored, id, back, mountable)| {
            (kin.clone(), rig.clone(), unmirrored, id.clone(), back.clone(), mountable.seat)
        })
        .expect("the giant gnu is in the arena, with its back");
    let giant_drawn_side = world
        .resource::<ActorAnimIndex>()
        .get(giant_id.as_str())
        .expect("the gnu has a pose row: it is drawn")
        .facing;
    let mut fists: Vec<_> = rig
        .limbs
        .iter()
        .filter(|(slot, _)| **slot == LimbSlot::HAND_LEFT || **slot == LimbSlot::HAND_RIGHT)
        .map(|(_, &fist)| {
            let kin = world.get::<ae::BodyKinematics>(fist).expect("a fist body").clone();
            let health = *world.get::<BodyHealth>(fist).expect("a fist's health");
            (kin, health.current(), health.max())
        })
        .collect();
    fists.sort_by(|a, b| a.0.pos.x.total_cmp(&b.0.pos.x));
    Scene {
        scholar,
        scholar_hp,
        performing,
        floor,
        giant,
        giant_unmirrored,
        giant_back,
        seat,
        giant_drawn_side,
        fists,
    }
}

/// The side each fist is DRAWN toward, left hand then right, from the
/// presentation read-model.
fn fist_drawn_sides(sim: &mut Platformer2dSimHarness) -> [f32; 2] {
    let world = sim.world_mut();
    let rig = world
        .query_filtered::<&LimbRig, With<ambition_platformer2d::mount::Mountable>>()
        .iter(world)
        .next()
        .expect("the giant gnu is in the arena")
        .clone();
    [LimbSlot::HAND_LEFT, LimbSlot::HAND_RIGHT].map(|slot| {
        let fist = rig.get(slot).expect("a fist in each hand slot");
        let id = world.get::<FeatureId>(fist).expect("a fist has an id").clone();
        world.resource::<ActorAnimIndex>().get(id.as_str()).expect("a fist is drawn").facing
    })
}

/// The scholar's seat at rest — where his soles rest — from the gnu's centre:
/// its row's `saddle`, on the middle of its right shoulder.
const SEAT: ae::Vec2 = ae::Vec2::new(256.0, -232.05);

fn saddle(s: &Scene) -> ae::Vec2 {
    // He stands on the seat: his centre half his height above it.
    s.giant.pos + ae::Vec2::new(s.seat.x * ae::mirror_side(s.giant.facing, s.giant_unmirrored), s.seat.y)
        - ae::Vec2::new(0.0, s.scholar.size().y * 0.5)
}


/// Stand beside `at`, facing it, and swing once; `true` when he lost health.
fn strike_him_from(sim: &mut Platformer2dSimHarness, stand: ae::Vec2, toward: f32) -> bool {
    place_player(sim, stand);
    for _ in 0..40 {
        sim.step(AgentAction { move_x: toward, ..Default::default() });
        let (me, _) = player(sim);
        if me.facing == toward && me.vel.y == 0.0 {
            break;
        }
    }
    let before = scene(sim).scholar_hp;
    for frame in 0..14 {
        sim.step(AgentAction { attack: frame == 1, attack_held: (1..5).contains(&frame), ..Default::default() });
        if scene(sim).scholar_hp < before {
            return true;
        }
    }
    false
}

/// The two shoulders of the giant where the sim has them now, left first:
/// its drawn ledges (they follow its art). Over the neck between them is no
/// ground.
fn shoulders(s: &Scene) -> Vec<ae::Aabb> {
    shoulder_lines(s)
        .into_iter()
        .map(|[a, b]| ae::aabb_from_min_size(ae::Vec2::new(a.x, a.y.min(b.y)), ae::Vec2::new(b.x - a.x, (a.y - b.y).abs())))
        .collect()
}

/// The line of each shoulder where the sim has it now (it tilts as the art
/// does), left first, each from its left end to its right end.
fn shoulder_lines(s: &Scene) -> Vec<[ae::Vec2; 2]> {
    let mut out: Vec<[ae::Vec2; 2]> = s.giant_back.drawn_lines(&s.giant, s.giant_unmirrored).map(|(ends, ..)| ends).collect();
    out.sort_by(|a, b| a[0].x.total_cmp(&b[0].x));
    out
}

/// Where a body of `kin`'s width over `line` stands on it: the highest point
/// of the line under its feet (`None` when the line is not under them).
fn top_under(line: [ae::Vec2; 2], kin: &ae::BodyKinematics) -> Option<f32> {
    let (left, right) = (kin.pos.x - kin.size().x * 0.5, kin.pos.x + kin.size().x * 0.5);
    let [a, b] = line;
    let (u0, u1) = (a.x.max(left), b.x.min(right));
    (u1 > u0).then(|| {
        let at = |x: f32| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x).max(1e-3);
        at(u0).min(at(u1))
    })
}

/// A body stands on a shoulder of the giant, where the sim has it now.
fn on_a_shoulder(s: &Scene, kin: &ae::BodyKinematics, slack: f32) -> bool {
    let feet = kin.pos.y + kin.size().y * 0.5;
    shoulder_lines(s).into_iter().any(|line| top_under(line, kin).is_some_and(|top| (feet - top).abs() <= slack))
}

/// Take the scholar's conductor away (he still rides the giant): the giant
/// stays in the row it was last drawn in, and the fight does not go on.
fn stop_the_conductor(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::boss_encounter::BossEncounter;
    let world = sim.world_mut();
    let scholar = world
        .query::<(Entity, &BossConfig)>()
        .iter(world)
        .find(|(_, config)| config.behavior.id == GNU_TON_ID)
        .map(|(e, _)| e)
        .expect("GNU-ton is in the arena");
    world.entity_mut(scholar).remove::<BossEncounter>();
}

fn on_floor(kin: &ae::BodyKinematics, floor: f32) -> bool {
    (kin.pos.y + kin.size().y * 0.5 - floor).abs() < 1.0
}

/// GNU2 does not fall: it walks a hair over its floors (the conductor's
/// `EXIT_LIFT`), so its feet are over the floor, not on it.
fn over_floor(kin: &ae::BodyKinematics, floor: f32) -> bool {
    (0.0..=3.0).contains(&(floor - (kin.pos.y + kin.size().y * 0.5)))
}

/// Phase 2 opens with a stomp whose wave and route move the player. Step past
/// it, to the demonstration's telegraph.
fn past_the_opening_stomp(sim: &mut Platformer2dSimHarness) {
    step_until(sim, 900, "the demonstration after the opening stomp", |sim| {
        scene(sim).performing == Some(("demonstrate", false))
    });
}

/// Step until `until` holds, or panic naming what it was waiting for.
fn step_until(
    sim: &mut Platformer2dSimHarness,
    frames: usize,
    what: &str,
    mut until: impl FnMut(&mut Platformer2dSimHarness) -> bool,
) {
    for _ in 0..frames {
        sim.step(AgentAction::default());
        if until(sim) {
            return;
        }
    }
    panic!("waited {frames} frames for {what}; last scene: {:?}", scene(sim));
}

/// The giant stands on the floor at its drawn size, and the scholar sits on its
/// shoulder at his: two of the complaints the rework started from.
#[test]
fn the_gnu_stands_on_the_floor_and_carries_a_person_sized_scholar() {
    let mut sim = arena();
    let s = scene(&mut sim);
    assert!(on_floor(&s.giant, s.floor), "the gnu's feet are on the floor {}: {:?}", s.floor, s.giant);
    assert!(
        s.giant.size().x > 400.0 && s.giant.size().y > 380.0,
        "the gnu is its drawn size, not a 220 box: {:?}",
        s.giant.size()
    );
    assert!(
        // His consolidated multiview sheet (2026-12-05) draws him about 83x105
        // (the v2 sheet drew 60x110): a person on a 440-wide giant.
        (50.0..95.0).contains(&s.scholar.size().x) && (90.0..125.0).contains(&s.scholar.size().y),
        "the scholar is a person, not a speck: {:?}",
        s.scholar.size()
    );
    assert!(
        (s.scholar.pos - saddle(&s)).length() < 1.0,
        "he sits in the saddle {:?}, not wherever his own brain steers: {:?}",
        saddle(&s),
        s.scholar.pos
    );
    // Standing ON the gnu's shoulders: his soles on the back the player stands
    // on, not in the air above it (he stood 11.7 wu up, on the art's shoulder
    // point, and read as floating in front of the neck).
    let right = shoulder_lines(&s)[1];
    let soles = s.scholar.pos.y + s.scholar.size().y * 0.5;
    let [a, b] = right;
    let top = a.y + (b.y - a.y) * (s.scholar.pos.x - a.x) / (b.x - a.x);
    assert!(
        (soles - top).abs() < 1.0 && (a.x..b.x).contains(&s.scholar.pos.x),
        "his soles at y {soles} stand on the gnu's right shoulder ({right:?})"
    );
    assert_eq!(s.fists.len(), 2);
    for (fist, ..) in &s.fists {
        assert!(fist.size().x > 100.0, "a fist is a giant's fist: {:?}", fist.size());
    }
}

/// The arena with the fight past its phase 1: the giant's arms are in their
/// two lines and its fists are bodies of their own. The encounter is put in
/// phase 2; no blow is dealt, so the scholar's health is whole.
fn arena_with_free_fists() -> Platformer2dSimHarness {
    free_fists(arena())
}

fn free_fists(mut sim: Platformer2dSimHarness) -> Platformer2dSimHarness {
    use ambition_platformer2d::boss_encounter::{BossEncounter, BossEncounterPhase};
    {
        let world = sim.world_mut();
        let mut bosses = world.query::<(&BossConfig, &mut BossEncounter)>();
        let (_, mut encounter) = bosses
            .iter_mut(world)
            .find(|(config, _)| config.behavior.id == GNU_TON_ID)
            .expect("GNU-ton is in the arena");
        encounter.encounter.as_mut().expect("his encounter has its phases").phase = BossEncounterPhase::Phase2;
    }
    sim
}

/// ⭐ HIS LOOK LINES ARE A PORT (IN1, debt 3). After phase 1 his conductor asks
/// the portal domain for the line at each shoulder and behind each wrist
/// (`ambition.portal.light_line`), and the scholar's view of this tick's
/// lines (`HeldLightLines`, which the presentation draws) is where his record
/// says each line is. A defeated scholar asks for none, and his view goes.
/// The authority: the conductor's record.
#[test]
fn his_look_lines_are_the_lines_his_conductor_asks_for() {
    use ambition_platformer2d::portal::extension::HeldLightLines;
    fn scholar(sim: &mut Platformer2dSimHarness) -> Entity {
        let world = sim.world_mut();
        world
            .query::<(Entity, &BossConfig)>()
            .iter(world)
            .find(|(_, config)| config.behavior.id == GNU_TON_ID)
            .map(|(entity, _)| entity)
            .expect("GNU-ton is in the arena")
    }
    /// Each line of his view, by slot, and each line of his record.
    fn lines(sim: &mut Platformer2dSimHarness) -> (Vec<(u32, ae::Vec2)>, Vec<(u32, ae::Vec2)>) {
        let scholar = scholar(sim);
        let world = sim.world_mut();
        let mut view: Vec<(u32, ae::Vec2)> = world
            .get::<HeldLightLines>(scholar)
            .map(|held| held.0.iter().map(|line| (line.slot, line.at)).collect())
            .unwrap_or_default();
        view.sort_by_key(|(slot, _)| *slot);
        let record = conductor_of(world, scholar)
            .map(|conductor| {
                conductor.look_lines.iter().enumerate().filter_map(|(slot, at)| at.map(|at| (slot as u32, at))).collect()
            })
            .unwrap_or_default();
        (view, record)
    }
    let mut sim = arena_with_free_fists();
    step_until(&mut sim, 600, "his four look lines", |sim| lines(sim).1.len() == 4);
    for _ in 0..30 {
        sim.step(AgentAction::default());
        let (view, record) = lines(&mut sim);
        assert_eq!(view, record, "the lines drawn are the lines his record has");
    }
    assert_eq!(lines(&mut sim).0.len(), 4, "premise: four lines are drawn");

    scholar_health_to(&mut sim, 0.0);
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let scholar = scholar(&mut sim);
    assert!(
        sim.world().get::<HeldLightLines>(scholar).is_none(),
        "a defeated scholar's lines are still drawn: {:?}",
        sim.world().get::<HeldLightLines>(scholar)
    );
}

/// The pair of the punch is the way up. From the floor, two jumps take the
/// player up into the far line; it comes up out of the near line, in front
/// of the giant's shoulder, and goes to the side onto the giant's back.
#[test]
fn the_punchs_pair_is_the_way_up_to_the_giants_back() {
    use ambition_platformer2d::portal::PlacedPortal;
    use ambition_platformer2d::portal::extension::HeldPortalOf;
    /// An end of the pair his conductor holds: the near line faces up the
    /// screen (the fist goes down into it), the far line down.
    fn line(sim: &mut Platformer2dSimHarness, near: bool) -> Option<ae::Vec2> {
        let world = sim.world_mut();
        let mut portals = world.query_filtered::<(&PlacedPortal, &ambition_platformer2d::portal::PortalLook), With<HeldPortalOf>>();
        portals.iter(world).find(|(_, look)| is_near_line(look) == near).map(|(portal, _)| portal.pos)
    }
    let mut sim = arena();
    place_player(&mut sim, ae::Vec2::new(400.0, 1200.0));
    let health = player(&mut sim).1;
    step_until(&mut sim, 900, "the first punch outlet opens", |sim| line(sim, false).is_some());
    let far = line(&mut sim, false).expect("the outlet is open");
    for _ in 0..40 {
        if player(&mut sim).0.pos.x >= far.x + 123.0 { break; }
        sim.step(AgentAction { move_x: 1.0, ..Default::default() });
    }
    step_until(&mut sim, 100, "the hammer strikes", |sim| scene(sim).performing == Some(("portal_punch", true)));
    for _ in 0..44 {
        sim.step(AgentAction::default());
    }
    let near = line(&mut sim, true).expect("the pair remains open after the hit");
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    assert!(near.y < back.min.y + 220.0, "the near line {near:?} is by the shoulders {back:?}");
    assert!(far.x < s.giant.pos.x, "the outlet {far:?} is on the player's side");

    // Walk past the hand after its strike ends. Stop inside the aperture's edge.
    for _ in 0..44 {
        if player(&mut sim).0.pos.x <= far.x + 64.0 { break; }
        sim.step(AgentAction { move_x: -1.0, ..Default::default() });
    }
    for _ in 0..6 {
        sim.step(AgentAction::default());
    }
    // Two jumps, straight up.
    let held = AgentAction { jump_held: true, ..AgentAction::default() };
    let press = AgentAction { jump: true, jump_held: true, ..AgentAction::default() };
    let release = AgentAction { jump_released: true, ..AgentAction::default() };
    let mut top = f32::MAX;
    let mut through = false;
    // Over the near line: two jumps from the floor reach nowhere near it, so
    // only the pair puts the player there.
    'jumps: for jump in 0..2 {
        sim.step(press.clone());
        for _ in 0..(if jump == 0 { 15 } else { 40 }) {
            sim.step(held.clone());
            let (kin, _) = player(&mut sim);
            top = top.min(kin.pos.y);
            if kin.pos.y < near.y && (kin.pos.x - near.x).abs() < 120.0 {
                through = true;
                break 'jumps;
            }
        }
        sim.step(release.clone());
    }
    assert!(
        through,
        "two jumps from the floor did not take the player up through the far line at {far:?}: it rose to y {top} \
         (the floor is {})",
        s.floor
    );
    // Out of the near line, by the shoulder (round 3: the line is where the
    // rigid arm puts it, in front of the shoulder and over the back's
    // height), and toward the giant's middle onto the back.
    let toward = if near.x < s.giant.pos.x { 1.0 } else { -1.0 };
    let off = toward;
    let mut on_back = false;
    let mut trail = Vec::new();
    let mut closed_at = None;
    for frame in 0..300 {
        if closed_at.is_none() && line(&mut sim, true).is_none() {
            closed_at = Some(frame);
        }
        let way = match closed_at {
            Some(_) => toward,
            _ => off,
        };
        sim.step(AgentAction { move_x: way, jump_held: closed_at.is_none(), ..AgentAction::default() });
        let (kin, _) = player(&mut sim);
        let feet = kin.pos.y + kin.size().y * 0.5;
        let grounded = player_on_ground(&mut sim);
        let now = scene(&mut sim);
        let tops: Vec<f32> = shoulders(&now).iter().map(|s| s.min.y.round()).collect();
        trail.push((kin.pos.x.round(), feet.round(), grounded, tops, giant_pin(&mut sim).map(|p| p.0[0].clone())));
        // On a shoulder, where the drawing has it now.
        if grounded && on_a_shoulder(&now, &kin, 4.0) {
            on_back = true;
            break;
        }
    }
    assert!(on_back, "out of the near line at {near:?} the player did not get onto a shoulder of the back {back:?}: {trail:?}");
    assert_eq!(player(&mut sim).1, health, "the player evaded the hammer before boarding");
}

/// Put the scholar's health at `fraction` of its full.
fn scholar_health_to(sim: &mut Platformer2dSimHarness, fraction: f32) {
    let world = sim.world_mut();
    let mut bosses = world.query::<(&BossConfig, &mut BodyHealth)>();
    let (_, mut health) =
        bosses.iter_mut(world).find(|(config, _)| config.behavior.id == GNU_TON_ID).expect("the scholar");
    health.health.current = ((health.max() as f32) * fraction).ceil() as i32;
}

/// A demonstration hovers over the player, falls where they stood, hurts them,
/// and stays in the floor. Its attack and its bond remain active.
#[test]
fn a_slam_lands_where_you_stood_and_a_struck_fist_spares_the_rider() {
    let mut sim = arena_with_free_fists();
    past_the_opening_stomp(&mut sim);
    place_player(&mut sim, ae::Vec2::new(400.0, 1200.0));
    let (_, hp_before) = player(&mut sim);
    step_until(&mut sim, 900, "a fist stuck in the floor after a demonstration", |sim| {
        let s = scene(sim);
        s.performing == Some(("demonstrate", true)) && s.fists.iter().any(|(fist, ..)| on_floor(fist, s.floor))
    });
    let s = scene(&mut sim);
    let (stuck, ..) = s.fists.iter().find(|(fist, ..)| on_floor(fist, s.floor)).cloned().expect("a stuck fist");
    // An earlier blow can move the player; the slam falls where they stand.
    let stood = player(&mut sim).0.pos;
    assert!((stuck.pos.x - stood.x).abs() < 40.0, "it fell where the player stood: {:?}; the player is at {stood:?}", stuck.pos);
    // Far from the gnu, it is still drawn bound to it: its view carries the
    // point its trail runs from, the line at its shoulder (debt 6) or, with
    // no line, a point on the gnu's body.
    {
        let world = sim.world_mut();
        let scholar = world
            .query::<(Entity, &BossConfig)>()
            .iter(world)
            .find(|(_, config)| config.behavior.id == GNU_TON_ID)
            .map(|(entity, _)| entity)
            .expect("GNU-ton is in the arena");
        let lines = conductor_of(world, scholar).expect("his conductor").look_lines;
        let mount = scholar_mount(world);
        let fists: Vec<(LimbSlot, FeatureId)> = world
            .query::<(&Limb, &FeatureId)>()
            .iter(world)
            .filter(|(limb, _)| limb.of == mount && is_fist(limb))
            .map(|(limb, id)| (limb.slot, id.clone()))
            .collect();
        let views = world.resource::<ambition_platformer2d::sim_view::FeatureViewIndex>();
        assert_eq!(fists.len(), 2);
        for (slot, id) in fists {
            let bond = views.get(id.as_str()).and_then(|view| view.limb_host);
            let bond = bond.unwrap_or_else(|| panic!("fist {id:?} is drawn with no bond to the gnu"));
            let shoulder = lines[usize::from(slot == LimbSlot::HAND_RIGHT)];
            let off = bond - s.giant.pos;
            match shoulder {
                Some(line) => assert_eq!(bond, line, "fist {id:?}'s trail runs from the line at its shoulder"),
                None => assert!(
                    off.x.abs() < s.giant.size().x * 0.5 && off.y.abs() < s.giant.size().y * 0.5,
                    "fist {id:?}'s bond {bond:?} is off the gnu's body at {:?}",
                    s.giant.pos
                ),
            }
        }
    }
    for _ in 0..6 {
        sim.step(AgentAction::default());
    }
    let (_, hp_after) = player(&mut sim);
    assert!(hp_after < hp_before, "and it hurt them: {hp_before} -> {hp_after}");

    // Stand next to the fist and strike it while it is in the floor.
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(stuck.pos.x + stuck.size().x * 0.5 + 18.0, 1200.0));
    // A body turns once it has landed: lean toward the fist until it does.
    for _ in 0..30 {
        sim.step(AgentAction { move_x: -1.0, ..Default::default() });
        if player(&mut sim).0.facing < 0.0 {
            break;
        }
    }
    sim.step(AgentAction::default());
    let (me, _) = player(&mut sim);
    assert_eq!(me.facing, -1.0, "the premise: the player faces the stuck fist");
    let deflects = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<(&Limb, &ambition_platformer2d::combat::guard::GuardState)>().iter(world)
            .filter(|(limb, _)| is_fist(limb)).map(|(_, guard)| guard.deflects).sum::<u32>()
    };
    let before_deflects = deflects(&mut sim);
    let scholar_before = scene(&mut sim).scholar_hp;
    let swing = |frame: usize, at: usize| AgentAction {
        attack: frame == at,
        attack_held: (at..at + 4).contains(&frame),
        ..Default::default()
    };
    for frame in 0..12 {
        sim.step(swing(frame, 1));
    }
    assert!(deflects(&mut sim) > before_deflects, "the strike met the fist");
    let s = scene(&mut sim);
    assert_eq!(s.scholar_hp, scholar_before, "striking a fist changed GNU-ton's health");
    for (_, hp, max) in &s.fists {
        assert_eq!(hp, max, "the fist lost health");
    }
}

/// His hands are his: nothing he throws lands on him.
#[test]
fn his_own_fists_never_hurt_him() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(900.0, 1200.0));
    let before = scene(&mut sim).scholar_hp;
    for _ in 0..1500 {
        sim.step(AgentAction::default());
    }
    assert_eq!(scene(&mut sim).scholar_hp, before, "a fist that passed him took nothing");
}

/// The gnu's back is ground — the way to reach him in the saddle — and when he
/// bucks it throws whoever is standing there.
#[test]
fn you_can_stand_on_the_giants_shoulders_after_the_clamp() {
    let mut sim = arena_with_free_fists();
    untouchable_player(&mut sim);
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    // On the shoulder away from him.
    let shoulder = shoulders(&s).into_iter().max_by(|a, b| {
        (((a.min.x + a.max.x) * 0.5) - s.scholar.pos.x).abs().total_cmp(&(((b.min.x + b.max.x) * 0.5) - s.scholar.pos.x).abs())
    });
    let shoulder = shoulder.expect("the giant has shoulders");
    let spot = ae::Vec2::new((shoulder.min.x + shoulder.max.x) * 0.5, back.min.y - 40.0);
    // The fixture puts the fight in phase 2 with no clamp. Until a move of
    // the free fists starts, the arms are on the giant, and he would fight a
    // player on its back (the pattern has no move then).
    step_until(&mut sim, 600, "the giant's arms in their lines", |sim| {
        let world = sim.world_mut();
        let scholar = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, config)| config.behavior.id == GNU_TON_ID).map(|(e, _)| e);
        scholar.and_then(|e| conductor_of(world, e)).is_some_and(|view| view.look_lines.iter().flatten().count() == 4)
    });
    place_player(&mut sim, spot);
    for _ in 0..20 {
        sim.step(AgentAction::default());
    }
    let (kin, _) = player(&mut sim);
    let feet = kin.pos.y + kin.size().y * 0.5;
    assert!((feet - back.min.y).abs() < 2.0, "standing on the gnu's back ({}): feet at {feet}", back.min.y);

    assert!(on_floor(&scene(&mut sim).giant, s.floor));
}

/// Where the giant's art has its trim, a body can stand: the hump of its back
/// (one line, walked), each shoulder and the level part of each horn.
#[test]
fn a_body_stands_where_the_giant_has_its_trim() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    // Where it can stand, not the fight: the giant holds the row it is in.
    stop_the_conductor(&mut sim);
    let s = scene(&mut sim);
    let mut ground: Vec<ae::Aabb> = s.giant_back.ground(&s.giant, s.giant_unmirrored).collect();
    assert_eq!(ground.len(), 2, "the giant has two horns");
    ground.extend(shoulders(&s));
    assert_eq!(ground.len(), 4, "and two shoulders, which follow its art");
    let slope = s.giant_back.slope_line(&s.giant, s.giant_unmirrored).expect("the giant's back has a slope");
    // The highest point of the slope under a span: where a body over it stands.
    let slope_under = |left: f32, right: f32| {
        slope
            .windows(2)
            .filter_map(|w| {
                let (a, b) = (w[0], w[1]);
                let (u0, u1) = (a.x.max(left), b.x.min(right));
                (u1 > u0).then(|| {
                    let at = |x: f32| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
                    at(u0).min(at(u1))
                })
            })
            .reduce(f32::min)
    };
    let spots = ground
        .iter()
        .map(|ledge| ae::Vec2::new((ledge.min.x + ledge.max.x) * 0.5, ledge.min.y - 40.0))
        .chain(slope.windows(2).map(|w| (w[0] + w[1]) * 0.5 - ae::Vec2::new(0.0, 40.0)));
    for spot in spots {
        place_player(&mut sim, spot);
        for _ in 0..20 {
            sim.step(AgentAction::default());
        }
        for _ in 0..36 {
            if !player_at_ledge(&mut sim) { break; }
            sim.step(AgentAction { move_y: -1.0, ..Default::default() });
        }
        let (kin, _) = player(&mut sim);
        let feet = kin.pos.y + kin.size().y * 0.5;
        let (left, right) = (kin.pos.x - kin.size().x * 0.5, kin.pos.x + kin.size().x * 0.5);
        // A shoulder moves with the giant's breath: where it is now.
        let now = scene(&mut sim);
        let on_a_ledge = on_a_shoulder(&now, &kin, 2.0)
            || now
            .giant_back
            .ground(&now.giant, now.giant_unmirrored)
            .any(|other| other.max.x > left && other.min.x < right && (feet - other.min.y).abs() < 2.0);
        let on_the_slope = slope_under(left, right).is_some_and(|top| (feet - top).abs() < 2.0);
        assert!(
            on_a_ledge || on_the_slope,
            "a body put at {spot:?} stands on the giant: feet at {feet}, at x {}, moving {:?}, on the ground {}",
            kin.pos.x,
            kin.vel,
            player_on_ground(&mut sim)
        );
    }
}

fn player_on_ground(sim: &mut Platformer2dSimHarness) -> bool {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&ae::BodyGroundState, PrimaryPlayerOnly>();
    q.iter(world).next().expect("the player").on_ground
}

fn player_at_ledge(sim: &mut Platformer2dSimHarness) -> bool {
    let world = sim.world_mut();
    world.query_filtered::<&ae::BodyMotionFacts, PrimaryPlayerOnly>().iter(world)
        .next().is_some_and(|facts| facts.ledge.is_some())
}

/// The hump of the giant's back is walked, not hopped: from the rump up to
/// where the torso covers it with no tick in the air. From there the
/// shoulders are a double jump up (Jon, 2026-10-25: the back is a hump that
/// joins a centaur-like torso, and the way up to the shoulders must not be
/// hard): a body that walks the hump and jumps twice stands on them.
#[test]
fn a_body_walks_up_the_giants_hump_and_jumps_to_his_shoulders() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    let s = scene(&mut sim);
    let slope = s.giant_back.slope_line(&s.giant, s.giant_unmirrored).expect("the giant's back has a hump");
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    // The rump is the low end; the end the torso covers is under the
    // shoulders.
    let (low, high) = if slope[0].y > slope[slope.len() - 1].y { (slope[0], slope[slope.len() - 1]) } else { (slope[slope.len() - 1], slope[0]) };
    let toward = (high.x - low.x).signum();
    let crest = slope.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(
        (back.min.x..=back.max.x).contains(&high.x),
        "the premise: the hump ends under the shoulders {back:?}, at {high:?}"
    );
    place_player(&mut sim, ae::Vec2::new(low.x + toward * 30.0, low.y - 60.0));
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    // Walk to the end of the hump, and stop on it.
    let mut airborne = 0;
    let mut at_end = false;
    for _ in 0..240 {
        sim.step(AgentAction { move_x: toward, ..AgentAction::default() });
        if !player_on_ground(&mut sim) {
            airborne += 1;
        }
        // The giant may walk between his blows: its hump where it is now.
        let now = scene(&mut sim);
        let shift = now.giant.pos - s.giant.pos;
        let (kin, _) = player(&mut sim);
        if (high.x + shift.x - kin.pos.x) * toward < 24.0 {
            at_end = true;
            break;
        }
    }
    let (kin, _) = player(&mut sim);
    assert!(at_end, "the body did not walk to the end of the hump: it is at {:?}, the hump ends at {high:?}", kin.pos);
    assert_eq!(airborne, 0, "the walk up the hump left the ground {airborne} ticks");
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let (kin, _) = player(&mut sim);
    let start_feet = kin.pos.y + kin.size().y * 0.5;
    assert!(player_on_ground(&mut sim), "the premise: the body stands on the end of the hump");
    let now = scene(&mut sim);
    let back = now.giant_back.aabb(&now.giant, now.giant_unmirrored);
    println!(
        "hump: the shoulders are {:.1} over the end of the hump ({:.1} over its crest); the body is {:.1} tall",
        start_feet - back.min.y,
        crest - back.min.y,
        kin.size().y
    );

    // Aim for the near shoulder during both jumps. Brake over its center.
    let target = if toward > 0.0 { 0 } else { shoulders(&now).len() - 1 };
    let mut highest = start_feet;
    let mut single_rise = 0.0;
    for jump in 0..2 {
        for tick in 0..(if jump == 0 { 23 } else { 65 }) {
            let ledge = shoulders(&scene(&mut sim))[target];
            let (kin, _) = player(&mut sim);
            let center = (ledge.min.x + ledge.max.x) * 0.5;
            let steer = (center - kin.pos.x - kin.vel.x * 0.10) / 28.0;
            sim.step(AgentAction {
                move_x: steer.clamp(-1.0, 1.0), move_y: -1.0,
                jump: tick == 0, jump_held: true, ..Default::default()
            });
            let (kin, _) = player(&mut sim);
            let feet = kin.pos.y + kin.size().y * 0.5;
            highest = highest.min(feet);
            if jump == 1 && player_on_ground(&mut sim) && on_a_shoulder(&scene(&mut sim), &kin, 2.0) {
                break;
            }
        }
        if jump == 0 {
            single_rise = start_feet - highest;
        }
    }
    let (kin, _) = player(&mut sim);
    let feet = kin.pos.y + kin.size().y * 0.5;
    let now = scene(&mut sim);
    let back = now.giant_back.aabb(&now.giant, now.giant_unmirrored);
    let near = shoulders(&now).into_iter().min_by(|a, b| {
        (((a.min.x + a.max.x) * 0.5) - kin.pos.x).abs().total_cmp(&(((b.min.x + b.max.x) * 0.5) - kin.pos.x).abs())
    });
    let near = near.expect("the giant has shoulders");
    println!(
        "hump: one jump rose {single_rise:.1}, two rose {:.1}; the body ended with its feet at {feet:.1}, the shoulders' top at {:.1}",
        start_feet - highest,
        back.min.y
    );
    assert!(
        on_a_shoulder(&now, &kin, 2.0) && kin.pos.x + kin.size().x * 0.5 > near.min.x && kin.pos.x - kin.size().x * 0.5 < near.max.x,
        "two jumps from the end of the hump did not put the body on the near shoulder {near:?}: it is at {:?}, feet at {feet}",
        kin.pos
    );
}

/// Only the shoulders are ground on the line of the giant's back (Jon,
/// 2026-10-25: "only the shoulders are platforms"): a body put over the neck
/// between them falls through, and a body on a shoulder stands.
#[test]
fn a_body_over_the_giants_neck_falls_and_on_a_shoulder_stands() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    let [left, right] = shoulders(&s)[..] else { panic!("the giant has two shoulders: {:?}", shoulders(&s)) };
    let gap = (left.max.x, right.min.x);
    let (kin, _) = player(&mut sim);
    assert!(gap.1 - gap.0 > kin.size().x + 20.0, "the premise: the gap over the neck {gap:?} is wider than a body");
    place_player(&mut sim, ae::Vec2::new((gap.0 + gap.1) * 0.5, back.min.y - kin.size().y * 0.5 - 2.0));
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    let (kin, _) = player(&mut sim);
    assert!(
        kin.pos.y + kin.size().y * 0.5 > back.min.y + 40.0,
        "a body over the neck did not fall: feet at {}, the shoulders' top at {}",
        kin.pos.y + kin.size().y * 0.5,
        back.min.y
    );
    for side in 0..2 {
        let shoulder = shoulders(&scene(&mut sim))[side];
        place_player(&mut sim, ae::Vec2::new((shoulder.min.x + shoulder.max.x) * 0.5, back.min.y - 40.0));
        for _ in 0..20 {
            sim.step(AgentAction::default());
        }
        let (kin, _) = player(&mut sim);
        let feet = kin.pos.y + kin.size().y * 0.5;
        // Where the shoulder is now: it moves with the giant's breath.
        let line = shoulder_lines(&scene(&mut sim))[side];
        let top = top_under(line, &kin);
        assert!(top.is_some_and(|top| (feet - top).abs() < 2.0), "a body on the shoulder {line:?} stands: feet at {feet}, its top {top:?}");
    }
}

/// The row the giant is drawn in now: its pin's first row, its clock, and
/// whether it loops.
/// The giant's fists by hand, left then right. A frame-to-frame measure must
/// follow each fist: `Scene::fists` is ordered by position, and two fists at
/// one x a portal pair apart swap places in it every frame.
fn fists_by_hand(sim: &mut Platformer2dSimHarness) -> Vec<ae::BodyKinematics> {
    let world = sim.world_mut();
    let mut rigs = world.query_filtered::<&LimbRig, (With<BackLedge>, With<ambition_platformer2d::mount::Mountable>)>();
    let hands: Vec<Entity> = rigs.iter(world).next().map_or_else(Vec::new, |rig| {
        [LimbSlot::HAND_LEFT, LimbSlot::HAND_RIGHT].iter().filter_map(|slot| rig.limbs.get(slot).copied()).collect()
    });
    hands.into_iter().filter_map(|fist| world.get::<ae::BodyKinematics>(fist).cloned()).collect()
}

fn giant_pin(sim: &mut Platformer2dSimHarness) -> Option<(Vec<String>, f32, bool)> {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&PinnedRow, (With<BackLedge>, With<ambition_platformer2d::mount::Mountable>)>();
    q.iter(world).next().filter(|pin| pin.is_pinned()).map(|pin| (pin.rows.clone(), pin.elapsed, pin.looping))
}

/// Shoulder `name` where the FRAME the giant is drawn in now puts it (the
/// published surface of that frame, no part of the next): what the player
/// sees.
fn drawn_shoulder(s: &Scene, pin: &(Vec<String>, f32, bool), name: &str) -> Option<[ae::Vec2; 2]> {
    let table = s.giant_back.surfaces.as_deref()?;
    let (rows, elapsed, looping) = pin;
    let row = rows.iter().find_map(|row| table.rows.get(row))?;
    let count = row.frames.len();
    let step = (elapsed.max(0.0) / row.frame_duration_s).floor() as usize;
    let frame = if *looping { step % count } else { step.min(count - 1) };
    let [a, b] = *row.frames[frame].get(name)?;
    let side = ae::mirror_side(s.giant.facing, s.giant_unmirrored);
    let place = |p: ae::Vec2| ae::Vec2::new(s.giant.pos.x + side * p.x, s.giant.pos.y + p.y);
    let (a, b) = (place(a), place(b));
    Some(if a.x <= b.x { [a, b] } else { [b, a] })
}

/// ⭐ A SHOULDER FOLLOWS THE ART, and a body on it rides it (Jon, 2026-10-25:
/// "let's make it possible for platforms to follow the art"). The giant's
/// shoulders are standing surfaces its sheet publishes in every frame; the
/// ground is read from the row and frame it is drawn in. A body that stands
/// on the far shoulder (the one a lean moves most) through a hammer's windup,
/// strike, hold and recover stays on it, its feet on the drawn shoulder, and
/// is carried smoothly.
///
/// The giant does not swing at a body on its back (its rider fights it), so
/// the test draws the giant in the hammer's rows itself: it takes the
/// scholar's conductor away (he still rides) and pins the rows, as the
/// conductor does.
#[test]
fn a_body_on_a_shoulder_rides_it_through_a_hammer() {
    // Near its outer end, its middle, and near its inner end: the shoulder
    // tilts as the torso leans, and the ground tilts with it.
    for at in [0.18, 0.5, 0.82] {
        let ride = ride_a_hammer(at);
        println!(
            "shoulder ride at {at}: the drawn shoulder moved {:.1}; the feet were off the ground line by at most {:.1} \
             and off the drawn frame by at most {:.1}, moved at most {:.1} in a tick, and left it {} ticks",
            ride.drawn_moved, ride.off_line, ride.off_drawn, ride.step, ride.airborne
        );
        assert!(ride.drawn_moved > 10.0, "the premise: the drawn shoulder moved: {:.1}", ride.drawn_moved);
        assert_eq!(ride.airborne, 0, "at {at} the body left the shoulder {} ticks: {:?}", ride.airborne, ride.trail);
        assert!(ride.off_line < 2.0, "at {at} the feet were {:.1} off the shoulder's line: {:?}", ride.off_line, ride.trail);
        // The drawn frame jumps where the line goes smoothly: up to the
        // frame's step (`scripts/measure_giant_shoulder_ground.py`).
        assert!(ride.off_drawn < 10.0, "at {at} the feet were {:.1} off the drawn shoulder: {:?}", ride.off_drawn, ride.trail);
        assert!(ride.step < 10.0, "at {at} the feet jumped {:.1} in one tick", ride.step);
    }
}

/// What a body on the left shoulder went through in a hammer.
struct Ride {
    drawn_moved: f32,
    /// The worst distance of its feet from the line it stood on (the ground
    /// of that tick), and from the shoulder in the frame drawn.
    off_line: f32,
    off_drawn: f32,
    /// The most its feet moved in one tick.
    step: f32,
    airborne: usize,
    trail: Vec<(String, f32, f32, f32, f32, bool)>,
}

/// Stand a body at `at` (0 its outer end, 1 its inner end) along the left
/// shoulder, and draw the giant through a hammer's windup, strike, hold and
/// recover. The giant does not swing at a body on its back (its rider fights
/// it), so this draws it in the hammer's rows itself: it takes the scholar's
/// conductor away (he still rides) and pins the rows, as the conductor does.
fn ride_a_hammer(at: f32) -> Ride {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let mut sim = arena();
    untouchable_player(&mut sim);
    stop_the_conductor(&mut sim);
    let s = scene(&mut sim);
    let table = s.giant_back.surfaces.clone().expect("the giant's sheet publishes its shoulders");
    let rows = ["hammer_windup", "hammer_strike", "hammer_hold", "hammer_recover"];
    let lengths: Vec<f32> = rows
        .iter()
        .map(|row| {
            let row = table.rows.get(*row).unwrap_or_else(|| panic!("the sheet has the row {row}"));
            row.frame_duration_s * row.frames.len() as f32
        })
        .collect();
    let pin = |sim: &mut Platformer2dSimHarness, t: f32| {
        // Past the end, the recover holds its last frame.
        let (mut row, mut at) = (rows.len() - 1, lengths[rows.len() - 1]);
        let mut left = t;
        for (i, length) in lengths.iter().enumerate() {
            if left < *length {
                (row, at) = (i, left);
                break;
            }
            left -= length;
        }
        let world = sim.world_mut();
        let mut q = world.query_filtered::<&mut PinnedRow, (With<BackLedge>, With<ambition_platformer2d::mount::Mountable>)>();
        q.iter_mut(world).next().expect("the giant is drawn in a pinned row").pin(&[rows[row]], at, false);
    };
    pin(&mut sim, 0.0);
    sim.step(AgentAction::default());
    let [a, b] = shoulder_lines(&scene(&mut sim))[0];
    place_player(&mut sim, ae::Vec2::new(a.x + (b.x - a.x) * at, a.y.min(b.y) - 40.0));
    for _ in 0..20 {
        pin(&mut sim, 0.0);
        sim.step(AgentAction::default());
    }
    let mut ride = Ride { drawn_moved: 0.0, off_line: 0.0, off_drawn: 0.0, step: 0.0, airborne: 0, trail: Vec::new() };
    let (mut drawn_low, mut drawn_high) = (f32::MAX, f32::MIN);
    let mut last_feet: Option<f32> = None;
    let total: f32 = lengths.iter().sum();
    let mut t = 0.0;
    while t < total + 0.2 {
        // The line the body stands on this tick: where the drawing was read
        // at the end of the last.
        let before = scene(&mut sim);
        pin(&mut sim, t);
        sim.step(AgentAction::default());
        let s = scene(&mut sim);
        let drawn_pin = giant_pin(&mut sim).expect("the giant is drawn in a pinned row");
        let (kin, _) = player(&mut sim);
        let feet = kin.pos.y + kin.size().y * 0.5;
        // The ground moved with the giant this tick: the line as it stood,
        // moved by the giant's own step.
        let moved = s.giant.pos - before.giant.pos;
        let line = shoulder_lines(&before)[0].map(|p| p + moved);
        let on_line = top_under(line, &kin).expect("the body is over the shoulder's line");
        let drawn = drawn_shoulder(&s, &drawn_pin, "shoulder_left")
            .and_then(|line| top_under(line, &kin))
            .expect("the body is over the drawn left shoulder");
        drawn_low = drawn_low.min(drawn);
        drawn_high = drawn_high.max(drawn);
        ride.off_line = ride.off_line.max((feet - on_line).abs());
        ride.off_drawn = ride.off_drawn.max((feet - drawn).abs());
        if let Some(last) = last_feet {
            ride.step = ride.step.max((feet - last).abs());
        }
        last_feet = Some(feet);
        let grounded = player_on_ground(&mut sim);
        if !grounded {
            ride.airborne += 1;
        }
        ride.trail.push((drawn_pin.0[0].clone(), (t * 100.0).round() / 100.0, feet.round(), drawn.round(), on_line.round(), grounded));
        t += 1.0 / 60.0;
    }
    ride.drawn_moved = drawn_high - drawn_low;
    ride
}

/// A player can hang from the end of a shoulder while the giant leans (its
/// shoulder tilted, under the ledge limit) and climb up onto it: the end of
/// a drawn line is a ledge as a block's corner is (Jon, 2026-10-25).
#[test]
fn a_player_grabs_the_end_of_a_tilted_shoulder_and_climbs_up() {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let mut sim = arena();
    untouchable_player(&mut sim);
    stop_the_conductor(&mut sim);
    // Cocked for a hammer: the torso leans back, the left shoulder tilts.
    let hold = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<&mut PinnedRow, (With<BackLedge>, With<ambition_platformer2d::mount::Mountable>)>();
        q.iter_mut(world).next().expect("the giant is drawn in a pinned row").pin(&["hammer_windup"], 10.0, false);
    };
    for _ in 0..3 {
        hold(&mut sim);
        sim.step(AgentAction::default());
    }
    let [lip, inner] = shoulder_lines(&scene(&mut sim))[0];
    let tilt = ((inner.y - lip.y).abs()).atan2(inner.x - lip.x).to_degrees();
    let (kin, _) = player(&mut sim);
    // A slow approach starts a vault. Fall fast enough to catch the lip
    // and hang before the separate climb input.
    let at = ae::Vec2::new(lip.x - kin.size().x * 0.5 - 4.0, lip.y + kin.size().y * 0.5 - 12.0);
    arrive(&mut sim, at, ae::movement::TransitVelocity::Set(ae::Vec2::new(0.0, 500.0)));
    let reach = AgentAction { move_x: 0.5, ..AgentAction::default() };
    let mut hung = None;
    for frame in 0..30 {
        hold(&mut sim);
        sim.step(reach.clone());
        let (kin, _) = player(&mut sim);
        let world = sim.world_mut();
        let hanging = world.query_filtered::<&ae::BodyMotionFacts, PrimaryPlayerOnly>().iter(world)
            .next().and_then(|facts| facts.ledge).is_some_and(|ledge| !ledge.climbing);
        if hanging && kin.vel == ae::Vec2::ZERO && (kin.pos.y - kin.size().y * 0.5 - lip.y).abs() < 6.0 {
            hung = Some(frame);
            break;
        }
    }
    let (kin, _) = player(&mut sim);
    println!("ledge on a tilted shoulder: tilt {tilt:.1} degrees; hung at frame {hung:?}, at {:?}", kin.pos);
    assert!(tilt > 3.0, "the premise: the shoulder tilts: {tilt:.1} degrees");
    assert!(hung.is_some(), "the player did not hang from the end of the shoulder {lip:?}: it is at {:?}", kin.pos);
    // Up: it climbs onto the tilted shoulder.
    let up = AgentAction { move_y: -1.0, ..AgentAction::default() };
    let mut on = false;
    for _ in 0..60 {
        hold(&mut sim);
        sim.step(up.clone());
        let (kin, _) = player(&mut sim);
        if player_on_ground(&mut sim) && on_a_shoulder(&scene(&mut sim), &kin, 2.0) {
            on = true;
            break;
        }
    }
    let (kin, _) = player(&mut sim);
    assert!(on, "the player did not climb onto the shoulder: it is at {:?}", kin.pos);
}

/// ⭐ OVER THE NECK IS NO GROUND, so the scholar hops it (Jon, 2026-10-25:
/// "the scholar should jump the gap if he needs to"). With the player on the
/// other shoulder he goes to it: he leaves the ground at the end of his own,
/// is in the air over the neck, and lands on the player's.
#[test]
fn the_scholar_hops_the_neck_to_the_other_shoulder() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    let s = scene(&mut sim);
    let [left, right] = shoulders(&s)[..] else { panic!("the giant has two shoulders") };
    assert!(s.scholar.pos.x > right.min.x, "the premise: he starts on the right shoulder: {:?}", s.scholar.pos);
    place_player(&mut sim, ae::Vec2::new(left.min.x + 30.0, left.min.y - 40.0));
    let (mut in_the_air, mut over_the_gap_on_foot) = (0, 0);
    let mut landed = false;
    for _ in 0..600 {
        sim.step(AgentAction::default());
        let s = scene(&mut sim);
        let [left, right] = shoulders(&s)[..] else { panic!("the giant has two shoulders") };
        let feet = s.scholar.pos.y + s.scholar.size().y * 0.5;
        let top = left.min.y.min(right.min.y);
        let up = feet < top - 4.0;
        if up {
            in_the_air += 1;
        }
        if s.scholar.pos.x > left.max.x && s.scholar.pos.x < right.min.x && !up {
            over_the_gap_on_foot += 1;
        }
        if in_the_air > 0 && !up && s.scholar.pos.x <= left.max.x && s.scholar.pos.x >= left.min.x {
            landed = true;
            break;
        }
    }
    let s = scene(&mut sim);
    println!("scholar hop: {in_the_air} ticks in the air; at {:?}", s.scholar.pos);
    assert_eq!(over_the_gap_on_foot, 0, "he stood over the neck {over_the_gap_on_foot} ticks");
    assert!(in_the_air > 10, "he did not leave the ground: {in_the_air} ticks in the air");
    assert!(landed, "he did not land on the left shoulder: he is at {:?}", s.scholar.pos);
}

/// A blow on him from the giant's back, when his book is not up. He moves on
/// the back and guards, so this tries from beside him until a blow lands; the
/// player is put on the side of him that has more of the back.
fn land_a_blow_on_him(sim: &mut Platformer2dSimHarness, back: ae::Aabb) -> f32 {
    for _ in 0..12 {
        let him = scene(sim).scholar;
        let side = if him.pos.x - back.min.x > back.max.x - him.pos.x { -1.0 } else { 1.0 };
        if strike_him_from(sim, ae::Vec2::new(him.pos.x + side * 45.0, back.min.y - 40.0), -side) {
            return side;
        }
    }
    panic!("twelve tries from beside him on the back, and no blow landed");
}

/// With the giant's arms on it (phase 1) a blow from its back LAUNCHES him, as
/// a blow launches a fighter: away from the blow, off his feet, and he comes
/// down on the back, or comes back to it when the blow threw him off it. The
/// player keeps the back for two blows; the third starts the giant's throw.
#[test]
fn with_its_arms_on_a_blow_launches_him_and_the_third_blow_throws() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    step_until(&mut sim, 600, "his first move", |sim| scene(sim).performing.is_some());
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    let level = s.scholar.pos.y;

    for blow in ["first", "second"] {
        let side = land_a_blow_on_him(&mut sim, back);
        let from = scene(&mut sim).scholar.pos;
        step_until(&mut sim, 30, "him in the air, away from the blow", |sim| {
            let him = scene(sim).scholar;
            him.pos.y < level - 20.0 && (him.pos.x - from.x) * -side > 10.0
        });
        step_until(&mut sim, 300, "him on his feet on the back again", |sim| {
            let s = scene(sim);
            (s.scholar.pos.y - saddle(&s).y).abs() < 1.0 && (back.min.x..=back.max.x).contains(&s.scholar.pos.x)
        });
        let (kin, _) = player(&mut sim);
        assert!(on_a_shoulder(&scene(&mut sim), &kin, 2.0), "the {blow} blow threw the player: {:?}", kin.pos);
    }

    // The third: the giant throws.
    land_a_blow_on_him(&mut sim, back);
    touchable_player(&mut sim);
    thrown_off_the_back(&mut sim, back, 28);
    for _ in 0..60 {
        sim.step(AgentAction::default());
        let current = scene(&mut sim);
        assert!(on_floor(&current.giant, current.floor), "the buck took the giant off the floor");
    }
}

/// A blow that throws him off the back does not end him there: he comes back
/// to the back, and a player at its far end is not left alone, he goes to him.
#[test]
fn thrown_off_the_back_he_comes_back_and_he_goes_to_a_player_at_its_far_end() {
    use ambition_platformer2d::portal::PortalBodyTransited;
    use bevy::ecs::message::MessageCursor;
    let mut sim = arena();
    untouchable_player(&mut sim);
    step_until(&mut sim, 600, "his first move", |sim| scene(sim).performing.is_some());
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    let (seat_x, level) = (s.scholar.pos.x, s.scholar.pos.y);
    // From his left, in his saddle by the right end of the back: off that end.
    assert!(strike_him_from(&mut sim, ae::Vec2::new(seat_x - 45.0, back.min.y - 40.0), 1.0), "the premise: a blow lands");
    step_until(&mut sim, 90, "him off the end of the back, under it", |sim| {
        let him = scene(sim).scholar;
        him.pos.x > back.max.x && him.pos.y > level
    });
    let scholar = gnu_ton_bodies(&mut sim)[0];
    let mut crossings = MessageCursor::<PortalBodyTransited>::default();
    let mut returned = false;
    step_until(&mut sim, 300, "him on the back again", |sim| {
        returned |= crossings.read(sim.world().resource::<Messages<PortalBodyTransited>>())
            .any(|event| event.body == scholar && event.transfer.exit.frame.origin.y < event.transfer.enter.frame.origin.y);
        let s = scene(sim);
        returned && scholar_on_a_shoulder(&s)
    });
    // The far end of the back (the other shoulder: he hops the neck to it),
    // out of the reach of each move he has.
    place_player(&mut sim, ae::Vec2::new(back.min.x + 30.0, back.min.y - 40.0));
    step_until(&mut sim, 300, "him at the player, on his feet", |sim| {
        let s = scene(sim);
        let (kin, _) = player(sim);
        (s.scholar.pos.x - kin.pos.x).abs() < 130.0 && scholar_on_a_shoulder(&s)
    });
}

fn scholar_on_a_shoulder(scene: &Scene) -> bool {
    let feet = scene.scholar.pos.y + scene.scholar.size().y * 0.5;
    shoulder_lines(scene).into_iter().any(|line| top_under(line, &scene.scholar)
        .is_some_and(|top| (feet - top).abs() <= 3.0))
}

/// His guard and the move on his body, this frame.
fn his_guard_and_move(sim: &mut Platformer2dSimHarness) -> (bool, Option<String>) {
    use ambition_platformer2d::boss_encounter::BossEncounter;
    use ambition_platformer2d::combat::moveset::MovePlayback;
    let world = sim.world_mut();
    let mut bosses = world.query::<(&BossConfig, Option<&MovePlayback>, &BossEncounter)>();
    bosses
        .iter(world)
        .find(|(config, ..)| config.behavior.id == GNU_TON_ID)
        .map(|(_, playback, status)| (status.guarded, playback.map(|pb| pb.spec.id.to_string())))
        .expect("the scholar is in his arena")
}

/// He reads the player. A slow blow (a smash) that he sees come finds his
/// book up, and when a blow of the player is over he does not wait for his
/// turn: he strikes at once.
#[test]
fn he_guards_a_slow_blow_he_reads_and_strikes_when_it_is_over() {
    use ambition_platformer2d::sim::AttackStrengthHint;
    let mut sim = arena();
    untouchable_player(&mut sim);
    step_until(&mut sim, 600, "his first move", |sim| scene(sim).performing.is_some());
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    let hp = s.scholar_hp;
    // Beside him, on the back, face to him, and a smash at once: he has
    // chosen no move yet (the beat before his first is 0.35 s).
    place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 45.0, back.min.y - 21.0));
    for _ in 0..10 {
        sim.step(AgentAction { move_x: 1.0, ..Default::default() });
        let (me, _) = player(&mut sim);
        if me.facing == 1.0 && me.vel.y == 0.0 {
            break;
        }
    }
    let (mut live_frames, mut guarded_while_live, mut over_at, mut struck_at) = (0, 0, None, None);
    let mut played: Vec<(usize, String, bool)> = Vec::new();
    for frame in 0..90 {
        let action = match frame {
            0 => AgentAction { move_x: 1.0, attack: true, attack_held: true, attack_strength: AttackStrengthHint::Smash, ..Default::default() },
            _ => AgentAction::default(),
        };
        sim.step(action);
        let live = {
            use ambition_platformer2d::combat::moveset::MovePlayback;
            let world = sim.world_mut();
            let mut players = world.query_filtered::<Option<&MovePlayback>, PrimaryPlayerOnly>();
            players.iter(world).next().flatten().map(|pb| {
                (pb.spec.id.to_string(), pb.spec.windows.iter().any(|w| !w.volumes.is_empty() && (w.start_s..w.end_s).contains(&pb.t)))
            })
        };
        let (guarded, on_body) = his_guard_and_move(&mut sim);
        if let Some((id, _)) = &live {
            played.push((frame, id.clone(), guarded));
        }
        let live = live.map(|(_, live)| live);
        match live {
            Some(true) => {
                live_frames += 1;
                guarded_while_live += usize::from(guarded);
            }
            Some(false) if live_frames > 0 && over_at.is_none() => over_at = Some(frame),
            _ => {}
        }
        if over_at.is_some() && struck_at.is_none() && on_body.is_some_and(|id| id.starts_with("gnu_duel_")) {
            struck_at = Some(frame);
        }
    }
    assert!(live_frames > 0, "the premise: the player's smash was live");
    assert_eq!(guarded_while_live, live_frames, "his book was down for a part of a smash he saw come: {played:?}");
    assert_eq!(scene(&mut sim).scholar_hp, hp, "the smash on his book took health");
    let (over_at, struck_at) = (over_at.expect("the smash ended"), struck_at.expect("after the smash he played no move"));
    assert!(struck_at - over_at <= 6, "he waited {} frames after the player's blow was over", struck_at - over_at);
}

#[test]
fn he_does_not_guard_a_nearby_smash_that_faces_away() {
    use ambition_platformer2d::combat::moveset::MovePlayback;
    use ambition_platformer2d::sim::AttackStrengthHint;

    let mut sim = arena();
    untouchable_player(&mut sim);
    step_until(&mut sim, 600, "his first move", |sim| scene(sim).performing.is_some());
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 45.0, back.min.y - 21.0));
    for _ in 0..10 {
        sim.step(AgentAction { move_x: -1.0, ..Default::default() });
        let (me, _) = player(&mut sim);
        if me.facing < 0.0 && me.vel.y == 0.0 {
            break;
        }
    }
    sim.step(AgentAction {
        move_x: -1.0, attack: true, attack_held: true,
        attack_strength: AttackStrengthHint::Smash, ..Default::default()
    });

    let mut nearby_active = false;
    let mut attacked_during_smash = false;
    for _ in 0..35 {
        sim.step(AgentAction::default());
        let (me, _) = player(&mut sim);
        let scholar = scene(&mut sim).scholar;
        let world = sim.world_mut();
        let mut players = world.query_filtered::<&MovePlayback, PrimaryPlayerOnly>();
        let away = players.iter(world).next().is_some_and(|pb| {
            (scholar.pos.x - me.pos.x) * pb.facing < -30.0
                && (scholar.pos.x - me.pos.x).abs() < 150.0
                && pb.spec.windows.iter().any(|window| {
                    !window.volumes.is_empty() && (window.start_s..window.end_s).contains(&pb.t)
                })
        });
        if away {
            nearby_active = true;
            let (guarded, move_id) = his_guard_and_move(&mut sim);
            attacked_during_smash |= !guarded && move_id.is_some_and(|id| id.starts_with("gnu_duel_"));
        }
    }
    assert!(nearby_active, "the player must swing away on the shoulder within reaction range");
    assert!(attacked_during_smash, "he must remain free to attack while the blow faces away");
}

/// With the giant's arms on it and the player on its back, HE fights: he
/// plays moves of the fighter `npc_gnu_ton` on his own body, and they hurt.
/// The giant does not punch then.
#[test]
fn on_the_giants_back_he_fights_with_his_own_moves() {
    use ambition_platformer2d::boss_encounter::BossEncounter;
    use ambition_platformer2d::combat::moveset::MovePlayback;
    let mut sim = arena();
    step_until(&mut sim, 600, "his first move", |sim| scene(sim).performing.is_some());
    let s = scene(&mut sim);
    let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
    // Beside him on his shoulder, on the side of the giant's head (over the
    // neck is no ground).
    place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 50.0, back.min.y - 40.0));
    let (_, hp_before) = player(&mut sim);
    let mut swung: Vec<String> = Vec::new();
    let mut hurt_at = None;
    // His book: up between his moves, and down while he swings.
    let (mut book_up, mut swung_with_book_up) = (0, 0);
    for frame in 0..240 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        let mut bosses = world.query::<(&BossConfig, Option<&MovePlayback>, &BossEncounter)>();
        let (on_body, guarded) = bosses
            .iter(world)
            .find(|(config, ..)| config.behavior.id == GNU_TON_ID)
            .map(|(_, playback, status)| (playback.map(|pb| pb.spec.id.clone()), status.guarded))
            .expect("the scholar is in his arena");
        let on_body = on_body.filter(|id| id.starts_with("gnu_duel_"));
        book_up += usize::from(guarded);
        swung_with_book_up += usize::from(guarded && on_body.is_some());
        if let Some(id) = on_body {
            if swung.last() != Some(&id) {
                swung.push(id);
            }
        }
        // He is the fight: the giant's punch is not performed.
        if frame > 30 {
            assert_ne!(
                scene(&mut sim).performing.map(|(key, _)| key),
                Some("portal_punch"),
                "frame {frame}: the giant punches while he duels"
            );
        }
        if hurt_at.is_none() && player(&mut sim).1 < hp_before {
            hurt_at = Some(frame);
        }
    }
    assert!(!swung.is_empty(), "in four seconds on the back beside him he played no move of his table");
    assert!(hurt_at.is_some(), "he swung ({swung:?}) at a player who stood beside him, and it never hurt");
    assert!(book_up > 0, "between his moves ({swung:?}) his book was never up");
    assert_eq!(swung_with_book_up, 0, "his book was up while he swung");
}

#[test]
fn the_scholar_drives_through_a_pair_and_the_player_can_follow() {
    use ambition_content::bosses::gnu_ton::conductor::ESCAPE_PAIR_SLOT;
    use ambition_platformer2d::portal::{extension::HeldPortalPairs, PlacedPortal, PortalBodyTransited};
    use bevy::ecs::message::MessageCursor;

    let mut sim = arena();
    let (scholar, player_body) = {
        let world = sim.world_mut();
        let scholar = world.query::<(Entity, &BossConfig)>().iter(world)
            .find_map(|(e, boss)| (boss.behavior.id == GNU_TON_ID).then_some(e)).unwrap();
        let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().iter(world).next().unwrap();
        (scholar, player)
    };
    let entrance = |sim: &Platformer2dSimHarness| -> Option<PlacedPortal> {
        let pair = sim.world().get::<HeldPortalPairs>(scholar)?.0.iter().find(|pair| pair.slot == ESCAPE_PAIR_SLOT)?;
        sim.world().get::<PlacedPortal>(pair.ends[0]).cloned()
    };
    untouchable_player(&mut sim);
    for _ in 0..360 {
        let s = scene(&mut sim);
        let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
        place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 43.0, back.min.y - 40.0));
        sim.step(AgentAction::default());
        if entrance(&sim).is_some() { break; }
    }
    entrance(&sim).expect("the scholar opened a pair during the duel");
    let giant_x = scene(&mut sim).giant.pos.x;
    let mut events = MessageCursor::<PortalBodyTransited>::default();
    step_until(&mut sim, 52, "a physical crossing by the scholar", |sim| {
        let channel = entrance(sim).map(|portal| portal.channel);
        events.read(sim.world().resource::<Messages<PortalBodyTransited>>())
            .any(|event| event.body == scholar && Some(event.transfer.entry_channel) == channel)
    });
    assert!((scene(&mut sim).giant.pos.x - giant_x).abs() < 8.0, "the shoulder pair moved the giant");
    let mouth = entrance(&sim).expect("the pair stayed open after the scholar entered");
    place_player(&mut sim, mouth.pos + mouth.normal * 45.0);
    touchable_player(&mut sim);
    for _ in 0..35 {
        sim.step(AgentAction { move_x: -mouth.normal.x, ..Default::default() });
        if events.read(sim.world().resource::<Messages<PortalBodyTransited>>())
            .any(|event| event.body == player_body && event.transfer.entry_channel == mouth.channel) {
            return;
        }
    }
    panic!("the player could not follow before the pair closed");
}

/// Under the shared fighter, a scholar on the hall floor with nobody to fight
/// there goes back up to the giant through one of his pairs (the recovery
/// pair, or his stomp's route when one is open). The pair is open after he
/// crosses, so the player can follow him up from the floor.
#[test]
fn stranded_on_the_floor_he_returns_and_the_player_can_follow() {
    use ambition_content::bosses::gnu_ton::conductor::ESCAPE_PAIR_SLOT;
    use ambition_platformer2d::characters::actor::LimbBondStart;
    use ambition_platformer2d::portal::{extension::HeldPortalPairs, PlacedPortal, PortalBodyTransited};
    use bevy::ecs::message::MessageCursor;
    /// His stomp's route up from the floor (`hold_stomp_route`).
    const STOMP_ROUTE_SLOT: u32 = 5;
    let mut sim = arena();
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(900.0, 1200.0));
    scholar_health_to(&mut sim, 0.5);
    step_until(&mut sim, 600, "the clamp has connected both fists", |sim| {
        let world = sim.world_mut();
        world.query::<(&Limb, &LimbBondStart)>().iter(world)
            .filter(|(limb, bond)| is_fist(limb) && bond.0.is_some()).count() == 2
    });
    let scholar = gnu_ton_bodies(&mut sim)[0];
    let fighter = |sim: &Platformer2dSimHarness| {
        sim.world().get::<ambition_platformer2d::boss_encounter::ConductedSequence>(scholar).is_some()
    };
    for _ in 0..1800 {
        let s = scene(&mut sim);
        let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
        place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 43.0, back.min.y - 40.0));
        sim.step(AgentAction::default());
        if fighter(&sim) {
            break;
        }
    }
    assert!(fighter(&sim), "the premise: the shared fighter holds him in Phase 2");
    // He is on the hall floor, far from the giant; the player stays on its back.
    let s = scene(&mut sim);
    let x = if s.giant.pos.x < 1400.0 { s.giant.pos.x + 700.0 } else { s.giant.pos.x - 700.0 };
    {
        let world = sim.world_mut();
        let mut q = world.query::<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel)>();
        let (mut clusters, mut model) = q.get_mut(world, scholar).expect("his body");
        let mut clusters = clusters.as_clusters_mut();
        let at = ae::Vec2::new(x, s.floor - s.scholar.size().y * 0.5 - 1.0);
        ae::movement::transit_body(&mut model, &mut clusters, at, ae::movement::TransitVelocity::Zero);
    }
    // His ways up are his own pairs: the recovery pair, and his stomp's route
    // (the fighter walks to a stomp's route when one is open, and a recovery
    // pair opened across it fizzles). The end of one of them he went in by.
    let his_end = |sim: &Platformer2dSimHarness, channel| -> Option<(u32, PlacedPortal)> {
        sim.world().get::<HeldPortalPairs>(scholar)?.0.iter()
            .filter(|pair| pair.slot == ESCAPE_PAIR_SLOT || pair.slot == STOMP_ROUTE_SLOT)
            .find_map(|pair| pair.ends.iter()
                .filter_map(|end| sim.world().get::<PlacedPortal>(*end))
                .find(|portal| portal.channel == channel)
                .map(|portal| (pair.slot, portal.clone())))
    };
    let mut events = MessageCursor::<PortalBodyTransited>::default();
    let mut road = None;
    step_until(&mut sim, 60 * 5, "his crossing up to the giant", |sim| {
        let up: Vec<_> = events.read(sim.world().resource::<Messages<PortalBodyTransited>>())
            .filter(|event| event.body == scholar && event.transfer.exit.frame.origin.y < event.transfer.enter.frame.origin.y)
            .map(|event| event.transfer.entry_channel)
            .collect();
        road = up.into_iter().find_map(|channel| his_end(sim, channel));
        road.is_some()
    });
    let (slot, mouth) = road.expect("he returned through one of his pairs");
    // The recovery pair stays open for a pursuer a while after he crosses
    // (`RETURN_PAIR_LENGTH`). A stomp's route keeps its own clock and closes
    // soon after he uses it (`docs/planning/game/gnu-ton-fight-debts.md`): the
    // player follows at once.
    if slot == ESCAPE_PAIR_SLOT {
        for _ in 0..60 {
            sim.step(AgentAction::default());
        }
    }
    let open = his_end(&sim, mouth.channel)
        .unwrap_or_else(|| panic!("after his crossing, his pair (slot {slot}) is still open"))
        .1;
    let player_body = sim.world_mut().query_filtered::<Entity, PrimaryPlayerOnly>().single(sim.world()).unwrap();
    // A mouth facing down hangs over the floor: the player jumps into it.
    let (toward, jump) = if open.normal.y > 0.5 { (0.0, true) } else if open.normal.y.abs() > 0.5 { (0.0, false) } else { (-open.normal.x, false) };
    place_player(&mut sim, open.pos + open.normal * 45.0);
    for _ in 0..90 {
        sim.step(AgentAction { move_x: toward, jump, jump_held: jump, ..Default::default() });
        if events.read(sim.world().resource::<Messages<PortalBodyTransited>>())
            .any(|event| event.body == player_body && event.transfer.entry_channel == open.channel) {
            return;
        }
    }
    panic!("the player could not follow him up (slot {slot}) before the pair closed: mouth {:?} normal {:?}", open.pos, open.normal);
}

/// After the apple rain a golden apple knocks him off the gnu: he sits dazed on
/// the floor, then takes a portal back to a shoulder.
#[test]
fn eureka_puts_him_on_the_floor_and_he_takes_a_portal_back() {
    use ambition_platformer2d::portal::PortalBodyTransited;
    use bevy::ecs::message::MessageCursor;
    let mut sim = arena_with_free_fists();
    untouchable_player(&mut sim);
    // The apple rain comes under a part of his health (`boss_profiles.ron`:
    // 0.52), and the enrage is under 0.28.
    scholar_health_to(&mut sim, 0.45);
    place_player(&mut sim, ae::Vec2::new(300.0, 1200.0));
    // The rain is a weighted pick among phase 2's moves, and each blow
    // through a pair holds it open 3 s: give it a minute and a half.
    step_until(&mut sim, 5400, "him dazed on the floor after the apple rain", |sim| {
        let s = scene(sim);
        s.performing == Some(("eureka", true)) && on_floor(&s.scholar, s.floor)
    });
    let scholar = gnu_ton_bodies(&mut sim)[0];
    let mut crossings = MessageCursor::<PortalBodyTransited>::default();
    let mut returned = false;
    step_until(&mut sim, 400, "a portal return from the floor", |sim| {
        returned |= crossings.read(sim.world().resource::<Messages<PortalBodyTransited>>())
            .any(|event| event.body == scholar && event.transfer.exit.frame.origin.y < event.transfer.enter.frame.origin.y);
        returned && scholar_on_a_shoulder(&scene(sim))
    });
}

/// An apple passes from a tree branch to the air above the floor.
#[test]
fn a_tree_apple_keeps_its_body_and_falls_through_the_outlet() {
    apple_rain_and_return_path("gnu_ton_shoulders");
}

#[test]
fn the_hall_orchard_supports_apple_rain_and_its_return_path() {
    apple_rain_and_return_path(ARENA);
}

fn apple_rain_and_return_path(room: &str) {
    use ambition_platformer2d::portal::extension::HeldPortalPairs;
    use ambition_platformer2d::portal::{PlacedPortal, PortalBodyTransited};
    use ambition_platformer2d::projectiles::ProjectileVisualId;
    use ambition_platformer2d::platformer::projectile::ProjectileGameplay;
    use bevy::ecs::message::MessageCursor;
    use std::collections::HashMap;

    fn apples(sim: &mut Platformer2dSimHarness) -> HashMap<Entity, (ae::Vec2, ae::Vec2, i32)> {
        let world = sim.world_mut();
        world.query::<(Entity, &ProjectileVisualId, &ae::BodyKinematics, &ProjectileGameplay)>()
            .iter(world)
            .filter(|(_, id, ..)| id.as_str() == "apple")
            .map(|(entity, _, kin, gameplay)| (entity, (kin.pos, kin.vel, gameplay.damage)))
            .collect()
    }

    let mut sim = arena_in(room);
    untouchable_player(&mut sim);
    scholar_health_to(&mut sim, 0.5);
    past_the_opening_stomp(&mut sim);
    place_player(&mut sim, ae::Vec2::new(300.0, 1200.0));
    let mut previous = apples(&mut sim);
    let mut transfer = None;
    let mut transfers = MessageCursor::<PortalBodyTransited>::default();
    let mut seen_apples = 0;
    let mut seen_pairs = Vec::new();
    let mut moves = std::collections::BTreeSet::new();
    let mut tracks: HashMap<Entity, Vec<(ae::Vec2, ae::Vec2)>> = HashMap::new();
    for frame in 0..3000 {
        sim.step(AgentAction::default());
        if let Some((name, _)) = scene(&mut sim).performing { moves.insert(name); }
        let now = apples(&mut sim);
        let world = sim.world_mut();
        let pairs = world.query::<(&BossConfig, &HeldPortalPairs)>().iter(world)
            .find(|(boss, _)| boss.behavior.id == GNU_TON_ID)
            .map(|(_, pairs)| pairs.0.clone()).unwrap_or_default();
        for pair in pairs.iter().filter(|pair| [2, 3].contains(&pair.slot)) {
            let [source, outlet] = pair.ends.map(|end| world.get::<PlacedPortal>(end));
            let (Some(source), Some(outlet)) = (source, outlet) else { continue };
            let centers = (source.pos, outlet.pos);
            if !seen_pairs.contains(&centers) { seen_pairs.push(centers); }
        }
        seen_apples += now.keys().filter(|id| !previous.contains_key(id)).count();
        for (apple, (pos, vel, _)) in &now {
            let track = tracks.entry(*apple).or_insert_with(Vec::new);
            if track.len() < 12 && (track.is_empty() || frame % 6 == 0) {
                track.push((pos.round(), vel.round()));
            }
        }
        for event in transfers.read(world.resource::<Messages<PortalBodyTransited>>()) {
            let Some(&(_, _, old_damage)) = previous.get(&event.body) else { continue };
            let Some(&(_, vel, damage)) = now.get(&event.body) else { continue };
            let source = event.transfer.enter.frame.origin;
            let outlet = event.transfer.exit.frame.origin;
            if seen_pairs.contains(&(source, outlet)) {
                transfer = Some((event.body, source, outlet, vel, event.transfer.entry_vel, damage, old_damage));
                break;
            }
        }
        previous = now;
        if transfer.is_some() { break }
    }
    let (apple, source, outlet, vel, incoming, damage, old_damage) = transfer.unwrap_or_else(|| {
        panic!("no apple traversed its pair: {seen_apples} projectiles, portal centers {seen_pairs:?}, moves {moves:?}, apple tracks {tracks:?}")
    });
    let room = ambition_platformer2d::world::rooms::sole_live_room_spec(sim.world()).expect("science arena");
    let platform = room.world.blocks.iter().find(|block| block.kind == ae::BlockKind::OneWay
        && block.aabb.min.x < source.x && source.x < block.aabb.max.x
        && (30.0..45.0).contains(&(block.aabb.min.y - source.y)))
        .unwrap_or_else(|| panic!("the source is above a tree platform: {source:?}")).aabb;
    assert!(vel.y > 0.0 && (vel.length() - incoming.length()).abs() < 16.0);
    assert_eq!(damage, old_damage);

    touchable_player(&mut sim);
    let (kin, health) = player(&mut sim);
    let apple_position = apples(&mut sim)[&apple].0;
    place_player(&mut sim, apple_position + ae::Vec2::new(0.0, kin.size().y * 0.5 + 35.0));
    step_until(&mut sim, 60, "the same apple hits the player", |sim| player(sim).1 < health);
    assert!(outlet.y > source.y || (outlet.x - source.x).abs() > 80.0);

    let floor = scene(&mut sim).floor;
    let floor_y = floor - kin.size().y * 0.5 - 1.0;
    let side = if outlet.x < 400.0 { 1.0 } else { -1.0 };
    place_player(&mut sim, ae::Vec2::new(outlet.x + side * 62.0, floor_y));
    step_until(&mut sim, 180, "the apple rain ends", |sim| scene(sim).performing != Some(("apple_rain", true)));
    place_player(&mut sim, ae::Vec2::new(outlet.x, floor_y));
    let avatar = sim.world_mut().query_filtered::<Entity, PrimaryPlayerOnly>().single(sim.world()).unwrap();
    let mut crossed = false;
    let landing_x = source.x + side * 77.0;
    for tick in 0..110 {
        let (body, _) = player(&mut sim);
        let steer = if crossed { ((landing_x - body.pos.x - body.vel.x * 0.10) / 28.0).clamp(-1.0, 1.0) } else { 0.0 };
        sim.step(AgentAction { move_x: steer, jump: tick == 0 || tick == 17, jump_held: tick != 16, ..Default::default() });
        crossed |= transfers.read(sim.world().resource::<Messages<PortalBodyTransited>>()).any(|event| {
            event.body == avatar && event.transfer.enter.frame.origin == outlet && event.transfer.exit.frame.origin == source
        });
        let (body, _) = player(&mut sim);
        if crossed && body.pos.x > platform.min.x && body.pos.x < platform.max.x
            && (body.pos.y + body.size().y * 0.5 - platform.min.y).abs() < 2.0 && player_on_ground(&mut sim)
        {
            return;
        }
    }
    panic!("the player did not board the tree through the held outlet, crossed: {crossed}, at {:?}", player(&mut sim).0.pos);
}

/// The scholar turns to face you; the gnu under him has no left/right variant,
/// so nothing of it moves when he does.
///
/// He fights beside the gnu and does not ride it, so his facing is not its
/// facing; and the gnu is `Unmirrored`: its facing is a fact that mirrors
/// nothing, so neither his turns nor its own spin the 440 px gnu, the back you
/// stand on or his seat. He turns by his own box, and watches a player
/// standing under him.
#[test]
fn the_scholar_turns_and_the_gnu_under_him_does_not() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    let s = scene(&mut sim);
    assert!(s.giant_unmirrored, "the gnu declares no left/right variant");
    // And it is drawn behind him: he stands on its shoulders, in front of it
    // (Jon: the scholar was drawn behind the gnu and could not be seen).
    let planes = {
        let world = sim.world_mut();
        let mut ids = world.query_filtered::<&FeatureId, (With<LimbRig>, With<ambition_platformer2d::mount::Mountable>)>();
        let giant = ids.iter(world).next().expect("the giant").clone();
        let mut ids = world.query::<(&FeatureId, &BossConfig)>();
        let scholar =
            ids.iter(world).find(|(_, config)| config.behavior.id == GNU_TON_ID).expect("the scholar").0.clone();
        let views = world.resource::<ambition_platformer2d::sim_view::FeatureViewIndex>();
        let plane = |id: &FeatureId| views.get(id.as_str()).expect("a drawn body").depth_plane;
        (plane(&scholar), plane(&giant))
    };
    assert_eq!(planes, (ae::DepthPlane::PLAYABLE, ae::DepthPlane::BEHIND), "(scholar, gnu) as drawn");
    let (player_kin, _) = player(&mut sim);
    let stand = |x: f32| ae::Vec2::new(x, s.floor - player_kin.size().y * 0.5 - 1.0);
    let half = s.giant.size().x * 0.5;
    assert!(half > 150.0, "the premise is a giant: its body is {} wide", s.giant.size().x);
    // What a turn could move, relative to the gnu: the side it is drawn toward,
    // its back, and the saddle while he sits in it.
    let drawn = |s: &Scene| {
        let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
        (s.giant_drawn_side, back.min.x - s.giant.pos.x, back.max.x - s.giant.pos.x)
    };
    let before = drawn(&s);
    assert_eq!(before.0, 1.0, "the gnu is drawn as authored, facing right");

    let scholar_x = s.scholar.pos.x;
    let mut seen = Vec::new();
    for x in [s.giant.pos.x - half - 120.0, scholar_x + 60.0, scholar_x - 60.0, s.giant.pos.x + half + 120.0] {
        place_player(&mut sim, stand(x));
        for frame in 0..40 {
            sim.step(AgentAction::default());
            let s = scene(&mut sim);
            // (Within a hundredth: the giant may walk between its blows, and
            // its back goes with it.)
            let now = drawn(&s);
            assert!(
                now.0 == before.0 && (now.1 - before.1).abs() < 0.01 && (now.2 - before.2).abs() < 0.01,
                "frame {frame} with the player at {x}: a turn moved the gnu: {now:?} {before:?}"
            );
            // The sheet draws the right hand (wrist left, knuckles right): the
            // left is its mirror, wherever a move carries it and whichever way
            // he faces.
            assert_eq!(fist_drawn_sides(&mut sim), [-1.0, 1.0], "frame {frame} with the player at {x}");
            if s.performing.is_none() {
                // His soles, from the gnu's centre.
                let seat = s.scholar.pos + ae::Vec2::new(0.0, s.scholar.size().y * 0.5) - s.giant.pos;
                assert!((seat - s.seat).length() < 1.0, "frame {frame}: he stands at {seat:?}, the seat is {:?}", s.seat);
                assert!((s.seat - SEAT).length() < 4.0, "frame {frame}: the seat {:?} is on the shoulder at rest {SEAT:?}", s.seat);
            }
        }
        let s = scene(&mut sim);
        seen.push((x - scholar_x, s.scholar.facing, s.giant.facing));
    }
    // The premise the stillness is measured against: he turned toward the
    // player each time, under the gnu too.
    for (dx, scholar, _) in &seen {
        assert!(dx.signum() == scholar.signum(), "player {dx:+} from him, he faces {scholar}: {seen:?}");
    }
}

/// Entering the arena, the fists are on the giant's arms and stay there until
/// his first move: the fight starts with the arms on it (phase 1), and a fist
/// that is in the giant's picture has its body inside the giant.
///
/// The conductor eased its fists from a defaulted latch at the world origin, so
/// two frames after the room loaded both jumped ~1300 px to the room's top-left
/// corner and slid back (Jon: "the hands start in the upper left corner, and
/// then very quickly move into the correct location").
#[test]
fn entering_the_arena_the_fists_are_on_the_giants_arms() {
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room("gnu_ton_approach");
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the approach to the arena builds headlessly");
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let door = {
        let world = sim.world_mut();
        let live_definition = ambition_platformer2d::world::rooms::sole_live_room_definition(world).cloned()
            .expect("the session has a live room");
        let mut rooms = world.query::<&ambition_platformer2d::world::rooms::RoomSet>();
        let set = rooms.iter(world).next().expect("a room set");
        set.spec(&live_definition).loading_zones
            .iter()
            .find(|zone| zone.id == "gnu_ton_approach_to_arena")
            .cloned()
            .expect("the approach has a door to the GNU-ton arena")
    };
    use ambition_platformer2d::engine_core::AabbExt as _;
    let at = door.aabb.center();
    sim.teleport_player((at.x, at.y));
    let hold = AgentAction { interact: true, interact_held: true, ..AgentAction::default() };
    let mut entered = false;
    for _ in 0..120 {
        if sim.step(hold.clone()).active_room == ARENA {
            entered = true;
            break;
        }
    }
    assert!(entered, "holding interact at the door never entered {ARENA}");

    // Each fist and the home its limb was built with, the giant, and whether
    // he has started a move.
    #[allow(clippy::type_complexity)]
    let fists = |sim: &mut Platformer2dSimHarness| -> (Vec<ae::Vec2>, Vec<ae::Vec2>, ae::BodyKinematics, bool) {
        let world = sim.world_mut();
        let mount = scholar_mount(world);
        let (fists, homes) = world
            .query::<(&ae::BodyKinematics, &Limb)>()
            .iter(world)
            .filter(|(_, limb)| limb.of == mount && is_fist(limb))
            .map(|(kin, limb)| (kin.pos, limb.home_offset))
            .unzip();
        let giant = world
            .query_filtered::<&ae::BodyKinematics, (With<LimbRig>, With<ambition_platformer2d::mount::Mountable>)>()
            .iter(world)
            .next()
            .cloned()
            .expect("the giant is in the arena");
        let mut bosses = world.query::<(Entity, &BossConfig)>();
        let scholar = bosses.iter(world).find(|(_, config)| config.behavior.id == GNU_TON_ID).map(|(e, _)| e);
        let performing = scholar.and_then(|e| conductor_of(world, e)).is_some_and(|view| view.performing.is_some());
        (fists, homes, giant, performing)
    };
    let (built, ..) = fists(&mut sim);
    assert_eq!(built.len(), 2, "the premise: both fists are in the arena from its first frame");
    // A fist is built at its limb's home. The first tick he conducts puts it
    // on the giant's arm, drawn as nothing. That tick is not the first tick
    // of the room (MEASURED 2026-10-11: the second), so for those ticks a
    // fist is at its home. It is a debt of the fight
    // (`docs/planning/game/gnu-ton-fight-debts.md`), and this is its bound.
    let mut waited = 0;
    loop {
        sim.step(AgentAction::default());
        let (now, _, giant, _) = fists(&mut sim);
        if now.iter().all(|at| (*at - giant.pos).length() <= 1.0) {
            break;
        }
        waited += 1;
        assert!(waited < 3, "after {waited} ticks in the arena the fists are not on the giant's arms: {now:?}");
    }
    let (mut last, ..) = fists(&mut sim);
    let mut resting = 0;
    for frame in 0..60 {
        sim.step(AgentAction::default());
        let (now, _homes, giant, performing) = fists(&mut sim);
        // Before his first move each fist's body is in the middle of the giant.
        if !performing {
            resting += 1;
            for at in &now {
                let off = *at - giant.pos;
                assert!(off.length() <= 1.0, "frame {frame}: a fist on its arm is {off:?} from the giant's middle");
            }
        }
        for (before, after) in last.iter().zip(&now) {
            assert!(
                (*after - *before).length() < 40.0,
                "frame {frame}: a fist jumped {before:?} -> {after:?}"
            );
            assert!(
                (*after - giant.pos).length() < giant.size().x,
                "frame {frame}: a fist at {after:?} is out of reach of the giant at {:?}",
                giant.pos
            );
        }
        last = now;
    }
    assert!(resting >= 15, "the premise: he rests before his first move ({resting} frames)");
}

/// The gnu is behind the playable plane: it publishes no volume a swing, a pogo
/// or a shot could reach, all fight long.
///
/// It was invulnerable instead, which refused the damage and still took the
/// swing and gave the pogo (MEASURED by `fight_discovery`: hittable 100% of the
/// fight). Jon: "prevent a swing that would otherwise cause a hit or a pogo".
#[test]
fn nothing_can_strike_the_gnu() {
    let mut sim = arena();
    for frame in 0..180 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        let (plane, volumes) = world
            .query_filtered::<(Option<&ae::DepthPlane>, &ambition_platformer2d::combat::components::DamageableVolumes), (With<LimbRig>, With<ambition_platformer2d::mount::Mountable>)>()
            .iter(world)
            .next()
            .map(|(plane, volumes)| (plane.copied(), volumes.len()))
            .expect("the giant is in the arena with a damageable record");
        assert_eq!(plane, Some(ae::DepthPlane::BEHIND), "frame {frame}: the gnu stands behind the fight");
        assert_eq!(volumes, 0, "frame {frame}: the gnu published {volumes} damageable volume(s)");
    }
    // The control: the fists and the scholar are still in the fight.
    let world = sim.world_mut();
    let reachable = world
        .query_filtered::<&ambition_platformer2d::combat::components::DamageableVolumes, With<Limb>>()
        .iter(world)
        .filter(|volumes| !volumes.is_empty())
        .count();
    assert!(reachable > 0, "the fists stay reachable; only the gnu stepped back");
}

/// A phase that ends during a windup takes that windup with it on the same
/// tick, so the next phase does not open with one tick of the old phase's move.
///
/// The pattern chooses in `WorldPrep` and the trigger starts the move in
/// `Combat`; the phase changes later in the tick, in `Progression` (a blow
/// crosses a trigger with no tell beat, or a tell beat ends). The conductor
/// reads the scholar's move early in the next tick, before the trigger could
/// cancel it, so the move must be gone when the phase-change tick ends.
#[test]
fn a_phase_that_ends_during_a_windup_takes_the_windup_with_it() {
    use ambition_platformer2d::boss_encounter::BossEncounter;
    fn scholar_state(sim: &mut Platformer2dSimHarness) -> (String, Option<String>) {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &BossAttackState, &BossEncounter)>();
        let (_, state, encounter) = q
            .iter(world)
            .find(|(config, ..)| config.behavior.id == "gnu_ton_rider")
            .expect("GNU-ton is in the arena");
        let phase = format!("{:?}", encounter.encounter_phase());
        let windup = state.telegraph_profile.as_ref().map(|p| match p {
            BossAttackProfile::Strike(key) | BossAttackProfile::Special(key) => key.clone(),
        });
        (phase, windup)
    }
    fn set_scholar_hp_fraction(sim: &mut Platformer2dSimHarness, fraction: f32) {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &mut BodyHealth)>();
        let (_, mut health) = q
            .iter_mut(world)
            .find(|(config, _)| config.behavior.id == "gnu_ton_rider")
            .expect("the scholar");
        health.health.current = ((health.max() as f32) * fraction).ceil() as i32;
    }

    let mut sim = arena();
    untouchable_player(&mut sim);
    // Into Phase 2 (`gnu_ton_rider.ron`: below 0.65, after a 2 s tell beat).
    step_until(&mut sim, 600, "the fight to start", |sim| scholar_state(sim).0 == "Phase1");
    set_scholar_hp_fraction(&mut sim, 0.5);
    step_until(&mut sim, 600, "Phase 2", |sim| scholar_state(sim).0 == "Phase2");
    // The first tick of a Phase 2 windup, so the whole telegraph is still ahead.
    step_until(&mut sim, 900, "a Phase 2 windup", |sim| scholar_state(sim).1.is_some());
    let windup = scholar_state(&mut sim).1.unwrap();

    // A blow lands on the next tick and crosses Enrage's trigger (below 0.28),
    // so Phase 2 ends: through the launch beat (`enrage_seconds`, round 3),
    // in which no move runs, and then the enrage.
    set_scholar_hp_fraction(&mut sim, 0.2);
    sim.step(AgentAction::default());
    step_until(&mut sim, 300, "the enrage", |sim| scholar_state(sim).0 == "Enrage");
    let (now, still) = scholar_state(&mut sim);
    assert_eq!(now, "Enrage", "the fixture did not end Phase 2");
    assert_ne!(
        still.as_deref(),
        Some(windup.as_str()),
        "`{windup}`, chosen in Phase 2, still winds up after the phase became {now}"
    );
}

/// The gnu's two stage facts come from their owners, and each is on the body
/// from the first tick the body exists.
///
/// The art has no mirrored side, so every gnu is `Unmirrored`: the hall's
/// exhibit too, which no scholar rides. The hall stands the whole giant
/// (`npc_giant_gnu_whole`, one stand for each identity), which wears the same
/// sheet. The depth plane is the placement's: the arena stands the gnu behind
/// the fight, and the hall keeps it in the playable plane, where you can walk
/// up to it and inspect it.
#[test]
fn the_gnu_is_built_unmirrored_and_only_its_arena_stands_it_behind() {
    fn first_gnu(sim: &mut Platformer2dSimHarness, room: &str, id: &str) -> (bool, Option<ae::DepthPlane>) {
        for _ in 0..300 {
            let world = sim.world_mut();
            let found = world
                .query::<(&ambition_platformer2d::characters::actor::CharacterForm, Has<ae::Unmirrored>, Option<&ae::DepthPlane>)>()
                .iter(world)
                .find(|(worn, ..)| worn.id() == id)
                .map(|(_, unmirrored, plane)| (unmirrored, plane.copied()));
            if let Some(found) = found {
                return found;
            }
            sim.step(AgentAction::default());
        }
        panic!("{room} builds no body wearing `{id}`, so this test says nothing");
    }
    let mut arena = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ARENA),
    )
    .expect("the gnu-ton arena builds headlessly");
    assert_eq!(first_gnu(&mut arena, ARENA, "npc_giant_gnu"), (true, Some(ae::DepthPlane::BEHIND)), "the arena's gnu");
    let mut hall = crate::common::fixed_60hz_room_sim("hall_of_boss_characters");
    let (unmirrored, plane) = first_gnu(&mut hall, "hall_of_boss_characters", "npc_giant_gnu_whole");
    assert!(unmirrored, "the hall's gnu wears the same art");
    assert!(plane.is_none_or(|plane| plane.is_playable()), "the hall's gnu is an exhibit, got {plane:?}");
}

/// The scholar is built with his drawn row, the one his conductor chooses: the
/// first tick he exists, it is on him. His conductor module writes its record
/// on him on the next tick, and finds his fists then
/// (`entering_the_arena_the_fists_start_where_they_stand`).
#[test]
fn the_scholar_is_built_with_his_conductor() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ARENA),
    )
    .expect("the gnu-ton arena builds headlessly");
    let (scholar, row) = (0..300)
        .find_map(|_| {
            let world = sim.world_mut();
            let found = world
                .query::<(Entity, &BossConfig, Has<ambition_platformer2d::sprite_sheet::character::PinnedRow>)>()
                .iter(world)
                .find(|(_, config, _)| config.behavior.id == GNU_TON_ID)
                .map(|(entity, _, row)| (entity, row));
            if found.is_none() {
                sim.step(AgentAction::default());
            }
            found
        })
        .expect("the arena builds GNU-ton");
    assert!(row, "the scholar has his drawn row on the first tick he exists");
    sim.step(AgentAction::default());
    assert!(
        conductor_of(sim.world_mut(), scholar).is_some_and(|view| view.hall.is_some()),
        "the scholar's conductor has its record on him one tick later, with his hall"
    );
}

/// The fists are built as the scholar's, because the gnu's character says its
/// rider conducts it and the arena seats him on it: on his side, posed by him,
/// combatants, their deaths his to rule, their rows his to choose. The gnu is
/// built with its row his to choose too.
#[test]
fn the_fists_are_built_as_the_scholars() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ARENA),
    )
    .expect("the gnu-ton arena builds headlessly");
    type Row = ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let (fists, gnu_row) = (0..300)
        .find_map(|_| {
            let world = sim.world_mut();
            let mount = scholar_mount(world);
            let fists: Vec<_> = world
                .query::<(
                    &Limb,
                    &ambition_platformer2d::actor::ActorFaction,
                    Has<ae::PoseOwnedExternally>,
                    Has<ambition_platformer2d::combat::components::ActiveCombatant>,
                    Has<ambition_platformer2d::combat::components::RulesetOwnsDeath>,
                    Has<Row>,
                )>()
                .iter(world)
                .filter(|(limb, ..)| limb.of == mount)
                .map(|(_, faction, posed, combatant, death, row)| (*faction, posed, combatant, death, row))
                .collect();
            let gnu_row = world.query_filtered::<Has<Row>, (With<LimbRig>, With<ambition_platformer2d::mount::Mountable>)>().iter(world).next();
            // Its two fists and its hoof.
            let found = (fists.len() == 3).then_some(()).and(gnu_row).map(|row| (fists, row));
            if found.is_none() {
                sim.step(AgentAction::default());
            }
            found
        })
        .expect("the arena builds the gnu, both fists and its hoof");
    let theirs = (ambition_platformer2d::actor::ActorFaction::Boss, true, true, true, true);
    assert_eq!(fists, vec![theirs; 3], "each limb, on the first tick it exists");
    assert!(gnu_row, "the gnu's row is his to choose");
}


/// Beaten, he lets go and falls (round 3: "if you defeat the scholar, it
/// needs to have an appropriate reaction"): his fists fall from his hold, he
/// falls in front of the giant, the giant gathers him into its arms, and at
/// the end (an apple wakes him) he is back on its shoulder.
///
/// ⛔ A conducted hand is held from construction (`PoseOwnedExternally`), and a
/// held body gets no gravity pull. The release wrote `gravity_scale = 1.0` and
/// left the hold on, so the scale did nothing: after his defeat the fists hung
/// in the air and drifted up at 1 to 4 units per second, and never landed.
#[test]
fn beaten_he_falls_the_giant_holds_him_and_he_wakes_on_its_shoulder() {
    let mut sim = arena();
    for _ in 0..60 {
        sim.step(AgentAction::default());
    }
    let fists = |sim: &mut Platformer2dSimHarness| -> Vec<(ae::Vec2, bool)> {
        let world = sim.world_mut();
        let mount = scholar_mount(world);
        let mut fists: Vec<_> = world
            .query::<(&ae::BodyKinematics, Has<ae::PoseOwnedExternally>, &Limb)>()
            .iter(world)
            .filter(|(.., limb)| limb.of == mount && is_fist(limb))
            .map(|(kin, held, _)| (kin.pos, held))
            .collect();
        fists.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        fists
    };
    let before = fists(&mut sim);
    assert_eq!(before.len(), 2, "the premise: two fists");
    assert!(before.iter().all(|(_, held)| *held), "the premise: he holds both fists: {before:?}");
    {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &mut BodyHealth)>();
        for (config, mut health) in q.iter_mut(world) {
            if config.behavior.id == "gnu_ton_rider" {
                health.health.current = 0;
            }
        }
    }
    let finale = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let scholar = world
            .query::<(Entity, &BossConfig)>()
            .iter(world)
            .find(|(_, config)| config.behavior.id == GNU_TON_ID)
            .map(|(entity, _)| entity)
            .expect("he is still there, beaten");
        conductor_of(world, scholar).and_then(|view| view.finale)
    };
    // He lets go: as he falls, his fists fall from his hold.
    let mut let_go = false;
    for _ in 0..30 {
        sim.step(AgentAction::default());
        let_go |= fists(&mut sim).iter().all(|(_, held)| !held);
    }
    assert!(let_go, "beaten, he lets his fists go");
    assert!(finale(&mut sim).is_some(), "the end of the fight plays");
    // Then the giant holds him to its chest.
    for _ in 0..150 {
        sim.step(AgentAction::default());
    }
    let s = scene(&mut sim);
    let cradle = s.giant.pos + ae::Vec2::new(190.0, -46.0);
    assert!(s.scholar.pos.distance(cradle) < 60.0, "the giant holds him: he is at {:?}, its arms at {cradle:?}", s.scholar.pos);
    // And at the end he is on its shoulder again, at rest.
    for _ in 0..360 {
        sim.step(AgentAction::default());
    }
    let s = scene(&mut sim);
    let saddle = s.giant.pos + ae::Vec2::new(256.0, -232.05 - s.scholar.size().y * 0.5);
    assert!(s.scholar.pos.distance(saddle) < 40.0, "he is back on its shoulder: {:?}, its saddle {saddle:?}", s.scholar.pos);
}

/// A room replay rebuilds the defeated rider with both fists held.
#[test]
fn alive_again_he_takes_his_fists_back() {
    let mut sim = arena();
    let held = |sim: &mut Platformer2dSimHarness| -> Vec<bool> {
        let world = sim.world_mut();
        let mount = scholar_mount(world);
        world
            .query::<(Has<ae::PoseOwnedExternally>, &Limb)>()
            .iter(world)
            .filter(|(_, limb)| limb.of == mount && is_fist(limb))
            .map(|(held, _)| held)
            .collect()
    };
    let alive = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<(&BossConfig, &BodyHealth)>().iter(world)
            .find(|(config, _)| config.behavior.id == GNU_TON_ID)
            .is_some_and(|(_, health)| health.alive())
    };
    {
        let world = sim.world_mut();
        for (config, mut health) in world.query::<(&BossConfig, &mut BodyHealth)>().iter_mut(world) {
            if config.behavior.id == GNU_TON_ID {
                health.health.current = 0;
            }
        }
    }
    sim.step(AgentAction::default());
    assert!(!alive(&mut sim), "the rider is defeated before the replay");
    assert_eq!(held(&mut sim), vec![false, false], "defeated, he let both fists go");
    sim.world_mut().write_message(
        ambition_platformer2d::session::reset::RoomReplayRequested::manual(),
    );
    for _ in 0..600 {
        sim.step(AgentAction::default());
        if alive(&mut sim) && held(&mut sim) == [true, true] { break; }
    }
    assert!(alive(&mut sim), "the replay did not revive the rider");
    assert_eq!(held(&mut sim), vec![true, true], "alive again, he holds both fists");
}

/// The arena's exit this frame: (ladder carves, floor gate open), from the
/// overlay its two authored gates write on the live room's root
/// (`LockWall`s waiting on `boss.encounter_won hall.gnu_ton`). The arena is
/// the one live room (its room id is `gnu_ton_arena`).
fn arena_exit(sim: &mut Platformer2dSimHarness) -> (usize, bool) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<
        &ambition_platformer2d::world::FeatureEcsWorldOverlay,
        With<ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot>,
    >();
    let overlay = q.single(world).expect("one live room, the arena, with its overlay");
    (
        overlay.climbable_carves.len(),
        !overlay.gate_solids.iter().any(|block| block.name == "gated_lock:gnu_ton_arena_floor_gate"),
    )
}

fn gnu_ton_bodies(sim: &mut Platformer2dSimHarness) -> Vec<Entity> {
    let world = sim.world_mut();
    let mut q = world.query::<(Entity, &BossConfig)>();
    q.iter(world).filter(|(_, config)| config.behavior.id == GNU_TON_ID).map(|(entity, _)| entity).collect()
}

/// ⭐ DEBT 13, IN THE REAL ARENA: his defeat (and GNU2's, which escorts him
/// and falls with him) opens the way out, and
/// the way stays open when his body goes. The gate read a dead body, so the body
/// going closed the arena again.
#[test]
fn defeating_him_opens_the_arena_and_his_body_going_does_not_close_it() {
    let mut sim = arena();
    // The intro ends before he can be beaten: a death in the intro is not a
    // won fight (the phase does not go to Death from Intro).
    let phase = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &ambition_platformer2d::boss_encounter::BossEncounter)>();
        q.iter(world)
            .find(|(config, _)| config.behavior.id == GNU_TON_ID)
            .map(|(_, encounter)| encounter.encounter_phase())
            .expect("GNU-ton")
    };
    let mut ticks = 0;
    while matches!(
        phase(&mut sim),
        ambition_platformer2d::boss_encounter::BossEncounterPhase::Dormant
            | ambition_platformer2d::boss_encounter::BossEncounterPhase::Intro
    ) {
        assert!(ticks < 1200, "the premise: his intro ends");
        sim.step(AgentAction::default());
        ticks += 1;
    }
    let (carves, _) = arena_exit(&mut sim);
    assert!(carves > 0, "the premise: the fight is on and the ladder is hidden");
    assert_eq!(arena_exit(&mut sim).1, false);
    {
        // As a lethal hit kills him (`boss_lifecycle::force_kill_boss`).
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &mut ambition_platformer2d::boss_encounter::BossEncounter, &mut BodyHealth)>();
        for (config, mut status, mut health) in q.iter_mut(world) {
            if config.behavior.id == GNU_TON_ID {
                health.health.current = 0;
                if let Some(phase) = status.encounter.as_mut() {
                    let _ = phase.kill();
                }
            }
        }
    }
    // The boss domain records the defeat when his death settles.
    let recorded = |sim: &mut Platformer2dSimHarness| {
        sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().boss("hall.gnu_ton")
            == ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared
    };
    let mut ticks = 0;
    while !recorded(&mut sim) {
        assert!(ticks < 1800, "the premise: his death settles and the boss domain records it ({:?})", phase(&mut sim));
        sim.step(AgentAction::default());
        ticks += 1;
    }
    // GNU2 escorts him: it falls with him, unhit, and the way opens when
    // its fall settles too.
    let gnu2_recorded = |sim: &mut Platformer2dSimHarness| {
        sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().boss("hall.gnu2")
            == ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared
    };
    let mut gnu2_ticks = 0;
    while !gnu2_recorded(&mut sim) {
        assert!(gnu2_ticks < 1800, "his escort falls with him and the boss domain records it");
        sim.step(AgentAction::default());
        gnu2_ticks += 1;
    }
    sim.step(AgentAction::default());
    assert_eq!(arena_exit(&mut sim), (0, true), "both beaten: the ladder and the gap are open");
    let bodies = gnu_ton_bodies(&mut sim);
    assert!(!bodies.is_empty(), "the premise: his body is still there");
    for body in bodies {
        sim.world_mut().despawn(body);
    }
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    assert_eq!(arena_exit(&mut sim), (0, true), "his body went; the recorded defeat keeps the way open");
}

/// ⭐ A won fight leaves the arena open when you come back. A cleared
/// placement is not built again, so the gate that looked for a dead body
/// found nothing and hid the ladder: the way out was shut for good.
#[test]
fn a_won_fight_leaves_the_arena_open_when_you_come_back() {
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_boss("hall.gnu_ton", ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared);
    save.set_boss("hall.gnu2", ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared);
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(ARENA)
        .with_save(save);
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the gnu-ton arena builds headlessly");
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    // A beaten GNU-ton is built at rest on his giant and yields at once
    // (no finale replayed): alive, and talkable, not fighting.
    assert_eq!(arena_exit(&mut sim), (0, true), "a won arena is open");
}

/// The pair of the punch under a GGRS sync-test session. The pair is held by
/// the portal domain's adapter, and which pair each slot holds is rollback
/// state on the scholar (`portal.held_pairs`). A rewind across the tick the
/// pair opened must give it back as it was: if the record were lost, the
/// replay would open a second pair, and the checksum would disagree.
#[test]
fn the_punchs_pair_is_one_pair_across_rewinds() {
    use ambition_platformer2d::portal::extension::HeldPortalOf;
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(ARENA)
        .with_sync_test_rollback_settings(4, 10);
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the GGRS sync-test arena builds");
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(400.0, 1200.0));
    let mut most = 0;
    let mut opened = false;
    let mut closed_after = false;
    let mut first_error = None;
    for _ in 0..1500 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        let open = world.query_filtered::<(), With<HeldPortalOf>>().iter(world).count();
        most = most.max(open);
        opened |= open > 0;
        closed_after |= opened && open == 0;
        if first_error.is_none() {
            first_error = ambition_platformer2d::rollback::session_health(sim.world()).err();
        }
        if closed_after {
            break;
        }
    }
    assert!(opened, "the premise: a punch opened the pair under the sync test");
    assert!(closed_after, "the premise: the pair closed again, so a rewind crossed both edges");
    assert_eq!(most, 2, "one pair, never two, across every rewind");
    assert_eq!(first_error, None, "the sync-test session stayed healthy");
}

#[test]
fn the_giant_can_pursue_a_distant_player_across_rewinds() {
    use ambition_platformer2d::rollback::{RollbackRestoreAudit, session_health};

    let options = crate::common::sandbox_options()
        .with_required_start_room(ARENA)
        .with_sync_test_rollback_settings(4, 10);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    untouchable_player(&mut sim);
    let start_x = scene(&mut sim).giant.pos.x;
    place_player(&mut sim, ae::Vec2::new(start_x - 760.0, 1200.0));
    sim.rebase_rollback_history().unwrap();
    let mut travel: f32 = 0.0;
    if std::env::var_os("AMBITION_GNU_TON_ROLLBACK_AUDIT").is_some() {
        sim.world_mut().insert_resource(RollbackRestoreAudit::enabled());
    }
    for frame in 0..720 {
        sim.step(AgentAction::default());
        if let Err(error) = session_health(sim.world()) {
            let audit = sim.world().get_resource::<RollbackRestoreAudit>().map(|audit| audit.report());
            panic!("{error} after step {frame}, giant traveled {travel:.1}: {audit:?}");
        }
        travel = travel.max((scene(&mut sim).giant.pos.x - start_x).abs());
        if frame >= 400 && travel > 100.0 {
            return;
        }
    }
    panic!("the giant only traveled {travel:.1} units, player at {:?}", player(&mut sim).0.pos);
}

/// A fist on its arm has no trail: the arm joins it, and the giant draws the
/// arm, through the punch's pair or not (the fist through the pair is cut with
/// the giant's picture). The start is on the fist (`LimbBondStart`), and the
/// view of the fist carries it (`FeatureView::limb_host`). The control is a
/// loose fist in phase 2, whose trail is from its shoulder's line.
#[test]
fn a_fist_on_its_arm_has_no_trail() {
    let bonds = |sim: &mut Platformer2dSimHarness| -> Vec<(LimbSlot, Option<ae::Vec2>)> {
        let world = sim.world_mut();
        let mount = scholar_mount(world);
        let fists: Vec<(LimbSlot, FeatureId)> = world
            .query::<(&Limb, &FeatureId)>()
            .iter(world)
            .filter(|(limb, _)| limb.of == mount && is_fist(limb))
            .map(|(limb, id)| (limb.slot, id.clone()))
            .collect();
        let views = world.resource::<ambition_platformer2d::sim_view::FeatureViewIndex>();
        fists.into_iter().map(|(slot, id)| (slot, views.get(id.as_str()).and_then(|view| view.limb_host))).collect()
    };
    let mut sim = arena();
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(400.0, 1200.0));
    step_until(&mut sim, 900, "the strike of a punch through the pair", |sim| {
        let performing = scene(sim).performing;
        if performing == Some(("portal_punch", false)) {
            use ambition_platformer2d::boss_encounter::conduct::LimbStrikeBox;
            let world = sim.world_mut();
            let mount = scholar_mount(world);
            let mut limbs = world.query_filtered::<&Limb, With<LimbStrikeBox>>();
            assert!(!limbs.iter(world).any(|limb| limb.of == mount),
                "the tell opened a strike before the arm swung");
        }
        performing == Some(("portal_punch", true))
    });
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let on_arms = bonds(&mut sim);
    assert_eq!(on_arms.len(), 2, "the premise: two fists");
    assert!(on_arms.iter().all(|(_, host)| host.is_none()), "a fist on its arm has a trail: {on_arms:?}");

    let mut sim = arena_with_free_fists();
    step_until(&mut sim, 600, "the trails of the loose fists", |sim| bonds(sim).iter().all(|(_, host)| host.is_some()));
}

/// THE FIST GOES THROUGH THE PAIR (Jon 2026-10-16,
/// `docs/systems/portals.md`). The fist's body is
/// posed under the NEAR line, where the giant's arm puts it, and it is never
/// under the far line: the portal pair carries it there. A player standing
/// under the far line is struck, and the fist is in the pair while it is.
#[test]
fn the_punch_hurts_under_the_far_line_through_the_pair() {
    use ambition_platformer2d::portal::extension::HeldPortalOf;
    use ambition_platformer2d::portal::{PlacedPortal, PortalTransit};
    use ambition_platformer2d::sfx::{OwnedSfxMessage, SfxId, SfxMessage};
    let lines = |sim: &mut Platformer2dSimHarness| -> Option<((ae::Vec2, ae::Vec2), ae::Vec2)> {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<(&PlacedPortal, &ambition_platformer2d::portal::PortalLook), With<HeldPortalOf>>();
        let near = q.iter(world).find(|(_, look)| is_near_line(look)).map(|(p, _)| (p.pos, p.normal))?;
        let far = q.iter(world).find(|(_, look)| !is_near_line(look))?.0.pos;
        Some((near, far))
    };
    // The fist of the arm that throws the blow.
    let blow_fist = |sim: &mut Platformer2dSimHarness| -> (ae::Vec2, bool) {
        let slot = match blow_limb(sim).and_then(|(blow, _)| blow.arm()) {
            Some(ambition_content::bosses::gnu_ton::Arm::Left) => LimbSlot::HAND_LEFT,
            _ => LimbSlot::HAND_RIGHT,
        };
        let world = sim.world_mut();
        let mount = scholar_mount(world);
        world
            .query::<(&Limb, &ae::BodyKinematics, Has<PortalTransit>)>()
            .iter(world)
            .find(|(limb, ..)| limb.of == mount && limb.slot == slot)
            .map(|(_, kin, threaded)| (kin.pos, threaded))
            .expect("the fist of the blow")
    };
    let mut sim = arena();
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(400.0, 1200.0));
    step_until(&mut sim, 900, "the strike of a punch through the pair", |sim| {
        scene(sim).performing == Some(("portal_punch", true))
    });
    let ((near, normal), far) = lines(&mut sim).expect("the pair is open");
    // Under the far line, on the floor, and touchable again.
    place_player(&mut sim, ae::Vec2::new(far.x, far.y + 120.0));
    {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<&mut BodyHealth, PrimaryPlayerOnly>();
        for mut health in q.iter_mut(world) {
            health.health.invulnerable.set(Invulnerability::SCRIPTED, false);
        }
    }
    let before = player(&mut sim).1;
    let mut threaded = false;
    let mut sounds = sim.world().resource::<Messages<OwnedSfxMessage>>().get_cursor_current();
    let mut heard = Vec::new();
    let mut damage_tick = None;
    for tick in 0..40 {
        sim.step(AgentAction::default());
        if damage_tick.is_none() && player(&mut sim).1 < before {
            damage_tick = Some(tick);
        }
        for sound in sounds.read(sim.world().resource::<Messages<OwnedSfxMessage>>()) {
            if let SfxMessage::Play { id, .. } = sound.request {
                if id == SfxId::new("boss.gnu_ton.blow_land") {
                    heard.push(tick);
                }
            }
        }
        let (fist, in_pair) = blow_fist(&mut sim);
        // A floor contact can stop a diagonal proposal before its final axis.
        // The root stays at the entry; the material reaches the far side.
        assert!(fist.distance_squared(near) < fist.distance_squared(far),
            "the fist root moved to the far line: {fist:?}, entry {near:?}, exit {far:?}");
        threaded |= in_pair && (fist - near).dot(-normal) > 0.0;
    }
    assert!(threaded, "the fist went into the near line and was in the pair");
    let damage_tick = damage_tick.expect("the player under the far line was struck");
    assert_eq!(heard, [damage_tick], "one impact cue on the damage tick");
    // The fist is its strike's picture: no stand-in for an unauthored attack
    // is drawn over it (a red sweep by the fist, carried by no pair).
    let world = sim.world_mut();
    let limbs: Vec<Entity> = world.query_filtered::<Entity, With<Limb>>().iter(world).collect();
    let mut boxes = world.query::<(&ambition_platformer2d::combat::strike::Hitbox, Has<ambition_platformer2d::combat::strike::DepictedByOwner>)>();
    let limb_boxes: Vec<bool> = boxes.iter(world).filter(|(hitbox, _)| limbs.contains(&hitbox.owner)).map(|(_, drawn)| drawn).collect();
    assert!(!limb_boxes.is_empty(), "the fist carries its strike");
    assert!(limb_boxes.iter().all(|drawn| *drawn), "a limb's strike is drawn by the limb: {limb_boxes:?}");
}

/// The blow of this tick, from his conductor: its exit and whether it landed.
fn blow(sim: &mut Platformer2dSimHarness) -> Option<(ambition_content::bosses::gnu_ton::Exit, bool)> {
    let world = sim.world_mut();
    let scholar = world
        .query::<(Entity, &BossConfig)>()
        .iter(world)
        .find(|(_, config)| config.behavior.id == GNU_TON_ID)
        .map(|(entity, _)| entity)?;
    conductor_of(world, scholar)?.blow
}

/// The limb of the blow of this tick, from his conductor: the blow (its arm,
/// or the leg) and whether its fist is in the floor and an opening.
fn blow_limb(sim: &mut Platformer2dSimHarness) -> Option<(ambition_content::bosses::gnu_ton::Blow, bool)> {
    let world = sim.world_mut();
    let scholar = world
        .query::<(Entity, &BossConfig)>()
        .iter(world)
        .find(|(_, config)| config.behavior.id == GNU_TON_ID)
        .map(|(entity, _)| entity)?;
    conductor_of(world, scholar)?.blow_limb
}

/// The far end of the open pair of his blow: the end whose line is not fixed
/// to the giant. Its middle and its normal.
fn far_end(sim: &mut Platformer2dSimHarness) -> Option<(ae::Vec2, ae::Vec2)> {
    use ambition_platformer2d::portal::PlacedPortal;
    use ambition_platformer2d::portal::extension::HeldPortalOf;
    let giant = scene(sim).giant.pos;
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&PlacedPortal, With<HeldPortalOf>>();
    q.iter(world).max_by(|a, b| a.pos.distance(giant).total_cmp(&b.pos.distance(giant))).map(|p| (p.pos, p.normal))
}

/// Jon 2026-10-23: "it shouldn't punch so similarly, it should track where
/// the player is". Over the first blows of the fight, with the player on the
/// floor and then on a perch, each blow comes out where the player is, the
/// first is straight down (it shows the way up), no blow is the one before,
/// a far line is at a slant when its blow needs it, and the giant kicks.
#[test]
fn his_blows_are_aimed_at_the_player_and_none_is_the_one_before() {
    use ambition_content::bosses::gnu_ton::Exit;
    let mut sim = arena();
    untouchable_player(&mut sim);
    let floor_spot = ae::Vec2::new(300.0, 1200.0);
    // The hall has no perches (round 3): off the floor is in the air, held
    // there.
    let perch_spot = ae::Vec2::new(1456.0, 520.0);
    place_player(&mut sim, floor_spot);
    let mut exits: Vec<Exit> = Vec::new();
    let mut slanted = false;
    let mut was_open = false;
    for frame in 0..2400 {
        // The first three blows from the floor, the rest from a perch.
        let spot = if exits.len() < 3 { floor_spot } else { perch_spot };
        if frame % 30 == 0 || exits.len() >= 3 {
            place_player(&mut sim, spot);
        }
        sim.step(AgentAction::default());
        let now = blow(&mut sim);
        if let (Some((exit, _)), false) = (now, was_open) {
            exits.push(exit);
        }
        if let (Some((Exit::Diagonal, _)), Some((_, normal))) = (now, far_end(&mut sim)) {
            slanted |= normal.x.abs() > 0.3 && normal.y.abs() > 0.3;
        }
        was_open = now.is_some();
        if exits.len() >= 6 {
            break;
        }
    }
    assert!(exits.len() >= 5, "the premise: five blows in the time, got {exits:?}");
    assert_eq!(exits[0], Exit::Down, "the first punch is straight down: {exits:?}");
    for pair in exits.windows(2) {
        assert_ne!(pair[0], pair[1], "a blow is the one before it: {exits:?}");
    }
    assert!(exits.iter().any(|e| matches!(e, Exit::Sweep | Exit::Stomp)), "the giant kicks: {exits:?}");
    assert!(exits[3..].iter().any(|e| matches!(e, Exit::Across | Exit::Up | Exit::Diagonal | Exit::Stomp)), "in the air the blows come at the player there: {exits:?}");
    if exits.contains(&Exit::Diagonal) {
        assert!(slanted, "a blow at a slant came out of a line that is not at a slant");
    }
}

/// The kick is a blow through a real pair as the punch is: the hoof (a limb
/// body of its own, which the giant's picture draws) goes into the near line
/// and hurts where it comes out, and its land is the conductor's to feel.
#[test]
fn a_kick_hurts_where_the_hoof_comes_out_of_the_pair() {
    use ambition_platformer2d::portal::PortalTransit;
    let mut sim = arena();
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(300.0, 1200.0));
    step_until(&mut sim, 1500, "the tell of a kick", |sim| scene(sim).performing == Some(("portal_kick", false)));
    touchable_player(&mut sim);
    let before = player(&mut sim).1;
    let mut threaded = false;
    let mut landed = false;
    for _ in 0..90 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        threaded |= world
            .query::<(&Limb, Has<PortalTransit>)>()
            .iter(world)
            .any(|(limb, in_pair)| limb.slot.as_str() == "hoof_right" && in_pair);
        landed |= blow(&mut sim).is_some_and(|(_, landed)| landed);
        if scene(&mut sim).performing != Some(("portal_kick", false)) && scene(&mut sim).performing != Some(("portal_kick", true)) {
            break;
        }
    }
    assert!(threaded, "the hoof went into the near line and was in the pair");
    assert!(player(&mut sim).1 < before, "the player the kick was aimed at was not struck");
    assert!(landed, "the conductor did not feel the kick land");
}

/// Jon 2026-10-24: "is it always with the canvas-right arm? It would be good
/// if both arms could do it." A blow comes from the arm on the player's side
/// of the giant, and once he is hurt the blows come in pairs, one from each
/// arm: from one spot, both arms throw.
#[test]
fn the_training_hammer_boards_the_right_shoulder_and_combinations_use_both_arms() {
    use ambition_content::bosses::gnu_ton::Arm;
    let mut sim = arena();
    untouchable_player(&mut sim);
    let giant = scene(&mut sim).giant.pos;
    let left_spot = ae::Vec2::new(300.0, 1200.0);
    assert!(left_spot.x < giant.x, "the premise: the spot is on the giant's left");
    place_player(&mut sim, left_spot);
    let mut first = None;
    for _ in 0..900 {
        sim.step(AgentAction::default());
        if let Some((blow, _)) = blow_limb(&mut sim).filter(|(blow, _)| blow.arm().is_some()) {
            first = blow.arm();
            break;
        }
    }
    assert_eq!(first, Some(Arm::Right), "the first hammer makes a route to the right shoulder");

    // Hurt, from the same spot: the pairs of blows bring the other arm.
    scholar_health_to(&mut sim, 0.8);
    let mut arms = std::collections::BTreeSet::new();
    let mut was_open = false;
    for frame in 0..3600 {
        if frame % 30 == 0 {
            place_player(&mut sim, left_spot);
        }
        sim.step(AgentAction::default());
        let now = blow_limb(&mut sim);
        if let (Some((blow, _)), false) = (now, was_open) {
            if let Some(arm) = blow.arm() {
                arms.insert(format!("{arm:?}"));
            }
        }
        was_open = now.is_some();
        if arms.len() == 2 {
            break;
        }
    }
    assert_eq!(arms.len(), 2, "from one side both arms throw once he is hurt: {arms:?}");
}

/// Strike the hammer while it is in the floor.
#[test]
fn a_hammer_in_the_floor_does_not_pass_damage_to_the_rider() {
    use ambition_platformer2d::boss_encounter::conduct::mount_of;
    use ambition_platformer2d::sfx::{OwnedSfxMessage, SfxId, SfxMessage};

    let mut sim = arena();
    untouchable_player(&mut sim);
    let spot = ae::Vec2::new(300.0, 1200.0);
    place_player(&mut sim, spot);
    // The first blow is a hammer straight down. Out from under it at its
    // strike, so it goes into the floor and not into the player.
    step_until(&mut sim, 900, "the strike of the first blow", |sim| scene(sim).performing == Some(("portal_punch", true)));
    place_player(&mut sim, ae::Vec2::new(spot.x + 260.0, 1200.0));
    let scholar = gnu_ton_bodies(&mut sim)[0];
    let floor = scene(&mut sim).floor;
    let mut contact = false;
    let mut impact_sounds = Vec::new();
    let mut sounds = sim.world().resource::<Messages<OwnedSfxMessage>>().get_cursor_current();
    step_until(&mut sim, 60, "the hammer's fist in the floor", |sim| {
        let far = far_end(sim).expect("the hammer's open pair").0;
        contact |= mount_of(sim.world(), scholar).unwrap().limbs.iter().any(|limb| {
            limb.slot == "hand_right" && limb.contact.is_some_and(|[x, y]| {
                (x - far.x).abs() < 84.0 && (y - floor).abs() <= 2.0
            })
        });
        for sound in sounds.read(sim.world().resource::<Messages<OwnedSfxMessage>>()) {
            if let SfxMessage::Play { id, .. } = sound.request {
                if [SfxId::new("boss.gnu_ton.blow_floor"), SfxId::new("boss.gnu_ton.stomp")].contains(&id) {
                    assert!(contact, "the hammer sounded before it touched the floor");
                    impact_sounds.push(id);
                }
            }
        }
        blow_limb(sim).is_some_and(|(blow, open)| blow.is_hammer() && open)
    });
    assert_eq!(impact_sounds, [SfxId::new("boss.gnu_ton.blow_floor")]);
    let (far, normal) = far_end(&mut sim).expect("the pair is open");
    assert!(normal.y > 0.5, "the premise: the hammer comes down out of its far line");
    let s = scene(&mut sim);
    // Beside the fist, on the floor, facing it.
    let stand = ae::Vec2::new(far.x + 90.0, s.floor - 30.0);
    assert!(!strike_him_from(&mut sim, stand, -1.0), "a strike against the hammer hurt GNU-ton");
    assert_eq!(scene(&mut sim).scholar_hp, s.scholar_hp);
}

/// The giant walks (round 3: "the mount should be able to move around the
/// room"): between its blows it comes on at a player far from it, and its
/// rider goes with it.
#[test]
fn the_giant_walks_to_a_player_far_from_it_between_blows() {
    let mut sim = arena();
    untouchable_player(&mut sim);
    let start = scene(&mut sim);
    let far = ae::Vec2::new(start.giant.pos.x - 760.0, 1200.0);
    let mut walked = false;
    let mut moved = 0.0_f32;
    for frame in 0..600 {
        if frame % 20 == 0 {
            place_player(&mut sim, far);
        }
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        let scholar = world
            .query::<(Entity, &BossConfig)>()
            .iter(world)
            .find(|(_, config)| config.behavior.id == GNU_TON_ID)
            .map(|(entity, _)| entity)
            .unwrap();
        walked |= conductor_of(world, scholar).is_some_and(|view| view.walk_to.is_some());
        let s = scene(&mut sim);
        moved = moved.max(start.giant.pos.x - s.giant.pos.x);
        if walked && moved > 120.0 {
            // Its rider goes with it: he is on its shoulder.
            let saddle = s.giant.pos + ae::Vec2::new(256.0, -232.05 - s.scholar.size().y * 0.5);
            assert!(s.scholar.pos.distance(saddle) < 40.0, "he rides it: {:?} {saddle:?} (the giant at {:?}, frame {frame})", s.scholar.pos, s.giant.pos);
            return;
        }
    }
    panic!("the giant did not walk to the player far from it: walked {walked}, moved {moved}");
}

/// Two blows that meet (round 3, Newton's third law): a blow on the fist as
/// it comes out of the far line, before it hurts, sends it back into its
/// GNU2's body and its encounter's phase.
fn gnu2(sim: &mut Platformer2dSimHarness) -> (ae::BodyKinematics, ambition_platformer2d::boss_encounter::BossEncounterPhase, i32) {
    let world = sim.world_mut();
    let mut q = world.query::<(&BossConfig, &ae::BodyKinematics, &ambition_platformer2d::boss_encounter::BossEncounter, &BodyHealth)>();
    q.iter(world)
        .find(|(config, ..)| config.behavior.id == "gnu2")
        .map(|(_, kin, encounter, health)| (kin.clone(), encounter.encounter_phase(), health.current()))
        .expect("GNU2 is in the arena")
}

/// ⭐ GNUTON-GNU2-FINALE. GNU2 sleeps in its cell under the hall's floor
/// while he fights. In the beat before his enrage he calls it; at his
/// enrage it wakes, opens a pair of portals (one in the cell's wall, one in
/// the hall's west wall), and walks through it into the hall, on the hall's
/// floor, upright. The pair closes behind it, and it fights beside him as
/// his escort: unhit and with no bar of its own.
#[test]
fn at_his_enrage_gnu2_walks_into_the_hall_through_its_pair() {
    gnu2_entrance_and_pursuit(ARENA);
}

#[test]
fn in_science_gnu2_walks_into_the_hall_and_carries_the_scholar() {
    gnu2_entrance_and_pursuit("gnu_ton_shoulders");
}

fn gnu2_entrance_and_pursuit(room: &str) {
    use ambition_platformer2d::boss_encounter::BossEncounterPhase;
    use ambition_platformer2d::characters::actor::LimbBondStart;
    use ambition_platformer2d::portal::extension::HeldPortalOf;
    let mut sim = arena_in(room);
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(900.0, 1200.0));
    scholar_health_to(&mut sim, 0.5);
    step_until(&mut sim, 600, "the clamp has connected both fists", |sim| {
        let world = sim.world_mut();
        world.query::<(&Limb, &LimbBondStart)>().iter(world)
            .filter(|(limb, bond)| is_fist(limb) && bond.0.is_some()).count() == 2
    });
    let floor = scene(&mut sim).floor;
    let (asleep, phase, _) = gnu2(&mut sim);
    assert_eq!(phase, BossEncounterPhase::Dormant, "the premise: GNU2 sleeps while he fights");
    assert!(asleep.pos.y - asleep.size().y * 0.5 > floor, "the premise: its cell is under the floor: {:?} {:?} floor {floor}", asleep.pos, asleep.size());
    scholar_health_to(&mut sim, 0.2);
    let held = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query_filtered::<(), With<HeldPortalOf>>().iter(world).count()
    };
    let mut opened = false;
    step_until(&mut sim, 60 * 20, "GNU2 in the hall", |sim| {
        // Its pair is two lines more than his own pairs hold.
        opened |= gnu2(sim).1 != BossEncounterPhase::Dormant && held(sim) >= 2;
        let (kin, ..) = gnu2(sim);
        over_floor(&kin, floor) && kin.pos.x - kin.size().x * 0.5 > 32.0
    });
    assert!(opened, "it came through a pair it opened");
    // Wholly in the hall, it closes its pair, and walks the hall's floor.
    step_until(&mut sim, 60 * 6, "GNU2 clear of the wall", |sim| {
        let (kin, ..) = gnu2(sim);
        kin.pos.x - kin.size().x * 0.5 > 64.0
    });
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    let (kin, phase, before) = gnu2(&mut sim);
    assert!(over_floor(&kin, floor), "it stands on the hall's floor: {:?}", kin.pos);
    assert_ne!(phase, BossEncounterPhase::Dormant);
    // Upright: the cell's end faces west and the hall's faces east, so the
    // game's Rotation convention carries it through by the identity. Two
    // ends facing the same way turned it on its back.
    assert!(
        !kin.material.reflected() && kin.material.render_angle().abs() < 1e-3,
        "it comes into the hall upright: {:?}",
        kin.material
    );
    // It escorts him (`escort`): no hit lands on it, and it is not the
    // fight, so it takes no health bar.
    let world = sim.world_mut();
    let mut q = world.query::<(Entity, &BossConfig, &ambition_platformer2d::boss_encounter::BossEncounter, &FeatureId, Option<&BackLedge>)>();
    let (escort_body, invulnerable, id, back) = q
        .iter(world)
        .find(|(_, config, ..)| config.behavior.id == "gnu2")
        .map(|(body, _, status, id, back)| (body, status.encounter.as_ref().is_some_and(|state| state.boss_invulnerable()), id.as_str().to_string(), back))
        .expect("GNU2");
    assert_eq!(back.expect("GNU2's body has the standing surfaces of its character").drawn_lines(&kin, true).count(), 2);
    assert!(invulnerable, "its health stands at {before}: no hit lands on an escort");
    let fought = world.resource::<ambition_platformer2d::sim_view::BossRenderIndex>().get(&id).map(|view| view.fighting);
    assert_eq!(fought, Some(false), "an escort is not the fight and shows no bar");

    let scholar = world.query::<(Entity, &BossConfig)>().iter(world)
        .find_map(|(e, config)| (config.behavior.id == GNU_TON_ID).then_some(e)).unwrap();
    gnu2_portal_punch_hits(&mut sim, escort_body, floor);
    // In the enrage the shared fighter keeps the scholar: a player beside him
    // on the giant's back meets his fighter moves, not a scripted escape.
    // Scripted beats (eureka, a return to the giant) still take him.
    let mut fighter_ticks = 0;
    let mut free_ticks = 0;
    let mut swings = 0;
    for _ in 0..600 {
        let s = scene(&mut sim);
        let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
        place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 43.0, back.min.y - 40.0));
        sim.step(AgentAction::default());
        swings += usize::from(his_guard_and_move(&mut sim).1.is_some_and(|name| name.starts_with("gnu_duel_")));
        let view = conductor_of(sim.world(), scholar).expect("his conductor");
        let scripted = view.reels || view.performing.is_some_and(|(mv, _)| mv.key() == "eureka");
        free_ticks += usize::from(!scripted);
        fighter_ticks += usize::from(
            !scripted && sim.world().get::<ambition_platformer2d::boss_encounter::ConductedSequence>(scholar).is_some(),
        );
    }
    assert!(free_ticks > 200, "the premise: most of the window has no scripted beat ({free_ticks} of 600 ticks)");
    assert!(fighter_ticks * 10 > free_ticks * 8,
        "outside scripted beats the shared fighter held him for {fighter_ticks} of {free_ticks} enrage ticks");
    assert!(swings > 0, "he made no fighter move against a player beside him");
}

fn gnu2_portal_punch_hits(sim: &mut Platformer2dSimHarness, escort: Entity, floor: f32) {
    use ambition_platformer2d::combat::{HitEvent, HitTarget};
    use ambition_platformer2d::portal::{PlacedPortal, PortalTransit, extension::HeldPortalPairs};
    use bevy::ecs::message::MessageCursor;
    let world = sim.world_mut();
    let victim = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    let hands: Vec<_> = world.get::<LimbRig>(escort).expect("GNU2 has the rig for its own arms")
        .limbs.values().copied().collect();
    let floor_y = floor - world.get::<ae::BodyKinematics>(victim).unwrap().size().y * 0.5;
    let pair = |sim: &Platformer2dSimHarness| {
        let world = sim.world();
        world.get::<HeldPortalPairs>(escort)?.0.iter()
            .find(|pair| world.get::<PlacedPortal>(pair.ends[1]).is_some_and(|portal| portal.normal.y > 0.5))
            .map(|pair| pair.ends)
    };
    let mut outlet = None;
    for _ in 0..850 {
        let body = sim.world().get::<ae::BodyKinematics>(escort).unwrap();
        place_player(sim, ae::Vec2::new((body.pos.x + 510.0).min(2580.0), floor_y));
        sim.step(AgentAction::default());
        outlet = pair(sim).and_then(|ends| sim.world().get::<PlacedPortal>(ends[1]).map(|portal| portal.pos));
        if outlet.is_some() { break; }
    }
    let outlet = outlet.expect("GNU2 opens a separate punch pair");
    place_player(sim, ae::Vec2::new(outlet.x, floor_y));
    touchable_player(sim);
    let mut hits = MessageCursor::<HitEvent>::default();
    let mut threaded = false;
    let mut trace = Vec::new();
    for tick in 0..125 {
        sim.step(AgentAction::default());
        let world = sim.world();
        let near = pair(sim).and_then(|ends| world.get::<PlacedPortal>(ends[0])).map(|portal| portal.channel);
        threaded |= hands.iter().any(|&hand| world.get::<PortalTransit>(hand).is_some_and(|state| Some(state.straddling) == near));
        if tick % 8 == 0 {
            let positions: Vec<_> = hands.iter().map(|&hand| {
                let kin = world.get::<ae::BodyKinematics>(hand).unwrap();
                (kin.pos, kin.vel, kin.size(), world.get::<PortalTransit>(hand).map(|state| state.straddling))
            }).collect();
            let portals = pair(sim).map(|ends| ends.map(|portal| world.get::<PlacedPortal>(portal).map(|p| (p.pos, p.normal, p.half_length, p.channel))));
            let player = world.get::<ae::BodyKinematics>(victim).unwrap().pos;
            trace.push((tick, player, positions, portals));
        }
        if hits.read(world.resource::<Messages<HitEvent>>()).any(|hit| hit.target == HitTarget::Body(victim)
            && hit.attacker.is_some_and(|attacker| hands.contains(&attacker))) {
            assert!(threaded, "GNU2's hand is carried through its own pair");
            untouchable_player(sim);
            return;
        }
    }
    panic!("GNU2's punch missed a player under its outlet {outlet:?}; threaded: {threaded}; trace: {trace:?}");
}

/// The scholar's drawn row and its clock, when one is pinned.
fn rider_pin(sim: &mut Platformer2dSimHarness) -> Option<(String, f32)> {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let world = sim.world_mut();
    world
        .query::<(&BossConfig, &PinnedRow)>()
        .iter(world)
        .find(|(config, _)| config.behavior.id == GNU_TON_ID)
        .and_then(|(_, pin)| pin.is_pinned().then(|| (pin.rows.first().cloned().unwrap_or_default(), pin.elapsed)))
}

/// GNU-MOTION-PARTS, the first measurement: is the giant's motion smooth, and
/// if not, which of its parts steps? Twenty seconds of the fight with a
/// player who cannot be hurt, recording each frame the giant's body, the row
/// it is drawn in and that row's clock, the scholar on its back (and his own
/// row) and its two fists. Prints the frames where something jumps. Not a
/// contract: the fight's pattern decides what happens in the window.
///
/// Three runs: phase 1; phase 2 (its arms free, `free_fists`); and phase 3,
/// the scholar brought to a fifth of his health, so he calls GNU2 and the
/// two giants fight on in the hall.
#[test]
#[ignore = "measurement: prints the giant's motion discontinuities; run with --ignored --nocapture"]
fn how_the_giant_moves_frame_by_frame() {
    giant_motion("phase 1", arena());
    giant_motion("phase 2", arena_with_free_fists());
    let mut sim = arena_with_free_fists();
    scholar_health_to(&mut sim, 0.2);
    giant_motion("phase 3", sim);
}

fn giant_motion(label: &str, mut sim: Platformer2dSimHarness) {
    struct Frame {
        pos: ae::Vec2,
        vel: ae::Vec2,
        facing: f32,
        row: String,
        clock: f32,
        rider: ae::Vec2,
        fists: Vec<ae::Vec2>,
        performing: Option<String>,
        rider_row: Option<(String, f32)>,
        /// Each fist in the world: position and velocity.
        fists_at: Vec<(ae::Vec2, ae::Vec2)>,
    }
    untouchable_player(&mut sim);
    let dt = 1.0 / 60.0;
    let mut frames: Vec<Frame> = Vec::new();
    // It walks to a mark when the player is under it or far from it
    // (`choreography::stride::mark`): stand the player far, under, far on the
    // other side and under again, five seconds each, so it walks and stops.
    let floor = scene(&mut sim).floor;
    for i in 0..60 * 20 {
        if i % (60 * 5) == 0 {
            let giant = scene(&mut sim).giant.pos.x;
            let offset = [-700.0, 0.0, 700.0, 0.0][i / (60 * 5)];
            place_player(&mut sim, ae::Vec2::new(giant + offset, floor - 30.0));
        }
        sim.step(AgentAction::default());
        let s = scene(&mut sim);
        let pin = giant_pin(&mut sim);
        frames.push(Frame {
            pos: s.giant.pos,
            vel: s.giant.vel,
            facing: s.giant.facing,
            row: pin.as_ref().and_then(|(rows, _, _)| rows.first().cloned()).unwrap_or_else(|| "(unpinned)".into()),
            clock: pin.map_or(-1.0, |(_, clock, _)| clock),
            rider: s.scholar.pos - s.giant.pos,
            fists: fists_by_hand(&mut sim).iter().map(|kin| kin.pos - s.giant.pos).collect(),
            performing: s.performing.map(|(key, striking)| format!("{key}{}", if striking { "!" } else { "" })),
            rider_row: rider_pin(&mut sim),
            fists_at: fists_by_hand(&mut sim).iter().map(|kin| (kin.pos, kin.vel)).collect(),
        });
    }
    let mut events: Vec<(usize, String)> = Vec::new();
    let mut walked = 0.0f32;
    let mut walk_clock = 0.0f32;
    for (i, pair) in frames.windows(2).enumerate() {
        let (a, b) = (&pair[0], &pair[1]);
        let at = i + 1;
        let moved = b.pos - a.pos;
        // The body moved by more than its velocity says (a teleport or a snap).
        let expected = b.vel * dt;
        if (moved - expected).length() > 2.0 {
            events.push((at, format!("body moved {moved:?}, velocity says {expected:?}")));
        }
        if (b.vel.x - a.vel.x).abs() > 120.0 {
            events.push((at, format!("velocity x {:.0} -> {:.0}", a.vel.x, b.vel.x)));
        }
        if b.facing != a.facing {
            events.push((at, format!("turned {} -> {}", a.facing, b.facing)));
        }
        if b.row != a.row {
            events.push((at, format!("row {} ({:.2}s) -> {} ({:.2}s)", a.row, a.clock, b.row, b.clock)));
        } else if b.clock + 1e-4 < a.clock {
            events.push((at, format!("row {} clock went back {:.3} -> {:.3}", b.row, a.clock, b.clock)));
        } else if (b.clock - a.clock - dt).abs() > 1e-3 && b.clock >= 0.0 {
            events.push((at, format!("row {} clock stepped {:.3}, not {dt:.3}", b.row, b.clock - a.clock)));
        }
        match (&a.rider_row, &b.rider_row) {
            (Some((ra, ca)), Some((rb, cb))) if ra == rb => {
                if cb + 1e-4 < *ca {
                    events.push((at, format!("rider row {rb} clock went back {ca:.3} -> {cb:.3}")));
                } else if (cb - ca - dt).abs() > 1e-3 {
                    events.push((at, format!("rider row {rb} clock stepped {:.3}, not {dt:.3}", cb - ca)));
                }
            }
            (ra, rb) if ra.as_ref().map(|r| &r.0) != rb.as_ref().map(|r| &r.0) => {
                events.push((at, format!("rider row {ra:?} -> {rb:?}")));
            }
            _ => {}
        }
        if (b.rider - a.rider).length() > 6.0 {
            events.push((at, format!("rider moved {:?} on the giant", b.rider - a.rider)));
        }
        for (k, ((_, _), (pb, vb))) in a.fists_at.iter().zip(&b.fists_at).enumerate() {
            let moved = *pb - a.fists_at[k].0;
            if (moved - *vb * dt).length() > 2.0 {
                events.push((at, format!("fist {k} moved {moved:?}, its velocity says {:?}", *vb * dt)));
            }
        }
        for (k, (fa, fb)) in a.fists.iter().zip(&b.fists).enumerate() {
            if (*fb - *fa).length() > 40.0 {
                events.push((at, format!("fist {k} moved {:?} on the giant", *fb - *fa)));
            }
        }
        if b.row.contains("walk") && b.row == a.row && b.clock > a.clock {
            walked += moved.x.abs();
            walk_clock += b.clock - a.clock;
        }
    }
    println!("[gnu] {label}: {} frames; {} events", frames.len(), events.len());
    if walk_clock > 0.0 {
        println!("[gnu] walking rows: {walked:.0} px over {walk_clock:.2} s of row clock = {:.0} px per row second", walked / walk_clock);
    }
    // Each walk: how far the body went against how far the row's clock says
    // the hooves stepped, and its speed as it starts and after it ends.
    let mut i = 0;
    while i < frames.len() {
        if !frames[i].row.contains("walk") {
            i += 1;
            continue;
        }
        let start = i;
        while i < frames.len() && frames[i].row == frames[start].row {
            i += 1;
        }
        let seg = &frames[start..i];
        let dist = (seg[seg.len() - 1].pos.x - seg[0].pos.x).abs();
        let clock = seg[seg.len() - 1].clock - seg[0].clock;
        let speeds: Vec<String> = seg.iter().take(6).map(|f| format!("{:.0}", f.vel.x)).collect();
        let after: Vec<String> = frames[i..frames.len().min(i + 6)].iter().map(|f| format!("{:.0}", f.vel.x)).collect();
        println!(
            "[gnu] walk f{start}..f{i} {}: {} frames, body {dist:.0} px, row clock {clock:.2} s ({:.0} px/s), speed at start [{}], after [{}]",
            seg[0].row,
            seg.len(),
            if clock > 0.0 { dist / clock } else { 0.0 },
            speeds.join(" "),
            after.join(" ")
        );
    }
    let rows: std::collections::BTreeSet<_> = frames.iter().map(|f| f.row.as_str()).collect();
    println!("[gnu] rows drawn: {rows:?}");
    let rider_rows: std::collections::BTreeSet<_> =
        frames.iter().map(|f| f.rider_row.as_ref().map_or("(unpinned)", |r| r.0.as_str())).collect();
    println!("[gnu] rider rows drawn: {rider_rows:?}");
    for (at, what) in &events {
        let f = &frames[*at];
        println!("[gnu] f{at:4} {:<14} {:<26} {what}", f.performing.as_deref().unwrap_or("-"), f.row);
    }
    // Around each frame the body moved other than its velocity said: the
    // body's position and velocity, frame by frame.
    let stepped: std::collections::BTreeSet<usize> =
        events.iter().filter(|(_, what)| what.starts_with("body moved")).map(|(at, _)| *at).collect();
    let mut shown = std::collections::BTreeSet::new();
    for at in &stepped {
        for k in at.saturating_sub(3)..(at + 4).min(frames.len()) {
            if shown.insert(k) {
                let f = &frames[k];
                println!("[gnu-body] f{k:4} {:<10} pos ({:.2}, {:.2}) vel ({:.2}, {:.2})", f.row, f.pos.x, f.pos.y, f.vel.x, f.vel.y);
            }
        }
    }
}


fn gnu_ton_multiple_path_scene() -> (Platformer2dSimHarness, Vec<(Entity, Limb, ae::BodyKinematics,
    ambition_platformer2d::platformer::lifecycle::InRoomInstance)>) {
    use ambition_platformer2d::characters::actor::LimbBondStart;
    use ambition_platformer2d::portal::{PlacedPortal, PortalChannel, PortalChannelColor, PortalHost,
        PortalConvention, PortalTuning, EditablePortalTuning, PortalGeometry};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    let options = crate::common::sandbox_options().with_required_start_room(ARENA)
        .with_sync_test_rollback_settings(4, 10);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    for _ in 0..ARRIVED { sim.step(AgentAction::default()); }
    let mut sim = free_fists(sim);
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(400.0, 1200.0));
    sim.rebase_rollback_history().unwrap();
    step_until(&mut sim, 600, "two detached fists clear of each other", |sim| {
        let world = sim.world_mut();
        let fists: Vec<_> = world.query::<(&Limb, &ae::BodyKinematics, &LimbBondStart)>().iter(world)
            .filter(|(limb, _, bond)| is_fist(limb) && bond.0.is_some()).map(|(_, kin, _)| *kin).collect();
        fists.len() == 2 && (fists[0].pos.x - fists[1].pos.x).abs()
            > (fists[0].half_extent().x + fists[1].half_extent().x) * 2.0
    });
    let fists: Vec<_> = {
        let world = sim.world_mut();
        let mount = scholar_mount(world);
        let mut rows: Vec<_> = world.query::<(Entity, &Limb, &ae::BodyKinematics, &InRoomInstance)>()
            .iter(world).filter(|(_, limb, ..)| limb.of == mount && is_fist(limb))
            .map(|(entity, limb, kin, room)| (entity, limb.clone(), *kin, *room)).collect();
        rows.sort_by_key(|(_, limb, ..)| limb.slot.as_str().to_owned());
        rows
    };
    assert_eq!(fists.len(), 2);
    assert_eq!(fists[0].1.of, fists[1].1.of);
    let world = sim.world_mut();
    {
        let mut tuning = world.resource_mut::<PortalTuning>();
        tuning.convention_override = Some(PortalConvention::Reflection);
        tuning.geometry = PortalGeometry::Composed { max_hops: 4, max_pieces: 64, max_scale_exponent: 32 };
    }
    let tuning = *world.resource::<PortalTuning>();
    world.resource_mut::<EditablePortalTuning>().convention_override = tuning.convention_override;
    world.resource_mut::<EditablePortalTuning>().geometry = tuning.geometry;
    let channel = |index| PortalChannel::Authored(PortalChannelColor::Indexed(index));
    let mut add = |index, at, normal, half, room| {
        let mut portal = PlacedPortal::fixed(channel(index), at, normal, half).unwrap();
        portal.host = PortalHost::Static;
        world.spawn((portal, room));
    };
    for (index, (_, _, kin, room)) in fists.iter().enumerate() {
        let half = kin.half_extent().x * 1.5;
        let scale = if index == 0 { 0.5 } else { 2.0 };
        add(100 + index as u8 * 2, kin.pos + Vec2::Y * kin.half_extent().y * 0.5, -Vec2::Y, half, *room);
        add(101 + index as u8 * 2, Vec2::new(400.0 + index as f32 * 400.0, 200.0), Vec2::Y, half * scale, *room);
        if index == 0 {
            add(104, Vec2::new(400.0, 201.0), -Vec2::Y, half * 0.5, *room);
            add(105, Vec2::new(400.0, 400.0), Vec2::Y, half * 0.5, *room);
            add(106, Vec2::new(400.0, 401.0), -Vec2::Y, half * 0.5, *room);
            add(107, Vec2::new(400.0, 600.0), Vec2::Y, half * 0.5, *room);
        }
    }
    sim.rebase_rollback_history().unwrap();
    for _ in 0..3 { sim.step(AgentAction::default()); }
    (sim, fists)
}

#[test]
fn both_gnu_ton_fists_keep_their_owner_through_scaled_pairs_and_a_third_cut() {
    use ambition_platformer2d::portal::{PortalTransit, PortalChannel, PortalChannelColor};
    use ambition_platformer2d::engine_core::frame::thread::MaterialPrimitive;
    use ambition_platformer2d::platformer::body::geometry::BodyGeometry;
    let (mut sim, fists) = gnu_ton_multiple_path_scene();
    let channel = |index| PortalChannel::Authored(PortalChannelColor::Indexed(index));
    for (index, (entity, original, _, room)) in fists.iter().enumerate() {
        let world = sim.world();
        assert_eq!(world.get::<Limb>(*entity).unwrap().of, original.of);
        assert_eq!(world.get::<PortalTransit>(*entity).unwrap().straddling, channel(100 + index as u8 * 2), "initial fists: {fists:?}");
        let kin = world.get::<ae::BodyKinematics>(*entity).unwrap();
        let domain = kin.canonical_material().unwrap();
        let pieces = world.resource::<BodyGeometry>().body_pieces(
            MaterialPrimitive { domain: &domain, to_world: kin.material_map().unwrap() }, *entity, Some(room.0)).unwrap();
        let expected_hops = if index == 0 { 3 } else { 1 };
        let far = pieces.iter().find(|piece| piece.path.len() == expected_hops).expect("the fist reaches its final exit");
        let map = far.path_transform().unwrap();
        assert_eq!(map.scale(), if index == 0 { 0.5 } else { 2.0 });
        assert!(map.reflected());
    }
    let world = sim.world_mut();
    let mount = fists[0].1.of;
    assert_eq!(world.query::<&Limb>().iter(world).filter(|limb| limb.of == mount && is_fist(limb)).count(), 2);
}


/// Jon, 2026-11-11: "gnuton-scholar uses death animation when going through
/// doors instead of having a door transition animation." Beaten down in his
/// prelude room, GNU-ton runs to the door of his hall and goes through it
/// as a body goes through a door (its passage plays: the door opens, he
/// walks into its dark), and only when he is through does he leave the
/// room, with no death row.
///
/// On demand (Jon, 2026-11-11: unlikely to regress, not worth every run).
#[test]
#[ignore = "on demand: run with --ignored when GNU-ton's prelude changes"]
fn beaten_in_his_prelude_gnu_ton_leaves_by_the_door_and_does_not_die() {
    use ambition_platformer2d::combat::components::{ActorIdentity, DeathBeat};
    use ambition_platformer2d::session::rooms::passage::{PassageKind, ZonePassage};
    use ambition_platformer2d::vfx::vfx::{VfxInRoom, VfxMessage};
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room("gnu_ton_approach");
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the approach builds headlessly");
    untouchable_player(&mut sim);
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let duelist = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query::<(Entity, &ActorIdentity)>();
        q.iter(world).find(|(_, id)| id.name == "GNU-ton").map(|(e, _)| e)
    };
    let him = duelist(&mut sim).expect("the prelude room has its GNU-ton");
    let placement = sim.world().get::<ActorIdentity>(him).expect("he has an identity").id.clone();
    {
        let mut health = sim.world_mut().get_mut::<BodyHealth>(him).expect("he has health");
        let beaten = health.max() - (health.max() as f32 * 0.25).ceil() as i32;
        health.damage(beaten);
    }
    let mut passage_from = None;
    let mut gone_at = None;
    let mut death_row = 0.0f32;
    let mut said = Vec::new();
    for tick in 0..60 * 12 {
        sim.step(AgentAction::default());
        let world = sim.world();
        said.extend(world.resource::<bevy::prelude::Messages<VfxInRoom>>().iter_current_update_messages()
            .filter_map(|message| match &message.vfx {
                VfxMessage::SpeechBubble { text, .. } => Some(text.clone()),
                _ => None,
            }));
        let Ok(entity) = world.get_entity(him) else {
            gone_at = Some(tick);
            break;
        };
        assert!(entity.get::<BodyHealth>().is_some_and(|h| h.alive()), "he died on his way out, at tick {tick}");
        if passage_from.is_none() && entity.contains::<ZonePassage>() {
            passage_from = Some(tick);
        }
        if let Some(beat) = entity.get::<DeathBeat>().filter(|beat| beat.since_s.is_some()) {
            death_row = death_row.max(beat.row_s);
        }
    }
    let passage_from = passage_from.expect("he did not go through the door: no passage played");
    let gone_at = gone_at.expect("he never left the room");
    assert_eq!(said, ["Enough! A body in motion... stays in MOTION!", "To the gnu!"], "his lines as he runs and at the door");
    let walk_in = (ZonePassage::entering_s(PassageKind::Door) * 60.0) as i32 - 1;
    assert!(
        gone_at as i32 - passage_from as i32 >= walk_in,
        "he left at tick {gone_at}, before the door's passage ({passage_from} + {walk_in}) had played"
    );
    assert_eq!(death_row, 0.0, "going through the door played a death row");
    // Gone for good: the room does not build him again.
    for _ in 0..2 {
        sim.step(AgentAction::default());
    }
    let save = sim.world().resource::<ambition_platformer2d::session::AmbitionGameSave>();
    assert!(save.data().flags().iter().any(|flag| flag.on && flag.id.contains(placement.as_str())),
        "nothing records that {placement} is gone");
}

/// Under the shared fighter he is drawn as a fighter body is (the
/// maintainer, 2026-12-09: "a relatively limited repertoire of fighting
/// animations"). His pin is the move he plays, on its phase; else the rows
/// the actor road draws his body in. The boss's slot rows (`rest`, `invoke`)
/// are not what he is drawn in.
#[test]
fn under_the_shared_fighter_he_is_drawn_in_what_his_body_does() {
    use ambition_platformer2d::characters::actor::LimbBondStart;
    use ambition_platformer2d::combat::moveset::MovePlayback;
    use ambition_platformer2d::sim_view::ACTOR_ROAD_WRITER;
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let mut sim = arena();
    untouchable_player(&mut sim);
    place_player(&mut sim, ae::Vec2::new(900.0, 1200.0));
    scholar_health_to(&mut sim, 0.5);
    step_until(&mut sim, 600, "the clamp has connected both fists", |sim| {
        let world = sim.world_mut();
        world.query::<(&Limb, &LimbBondStart)>().iter(world)
            .filter(|(limb, bond)| is_fist(limb) && bond.0.is_some()).count() == 2
    });
    let scholar = gnu_ton_bodies(&mut sim)[0];
    let fighter = |sim: &Platformer2dSimHarness| {
        sim.world().get::<ambition_platformer2d::boss_encounter::ConductedSequence>(scholar).is_some()
    };
    let mut fighter_ticks = 0;
    let mut heads = std::collections::BTreeSet::new();
    let (mut moves_drawn, mut bodies_drawn) = (0, 0);
    for tick in 0..60 * 30 {
        // Beside him on the back for four seconds, then away for four: he
        // strikes, and he moves.
        if !fighter(&sim) || (tick / 240) % 2 == 0 {
            let s = scene(&mut sim);
            let back = s.giant_back.aabb(&s.giant, s.giant_unmirrored);
            place_player(&mut sim, ae::Vec2::new(s.scholar.pos.x - 43.0, back.min.y - 40.0));
        }
        sim.step(AgentAction::default());
        if !fighter(&sim) || conductor_of(sim.world(), scholar).is_some_and(|view| view.reels) {
            continue;
        }
        fighter_ticks += 1;
        let world = sim.world();
        let pin = world.get::<PinnedRow>(scholar).expect("his pin").clone();
        assert!(pin.is_pinned(), "tick {tick}: under the fighter he was drawn in a slot row of the boss sheet");
        heads.insert(pin.rows[0].clone());
        match world.get::<MovePlayback>(scholar).filter(|pb| !pb.settled()) {
            Some(playback) => {
                assert_eq!(pin.rows[0], playback.spec.clip.clip, "tick {tick}: his move {} is not drawn", playback.spec.id);
                assert!(pin.phase && (pin.elapsed - playback.phase()).abs() < 1e-4, "tick {tick}: his move is not drawn on its phase");
                moves_drawn += 1;
            }
            None => {
                assert!(pin.written_by(ACTOR_ROAD_WRITER), "tick {tick}: with no move he was drawn in {:?}, not by the actor road", pin.rows);
                bodies_drawn += 1;
            }
        }
    }
    assert!(fighter_ticks > 300, "the premise: the shared fighter held him ({fighter_ticks} ticks)");
    assert!(moves_drawn > 0 && bodies_drawn > 0, "the premise: he struck ({moves_drawn}) and moved ({bodies_drawn})");
    assert!(heads.len() >= 4 && heads.iter().any(|row| row == "jump" || row == "fall"),
        "under the fighter he was drawn in only {heads:?}");
}
