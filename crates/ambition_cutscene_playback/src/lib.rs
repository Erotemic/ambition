//! Cutscene playback: the native service that plays authored scripts.
//!
//! The cutscene script format, its stepper and the live playback resources
//! are the value contract ([`ambition_cutscene`]: pure data and ECS
//! resources, no renderer). This crate is the player. It reads triggers from
//! [`ambition_cutscene::CutsceneTriggerQueue`], starts and advances the
//! active cutscene, holds the room it plays in, and applies its side effects
//! (save-flag writes via [`ambition_persistence::save::AmbitionGameSave`]).
//!
//! A selected contribution: the simulation core names neither this crate nor
//! the value contract's playback systems. [`CutsceneSchedulePlugin`] brings
//! everything playback needs with it: its state, its systems in the core's
//! cutscene phase, its input context, the script port a module asks through,
//! its session retirement, and (through [`register_rollback_state`]) its
//! rollback rows. A composition that leaves it out plays no cutscene and
//! offers no `play_cutscene` port.

#[cfg(test)]
#[path = "../../ambition_input/tests/support/catalog.rs"]
mod fixture_catalog;
mod attempt;
mod input_context;
mod listeners;
mod rollback_registration;
mod script_port;

pub use input_context::declare_cutscene_input_context;
pub use script_port::{CutsceneAsk, CutsceneAsks, MAX_CUTSCENE_ASKS};

use bevy::prelude::*;

use ambition_cutscene::{ActiveCutscene, CutsceneEvent, CutsceneLibrary, CutsceneRuntime, PlayingCutscene};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;

use ambition_cutscene::CutsceneTriggerQueue;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;

/// Bevy system: queue the cutscene each room the session entered on this tick
/// says it starts (`RoomMetadata::entry_cutscene`, the LDtk level field
/// `entry_cutscene`), for that room. `drain_cutscene_triggers` skips a cutscene
/// that was seen. Which rooms were entered is the room owner's record
/// ([`RoomEntries`]): once per room id as it becomes live, and none during a
/// room replay.
///
/// [`RoomEntries`]: ambition_platformer2d_world::rooms::RoomEntries
pub fn auto_trigger_room_cutscenes(
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    entries: ambition_platformer2d_world::rooms::RoomEntriesRef,
    mut queue: ResMut<CutsceneTriggerQueue>,
) {
    for entry in entries.entered() {
        let cutscene = rooms
            .definition_in(entry.room)
            .and_then(|definition| rooms.rooms().spec(definition).metadata.entry_cutscene.as_ref());
        if let Some(cutscene) = cutscene {
            queue.request_in(cutscene, entry.room.ordinal());
        }
    }
}

/// Queue the cutscene of each authored trigger volume a player body stands
/// in (`RoomSpec::cutscene_triggers`), for the volume's room.
///
/// It asks every tick a body is inside, and that is safe only for a script
/// that remembers it was seen: the queue keeps one copy, the drain skips a
/// seen script, and the seen flag is applied (`GameplayEffects`) on the tick
/// the cutscene ends, before this phase runs again. So a trigger whose script
/// has no seen flag, or one already seen, asks nothing.
pub fn trigger_cutscenes_in_volumes(
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    players: Query<(Entity, &ambition_platformer2d_core::BodyKinematics), With<ambition_characters::control::DrivingParticipant>>,
    library: Res<CutsceneLibrary>,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    active: Res<ActiveCutscene>,
    mut queue: ResMut<CutsceneTriggerQueue>,
) {
    for (instance, definition) in rooms.live_rooms() {
        for trigger in &rooms.rooms().spec(definition).cutscene_triggers {
            let unseen = library
                .get(&trigger.cutscene)
                .and_then(|script| script.seen_flag.as_deref())
                .is_some_and(|seen| !save.data().flag(seen));
            let room = Some(instance.ordinal());
            if !unseen || active.plays_in(&trigger.cutscene, room) || active.failed_in(&trigger.cutscene, room) {
                continue;
            }
            // A scene that belongs after a fight waits for its clear.
            let fought = trigger.after_encounter.as_deref().is_none_or(|encounter| {
                save.data().encounter(encounter) == ambition_persistence::save_data::PersistedEncounterState::Cleared
            });
            if !fought {
                continue;
            }
            let (min, max) = (trigger.min, trigger.min + trigger.size);
            let inside = players.iter().filter(|(body, _)| live.of(*body) == Some(instance)).any(|(_, kin)| {
                let half = kin.size() * 0.5;
                let (lo, hi) = (kin.pos - half, kin.pos + half);
                lo.x < max.x && hi.x > min.x && lo.y < max.y && hi.y > min.y
            });
            if inside {
                queue.request_in(trigger.cutscene.clone(), instance.ordinal());
            }
        }
    }
}

/// Drain the trigger queue: start each cutscene whose room has none playing
/// (SIMULATION-ISLANDS N4). Skips any that have already had their seen flag
/// set.
pub fn drain_cutscene_triggers(
    mut commands: Commands,
    mut queue: ResMut<CutsceneTriggerQueue>,
    library: Res<CutsceneLibrary>,
    mut active: ResMut<ActiveCutscene>,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_cutscene::CutsceneSettings>,
    (rooms, bodies, objects): (
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
        Query<CastBody>,
        Query<CastObject>,
    ),
) {
    // One trigger starts per room; the rest wait their turn. Two rooms entered
    // on one tick each start their entry cutscene, and each room is announced
    // once (`RoomEntries`), so a trigger kept waiting is never dropped. A
    // cutscene of the whole world waits for every room's to end, and the
    // triggers behind it wait with it.
    let mut pending = std::mem::take(&mut queue.0).into_iter();
    while let Some(trigger) = pending.next() {
        if replay.as_ref().is_some_and(|replay| !replay.allows(trigger.room.map(LiveRoomInstance::from_ordinal))) {
            queue.0.push(trigger);
            continue;
        }
        let skipped = |commands: &mut Commands| script_port::notify(
            commands, trigger.room, trigger.run, ambition_extension_sdk::action::ActionStage::Failed, "cutscene_not_played",
        );
        let Some(script) = trigger.scene.as_deref().or_else(|| library.get(&trigger.id)) else {
            skipped(&mut commands);
            continue;
        };
        if let Some(seen) = script.seen_flag.as_ref() {
            if save.data().flag(seen) {
                skipped(&mut commands);
                continue;
            }
        }
        // A run that failed here does not start again in this room instance
        // (Q191): its trigger would retry it on every tick it fires.
        if active.failed_in(&trigger.id, trigger.room) {
            skipped(&mut commands);
            continue;
        }
        // A scene of the whole world that holds no one plays beside the
        // others (`CutsceneScript::holds_no_one`).
        let beside = trigger.room.is_none() && script.holds_no_one();
        if !(beside || active.can_start(trigger.room)) || active.plays_in(&trigger.id, trigger.room) {
            let of_the_world = trigger.room.is_none();
            queue.0.push(trigger);
            if of_the_world {
                break;
            }
            continue;
        }
        let mut runtime = CutsceneRuntime::new(script.clone().admit(|flag| save.data().flag(flag)));
        runtime.settings = match trigger.room {
            Some(room) => settings.in_live_room(Some(LiveRoomInstance::from_ordinal(room))),
            None => settings.of_subject(None),
        }.copied().unwrap_or_default();
        let roles = bind_roles(script, trigger.room, &rooms, &bodies, &objects);
        // A required wait about a role this run could not cast would hold the
        // scene, and its cast, forever: no later tick casts a role of this
        // kind. The run is refused; a trigger asks again when it next fires.
        let uncast = runtime.script.uncast_required_roles(&roles);
        if !uncast.is_empty() {
            warn!(
                "cutscene `{}` does not start: a required wait names {}, which it could not cast",
                script.id,
                uncast.iter().map(|role| format!("`@{role}`")).collect::<Vec<_>>().join(", "),
            );
            skipped(&mut commands);
            continue;
        }
        let mut playing = PlayingCutscene::new(runtime, trigger.room);
        playing.run = trigger.run;
        active.start(playing.with_roles(roles));
        script_port::notify(&mut commands, trigger.room, trigger.run,
            ambition_extension_sdk::action::ActionStage::Applied, "cutscene_started");
    }
    queue.0.extend(pending);
}

/// Bind each of `script`'s roles as it starts (SS7): the one live body of a
/// character in the scene's room (in the world, for a scene of the whole
/// world), the body of a placement, or, for a late cast, what the scene can
/// already find. A role with no such body, or with more than one, stays
/// unbound: each call naming it is refused, never given another body. A late
/// cast is tried again each tick until it binds ([`bind_late_roles`]).
fn bind_roles(
    script: &ambition_cutscene::CutsceneScript,
    room: Option<u32>,
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bodies: &Query<CastBody>,
    objects: &Query<CastObject>,
) -> Vec<(String, String)> {
    cast_roles(script, room, rooms, bodies, objects, true)
}

/// [`bind_roles`], saying nothing of a role it cannot cast when `tell` is
/// false (a trigger asks every tick whether a room can cast its scene).
fn cast_roles(
    script: &ambition_cutscene::CutsceneScript,
    room: Option<u32>,
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bodies: &Query<CastBody>,
    objects: &Query<CastObject>,
    tell: bool,
) -> Vec<(String, String)> {
    let mut bound: Vec<(String, String)> = Vec::new();
    for (role, cast) in &script.roles {
        match find_cast(cast, room, &bound, rooms, bodies, objects) {
            Ok(id) => bound.push((role.clone(), id)),
            Err(found) if tell && !cast.binds_late() => warn!(
                "cutscene `{}`: role `@{role}` ({cast:?}) found {found} live bodies, so it is not bound",
                script.id,
            ),
            Err(_) => {}
        }
    }
    bound
}

/// A body a role can be cast as.
type CastBody = (
    Entity,
    &'static ambition_characters::actor::CharacterForm,
    &'static ambition_platformer2d_shared_tangle::sim_id::SimId,
    Option<&'static ambition_characters::actor::BodyHealth>,
);

/// A physical object a role can be cast as: its identity, its held form and
/// who holds it.
type CastObject = (
    &'static ambition_platformer2d_shared_tangle::sim_id::SimId,
    &'static ambition_held_items::GroundItem,
    &'static ambition_held_items::ItemCustody,
);

/// The one identity `cast` names now, or how many candidates it found.
fn find_cast(
    cast: &ambition_cutscene::RoleCast,
    room: Option<u32>,
    bound: &[(String, String)],
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bodies: &Query<CastBody>,
    objects: &Query<CastObject>,
) -> Result<String, usize> {
    use ambition_cutscene::RoleCast;
    use ambition_platformer2d_shared_tangle::sim_id::SimId;
    let here = |body: Entity| room.is_none() || rooms.of(body).map(|at| at.ordinal()) == room;
    let live = |health: Option<&ambition_characters::actor::BodyHealth>| health.is_none_or(|health| health.alive());
    let mut found: Vec<&SimId> = match cast {
        RoleCast::Character(character) | RoleCast::FirstOf(character) => bodies
            .iter()
            .filter(|(body, worn, _, health)| worn.0.as_str() == character && live(*health) && here(*body))
            .map(|(_, _, id, _)| id)
            .collect(),
        RoleCast::Placement(placement) => {
            let placed = SimId::placement(placement);
            bodies
                .iter()
                .filter(|(body, _, id, health)| **id == placed && live(*health) && here(*body))
                .map(|(_, _, id, _)| id)
                .collect()
        }
        RoleCast::HeldBy { role, item } => {
            let Some(holder) = bound.iter().find(|(name, _)| name == role).map(|(_, id)| id.as_str()) else {
                return Err(0);
            };
            objects
                .iter()
                .filter(|(_, ground, custody)| {
                    ground.spec.id == *item
                        && matches!(**custody, ambition_held_items::ItemCustody::Held { holder: body }
                            if bodies.get(body).is_ok_and(|(_, _, id, _)| id.as_str() == holder))
                })
                .map(|(id, _, _)| id)
                .collect()
        }
    };
    if matches!(cast, RoleCast::FirstOf(_)) {
        found.sort();
        found.truncate(1);
    }
    match found.as_slice() {
        [one] => Ok(one.as_str().to_owned()),
        none_or_many => Err(none_or_many.len()),
    }
}

/// Bind each late role ([`RoleCast::binds_late`]) of each playing cutscene
/// that is not bound yet and can be found now. A bound role is never bound
/// again. (sim, before the cutscene's beats are read) A room replay binds
/// only the replayed room's cutscenes, as their ticker plays only them.
pub fn bind_late_roles(
    mut active: ResMut<ActiveCutscene>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    bodies: Query<CastBody>,
    objects: Query<CastObject>,
) {
    for cutscene in active.iter_mut() {
        if replay.as_ref().is_some_and(|replay| !replay.allows(cutscene.room.map(LiveRoomInstance::from_ordinal))) {
            continue;
        }
        let script = cutscene.runtime.script.clone();
        for (role, cast) in script.roles.iter().filter(|(_, cast)| cast.binds_late()) {
            if cutscene.role(role).is_some() {
                continue;
            }
            if let Ok(id) = find_cast(cast, cutscene.room, &cutscene.roles, &rooms, &bodies, &objects) {
                cutscene.roles.push((role.clone(), id));
            }
        }
    }
}

/// Run condition of [`bind_late_roles`]: a playing cutscene has a late role
/// not bound yet.
pub fn a_late_role_is_unbound(active: Res<ActiveCutscene>) -> bool {
    active.iter().any(|cutscene| {
        cutscene.runtime.script.roles.iter().any(|(role, cast)| cast.binds_late() && cutscene.role(role).is_none())
    })
}

/// A playing cutscene's bound roles, as the authored-call boundary takes them.
/// A run's roles, each naming its body in the run's own live room: the same
/// script playing in two live instances of one room binds the same ids.
fn role_bindings(roles: &[(String, String)], room: Option<u32>) -> ambition_authored_logic::RoleBindings {
    roles.iter().fold(Default::default(), |bindings: ambition_authored_logic::RoleBindings, (role, id)| {
        bindings.bind(role.clone(), ambition_platformer2d_shared_tangle::sim_id::SimId::from_snapshot(id.clone()))
    }).in_room(room.map(LiveRoomInstance::from_ordinal))
}

/// END a cutscene: mark it seen and tear it down. THE ONE ENDING.
///
/// ⛔⛔ THIS RULE WAS WRITTEN TWICE, once per way a cutscene can stop. Skipping
/// and completing each read `script.seen_flag`, set it, nulled the runtime and
/// reset the presentation -- the same four steps, side by side in one function.
/// ⇒ "What it MEANS for a cutscene to end" had two authorities, and a third
/// ending (a cancel, a room change, an abandoned session) would have had to
/// remember all four steps from scratch. Forgetting the flag is the expensive
/// half: the cutscene has no record of having played, so it plays again every
/// time its trigger is met.
///
/// ⚠ The flag is `Option` because not every script asks to be remembered; a
/// script with no `seen_flag` ends without recording anything, which is a
/// different thing from ending without being marked.
///
/// Ending takes the cutscene out of [`ActiveCutscene`]: its playback, picture,
/// room and skip hold go with it. Returns the seen flag to set, which the
/// caller writes with the cutscene's other flags ([`write_cutscene_flags`]).
#[must_use]
fn end_cutscene(cutscene: PlayingCutscene) -> Option<String> {
    cutscene.runtime.script.seen_flag.clone()
}

/// Write the flags a cutscene set this tick, dated in the room it plays for
/// (ISL-2d): through `SetFlagsRequested`, so a rewind of that room takes them
/// back and the quests they moved, as it does a switch's. A composition with
/// no flag channel writes the save directly.
fn write_cutscene_flags(
    flags: Vec<(String, bool)>,
    written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
    requests: Option<&mut Messages<ambition_combat::events::SetFlagsRequested>>,
    save: &mut ambition_persistence::save::AmbitionGameSave,
) {
    match requests {
        Some(requests) => {
            for (id, on) in flags {
                requests.write(ambition_combat::events::SetFlagsRequested {
                    changes: vec![(id, on)],
                    reply: None,
                    written
                });
            }
        }
        None => {
            for (id, on) in flags {
                save.data_mut().set_flag(id, on);
            }
        }
    }
}

/// Run condition of [`tick_active_cutscene`]: a cutscene plays. Otherwise the
/// tick would only write the resource back unchanged.
pub fn a_cutscene_plays(active: bevy::prelude::Res<ActiveCutscene>) -> bool {
    active.is_playing()
}

/// Run condition of [`project_cutscene_hold`]: a cutscene plays, or a body
/// it held is still owed its release.
pub fn a_cutscene_hold_is_owed(
    active: Res<ActiveCutscene>,
    held: Query<&ambition_characters::control::ControlHolds>,
    floors: Query<(), With<ambition_combat::components::SceneDamageFloor>>,
    cast: Query<&ambition_characters::actor::BodyHealth, With<ambition_characters::control::ActorControl>>,
) -> bool {
    active.is_playing() || !floors.is_empty()
        || held.iter().any(|holds| holds.holds(ambition_characters::control::ControlHold::Cutscene))
        || cast.iter().any(|health| health.health.invulnerable.holds(ambition_characters::actor::Invulnerability::CUTSCENE))
}

/// Tell the presentation what the playing scenes show
/// ([`ScenePresentation`]): each live room's camera direction (the scene that
/// holds the room, as [`ActiveCutscene::of_room`] picks it) and each scene's
/// line, with the seat that answers it ([`PlayingCutscene::answering_seat`],
/// which the tick reads too). Written after the tick, on live ticks only: a
/// replay presents nothing.
///
/// [`ScenePresentation`]: ambition_platformer2d_shared_tangle::lifecycle::ScenePresentation
/// [`PlayingCutscene::answering_seat`]: ambition_cutscene::PlayingCutscene::answering_seat
pub fn publish_scene_presentation(
    names: ambition_characters::control::PlayerNames,
    active: Res<ActiveCutscene>,
    roots: Query<&LiveRoomInstance, With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>>,
    drivers: Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut shown: ResMut<ambition_platformer2d_shared_tangle::lifecycle::ScenePresentation>,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::{SceneCamera, SceneLine, ScenePresentation};
    let mut cameras: Vec<(u32, SceneCamera)> = roots
        .iter()
        .filter_map(|room| {
            let camera = active.of_room(Some(room.ordinal()))?.presentation.camera?;
            Some((room.ordinal(), SceneCamera { from: camera.from, to: camera.to, progress: camera.progress, zoom: camera.zoom }))
        })
        .collect();
    cameras.sort_by_key(|(room, _)| *room);
    let lines = active
        .iter()
        .filter_map(|playing| {
            let (speaker, text) = playing.line()?;
            let seat = playing.answering_seat(
                drivers.iter().map(|(driver, body)| (driver.0, rooms.of(body).map(|at| at.ordinal()))),
                ambition_characters::control::PlayerSlot::PRIMARY,
            );
            Some(SceneLine {
                room: playing.room,
                script_id: playing.script_id().to_owned(),
                speaker: speaker.to_owned(),
                speaker_character_id: playing.presentation.speaker_character_id.clone(),
                text: names.address(seat, text).into_owned(),
                elapsed: playing.runtime.elapsed,
                answering_seat: seat.0,
            })
        })
        .collect();
    let now = ScenePresentation { cameras, lines };
    if *shown != now {
        *shown = now;
    }
}

/// Tell each live room whether a scene holds it ([`SceneHold`] on its root),
/// in the room's own vocabulary: a reader such as the story tick asks the
/// room, not playback. Written after the tick, so the tick a scene ends
/// releases its room; a room hidden for another's replay keeps its value.
///
/// [`SceneHold`]: ambition_platformer2d_shared_tangle::lifecycle::SceneHold
pub fn publish_scene_holds(
    mut commands: Commands,
    active: Res<ActiveCutscene>,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    mut roots: Query<
        (Entity, &LiveRoomInstance, Option<&mut ambition_platformer2d_shared_tangle::lifecycle::SceneHold>),
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::SceneHold;
    for (root, room, hold) in &mut roots {
        if replay.as_ref().is_some_and(|replay| !replay.allows(Some(*room))) {
            continue;
        }
        let held = SceneHold(active.holds(Some(room.ordinal())));
        match hold {
            Some(mut hold) => {
                if *hold != held {
                    *hold = held;
                }
            }
            None => {
                commands.entity(root).try_insert(held);
            }
        }
    }
}

/// Hold every body in a playing cutscene's room (every body, for a cutscene
/// of the whole world), and release it when the cutscene ends. In a room's
/// replay, only that room's bodies.
///
/// The cutscene's input context only quiets the seats; the room's hostiles
/// kept their brains and struck a player the dialogue was holding still. A
/// held body's frame is blanked (`blank_scripted_control_frames`), so nobody
/// in the room starts a move, and it cannot be hurt, so a strike already in
/// flight lands on nobody. Bodies in other rooms play on (ISL-1b).
///
/// A pending visit or errand can move while the scene plays. An autonomous
/// body bound to a role stays protected during the move unless its role has
/// an `AllowDamage` beat. After a skip, the scene continues to direct these
/// bodies while the participants regain control. A skip keeps damage
/// protection for each named role until the last action finishes.
///
/// A projection of [`ActiveCutscene`], rewritten each tick, so a rewind that
/// restores the cutscene restores the hold with it.
pub fn project_cutscene_hold(
    mut commands: Commands,
    active: Res<ActiveCutscene>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    mut bodies: Query<
        (
            Entity,
            Option<&mut ambition_characters::control::ControlHolds>,
            Option<&mut ambition_characters::actor::BodyHealth>,
            Option<&ambition_platformer2d_actor::body::visit::Visit>,
            Option<&ambition_platformer2d_actor::body::errand::Errand>,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
            Option<&ambition_combat::components::SceneDamageFloor>,
            Option<&ambition_platformer2d_actor::body::direction::Posed>,
            Has<ambition_characters::control::DrivingParticipant>,
        ),
        With<ambition_characters::control::ActorControl>,
    >,
) {
    use ambition_characters::actor::Invulnerability;
    use ambition_characters::control::ControlHold;
    use ambition_combat::components::SceneDamageFloor;
    for (body, holds, health, visit, errand, identity, floor, pose, driven) in &mut bodies {
        if replay.as_ref().is_some_and(|replay| !replay.allows(rooms.of(body))) {
            continue;
        }
        let going = visit.is_some_and(|visit| visit.outcome == ambition_platformer2d_actor::body::visit::VisitOutcome::Pending);
        let fetching = errand.is_some_and(|errand| errand.outcome
            == ambition_platformer2d_actor::body::errand::ErrandOutcome::Pending);
        let room = rooms.of(body).map(|room| room.ordinal());
        let scene = identity.and_then(|id| {
            active.iter().find(|scene| (scene.room.is_none() || scene.room == room)
                && scene.roles.iter().any(|(_, body)| body == id.as_str()))
        });
        let staged = scene.is_some() && !driven;
        let held = !going && !fetching && (staged || active.holds(room));
        // A skip can return control while other roles still have work.
        if !held && pose.is_some_and(|pose| pose.during_hold) {
            commands.entity(body).remove::<ambition_platformer2d_actor::body::direction::Posed>();
        }
        let exposure = scene.zip(identity).and_then(|(scene, id)| {
            scene.runtime.script.beats[..scene.runtime.beat_index].iter().rev().find_map(|beat| {
                let ambition_cutscene::CutsceneBeat::AllowDamage { role, minimum_health } = beat else { return None };
                scene.roles.iter().any(|(bound, body)| bound == role && body == id.as_str())
                    .then_some(*minimum_health)
            })
        });
        match (floor, exposure.flatten().map(SceneDamageFloor)) {
            (old, Some(new)) if old != Some(&new) => { commands.entity(body).insert(new); }
            (Some(_), None) => { commands.entity(body).remove::<SceneDamageFloor>(); }
            _ => {}
        }
        match holds {
            Some(mut holds) if holds.holds(ControlHold::Cutscene) != held => {
                if held {
                    holds.claim(ControlHold::Cutscene);
                } else {
                    ambition_characters::control::release_control_hold(
                        &mut commands,
                        body,
                        Some(&mut *holds),
                        ControlHold::Cutscene,
                    );
                    // A scene's walk of a player ends with the scene
                    // (`actor.walk_players_to`): the stick has the body again.
                    if driven {
                        commands.entity(body).remove::<ambition_characters::control::CommandedMove>();
                    }
                }
            }
            Some(_) => {}
            None if held => {
                commands.entity(body).try_insert(ambition_characters::control::ControlHolds::only(ControlHold::Cutscene));
            }
            None => {}
        }
        if let Some(mut health) = health {
            // A participant can skip the picture while the cast still moves.
            // Death must not reset the room during those pending actions.
            let finishing = scene.is_some_and(|scene| scene.runtime.skipping);
            let protected = (held || staged || finishing) && exposure.is_none();
            if health.health.invulnerable.holds(Invulnerability::CUTSCENE) != protected {
                health.health.invulnerable.set(Invulnerability::CUTSCENE, protected);
            }
        }
    }
}

/// The seat that answers a playing cutscene ([`PlayingCutscene::answering_seat`]).
fn cutscene_seat(
    active: &PlayingCutscene,
    drivers: &Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) -> ambition_characters::control::PlayerSlot {
    active.answering_seat(
        drivers.iter().map(|(driver, body)| (driver.0, rooms.of(body).map(|at| at.ordinal()))),
        ambition_characters::control::PlayerSlot::PRIMARY,
    )
}

/// Advance the playing cutscene by one SIMULATION step.
///
/// ⛔⛤ **THE CLOCK IS `WorldTime`, NOT `Res<Time>`, FOR TWO SEPARATE REASONS.**
/// This system is registered into
/// `Platformer2dSimulationPhase::Cutscene` (see `:181`), and
/// `sim_schedule()` IS `Update` under the `RenderFrame` host — so on the frame
/// clock a cutscene's beat timings would depend on how fast the machine draws,
/// and two replays of the same input stream could enter different beats.
///
/// ⭐ And `WorldTime::sim_dt` is SCALED (`ambition_time/src/lib.rs:209` returns
/// `sim_dt`), which a frame clock is not: a cutscene playing under slow
/// motion slows with the scene it accompanies instead of running at wall speed
/// over a world in treacle.
///
/// ⇒ Playback state advances on the sim clock and only PRESENTATION reads the
/// wall clock (`PresentationTime::wall_dt`) — the deterministic-elapsed half of
/// `queue.md`'s `CUTSCENE-ROLLBACK-DECISION`. ⚠ That route said "the
/// cutscene-authority row in `tracks.md`" until 2026-09-18; `tracks.md` does
/// not mention cutscenes at all, and this doc block was itself attached to
/// `end_cutscene` rather than to the function it describes.
///
/// ⭐ THE PLAYER'S DISMISS AND SKIP ARE READ FROM THE PRIMARY SEAT'S
/// `ControlFrame` (`confirm_pressed`, `cancel_held`), the input this tick was
/// given. A replay and a peer receive the same frame, so a rewind across the
/// press re-delivers it. The primary seat owns the shell controls, as it owns
/// `MenuControlFrame`.
pub fn tick_active_cutscene(
    #[cfg(feature = "dialogue")]
    dialogue_settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    #[cfg(feature = "dialogue")]
    voice_catalog: Option<Res<ambition_sfx::voice::DialogueVoiceCatalog>>,
    // A `Sound` beat's cue, and a speaking line's blips.
    mut sound: Option<ambition_sfx::SfxWriter>,
    positions: Query<(Entity, &ambition_platformer2d_shared_tangle::sim_id::SimId, &ambition_platformer2d_core::BodyKinematics)>,
    time: Res<ambition_time::WorldTime>,
    controls: Res<ambition_characters::control::SlotControls>,
    mut active: ResMut<ActiveCutscene>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    // The seats and the rooms of the bodies they drive: a room's cutscene
    // is skipped and dismissed by a seat in its room. And the flag channel
    // and the tick its flags are dated on. And its room's pace.
    (drivers, rooms, mut requests, tick, freeze, cast, mut defeats, mut replies): (
        Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
        Option<ResMut<Messages<ambition_combat::events::SetFlagsRequested>>>,
        Option<Res<ambition_time::SimTick>>,
        ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
        // The bodies a `Fall` beat can name, by the character they wear, and
        // the one owner of a defeat no hit caused (CR3).
        Query<(Entity, &ambition_characters::actor::CharacterForm)>,
        ambition_platformer2d_actor::body::UnstruckDefeats,
        Commands,
    ),
    // A `WaitFor` beat's answer for this tick. And the room replaying
    // alone, whose cutscene alone plays. (A `Command` beat is asked between
    // ticks, `attempt::try_cutscene_attempts`.)
    (wait, replay, players): (
        Res<CutsceneWaitAnswer>,
        Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
        ambition_characters::control::PlayerNames,
    ),
    // A `Say` beat's bubble.
    mut vfx: Option<ambition_vfx::vfx::VfxWriter>,
    #[cfg(feature = "dialogue")]
    (mut history, names): (
        Option<ResMut<ambition_dialog::RecentDialogue>>,
        Option<Res<ambition_characters::prepared::PreparedCharacterRegistry>>,
    ),
) {
    // Each room's cutscene in turn (SIMULATION-ISLANDS N4), each on its own
    // room's seat and pace.
    let mut going = Vec::new();
    for mut cutscene in active.take_all() {
        if replay.as_ref().is_some_and(|replay| !replay.allows(cutscene.room.map(LiveRoomInstance::from_ordinal))) {
            going.push(cutscene);
            continue;
        }
        let room = cutscene.room;
        let written = room.zip(tick.as_deref()).map(|(room, tick)| {
            ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room: LiveRoomInstance::from_ordinal(room), tick: tick.0 }
        });
        let slot = cutscene_seat(&cutscene, &drivers, &rooms);
        let seat = controls.get(slot);
        // A room's cutscene plays at its room's pace: a kill's hold or a slow-down
        // in another room does not stretch it.
        let dt = time.sim_dt() * freeze.scale_in(room.map(LiveRoomInstance::from_ordinal));
        // A `Fall` beat: the character's bodies in the cutscene's room (in every
        // room, for a cutscene of the whole world) fall, as if their health ran
        // out; the death beat and every consequence of a death follow from it.
        // A defeat no hit caused (CR3): recorded as a hit's would be, under the
        // body's own respawn policy, so a person who falls here lies here when
        // the room is built again (an NPC placement's death stays).
        let mut fall = |character: &str| {
            for (body, worn) in &cast {
                let here = room.is_none() || rooms.of(body).map(|at| at.ordinal()) == room;
                if here && worn.0.as_str() == character {
                    defeats.defeat(body);
                }
            }
        };

        let script_id = cutscene.script_id().to_owned();

        let runtime = &mut cutscene.runtime;
        // A scene that holds only its cast is nobody's to skip or answer.
        let answered = runtime.script.holds.is_room();
        let skip = if runtime.skipping || !answered {
            false
        } else if seat.cancel_held {
            cutscene.skip_hold += dt;
            cutscene.skip_hold >= runtime.settings.skip_hold_seconds
        } else {
            cutscene.skip_hold = 0.0;
            false
        };
        // An EDGE: a held confirm does not burn through several beats.
        #[cfg(feature = "dialogue")]
        let mut dismiss = answered && seat.confirm_pressed;
        #[cfg(not(feature = "dialogue"))]
        let dismiss = answered && seat.confirm_pressed;
        #[cfg(feature = "dialogue")]
        let mut beat_dt = dt;
        #[cfg(feature = "dialogue")]
        let mut reveal_to = None;
        #[cfg(not(feature = "dialogue"))]
        let beat_dt = dt;
        #[cfg(feature = "dialogue")]
        if let Some(ambition_cutscene::CutsceneBeat::Dialogue {
            speaker,
            text,
            speaker_character_id,
            ..
        }) = runtime.current_beat().filter(|_| !runtime.skipping)
        {
            let policy = dialogue_settings.in_live_room(room.map(
                ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal,
            )).copied().unwrap_or_default();
            if let Some(log) = history.as_mut().filter(|_| runtime.elapsed == 0.0 && dt > 0.0 && !skip)
            {
                let name = if speaker.is_empty() {
                    names.as_ref().and_then(|names| names.get(speaker_character_id))
                        .map_or("", |character| character.display_name.as_str())
                } else { speaker.as_str() };
                log.scene_line(slot.0, (tick.as_ref().map_or(0, |t| t.0), room, &script_id, runtime.beat_index), name, text);
            }
            let duration = policy.text_reveal.duration(text);
            let clock_end = match policy.line_advance {
                ambition_dialog::LineAdvance::Manual => duration,
                ambition_dialog::LineAdvance::Automatic { delay_seconds } => duration + delay_seconds,
            }.max(f32::EPSILON);
            beat_dt = dt.min((clock_end - runtime.elapsed).max(0.0));
            if dismiss {
                match policy.reveal_confirm_action(runtime.elapsed >= duration) {
                    Some(ambition_dialog::DialogConfirmAction::Reveal) => {
                        reveal_to = Some(duration.max(f32::EPSILON));
                        dismiss = false;
                    },
                    Some(ambition_dialog::DialogConfirmAction::Wait) => dismiss = false,
                    _ => {},
                }
            } else if let ambition_dialog::LineAdvance::Automatic { delay_seconds } = policy.line_advance {
                dismiss = runtime.elapsed >= duration + delay_seconds;
            }
            if let Some(sfx) = sound.as_mut().filter(|_| {
                policy.speech_blips && !skip && !dismiss && reveal_to.is_none() && beat_dt > 0.0
            }) {
                let count = text.chars().count();
                let identity = if speaker_character_id.is_empty() {
                    speaker
                } else {
                    speaker_character_id
                };
                let previous = policy.text_reveal.visible_chars(count, runtime.elapsed);
                let visible = policy.text_reveal.visible_chars(count, runtime.elapsed + beat_dt);
                if let Some(id) = ambition_dialog::typewriter_blip(
                    voice_catalog.as_deref(),
                    identity,
                    &script_id,
                    ambition_dialog::DialogSpeechStyle::Normal,
                    text,
                    previous,
                    visible,
                ) {
                    sfx.in_space(room.map(ambition_sfx::SfxSpace))
                        .write(ambition_sfx::SfxMessage::Play {
                            id,
                            emitter: ambition_sfx::SfxEmitter::Global,
                        });
                }
            }
        }

        // SS8: the show is skipped, not the story. The rest of the script
        // runs on from here with no presentation and no hold on the players:
        // its commands in order, each `WaitFor` still waiting on the arrival,
        // spawn or departure it names (or its longest hold), and the scene is
        // marked seen when its last beat passes, not when the skip is asked.
        if skip {
            runtime.begin_skip();
            cutscene.skip_hold = 0.0;
        }
        let runtime = &mut cutscene.runtime;

        let waiting = CutsceneWaitKey { room, run: cutscene.run, script: script_id.clone(), beat: runtime.beat_index };
        #[cfg(feature = "dialogue")]
        let first_beat = runtime.beat_index;
        let events = runtime.tick_asking(beat_dt, dismiss, |_| wait.holds(&waiting));
        #[cfg(feature = "dialogue")]
        if let Some(elapsed) = reveal_to { runtime.elapsed = elapsed; }
        let mut completed = false;
        let mut failed = None;
        let mut flags = Vec::new();
        for event in events {
            match event {
                // It fires only on the tick a beat begins (`elapsed == 0.0`), so a rollback landing
                // MID-BEAT never saw it again and the banner, camera target and fade were gone for
                // the rest of that beat — while the snapshot's doc claimed the next tick would
                // republish them. It also mutated one field at a time, so a camera beat following a
                // dialogue left the dialogue on screen.
                CutsceneEvent::BeatEntered { .. } => {}
                CutsceneEvent::FlagWritten { id, on } => flags.push((id, on)),
                CutsceneEvent::CharacterFell { character } => fall(&character),
                CutsceneEvent::Failed { reason } => failed = Some(reason),
                CutsceneEvent::SoundAsked { cue, at } => {
                    if let Some(sfx) = sound.as_mut() {
                        let emitter = match at {
                            Some([x, y]) => ambition_sfx::SfxEmitter::point(bevy::math::Vec2::new(x, y)),
                            None => ambition_sfx::SfxEmitter::Global,
                        };
                        sfx.in_space(room.map(ambition_sfx::SfxSpace))
                            .write(ambition_sfx::SfxMessage::Play { id: ambition_sfx::SfxId::new(&cue), emitter });
                    }
                }
                CutsceneEvent::Said { role, text } => {
                    let text = if text.contains("{player}") { players.address(slot, &text).into_owned() } else { text };
                    let bound = cutscene.roles.iter().find(|(name, _)| *name == role).map(|(_, id)| id.clone());
                    let speaker = bound.and_then(|id| {
                        positions.iter().find(|(entity, sim, _)| {
                            sim.as_str() == id && (room.is_none() || rooms.of(*entity).map(|at| at.ordinal()) == room)
                        }).map(|(actor, _, body)| (actor, *body))
                    });
                    #[cfg(feature = "dialogue")]
                    if let (Some(log), Some((actor, body))) = (history.as_mut(), speaker) {
                        let name = cast.get(actor).ok().and_then(|(_, form)| names.as_ref()?.get(form.id()))
                            .map_or(role.as_str(), |character| character.display_name.as_str());
                        for (driver, listener) in &drivers {
                            if rooms.of(listener) == rooms.of(actor)
                                && positions.get(listener).is_ok_and(|(_, _, other)| other.pos.distance(body.pos) <= 320.0)
                            {
                                log.scene_line(driver.0.0, (tick.as_ref().map_or(0, |t| t.0), room, &script_id, first_beat), name, &text);
                            }
                        }
                    }
                    match (vfx.as_mut(), speaker) {
                        (Some(vfx), Some((actor, body))) => vfx.for_room(room.map(LiveRoomInstance::from_ordinal)).write(
                            ambition_vfx::vfx::VfxMessage::SpeechBubble {
                                mood: None,
                                speaker: Some(actor),
                                pos: body.pos - ambition_platformer2d_core::Vec2::new(0.0, body.size().y * 0.5 + 20.0),
                                text,
                            },
                        ),
                        (_, None) => warn!("cutscene `{script_id}`: `@{role}` is not bound here, so it says nothing"),
                        (None, _) => {}
                    }
                }
                CutsceneEvent::Completed => {
                    completed = true;
                }
            }
        }

        // A failed run ends unseen: what its beats did before stays done,
        // its seen flag is not written, and it does not start again in this
        // room instance (Q191).
        if let Some(reason) = failed {
            error!(
                "cutscene `{script_id}` failed in {}: {reason}; it ends unseen and plays again when its room is built again",
                room.map_or_else(|| "the whole world".to_owned(), |room| format!("live room {room}")),
            );
            script_port::notify(&mut replies, room, cutscene.run,
                ambition_extension_sdk::action::ActionStage::Failed, "cutscene_failed");
            active.record_failure(&script_id, room, tick.as_deref().map_or(0, |tick| tick.0));
            write_cutscene_flags(flags, written, requests.as_deref_mut(), &mut save);
            continue;
        }
        if completed {
            script_port::notify(&mut replies, room, cutscene.run,
                ambition_extension_sdk::action::ActionStage::Completed, "cutscene_ended");
            flags.extend(end_cutscene(cutscene).map(|seen| (seen, true)));
            write_cutscene_flags(flags, written, requests.as_deref_mut(), &mut save);
            continue;
        }
        write_cutscene_flags(flags, written, requests.as_deref_mut(), &mut save);

        // THE WHOLE PICTURE, REPLACED, from the state the snapshot carries.
        // A pure function of `(script, beat_index, elapsed)` — so restoring mid-beat
        // restores the picture with it, and no beat can leave another's fields
        // standing because there are no individual fields to leave.
        let runtime = &cutscene.runtime;
        cutscene.presentation = runtime.presentation();
        if !runtime.skipping {
            cutscene.presentation.camera = runtime.camera_with(|roles| {
                let mut bounds = None;
                for role in roles {
                    let Some((_, identity)) = cutscene.roles.iter().find(|(name, _)| name == role) else { continue };
                    let Some((_, _, body)) = positions.iter().find(|(entity, id, _)| {
                        id.as_str() == identity && (room.is_none() || rooms.of(*entity).map(|room| room.ordinal()) == room)
                    }) else { continue };
                    use ambition_platformer2d_core::Vec2;
                    let at = body.pos;
                    let (min, max): (Vec2, Vec2) = bounds.unwrap_or((at, at));
                    bounds = Some((min.min(at), max.max(at)));
                }
                bounds.map(|(min, max)| {
                    let at = (min + max) * 0.5;
                    [at.x, at.y - 35.0]
                })
            });
        }
        going.push(cutscene);
    }
    active.put(going);
}

/// A wait belongs to one beat of one admitted run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutsceneWaitKey {
    pub run: u32,
    pub room: Option<u32>,
    pub script: String,
    pub beat: usize,
}

/// This tick's answers to the playing cutscenes' `WaitFor` beats, each asked
/// with its scene's bound roles. Derived each tick from the world, just
/// before the cutscenes tick, so it is not rollback state.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct CutsceneWaitAnswer {
    pub waits: Vec<(CutsceneWaitKey, bool)>,
}

impl CutsceneWaitAnswer {
    /// Whether the beat `key` waits on holds this tick.
    pub fn holds(&self, key: &CutsceneWaitKey) -> bool {
        self.waits.iter().any(|(asked, holds)| *holds && asked == key)
    }
}

/// What [`trigger_cutscenes_on_conditions`] reads of the live rooms, kept
/// between ticks: a new query looks at every archetype in the world.
type TriggerReads<'w, 's> = (
    Option<ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>>,
    ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
    Query<'w, 's, CastBody>,
    Query<'w, 's, CastObject>,
    Option<Res<'w, ActiveCutscene>>,
    Option<Res<'w, CutsceneTriggerQueue>>,
    Option<Res<'w, ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
);

/// The scripts that start on a condition, each with its line prepared (`None`
/// for a line the catalog refuses, which never holds) and what the line opens
/// with that names no role ([`PreparedCondition::opening`](ambition_authored_logic::PreparedCondition::opening)). Derived from the
/// library and the catalog, and made again when either changes, so it is not
/// rollback state.
#[derive(Default)]
pub struct ConditionalScripts {
    made_from: Option<(bevy::ecs::change_detection::Tick, bevy::ecs::change_detection::Tick)>,
    scripts: Vec<ConditionalScript>,
}

type ConditionalScript = (
    ambition_cutscene::CutsceneScript,
    Option<ambition_authored_logic::PreparedCondition>,
    Option<ambition_authored_logic::PreparedCondition>,
    ambition_authored_logic::AuthoredAsk,
);

impl ConditionalScripts {
    fn refresh(&mut self, world: &World) {
        use ambition_authored_logic::ConditionCatalog;
        let (Some(library), Some(catalog)) =
            (world.get_resource_ref::<CutsceneLibrary>(), world.get_resource_ref::<ConditionCatalog>())
        else {
            *self = Self::default();
            return;
        };
        let made_from = Some((library.last_changed(), catalog.last_changed()));
        if self.made_from == made_from {
            return;
        }
        self.made_from = made_from;
        self.scripts = library
            .scripts()
            .values()
            .filter_map(|script| {
                let line = script.starts_when.as_deref()?;
                let line = catalog.prepare_line(line).ok();
                let opening = line.as_ref().and_then(|line| line.opening());
                let ask = ambition_authored_logic::AuthoredAsk::new("cutscene", script.id.as_str());
                Some((script.clone(), line, opening, ask))
            })
            .collect();
    }
}

/// How many ticks go by before a whole-world script is asked about again.
const WORLD_SCRIPT_ASK_TICKS: u64 = 6;

/// Queue each unseen script whose `starts_when` condition holds this tick
/// (SS4: a scene that follows an event, not a volume).
///
/// A script with no `starts_in` plays for the whole world, and needs a seen
/// flag: it would play again on every tick its condition held
/// (`check_cutscene_lines` reports it). A script with `starts_in` is a room's:
/// in each live room of those ids that no scene holds, its roles are cast in
/// that room and the condition is asked about them, so `actor.beaten @brute`
/// asks about this room's brute. It plays for the first room, in room order,
/// where the condition holds.
///
/// A whole-world script is asked about on one tick in
/// [`WORLD_SCRIPT_ASK_TICKS`], each on its own: there are hundreds, the answer
/// changes a few times in an hour, and the tick was paying for all of them.
/// The tick number is simulation state, so a rewind asks the same questions.
pub fn trigger_cutscenes_on_conditions(
    world: &mut World,
    state: &mut bevy::ecs::system::SystemState<TriggerReads>,
    mut conditional: Local<ConditionalScripts>,
) {
    use ambition_authored_logic::ConditionCatalog;
    conditional.refresh(world);
    let scripts = &conditional.scripts;
    let tick = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0);
    let flag = |world: &World, flag: &str| {
        world.get_resource::<ambition_persistence::save::AmbitionGameSave>().is_some_and(|save| save.data().flag(flag))
    };
    // The rooms each room's script could start in now, with its cast there.
    let mut candidates: Vec<(usize, Option<u32>, Vec<(String, String)>)> = Vec::new();
    {
        let Ok((specs, rooms, bodies, objects, active, queue, replay)) = state.get(world) else {
            return;
        };
        let queued = |id: &str, room: Option<u32>| {
            queue.as_ref().is_some_and(|queue| queue.0.iter().any(|trigger| trigger.id == id && trigger.room == room))
        };
        let playing = |id: &str| active.as_ref().is_some_and(|active| active.iter().any(|scene| scene.script_id() == id));
        let failed = |id: &str, room: Option<u32>| active.as_ref().is_some_and(|active| active.failed_in(id, room));
        let mut live: Vec<(u32, String)> = specs.as_ref().map_or_else(Vec::new, |specs| {
            specs.live_rooms().map(|(instance, definition)| (instance.ordinal(), specs.rooms().spec(definition).id.clone())).collect()
        });
        live.sort();
        for (index, (script, _, opening, ask)) in scripts.iter().enumerate() {
            if script.starts_in.is_empty() && tick.is_some_and(|tick| tick % WORLD_SCRIPT_ASK_TICKS != index as u64 % WORLD_SCRIPT_ASK_TICKS) {
                continue;
            }
            if script.seen_flag.as_deref().is_some_and(|seen| flag(world, seen)) {
                continue;
            }
            if script.starts_in.is_empty() {
                if script.seen_flag.is_some() && !playing(&script.id) && !queued(&script.id, None) && !failed(&script.id, None) {
                    candidates.push((index, None, Vec::new()));
                }
                continue;
            }
            for (room, _) in live.iter().filter(|(_, id)| script.starts_in.contains(id)) {
                let room = Some(*room);
                let free = active.as_ref().is_none_or(|active| active.can_start(room));
                let allowed = replay.as_ref().is_none_or(|replay| replay.allows(room.map(LiveRoomInstance::from_ordinal)));
                if !free || !allowed || queued(&script.id, room) || failed(&script.id, room) {
                    continue;
                }
                // Asked before the cast, which looks at each body for each role.
                let opens = opening.as_ref().is_none_or(|opening| {
                    world.get_resource::<ConditionCatalog>().is_some_and(|catalog| {
                        catalog.holds(world, opening, room.map(LiveRoomInstance::from_ordinal), ask)
                    })
                });
                if !opens {
                    continue;
                }
                candidates.push((index, room, cast_roles(script, room, &rooms, &bodies, &objects, false)));
            }
        }
    }
    let Some(catalog) = world.get_resource::<ConditionCatalog>() else {
        return;
    };
    let mut start: Vec<(String, Option<u32>)> = Vec::new();
    for (index, room, roles) in candidates {
        let (script, prepared, _, asked_by) = &scripts[index];
        if start.iter().any(|(started, _)| *started == script.id) {
            continue;
        }
        let Some(prepared) = prepared else { continue };
        let holds = match room {
            Some(_) => prepared
                .bound(&role_bindings(&roles, room))
                .is_ok_and(|prepared| catalog.holds(world, &prepared, room.map(LiveRoomInstance::from_ordinal), asked_by)),
            None => catalog.holds(world, prepared, None, asked_by),
        };
        if holds {
            start.push((script.id.clone(), room));
        }
    }
    if start.is_empty() {
        return;
    }
    let mut queue = world.get_resource_or_insert_with(ambition_cutscene::CutsceneTriggerQueue::default);
    for (id, room) in start {
        match room {
            Some(room) => queue.request_in(id, room),
            None => queue.request(id),
        }
    }
}

/// A ground item a playing scene reserves (its script's `reserves`): this
/// playback gave it `ErrandPickupOnly`, and takes that back when no playing
/// scene reserves it. Another owner's reservation is never lifted here.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneReserved;

/// Reserve the objects playing scenes bind to the roles their scripts
/// reserve, and lift the reservation of those no playing scene reserves now.
pub fn reserve_scene_objects(
    mut commands: Commands,
    library: Option<Res<CutsceneLibrary>>,
    active: Option<Res<ActiveCutscene>>,
    objects: Query<(Entity, &ambition_platformer2d_shared_tangle::sim_id::SimId, Has<SceneReserved>, Has<ambition_held_items::ErrandPickupOnly>), bevy::prelude::With<ambition_held_items::GroundItem>>,
) {
    let reserved: Vec<&str> = match (library.as_deref(), active.as_deref()) {
        (Some(library), Some(active)) => active
            .iter()
            .flat_map(|scene| {
                let roles = library.scripts().get(scene.script_id()).map(|script| script.reserves.as_slice()).unwrap_or_default();
                roles.iter().filter_map(move |role| scene.role(role))
            })
            .collect(),
        _ => Vec::new(),
    };
    for (entity, id, ours, held) in &objects {
        let wanted = reserved.contains(&id.as_str());
        // Ours only when this reservation made it: another owner's stays theirs.
        if wanted && !ours && !held {
            commands.entity(entity).try_insert((SceneReserved, ambition_held_items::ErrandPickupOnly));
        } else if !wanted && ours {
            commands.entity(entity).try_remove::<(SceneReserved, ambition_held_items::ErrandPickupOnly)>();
        }
    }
}

/// Run condition of [`reserve_scene_objects`]: an object is reserved, or a
/// script reserves one.
pub fn a_scene_reserves(library: Option<Res<CutsceneLibrary>>, reserved: Query<(), bevy::prelude::With<SceneReserved>>) -> bool {
    !reserved.is_empty() || library.is_some_and(|library| library.scripts().values().any(|script| !script.reserves.is_empty()))
}

/// Run condition of [`trigger_cutscenes_on_conditions`]: some script starts on
/// a condition.
pub fn a_cutscene_starts_on_a_condition(library: Res<CutsceneLibrary>) -> bool {
    library.scripts().values().any(|script| script.starts_when.is_some())
}

/// Answer each playing cutscene's `WaitFor` condition for this tick, through
/// the condition catalog (the vocabulary a lock wall and a Yarn branch use).
/// A line the catalog cannot prepare never holds: the beat waits out its
/// longest hold.
pub fn answer_cutscene_wait(world: &mut World) {
    use ambition_authored_logic::{AuthoredAsk, ConditionCatalog};
    let waiting: Vec<(CutsceneWaitKey, String, Vec<(String, String)>)> = world
        .get_resource::<ActiveCutscene>()
        .map(|active| {
            active
                .iter()
                .filter_map(|cutscene| {
                    let (condition, _) = cutscene.runtime.current_beat()?.condition()?;
                    Some((
                        CutsceneWaitKey {
                            room: cutscene.room,
                            run: cutscene.run,
                            script: cutscene.script_id().to_owned(),
                            beat: cutscene.runtime.beat_index,
                        },
                        condition.to_owned(),
                        cutscene.roles.clone(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let waits = waiting
        .into_iter()
        .map(|(key, line, roles)| {
            let holds = world.get_resource::<ConditionCatalog>().is_some_and(|catalog| {
                let asked = catalog.prepare_line(&line).map_err(|e| e.to_string()).and_then(|call| call.bound(&role_bindings(&roles, key.room)));
                match asked {
                    Ok(prepared) => catalog.ask(world, &prepared, key.room.map(LiveRoomInstance::from_ordinal), &AuthoredAsk::new("cutscene", key.script.clone())).is_satisfied(),
                    Err(why) => {
                        warn!("cutscene `{}` waits on `{line}`: {why}", key.script);
                        false
                    }
                }
            });
            (key, holds)
        })
        .collect();
    world.insert_resource(CutsceneWaitAnswer { waits });
}

/// The cutscene lines the installed vocabulary refuses: a `Command` beat
/// whose line names no published command (or the wrong arguments), a
/// `WaitFor` beat whose condition names no published condition. Each names
/// its cutscene and beat. Stated again whenever the library changes (at
/// start and at each reload), so a content check can read it.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct CutsceneLineRefusals(pub Vec<String>);

/// Prepare every `Command` and `WaitFor` line of the library against the
/// installed command and condition catalogs, and report each refusal.
pub fn check_cutscene_lines(
    library: Res<CutsceneLibrary>,
    commands: Option<Res<ambition_authored_logic::CommandCatalog>>,
    conditions: Option<Res<ambition_authored_logic::ConditionCatalog>>,
    mut refusals: ResMut<CutsceneLineRefusals>,
) {
    let mut found = Vec::new();
    for script in library.scripts().values() {
        for line in script_line_refusals(script, commands.as_deref(), conditions.as_deref()) {
            error!("{line}");
            found.push(line);
        }
    }
    refusals.0 = found;
}

/// The refusals of one script's lines: a `starts_when` with no seen flag or
/// that names no published condition, a role its calls name that it does not
/// declare, and each `Command`, `WaitFor`, `WaitUntil` or `Branch` line the
/// installed catalogs refuse. Each names the script and the beat.
pub fn script_line_refusals(
    script: &ambition_cutscene::CutsceneScript,
    commands: Option<&ambition_authored_logic::CommandCatalog>,
    conditions: Option<&ambition_authored_logic::ConditionCatalog>,
) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(line) = &script.starts_when {
        let problem = if script.seen_flag.is_none() && script.starts_in.is_empty() {
            Some("it starts on a condition and has no seen flag, so it would play on every tick the condition holds".to_owned())
        } else {
            match conditions {
                Some(catalog) => catalog.prepare_line(line).err().map(|e| e.to_string()),
                None => Some(format!("`{line}`: this composition publishes no conditions")),
            }
        };
        if let Some(problem) = problem {
            let line = format!("cutscene `{}` starts_when: {problem}", script.id);
            found.push(line);
        }
    }
    fn each_beat(beats: &[ambition_cutscene::CutsceneBeat], visit: &mut impl FnMut(&ambition_cutscene::CutsceneBeat)) {
        use ambition_cutscene::CutsceneBeat as Beat;
        for beat in beats {
            visit(beat);
            match beat {
                Beat::BeforeFact { beats, .. } => each_beat(beats, visit),
                Beat::Branch { then, otherwise, .. } | Beat::Attempt { then, otherwise, .. } => {
                    each_beat(then, visit);
                    each_beat(otherwise, visit);
                }
                _ => {}
            }
        }
    }
    each_beat(&script.beats, &mut |beat| match beat {
        ambition_cutscene::CutsceneBeat::Say { role, .. } if !script.roles.iter().any(|(name, _)| name == role) => {
            found.push(format!("cutscene `{}`: a `Say` names `@{role}`, which it does not declare", script.id));
        }
        ambition_cutscene::CutsceneBeat::Dialogue { .. } if !script.holds.is_room() => found.push(format!(
            "cutscene `{}` holds only its cast, so nobody answers its `Dialogue`; say it with `Say`",
            script.id
        )),
        _ => {}
    });
    let undeclared = |line: &str| {
        line.split_whitespace()
            .filter_map(|word| word.strip_prefix('@'))
            .find(|role| !script.roles.iter().any(|(declared, _)| declared == role))
            .map(|role| format!("`{line}` names the role `@{role}`, which the script does not declare"))
    };
    for (index, beat) in ambition_cutscene::authored_beats(&script.beats).into_iter().enumerate() {
        let named = match beat {
            ambition_cutscene::CutsceneBeat::Command { line }
            | ambition_cutscene::CutsceneBeat::Attempt { line, .. } => undeclared(line),
            ambition_cutscene::CutsceneBeat::WaitFor { condition, .. }
            | ambition_cutscene::CutsceneBeat::WaitUntil { condition }
            | ambition_cutscene::CutsceneBeat::Branch { condition, .. } => undeclared(condition),
            _ => None,
        };
        if let Some(problem) = named {
            let line = format!("cutscene `{}` beat {index}: {problem}", script.id);
            found.push(line);
            continue;
        }
        let problem = match beat {
            ambition_cutscene::CutsceneBeat::Command { line }
            | ambition_cutscene::CutsceneBeat::Attempt { line, .. } => match commands {
                Some(catalog) => catalog.prepare_line(line).err().map(|e| e.to_string()),
                None => Some(format!("`{line}`: this composition publishes no commands")),
            },
            ambition_cutscene::CutsceneBeat::WaitFor { condition, .. }
            | ambition_cutscene::CutsceneBeat::WaitUntil { condition }
            | ambition_cutscene::CutsceneBeat::Branch { condition, .. } => match conditions {
                Some(catalog) => catalog.prepare_line(condition).err().map(|e| e.to_string()),
                None => Some(format!("`{condition}`: this composition publishes no conditions")),
            },
            _ => None,
        };
        if let Some(problem) = problem {
            let line = format!("cutscene `{}` beat {index}: {problem}", script.id);
            found.push(line);
        }
    }
    found
}

/// Log this tick's change to each room's cutscene in its room.
pub fn log_cutscene_changes_in_rooms(
    queue: Option<Res<CutsceneTriggerQueue>>,
    active: Res<ActiveCutscene>,
    mut log: ResMut<ambition_cutscene::CutscenesInRooms>,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let now = tick.map_or(0, |tick| tick.0);
    let horizon = ambition_platformer2d_shared_tangle::lifecycle::ROOM_REWIND_HORIZON_TICKS;
    if let Some(queue) = queue.filter(|q| q.is_changed()) {
        log.observe_queue(&queue, now, horizon);
    }
    log.observe(&active, now, horizon);
}

/// The room retractor: put back the cutscene `room` had at `saved_at`.
fn retract_room_cutscenes(
    world: &mut World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    if world.contains_resource::<CutsceneTriggerQueue>() {
        world.resource_scope(|world, mut queue: Mut<CutsceneTriggerQueue>| {
            if let Some(mut log) = world.get_resource_mut::<ambition_cutscene::CutscenesInRooms>() {
                log.retract_queue(&mut queue, room.ordinal(), saved_at);
            }
        });
    }
    let Some(put_back) = world
        .get_resource_mut::<ambition_cutscene::CutscenesInRooms>()
        .and_then(|mut log| log.retract_room(room.ordinal(), saved_at))
    else {
        return;
    };
    if let Some(mut active) = world.get_resource_mut::<ActiveCutscene>() {
        active.restore_room(room.ordinal(), put_back, saved_at);
    }
}

/// Module-local Bevy plugin: schedules the cutscene chain
/// (`auto_trigger_room_cutscenes` → `drain_cutscene_triggers` →
/// `tick_active_cutscene`) into [`ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Cutscene`].
///
/// The presentation overlay (`ambition_render::cutscene::sync_cutscene_ui`) is
/// scheduled separately by the render/app side — this plugin owns only the
/// gameplay-side playback.
pub struct CutsceneSchedulePlugin;

/// Playback belongs to the session that started it. While a cutscene plays,
/// input declaration captures its context, and its end writes the script's
/// `seen_flag` into the current save: a scene left playing, or a trigger left
/// queued, would capture the next session's input and write this session's
/// flag into the next one's file.
/// Installing playback brings its rows (`rollback_registration`) and its
/// session part.
impl ambition_platformer2d_core::snapshot::DomainDeclaration for CutsceneSchedulePlugin {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        rollback_registration::register_rollback_state(registrar);
    }

    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<ActiveCutscene>()
            .reset_with_each_session::<CutsceneTriggerQueue>();
    }
}

/// A restore replaces the room and its cast. A scene from that room must
/// not ask the new cast to finish a beat for the old room.
fn restore_playback(
    inputs: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestoreInputs>>,
    fresh: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>>,
    mut active: ResMut<ActiveCutscene>,
    mut queue: ResMut<CutsceneTriggerQueue>,
) {
    if fresh.is_some() {
        *active = ActiveCutscene::default();
        queue.0.clear();
        return;
    }
    let Some(inputs) = inputs else { return };
    let spared: Vec<_> = inputs.spared.iter().map(|room| room.ordinal()).collect();
    let keep = |room: Option<u32>| room.is_none_or(|id| spared.contains(&id));
    active.retain(|scene| keep(scene.room));
    active.forget_failures_outside(&spared);
    queue.0.retain(|trigger| keep(trigger.room));
}

impl Plugin for CutsceneSchedulePlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "dialogue")]
        app.add_systems(First, clear_session_dialogue);
        let sim = app.sim_schedule();
        ambition_platformer2d_shared_tangle::capability::InstalledCapabilities::declare(
            app,
            ambition_platformer2d_shared_tangle::capability::Capability::Cutscenes,
        );
        script_port::install(app);
        // With the other in-session surfaces, outside the tick: input contexts
        // are resolved per frame.
        app.add_systems(
            bevy::prelude::Update,
            declare_cutscene_input_context.in_set(ambition_input::InputSet::ResolveContext),
        );
        // The cutscene state channels + an empty library (anti-god rule 5:
        // the domain plugin owns its init). Content POPULATES the library; a
        // game that pre-inserts it wins (init never clobbers). Which room
        // starts which cutscene is the room's own metadata.
        app.init_resource::<CutsceneLibrary>();
        app.init_resource::<CutsceneWaitAnswer>();
        app.init_resource::<CutsceneLineRefusals>();
        // Outside the tick: the library changes at start and at a reload.
        app.add_systems(
            bevy::prelude::Update,
            check_cutscene_lines.run_if(bevy::prelude::resource_changed::<CutsceneLibrary>),
        );
        app.init_resource::<CutsceneTriggerQueue>();
        app.add_systems(ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply, restore_playback);
        // The entry trigger reads the session's room entries.
        ambition_platformer2d_world::rooms::require_room_entries(app);
        app.init_resource::<ActiveCutscene>();
        app.init_resource::<ambition_platformer2d_shared_tangle::lifecycle::ScenePresentation>();
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<Self>(app);
        // The cutscene's changes, dated in their room, so a room that rewinds
        // puts back the cutscene it had (ISL-1b). Logged at the tail of the
        // tick, after the playback and anything else that writes it.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<ambition_cutscene::CutscenesInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "cutscene.changes_in_rooms",
            retract_room_cutscenes,
        );
        app.add_systems(
            sim,
            listeners::listen_to_the_scenes
                .run_if(a_cutscene_plays)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
                .before(ambition_platformer2d_actor::body::BodyStep::Attention),
        );
        app.add_systems(
            sim,
            log_cutscene_changes_in_rooms
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureViewSync),
        );
        app.add_systems(
            sim,
            (
                auto_trigger_room_cutscenes.after(ambition_platformer2d_world::rooms::RoomEntriesNoted),
                // Off replays as its siblings are: it asks on every tick a body
                // stands inside, so the first live tick after a replay asks
                // again, and a replay does not queue a second request.
                trigger_cutscenes_in_volumes.run_if(bevy::ecs::schedule::common_conditions::not(
                    bevy::ecs::schedule::common_conditions::resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>,
                )),
                trigger_cutscenes_on_conditions.run_if(a_cutscene_starts_on_a_condition).run_if(
                    bevy::ecs::schedule::common_conditions::not(
                        bevy::ecs::schedule::common_conditions::resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>,
                    ),
                ),
                // Only with a trigger queued: it took the queue each tick.
                drain_cutscene_triggers.run_if(
                    |queue: bevy::prelude::Res<ambition_cutscene::CutsceneTriggerQueue>| !queue.0.is_empty(),
                ),
                // A role cast late (`FirstOf`, `HeldBy`) is bound once found,
                // before the beats that name it are read.
                bind_late_roles.run_if(a_cutscene_plays).run_if(a_late_role_is_unbound),
                // An answer to a command moves the scene to its next beat, and
                // that beat's condition is asked in the same tick: a `Branch`
                // with no answer goes the other way.
                attempt::try_cutscene_attempts.run_if(a_cutscene_plays),
                answer_cutscene_wait.run_if(a_cutscene_plays),
                tick_active_cutscene.run_if(a_cutscene_plays),
                // After the tick, so the tick a cutscene ends releases its room.
                project_cutscene_hold.run_if(a_cutscene_hold_is_owed),
                publish_scene_holds,
                publish_scene_presentation.run_if(
                    bevy::ecs::schedule::common_conditions::not(
                        bevy::ecs::schedule::common_conditions::resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>,
                    ),
                ),
                reserve_scene_objects.run_if(a_scene_reserves),
            )
                .chain()
                // It runs in each room's replay, also when only another room
                // plays a scene: the replayed room's entry can start one. A
                // system that acts on a scene asks the replay whose it is.
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Cutscene),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room's scene directs that room's view only, a scene of the whole
    /// world directs every live room it holds, and each line names the seat
    /// that answers it: the lowest seat in the scene's room.
    #[test]
    fn the_scene_presentation_names_each_rooms_direction_and_each_lines_seat() {
        use ambition_characters::control::{DrivingParticipant, PlayerSlot};
        use ambition_cutscene::{CutsceneBeat, CutsceneRuntime, CutsceneScript, PlayingCutscene};
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, RoomInstanceRoot, ScenePresentation};
        use bevy::ecs::system::RunSystemOnce as _;
        let scene = |id: &str| {
            let mut runtime = CutsceneRuntime::new(CutsceneScript::new(id, vec![
                CutsceneBeat::CameraPan { target: [1400.0, 2000.0], seconds: 0.5, zoom: None },
                CutsceneBeat::Dialogue { to: None, speaker: "Foreman".into(), speaker_character_id: String::new(), text: "Hello".into() },
            ]));
            runtime.tick(1.0, false);
            runtime
        };
        let mut world = World::new();
        let (one, two) = (LiveRoomInstance::from_ordinal(1), LiveRoomInstance::from_ordinal(2));
        for room in [one, two] {
            world.spawn((room, RoomInstanceRoot));
        }
        world.spawn((DrivingParticipant(PlayerSlot(3)), InRoomInstance(two)));
        world.spawn((DrivingParticipant(PlayerSlot(2)), InRoomInstance(two)));
        world.init_resource::<ScenePresentation>();

        world.insert_resource(ActiveCutscene::playing(scene("room"), Some(2)));
        world.run_system_once(publish_scene_presentation).unwrap();
        let shown = world.resource::<ScenePresentation>().clone();
        assert!(shown.camera_in(2).is_some() && shown.camera_in(1).is_none(), "a room's scene directed another room: {shown:?}");
        assert_eq!(shown.lines.len(), 1);
        assert_eq!((shown.lines[0].room, shown.lines[0].answering_seat), (Some(2), 2), "the line's seat is not the lowest in its room");

        let mut world_scene = ActiveCutscene::default();
        world_scene.start(PlayingCutscene::new(scene("world"), None));
        world.insert_resource(world_scene);
        world.run_system_once(publish_scene_presentation).unwrap();
        let shown = world.resource::<ScenePresentation>().clone();
        assert!(shown.camera_in(1).is_some() && shown.camera_in(2).is_some(), "a scene of the whole world left a room undirected: {shown:?}");
        assert_eq!(shown.lines[0].answering_seat, PlayerSlot::PRIMARY.0, "a scene of the whole world is answered by the primary seat");
    }

    /// A trigger raised just before a session retires would play that
    /// session's scene in the next one, and a half-held skip would end the
    /// next session's opening scene after a fraction of the hold.
    #[test]
    fn a_session_does_not_inherit_the_previous_ones_queued_cutscene_or_pending_skip() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            ActiveSessionScope, SessionScopeActivated, SessionScopeId, SessionScopeRetired,
        };
        let seeded = || {
            let mut app = App::new();
            app.init_resource::<ActiveSessionScope>();
            app.init_resource::<CutsceneTriggerQueue>();
            app.init_resource::<ActiveCutscene>();
            ambition_platformer2d_shared_tangle::lifecycle::declare_session::<CutsceneSchedulePlugin>(&mut app);
            app.world_mut().resource_mut::<CutsceneTriggerQueue>().request("intro");
            let mut held = PlayingCutscene::new(
                CutsceneRuntime::new(ambition_cutscene::CutsceneScript::new(
                    "intro",
                    vec![ambition_cutscene::CutsceneBeat::Wait { seconds: 30.0 }],
                )),
                None,
            );
            held.skip_hold = 1.0;
            app.world_mut().resource_mut::<ActiveCutscene>().start(held);
            app.update();
            assert_eq!(app.world().resource::<CutsceneTriggerQueue>().0.len(), 1);
            app
        };
        let forgotten = |app: &App| {
            app.world().resource::<CutsceneTriggerQueue>().0.is_empty()
                && app.world().resource::<ActiveCutscene>().iter().next().is_none()
        };

        // No scope is live: a quit to the title frees the retired session's.
        let mut app = seeded();
        app.world_mut().write_message(SessionScopeRetired(SessionScopeId(0)));
        app.update();
        assert!(forgotten(&app), "the retired session's playback survived it");

        // The next session starts clean whatever its predecessor's teardown did.
        let mut app = seeded();
        app.world_mut().write_message(SessionScopeActivated(SessionScopeId(1)));
        app.update();
        assert!(forgotten(&app), "the next session began with the previous one's playback");

        // A retirement that arrives while another scope is live is not ours.
        let mut app = seeded();
        let live = app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.world_mut().write_message(SessionScopeRetired(SessionScopeId(live.0 + 7)));
        app.update();
        assert!(!forgotten(&app), "a dead scope's retirement cleared the live session's playback");
    }

    #[cfg(feature = "dialogue")]
    #[test]
    fn a_cutscene_blips_during_reveal_and_keeps_confirm_quiet() {
        use ambition_cutscene::{CutsceneBeat, CutsceneScript};
        use ambition_sfx::{OwnedSfxMessage, SfxId, SfxMessage, voice::DialogueVoiceCatalog};

        let mut app = App::new();
        let room = ambition_platformer2d_world::governing_rules::test_fixtures::two_game_session(&mut app, true);
        let voice = SfxId::from_static("test.dialogue.foreman");
        let mut voices = DialogueVoiceCatalog::default();
        voices.register_voiceprint(voice, &["npc_test_foreman"], &[]).unwrap();
        app.insert_resource(voices);
        app.insert_resource(ambition_time::WorldTime::new(0.1, 0.1));
        app.init_resource::<ambition_characters::control::SlotControls>();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.init_resource::<CutsceneWaitAnswer>();
        app.init_resource::<ActiveCutscene>();
        app.add_message::<OwnedSfxMessage>();
        app.add_systems(Update, tick_active_cutscene);
        let script = CutsceneScript::new("freight", vec![CutsceneBeat::Dialogue {
            to: None,
            speaker: "Foreman".into(), speaker_character_id: "npc_test_foreman".into(),
            text: "The freight window opens tomorrow, at noon.".into(),
        }]);
        app.world_mut().resource_mut::<ActiveCutscene>()
            .start(PlayingCutscene::new(CutsceneRuntime::new(script), Some(room.ordinal())));

        app.update();
        let mut audio = app.world_mut().resource_mut::<Messages<OwnedSfxMessage>>();
        assert!(matches!(audio.drain().next().map(|message| message.request),
            Some(SfxMessage::Play { id, .. }) if id == voice));

        app.world_mut().resource_mut::<ambition_characters::control::SlotControls>().set(
            ambition_characters::control::PlayerSlot::PRIMARY,
            ambition_platformer2d_core::ControlFrame { confirm_pressed: true, ..Default::default() },
        );
        app.update();
        assert!(app.world().resource::<Messages<OwnedSfxMessage>>().is_empty());
    }

    #[test]
    fn each_games_cutscene_uses_its_own_skip_timing_and_meter() {
        use ambition_cutscene::{CutsceneSettings, CutsceneBeat, CutsceneScript};
        use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt, DeclaredRules, RulesScope};
        let mut app = App::new();
        let hall = ambition_platformer2d_world::governing_rules::test_fixtures::two_game_session(&mut app, true);
        app.declare_rules(RulesScope::UntaggedRooms, CutsceneSettings { skip_hold_seconds: 0.2 });
        app.declare_rules(RulesScope::Mode("smash"), CutsceneSettings { skip_hold_seconds: 0.6 });
        app.insert_resource(ambition_time::WorldTime::new(0.1, 0.1));
        app.init_resource::<ambition_characters::control::SlotControls>();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.init_resource::<CutsceneWaitAnswer>();
        app.init_resource::<CutsceneTriggerQueue>();
        app.init_resource::<ActiveCutscene>();
        let mut library = CutsceneLibrary::default();
        library.insert(CutsceneScript::new("long", vec![CutsceneBeat::Wait { seconds: 100.0 }]));
        app.insert_resource(library);
        app.add_systems(Update, (drain_cutscene_triggers, tick_active_cutscene).chain());
        app.world_mut().resource_mut::<ambition_characters::control::SlotControls>().set(
            ambition_characters::control::PlayerSlot::PRIMARY,
            ambition_platformer2d_core::ControlFrame { cancel_held: true, ..Default::default() },
        );
        for (room, duration) in [(hall, 0.2), (hall.next(), 0.6)] {
            app.world_mut().resource_mut::<CutsceneTriggerQueue>().request_in("long", room.ordinal());
            app.update();
            let playing = app.world().resource::<ActiveCutscene>().iter().next().unwrap().clone();
            assert_eq!(playing.runtime.settings.skip_hold_seconds, duration);
            let progress = playing.skip_progress();
            assert!((progress - 0.1 / duration).abs() < 0.0001);
            app.world_mut().resource_mut::<DeclaredRules<CutsceneSettings>>().amend(
                RulesScope::Mode("smash"), |settings| settings.skip_hold_seconds = 0.01,
            );
            if duration > 0.2 {
                app.update();
                assert!(app.world().resource::<ActiveCutscene>().is_playing());
            }
            for _ in 0..8 { app.update(); }
            assert!(!app.world().resource::<ActiveCutscene>().is_playing());
            app.world_mut().resource_mut::<DeclaredRules<CutsceneSettings>>().amend(
                RulesScope::Mode("smash"), |settings| settings.skip_hold_seconds = 0.6,
            );
        }
    }

    /// ⛔⛔ ENDING A CUTSCENE MUST RECORD THAT IT WAS SEEN, and until now nothing
    /// checked it: deleting the `set_flag` left every cutscene test green.
    ///
    /// The flag is what `should_play` reads to refuse a replay, so losing it does
    /// not break a frame — it makes the cutscene play AGAIN every time its
    /// trigger is met, which is a bug the player meets on the second visit and no
    /// test meets at all.
    ///
    /// ⭐ One test now covers BOTH endings because there is only one ending:
    /// skipping and completing were four identical steps written side by side and
    /// are now `end_cutscene`. That is the payoff of the merge — the guard did not
    /// have to be written twice either.
    #[test]
    fn ending_a_cutscene_records_that_it_was_seen() {
        let cutscene = PlayingCutscene::new(
            ambition_cutscene::CutsceneRuntime::new(ambition_cutscene::CutsceneScript {
                id: "probe".to_string(),
                beats: Vec::new(),
                seen_flag: Some("probe_seen".to_string()),
                starts_when: None,
                starts_in: Vec::new(),
                holds: Default::default(),
                roles: Vec::new(), reserves: Vec::new() }),
            None,
        );
        let seen = end_cutscene(cutscene);

        assert_eq!(
            seen.as_deref(),
            Some("probe_seen"),
            "the cutscene ended without recording its seen flag, so its trigger \
             will play it again on the next visit"
        );
    }

    /// The flags a cutscene sets, and its seen flag, under the room it plays
    /// for and the tick (ISL-2d), so a rewind of that room takes them back.
    fn flags_written_by_a_cutscene_in(room: Option<u32>) -> Vec<ambition_combat::events::SetFlagsRequested> {
        let mut app = bevy::prelude::App::new();
        app.insert_resource(ambition_time::WorldTime::new(1.0, 1.0));
        app.insert_resource(ambition_time::SimTick(5));
        app.init_resource::<ambition_characters::control::SlotControls>();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.add_message::<ambition_combat::events::SetFlagsRequested>();
        app.insert_resource(ActiveCutscene::playing(
            ambition_cutscene::CutsceneRuntime::new(
                ambition_cutscene::CutsceneScript::new(
                    "probe",
                    vec![ambition_cutscene::CutsceneBeat::SetFlag { id: "probe_flag".into(), on: true }],
                )
                .with_seen_flag("probe_seen"),
            ),
            room,
        ));
        app.init_resource::<CutsceneWaitAnswer>();
        app.add_systems(bevy::prelude::Update, tick_active_cutscene);
        app.update();
        let messages = app.world().resource::<Messages<ambition_combat::events::SetFlagsRequested>>();
        messages.get_cursor().read(messages).cloned().collect()
    }

    #[test]
    fn a_room_cutscene_dates_its_flags_in_its_room() {
        let room = ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal(3);
        let dated = Some(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: 5 });
        let written: Vec<_> = flags_written_by_a_cutscene_in(Some(3)).into_iter().flat_map(|flag| flag.changes.into_iter().map(move |(id, on)| (id, on, flag.written))).collect();
        assert_eq!(
            written,
            [("probe_flag".to_string(), true, dated), ("probe_seen".to_string(), true, dated)],
            "a room's cutscene wrote its flags undated, or not at all"
        );
        assert!(
            flags_written_by_a_cutscene_in(None).iter().all(|flag| flag.written.is_none()),
            "a cutscene of the whole world dated its flags in a room"
        );
    }

    /// ⭐ SS7: A SCENE BINDS ITS ROLES ONCE, IN ITS OWN ROOM. One script
    /// plays in two rooms at once, each with a body of the same character:
    /// each run binds the body in its own room. A scene of the whole world sees both, and
    /// leaves the role unbound rather than choosing one. The wait answers of
    /// the two rooms' scenes are told apart by room.
    #[test]
    fn each_scene_binds_its_roles_in_its_own_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        use ambition_platformer2d_shared_tangle::sim_id::SimId;
        let mut app = bevy::prelude::App::new();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        let mut library = CutsceneLibrary::default();
        for id in ["brute_scene", "world_scene"] {
            let mut script = ambition_cutscene::CutsceneScript::new(id, Vec::new());
            script.roles = vec![("brute".into(), ambition_cutscene::RoleCast::Character("npc_brute".into()))];
            library.insert(script);
        }
        app.insert_resource(library);
        app.init_resource::<ActiveCutscene>();
        for (room, name) in [(1u32, "brute_one"), (2, "brute_two")] {
            let at = LiveRoomInstance::from_ordinal(room);
            app.world_mut().spawn((RoomInstanceRoot, at));
            app.world_mut().spawn((
                ambition_characters::actor::CharacterForm("npc_brute".into()),
                SimId::placement(name),
                InRoomInstance(at),
            ));
        }
        let mut queue = CutsceneTriggerQueue::default();
        // The same script in both rooms: each room's run starts, binds its own
        // body and waits on its own answer (SS7).
        queue.request_in("brute_scene", 1);
        queue.request_in("brute_scene", 2);
        app.insert_resource(queue);
        app.add_systems(bevy::prelude::Update, drain_cutscene_triggers);
        app.update();
        let bound: Vec<(Option<u32>, Vec<(String, String)>)> =
            app.world().resource::<ActiveCutscene>().iter().map(|cutscene| (cutscene.room, cutscene.roles.clone())).collect();
        let role = |id: &str| vec![("brute".to_string(), SimId::placement(id).as_str().to_owned())];
        assert_eq!(bound, [(Some(1), role("brute_one")), (Some(2), role("brute_two"))], "each scene binds the body in its own room");

        app.world_mut().resource_mut::<ActiveCutscene>().retain(|_| false);
        app.world_mut().resource_mut::<CutsceneTriggerQueue>().request("world_scene");
        app.update();
        let world: Vec<Vec<(String, String)>> = app.world().resource::<ActiveCutscene>().iter().map(|cutscene| cutscene.roles.clone()).collect();
        assert_eq!(world, [Vec::<(String, String)>::new()], "two bodies of the character: the world's scene binds neither");

        let key = |room| CutsceneWaitKey { room: Some(room), run: 1, script: "brute_scene".into(), beat: 3 };
        let answer = CutsceneWaitAnswer { waits: vec![(key(1), true), (key(2), false)] };
        assert!(answer.holds(&key(1)) && !answer.holds(&key(2)), "one room's answer is not the other's");
    }

    /// Two rooms entered on one tick queue two entry cutscenes, and both play
    /// at once, one per room (SIMULATION-ISLANDS N4). A second for a room that
    /// has one waits its turn, and so does a cutscene of the whole world, with
    /// the triggers behind it (review 2026-11-11, P1: none is dropped).
    #[test]
    fn each_rooms_cutscene_plays_at_once_and_a_second_waits_its_turn() {
        let mut app = bevy::prelude::App::new();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        let mut library = CutsceneLibrary::default();
        for id in ["alices_room", "bobs_room", "alices_second", "the_world", "bobs_second"] {
            library.insert(ambition_cutscene::CutsceneScript { id: id.into(), beats: Vec::new(), seen_flag: None, starts_when: None, starts_in: Vec::new(), roles: Vec::new(), holds: Default::default(), reserves: Vec::new() });
        }
        app.insert_resource(library);
        app.init_resource::<ActiveCutscene>();
        let mut queue = CutsceneTriggerQueue::default();
        queue.request_in("alices_room", 1);
        queue.request_in("bobs_room", 2);
        queue.request_in("alices_second", 1);
        queue.request("the_world");
        queue.request_in("bobs_second", 2);
        app.insert_resource(queue);
        app.add_systems(bevy::prelude::Update, drain_cutscene_triggers);
        let playing = |app: &bevy::prelude::App| -> Vec<(String, Option<u32>)> {
            app.world().resource::<ActiveCutscene>().iter().map(|cutscene| (cutscene.script_id().to_owned(), cutscene.room)).collect()
        };
        let end = |app: &mut bevy::prelude::App, id: &str| app.world_mut().resource_mut::<ActiveCutscene>().retain(|cutscene| cutscene.script_id() != id);
        app.update();
        assert_eq!(playing(&app), [("alices_room".into(), Some(1)), ("bobs_room".into(), Some(2))], "the rooms' cutscenes did not play at once");
        end(&mut app, "alices_room");
        app.update();
        assert_eq!(playing(&app), [("alices_second".into(), Some(1)), ("bobs_room".into(), Some(2))], "Alice's second scene was dropped");
        end(&mut app, "alices_second");
        app.update();
        assert_eq!(playing(&app), [("bobs_room".into(), Some(2))], "the world's scene started over a room's, or the one behind it jumped the line");
        end(&mut app, "bobs_room");
        app.update();
        assert_eq!(playing(&app), [("the_world".into(), None)]);
        end(&mut app, "the_world");
        app.update();
        assert_eq!(playing(&app), [("bobs_second".into(), Some(2))], "the trigger behind the world's was dropped");
    }

    /// N4: two rooms' cutscenes tick at once, each skipped only by the seat in
    /// its own room: Bob holds back over his room's scene and Alice's plays on.
    #[test]
    fn each_rooms_cutscene_answers_only_its_own_rooms_seat() {
        use ambition_characters::control::{DrivingParticipant, PlayerSlot, SlotControls};
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, RoomInstanceRoot};
        let mut app = bevy::prelude::App::new();
        app.insert_resource(ambition_time::WorldTime::new(0.1, 0.1));
        app.init_resource::<SlotControls>();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.init_resource::<CutsceneWaitAnswer>();
        let scene = |id: &str| ambition_cutscene::CutsceneRuntime::new(ambition_cutscene::CutsceneScript::new(
            id, vec![ambition_cutscene::CutsceneBeat::Wait { seconds: 30.0 }],
        ));
        let mut active = ActiveCutscene::playing(scene("alices"), Some(1));
        active.start(PlayingCutscene::new(scene("bobs"), Some(2)));
        app.insert_resource(active);
        for (slot, room) in [(0u8, 1u32), (1, 2)] {
            let at = LiveRoomInstance::from_ordinal(room);
            app.world_mut().spawn((RoomInstanceRoot, at));
            app.world_mut().spawn((DrivingParticipant(PlayerSlot(slot)), InRoomInstance(at)));
        }
        app.world_mut().resource_mut::<SlotControls>().set(
            PlayerSlot(1),
            ambition_platformer2d_core::ControlFrame { cancel_held: true, ..Default::default() },
        );
        app.add_systems(bevy::prelude::Update, tick_active_cutscene.run_if(a_cutscene_plays));
        app.update();
        let holds: Vec<(String, f32)> = app.world().resource::<ActiveCutscene>().iter().map(|cutscene| (cutscene.script_id().to_owned(), cutscene.skip_hold)).collect();
        assert_eq!(holds, [("alices".into(), 0.0), ("bobs".into(), 0.1)], "a seat's hold reached the other room's scene");
        for _ in 0..12 { app.update(); }
        let left: Vec<String> = app.world().resource::<ActiveCutscene>().iter().map(|cutscene| cutscene.script_id().to_owned()).collect();
        assert_eq!(left, ["alices"], "Bob's hold did not skip his scene, or skipped Alice's");
    }

    /// ⚠ AND A SCRIPT THAT ASKS FOR NO FLAG ENDS WITHOUT WRITING ONE. Ending
    /// unrecorded is a different thing from ending unmarked, and a helper that
    /// invented an id would put a row in the save for every unnamed cutscene.
    #[test]
    fn a_cutscene_with_no_seen_flag_records_nothing() {
        let cutscene = PlayingCutscene::new(
            ambition_cutscene::CutsceneRuntime::new(ambition_cutscene::CutsceneScript {
                id: "unnamed".to_string(),
                beats: Vec::new(),
                seen_flag: None,
                starts_when: None,
                starts_in: Vec::new(),
                holds: Default::default(),
                roles: Vec::new(), reserves: Vec::new() }),
            None,
        );
        let seen = end_cutscene(cutscene);

        assert_eq!(seen, None, "a script with no `seen_flag` wrote a durable row anyway");
    }

    /// The tick runs while a cutscene plays ([`a_cutscene_plays`]); once it
    /// ends, the cutscene is not written again.
    #[test]
    fn an_ended_cutscene_leaves_its_resources_unwritten() {
        use bevy::prelude::IntoScheduleConfigs as _;
        let mut app = bevy::prelude::App::new();
        app.insert_resource(ambition_time::WorldTime::new(1.0, 1.0));
        app.init_resource::<ambition_characters::control::SlotControls>();
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.insert_resource(ActiveCutscene::playing(
            ambition_cutscene::CutsceneRuntime::new(ambition_cutscene::CutsceneScript {
                id: "probe".to_string(),
                beats: Vec::new(),
                seen_flag: None,
                starts_when: None,
                starts_in: Vec::new(),
                holds: Default::default(),
                roles: Vec::new(), reserves: Vec::new() }),
            None,
        ));
        app.init_resource::<CutsceneWaitAnswer>();
        app.add_systems(bevy::prelude::Update, tick_active_cutscene.run_if(a_cutscene_plays));
        for _ in 0..8 {
            app.update();
            if !app.world().resource::<ActiveCutscene>().is_playing() {
                break;
            }
        }
        assert!(!app.world().resource::<ActiveCutscene>().is_playing(), "a script with no beats never ended");
        app.update();
        let ended = app.world().resource_ref::<ActiveCutscene>().last_changed();
        app.update();
        assert_eq!(app.world().resource_ref::<ActiveCutscene>().last_changed(), ended);
    }

    #[test]
    fn cutscene_trigger_queue_request_appends() {
        let mut queue = CutsceneTriggerQueue::default();
        queue.request("a");
        queue.request("b");
        queue.request_in("c", 7);
        let queued: Vec<_> = queue.0.iter().map(|trigger| (trigger.id.as_str(), trigger.room)).collect();
        assert_eq!(queued, [("a", None), ("b", None), ("c", Some(7))]);
    }

}

#[cfg(feature = "dialogue")]
fn clear_session_dialogue(
    session: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    mut last: Local<Option<u64>>,
    history: Option<ResMut<ambition_dialog::RecentDialogue>>,
) {
    let current = session.and_then(|scope| scope.current()).map(|id| id.0);
    if *last != current {
        if let Some(mut history) = history { history.clear(); }
        *last = current;
    }
}
