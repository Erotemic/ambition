//! Hylbert's Hotel, in the Math dimension's town
//! (`game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py`).
//!
//! Jon (2026-10-30): "hylberts hotel is something we should build tonight".
//! The player walks by keys (`common::walk`) from Hotel Square through the
//! hotel's door into the lobby, east into floor 0's corridor and up its stair
//! into floor 1 (the hotel is a helix, unrolled: there is always one more
//! floor), then back down to the lobby and out to Hotel Square. The lift's
//! checks are `hylberts_hotel_rooms::lift`.
//!
//! In the ballroom, Monty Carlo's game show (Jon, 2026-10-30: "finish the
//! monty hall game"): the player plays rounds by talking to him. The stage
//! shows each answer (`rhai/monty_show.rhai`): a door's panel goes up on a
//! goat or on A NEW CAR, which wakes, runs the host down and is fought on
//! the stage (Jon, 2026-11-30).

use ambition_platformer2d::engine_core as ae;
use bevy::prelude::KeyCode;

use crate::common::walk::{Keys, Press, Walker};
use crate::alices_reading_reaches_bob::{dialog_active, flag, npc, tap};
use crate::common::world::{a_session_in, choose, clear_the_foes, go, go_to, live_room, talk, the_choices};

const HOTEL_SQUARE: &str = "math_hotel_square";
const LOBBY: &str = "math_hotel_lobby";
const CORRIDOR: &str = "hotel/floor/0";
const SPECTRAL_LANDING: &str = "math_hotel_spectral_landing";
const SPECTRAL_SERVICE: &str = "math_hotel_service_landing";
const REAPER_HALL: &str = "math_hotel_gram_reaper";
const REAPER: &str = "hylbert_hotel.gram_reaper";

fn protect_the_walker(app: &mut bevy::prelude::App) {
    use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
    let world = app.world_mut();
    let mut q = world.query_filtered::<&mut BodyHealth, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
    for mut health in q.iter_mut(world) {
        health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
    }
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_haunted_wing_is_walkable_and_its_service_lift_opens_from_the_far_end() {
    use ambition_platformer2d::characters::actor::CharacterForm;
    let mut app = a_session_in(LOBBY);
    protect_the_walker(&mut app);
    go(&mut app, SPECTRAL_LANDING, Some("math_hotel_lobby_spectral"));
    assert!(standing_walls(&mut app).contains("math_hotel_spectral_landing_lift_lock"));
    let mut cast = std::collections::BTreeSet::new();
    for room in [SPECTRAL_LANDING, "math_hotel_eigen_gallery", "math_hotel_spectral_gap", "math_hotel_shifted_suites", SPECTRAL_SERVICE] {
        if live_room(&mut app) != room {
            go(&mut app, room, None);
        }
        let world = app.world_mut();
        let mut q = world.query::<&CharacterForm>();
        cast.extend(q.iter(world).map(|worn| worn.id().to_owned()));
    }
    for enemy in ["eigenghost", "decomposing_specter", "spectral_perturbation", "shift_operator"] {
        assert!(cast.contains(enemy), "the dungeon did not build {enemy}");
    }
    assert!(standing_walls(&mut app).contains("math_hotel_service_landing_lift_lock"));
    for room in ["math_hotel_shifted_suites", "math_hotel_spectral_gap", "math_hotel_eigen_gallery", SPECTRAL_LANDING,
                 "math_hotel_eigen_gallery", "math_hotel_spectral_gap", "math_hotel_shifted_suites", SPECTRAL_SERVICE] {
        go(&mut app, room, None);
    }
    go_to(&mut app, ae::Vec2::new(332.0, 552.0), "the service lift breaker");
    tap(&mut app, bevy::prelude::KeyCode::KeyF);
    for _ in 0..30 { app.update(); }
    go(&mut app, SPECTRAL_LANDING, Some("math_hotel_service_landing_lift"));
    assert!(!standing_walls(&mut app).contains("math_hotel_spectral_landing_lift_lock"));
    go(&mut app, SPECTRAL_SERVICE, Some("math_hotel_spectral_landing_service"));
    go(&mut app, REAPER_HALL, Some("math_hotel_service_landing_east"));
    assert!(standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_haunted_guests_can_hurt_a_body_in_the_gallery() {
    use ambition_platformer2d::characters::actor::BodyHealth;
    let mut app = a_session_in("math_hotel_eigen_gallery");
    let hp = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        world.query_filtered::<&BodyHealth, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>()
            .single(world).expect("the player has health").health.current
    };
    let before = hp(&mut app);
    for _ in 0..600 {
        if hp(&mut app) < before { return; }
        Keys::new(&mut app).step(Press { axis: 1.0, ..Press::default() });
    }
    panic!("the haunted guests never hurt the body beside them");
}

/// The Reaper's basis is the vectors from his chest to the live crystals,
/// measured where he stands. Phase I raises a column pair and one crystal off
/// it: break that one and he stays guarded until his chest comes onto the
/// column's line, where the pair no longer spans the plane.
#[test]
#[ignore = "dev check: Gram Reaper rank deficiency on a dependent pair"]
fn the_gram_reaper_weakens_when_he_lines_up_with_a_dependent_pair() {
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use bevy::prelude::{App, Entity};

    fn guarded(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut bosses = world.query::<(&BossConfig, &BossEncounter)>();
        bosses.iter(world).any(|(c, s)| c.id == REAPER && s.guarded)
    }
    fn crystals(app: &mut App) -> Vec<(Entity, ae::Vec2)> {
        let world = app.world_mut();
        let mut nodes = world.query::<(Entity, &FeatureId, &BodyHealth, &ae::BodyKinematics)>();
        nodes.iter(world).filter_map(|(entity, id, hp, body)| {
            (id.0.starts_with(&format!("reaper_basis:{REAPER}:")) && hp.alive()).then_some((entity, body.pos))
        }).collect()
    }
    fn reaper(app: &mut App) -> Option<Entity> {
        let world = app.world_mut();
        let mut bosses = world.query::<(Entity, &BossConfig, &BodyHealth)>();
        bosses.iter(world).find_map(|(entity, config, hp)| {
            (config.id == REAPER && !hp.health.invulnerable.any()).then_some(entity)
        })
    }
    let mut app = a_session_in(REAPER_HALL);
    protect_the_walker(&mut app);
    // Placed, not walked: this checks the basis, and the walk into this hall
    // is the other Reaper checks' (they report it when it fails).
    {
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        for mut body in q.iter_mut(world) {
            body.pos = ae::Vec2::new(680.0, 672.0);
        }
    }
    let mut formed = Vec::new();
    for _ in 0..600 {
        if guarded(&mut app) && reaper(&mut app).is_some() {
            formed = crystals(&mut app);
            break;
        }
        app.update();
    }
    assert_eq!(formed.len(), 3, "Phase I raises three crystals");
    // The pair shares a column; the lone crystal stands off it.
    let lone = (0..3).find(|&i| (0..3).filter(|&j| j != i)
        .all(|j| (formed[j].1.x - formed[i].1.x).abs() > 20.0)).expect("one crystal stands off the column");
    let column_x = formed[(lone + 1) % 3].1.x;
    let boss = reaper(&mut app).unwrap();
    let at = formed[lone].1;
    app.world_mut().write_message(HitEvent { status: None, origin: None,
        properties: Default::default(), contact: None, pieces: Vec::new(),
        volume: ae::Aabb::new(at, ae::Vec2::splat(21.0)).into(),
        damage: 99, source: HitSource::Melee, attacker: None, room: None,
        target: HitTarget::Body(formed[lone].0), mode: HitMode::Knockback, knockback: None,
        ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
    });
    // Off the column's line, the pair still spans the plane.
    for _ in 0..20 {
        app.update();
        let x = app.world().get::<ae::BodyKinematics>(boss).unwrap().pos.x;
        if (x - column_x).abs() > 60.0 {
            assert!(guarded(&mut app), "a pair that spans the plane must still guard him (he is at x {x}, the column at {column_x})");
        }
    }
    assert_eq!(crystals(&mut app).len(), 2, "the lone crystal broke and the pair stands");
    // Bring his chest onto the column: the pair is one line through him.
    let mut opened = false;
    for _ in 0..30 {
        app.world_mut().get_mut::<ae::BodyKinematics>(boss).unwrap().pos.x = column_x;
        app.update();
        if !guarded(&mut app) {
            opened = true;
            break;
        }
    }
    assert!(opened, "lined up with the dependent pair, the Reaper must weaken");
    assert!(crystals(&mut app).is_empty(), "the rest of a failed basis shatters with it");
}

/// Each phase raises a larger basis with crystals on shared lines: five in
/// Phase II (one line of three), six in the enrage (two lines of three).
/// Breaking only the crystals off a line, then bringing him onto it, weakens
/// him; the rest of the line need not be touched.
#[test]
#[ignore = "dev check: Gram Reaper formations grow with the phases"]
fn the_gram_reapers_basis_grows_and_keeps_a_dependent_line_each_phase() {
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use bevy::prelude::{App, Entity};

    fn guarded(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut bosses = world.query::<(&BossConfig, &BossEncounter)>();
        bosses.iter(world).any(|(c, s)| c.id == REAPER && s.guarded)
    }
    fn crystals(app: &mut App) -> Vec<(Entity, ae::Vec2)> {
        let world = app.world_mut();
        let mut nodes = world.query::<(Entity, &FeatureId, &BodyHealth, &ae::BodyKinematics)>();
        nodes.iter(world).filter_map(|(entity, id, hp, body)| {
            (id.0.starts_with(&format!("reaper_basis:{REAPER}:")) && hp.alive()).then_some((entity, body.pos))
        }).collect()
    }
    fn reaper(app: &mut App) -> (Entity, i32, bool) {
        let world = app.world_mut();
        let mut bosses = world.query::<(Entity, &BossConfig, &BodyHealth)>();
        bosses.iter(world).find_map(|(entity, config, hp)| {
            (config.id == REAPER).then_some((entity, hp.current(), hp.health.invulnerable.any()))
        }).expect("the Reaper is here")
    }
    fn hit(app: &mut App, body: Entity, damage: i32) {
        let at = app.world().get::<ae::BodyKinematics>(body).unwrap().pos;
        app.world_mut().write_message(HitEvent { status: None, origin: None,
            properties: Default::default(), contact: None, pieces: Vec::new(),
            volume: ae::Aabb::new(at, ae::Vec2::splat(21.0)).into(),
            damage, source: HitSource::Melee, attacker: None, room: None,
            target: HitTarget::Body(body), mode: HitMode::Knockback, knockback: None,
            ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
        });
    }
    fn collinear(a: ae::Vec2, b: ae::Vec2, c: ae::Vec2) -> bool {
        let d = b - a;
        ((c - a).x * d.y - (c - a).y * d.x).abs() / d.length() < 6.0
    }
    /// The sets of three crystals on one line.
    fn lines(points: &[(Entity, ae::Vec2)]) -> Vec<[usize; 3]> {
        let mut found = Vec::new();
        for i in 0..points.len() {
            for j in i + 1..points.len() {
                for k in j + 1..points.len() {
                    if collinear(points[i].1, points[j].1, points[k].1) { found.push([i, j, k]); }
                }
            }
        }
        found
    }
    /// Form the next basis, noting each row the Reaper wears meanwhile.
    fn formed_wearing(app: &mut App, count: usize, rows: &mut std::collections::BTreeSet<String>) -> Vec<(Entity, ae::Vec2)> {
        use ambition_platformer2d::sprite_sheet::character::PinnedRow;
        for _ in 0..900 {
            app.update();
            let (boss, ..) = reaper(app);
            if let Some(row) = app.world().get::<PinnedRow>(boss).and_then(|pin| pin.rows.first()) {
                rows.insert(row.clone());
            }
            let nodes = crystals(app);
            if guarded(app) && nodes.len() == count && !reaper(app).2 { return nodes; }
        }
        panic!("no guarded basis of {count} crystals formed");
    }
    fn formed(app: &mut App, count: usize) -> Vec<(Entity, ae::Vec2)> {
        for _ in 0..900 {
            app.update();
            let nodes = crystals(app);
            if guarded(app) && nodes.len() == count && !reaper(app).2 { return nodes; }
        }
        let nodes: Vec<ae::Vec2> = crystals(app).into_iter().map(|(_, at)| at).collect();
        let (_, hp, locked) = reaper(app);
        panic!("no guarded basis of {count} crystals formed (have {nodes:?}, guarded {}, hp {hp}, locked {locked})", guarded(app));
    }
    /// Break every crystal off `keep`'s line, check the line still guards him
    /// off it, then bring his chest onto it.
    fn weaken_on(app: &mut App, nodes: &[(Entity, ae::Vec2)], keep: [usize; 3]) {
        for (i, (node, _)) in nodes.iter().enumerate() {
            if !keep.contains(&i) { hit(app, *node, 99); }
        }
        for _ in 0..4 { app.update(); }
        assert_eq!(crystals(app).len(), 3, "the line of three stands");
        let (boss, ..) = reaper(app);
        let (a, b) = (nodes[keep[0]].1, nodes[keep[2]].1);
        let off = |app: &mut App| {
            let body = app.world().get::<ae::BodyKinematics>(boss).unwrap();
            let chest = body.pos - ae::Vec2::new(0.0, body.size().y * 0.18);
            let d = b - a;
            ((chest - a).x * d.y - (chest - a).y * d.x).abs() / d.length()
        };
        if off(app) > 40.0 {
            assert!(guarded(app), "three crystals on a line he is off still span the plane");
        }
        for _ in 0..30 {
            let body = app.world().get::<ae::BodyKinematics>(boss).unwrap();
            let chest_y = body.pos.y - body.size().y * 0.18;
            let x = a.x + (chest_y - a.y) * (b.x - a.x) / (b.y - a.y);
            let x = if (b.y - a.y).abs() < 1.0 { body.pos.x } else { x };
            app.world_mut().get_mut::<ae::BodyKinematics>(boss).unwrap().pos.x = x;
            app.update();
            if !guarded(app) { return; }
        }
        panic!("on the line of three (off by {}), the Reaper did not weaken", off(app));
    }
    /// Wound him to `hp`, or until a phase change makes him untouchable.
    fn wound_to(app: &mut App, hp: i32) {
        let (_, start, _) = reaper(app);
        for _ in 0..90 {
            let (boss, now, locked) = reaper(app);
            if now <= hp || (locked && now < start) { return; }
            hit(app, boss, (now - hp).min(4));
            for _ in 0..3 { app.update(); }
        }
        let (_, now, locked) = reaper(app);
        panic!("the open Reaper did not fall to {hp} (from {start}: now {now}, locked {locked}, guarded {})", guarded(app));
    }

    let mut app = a_session_in(REAPER_HALL);
    protect_the_walker(&mut app);
    {
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        for mut body in q.iter_mut(world) {
            body.pos = ae::Vec2::new(680.0, 672.0);
        }
    }
    let first = formed(&mut app, 3);
    assert!(lines(&first).is_empty(), "Phase I's three crystals are not one line");
    // Open him (two broken leaves one: rank one wherever he stands) and
    // carry him into Phase II (65% of 34).
    hit(&mut app, first[0].0, 99);
    hit(&mut app, first[1].0, 99);
    for _ in 0..10 { app.update(); }
    wound_to(&mut app, 22);

    let mut rows = std::collections::BTreeSet::new();
    let second = formed_wearing(&mut app, 5, &mut rows);
    assert!(rows.contains("phase_shift"), "the lock into Phase II plays `phase_shift` (wore {rows:?})");
    let second_lines = lines(&second);
    assert_eq!(second_lines.len(), 1, "Phase II has one line of three");
    weaken_on(&mut app, &second, second_lines[0]);
    wound_to(&mut app, 9);

    rows.clear();
    let third = formed_wearing(&mut app, 6, &mut rows);
    assert!(rows.contains("ascend"), "the lock into the enrage plays `ascend` (wore {rows:?})");
    let third_lines = lines(&third);
    assert_eq!(third_lines.len(), 2, "the enrage has two lines of three");
    weaken_on(&mut app, &third, third_lines[1]);
    let (_, before, _) = reaper(&mut app);
    wound_to(&mut app, before - 2);
}

#[test]
#[ignore = "dev check: Gram Reaper live guard, node destruction, and reconstitution"]
fn a_complete_live_basis_is_required_for_the_gram_reapers_guard() {
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    use bevy::prelude::{App, Entity};

    fn sample(app: &mut App) -> (bool, Vec<(Entity, ae::Vec2, String)>) {
        let world = app.world_mut();
        let mut bosses = world.query::<(&BossConfig, &BossEncounter)>();
        let guarded = bosses.iter(world).any(|(c, s)| c.id == REAPER && s.guarded);
        let mut nodes = world.query::<(Entity, &FeatureId, &BodyHealth, &ae::BodyKinematics)>();
        let live = nodes.iter(world).filter_map(|(entity, id, hp, body)| {
            (id.0.starts_with(&format!("reaper_basis:{REAPER}:")) && hp.alive())
                .then(|| (entity, body.pos, id.0.clone()))
        }).collect();
        (guarded, live)
    }
    fn hit(app: &mut App, body: Entity, at: ae::Vec2, damage: i32) {
        app.world_mut().write_message(HitEvent { status: None, origin: None,
            properties: Default::default(), contact: None, pieces: Vec::new(),
            volume: ae::Aabb::new(at, ae::Vec2::splat(21.0)).into(),
            damage, source: HitSource::Melee, attacker: None, room: None,
            target: HitTarget::Body(body), mode: HitMode::Knockback, knockback: None,
            ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
        });
    }
    let mut app = a_session_in(REAPER_HALL);
    protect_the_walker(&mut app);
    go_to(&mut app, ae::Vec2::new(680.0, 672.0), "the Reaper's reach");
    let mut first = Vec::new();
    let mut formed = None;
    for _ in 0..600 {
        let (guarded, nodes) = sample(&mut app);
        let world = app.world_mut();
        let mut bosses = world.query::<(Entity, &BossConfig, &BodyHealth, &ae::BodyKinematics)>();
        let boss = bosses.iter(world).find_map(|(entity, config, hp, kin)| {
            (config.id == REAPER && !hp.health.invulnerable.any()).then_some((entity, kin.pos, hp.current()))
        });
        if guarded && boss.is_some() {
            assert_eq!(nodes.len(), 3, "guard must have three observed living bodies");
            formed = boss;
            first = nodes;
            break;
        }
        app.update();
    }
    assert_eq!(first.len(), 3, "basis never formed");
    let (boss, at, hp) = formed.expect("the protected boss has no phase immunity");
    for (node, _, _) in &first {
        assert_eq!(app.world().get::<InRoomInstance>(*node), app.world().get::<InRoomInstance>(boss));
    }
    hit(&mut app, boss, at, 1);
    app.update();
    assert_eq!(app.world().get::<BodyHealth>(boss).unwrap().current(), hp);
    for (node, at, _) in first.iter().take(2) {
        hit(&mut app, *node, *at, 99);
    }
    let mut opened = false;
    for _ in 0..60 {
        app.update();
        let (guarded, nodes) = sample(&mut app);
        if !guarded && nodes.is_empty() { opened = true; break; }
    }
    assert!(opened, "destroying a node did not collapse the entire basis");
    let at = app.world().get::<ae::BodyKinematics>(boss).unwrap().pos;
    hit(&mut app, boss, at, 1);
    app.update();
    assert!(app.world().get::<BodyHealth>(boss).unwrap().current() < hp);
    // Allow command propagation but insist that protection cannot be
    // restored as soon as the old 0.88 s recovery clip would have ended.
    for _ in 0..60 {
        app.update();
        assert!(!sample(&mut app).0, "guard returned before the punish interval");
    }
    let mut restored = false;
    for _ in 0..600 {
        app.update();
        let (guarded, nodes) = sample(&mut app);
        if guarded {
            assert_eq!(nodes.len(), 3);
            assert!(nodes.iter().all(|(_, _, id)| first.iter().all(|(_, _, old)| id != old)),
                "reconstitution reused a destroyed generation");
            restored = true;
            break;
        }
    }
    assert!(restored, "replacement basis did not become protected");

    go(&mut app, SPECTRAL_SERVICE, None);
    go(&mut app, REAPER_HALL, Some("math_hotel_service_landing_east"));
    go_to(&mut app, ae::Vec2::new(680.0, 672.0), "the Reaper's reach");
    for _ in 0..600 {
        let (guarded, nodes) = sample(&mut app);
        if guarded && nodes.len() == 3 {
            return;
        }
        assert!(nodes.len() <= 3, "another basis survived re-entry");
        app.update();
    }
    panic!("the Reaper did not restore a complete basis after re-entry");
}

#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn defeating_the_gram_reaper_opens_the_treasury_and_keeps_it_open() {
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};
    let mut app = a_session_in(REAPER_HALL);
    protect_the_walker(&mut app);
    assert!(standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
    go_to(&mut app, ae::Vec2::new(680.0, 672.0), "the Reaper's reach");
    let mut struck = false;
    for _ in 0..600 {
        let target = {
            let world = app.world_mut();
            let mut q = world.query::<(bevy::prelude::Entity, &BossConfig, &BossEncounter, &ae::BodyKinematics)>();
            q.iter(world).find_map(|(entity, config, status, body)| {
                (config.id == REAPER && !status.guarded && status.encounter.as_ref().is_some_and(|phase| !phase.boss_invulnerable()))
                    .then_some((entity, body.pos))
            })
        };
        if let Some((reaper, at)) = target {
            app.world_mut().write_message(HitEvent { status: None,
                origin: None,
                properties: Default::default(),
                contact: None,
                pieces: Vec::new(), volume: ae::Aabb::new(at, ae::Vec2::splat(200.0)).into(),
                damage: 9999, source: HitSource::Melee, attacker: None, room: None,
                target: HitTarget::Body(reaper), mode: HitMode::Knockback, knockback: None,
                ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
            });
            struck = true;
            app.update();
            break;
        }
        app.update();
    }
    assert!(struck, "the authored Reaper never entered a vulnerable phase");
    for _ in 0..600 {
        app.update();
        if matches!(app.world().resource::<AmbitionGameSave>().data().boss(REAPER), PersistedEncounterState::Cleared) { break; }
    }
    assert!(matches!(app.world().resource::<AmbitionGameSave>().data().boss(REAPER), PersistedEncounterState::Cleared));
    for _ in 0..30 { app.update(); }
    assert!(!standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
    go(&mut app, "math_hotel_spectral_treasury", Some("math_hotel_gram_reaper_east"));
    go(&mut app, REAPER_HALL, Some("math_hotel_spectral_treasury_west"));
    assert!(!standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
}

/// Enter from Hotel Square. Walk up to floor 1 and return to the square.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn hotel_square_leads_through_the_lobby_up_the_hotel_and_back() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, HOTEL_SQUARE, Some("math_hotel_lobby_door"));
    go(&mut app, LOBBY, Some("math_hotel_lobby_street"));
    go(&mut app, CORRIDOR, Some("math_hotel_lobby_east"));
    go(&mut app, "hotel/floor/1", Some("corridor_east"));
    go(&mut app, CORRIDOR, Some("corridor_west"));
    go(&mut app, LOBBY, Some("corridor_west"));
    go(&mut app, HOTEL_SQUARE, Some("math_hotel_lobby_door"));
}

/// The named guests talk, each in their own room on floor 0: the barber
/// (room 3), Furrier (room 4) and Python Goras (room 6) (`math.yarn`'s
/// `hotel_*`).
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn the_guests_of_hylberts_hotel_talk() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, CORRIDOR, Some("math_hotel_lobby_east"));
    for (room, door, guest, choice) in [
        ("hotel/guest/3", "guest_door_2", "npc_paradox_barber", "Do you shave the guests?"),
        ("hotel/guest/4", "guest_door_3", "npc_joseph_furrier", "Which room are you in?"),
        ("hotel/guest/6", "guest_door_5", "npc_python_goras", "What's wrong with beans?"),
    ] {
        go(&mut app, room, Some(door));
        talk(&mut app, guest, choice);
        go(&mut app, CORRIDOR, Some("guest_room_door"));
    }
}

// ---- The ballroom's game show (`math.yarn` `hotel_monty_carlo`) ----------

const BALLROOM: &str = "math_hotel_ballroom";
const MONTY: &str = "npc_math_monty";
const PRIZE_CASE: &str = "math_hotel_prize_case";

/// The gate walls that stand in the live room, by id.
fn standing_walls(app: &mut bevy::prelude::App) -> std::collections::BTreeSet<String> {
    ambition_platformer2d::platformer::lifecycle::sole_live_room_component::<ambition_platformer2d::world::FeatureEcsWorldOverlay>(app.world())
        .expect("the live room has a collision overlay")
        .gate_solids
        .iter()
        .filter_map(|solid| solid.name.strip_prefix("gated_lock:").map(str::to_owned))
        .collect()
}

/// What stands behind the open doors: the goat and the parked car are actors
/// placed `present_when` the round's flag, so this names the ones built.
fn the_prizes_here(app: &mut bevy::prelude::App) -> std::collections::BTreeSet<String> {
    let world = app.world_mut();
    world
        .query::<&ambition_platformer2d::characters::actor::CharacterForm>()
        .iter(world)
        .map(|worn| worn.0.to_string())
        .filter(|id| id == "npc_math_goat" || id == "npc_math_car")
        .collect()
}

/// The behaviour ids of the bosses in the session.
fn the_bosses_here(app: &mut bevy::prelude::App) -> Vec<String> {
    let world = app.world_mut();
    world
        .query::<&ambition_platformer2d::boss_encounter::BossConfig>()
        .iter(world)
        .map(|config| config.behavior.id.clone())
        .collect()
}

/// The one door of 1, 2 and 3 whose flag `pattern` (`{}` the door) is set.
fn the_door_flagged(app: &bevy::prelude::App, pattern: &str) -> u8 {
    let doors: Vec<u8> = (1..=3).filter(|n| flag(app, &pattern.replace("{}", &n.to_string()))).collect();
    assert_eq!(doors.len(), 1, "exactly one door has `{pattern}`; these do: {doors:?}");
    doors[0]
}

/// One round of the show, as it came out.
#[derive(Debug)]
struct Round {
    pick: u8,
    /// The door Monty opened before the player chose to stay or switch.
    goat: u8,
    car: u8,
    switched: bool,
    won: bool,
}

/// Run frames until `done` holds; at most `frames`.
fn until(app: &mut bevy::prelude::App, frames: u32, what: &str, done: impl Fn(&mut bevy::prelude::App) -> bool) {
    for _ in 0..frames {
        if done(app) {
            return;
        }
        app.update();
    }
    assert!(done(app), "{what} (after {frames} frames)");
}

/// Press through the talk until it closes.
fn press_through(app: &mut bevy::prelude::App) {
    for _ in 0..40 {
        if !dialog_active(app) {
            break;
        }
        tap(app, KeyCode::Space);
    }
    assert!(!dialog_active(app), "the talk did not end");
}

fn host_here(app: &mut bevy::prelude::App) -> bool {
    let world = app.world_mut();
    world
        .query::<&ambition_platformer2d::characters::actor::CharacterForm>()
        .iter(world)
        .any(|worn| worn.0.to_string() == MONTY)
}

/// Walk to Monty, play a round: pick door `pick`, then switch or stay. Each
/// answer is staged (`monty_show.rhai`) between the talks: the host's goat
/// door goes up, then he asks; the final door goes up, then a lost round
/// ends with his talk, and a won one with the car, awake, running him down.
fn play(app: &mut bevy::prelude::App, pick: u8, switch: bool) -> Round {
    let at = {
        let body = npc(app, MONTY);
        app.world().get::<ae::BodyKinematics>(body).expect("Monty stands on the stage").pos
    };
    go_to(app, at, MONTY);
    tap(app, KeyCode::KeyF);
    for _ in 0..30 {
        if dialog_active(app) {
            break;
        }
        app.update();
    }
    assert!(dialog_active(app), "Interact beside Monty did not open his talk");
    choose(app, "Let's play!");
    press_through(app);
    // The stage fades out, makes itself ready, fades in, and he deals.
    until(app, 60 * 10, "the stage was made ready and the host dealt", |app| dialog_active(app));
    assert!(
        (1..=3).all(|n| !flag(app, &format!("monty_open_{n}"))) && !flag(app, "monty_won"),
        "a new show starts with every door down and the case locked"
    );
    choose(app, &format!("Door number {pick}."));
    press_through(app);
    // The stage opens a goat door; then he asks.
    until(app, 60 * 20, "the host's door went up and he asked again", |app| dialog_active(app));
    let offered = the_choices(app);
    let goat = the_door_flagged(app, "monty_open_{}");
    assert!(flag(app, &format!("monty_goat_{goat}")), "door {goat} was opened on a goat");
    let other = 6 - pick - goat;
    assert_eq!(
        offered[..2],
        [format!("Switch to door number {other}."), format!("Stay with door number {pick}.")],
        "Monty offers the other shut door, or the pick"
    );
    choose(app, &offered[if switch { 0 } else { 1 }]);
    press_through(app);
    // The final door goes up: A NEW CAR (it wakes), or a goat, the car's
    // door, and his last word.
    until(app, 60 * 30, "the final door went up", |app| flag(app, "monty_car_go") || dialog_active(app));
    let won = flag(app, "monty_won");
    if won {
        until(app, 60 * 8, "the car ran the host down", |app| !host_here(app));
    } else {
        press_through(app);
    }
    for _ in 0..30 {
        app.update();
    }
    let open = (1..=3).filter(|n| flag(app, &format!("monty_open_{n}"))).count();
    assert_eq!(open, if won { 2 } else { 3 }, "a lost show opens every door; a won one the host's and the car's");
    // A won car is the prize (`monty_prize_N`), awake; a lost one is parked
    // (`monty_car_N`).
    let car = the_door_flagged(app, if won { "monty_prize_{}" } else { "monty_car_{}" });
    assert!((1..=3).all(|n| !flag(app, &format!("monty_car_{n}")) || !won), "a won car is not also parked");
    assert_eq!(
        (1..=3).filter(|n| flag(app, &format!("monty_goat_{n}"))).count(),
        if won { 1 } else { 2 },
        "a goat behind each open door but the car's"
    );
    Round { pick, goat, car, switched: switch, won }
}

/// After a won show the car is fought on the stage, and the host is gone.
/// Take the car away, call the fight over, and come back in: the host is on
/// stage again, for the next show.
fn the_show_goes_on(app: &mut bevy::prelude::App) {
    clear_the_foes(app);
    app.world_mut()
        .resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut()
        .set_flag("monty_car_go", false);
    go(app, LOBBY, Some("math_hotel_ballroom_door"));
    go(app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    assert!(host_here(app), "the host is on stage again");
}

/// ⭐ THE SHOW IS HONEST. Each round Monty opens a door that is neither the
/// pick nor the car, and so switching wins exactly when the first pick was
/// wrong (2 times in 3) and staying exactly when it was right. The car is
/// not always behind one door, and the prize case is open only after a win.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn monty_opens_a_goat_and_switching_wins_when_the_first_pick_was_wrong() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    assert!(standing_walls(&mut app).contains(PRIZE_CASE), "the prize case is shut before a show");
    let mut cars = std::collections::BTreeSet::new();
    for (pick, switch) in [(1, true), (2, false), (3, true), (1, false), (2, true), (3, false)] {
        let round = play(&mut app, pick, switch);
        assert_ne!(round.goat, round.pick, "{round:?}: Monty opened the door that was picked");
        assert_ne!(round.goat, round.car, "{round:?}: Monty opened the car's door");
        assert_eq!(round.won, round.switched != (round.pick == round.car), "{round:?}: the round broke the law of the show");
        assert_eq!(
            !standing_walls(&mut app).contains(PRIZE_CASE),
            round.won,
            "{round:?}: the prize case is open exactly after a win"
        );
        cars.insert(round.car);
        if round.won {
            the_show_goes_on(&mut app);
        }
    }
    assert_eq!(cars.len(), 3, "in six shows the car was behind only {cars:?}");
}

/// Before a show the stage is shut: no goat, no car. A won show ends on
/// the car, awake on the stage (the boss A NEW CAR!, not the parked prize),
/// a goat behind the host's door, and the prize case open: its chest gives
/// its money.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn a_winner_finds_the_car_and_takes_the_prize() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    let prizes = the_prizes_here(&mut app);
    let bosses = the_bosses_here(&mut app);
    assert!(prizes.is_empty() && bosses.is_empty(), "before a show nothing stands behind the doors: {prizes:?}, {bosses:?}");

    // Switch until a round is won (2 times in 3; the shows go round in thirds).
    let round = (0..4)
        .map(|_| play(&mut app, 1, true))
        .find(|round| round.won)
        .expect("switching won no show in four");
    let bosses = the_bosses_here(&mut app);
    let prizes = the_prizes_here(&mut app);
    assert!(
        bosses == ["new_car".to_string()] && prizes == ["npc_math_goat".to_string()].into(),
        "after a win, the car behind door {} and a goat behind door {}: {bosses:?}, {prizes:?}",
        round.car,
        round.goat
    );

    // The prize: the chest in the open case.
    clear_the_foes(&mut app);
    let balance = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        world
            .query_filtered::<&ambition_platformer2d::characters::actor::BodyWallet, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(world)
            .map_or(0, |wallet| wallet.balance)
    };
    let before = balance(&mut app);
    go_to(&mut app, ae::Vec2::new(198.0, 713.0), "the prize case");
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(balance(&mut app) - before, 200, "the chest in the prize case gave its money");
}
