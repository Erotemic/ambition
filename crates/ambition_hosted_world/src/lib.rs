//! A hosted world's replication: the host's bodies reach a guest App by
//! `SimId` (NET-AUTHORITY-EXPERIMENT, `docs/systems/hosted-multiplayer.md`).
//!
//! Both Apps build a room's bodies themselves, from the same definition, so a
//! body has the same `SimId` on both. The host marks each body for replication
//! with a [`Signature`] of its `SimId`, and the guest puts the same signature on
//! the body it built: replication continues into that body instead of making a
//! second one. What the host sends is the body row (NA-2): where the body is,
//! how it moves and which way it faces; and its life row (NA-2b): its health
//! and its death's beat, which is what draws a defeat.
//!
//! A body the guest did not build (one the host spawned, or one of a room the
//! guest has not built) arrives with its spawn row ([`SpawnRow`]): its
//! `SimId`, feature id, name, character and size. The guest builds it as a
//! staged-actor row, committed by the construction executor onto the entity
//! replication allocated for it (`commit_replicated`), so its rows land on it
//! like on any other body. Its brain does not run there: the guest
//! simulates nothing. A player's body (its row names its seat) comes back
//! into a guest's view this way too, built by the guest session's home-body
//! recipe instead.
//!
//! A guest is sent the bodies of its player's room only (NA-2b's interest):
//! each body and each guest's client entity carry the live room they are in
//! ([`RoomOf`], [`GuestView`]), and replicon's visibility filter hides a body
//! from a client in another room, except the client's own player's body. Leaving a guest's view removes the body there, which is
//! the general rule the measurement used.
//!
//! A guest follows its own player's crossing on the host's word: each body
//! carries the definition of the room it is in ([`RoomNamed`]), and when the
//! guest's own body is named into a room it does not stand in, the guest
//! records that crossing in its own room lifecycle, which builds the room.
//! It then tells the host which room it holds ([`GuestRoom`]), and only then
//! does the host move the guest's view there: the room's bodies arrive after
//! the guest built its own copies, so replication continues into them
//! instead of making a second of each.
//!
//! An NPC's life (`Life`: its plan, where it is in it, what it claims) goes
//! as its plan row ([`PlanRow`]): it is the host's alone, and a guest that
//! simulates nothing has no other way to know it.
//!
//! The guest's input goes the other way: each frame it sends the raw control
//! frame of its own seat ([`LocalSeat`]) as a [`GuestInput`] message, on the
//! reliable ordered channel so no press is lost, and the host drives the seat
//! the sender's [`GuestSeat`] names with it, through the same seam a local
//! device or a test driver uses (`drive_slot_frame`).
//!
//! A guest that disconnects leaves: its client entity goes, and the host
//! retires its seat through the same stamped leave a local seat's "Leave
//! Game" writes (`ParticipantLeaveRequested`): its bodies retire and what they
//! held is put down.
//!
//! The link is the caller's: `bevy_replicon` has no I/O of its own.

#[cfg(test)]
use ambition_platformer2d_core::{ControlButton, ControlButtons};
use ambition_characters::actor::{BodyHealth, Corpse};
use ambition_combat::components::DeathBeat;
use ambition_platformer2d_core::BodyKinematics;
use ambition_characters::actor::{ActorFaction, CharacterForm};
use ambition_characters::control::{DrivingParticipant, PlayerSlot};
use ambition_combat::components::FeatureId;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

mod body_row;
mod menu_pause;
pub use body_row::BodyRow;

/// A body's life: its health, and its death's beat (seconds since it died,
/// whether it lived, what it leaves). The guest simulates no death, so it
/// draws one from this (NA-2b: without the beat, never).
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LifeRow {
    pub current: i32,
    pub since_s: Option<f32>,
    pub lived: bool,
    pub corpse: u8,
}

impl LifeRow {
    pub fn of(health: &BodyHealth, beat: Option<&DeathBeat>) -> Self {
        Self {
            current: health.health.current,
            since_s: beat.and_then(|beat| beat.since_s),
            lived: beat.is_some_and(|beat| beat.lived),
            corpse: beat.map_or(0, |beat| corpse_byte(beat.corpse)),
        }
    }

    pub fn write_into(&self, health: &mut BodyHealth, beat: Option<&mut DeathBeat>) {
        health.health.current = self.current;
        if let Some(beat) = beat {
            beat.since_s = self.since_s;
            beat.lived = self.lived;
            beat.corpse = corpse_of(self.corpse);
        }
    }
}

fn corpse_byte(corpse: Corpse) -> u8 {
    match corpse {
        Corpse::Stay => 0,
        Corpse::Vanish => 1,
        Corpse::Gone => 2,
        Corpse::Fade => 3,
    }
}

fn corpse_of(byte: u8) -> Corpse {
    match byte {
        0 => Corpse::Stay,
        2 => Corpse::Gone,
        3 => Corpse::Fade,
        _ => Corpse::Vanish,
    }
}

/// What a guest needs to build a body it does not hold: its identity, the
/// character it wears and its size, the seat it is home to if it is a
/// player's home body, and the seat that drove it when it was marked.
/// Written once, when the body is marked. A player's body is built again
/// only when it comes back into a guest's view: the guest's seats built it
/// at the start, and the filter removed it when it left.
///
/// `seat` chooses the construction (the home-body recipe); `driver` is only
/// the assignment the body was staged with. A later possession reaches the
/// guest as a [`SeatPossessionRow`], not through this row (HP5).
///
/// `authored` is the host's `SpawnOrigin::Authored`: the room that declared
/// the body and the declaration's id. A body an authored placement declared
/// is built from that placement on the guest, through the lowering that
/// built it on the host.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpawnRow {
    pub sim_id: String,
    pub feature: String,
    pub name: String,
    pub character: String,
    pub half_size: [f32; 2],
    pub npc: bool,
    pub seat: Option<u8>,
    pub driver: Option<u8>,
    pub authored: Option<AuthoredAt>,
}

/// The room id and the declaration id of an authored body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthoredAt {
    pub room: String,
    pub instance: String,
}

/// An NPC's life as the host has it: its plan, where it is in it and what it
/// claims. A copy of the host's `Life`, written only when the life changes:
/// the host's planner touches `Life` every tick, and replicating `Life`
/// itself sent it whole every frame.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanRow(pub ambition_npc_lives::life::Life);

/// On the guest: a replicated entity its spawn row has been built into (or
/// refused), so it is not built twice.
#[derive(Component, Clone, Copy, Debug)]
pub struct BuiltFromSpawnRow;

/// On a guest: `body` was built from the host's word (its spawn row or its
/// recipe), not by the guest's own simulation.
pub(crate) fn built_from_the_hosts_word(world: &World, body: Entity) -> bool {
    world.get::<BuiltFromSpawnRow>(body).is_some() || world.get::<row_recipes::BuiltFromRecipe>(body).is_some()
}

/// The live room (its ordinal) a body is in, and the seat that drives it if
/// any. Immutable, as replicon's filters require: a move re-inserts it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub struct RoomOf {
    pub room: u32,
    pub seat: Option<PlayerSlot>,
}

/// On the host, a guest's view: the room it is sent, and its own seat.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub struct GuestView {
    pub room: u32,
    pub seat: PlayerSlot,
}

impl VisibilityFilter for RoomOf {
    type ClientComponent = GuestView;
    type Scope = Entity;

    /// A body is visible to a client in its room, to the client whose seat
    /// drives it (a guest never loses its own player, even while its view
    /// waits for the room it crossed into), and to a client with no view yet.
    fn is_visible(&self, _client: Entity, view: Option<&GuestView>) -> bool {
        view.is_none_or(|view| view.room == self.room || self.seat == Some(view.seat))
    }
}

/// What only the client of one seat is sent (the cards in its hand). A client
/// with no view yet is not sent it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub struct ForSeat(pub PlayerSlot);

impl VisibilityFilter for ForSeat {
    type ClientComponent = GuestView;
    type Scope = Entity;

    fn is_visible(&self, _client: Entity, view: Option<&GuestView>) -> bool {
        view.is_some_and(|view| view.seat == self.0)
    }
}

/// On the host, the seat a connected guest drives: put on the guest's client
/// entity by whoever accepted the connection. The guest's room is this
/// seat's body's room.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestSeat(pub PlayerSlot);

/// The definition of the room a body is in, as the guest's player's body
/// carries it to the guest.
#[derive(Component, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomNamed(pub String);

/// From a guest: the definition of the room its own player's body stands in
/// there. The host aims the guest's view at a room only once it holds it.
#[derive(Message, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuestRoom(pub String);

/// On the host: the room a guest last said it holds.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct GuestHolds(pub String);

/// On the guest: the seat this App's player drives, whose input it sends.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalSeat(pub PlayerSlot);

/// One frame of a guest's input for its seat.
#[derive(Message, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct GuestInput {
    /// The sample order within this connection.
    pub sequence: u64,
    /// The estimated host tick. Samples in one tick merge their button edges
    /// and keep the latest held controls.
    pub tick: u64,
    pub frame: ambition_platformer2d_core::ControlFrame,
}

/// The host's simulation tick, on one replicated entity, so a guest can stamp
/// its input with the tick it is for.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostTick(pub u64);

/// The host's day and the whole seconds into it, beside its [`HostTick`]. The
/// hour, the light and the weather follow from the clock, so a guest that has
/// the host's clock has the host's sky. Whole seconds: the guest's own clock
/// runs between them.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostDay {
    pub day: u32,
    pub seconds: u32,
}

/// From the host to its guests: the world's decision on a held world-value
/// write (HP1), named by the writer's `SimId`, the entry and its request
/// number, which the guest's run of the same writer shares. A guest settles
/// no world write itself; its own held write takes this decision.
#[derive(Message, Clone, Debug, Serialize, Deserialize)]
pub struct WorldWriteDecided {
    pub writer: String,
    pub entry: String,
    pub request: u32,
    pub code: String,
}

/// The seat the host gave this guest (its number). The guest takes it as its
/// [`LocalSeat`].
#[derive(Message, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SeatAssigned(pub u8);

/// From the host to one guest: of the guest's inputs that arrived over the
/// last [`MARGIN_REPORT_TICKS`], the one that arrived latest, by its
/// sequence, and how many ticks before the tick it named ran it arrived
/// (negative: after). The guest moves the lead of its stamps by it
/// (run-ahead, `input_clock`).
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputMargin {
    pub sequence: u64,
    pub margin: i64,
}

/// The host ticks an [`InputMargin`] report covers: four reports a second.
pub const MARGIN_REPORT_TICKS: u64 = 15;

/// On the host, a guest's client entity: the latest-arriving input of the
/// current report window (its margin and sequence), and the tick the window
/// began.
#[derive(Component, Clone, Copy, Debug, Default)]
struct InputArrivals {
    latest: Option<(i64, u64)>,
    since: u64,
}

/// On a host: give each guest that connects the lowest seat after the host's
/// own (seat 0) that no other guest holds, and tell it which. Without it the
/// caller names each guest's seat ([`GuestSeat`]) itself.
/// Admitted local participants and seats reserved by connected guests are
/// both occupied. Authorized clients without a seat wait for a free one.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct SeatsGuests;

/// Which end of a hosted world this App is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedRole {
    /// Owns the world: simulates it and sends its bodies.
    Host,
    /// Shows the host's world: applies the bodies it is sent.
    Guest,
}

/// The replication of a hosted world's bodies. Add it with `RepliconPlugins`
/// (and a link) to both Apps.
pub struct HostedWorldPlugin {
    pub role: HostedRole,
}

impl Plugin for HostedWorldPlugin {
    fn build(&self, app: &mut App) {
        menu_pause::install(app, self.role);
        app.add_systems(First, sync_simulation_islands);
        // The host settles the shared world from the inputs it executes; a
        // guest, sleeping or predicting, settles nothing (HP1).
        app.insert_resource(match self.role {
            HostedRole::Host => ambition_platformer2d_shared_tangle::lifecycle::WorldCommitAuthority::Local,
            HostedRole::Guest => ambition_platformer2d_shared_tangle::lifecycle::WorldCommitAuthority::Remote,
        });
        app.replicate::<BodyRow>()
            .replicate::<LifeRow>()
            .replicate::<SpawnRow>()
            .replicate::<RoomNamed>()
            .replicate::<PlanRow>()
            .replicate::<HostTick>()
            .replicate::<HostDay>()
            .replicate::<BodyContinuation>()
            .replicate::<possession_rows::SeatPossessionRow>()
            .replicate::<admission::SeatAdmission>()
            .replicate::<row_recipes::RowRecipe>()
            .add_client_message::<GuestInput>(Channel::Ordered)
            .add_client_message::<GuestRoom>(Channel::Ordered)
            .add_server_message::<SeatAssigned>(Channel::Ordered)
            .add_server_message::<WorldWriteDecided>(Channel::Ordered)
            .add_server_message::<InputMargin>(Channel::Unordered);
        match self.role {
            HostedRole::Host => {
                use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
                app.add_visibility_filter::<RoomOf>().add_visibility_filter::<ForSeat>();
                app.world_mut().spawn((HostTick::default(), HostDay::default(), Replicated));
                app.add_message::<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeActivated>()
                    .init_resource::<room_rollback::GuestInputs>()
                    .init_resource::<room_rollback::RoomRollbackStats>()
                    .init_resource::<ambition_platformer2d_shared_tangle::lifecycle::DirectCrossingCuts>();
                ambition_platformer2d_runtime::external_effects::quarantine_room_encounter_releases(app);
                room_rollback::register_presentation_replay_channels(app);
                let sim = app.sim_schedule();
                app.add_systems(
                    sim,
                    room_rollback::publish_live_boundary
                        .in_set(ambition_platformer2d_core::ConfirmedFrameBoundaryPublished)
                        .before(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot),
                );
                app.add_systems(
                    sim,
                    room_rollback::drive_guests_and_save_rooms
                        .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                        .before(ambition_platformer2d_shared_tangle::schedule::SimClockHead),
                );
                app.add_systems(
                    sim,
                    room_rollback::record_local_seats_at_the_admitted_cut
                        .in_set(ambition_platformer2d_runtime::AdmittedSeatInput),
                );
                app.add_systems(
                    PreUpdate,
                    (begin_guest_inputs_with_the_session, retire_departed_guests, apply_guest_inputs, note_guest_rooms)
                        .chain()
                        .after(ServerSystems::Receive),
                );
                app.add_systems(Update, (mark_hosted_bodies, write_spawn_rows));
                app.add_systems(
                    PostUpdate,
                    seat_connecting_guests.run_if(resource_exists::<SeatsGuests>).before(ServerSystems::Send),
                );
                app.add_systems(PostUpdate, tell_world_write_decisions.before(ServerSystems::Send));
                app.add_systems(
                    PostUpdate,
                    (
                        write_body_rows,
                        write_life_rows,
                        write_plan_rows,
                        place_bodies,
                        name_body_rooms,
                        place_guests,
                        write_host_tick,
                        write_host_day,
                        continuation::write_body_continuations,
                        possession_rows::write_seat_possessions,
                        admission::write_seat_admissions,
                        row_recipes::write_row_recipes,
                    )
                        .before(ServerSystems::Send),
                );
            }
            HostedRole::Guest => {
                use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
                app.init_resource::<input_clock::GuestInputClock>();
                // A guest that predicts its own body (`PredictsOwnBody`)
                // replays its room on the host's word, presenting nothing.
                app.init_resource::<prediction::GuestPrediction>().init_resource::<GuestPredictionStats>();
                app.init_resource::<row_recipes::GuestRecipeStats>()
                    .init_resource::<row_recipes::EndedHere>()
                    .init_resource::<row_recipes::RetiredHostBodies>();
                app.add_observer(row_recipes::record_ended_here)
                    .add_observer(row_recipes::record_retired_host_body)
                    .add_observer(row_recipes::withhold_unpredicted_issue);
                app.add_systems(PostUpdate, row_recipes::despawn_withheld_issue);
                room_rollback::register_presentation_replay_channels(app);
                let sim = app.sim_schedule();
                app.add_systems(
                    sim,
                    prediction::predict_own_tick
                        .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                        .before(ambition_platformer2d_shared_tangle::schedule::SimClockHead),
                );
                // The bodies it does not predict ride its lifts by forecast (HP4).
                app.add_systems(
                    PreUpdate,
                    prediction::mark_external_occupants.after(apply_body_rows).before(prediction::reconcile_own_body),
                );
                app.add_systems(PreUpdate, prediction::reconcile_own_body.after(apply_body_rows).after(apply_life_rows));
                // A seat's possession, after a correction's replay restored
                // the seats with the room (HP5).
                app.add_systems(PreUpdate, possession_rows::adopt_seat_possessions.after(prediction::reconcile_own_body));
                app.add_systems(PreUpdate, possession_rows::decide_own_possession_on_the_host);
                // The ticks a guest owes to catch up with its estimate run
                // after its own, before its inputs for them are sent (HP3).
                app.add_systems(PostUpdate, prediction::catch_up_own_ticks.before(ClientSystems::Send));
                // A predicting guest's simulation names the primary seat its
                // subject each tick, as the host's does; its view follows its
                // own seat again after the ticks.
                app.add_systems(Update, view_own_seat);
                // Signed before each receive as well: a body the guest's own
                // room construction made late in a frame must carry its
                // signature before the host's copy of it arrives.
                app.add_systems(Update, (keep_the_hosts_copy, sign_own_bodies).chain());
                app.add_systems(PreUpdate, (keep_the_hosts_copy, sign_own_bodies).chain().before(ClientSystems::Receive));
                app.add_systems(PostUpdate, (send_local_input, report_own_room).before(ClientSystems::Send));
                app.add_systems(
                    PreUpdate,
                    (take_assigned_seat, take_input_margins, follow_own_crossing, view_own_seat).chain().after(ClientSystems::Receive),
                );
                app.init_resource::<ambition_platformer2d_runtime::world_values::ImportedWorldWriteDecisions>();
                app.add_systems(PreUpdate, (take_world_write_decisions, follow_the_hosts_day).after(ClientSystems::Receive));
                app.add_systems(
                    PreUpdate,
                    (
                        build_spawned_bodies,
                        row_recipes::build_from_row_recipes,
                        row_recipes::retire_refused_proposals,
                        (apply_body_rows, apply_life_rows, apply_plan_rows),
                    )
                        .chain()
                        .after(ClientSystems::Receive),
                );
            }
        }
    }
}

/// The set a guest's sleeping simulation is nested in; it never runs.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GuestAsleep;

/// While present, a guest's simulation sleeps (see [`arm_the_guest_gate`]).
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct SimulationAsleep;

/// Present once [`arm_the_guest_gate`] has configured this App.
#[derive(Resource)]
struct GuestGateArmed;

/// The simulation phases a guest sleeps. The host simulates; the guest applies
/// its rows. Room changes stay awake (`RoomTransition`, inside
/// `CoreSimulation`, so the core's other phases are listed one by one): the
/// guest builds a room its player crossed into through its own room lifecycle.
pub const GUEST_SLEEPS: [ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase; 15] = {
    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase as Phase;
    [
        Phase::WorldPrep,
        Phase::PlayerInput,
        Phase::PlayerSimulation,
        Phase::Combat,
        Phase::PresentationSync,
        Phase::FeatureCollection,
        Phase::FeatureInteraction,
        Phase::EncounterSimulation,
        Phase::Cutscene,
        Phase::GameplayEffects,
        Phase::Progression,
        Phase::ResetProcessing,
        Phase::FeatureViewSync,
        Phase::PresentationVisualSync,
        Phase::Trace,
    ]
};

/// Nest [`GUEST_SLEEPS`] and `GameplayGated` (where NPC lives plan, in no
/// phase) in [`GuestAsleep`], which runs only while [`SimulationAsleep`] is
/// absent. Once is enough. A guest arms this when it is composed and inserts
/// `SimulationAsleep` when it starts showing the host's world.
///
/// Nested rather than conditioned one by one: Bevy 0.19 drops a condition
/// added to a set that already has one once the schedule is built (the
/// rebuild moves the built conditions back over it), and `GameplayGated` has
/// one. `GuestAsleep` is new, so its condition stands.
pub fn arm_the_guest_gate(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
    if app.world().contains_resource::<GuestGateArmed>() {
        return;
    }
    app.insert_resource(GuestGateArmed);
    let schedule = app.sim_schedule();
    for phase in GUEST_SLEEPS {
        app.configure_sets(schedule, phase.in_set(GuestAsleep));
    }
    app.configure_sets(schedule, ambition_platformer2d_shared_tangle::schedule::GameplayGated.in_set(GuestAsleep));
    app.configure_sets(schedule, GuestAsleep.run_if(not(resource_exists::<SimulationAsleep>)));
}

/// Put this App's simulation to sleep now, as a guest does: [`arm_the_guest_gate`]
/// and [`SimulationAsleep`]. [`HostedWorldPlugin`] does not call it, so an App
/// can set itself up first.
pub fn put_the_simulation_to_sleep(app: &mut App) {
    arm_the_guest_gate(app);
    app.insert_resource(SimulationAsleep);
}

/// A guest's simulation goes to sleep once it is connected and holds a live
/// room: until then it is a game of its own, from then on it shows the host's.
/// Rooms rewind alone on a host that rewinds its guests' rooms and on a guest
/// that predicts its own body. The lifecycle reads that as
/// [`SimulationIslands`](ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands),
/// kept here from the mode before the frame's simulation runs.
fn sync_simulation_islands(
    mut commands: Commands,
    rewinds: Option<Res<room_rollback::RewindsGuestRooms>>,
    predicts: Option<Res<PredictsOwnBody>>,
    islands: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands>>,
) {
    match (rewinds.is_some() || predicts.is_some(), islands.is_some()) {
        (true, false) => commands.insert_resource(ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands),
        (false, true) => commands.remove_resource::<ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands>(),
        _ => {}
    }
}

/// A guest that predicts its own body ([`PredictsOwnBody`]) stays awake.
pub fn sleep_once_connected(
    mut commands: Commands,
    state: Res<State<ClientState>>,
    rooms: Query<(), With<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>>,
    asleep: Option<Res<SimulationAsleep>>,
    predicts: Option<Res<PredictsOwnBody>>,
) {
    let predicts = predicts.is_some();
    if asleep.is_none() && !predicts && *state.get() == ClientState::Connected && !rooms.is_empty() {
        commands.insert_resource(SimulationAsleep);
    }
}

/// On the guest: the local seat whose devices drive its [`LocalSeat`] on the
/// host. Without it the guest sends `LocalSeat`'s own frame; a player's App
/// reads its keyboard and pads as seat 0 whatever seat the host gave it.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputFromSeat(pub PlayerSlot);

/// A body is replicated under the signature of its `SimId`.
fn signature() -> Signature {
    Signature::of::<SimId>()
}

/// Mark each new body of the host's world for replication.
fn mark_hosted_bodies(
    mut commands: Commands,
    bodies: Query<Entity, (With<SimId>, With<BodyKinematics>, Without<Replicated>)>,
) {
    for body in &bodies {
        commands.entity(body).insert((Replicated, signature()));
    }
}

/// Write the spawn row of each replicated body.
///
/// The row names the body's construction, not who drives it now: a home
/// body (`PlayerEntity`) is built by its session's home-body recipe for its
/// home seat, whether or not that seat is possessing another body; any other
/// body is built as the actor it is, even while a seat drives it (HP5).
fn write_spawn_rows(
    mut commands: Commands,
    bodies: Query<
        (
            Entity,
            &SimId,
            Option<&FeatureId>,
            Option<&Name>,
            &CharacterForm,
            &BodyKinematics,
            Option<&ActorFaction>,
            (
                Option<&DrivingParticipant>,
                Has<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
                Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
            ),
        ),
        (With<Replicated>, Without<SpawnRow>),
    >,
    states: Res<ambition_platformer2d_actor::control::possession::PossessionState>,
) {
    for (body, id, feature, name, worn, kinematics, faction, (driver, home, origin)) in &bodies {
        let seat = home.then(|| possession_rows::home_seat(&states, body, driver)).flatten();
        // A player body has no feature id; an NPC body without one is not
        // something the staged-actor road can build.
        let feature = match (feature, seat) {
            (_, Some(_)) => feature.map_or_else(String::new, |feature| feature.0.clone()),
            (Some(feature), None) => feature.0.clone(),
            (None, None) => continue,
        };
        let half = kinematics.canonical_size * 0.5;
        commands.entity(body).insert(SpawnRow {
            sim_id: id.as_str().to_owned(),
            name: name.map_or_else(|| feature.clone(), |name| name.as_str().to_owned()),
            feature,
            character: worn.0.as_str().to_owned(),
            half_size: [half.x, half.y],
            npc: faction == Some(&ActorFaction::Npc),
            seat: seat.map(|seat| seat.0),
            driver: driver.map(|driver| driver.0 .0),
            authored: match origin {
                Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { source, instance }) => {
                    Some(AuthoredAt { room: source.clone(), instance: instance.clone() })
                }
                _ => None,
            },
        });
    }
}

/// What the guest builds a player's body from: its own session's home-body
/// recipe, as a joining seat's body is built (`seat_a_joining_participant`).
#[derive(bevy::ecs::system::SystemParam)]
struct HomeBodyRecipe<'w, 's> {
    roots: Query<
        'w,
        's,
        (
            &'static ambition_platformer2d_shared_tangle::lifecycle::SessionRoot,
            &'static ambition_platformer2d_session::initial_body::HomeBodyResources,
            &'static ambition_platformer2d_actor::avatar::HomeBodyAbilities,
        ),
    >,
    tuning: Res<'w, ambition_platformer2d_core::ActiveMovementTuning>,
    cast: Option<Res<'w, ambition_characters::session_cast::ActiveSessionCast>>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<'w, 's, ambition_platformer2d_core::RoomGeometry>,
    seat: Option<Res<'w, LocalSeat>>,
    seated: Query<'w, 's, (Entity, &'static DrivingParticipant, Option<&'static InRoomInstance>), With<BodyKinematics>>,
}

/// The authored placements a guest rebuilds a placed body from: its own
/// session's room set, and the lowering that built the body on the host.
/// `Option`, so that a frame with no single session root defers the rows and
/// does not skip the whole builder.
#[derive(bevy::ecs::system::SystemParam)]
struct AuthoredPlacements<'w, 's> {
    rooms: Option<
        Single<
            'w,
            's,
            &'static ambition_platformer2d_world::rooms::RoomSet,
            With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>,
        >,
    >,
    lowering: Option<Res<'w, ambition_platformer2d_construction::placements::PlacementLoweringRegistry>>,
}

/// Build each replicated body the guest does not hold from its spawn row,
/// into the replicated entity: a player's through its session's home-body
/// recipe, any other as a staged-actor row committed by the construction
/// executor onto the root replication allocated for it.
#[allow(clippy::too_many_arguments)]
fn build_spawned_bodies(
    mut commands: Commands,
    rows: Query<(Entity, &SpawnRow, Option<&BodyRow>, Option<&RoomNamed>), (With<Remote>, Without<BodyKinematics>, Without<BuiltFromSpawnRow>)>,
    live: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    sprite_content: Res<ambition_sprite_sheet::SpriteContent>,
    authored_sheets: Res<ambition_sprite_sheet::character::sheets::AuthoredSheets>,
    characters: Res<ambition_characters::actor::character_catalog::CharacterCatalog>,
    registry: Option<Res<ambition_platformer2d_construction::ActorConstructionRegistry>>,
    prepared: ambition_characters::prepared::SessionCast,
    active_session: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    home: HomeBodyRecipe,
    authored: AuthoredPlacements,
    held_items: ambition_characters::held_items::HeldItems,
) {
    let Some(session) =
        ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    let mut staged = Vec::new();
    let mut placed = Vec::new();
    let standing = home
        .seat
        .as_deref()
        .and_then(|own| watched(home.seated.iter().map(|(body, driver, _)| (body, driver.0)), own.0))
        .and_then(|body| live.spec_of(body));
    for (root, row, at, named) in &rows {
        // A row of another room waits until the guest stands there. Built into
        // the room that the guest is leaving, the body would go with that room.
        // A guest with no seat yet has no place to stand.
        if named.is_some_and(|named| standing.map_or(!live.is_live(&named.0), |here| here.id != named.0)) {
            continue;
        }
        if let Some(seat) = row.seat {
            if build_player_body(&mut commands, &sprite_content, session, active_session.as_deref(), &home, root, row, seat, at) {
                commands
                    .entity(root)
                    .insert((SimId::from_snapshot(row.sim_id.clone()), BuiltFromSpawnRow));
            }
            continue;
        }
        // ⛔ A BODY AN AUTHORED PLACEMENT DECLARED IS BUILT FROM THAT PLACEMENT,
        // through the lowering that built it on the host. The staged-actor
        // road below builds an enemy with a passive brain and requires
        // authored locomotion: a placed townsperson has none, and built that
        // way it panicked the guest (the Lie-Down Inn's innkeeper,
        // 2026-12-16).
        if let Some(at) = &row.authored {
            let Some(rooms) = authored.rooms.as_deref() else {
                continue;
            };
            if let Some(record) = rooms.definition_by_id(&at.room).and_then(|home| {
                home.spec().placements.iter().find(|record| record.id.as_str() == at.instance).cloned()
            }) {
                commands.entity(root).insert(BuiltFromSpawnRow);
                if let Some(driver) = row.driver {
                    commands.entity(root).insert(DrivingParticipant(PlayerSlot(driver)));
                }
                placed.push((root, SimId::from_snapshot(row.sim_id.clone()), at.room.clone(), record));
                continue;
            }
        }
        let request = ambition_platformer2d_actor_spawn::SpawnActorRequest {
            id: row.feature.clone(),
            name: row.name.clone(),
            pos: at.map_or(Vec2::ZERO, |at| Vec2::from(at.pos)),
            half_size: Vec2::from(row.half_size),
            faction: if row.npc { ActorFaction::Npc } else { ActorFaction::Enemy },
            grudge_against: None,
            // A spawn row builds an enemy or a person, never a boss.
            kind: ambition_platformer2d_actor_spawn::SpawnActorKind::Enemy {
                brain: ambition_entity_catalog::placements::CharacterBrain::Passive,
                character: ambition_entity_catalog::CharacterId::from(row.character.as_str()),
            },
        };
        // Each replicated row is built once, built or refused. An actor a
        // seat was staged to drive keeps that assignment; it is still built
        // as the actor it is.
        commands.entity(root).insert(BuiltFromSpawnRow);
        if let Some(driver) = row.driver {
            commands.entity(root).insert(DrivingParticipant(PlayerSlot(driver)));
        }
        staged.push((root, SimId::from_snapshot(row.sim_id.clone()), request));
    }
    if staged.is_empty() && placed.is_empty() {
        return;
    }
    let Some(registry) = registry else {
        bevy::log::error!("a guest received spawn rows, but the construction capability is not installed");
        return;
    };
    // The filter sends a guest the bodies of its own seat's room, so each is
    // built into that live room, as a player's body is (HP5): a body with no
    // room is no live room's member, and a targeting or contact query that
    // matches rooms does not see it.
    let own_room = home
        .seat
        .as_deref()
        .and_then(|own| watched(home.seated.iter().map(|(body, driver, room)| ((body, room), driver.0)), own.0))
        .and_then(|(_, room)| room.map(|room| room.0));
    let session = session.in_room(own_room);
    use ambition_platformer2d_shared_tangle::construction as c;
    let mut context = ambition_platformer2d_construction::placements::ActorPlacementContext::new(
        &sprite_content,
        &characters,
        &authored_sheets,
        &held_items,
    );
    if let Some(cast) = prepared.get() {
        context = context.with_prepared(cast);
    }
    let services = ambition_platformer2d_construction::ActorConstructionServices { context };
    // The rows are the host's: their identity is the host's, and the host
    // planned any hands as rows of their own, so each row is one body.
    let roots: std::collections::BTreeMap<SimId, Entity> = staged
        .iter()
        .map(|(root, id, _)| (id.clone(), *root))
        .chain(placed.iter().map(|(root, id, ..)| (id.clone(), *root)))
        .collect();
    let mut rows: Vec<_> = staged
        .into_iter()
        .map(|(_, sim_id, request)| ambition_platformer2d_construction::ActorConstructionRequest {
            origin: c::SpawnOrigin::ProviderStaged {
                provider: "hosted-guest".to_owned(),
                room: "-".to_owned(),
                instance: sim_id.as_str().to_owned(),
            },
            sim_id,
            parameters: ambition_platformer2d_construction::ActorConstructionParams::StagedActor(request),
            relations: Vec::new(),
        })
        .collect();
    for (_, _, room, record) in placed {
        let Some(lowering) = authored.lowering.as_deref() else {
            bevy::log::error!("a guest received an authored placement's body, but the placement capability is not installed");
            return;
        };
        // Present: the row was placed only after its room resolved.
        let Some(home) = authored.rooms.as_deref().and_then(|rooms| rooms.definition_by_id(&room)) else {
            continue;
        };
        let spec = home.spec();
        let paths = ambition_platformer2d_world::rooms::kinematic_path_lookup(&spec.kinematic_paths);
        match lowering.plan_room(&spec.id, &paths, std::slice::from_ref(&record)) {
            Ok(plan) => rows.extend(ambition_platformer2d_construction::placement_requests(
                &plan, spec, &paths,
                ambition_platformer2d_construction::PlacementStart::Resident(prepared.get()),
            )),
            Err(error) => bevy::log::error!("a guest could not plan the authored placement `{}`: {error}", record.id.0),
        }
    }
    let scope = c::ConstructionScope::in_generation(c::ContentBinding::RuntimeDynamic, None);
    let prepare = |rows: Vec<_>| {
        ambition_platformer2d_construction::ActorConstructionPlan::prepare_in_lane(
            scope.clone(),
            c::ConstructionLane::named("hosted-guest"),
            rows,
            &std::collections::BTreeSet::new(),
            &registry,
        )
    };
    // One row that cannot be planned refuses the whole batch, and each row is
    // tried once: it is left out, and the others are built.
    let whole = prepare(rows.clone());
    let plan = if whole.is_err() {
        let sound = rows
            .into_iter()
            .filter(|row: &ambition_platformer2d_construction::ActorConstructionRequest| match prepare(vec![row.clone()]) {
                Ok(_) => true,
                Err(error) => {
                    bevy::log::error!("a guest could not build the host's spawn row `{}`: {error}", row.sim_id.as_str());
                    false
                }
            })
            .collect();
        prepare(sound)
    } else {
        whole
    };
    let built = plan
    .and_then(|plan| {
        plan.commit_replicated(
            &roots,
            &mut c::ConstructionExecCtx {
                commands: &mut commands,
                scope: &scope,
                session,
                services: &services,
                facts: &ambition_platformer2d_construction::PersistedFates::unrecorded(),
            },
        )
    });
    if let Err(error) = built {
        bevy::log::error!("a guest could not build the host's spawn rows: {error}");
    }
}

/// Build a player's body into the replicated entity, in the room the guest's
/// own seat stands in (the filter sends another player's body only there).
/// False while the guest has no seat body, room or session root to build it
/// from; the row is tried again next frame.
#[allow(clippy::too_many_arguments)]
fn build_player_body(
    commands: &mut Commands,
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    session: ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope,
    active: Option<&ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>,
    home: &HomeBodyRecipe,
    root: Entity,
    row: &SpawnRow,
    seat: u8,
    at: Option<&BodyRow>,
) -> bool {
    let seat = PlayerSlot(seat);
    let Some(own) = home.seat.as_deref() else {
        return false;
    };
    let Some((own_body, _, room)) = watched(home.seated.iter().map(|(body, driver, room)| ((body, driver, room), driver.0)), own.0) else {
        return false;
    };
    let Some(world) = home.rooms.of(own_body) else {
        return false;
    };
    let current = active.and_then(ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope::current);
    let Some((_, resources, abilities)) = home.roots.iter().find(|(root, ..)| Some(root.0) == current) else {
        return false;
    };
    let character = ambition_platformer2d_session::initial_body::StartingCharacter::new(row.character.as_str());
    let body = ambition_platformer2d_session::setup::HomeBody {
        seat,
        at: at.map_or(Vec2::ZERO, |at| Vec2::from(at.pos)),
        world,
        tuning: &home.tuning,
        character: &character,
        default_character_id: row.character.as_str(),
        prepared_characters: home.cast.as_deref().and_then(|cast| cast.cast()),
        resources,
        abilities,
    };
    let scope = session.in_room(room.map(|room| room.0));
    if seat == PlayerSlot::PRIMARY {
        ambition_platformer2d_session::setup::build_home_body_into(
            sprite_content,
            commands,
            scope,
            body,
            (
                ambition_platformer2d_shared_tangle::markers::PrimaryPlayer,
                ambition_platformer2d_shared_tangle::body::PrimaryBody,
            ),
            root,
        );
    } else {
        ambition_platformer2d_session::setup::build_home_body_into(sprite_content, commands, scope, body, (), root);
    }
    true
}

/// The guest's room built a body whose spawn row was already here. Keep the
/// host's copy, which [`build_spawned_bodies`] builds next: a signature cannot
/// join two entities. A seat's body stays, as its own session built it.
fn keep_the_hosts_copy(
    mut commands: Commands,
    waiting: Query<&SpawnRow, (With<Remote>, Without<BodyKinematics>)>,
    own: Query<(Entity, &SimId), (With<BodyKinematics>, Without<Signature>, Without<Remote>)>,
) {
    if waiting.is_empty() {
        return;
    }
    for (body, id) in &own {
        if waiting.iter().any(|row| row.seat.is_none() && row.sim_id == id.as_str()) {
            commands.entity(body).despawn();
        }
    }
}

/// The guest signs the bodies it built, so the host's replication continues
/// into them.
fn sign_own_bodies(
    mut commands: Commands,
    bodies: Query<Entity, (With<SimId>, With<BodyKinematics>, Without<Signature>, Without<Remote>)>,
) {
    for body in &bodies {
        commands.entity(body).insert(signature());
    }
}

/// Write each replicated body's row from its kinematics, before the send.
fn write_body_rows(
    mut commands: Commands,
    mut bodies: Query<(Entity, &BodyKinematics, Option<&mut BodyRow>), With<Replicated>>,
) {
    for (entity, body, row) in &mut bodies {
        let now = BodyRow::of(body);
        match row {
            Some(mut row) => {
                row.set_if_neq(now);
            }
            None => {
                commands.entity(entity).insert(now);
            }
        }
    }
}

/// Name each replicated body's room definition on it, when it changes.
fn name_body_rooms(
    mut commands: Commands,
    bodies: Query<(Entity, Option<&RoomNamed>), (With<Replicated>, With<InRoomInstance>)>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
) {
    for (body, named) in &bodies {
        let Some(spec) = rooms.spec_of(body) else {
            continue;
        };
        if named.is_none_or(|named| named.0 != spec.id) {
            commands.entity(body).insert(RoomNamed(spec.id.clone()));
        }
    }
}

/// Assign a free seat from the session roster. Authorized clients wait and
/// retry while every seat is occupied ([`SeatsGuests`]).
fn seat_connecting_guests(
    mut commands: Commands,
    arrived: Query<Entity, (With<AuthorizedClient>, Without<GuestSeat>)>,
    members: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_session::participants::SessionParticipants>,
    seated: Query<&GuestSeat>,
    mut told: MessageWriter<ToClients<SeatAssigned>>,
) {
    let mut taken: std::collections::BTreeSet<u8> = seated.iter().map(|seat| seat.0 .0).collect();
    taken.extend(members.iter().map(|slot| slot.0));
    let mut clients: Vec<_> = arrived.iter().collect();
    clients.sort();
    for client in clients {
        let max = ambition_characters::control::SlotControls::MAX_SLOTS as u8;
        let Some(seat) = (1..max).find(|seat| !taken.contains(seat)) else {
            break;
        };
        taken.insert(seat);
        commands.entity(client).insert(GuestSeat(PlayerSlot(seat)));
        told.write(ToClients { targets: SendTargets::Single(client.into()), message: SeatAssigned(seat) });
    }
}

/// A sleeping guest's camera and prompts follow the body its own seat drives
/// ([`LocalSeat`]), not seat 0's: the subject's own resolver
/// (`resolve_controlled_subject`, in `PlayerInput`) sleeps with the guest's
/// simulation, and it names the primary seat.
fn view_own_seat(
    seat: Option<Res<LocalSeat>>,
    asleep: Option<Res<SimulationAsleep>>,
    predicts: Option<Res<PredictsOwnBody>>,
    drivers: Query<(Entity, &DrivingParticipant)>,
    mut subject: ResMut<ambition_platformer2d_shared_tangle::markers::ControlledSubject>,
) {
    let Some(seat) = seat.filter(|_| asleep.is_some() || predicts.is_some()) else {
        return;
    };
    let own = ambition_platformer2d_actor::control::body_driving_seat(&drivers, seat.0);
    if own.is_some() && subject.0 != own {
        subject.0 = own;
    }
}

/// On a guest: the ticks past its estimate of the host tick it stamps its
/// input (run-ahead). `None` on an App that is no guest.
pub fn guest_run_ahead(world: &World) -> Option<u64> {
    world.get_resource::<input_clock::GuestInputClock>().map(input_clock::GuestInputClock::lead)
}

/// Move this guest's run-ahead by the host's reports of its inputs' arrival.
fn take_input_margins(mut reports: MessageReader<InputMargin>, mut clock: ResMut<input_clock::GuestInputClock>) {
    for report in reports.read() {
        clock.arrived(report.sequence, report.margin);
    }
}

/// On the host: send its guests each world-value decision told since the last
/// frame (HP1).
fn tell_world_write_decisions(
    held: Option<Res<ambition_platformer2d_runtime::world_values::HeldWorldWrites>>,
    mut told_through: Local<u64>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut told: MessageWriter<ToClients<WorldWriteDecided>>,
) {
    let Some(held) = held else { return };
    // A new session counts from the start: nothing of it is told yet.
    if tick.is_some_and(|tick| tick.0 < *told_through) {
        *told_through = 0;
    }
    let mut newest = *told_through;
    for (tick, decision) in held.decided_after(*told_through) {
        newest = newest.max(tick);
        told.write(ToClients {
            targets: SendTargets::CLIENTS_ONLY,
            message: WorldWriteDecided { writer: decision.writer, entry: decision.entry, request: decision.request, code: decision.code },
        });
    }
    *told_through = newest;
}

/// On a guest: hand the host's decisions to the world-value owner, which
/// tells them at its next settle step.
fn take_world_write_decisions(
    mut decided: MessageReader<WorldWriteDecided>,
    mut imported: ResMut<ambition_platformer2d_runtime::world_values::ImportedWorldWriteDecisions>,
) {
    for decision in decided.read() {
        imported.0.push(ambition_platformer2d_runtime::world_values::WorldWriteDecision {
            writer: decision.writer.clone(),
            entry: decision.entry.clone(),
            request: decision.request,
            code: decision.code.clone(),
        });
    }
}

/// Take the seat the host gave this guest as the one it drives.
fn take_assigned_seat(mut commands: Commands, mut assigned: MessageReader<SeatAssigned>, mut clock: ResMut<input_clock::GuestInputClock>) {
    if let Some(seat) = assigned.read().last() {
        commands.insert_resource(LocalSeat(PlayerSlot(seat.0)));
        *clock = Default::default();
    }
}

/// A new session on the host counts its ticks from the start. The inputs and
/// saves of the last one name ticks far ahead, and would hold each guest's
/// input back until this session is as old.
fn begin_guest_inputs_with_the_session(
    mut activated: MessageReader<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeActivated>,
    guests: Query<&GuestSeat>,
    mut inputs: ResMut<room_rollback::GuestInputs>,
    tick: Res<ambition_time::SimTick>,
) {
    if activated.read().count() > 0 {
        inputs.begin_session(guests.iter().map(|seat| seat.0), tick.0.saturating_add(1));
    }
}

/// End input ownership when a client leaves or changes seats. Queue the old
/// participant's leave through the host intent owner.
fn retire_departed_guests(
    guests: Query<(Entity, &GuestSeat)>,
    mut inputs: ResMut<room_rollback::GuestInputs>,
    tick: Res<ambition_time::SimTick>,
    mut raw: Option<ResMut<ambition_characters::control::SeatRawFrames>>,
    mut slots: Option<ResMut<ambition_characters::control::SlotControls>>,
    mut latches: Option<ResMut<ambition_characters::control::SlotControlLatches>>,
    mut seated: Local<std::collections::BTreeMap<Entity, PlayerSlot>>,
    mut leave: ambition_platformer2d_shared_tangle::host_intents::HostIntentWriter<
        ambition_platformer2d_session::leave::ParticipantLeaveRequested,
    >,
) {
    let now: std::collections::BTreeMap<Entity, PlayerSlot> = guests.iter().map(|(client, seat)| (client, seat.0)).collect();
    for (client, seat) in seated.iter() {
        if now.get(client) != Some(seat) {
            inputs.forget_seat(*seat);
            if let Some(raw) = raw.as_deref_mut() { raw.set(*seat, Default::default()); }
            if let Some(slots) = slots.as_deref_mut() { slots.set(*seat, Default::default()); }
            if let Some(latches) = latches.as_deref_mut() { latches.reset(*seat); }
            leave.write(ambition_platformer2d_session::leave::ParticipantLeaveRequested { participant: *seat });
        }
    }
    for (client, seat) in &now {
        if seated.get(client) != Some(seat) {
            inputs.begin_ownership(*seat, tick.0.saturating_add(1));
        }
    }
    *seated = now;
}

/// Keep the room each guest last said it holds.
fn note_guest_rooms(mut commands: Commands, mut said: MessageReader<FromClient<GuestRoom>>) {
    for room in said.read() {
        if let Some(client) = room.client_id.entity() {
            commands.entity(client).insert(GuestHolds(room.message.0.clone()));
        }
    }
}

/// Tell the host the room this guest's own body stands in, when it changes,
/// once every identified body the guest built there carries its signature
/// (so the host's copies continue into them rather than arriving beside
/// them).
fn report_own_room(
    seat: Option<Res<LocalSeat>>,
    bodies: Query<(Entity, &DrivingParticipant, &InRoomInstance)>,
    unsigned: Query<&InRoomInstance, (With<SimId>, With<BodyKinematics>, Without<Signature>, Without<Remote>)>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    mut said: Local<Option<String>>,
    mut reports: MessageWriter<GuestRoom>,
) {
    let Some(seat) = seat else {
        return;
    };
    // A seat assigned again is a new connection, which was told nothing.
    if seat.is_changed() {
        *said = None;
    }
    let Some((body, room)) = watched(bodies.iter().map(|(body, driver, room)| ((body, room.0), driver.0)), seat.0) else {
        return;
    };
    let Some(here) = rooms.spec_of(body).map(|spec| spec.id.clone()) else {
        return;
    };
    if said.as_ref() == Some(&here) || unsigned.iter().any(|at| at.0 == room) {
        return;
    }
    reports.write(GuestRoom(here.clone()));
    *said = Some(here);
}

/// When the host names this guest's own body into a room it does not stand
/// in here, record that crossing in the guest's room lifecycle, at the
/// body's row: the guest builds the room as a door would have. Recorded once
/// for each room named.
fn follow_own_crossing(world: &mut World, mut asked: Local<Option<String>>) {
    use ambition_platformer2d_session::lifecycle_commit::{
        BodyTransferRequirement, LifecycleIntent, PendingLifecycleCommit, RoomArrival, RoomBodyTransfer, RoomTransitionIntent,
    };
    let Some(seat) = world.get_resource::<LocalSeat>().copied() else {
        return;
    };
    let Some((body, named, at)) = watched(
        world
            .query::<(Entity, &DrivingParticipant, &RoomNamed, &BodyRow)>()
            .iter(world)
            .map(|(body, driver, named, row)| ((body, named.0.clone(), Vec2::from(row.pos)), driver.0)),
        seat.0,
    ) else {
        return;
    };
    let here = {
        let mut state = bevy::ecs::system::SystemState::<ambition_platformer2d_world::rooms::LiveRoomSpecs>::new(world);
        let Ok(rooms) = state.get(world) else {
            return;
        };
        rooms.spec_of(body).map(|spec| spec.id.clone())
    };
    if here.as_ref() == Some(&named) {
        // Arrived: a later crossing into this room is asked for again.
        *asked = None;
        return;
    }
    if asked.as_ref() == Some(&named) {
        return;
    }
    let Some(subject) = ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::of_entity(world, body) else {
        return;
    };
    let frame = world
        .get_resource::<ambition_platformer2d_core::ConfirmedFrameBoundary>()
        .map_or(0, |boundary| boundary.current);
    let Some(mut pending) = world.get_resource_mut::<PendingLifecycleCommit>() else {
        return;
    };
    let admitted = pending
        .record(
            frame,
            LifecycleIntent::Transition(RoomTransitionIntent {
                disposition: Default::default(),
                source_zone: None,
                initiator: RoomBodyTransfer {
                    requirement: BodyTransferRequirement::InPlay,
                    subject,
                    arrival: RoomArrival::At(at),
                    participant: Some(seat.0),
                },
                companions: Vec::new(),
                target_room: named.clone().into(),
                edge_exit: false,
                zone_sfx: None,
            }),
        )
        .admitted();
    if admitted {
        *asked = Some(named);
    }
}

/// The body a guest watches: the one its seat drives, or, until it has one
/// (it joins the host's session by pressing Start), the host's player's. So a
/// guest that booted in another room is taken to where the host plays, and a
/// guest's first body is built there.
fn watched<T>(bodies: impl Iterator<Item = (T, PlayerSlot)>, seat: PlayerSlot) -> Option<T> {
    let mut primary = None;
    for (body, driver) in bodies {
        if driver == seat {
            return Some(body);
        }
        if driver == PlayerSlot::PRIMARY && primary.is_none() {
            primary = Some(body);
        }
    }
    primary
}

/// On a guest: the live room its own seat's body stands in.
pub(crate) fn own_seat_room(world: &mut World) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
    let seat = world.get_resource::<LocalSeat>()?.0;
    let bodies: Vec<_> = world
        .query::<(Entity, &DrivingParticipant, Option<&InRoomInstance>)>()
        .iter(world)
        .map(|(body, driver, room)| ((body, room.map(|room| room.0)), driver.0))
        .collect();
    watched(bodies.into_iter(), seat).and_then(|(_, room)| room)
}

/// Drive each guest's seat with the input it sent, in the order sent.
fn apply_guest_inputs(world: &mut World) {
    let received: Vec<FromClient<GuestInput>> = world.resource_mut::<Messages<FromClient<GuestInput>>>().drain().collect();
    let rewinds = world.contains_resource::<room_rollback::RewindsGuestRooms>();
    let now = world.resource::<ambition_time::SimTick>().0;
    let mut stamped = Vec::new();
    for input in received {
        let Some(client) = input.client_id.entity() else { continue };
        let Some(seat) = world.get::<GuestSeat>(client).copied() else {
            continue;
        };
        // How early it arrived: the next tick to run is `now + 1`.
        let margin = input.message.tick as i64 - (now as i64 + 1);
        let mut arrivals = world.get::<InputArrivals>(client).copied().unwrap_or(InputArrivals { latest: None, since: now });
        if arrivals.latest.is_none_or(|(latest, _)| margin <= latest) {
            arrivals.latest = Some((margin, input.message.sequence));
        }
        world.entity_mut(client).insert(arrivals);
        if let Some((tick, frame)) = world.resource_mut::<room_rollback::GuestInputs>().record(seat.0, input.message, now) {
            // Replay needs the whole tick. Live delivery needs only this
            // sample's edges; earlier samples have already reached the seat.
            stamped.push((seat.0, tick, frame, input.message.frame));
        }
    }
    report_input_margins(world, now);
    if rewinds {
        room_rollback::take_arrived_inputs(world, stamped);
    } else {
        let mut samples = std::collections::BTreeMap::<_, ambition_platformer2d_core::ControlFrame>::new();
        for (seat, _, _, frame) in stamped {
            let merged = samples.entry(seat).or_default();
            *merged = merged.merge_sample(frame);
        }
        for (seat, frame) in samples {
            ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, seat, frame);
        }
    }
}

/// Tell each guest how its latest-arriving input of the window arrived, once a
/// window of [`MARGIN_REPORT_TICKS`] has passed.
fn report_input_margins(world: &mut World, now: u64) {
    let due: Vec<(Entity, i64, u64)> = world
        .query::<(Entity, &InputArrivals)>()
        .iter(world)
        .filter(|(_, arrivals)| now.saturating_sub(arrivals.since) >= MARGIN_REPORT_TICKS)
        .filter_map(|(client, arrivals)| arrivals.latest.map(|(margin, sequence)| (client, margin, sequence)))
        .collect();
    for (client, margin, sequence) in due {
        world.entity_mut(client).insert(InputArrivals { latest: None, since: now });
        world.write_message(ToClients { targets: SendTargets::Single(client.into()), message: InputMargin { sequence, margin } });
    }
}

/// Put the host's tick on its replicated clock entity, before the send.
fn write_host_tick(tick: Option<Res<ambition_time::SimTick>>, mut clocks: Query<&mut HostTick>) {
    let Some(tick) = tick else {
        return;
    };
    for mut clock in &mut clocks {
        clock.set_if_neq(HostTick(tick.0));
    }
}

/// Put the host's day on the same entity, once a second.
fn write_host_day(clock: Option<Res<ambition_time::DayClock>>, mut days: Query<&mut HostDay>) {
    let Some(clock) = clock else { return };
    for mut day in &mut days {
        day.set_if_neq(HostDay { day: clock.day, seconds: clock.seconds as u32 });
    }
}

/// How far a guest's clock may be from the host's last whole second.
const DAY_DRIFT_S: f32 = 2.0;

/// On a guest: take the host's day when the guest's own clock is not near it.
fn follow_the_hosts_day(days: Query<&HostDay>, cycle: Option<Res<ambition_time::DayCycle>>, clock: Option<ResMut<ambition_time::DayClock>>) {
    let (Some(host), Some(mut clock)) = (days.iter().next(), clock) else { return };
    // The host's clock has not begun.
    if host.day == 0 {
        return;
    }
    let seconds = host.seconds as f32;
    // At midnight the two can be on two days and one second apart.
    let days_apart = (f64::from(clock.day) - f64::from(host.day)) * cycle.map_or(f64::from(f32::MAX), |cycle| f64::from(cycle.day_length_s));
    if (days_apart + f64::from(clock.seconds - seconds)).abs() > f64::from(DAY_DRIFT_S) {
        *clock = ambition_time::DayClock { day: host.day, seconds };
    }
}

/// Send this guest's seat's raw frame to the host.
fn send_local_input(
    seat: Option<Res<LocalSeat>>,
    from: Option<Res<InputFromSeat>>,
    raw: Option<Res<ambition_characters::control::SeatRawFrames>>,
    clock: Query<&HostTick>,
    time: Res<Time<Real>>,
    fixed: Res<Time<Fixed>>,
    mut clock_state: ResMut<input_clock::GuestInputClock>,
    mut inputs: MessageWriter<GuestInput>,
    predicts: Option<Res<PredictsOwnBody>>,
    prediction: Option<Res<prediction::GuestPrediction>>,
) {
    // A predicting guest sends one input a tick, from the tick
    // (`prediction::predict_own_tick`), once its prediction has started.
    // Until then this sends, so the host hears the seat from the first
    // frame (HP3: one input producer at a time, and no gap). Both draw from
    // the one input clock, so the sequence continues across the handover.
    if predicts.is_some() && prediction.is_some_and(|prediction| prediction.started()) {
        return;
    }
    let Some(host) = clock.iter().next().map(|tick| tick.0) else { return };
    if let (Some(seat), Some(raw)) = (seat, raw) {
        let frame = raw.get(from.map_or(seat.0, |from| from.0));
        let (sequence, tick) = clock_state.sample(host, time.elapsed(), fixed.timestep());
        inputs.write(GuestInput { sequence, tick, frame });
    }
}

/// Put each replicated body's room on it, when it moves.
fn place_bodies(
    mut commands: Commands,
    bodies: Query<(Entity, &InRoomInstance, Option<&DrivingParticipant>, Option<&RoomOf>), With<Replicated>>,
) {
    for (body, room, driver, placed) in &bodies {
        let now = RoomOf { room: room.0.ordinal(), seat: driver.map(|driver| driver.0) };
        if placed != Some(&now) {
            commands.entity(body).insert(now);
        }
    }
}

/// Put each guest's room on its client entity: its seat's body's room, once
/// the guest says it holds a room of that definition (a guest that has said
/// nothing yet is taken at the room it booted in). Until then the view stays
/// where it was.
fn place_guests(
    mut commands: Commands,
    guests: Query<(Entity, &GuestSeat, Option<&GuestView>, Option<&GuestHolds>)>,
    drivers: Query<(Entity, &DrivingParticipant, &InRoomInstance)>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
) {
    for (client, seat, placed, holds) in &guests {
        let Some((body, room)) = watched(drivers.iter().map(|(body, driver, room)| ((body, room), driver.0)), seat.0) else {
            continue;
        };
        let held = holds.is_none_or(|holds| rooms.spec_of(body).is_some_and(|spec| spec.id == holds.0));
        if !held {
            continue;
        }
        let now = GuestView { room: room.0.ordinal(), seat: seat.0 };
        if placed != Some(&now) {
            commands.entity(client).insert(now);
        }
    }
}

/// Write each replicated body's life row, before the send.
fn write_life_rows(
    mut commands: Commands,
    mut bodies: Query<(Entity, &BodyHealth, Option<&DeathBeat>, Option<&mut LifeRow>), With<Replicated>>,
) {
    for (entity, health, beat, row) in &mut bodies {
        let now = LifeRow::of(health, beat);
        match row {
            Some(mut row) => {
                row.set_if_neq(now);
            }
            None => {
                commands.entity(entity).insert(now);
            }
        }
    }
}

/// Write each replicated life's plan row, when the life changed.
fn write_plan_rows(
    mut commands: Commands,
    mut lives: Query<
        (Entity, &ambition_npc_lives::life::Life, Option<&mut PlanRow>),
        (With<Replicated>, Changed<ambition_npc_lives::life::Life>),
    >,
) {
    for (entity, life, row) in &mut lives {
        match row {
            Some(mut row) => {
                if row.0 != *life {
                    row.0 = life.clone();
                }
            }
            None => {
                commands.entity(entity).insert(PlanRow(life.clone()));
            }
        }
    }
}

/// The seat whose body this guest predicts, if it predicts one: the host's
/// rows do not write that body outside its correction
/// (`prediction::reconcile_own_body`).
/// The seat a guest predicts: the host's rows do not write its body. While
/// prediction is unavailable they do (HP3).
fn predicted_seat(
    predicts: Option<Res<PredictsOwnBody>>,
    seat: Option<Res<LocalSeat>>,
    prediction: Option<Res<prediction::GuestPrediction>>,
) -> Option<PlayerSlot> {
    let suspended = prediction.is_some_and(|prediction| prediction.suspended());
    seat.filter(|_| predicts.is_some() && !suspended).map(|seat| seat.0)
}

/// Put each received plan row on the guest's body as its life.
fn apply_plan_rows(
    mut commands: Commands,
    mut lives: Query<
        (Entity, &PlanRow, Option<&mut ambition_npc_lives::life::Life>, Option<&DrivingParticipant>),
        Or<(Changed<PlanRow>, Added<ambition_npc_lives::life::Life>)>,
    >,
    predicts: Option<Res<PredictsOwnBody>>,
    seat: Option<Res<LocalSeat>>,
    prediction: Option<Res<prediction::GuestPrediction>>,
) {
    let own = predicted_seat(predicts, seat, prediction);
    for (entity, row, life, driver) in &mut lives {
        if own.is_some() && driver.map(|driver| driver.0) == own {
            continue;
        }
        match life {
            Some(mut life) => {
                if *life != row.0 {
                    *life = row.0.clone();
                }
            }
            None => {
                commands.entity(entity).insert(row.0.clone());
            }
        }
    }
}

/// Put each received life row on the guest's body.
fn apply_life_rows(
    mut bodies: Query<
        (&LifeRow, &mut BodyHealth, Option<&mut DeathBeat>, Option<&DrivingParticipant>),
        Or<(Changed<LifeRow>, Added<BodyHealth>)>,
    >,
    predicts: Option<Res<PredictsOwnBody>>,
    seat: Option<Res<LocalSeat>>,
    prediction: Option<Res<prediction::GuestPrediction>>,
) {
    let own = predicted_seat(predicts, seat, prediction);
    for (row, mut health, beat, driver) in &mut bodies {
        if own.is_some() && driver.map(|driver| driver.0) == own {
            continue;
        }
        row.write_into(&mut health, beat.map(|beat| beat.into_inner()));
    }
}

/// Put each received row on the guest's body. A guest that predicts its own
/// body corrects that one by replaying (`prediction::reconcile_own_body`).
///
/// A body the predicted subject minted (its shot: a `SimId` spawned by the
/// subject's) is the subject's own issue, predicted with it: the host's row of
/// it is older than its prediction, as the subject's own row is.
fn apply_body_rows(
    mut bodies: Query<
        (&BodyRow, &mut BodyKinematics, Option<&DrivingParticipant>, Option<&SimId>),
        Or<(Changed<BodyRow>, Added<BodyKinematics>)>,
    >,
    drivers: Query<(&DrivingParticipant, &SimId)>,
    predicts: Option<Res<PredictsOwnBody>>,
    seat: Option<Res<LocalSeat>>,
    prediction: Option<Res<prediction::GuestPrediction>>,
) {
    let own = predicted_seat(predicts, seat, prediction);
    let subjects: Vec<&SimId> =
        own.map(|own| drivers.iter().filter(|(driver, _)| driver.0 == own).map(|(_, id)| id).collect()).unwrap_or_default();
    for (row, mut body, driver, id) in &mut bodies {
        if own.is_some() && driver.map(|driver| driver.0) == own {
            continue;
        }
        if id.is_some_and(|id| subjects.iter().any(|subject| id.spawned_by(subject))) {
            continue;
        }
        row.write_into(&mut body);
    }
}

pub mod room_rollback;
mod admission;
mod continuation;
mod possession_rows;
mod row_recipes;
mod input_clock;
mod input_history;
mod prediction;
pub use continuation::{BodyContinuation, Environment, RoomPaceRow};
pub use admission::SeatAdmission;
pub use possession_rows::SeatPossessionRow;
pub use row_recipes::{GuestRecipeStats, RowRecipe};
pub use prediction::{GuestPredictionStats, PredictsOwnBody};
pub use room_rollback::{retained_room_history, RewindsGuestRooms, RoomRollbackStats, REWIND_HORIZON};

/// `bevy_replicon` itself, so a caller names the version this crate replicates with.
pub use bevy_replicon;

/// A real link: renet's netcode over UDP. Add `RepliconRenetPlugins` beside
/// `RepliconPlugins`, finish the App (replicon makes its channels in
/// `Plugin::finish`), then open the host's socket or join it.
#[cfg(feature = "renet")]
pub mod udp {
    use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
    use std::time::SystemTime;

    use bevy::prelude::World;
    use bevy_replicon::prelude::RepliconChannels;
    use bevy_replicon_renet::netcode::{
        ClientAuthentication, NetcodeClientTransport, NetcodeServerTransport, ServerAuthentication, ServerConfig,
    };
    use bevy_replicon_renet::renet::ConnectionConfig;
    use bevy_replicon_renet::RenetChannelsExt as _;

    pub use bevy_replicon_renet::{RenetClient, RenetServer, RepliconRenetPlugins};

    /// Both ends must name the same protocol, or netcode refuses the join.
    pub const PROTOCOL_ID: u64 = u64::from_le_bytes(*b"ambhost3");

    fn connection(world: &World) -> ConnectionConfig {
        let channels = world.resource::<RepliconChannels>();
        ConnectionConfig {
            server_channels_config: channels.server_configs(),
            client_channels_config: channels.client_configs(),
            ..Default::default()
        }
    }

    fn now() -> std::io::Result<std::time::Duration> {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_err(std::io::Error::other)
    }

    /// Open the host's socket on loopback `port` (0: any free port) for up to
    /// `guests` guests, unauthenticated. Returns the address guests join.
    pub fn host(world: &mut World, port: u16, guests: usize) -> std::io::Result<SocketAddr> {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, port))?;
        let address = socket.local_addr()?;
        host_on(world, socket, vec![address], guests)?;
        Ok(address)
    }

    /// Host on `socket`, joined at `public_addresses`, for up to `guests`
    /// guests, unauthenticated. Netcode refuses a join that names an address
    /// not in the list, so a host behind a router or a relay names the
    /// address its guests send to, not the one it is bound to.
    pub fn host_on(world: &mut World, socket: UdpSocket, public_addresses: Vec<SocketAddr>, guests: usize) -> std::io::Result<()> {
        let transport = NetcodeServerTransport::new(
            ServerConfig {
                current_time: now()?,
                max_clients: guests,
                protocol_id: PROTOCOL_ID,
                authentication: ServerAuthentication::Unsecure,
                public_addresses,
            },
            socket,
        )?;
        let server = RenetServer::new(connection(world));
        world.insert_resource(server);
        world.insert_resource(transport);
        Ok(())
    }

    /// Join the host at `server` as guest `client_id`, unauthenticated.
    pub fn join(world: &mut World, server: SocketAddr, client_id: u64) -> std::io::Result<()> {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        let transport = NetcodeClientTransport::new(
            now()?,
            ClientAuthentication::Unsecure { client_id, protocol_id: PROTOCOL_ID, server_addr: server, user_data: None },
            socket,
        )
        .map_err(std::io::Error::other)?;
        let client = RenetClient::new(connection(world));
        world.insert_resource(client);
        world.insert_resource(transport);
        Ok(())
    }
}

#[cfg(test)]
mod seating_tests {
    use super::*;
    use ambition_platformer2d_session::participants::SessionParticipants;
    use ambition_platformer2d_shared_tangle::lifecycle::{SessionRoot, SessionScopeId};

    #[test]
    fn a_live_host_does_not_repeat_edges_from_an_earlier_sample_of_the_same_tick() {
        use ambition_characters::control::SeatRawFrames;
        use ambition_platformer2d_core::ControlFrame;
        let mut world = World::new();
        world.init_resource::<Messages<FromClient<GuestInput>>>();
        world.init_resource::<room_rollback::GuestInputs>();
        world.init_resource::<SeatRawFrames>();
        world.insert_resource(ambition_time::SimTick(100));
        let seat = PlayerSlot(1);
        let client = world.spawn(GuestSeat(seat)).id();
        world.write_message(FromClient { client_id: client.into(), message: GuestInput {
            sequence: 1, tick: 100, frame: ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP), ..Default::default() },
        } });
        apply_guest_inputs(&mut world);
        assert!(world.resource::<SeatRawFrames>().get(seat).pressed(ControlButton::JUMP));
        world.resource_mut::<ambition_time::SimTick>().0 = 101;
        world.write_message(FromClient { client_id: client.into(), message: GuestInput {
            sequence: 2, tick: 100, frame: ControlFrame { buttons: ControlButtons::NONE.hold(ControlButton::JUMP), ..Default::default() },
        } });
        apply_guest_inputs(&mut world);
        let frame = world.resource::<SeatRawFrames>().get(seat);
        assert!(frame.held(ControlButton::JUMP));
        assert!(!frame.pressed(ControlButton::JUMP));
        for (sequence, frame) in [
            (3, ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP), ..Default::default() }),
            (4, ControlFrame { buttons: ControlButtons::NONE.release(ControlButton::JUMP), ..Default::default() }),
        ] {
            world.write_message(FromClient { client_id: client.into(), message: GuestInput { sequence, tick: 101, frame } });
        }
        apply_guest_inputs(&mut world);
        let frame = world.resource::<SeatRawFrames>().get(seat);
        assert!(frame.pressed(ControlButton::JUMP) && frame.released(ControlButton::JUMP));
        assert!(!frame.held(ControlButton::JUMP));
    }

    #[test]
    fn guests_respect_local_membership_and_wait_for_a_free_seat() {
        let mut app = App::new();
        app.add_message::<ToClients<SeatAssigned>>().add_systems(Update, seat_connecting_guests);
        let mut members = SessionParticipants::default();
        members.admit(PlayerSlot(0));
        members.admit(PlayerSlot(1));
        let root = app.world_mut().spawn((SessionRoot(SessionScopeId(1)), members)).id();
        let first = app.world_mut().spawn(AuthorizedClient).id();
        let second = app.world_mut().spawn(AuthorizedClient).id();
        app.update();
        let mut seats = [app.world().get::<GuestSeat>(first).unwrap().0, app.world().get::<GuestSeat>(second).unwrap().0];
        seats.sort();
        assert_eq!(seats, [PlayerSlot(2), PlayerSlot(3)]);
        // Fill every seat the guests did not take (none while there are four).
        for seat in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
            let mut members = app.world_mut().get_mut::<SessionParticipants>(root).unwrap();
            if !members.contains(PlayerSlot(seat as u8)) {
                members.admit(PlayerSlot(seat as u8));
            }
        }
        let waiting = app.world_mut().spawn(AuthorizedClient).id();
        app.update();
        assert!(app.world().get::<GuestSeat>(waiting).is_none());
        app.world_mut().get_mut::<SessionParticipants>(root).unwrap().remove(PlayerSlot(1));
        app.update();
        assert_eq!(app.world().get::<GuestSeat>(waiting).unwrap().0, PlayerSlot(1));
    }
}
