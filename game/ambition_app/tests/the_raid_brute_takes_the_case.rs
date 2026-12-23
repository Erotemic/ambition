#![cfg(feature = "rl_sim")]
//! Scout fights the workshop raiders. The surviving brute wounds Garrett with a
//! bomb and leaves with the case from the bench.

use ambition_app::rl_sim::AmbitionSim as _;
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::components::{ActorAggression, Grudge};
use ambition_platformer2d::engine_core::{BodyClusterQueryData, BodyKinematics, Vec2};
use ambition_platformer2d::engine_core::movement::{transit_body, MotionModel, TransitVelocity};
use ambition_platformer2d::held_items::ItemCustody;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::{Entity, World};

use crate::common::walk::{rest_for_the_night, through_the_raid, walk_through, Pad, Press, Walker as _};
use crate::common::{base, fixed_60hz_room_options};

/// Live and fallen bodies of `character`.
fn bodies_of(world: &mut World, character: &str) -> (usize, usize) {
    let mut bodies = world.query::<(
        &ambition_platformer2d::characters::actor::CharacterForm,
        Option<&ambition_platformer2d::characters::actor::BodyHealth>,
    )>();
    let mut live = 0;
    let mut fallen = 0;
    for (form, health) in bodies.iter(world) {
        if form.id() != character {
            continue;
        }
        if health.is_none_or(|health| health.health.current > 0) {
            live += 1;
        } else {
            fallen += 1;
        }
    }
    (live, fallen)
}

fn flag(world: &World, id: &str) -> bool {
    world.resource::<AmbitionGameSave>().data().flag(id)
}

/// The bomb the brute's scene bound (`brute_bomb`, the one he drew from his
/// pouch) is in flight. Another bomb is not this one.
fn a_bomb_flies(world: &mut World) -> bool {
    use ambition_platformer2d::held_items::ReleasedAs;
    let bound: Vec<SimId> = world
        .resource::<ambition_platformer2d::cutscene::ActiveCutscene>()
        .iter()
        .filter_map(|scene| scene.role("brute_bomb"))
        .map(|id| SimId::from_snapshot(id.to_owned()))
        .collect();
    let mut items = world.query::<(&SimId, &ReleasedAs)>();
    items.iter(world).any(|(id, _)| bound.contains(id))
}

fn cases(world: &mut World) -> Vec<(ItemCustody, Vec2)> {
    let case = SimId::placement("intro_bench_case");
    world.query::<(&SimId, &ItemCustody, &BodyKinematics)>()
        .iter(world).filter(|(id, _, _)| **id == case)
        .map(|(_, custody, body)| (*custody, body.pos)).collect()
}

struct Watching<'a, 'b> {
    pad: &'a mut Pad<'b>,
    skip: bool,
    skipped: bool,
    thrown_at: Option<i32>,
    after: i32,
    carried: bool,
    warning_ticks: u32,
    rewinding: bool,
    dennis_starts_behind_brute: bool,
    staging_health: Option<i32>,
    struck_pair: bool,
}

/// The brute's scene, if it plays: whether its presentation is skipped.
fn brute_scene(world: &World) -> Option<bool> {
    world
        .resource::<ambition_platformer2d::cutscene::ActiveCutscene>()
        .iter()
        .find(|playing| playing.runtime.script.id == "intro_brute_takes_the_case")
        .map(|playing| playing.runtime.skipping)
}

// Send both lethal hits before the damage system runs. Keep the escort alive
// so that the same run also exercises the retreat.
fn strike_pair(world: &mut World) -> bool {
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    let pair: Vec<_> = world.query::<(Entity, &CharacterForm, &BodyKinematics, &BodyHealth)>()
        .iter(world).filter(|(_, form, _, health)| form.id() == "npc_raid_brute" && health.alive())
        .map(|(body, _, kin, _)| (body, kin.aabb())).collect();
    if pair.len() != 2 {
        return false;
    }
    assert_eq!(bodies_of(world, "npc_lab_raider"), (3, 3));
    for (body, volume) in pair {
        world.write_message(HitEvent {
            origin: None, properties: Default::default(), contact: None, volume: volume.into(),
            pieces: Vec::new(), damage: 100, source: HitSource::Melee, attacker: None, room: None,
            target: HitTarget::Body(body), mode: HitMode::Knockback, knockback: None, status: None,
            ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
        });
    }
    true
}

fn put_dennis_behind_the_brute(world: &mut World) {
    // Garrett can fight the brute before the scene. Start the scene in contact
    // range, with the brute still able to target him.
    let mut dennis = None;
    let mut brute = None;
    let mut bodies = world.query::<(Entity, &CharacterForm, BodyClusterQueryData, &mut MotionModel, &BodyHealth)>();
    for (entity, form, mut body, mut model, health) in bodies.iter_mut(world) {
        if !health.alive() { continue; }
        let x = match form.id() {
            "npc_raid_brute" => { brute = Some(entity); 1300.0 }
            "npc_creator" => { dennis = Some(entity); 1318.0 }
            // An outward hit from the left would send Scout through the lane exit.
            "player_robot_v3" => 1850.0,
            _ => continue,
        };
        let at = Vec2::new(x, 1120.0 - body.kinematics.size().y * 0.5);
        transit_body(&mut model, &mut body.as_clusters_mut(), at, TransitVelocity::Zero);
    }
    world.get_mut::<ActorAggression>(brute.expect("the scene has a brute"))
        .expect("the brute can target a foe").grudge = Some(Grudge::Body(dennis.expect("the scene has Garrett")));
}

impl crate::common::walk::Walker for Watching<'_, '_> {
    fn world(&self) -> &World {
        self.pad.world()
    }
    fn world_mut(&mut self) -> &mut World {
        self.pad.world_mut()
    }
    fn step(&mut self, mut press: Press) {
        if self.dennis_starts_behind_brute && !self.struck_pair {
            self.struck_pair = strike_pair(self.pad.world_mut());
        }
        let scene = brute_scene(self.pad.world());
        use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat};
        if self.dennis_starts_behind_brute && self.staging_health.is_none() && scene.is_some() {
            let world = self.pad.world_mut();
            assert_eq!(bodies_of(world, "npc_raid_brute"), (1, 1));
            let survivor = world.query::<(&CharacterForm, &BodyHealth)>().iter(world)
                .find(|(form, health)| form.id() == "npc_raid_brute" && health.alive()).unwrap();
            assert_eq!(survivor.1.health.current, 1, "the second lethal hit reached the floor");
            self.staging_health = creator_health(world);
            put_dennis_behind_the_brute(world);
        }
        if self.skip && scene.is_some() && !self.rewinding {
            use ambition_platformer2d::rollback::{start_sync_test_session, SyncTestSettings};
            start_sync_test_session(self.pad.world_mut(), SyncTestSettings { check_distance: 2, max_prediction_window: 12, players: 1 })
                .expect("start rewinds for the brute's scene");
            self.rewinding = true;
        }
        self.skipped |= scene == Some(true);
        press.cancel = self.skip && scene == Some(false);
        if !self.skip && self.warning_ticks < 180 {
            let warning = self.pad.world().resource::<ActiveCutscene>().iter().any(|scene| {
                scene.script_id() == "intro_brute_takes_the_case"
                    && matches!(scene.runtime.current_beat(), Some(CutsceneBeat::Dialogue { speaker_character_id, .. }) if speaker_character_id == "npc_creator")
            });
            if warning {
                self.warning_ticks += 1;
                press.confirm = false;
            }
        }
        self.pad.step(press);
        use ambition_platformer2d::platformer::authored_logic::{AuthoredVerdictLog, CommandId};
        if let Some(verdict) = self.pad.world().get_resource::<AuthoredVerdictLog>()
            .and_then(|log| log.latest_run_of_id(&CommandId::new("custody", "deliver")))
        {
            assert!(verdict.refusal().is_none(), "case transfer refused: {verdict}");
        }
        let health = creator_health(self.pad.world_mut());
        if self.thrown_at.is_none() && a_bomb_flies(self.pad.world_mut()) {
            if !self.skip {
                use ambition_platformer2d::actors::body::direction::Posed;
                let world = self.pad.world_mut();
                if self.dennis_starts_behind_brute {
                    let (_, scout) = world.query::<(&CharacterForm, &BodyKinematics)>().iter(world)
                        .find(|(form, _)| form.id() == "player_robot_v3").unwrap();
                    assert!(scout.pos.x < 1850.0, "the hammer sends Scout back into the workshop: {:?}", scout.pos);
                }
                assert!(world.query::<(&CharacterForm, &Posed)>().iter(world)
                    .any(|(form, pose)| form.id() == "player_robot_v3" && pose.row == "injured"),
                    "Scout is down before the bomb leaves the brute's hand");
            }
            self.thrown_at = health;
        }
        if self.thrown_at.is_some() {
            self.after = self.after.min(health.unwrap_or(i32::MAX));
        }
        if scene.is_some() {
            let all = cases(self.pad.world_mut());
            assert!(all.len() <= 1, "the case has one physical identity: {all:?}");
            if let [(ItemCustody::Held { holder }, _)] = all.as_slice() {
                let form = self.pad.world().get::<CharacterForm>(*holder).map(|form| form.id());
                assert_eq!(form, Some("npc_raid_brute"), "case holder {holder:?}, identity {:?}", self.pad.world().get::<SimId>(*holder));
                if !self.carried && flag(self.pad.world(), "intro_dennis_wounded") {
                    use ambition_platformer2d::actors::body::direction::Posed;
                    let world = self.pad.world_mut();
                    assert!(world.query::<(&CharacterForm, &Posed)>().iter(world)
                        .any(|(form, pose)| form.id() == "npc_creator" && pose.row == "injured"),
                        "Garrett shows the wound before the brute takes the case");
                }
                self.carried = true;
            }
        }
    }
}

/// The workshop with the first scene behind it. That scene ends in Garrett's
/// questions, and this harness has no input that answers a conversation.
fn the_workshop_after_the_first_scene() -> ambition_app::Platformer2dSimHarnessOptions {
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    fixed_60hz_room_options("intro_wake_room").with_save(save)
}

#[test]
fn the_raid_brute_takes_the_case_and_bombs_the_creator() {
    the_brute_scene_ends_the_raid(false, false);
}

/// Cancel on the first tick. The shove, wound and case transfer still occur.
#[test]
fn a_skipped_brute_scene_ends_the_raid_as_a_played_one_does() {
    the_brute_scene_ends_the_raid(true, false);
}

#[test]
fn simultaneous_lethal_hits_leave_one_brute_to_lead_the_retreat() {
    the_brute_scene_ends_the_raid(false, true);
}

fn the_brute_scene_ends_the_raid(skip: bool, dennis_starts_behind_brute: bool) {
    let options = the_workshop_after_the_first_scene();
    let options = if skip { options.with_sync_test_rollback_settings(0, 12) } else { options };
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(options).expect("the workshop boots");
    sim.step_n(base(), 30);
    assert!(matches!(cases(sim.world_mut()).as_slice(), [(ItemCustody::InWorld, at)] if at.x > 1000.0 && at.y < 1088.0), "one case rests on the bench before the raid");
    let refusals = sim.world().resource::<ambition_platformer2d::cutscene_playback::CutsceneLineRefusals>().0.clone();
    assert!(refusals.is_empty(), "every shipped cutscene line prepares: {refusals:?}");
    rest_for_the_night(&mut sim);
    let mut pad = Pad::new(&mut sim);
    // The Creator's health as the bomb leaves the brute's hand, and the
    // least of it after.
    let mut watching = Watching { pad: &mut pad, skip, skipped: false, thrown_at: None, after: i32::MAX, carried: false, warning_ticks: 0, rewinding: false, dennis_starts_behind_brute, staging_health: None, struck_pair: false };
    if let Err(why) = through_the_raid(&mut watching) {
        let world = watching.world_mut();
        let live = bodies_of(world, "npc_lab_raider");
        let brute = bodies_of(world, "npc_raid_brute");
        let health = creator_health(world);
        let beat = world.resource::<ambition_platformer2d::cutscene::ActiveCutscene>().iter()
            .find_map(|scene| scene.runtime.current_beat()).cloned();
        use ambition_platformer2d::actors::body::{errand::Errand, visit::Visit};
        use ambition_platformer2d::characters::control::brain_binding::BrainBinding;
        let cast: Vec<_> = world.query::<(&CharacterForm, &BodyKinematics, Option<&Visit>, Option<&Errand>, Option<&BrainBinding>)>()
            .iter(world).filter(|(form, ..)| matches!(form.id(), "npc_creator" | "npc_raid_brute" | "npc_lab_raider"))
            .map(|(form, kin, visit, errand, brain)| (form.id(), kin.pos, kin.vel, visit, errand, brain)).collect();
        panic!("the raid: {why}; raiders {live:?}; brute {brute:?}; Garrett {health:?}; beat {beat:?}; cast {cast:?}; wounded {}, case taken {}, case in transit {}",
            flag(world, "intro_dennis_wounded"), flag(world, "intro_case_taken"), flag(world, "intro_case_in_transit"));
    }
    // The raid is won the tick he goes; the scene sees him gone on its next
    // tick, and the Creator's last words follow.
    for frame in 0..1200 {
        if flag(watching.world(), "intro_brute_scene_seen") {
            break;
        }
        watching.step(Press { confirm: frame % 10 == 0, ..Press::default() });
    }
    let (skipped, thrown_at, after, carried, warning) = (watching.skipped, watching.thrown_at, watching.after, watching.carried, watching.warning_ticks);
    if dennis_starts_behind_brute {
        assert!(watching.struck_pair);
        assert_eq!(watching.staging_health, thrown_at, "Garrett keeps his health until the bomb leaves the hand");
        assert!(watching.staging_health.is_some(), "Garrett started on the far side of the brute");
    }
    assert_eq!(skipped, skip, "the premise: the scene was skipped exactly when the walker held cancel");
    assert!(flag(sim.world(), "intro_brute_scene_seen"), "the brute's scene played; brutes live and fallen: {:?}", bodies_of(sim.world_mut(), "npc_raid_brute"));
    assert!(carried && flag(sim.world(), "intro_case_taken"), "the brute took the bench case");
    assert_eq!(warning, if skip { 0 } else { 180 }, "normal play waits on the warning");
    assert!(flag(sim.world(), "intro_dennis_wounded"), "the exact bomb damaged Garrett");
    assert!(cases(sim.world_mut()).is_empty(), "the case left the workshop");
    let (live, fallen) = bodies_of(sim.world_mut(), "npc_lab_raider");
    assert_eq!(live, 0, "no escort stays in the workshop");
    if dennis_starts_behind_brute {
        assert_eq!(fallen, 3, "the escort escaped");
    }
    assert_eq!(bodies_of(sim.world_mut(), "npc_raid_brute"), (0, 1), "one brute fell and the other left with the case");
    let thrown_at = thrown_at.expect("the brute threw a bomb");
    assert!(after < thrown_at, "the bomb hurt the Creator: {thrown_at} when it was thrown, {after} after");
    assert!(after > 0, "the bomb wounded him and did not kill him: he falls after his last words");
    sim.rollback_health().expect("the raid remains consistent under rewind");
    if skip {
        assert!(sim.rollback_execution_stats().is_some_and(|stats| stats.load_runs > 0), "the brute's scene replayed");
    }
    if dennis_starts_behind_brute {
        let mut pad = Pad::new(&mut sim);
        for frame in 0..60 * 10 {
            if flag(pad.world(), "intro_creator_fragment_seen") {
                break;
            }
            pad.step(Press { confirm: frame % 10 == 0, ..Press::default() });
        }
        assert!(flag(pad.world(), "intro_creator_fragment_seen"), "the final words play after the raid");
        pad.step(Press::default());
        let world = pad.world_mut();
        assert!(!world.query::<(&CharacterForm, &ambition_platformer2d::actors::body::direction::Posed)>().iter(world)
            .any(|(form, _)| form.id() == "player_robot_v3"),
            "Scout can move normally after the fade");
        assert_eq!(creator_health(pad.world_mut()), Some(0), "Garrett dies after his final words");
        return;
    }
    if !skip {
        let save = sim.world().resource::<AmbitionGameSave>().data().clone();
        assert!(!save.flag("intro_creator_fragment_seen"), "the save precedes the final words");
        let mut resumed = ambition_app::Platformer2dSimHarness::new_with_options(
            fixed_60hz_room_options("intro_wake_room").with_save(save.clone()),
        ).expect("the workshop boots after departure");
        let mut pad = Pad::new(&mut resumed);
        for frame in 0..60 * 10 {
            if flag(pad.world(), "intro_creator_fragment_seen") {
                break;
            }
            pad.step(Press { confirm: frame % 10 == 0, ..Press::default() });
        }
        assert!(flag(pad.world(), "intro_creator_fragment_seen"), "the final words play after loading");
        assert_eq!(creator_health(pad.world_mut()), Some(0));
        assert_eq!(bodies_of(pad.world_mut(), "npc_raid_brute"), (0, 0));
        assert!(cases(pad.world_mut()).is_empty(), "the bench stays empty after loading");

        let mut camp = ambition_app::Platformer2dSimHarness::new_with_options(
            fixed_60hz_room_options("intro_freight_yard").with_save(save.clone()),
        ).expect("the camp boots from the raid save");
        camp.step_n(base(), 35);
        assert!(cases(camp.world_mut()).is_empty(), "the raiders sent the case farther east");
        drop(camp);

        let mut pass = ambition_app::Platformer2dSimHarness::new_with_options(
            fixed_60hz_room_options("hobford_eastern_pass").with_save(save),
        ).expect("the pass boots from the raid save");
        pass.step_n(base(), 35);
        assert!(matches!(cases(pass.world_mut()).as_slice(), [(ItemCustody::InWorld, _)]),
                "the case retains its identity beyond the camp");
    }
}

/// The Creator's health, in the live workshop.
fn creator_health(world: &mut World) -> Option<i32> {
    let mut bodies = world.query::<(
        &ambition_platformer2d::characters::actor::CharacterForm,
        &ambition_platformer2d::characters::actor::BodyHealth,
    )>();
    bodies.iter(world).find(|(form, _)| form.id() == "npc_creator").map(|(_, health)| health.current())
}

/// STORY SEQUENCES SS3, lasting presence: the Creator dies in a cutscene
/// (its `Fall` beat), and when Scout comes back into the workshop he lies
/// where he fell. A `Fall` records the death as a hit's would.
#[test]
fn the_creator_lies_where_he_fell_when_scout_comes_back() {
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(the_workshop_after_the_first_scene())
        .expect("the workshop boots");
    sim.step_n(base(), 30);
    rest_for_the_night(&mut sim);
    let mut pad = Pad::new(&mut sim);
    through_the_raid(&mut pad).unwrap_or_else(|why| panic!("the raid: {why}"));
    for frame in 0..2400 {
        if flag(pad.world(), "intro_creator_fragment_seen") {
            break;
        }
        pad.step(Press { confirm: frame % 10 == 0, ..Press::default() });
    }
    assert!(flag(pad.world(), "intro_creator_fragment_seen"), "his last words played");
    assert_eq!(creator_health(pad.world_mut()), Some(0), "he fell in the scene");
    walk_through(&mut pad, "intro_hobford_lane").unwrap_or_else(|why| panic!("out to the lane: {why}"));
    walk_through(&mut pad, "intro_wake_room").unwrap_or_else(|why| panic!("back into the workshop: {why}"));
    for _ in 0..30 {
        pad.step(Press::default());
    }
    assert_eq!(creator_health(pad.world_mut()), Some(0), "the workshop is built again with him where he fell");
}

#[test]
fn garrett_resumes_defense_after_loading_the_raid_and_forgives_stray_hits() {
    use ambition_platformer2d::actor::ActorFaction;
    use ambition_platformer2d::combat::components::ActorTarget;
    use ambition_platformer2d::combat::events::ActorStimulus;
    let save = {
        let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
            the_workshop_after_the_first_scene(),
        ).expect("the workshop boots");
        sim.step_n(base(), 30);
        rest_for_the_night(&mut sim);
        for frame in 0..3600 {
            if flag(sim.world(), "intro_raid_arrival_seen") { break; }
            sim.step(ambition_app::AgentAction { confirm: frame % 10 == 0, ..base() });
        }
        assert!(flag(sim.world(), "intro_raid_arrival_seen"));
        sim.step_n(base(), 10);
        sim.world().resource::<AmbitionGameSave>().data().clone()
    };
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options("intro_wake_room").with_save(save),
    ).expect("the workshop loads during the fight");
    for _ in 0..360 {
        sim.step(base());
        if bodies_of(sim.world_mut(), "npc_lab_raider").0 == 3 { break; }
    }
    sim.step_n(base(), 10);
    let world = sim.world_mut();
    let scout = crate::common::walk::the_player(world);
    let mut bodies = world.query::<(Entity, &CharacterForm)>();
    let mut find = |name: &str| bodies.iter(world).find(|(_, form)| form.id() == name)
        .unwrap_or_else(|| panic!("missing {name} after reload, arrival seen {}, raid called {}, case in transit {}",
            flag(world, "intro_raid_arrival_seen"), flag(world, "intro_raiders_coming"), flag(world, "intro_case_in_transit"))).0;
    let garrett = find("npc_creator");
    let foe = find("npc_lab_raider");
    for source in [scout, foe].into_iter().cycle().take(16) {
        sim.world_mut().write_message(ActorStimulus::DamagedBy { actor: garrett, source: Some(source), damage: 1 });
        sim.step(base());
    }
    let world = sim.world();
    let defense = world.get::<ActorAggression>(garrett).unwrap();
    assert_eq!(defense.grudge, Some(Grudge::Faction(ActorFaction::Enemy)));
    assert_eq!(defense.strikes, 8, "enemy attacks do not count as stray hits");
    let target = world.get::<ActorTarget>(garrett).unwrap().entity.expect("Garrett has an opponent");
    assert_eq!(world.get::<CharacterForm>(target).unwrap().id(), "npc_lab_raider");

    use ambition_platformer2d::damage::BodyHitResolved;
    use bevy::prelude::Messages;
    let mut hits = world.resource::<Messages<BodyHitResolved>>().get_cursor_current();
    for _ in 0..600 {
        sim.step(base());
        let world = sim.world();
        if hits.read(world.resource::<Messages<BodyHitResolved>>()).any(|hit| {
            hit.attacker == Some(garrett) && hit.resolution.damage_applied() > 0
                && world.get::<CharacterForm>(hit.body).is_some_and(|form| form.id() == "npc_lab_raider")
        }) {
            return;
        }
    }
    let world = sim.world_mut();
    let cast: Vec<_> = world.query::<(&CharacterForm, &BodyKinematics, &ActorAggression)>().iter(world)
        .map(|(form, body, stance)| (form.id(), body.pos, stance)).collect();
    panic!("Garrett did not hit a raider after reload: {cast:?}");
}
