//! Establishing a checkpoint: where a body comes back, and the instant every
//! domain's baseline is taken from.
//!
//! Two roads ask for one. A rest (a game's shrine) commits on its own tick.
//! An authored request ([`CheckpointEstablishRequested`], Q164) commits on the
//! tick after, so this tick's capture sees what the same lines applied. Both
//! are written in [`CheckpointEstablish`], before [`CheckpointCapture`].
//!
//! [`CheckpointCapture`]: ambition_platformer2d_shared_tangle::lifecycle::CheckpointCapture

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_shared_tangle::lifecycle::{
    CheckpointCapture, CheckpointCommitted, CheckpointEstablish, CheckpointEstablishRequested, RoomReplay,
};
use ambition_platformer2d_shared_tangle::schedule::{
    GameplayGated, HeldItemStep, ItemPickupSet, Platformer2dSimulationPhase,
};
use ambition_platformer2d_shared_tangle::shrine::ShrineActivationPulse;

/// How long the rest point's activation shows after a rest commits (seconds).
const REST_PULSE_SECONDS: f32 = 0.78;

/// A checkpoint asked for and not yet committed: an authored request (Q164),
/// or a rest first made during a room replay. Rollback state: a rewind
/// between the request and its commit must keep it.
///
/// It carries a checkpoint's world half from a room replay to the next live
/// tick: a commit captures every domain's baseline, which must see every
/// room, and the room rollback host drops its rooms' history at each live
/// commit, so no replay runs a commit twice (ISL-2d).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingAuthoredCheckpoint {
    /// The seat whose body it is at (`CheckpointEstablishRequested::seat`),
    /// once asked.
    pub asked: Option<Option<u8>>,
    /// A rest: the commit also revives what resting brings back.
    pub rest: bool,
}

impl PendingAuthoredCheckpoint {
    /// The checksum projection.
    pub fn probe(&self) -> u64 {
        let asked = match self.asked {
            None => 0,
            Some(None) => 1,
            Some(Some(seat)) => 2 + u64::from(seat),
        };
        asked | (u64::from(self.rest) << 32)
    }
}

/// What a rest did to the session's checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestCheckpoint {
    /// Committed on this tick.
    Committed,
    /// Made during a room replay: held for the next live tick.
    Held,
}

/// The checkpoint a rest establishes, for the capability that owns the rest.
///
/// A rest is a deliberate act: besides the checkpoint, it brings back the
/// bodies whose placement policy is `OnRest`. An autosave or a room entry
/// raises [`CheckpointCommitted`] without it.
#[derive(SystemParam)]
pub struct RestCheckpoints<'w, 's> {
    // Optional so a narrow fixture with no room set still rests.
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>>,
    save: ResMut<'w, ambition_persistence::save::AmbitionGameSave>,
    // Optional so a narrow fixture with no horizon installed still rests.
    committed: Option<MessageWriter<'w, CheckpointCommitted>>,
    replay: Option<Res<'w, RoomReplay>>,
    pending: Option<ResMut<'w, PendingAuthoredCheckpoint>>,
    activation: Option<ResMut<'w, ShrineActivationPulse>>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
    // The chests a rest renews: their spent rows go back.
    occurrences: Option<ResMut<'w, ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
}

impl RestCheckpoints<'_, '_> {
    /// Establish the checkpoint where `subject` rested. `seat` is the
    /// participant driving it, if one is.
    ///
    /// Call it once a tick: the checkpoint is one fact, however many bodies
    /// rest.
    pub fn establish(&mut self, subject: Entity, kin: &BodyKinematics, seat: Option<u8>) -> RestCheckpoint {
        // The rest is the room's and replays; the checkpoint is the world's.
        if self.replay.is_some() {
            if let Some(pending) = self.pending.as_deref_mut() {
                pending.asked = Some(seat);
                pending.rest = true;
            }
            return RestCheckpoint::Held;
        }
        renew(self.room_set.as_ref(), None, &mut self.save, self.occurrences.as_deref_mut());
        record_checkpoint_at(self.room_set.as_ref(), &mut self.save, subject, kin);
        // Raised also when the place did not change: a second rest at the same
        // point is a real checkpoint, at which the body may carry what it did
        // not carry at the first.
        if let Some(committed) = self.committed.as_mut() {
            committed.write(CheckpointCommitted);
        }
        if let Some(activation) = self.activation.as_deref_mut() {
            activation.raise(self.live.of(subject), kin.aabb(), REST_PULSE_SECONDS);
        }
        RestCheckpoint::Committed
    }
}

/// A rest includes all rooms. A trip includes only the specified rooms.
/// Leave permanent rewards and door locks in the save.
fn renew(
    rooms: Option<&ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    only: Option<&ambition_platformer2d_world::rooms::RoomSpec>,
    save: &mut ambition_persistence::save::AmbitionGameSave,
    occurrences: Option<&mut ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
) {
    use ambition_entity_catalog::placements::DeathRecord;
    use ambition_persistence::save_data::{PersistedEncounterState, RENEW_ROOM_PREFIX};
    let data = save.data_mut();
    let includes = |id: &str| only.is_none_or(|room|
        room.enemy_spawns.iter().any(|e| e.id == id) ||
        room.placements.iter().any(|p| p.id.as_str() == id));
    data.clear_deaths_where(includes);
    let renewed = data.take_renewing_chests_where(includes);
    if let Some(occurrences) = occurrences.filter(|_| !renewed.is_empty()) {
        let ids = renewed.iter().map(|id| ambition_platformer2d_shared_tangle::sim_id::SimId::placement(id)).collect();
        occurrences.retract(&ids);
    }
    // A rest also consumes requests for occupied rooms. Do not reset
    // those rooms a second time after the next fight.
    let requests: Vec<_> = data.flags().iter().filter(|f|
        f.on && ((only.is_none() && f.id.starts_with("until_rest."))
            || f.id.strip_prefix(RENEW_ROOM_PREFIX).is_some_and(|id| only.is_none_or(|r| r.id == id)))
    ).map(|f| f.id.clone()).collect();
    for key in requests {
        data.set_flag(key, false);
    }
    let targets: &[ambition_platformer2d_world::rooms::RoomSpec] = match (rooms, only) {
        (_, Some(room)) => std::slice::from_ref(room),
        (Some(rooms), None) => rooms.rooms().rooms(),
        _ => return,
    };
    for boss in targets.iter().flat_map(|room| &room.boss_spawns) {
        if boss.payload.respawn.death_record() == Some(DeathRecord::UntilRest) && data.boss_is_cleared(&boss.id) {
            data.set_boss(boss.id.clone(), PersistedEncounterState::Untouched);
        }
    }
}

fn renew_empty_rooms(
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut closed: RemovedComponents<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    mut occurrences: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
) {
    let Some(rooms) = rooms else { return };
    if closed.is_empty() && !save.is_changed() { return; }
    closed.clear();
    let pending: Vec<_> = save.data().flags().iter().filter(|f| f.on)
        .filter_map(|f| f.id.strip_prefix(ambition_persistence::save_data::RENEW_ROOM_PREFIX))
        .filter(|id| !rooms.is_live(id))
        .filter_map(|id| rooms.rooms().definition_by_id(id))
        .collect();
    for definition in pending {
        renew(Some(&rooms), Some(definition.spec()), &mut save, occurrences.as_deref_mut());
    }
}

/// Record where `subject` comes back: its room and place. A body in no room
/// records nothing: a position with no room would be applied in the wrong
/// place. Assigned only on a real change, so a second checkpoint at the same
/// place does not churn the file.
fn record_checkpoint_at(
    room_set: Option<&ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    save: &mut ambition_persistence::save::AmbitionGameSave,
    subject: Entity,
    kin: &BodyKinematics,
) {
    let Some(room_id) = room_set.and_then(|rooms| {
        rooms
            .definition_of(subject)
            .map(|definition| rooms.rooms().spec(definition).id.clone())
    }) else {
        return;
    };
    let checkpoint = ambition_persistence::save_data::PersistedCheckpoint::new(
        room_id,
        kin.pos.x.round() as i32,
        kin.pos.y.round() as i32,
    )
    .with_material(kin.material);
    if save.data().checkpoint() != Some(&checkpoint) {
        save.data_mut().set_checkpoint(checkpoint);
    }
}

/// Keep an authored checkpoint request for the next tick
/// ([`commit_authored_checkpoint`]). It arrives on the tick that what it banks
/// is applied (a line's flags and hand-overs, a boss's transition), which is
/// after this tick's capture. So this runs behind every phase that asks.
pub fn hold_authored_checkpoint_requests(
    mut requests: ReplayMessageReader<CheckpointEstablishRequested>,
    mut pending: ResMut<PendingAuthoredCheckpoint>,
    mut held: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>>,
) {
    for request in requests.read() {
        pending.asked = Some(request.seat);
    }
    // A held flag that is a checkpoint asks when it settles.
    if held.as_ref().is_some_and(|held| held.checkpoint_is_due()) {
        if let Some(held) = held.as_mut() {
            held.take_checkpoint_due();
            pending.asked = Some(None);
        }
    }
}

/// Commit the checkpoint held from the tick before: record where its body
/// comes back and raise the checkpoint, before this tick's capture, as a rest
/// does. A rest held from a room replay makes its revival here; its heal was
/// made there. Live ticks only.
pub fn commit_authored_checkpoint(
    mut pending: ResMut<PendingAuthoredCheckpoint>,
    mut activation: Option<ResMut<ShrineActivationPulse>>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bodies: Query<(Entity, &BodyKinematics, &ambition_characters::control::DrivingParticipant)>,
    primary: Query<(Entity, &BodyKinematics), ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut committed: Option<MessageWriter<CheckpointCommitted>>,
    mut occurrences: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
) {
    let Some(seat) = pending.asked.take() else {
        return;
    };
    let rest = std::mem::take(&mut pending.rest);
    if rest {
        renew(room_set.as_ref(), None, &mut save, occurrences.as_deref_mut());
    }
    let subject = match seat {
        Some(seat) => bodies
            .iter()
            .find(|(_, _, driver)| driver.0 == ambition_characters::control::PlayerSlot(seat))
            .map(|(entity, kin, _)| (entity, kin)),
        None => primary.single().ok(),
    };
    if let Some((entity, kin)) = subject {
        if let Some(activation) = activation.as_deref_mut().filter(|_| rest) {
            activation.raise(live.of(entity), kin.aabb(), REST_PULSE_SECONDS);
        }
        record_checkpoint_at(room_set.as_ref(), &mut save, entity, kin);
    }
    if let Some(committed) = committed.as_mut() {
        committed.write(CheckpointCommitted);
    }
    bevy::log::info!(target: "ambition_platformer2d::checkpoint", "authored checkpoint committed");
}

/// Install the establishment's state and its two systems.
///
/// The commit runs before the hold, so a request waits its one tick. The hold
/// is not gated: it is asked while a conversation holds the game, and its
/// message would expire before the conversation let go. The commit waits for
/// play, as the capture does. Both run before any hand changes this tick.
///
/// The set's place in the tick is stated here, so establishing a checkpoint
/// does not depend on which item capabilities a composition installs.
pub(super) fn install(app: &mut App) {
    let sim = ambition_platformer2d_shared_tangle::schedule::SimScheduleExt::sim_schedule(app);
    app.configure_sets(
        sim,
        CheckpointEstablish
            .in_set(Platformer2dSimulationPhase::PlayerSimulation)
            .before(CheckpointCapture),
    );
    app.init_resource::<PendingAuthoredCheckpoint>()
        .add_message::<CheckpointEstablishRequested>()
        .add_systems(
            sim,
            (renew_empty_rooms, commit_authored_checkpoint).chain()
                .in_set(GameplayGated)
                .run_if(not(resource_exists::<RoomReplay>))
                .in_set(CheckpointEstablish)
                .in_set(ItemPickupSet::CoreHeldItems)
                .before(HeldItemStep::Release),
        )
        // After each phase that asks: a scripted line, and a boss whose
        // transition is a checkpoint (`Progression`). A reader before one of
        // them drops what it asks.
        .add_systems(
            sim,
            hold_authored_checkpoint_requests
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(Platformer2dSimulationPhase::Progression)
                .before(Platformer2dSimulationPhase::ResetProcessing),
        );
}
