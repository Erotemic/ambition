//! A placement whose `present_when` changes while its room is live arrives
//! or leaves then.
//!
//! A room answers each `present_when` (an `NpcSpawn`'s, a `BossSpawn`'s)
//! when its plan is prepared. Before, a body was not added or taken away
//! while the room stood, so a game show kept its prizes in other rooms. Now
//! each live room keeps the answers it last acted on ([`RoomPresence`], on
//! its root). When a flag's answer changes, each placement that reads it is
//! built then, with its authored identity, through the runtime construction
//! commit; or it leaves the world. Only a change acts: a body that falls or
//! is knocked out while its flag holds is not built again.

use std::collections::BTreeMap;

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::placements::PresenceCondition;

pub use ambition_platformer2d_world::placements::RoomPresence;
use ambition_platformer2d_world::placements::PresenceFact;
use ambition_characters::control::SessionParticipants;

// A resident leaves when the seat joins. Keep the note until the next room build.
fn answer(fact: &PresenceFact, flag: impl Fn(&str) -> bool, party: Option<&SessionParticipants>, memo: Option<&RoomPresence>) -> bool {
    match fact {
        PresenceFact::Flag(key) => flag(key),
        PresenceFact::Home(id) => memo.is_some_and(|m| m.0.get(fact) == Some(&true))
            || party.is_some_and(|members| members.has_home(id)),
    }
}

/// One live room's work this tick.
struct Change {
    root: Entity,
    room: LiveRoomInstance,
    spec: ambition_platformer2d_world::rooms::RoomSpec,
    answers: BTreeMap<PresenceFact, bool>,
    /// Flags whose answer changed.
    changed: Vec<PresenceFact>,
}

/// What [`answer_live_presence`] reads, kept between ticks: a new query looks
/// at every archetype in the world.
type PresenceReads<'w, 's> = (
    ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>,
    Query<'w, 's, (Entity, &'static LiveRoomInstance, Option<&'static RoomPresence>), With<RoomInstanceRoot>>,
    Query<'w, 's, &'static SessionParticipants>,
    Option<Res<'w, ambition_persistence::save::AmbitionGameSave>>,
);

/// Answer each live room's `present_when` flags; build or retire the
/// placements whose flag changed.
pub fn answer_live_presence(world: &mut World, state: &mut bevy::ecs::system::SystemState<PresenceReads>) {
    let changes = {
        let Ok((specs, roots, seats, save)) = state.get(world) else {
            return;
        };
        let flag = |flag: &str| save.as_ref().is_some_and(|save| save.data().flag(flag));
        let mut changes = Vec::new();
        for (root, room, memo) in &roots {
            let Some(definition) = specs.definition_in(*room) else { continue };
            let spec = specs.rooms().spec(definition);
            let read = |fact: &PresenceFact| answer(fact, flag, seats.single().ok(), memo);
            // Nearly every tick: no flag changed. Say so with no map to build.
            if memo.is_some_and(|memo| conditions(spec).flat_map(PresenceCondition::facts)
                .all(|name| memo.0.get(name).is_some_and(|set| *set == read(name))))
            {
                continue;
            }
            let answers: BTreeMap<PresenceFact, bool> =
                conditions(spec).flat_map(PresenceCondition::facts).map(|name| (name.to_owned(), read(name))).collect();
            if answers.is_empty() {
                continue;
            }
            let changed: Vec<PresenceFact> = match memo {
                None => Vec::new(),
                Some(memo) => answers.iter().filter(|(flag, set)| memo.0.get(*flag) != Some(set)).map(|(flag, _)| flag.clone()).collect(),
            };
            if memo.is_some() && changed.is_empty() {
                continue;
            }
            changes.push(Change { root, room: *room, spec: spec.clone(), answers, changed });
        }
        changes
    };
    for change in changes {
        let Change { root, room, spec, answers, changed } = change;
        world.entity_mut(root).insert(RoomPresence(answers.clone()));
        if changed.is_empty() {
            continue;
        }
        let present = |condition: &PresenceCondition| condition.evaluate(|name| answers.get(name).copied().unwrap_or(false));
        let read_changed = |condition: &PresenceCondition| condition.facts().any(|name| changed.iter().any(|flag| flag == name));
        // Each placement and boss that reads a changed flag: here now, or not.
        let mut arriving_records = Vec::new();
        let mut arriving_bosses = Vec::new();
        let mut leaving = Vec::new();
        for record in &spec.placements {
            let Some(condition) = record.present_when.as_ref().filter(|condition| read_changed(condition)) else { continue };
            if present(condition) { arriving_records.push(record.clone()) } else { leaving.push(record.id.0.clone()) }
        }
        for boss in &spec.boss_spawns {
            let Some(condition) = boss.payload.present_when.as_ref().filter(|condition| read_changed(condition)) else { continue };
            if present(condition) { arriving_bosses.push(boss.id.clone()) } else { leaving.push(boss.id.clone()) }
        }
        retire(world, room, &leaving);
        arriving_records.retain(|record| !is_live(world, room, &record.id.0));
        arriving_bosses.retain(|boss| !is_live(world, room, boss));
        if arriving_records.is_empty() && arriving_bosses.is_empty() {
            continue;
        }
        // An arrival authored `arrives_in: Behind` comes in behind the
        // playable plane: a prize behind a stage door, which its scene
        // brings forward when the door is up.
        let behind: Vec<String> = arriving_records
            .iter()
            .filter(|record| record.arrives_in == ambition_platformer2d_world::rooms::SpawnPlane::Behind)
            .map(|record| record.id.0.clone())
            .chain(
                arriving_bosses
                    .iter()
                    .filter(|boss| {
                        spec.boss_spec(boss)
                            .is_some_and(|boss| boss.arrives_in == ambition_platformer2d_world::rooms::SpawnPlane::Behind)
                    })
                    .cloned(),
            )
            .collect();
        if let Err(why) = build(world, root, &spec, arriving_records, &arriving_bosses) {
            error!("room `{}`: a placement whose `present_when` came true could not be built: {why}", spec.id);
        }
        for id in behind {
            for body in bodies_of(world, room, &id) {
                if world.get::<ambition_platformer2d_core::body_clusters::BodyKinematics>(body).is_some() {
                    world.entity_mut(body).insert(ambition_platformer2d_core::DepthPlane::BEHIND);
                }
            }
        }
    }
}

fn conditions(spec: &ambition_platformer2d_world::rooms::RoomSpec) -> impl Iterator<Item = &PresenceCondition> {
    spec.placements
        .iter()
        .filter_map(|record| record.present_when.as_ref())
        .chain(spec.props.iter().filter_map(|prop| prop.present_when.as_ref()))
        .chain(spec.boss_spawns.iter().filter_map(|boss| boss.payload.present_when.as_ref()))
}

/// The bodies of placement `id` in `room`: its root and every body minted
/// from it.
fn bodies_of(world: &mut World, room: LiveRoomInstance, id: &str) -> Vec<Entity> {
    let placement = SimId::placement(id);
    let descendant = format!("{}/", placement.as_str());
    let mut bodies = world.query::<(Entity, &SimId, &InRoomInstance)>();
    bodies
        .iter(world)
        .filter(|(_, sim, at)| at.0 == room && (**sim == placement || sim.as_str().starts_with(&descendant)))
        .map(|(entity, ..)| entity)
        .collect()
}

fn is_live(world: &mut World, room: LiveRoomInstance, id: &str) -> bool {
    !bodies_of(world, room, id).is_empty()
}

fn retire(world: &mut World, room: LiveRoomInstance, ids: &[String]) {
    for id in ids {
        for body in bodies_of(world, room, id) {
            if let Some(rig) = world.get::<ambition_characters::actor::LimbRig>(body) {
                let limbs: Vec<_> = rig.limbs.values().copied().collect();
                for limb in limbs {
                    world.despawn(limb);
                }
            }
            world.despawn(body);
        }
    }
}

/// Build the arriving placements and bosses in the room of `root`, as the
/// room's plan builds them, through one runtime commit.
fn build(
    world: &mut World,
    root: Entity,
    spec: &ambition_platformer2d_world::rooms::RoomSpec,
    records: Vec<ambition_platformer2d_world::placements::PlacementRecord>,
    bosses: &[String],
) -> Result<(), String> {
    materialize(world, root, spec, records, bosses, None)
}

/// Build authored placements and bosses of `spec` (the room that authors
/// them, which names their identity and provenance) in the live room of
/// `root`, which can be another room, through one runtime commit. With
/// `relocate`, each body's feet are put there: an occurrence that lies away
/// from its record (a traveler walking into a live room). The one road for
/// a placement that arrives while its room stands, here and in
/// `journey_dormancy`. `Err` builds nothing.
pub fn materialize(
    world: &mut World,
    root: Entity,
    spec: &ambition_platformer2d_world::rooms::RoomSpec,
    records: Vec<ambition_platformer2d_world::placements::PlacementRecord>,
    bosses: &[String],
    relocate: Option<ambition_platformer2d_core::Vec2>,
) -> Result<(), String> {
    // An erased placement arrives nowhere (story mechanics SM7).
    let erased = |id: &str| {
        world
            .get_resource::<ambition_persistence::save::AmbitionGameSave>()
            .is_some_and(|save| save.data().flag(&ambition_persistence::save_data::erased_flag(id)))
    };
    let records: Vec<_> = records.into_iter().filter(|record| !erased(record.id.as_str())).collect();
    let paths = ambition_platformer2d_world::rooms::kinematic_path_lookup(&spec.kinematic_paths);
    let cast = world
        .get_resource::<ambition_characters::session_cast::ActiveSessionCast>()
        .and_then(|cast| cast.cast())
        .cloned();
    let mut rows = Vec::new();
    if !records.is_empty() {
        let registry = world
            .get_resource::<ambition_platformer2d_construction::placements::PlacementLoweringRegistry>()
            .ok_or("the placement capability is not installed")?;
        let plan = registry.plan_room(&spec.id, &paths, &records).map_err(|error| error.to_string())?;
        rows.extend(ambition_platformer2d_construction::placement_requests(
            &plan, spec, &paths,
            ambition_platformer2d_construction::PlacementStart::Entrance,
        ));
    }
    if !bosses.is_empty() {
        let mut only = spec.clone();
        only.enemy_spawns.clear();
        only.boss_spawns.retain(|boss| bosses.contains(&boss.id));
        let catalog = world
            .get_resource::<ambition_boss_encounter::ActiveSessionBosses>()
            .map(|bosses| bosses as &dyn ambition_platformer2d_construction::RoleRowPlanner);
        rows.extend(
            ambition_platformer2d_construction::authored_actor_requests(&only, &paths, cast.as_ref(), catalog)
                .map_err(|error| error.to_string())?,
        );
    }
    if let Some(at) = relocate {
        for row in &mut rows {
            ambition_platformer2d_construction::relocate_request(row, at);
        }
    }
    if rows.is_empty() {
        return if relocate.is_some() { Err("the placement lowered to nothing".into()) } else { Ok(()) };
    }
    let context = ambition_platformer2d_construction::runtime::RuntimeConstruction::prepare(world, root, 1)?;
    let states: BTreeMap<SimId, &()> = BTreeMap::new();
    context.commit(world, rows, &BTreeMap::new(), &states, |_, _| {})?;
    Ok(())
}

/// Give each room that went live this tick the answers its plan was built
/// with, before any scene of it plays. A room's plan is promoted only while
/// the save answers its flags as the plan did, so at the commit the save's
/// answers are the plan's. A scene can set a flag in the first tick of its
/// room (Halfway Siding's arrival sets `intro_departed`); without this the
/// first answer would be taken after it, and the placement that reads that
/// flag would never arrive.
pub fn seed_room_presence(
    seats: Query<&SessionParticipants>,
    mut commands: Commands,
    specs: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    roots: Query<(Entity, &LiveRoomInstance), (With<RoomInstanceRoot>, Without<RoomPresence>)>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
) {
    let flag = |flag: &str| save.as_ref().is_some_and(|save| save.data().flag(flag));
    let read = |fact: &PresenceFact| answer(fact, flag, seats.single().ok(), None);
    for (root, room) in &roots {
        let Some(definition) = specs.definition_in(*room) else { continue };
        let answers: BTreeMap<PresenceFact, bool> =
            conditions(specs.rooms().spec(definition)).flat_map(PresenceCondition::facts).map(|name| (name.to_owned(), read(name))).collect();
        if !answers.is_empty() {
            commands.entity(root).insert(RoomPresence(answers));
        }
    }
}

/// Live presence: placements arrive and leave as their flags change.
pub struct LivePresencePlugin;

impl Plugin for LivePresencePlugin {
    fn build(&self, app: &mut App) {
        install(app);
    }
}

fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::{GameplaySimulationRoot, Platformer2dSimulationPhase, SimScheduleExt as _};
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        seed_room_presence
            .in_set(GameplaySimulationRoot)
            .in_set(Platformer2dSimulationPhase::RoomTransition)
            .after(ambition_platformer2d_shared_tangle::schedule::RoomTransitionSet::Apply),
    );
    app.add_systems(
        sim,
        answer_live_presence
            .in_set(GameplaySimulationRoot)
            .after(Platformer2dSimulationPhase::CoreSimulation),
    );
}
