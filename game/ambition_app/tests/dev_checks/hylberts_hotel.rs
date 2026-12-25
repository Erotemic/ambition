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
const GALLERY: &str = "math_hotel_eigen_gallery";
const STAIR: &str = "math_hotel_grand_stair";
const GAP: &str = "math_hotel_spectral_gap";
const SUITES: &str = "math_hotel_shifted_suites";
const CHUTE: &str = "math_hotel_laundry_chute";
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
    // Solving the three lenses is the player's work (`the_lenses_light_*`);
    // here their flags are set, so that the walk is of the ways they open.
    for lens in ["spectral_lens_gallery", "spectral_lens_gap", "spectral_lens_suites"] {
        app.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data_mut().set_flag(lens, true);
    }
    let mut cast = std::collections::BTreeSet::new();
    let mut seen = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        let mut q = world.query::<&CharacterForm>();
        cast.extend(q.iter(world).map(|worn| worn.id().to_owned()));
    };
    seen(&mut app);
    // Out along the gap, up the chute, and back over the suites to the stair;
    // then down to the Reaper's floor.
    for room in [GALLERY, STAIR, GAP, CHUTE, SUITES, CHUTE, GAP, STAIR, SPECTRAL_SERVICE] {
        go(&mut app, room, None);
        seen(&mut app);
    }
    for enemy in ["eigenghost", "decomposing_specter", "spectral_perturbation", "shift_operator"] {
        assert!(cast.contains(enemy), "the dungeon did not build {enemy}");
    }
    assert!(standing_walls(&mut app).contains("math_hotel_service_landing_lift_lock"));
    go_to(&mut app, ae::Vec2::new(332.0, 552.0), "the service lift breaker");
    tap(&mut app, bevy::prelude::KeyCode::KeyF);
    for _ in 0..30 { app.update(); }
    go(&mut app, SPECTRAL_LANDING, Some("math_hotel_service_landing_lift"));
    assert!(!standing_walls(&mut app).contains("math_hotel_spectral_landing_lift_lock"));
    go(&mut app, SPECTRAL_SERVICE, Some("math_hotel_spectral_landing_service"));
    go(&mut app, REAPER_HALL, Some("math_hotel_service_landing_east"));
    assert!(standing_walls(&mut app).contains("hylbert_reaper_treasury_seal"));
}

const CRYSTAL: &str = "hylbert_basis_crystal";

/// The live crystals of a lens room.
fn crystals_of(app: &mut bevy::prelude::App, form: &str) -> Vec<(bevy::prelude::Entity, ae::Vec2)> {
    use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
    let world = app.world_mut();
    let mut q = world.query::<(bevy::prelude::Entity, &CharacterForm, &ae::BodyKinematics, &BodyHealth)>();
    q.iter(world).filter(|(_, worn, _, health)| worn.id() == form && health.alive()).map(|(e, _, body, _)| (e, body.pos)).collect()
}

/// The turndown service shuts the suites while it is on, each of its three
/// waves comes, and its end opens the grille to the lens.
#[test]
#[ignore = "dev check: change the fight of the shifted suites"]
fn the_end_of_the_turndown_service_opens_the_way_to_the_lens() {
    use crate::common::base;
    use crate::the_noodly_temple::{room, standing, stands};
    use ambition_app::AmbitionSim as _;
    use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
    use ambition_platformer2d::combat::components::EncounterMob;
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};
    const FIGHT: &str = "spectral_turndown";
    const GRILLE: &str = "math_hotel_shifted_suites_grille";
    let shuts = format!("lockwall:{FIGHT}");
    let mut sim = room(SUITES);
    assert!(stands(&mut sim, GRILLE), "the grille is shut before the fight");
    assert!(!standing(&mut sim).contains(&shuts), "the room is open before the fight");
    sim.teleport_player((352.0, 670.0));
    let (mut shut, mut cleared, mut seen) = (false, false, Vec::new());
    for _ in 0..60 * 40 {
        sim.step(base());
        shut |= standing(&mut sim).contains(&shuts);
        // Each mob that is there is struck down, as a player who wins does.
        let world = sim.world_mut();
        let mut mobs = world.query_filtered::<(&mut BodyHealth, &CharacterForm), bevy::prelude::With<EncounterMob>>();
        for (mut health, form) in mobs.iter_mut(world) {
            if health.alive() {
                seen.push(form.id().to_owned());
                health.health.current = 0;
            }
        }
        if world.resource::<AmbitionGameSave>().data().encounter(FIGHT) == PersistedEncounterState::Cleared {
            cleared = true;
            break;
        }
    }
    assert!(shut, "the fight shut the room");
    assert_eq!(seen.len(), 7, "the three waves are seven ghosts (came: {seen:?})");
    assert!(cleared, "the fight ended when each ghost was down");
    for _ in 0..10 { sim.step(base()); }
    assert!(!stands(&mut sim, GRILLE), "the end of the fight opens the grille: {:?}", standing(&mut sim));
    assert!(!standing(&mut sim).contains(&shuts), "the room is open after the fight");
}

/// Each lens room can be solved with the blows its crystals take, its gate
/// stands until then, and the lens is lit by the last blow and not before.
#[test]
#[ignore = "dev check: change the lenses of the spectral wing"]
fn the_lenses_light_when_their_crystals_and_the_lens_are_on_one_line() {
    use ambition_platformer2d::characters::actor::CharacterForm;
    use ambition_platformer2d::combat::components::ActorDisposition;
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    const LEVEL: &str = "hylbert_basis_crystal_level";
    const RISE: &str = "hylbert_basis_crystal_rise";
    const FREE: &str = "hylbert_basis_crystal_free";
    // A blow: the crystal, the place it is near, how far to the side of it the
    // player stands (on the floor, so 0 is under it), and the damage.
    type Blow = (&'static str, f32, f32, i32);
    let rooms: [(&str, &str, Vec<Blow>); 3] = [
        (GALLERY, "spectral_lens_gallery", vec![(LEVEL, 1520.0, -60.0, 1), (LEVEL, 1552.0, -60.0, 1)]),
        (GAP, "spectral_lens_gap", vec![(LEVEL, 1624.0, 60.0, 1), (LEVEL, 1592.0, 60.0, 1), (RISE, 1848.0, 0.0, 1), (RISE, 1848.0, 0.0, 1)]),
        (SUITES, "spectral_lens_suites", vec![(CRYSTAL, 1720.0, 0.0, 99), (LEVEL, 1592.0, -60.0, 1), (LEVEL, 1624.0, -60.0, 1),
            (FREE, 1832.0, -60.0, 1), (FREE, 1864.0, -60.0, 1), (FREE, 1896.0, 0.0, 1), (FREE, 1896.0, 0.0, 1)]),
    ];
    for (room, lit, blows) in rooms {
        let gate = format!("{room}_lens_gate");
        let mut app = a_session_in(room);
        protect_the_walker(&mut app);
        let foes: Vec<bevy::prelude::Entity> = {
            let world = app.world_mut();
            let mut q = world.query::<(bevy::prelude::Entity, &ActorDisposition, &CharacterForm)>();
            q.iter(world).filter(|(_, d, worn)| d.is_hostile() && !worn.id().starts_with(CRYSTAL)).map(|(e, ..)| e).collect()
        };
        for foe in foes { app.world_mut().despawn(foe); }
        for _ in 0..30 { app.update(); }
        assert!(standing_walls(&mut app).contains(&gate), "{gate} stands before its lens is lit");
        assert!(!flag(&app, lit), "{lit} is not lit by the crystals as they first stand");
        for (i, &(form, near, aside, damage)) in blows.iter().enumerate() {
            let (node, at) = crystals_of(&mut app, form).into_iter()
                .min_by(|a, b| (a.1.x - near).abs().total_cmp(&(b.1.x - near).abs()))
                .unwrap_or_else(|| panic!("no live {form} in {room}"));
            assert!((at.x - near).abs() < 3.0, "blow {i}: {form} is at {at:?}, not at x {near}");
            let stand = |app: &mut bevy::prelude::App| {
                let world = app.world_mut();
                let mut q = world.query_filtered::<&mut ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
                for mut body in q.iter_mut(world) { body.pos = ae::Vec2::new(at.x + aside, 680.0); body.vel = ae::Vec2::ZERO; }
            };
            stand(&mut app);
            app.update();
            app.world_mut().write_message(HitEvent { status: None, origin: None,
                properties: Default::default(), contact: None, pieces: Vec::new(),
                volume: ae::Aabb::new(at, ae::Vec2::splat(21.0)).into(),
                damage, source: HitSource::Melee, attacker: None, room: None,
                target: HitTarget::Body(node), mode: HitMode::Knockback, knockback: None,
                ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
            });
            for _ in 0..60 { stand(&mut app); app.update(); }
            let now: Vec<_> = [CRYSTAL, LEVEL, RISE, FREE].iter().flat_map(|form| crystals_of(&mut app, form)).map(|(_, at)| at).collect();
            assert_eq!(flag(&app, lit), i + 1 == blows.len(), "blow {i} on {form}: the last blow lights {lit} (crystals {now:?})");
        }
        assert!(!standing_walls(&mut app).contains(&gate), "{gate} opens when its lens is lit");
    }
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

/// The Gram Reaper's basis checks share these: the Reaper, his crystals, his
/// drawn core (read as his conductor reads it), and blows.
pub(crate) mod reaper_basis {
    use super::*;
    use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::{App, Entity};

    /// The Reaper and his health, while he is in the room.
    pub fn reaper_hp(app: &mut App) -> Option<(Entity, i32)> {
        let world = app.world_mut();
        let mut bosses = world.query::<(Entity, &BossConfig, &BodyHealth)>();
        bosses.iter(world).find(|(_, config, _)| config.id == REAPER).map(|(boss, _, health)| (boss, health.current()))
    }

    pub fn guarded(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut bosses = world.query::<(&BossConfig, &BossEncounter)>();
        bosses.iter(world).any(|(c, s)| c.id == REAPER && s.guarded)
    }

    pub fn crystals(app: &mut App) -> Vec<(Entity, ae::Vec2)> {
        let world = app.world_mut();
        let mut nodes = world.query::<(Entity, &FeatureId, &BodyHealth, &ae::BodyKinematics)>();
        nodes.iter(world).filter_map(|(entity, id, hp, body)| {
            (id.0.starts_with(&format!("reaper_basis:{REAPER}:")) && hp.alive()).then_some((entity, body.pos))
        }).collect()
    }

    /// The Reaper, his health, and whether the encounter refuses damage now.
    pub fn reaper(app: &mut App) -> (Entity, i32, bool) {
        let world = app.world_mut();
        let mut bosses = world.query::<(Entity, &BossConfig, &BodyHealth)>();
        bosses.iter(world).find_map(|(entity, config, hp)| {
            (config.id == REAPER).then_some((entity, hp.current(), hp.health.invulnerable.any()))
        }).expect("the Reaper is here")
    }

    /// His gold core where his drawn frame puts it: the point his conductor
    /// measures his basis from.
    pub fn core(app: &mut App) -> ae::Vec2 {
        let (boss, ..) = reaper(app);
        let points = app.world_mut()
            .run_system_once(move |drawn: ambition_platformer2d::boss_encounter::conduct::DrawnBodies| drawn.points(boss))
            .expect("the drawn bodies read");
        let at = points.iter().find(|p| p.name == "core").expect("his sheet publishes his core").at;
        ae::Vec2::new(at[0], at[1])
    }

    pub fn hit(app: &mut App, body: Entity, damage: i32) {
        let at = app.world().get::<ae::BodyKinematics>(body).unwrap().pos;
        app.world_mut().write_message(HitEvent { status: None, origin: None,
            properties: Default::default(), contact: None, pieces: Vec::new(),
            volume: ae::Aabb::new(at, ae::Vec2::splat(21.0)).into(),
            damage, source: HitSource::Melee, attacker: None, room: None,
            target: HitTarget::Body(body), mode: HitMode::Knockback, knockback: None,
            ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
        });
    }

    pub fn distance_from_line(a: ae::Vec2, b: ae::Vec2, p: ae::Vec2) -> f32 {
        let d = b - a;
        ((p - a).x * d.y - (p - a).y * d.x).abs() / d.length()
    }

    /// The sets of three crystals on one line.
    pub fn lines(points: &[(Entity, ae::Vec2)]) -> Vec<[usize; 3]> {
        let mut found = Vec::new();
        for i in 0..points.len() {
            for j in i + 1..points.len() {
                for k in j + 1..points.len() {
                    // The middle one against the line through the two farthest
                    // apart: two crystals close together are on every line.
                    let [p, q, r] = [points[i].1, points[j].1, points[k].1];
                    let middle = [(q.distance(r), p, q, r), (p.distance(r), q, p, r), (p.distance(q), r, p, q)]
                        .into_iter().max_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
                    if distance_from_line(middle.2, middle.3, middle.1) < 3.0 {
                        found.push([i, j, k]);
                    }
                }
            }
        }
        found
    }

    /// In the hall, the player placed in the Reaper's reach (placed, not
    /// walked: the walk into this hall is the older Reaper checks', which
    /// report it when it fails).
    pub fn in_the_hall() -> App {
        let mut app = a_session_in(REAPER_HALL);
        protect_the_walker(&mut app);
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        for mut body in q.iter_mut(world) {
            body.pos = ae::Vec2::new(680.0, 672.0);
        }
        app
    }

    pub fn formed(app: &mut App, count: usize, rows: &mut std::collections::BTreeSet<String>) -> Vec<(Entity, ae::Vec2)> {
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
        let nodes: Vec<ae::Vec2> = crystals(app).into_iter().map(|(_, at)| at).collect();
        panic!("no guarded basis of {count} crystals formed (have {nodes:?}, guarded {})", guarded(app));
    }

    /// The anchored crystals: they never break, and a blow slides them.
    pub fn anchors(app: &mut App) -> Vec<(Entity, ae::Vec2)> {
        use ambition_platformer2d::characters::actor::CharacterForm;
        let found = crystals(app);
        found.into_iter().filter(|(e, _)| {
            app.world().get::<CharacterForm>(*e).is_some_and(|form| form.id().starts_with("gram_reaper_basis_anchor"))
        }).collect()
    }

    /// The anchored crystal of one kind: which ways a blow slides it.
    pub fn anchor_of(app: &mut App, kind: &str) -> Entity {
        use ambition_platformer2d::characters::actor::CharacterForm;
        anchors(app).into_iter().map(|(e, _)| e)
            .find(|e| app.world().get::<CharacterForm>(*e).is_some_and(|form| form.id() == kind))
            .unwrap_or_else(|| panic!("no {kind} in this basis"))
    }

    /// The frames a shoved crystal takes to be nearly at its place. The line
    /// he can cross moves with it, so a check does not wait longer.
    const SETTLE: usize = 14;

    /// Strike `node` from under it, on the floor, and let it settle.
    pub fn raise(app: &mut App, node: Entity) -> ae::Vec2 {
        let at = app.world().get::<ae::BodyKinematics>(node).unwrap().pos;
        stand_player_at(app, at.x);
        app.update();
        hit(app, node, 1);
        for _ in 0..SETTLE {
            stand_player_at(app, at.x);
            app.update();
        }
        app.world().get::<ae::BodyKinematics>(node).map(|body| body.pos)
            .unwrap_or_else(|| panic!("the crystal struck at {at:?} went (his core {:?}, guarded {})", core(app), guarded(app)))
    }

    /// Put the player at `x` on the hall's floor, standing still.
    pub fn stand_player_at(app: &mut App, x: f32) {
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        for mut body in q.iter_mut(world) {
            body.pos = ae::Vec2::new(x, 672.0);
            body.vel = ae::Vec2::ZERO;
        }
    }

    /// Where the line through `a` and `b` is at height `y`.
    pub fn crossing(a: ae::Vec2, b: ae::Vec2, y: f32) -> f32 {
        a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y)
    }

    /// Lure him onto the line through `a` and `b` the way a player does: by
    /// standing where his hunt (118 px from the player, on the side he is
    /// on) brings his drawn core onto it. He is never moved by hand, so this
    /// fails for a line he cannot walk onto. Returns the core he weakened
    /// with.
    pub fn lure_onto(app: &mut App, a: ae::Vec2, b: ae::Vec2) -> ae::Vec2 {
        let mut seen: Vec<(f32, ae::Vec2, usize)> = Vec::new();
        for _ in 0..1500 {
            let (boss, ..) = reaper(app);
            let centre = app.world().get::<ae::BodyKinematics>(boss).unwrap().pos;
            let at = core(app);
            // His centre when his core is on the line, at the height it is.
            let x = crossing(a, b, at.y) - (at.x - centre.x);
            // He keeps the side of the player he is on, 118 px off: stand
            // beyond the line from him. Inside the hall (its exits are at
            // the room's ends; the lock wall stands at 1408). While he is
            // still high, his core's height puts the line far off: he comes
            // down before it counts.
            let player = (x + 118.0 * (x - centre.x).signum()).clamp(120.0, 1380.0);
            stand_player_at(app, player);
            let recorded = app.world().get::<ambition_platformer2d::boss_encounter::conduct::DrawnPoints>(boss)
                .and_then(|p| p.0.iter().find(|p| p.name == "core").map(|p| ae::Vec2::new(p.at[0], p.at[1])));
            let judged = recorded.unwrap_or_else(|| core(app));
            seen.push((distance_from_line(a, b, judged), judged, crystals(app).len()));
            app.update();
            if !guarded(app) {
                let off = distance_from_line(a, b, judged);
                let last = &seen[seen.len().saturating_sub(12)..];
                let player = {
                    let world = app.world_mut();
                    let mut q = world.query_filtered::<&ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
                    q.iter(world).map(|k| k.pos).collect::<Vec<_>>()
                };
                let now = (crystals(app), crate::common::world::live_room(app), player);
                assert!(off < 12.0, "he weakened with his core {off} px off the line {a:?}-{b:?} (last frames: {last:?}; now {now:?})");
                return judged;
            }
        }
        let at = core(app);
        let (boss, ..) = reaper(app);
        let centre = app.world().get::<ae::BodyKinematics>(boss).unwrap().pos;
        let nodes = crystals(app);
        let track: Vec<_> = seen.iter().step_by(100).map(|(d, c, _)| (*d as i32, c.x as i32, c.y as i32)).collect();
        panic!("lured toward the line {a:?}-{b:?} (his core {at:?}, centre {centre:?}, the line at x {} there; crystals {nodes:?}), the Reaper never weakened; every 100 frames (off, x, y): {track:?}",
            crossing(a, b, at.y));
    }

    /// Break every crystal but `keep` (and any anchored one, which cannot
    /// break), check what is left still guards him while his core is off its
    /// line, then lure him onto it until he weakens.
    pub fn weaken_on(app: &mut App, nodes: &[(Entity, ae::Vec2)], keep: &[usize]) {
        for (i, (node, _)) in nodes.iter().enumerate() {
            if !keep.contains(&i) { hit(app, *node, 99); }
        }
        for _ in 0..4 { app.update(); }
        assert_eq!(crystals(app).len(), keep.len(), "the line's crystals stand");
        let (a, b) = (nodes[keep[0]].1, nodes[keep[keep.len() - 1]].1);
        let off = distance_from_line(a, b, core(app));
        if off > 30.0 {
            assert!(guarded(app), "crystals on a line his core is {off} px off still span the plane");
        }
        lure_onto(app, a, b);
    }

    /// Strike the anchored crystal `node` from the side away from `toward`
    /// (the player stands there), and let it settle. Returns where it went.
    pub fn shove(app: &mut App, node: Entity, toward: f32) -> ae::Vec2 {
        let at = app.world().get::<ae::BodyKinematics>(node).unwrap().pos;
        let dir = (toward - at.x).signum();
        stand_player_at(app, at.x - dir * 60.0);
        app.update();
        hit(app, node, 1);
        for _ in 0..SETTLE {
            stand_player_at(app, at.x - dir * 60.0);
            app.update();
        }
        app.world().get::<ae::BodyKinematics>(node).map(|body| body.pos)
            .unwrap_or_else(|| panic!("the crystal struck at {at:?} went (his core {:?}, guarded {})", core(app), guarded(app)))
    }

    /// Wound him to `hp`, or until a phase change makes him untouchable.
    pub fn wound_to(app: &mut App, hp: i32) {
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
}

/// The Reaper's basis is the vectors from his drawn gold core to the live
/// crystals. Phase I raises three that all break, and ANY two of them make a
/// line he can be lured onto: break the third and he stays guarded until his
/// core comes onto their line, where they no longer span the plane. Crossing
/// a line opens him far longer than breaking all but one crystal.
#[test]
#[ignore = "dev check: Gram Reaper rank deficiency on a dependent pair"]
fn the_gram_reaper_weakens_when_he_lines_up_with_a_dependent_pair() {
    use reaper_basis::*;
    let mut app = in_the_hall();
    let open_for = |app: &mut bevy::prelude::App| {
        let mut frames = 0;
        while crystals(app).is_empty() && frames < 1200 {
            app.update();
            frames += 1;
        }
        frames
    };
    let mut by_line = 0;
    for pair in [[0, 1], [0, 2], [1, 2]] {
        let nodes = formed(&mut app, 3, &mut Default::default());
        assert!(anchors(&mut app).is_empty(), "Phase I's crystals all break");
        weaken_on(&mut app, &nodes, &pair);
        assert!(crystals(&mut app).is_empty(), "the rest of a failed basis shatters with it");
        by_line = open_for(&mut app);
    }
    let again = formed(&mut app, 3, &mut Default::default());
    hit(&mut app, again[0].0, 99);
    hit(&mut app, again[1].0, 99);
    // At once, but after the blows' hitlag.
    let mut opened = false;
    for _ in 0..60 {
        app.update();
        if !guarded(&mut app) { opened = true; break; }
    }
    assert!(opened, "one crystal left opens him");
    let by_breaking = open_for(&mut app);
    assert!(by_line >= by_breaking + 90,
        "crossing the line must open him longer than breaking all but one ({by_line} vs {by_breaking} frames)");
}

/// Each phase raises a larger basis. Phase II's five include two ANCHORED
/// crystals: a blow cannot break one, only slide it away from the player, one
/// level and one up or down. Their line starts out of his reach; raise the
/// one that rises and it tilts into it, and luring him onto it weakens him. The
/// enrage's six hold a line of three anchored at its ends: break the three
/// off it, lure him on, and he weakens. Each phase lock plays its transition
/// row, and an open Reaper's heart beats.
#[test]
#[ignore = "dev check: Gram Reaper formations grow with the phases"]
fn the_gram_reapers_basis_grows_and_keeps_a_dependent_line_each_phase() {
    use reaper_basis::*;
    let mut app = in_the_hall();
    let mut rows = std::collections::BTreeSet::new();
    let first = formed(&mut app, 3, &mut rows);
    assert!(lines(&first).is_empty(), "Phase I's three crystals are not one line");
    // Open him (two broken leaves one: rank one wherever he stands), let
    // the heart start, and carry him into Phase II (65% of 34).
    hit(&mut app, first[0].0, 99);
    hit(&mut app, first[1].0, 99);
    rows.clear();
    for _ in 0..90 {
        app.update();
        let (boss, ..) = reaper(&mut app);
        if let Some(row) = app.world().get::<ambition_platformer2d::sprite_sheet::character::PinnedRow>(boss).and_then(|pin| pin.rows.first()) {
            rows.insert(row.clone());
        }
    }
    assert!(!guarded(&mut app), "one crystal left opens him");
    assert!(rows.contains("exposed") && rows.contains("exposed_beat"), "open, he collapses and his heart beats (wore {rows:?})");
    wound_to(&mut app, 22);

    rows.clear();
    let second = formed(&mut app, 5, &mut rows);
    assert!(rows.contains("phase_shift"), "the lock into Phase II plays `phase_shift` (wore {rows:?})");
    let held = anchors(&mut app);
    assert_eq!(held.len(), 2, "Phase II anchors two of its crystals");
    // Break the three that break; the anchored two survive any blow.
    for (node, _) in &second {
        if !held.iter().any(|(a, _)| a == node) { hit(&mut app, *node, 99); }
    }
    for (node, _) in &held { hit(&mut app, *node, 99); }
    for _ in 0..30 { app.update(); }
    assert_eq!(crystals(&mut app).len(), 2, "only the anchored crystals stand");
    assert!(guarded(&mut app), "two anchored crystals off his core still guard him");
    // A blow slides the level one level, away from the player.
    let (a, b) = (anchor_of(&mut app, "gram_reaper_basis_anchor"), anchor_of(&mut app, "gram_reaper_basis_anchor_rise"));
    let pos = |app: &mut bevy::prelude::App, e| app.world().get::<ae::BodyKinematics>(e).unwrap().pos;
    let before = pos(&mut app, a);
    let toward = pos(&mut app, b).x;
    let after = shove(&mut app, a, toward);
    assert!((after.y - before.y).abs() < 0.5, "a level anchor stays on its level track ({before:?} -> {after:?})");
    assert!((after.x - before.x).abs() > 30.0, "a blow shoves an anchor along its track ({before:?} -> {after:?})");
    assert!((after.x - before.x).signum() == (toward - before.x).signum(), "it slides away from the player");
    // Out of his reach at first: raise the other until their line meets his
    // core's height inside the hall, well clear of both. A few blows do it.
    let before = pos(&mut app, b);
    let after = raise(&mut app, b);
    assert!((after.x - before.x).abs() < 0.5, "a rising anchor stays on its upright track ({before:?} -> {after:?})");
    assert!(after.y < before.y - 20.0, "struck from below, it goes up ({before:?} -> {after:?})");
    let mut blows = 2;
    loop {
        let (pa, pb) = (pos(&mut app, a), pos(&mut app, b));
        let x = crossing(pa, pb, core(&mut app).y);
        if (360.0..1240.0).contains(&x) && (x - pa.x).abs() > 60.0 && (x - pb.x).abs() > 60.0 { break; }
        assert!(blows < 6, "six blows did not bring the anchors' line into his reach (crossing at {x}: {pa:?} {pb:?})");
        raise(&mut app, b);
        blows += 1;
    }
    assert!(guarded(&mut app), "a line he is not on does not open him");
    let (pa, pb) = (pos(&mut app, a), pos(&mut app, b));
    lure_onto(&mut app, pa, pb);
    wound_to(&mut app, 9);

    rows.clear();
    let third = formed(&mut app, 6, &mut rows);
    assert!(rows.contains("ascend"), "the lock into the enrage plays `ascend` (wore {rows:?})");
    assert_eq!(anchors(&mut app).len(), 2, "the enrage anchors two of its crystals");
    let third_lines = lines(&third);
    assert_eq!(third_lines.len(), 1, "the enrage has one line of three");
    weaken_on(&mut app, &third, &third_lines[0]);
    // The last opening ends him: the treasury opens, and stays open.
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};
    let seal = "hylbert_reaper_treasury_seal";
    let cleared = |app: &bevy::prelude::App| matches!(app.world().resource::<AmbitionGameSave>().data().boss(REAPER), PersistedEncounterState::Cleared);
    assert!(standing_walls(&mut app).contains(seal), "the seal stands while he lives");
    for _ in 0..40 {
        if reaper_hp(&mut app).is_none_or(|(boss, hp)| { if hp > 0 { hit(&mut app, boss, 4); } hp <= 0 }) { break; }
        for _ in 0..3 { app.update(); }
    }
    for _ in 0..600 {
        app.update();
        if cleared(&app) { break; }
    }
    assert!(cleared(&app), "his defeat is saved (he has {:?})", reaper_hp(&mut app));
    for _ in 0..30 { app.update(); }
    assert!(!standing_walls(&mut app).contains(seal), "the seal opens when he falls");
    go(&mut app, "math_hotel_spectral_treasury", Some("math_hotel_gram_reaper_east"));
    go(&mut app, REAPER_HALL, Some("math_hotel_spectral_treasury_west"));
    assert!(!standing_walls(&mut app).contains(seal), "the seal stays open");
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
    play_through(app, pick, switch, |_| {})
}

/// [`play`], with `between` run while the goat's door goes up: no talk is open.
fn play_through(
    app: &mut bevy::prelude::App,
    pick: u8,
    switch: bool,
    between: impl FnOnce(&mut bevy::prelude::App),
) -> Round {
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
    between(app);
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

/// A round that is loaded in the middle goes on: the doors are in the save, and
/// the talk's own numbers are not. Every answer won with door 0 and door 0.
#[test]
#[ignore = "dev check: change the rooms, people or show of Hylbert's Hotel"]
fn a_round_that_is_loaded_in_the_middle_keeps_its_doors() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, BALLROOM, Some("math_hotel_lobby_ballroom"));
    for (pick, switch) in [(1, true), (2, false)] {
        let round = play_through(&mut app, pick, switch, |app| {
            use bevy::ecs::system::RunSystemOnce as _;
            app.world_mut()
                .run_system_once(ambition_platformer2d::dialog::retire_dialogue_runner)
                .expect("the runner of the last session ends");
        });
        assert_eq!(round.won, switch == (round.pick != round.car), "{round:?}");
        if round.won {
            the_show_goes_on(&mut app);
        }
    }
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
