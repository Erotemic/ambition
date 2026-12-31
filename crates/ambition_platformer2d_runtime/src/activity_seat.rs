//! The claim of one body on one seat of one activity: a card table, a stage,
//! an open panel.
//!
//! The body that holds a claim stays in the world. Its player's input goes to
//! the activity, and to nothing else, while the claim holds. The claim ends
//! when the body gets up, when a hit moves it, and when it leaves the place,
//! the room or the game. The activity's owner reads the claims; when a body
//! it seated has none, that body is gone from the table.

use ambition_characters::actor::{BodyCombat, BodyHealth};
use ambition_characters::control::{DrivingParticipant, PlayerSlot, SlotControls};
use ambition_combat::death_rules::OutOfPlay;
use ambition_platformer2d_core::{ActivityPress, BodyKinematics};
use ambition_input::participant::{context_priority, ContextClaim, InputContextId};
use ambition_input::{InputParticipant, ParticipantContexts};
use ambition_authored_logic::{AuthoredArg, CommandContext};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms, RoomInstanceRoot, WorldCommitAuthority};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// How far a body may stand from where it took its seat and still hold it: a
/// push from a neighbour, not a walk.
const REACH: f32 = 48.0;

/// The input context of a seated player. Below the pause menu (a seated
/// player pauses as anywhere else), cutscenes and conversations (a story can
/// speak at the table); above gameplay.
pub const ACTIVITY_CONTEXT: InputContextId = InputContextId("activity");
pub const ACTIVITY_PRIORITY: i32 = context_priority::DIALOGUE - 10;

/// The order of a tick: claims that ended go first, then each activity plays.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActivitySeatSet {
    EndClaims,
    Play,
}

/// This body holds seat `seat` of `activity`.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct AtActivity {
    /// The activity by its owner's name for it (`poker.wet_whistle`).
    pub activity: String,
    pub seat: u8,
    room: Option<LiveRoomInstance>,
    /// Where the body took the seat.
    spot: Vec2,
}

impl AtActivity {
    /// The claim of a body at `spot` in `room`.
    pub fn here(activity: String, seat: u8, room: Option<LiveRoomInstance>, spot: Vec2) -> Self {
        Self { activity, seat, room, spot }
    }

    /// The live room of the activity.
    pub fn room(&self) -> Option<LiveRoomInstance> {
        self.room
    }

    pub fn probe(&self) -> u64 {
        ambition_platformer2d_core::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

/// Whether another App plays the tables: this one is a guest of a hosted
/// world, and shows what the host sends.
pub fn decided_elsewhere(authority: Option<Res<WorldCommitAuthority>>) -> bool {
    authority.is_some_and(|authority| *authority == WorldCommitAuthority::Remote)
}

/// [`decided_elsewhere`], for a command. The host runs the same command.
pub fn is_decided_elsewhere(world: &World) -> bool {
    world.get_resource::<WorldCommitAuthority>() == Some(&WorldCommitAuthority::Remote)
}

/// The root of the live room that `body` is in, which has the room's games.
pub fn root_of(world: &mut World, body: Entity) -> Option<Entity> {
    let mut state = bevy::ecs::system::SystemState::<(LiveRooms, Query<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>)>::new(world);
    let (rooms, roots) = state.get(world).ok()?;
    let room = rooms.of(body)?;
    roots.iter().find(|(_, live)| **live == room).map(|(root, _)| root)
}

/// The games `T` of the room that `body` is in.
pub fn games_beside<T: Component>(world: &World, body: Entity) -> Option<&T> {
    let room = world.get::<InRoomInstance>(body).map(|room| room.0);
    let mut roots = world.try_query_filtered::<(&LiveRoomInstance, &T), With<RoomInstanceRoot>>()?;
    let mut found = roots.iter(world).filter(|(live, _)| room.is_none_or(|room| **live == room));
    let (_, games) = found.next()?;
    // A body with no room of its own is in the one live room.
    found.next().is_none().then_some(games)
}

/// The games `T` of every live room.
pub fn games_everywhere<T: Component>(world: &World) -> Vec<&T> {
    let roots = world.try_query_filtered::<&T, With<RoomInstanceRoot>>();
    roots.map_or_else(Vec::new, |mut roots| roots.iter(world).collect())
}

/// Whether an authored argument names the body `id`, of the character `form`.
pub fn names(who: &AuthoredArg, id: &SimId, form: Option<&str>) -> bool {
    match who {
        AuthoredArg::Name(character) => form == Some(character.as_str()),
        // A conversation in a live room names the body and its room.
        who => who.as_reference() == Some(id),
    }
}

/// The body an authored argument names, if a player drives it now.
///
/// `@initiator` in a conversation is the body that opened it. A name is a
/// character id; two driven bodies of one character are not one body, so
/// that name is refused.
pub fn driven_body(world: &mut World, who: &AuthoredArg, context: &CommandContext) -> Result<Entity, String> {
    let mut state = bevy::ecs::system::SystemState::<(
        LiveRooms,
        Query<(Entity, &SimId, Option<&ambition_characters::actor::CharacterForm>), With<DrivingParticipant>>,
    )>::new(world);
    let Ok((rooms, bodies)) = state.get(world) else {
        return Err("no body is in the world".into());
    };
    let here = |body: Entity| context.room.is_none() || rooms.of(body) == context.room;
    let mut found = bodies.iter().filter(|(body, id, form)| here(*body) && names(who, id, form.map(|form| form.id()))).map(|(body, ..)| body);
    match (found.next(), found.next()) {
        (Some(body), None) => Ok(body),
        (None, _) => Err(format!("{who:?} is no body that a player drives here")),
        (Some(_), Some(_)) => Err(format!("{who:?} names more than one body")),
    }
}

/// Give `body` the seat, or say why not. A body that a hit is moving takes
/// none: the claim would end on this tick.
pub fn take_seat(world: &mut World, body: Entity, activity: &str, seat: u8) -> Result<(), &'static str> {
    if world.get::<AtActivity>(body).is_some() {
        return Err("the body has a seat already");
    }
    if world.get::<BodyCombat>(body).is_some_and(BodyCombat::is_knocked) {
        return Err("a hit is moving the body");
    }
    let spot = world.get::<BodyKinematics>(body).map(|kin| kin.pos).ok_or("the body has no place in the world")?;
    let mut state = bevy::ecs::system::SystemState::<LiveRooms>::new(world);
    let room = state.get(world).ok().and_then(|rooms| rooms.of(body));
    world.entity_mut(body).insert(AtActivity { activity: activity.to_owned(), seat, room, spot });
    Ok(())
}

/// Get every other body up from the activity that `body` sat down to: its new
/// game takes the place of a finished one that they still look at.
pub fn release_the_others(world: &mut World, body: Entity) {
    let Some(own) = world.get::<AtActivity>(body).cloned() else { return };
    let others: Vec<Entity> = world
        .query::<(Entity, &AtActivity)>()
        .iter(world)
        .filter(|(other, claim)| *other != body && claim.activity == own.activity && claim.room == own.room)
        .map(|(other, _)| other)
        .collect();
    for other in others {
        world.entity_mut(other).remove::<AtActivity>();
    }
}

/// End each claim whose body cannot keep it.
#[allow(clippy::type_complexity)]
pub fn end_disturbed_claims(
    mut commands: Commands,
    rooms: LiveRooms,
    seated: Query<(
        Entity,
        &AtActivity,
        Option<&BodyKinematics>,
        Option<&BodyHealth>,
        Option<&BodyCombat>,
        Has<DrivingParticipant>,
        Has<OutOfPlay>,
    )>,
) {
    for (body, claim, kin, health, combat, driven, out) in &seated {
        let keeps = driven
            && !out
            && health.is_none_or(|health| health.alive())
            // The rule that a conversation has: a hit that moves the body
            // ends it, and a poison tick does not.
            && !combat.is_some_and(BodyCombat::is_knocked)
            && rooms.of(body) == claim.room
            && kin.is_some_and(|kin| kin.pos.distance(claim.spot) <= REACH);
        if !keeps {
            commands.entity(body).remove::<AtActivity>();
        }
    }
}

/// Who sits where, and what each player asks this tick.
#[derive(SystemParam)]
pub struct Seated<'w, 's> {
    seated: Query<'w, 's, (Entity, &'static AtActivity, &'static DrivingParticipant)>,
    controls: Res<'w, SlotControls>,
}

impl Seated<'_, '_> {
    /// The body in this seat of `room`, and its press.
    pub fn at(&self, room: LiveRoomInstance, activity: &str, seat: u8) -> Option<(Entity, ActivityPress)> {
        self.seated
            .iter()
            .find(|(_, claim, _)| claim.seat == seat && claim.activity == activity && claim.room == Some(room))
            .map(|(body, _, driver)| (body, self.controls.get(driver.0).activity))
    }
}

/// On a guest of a hosted world: its player's devices are those of the local
/// player `devices`, and its body is that of `seat` on the host.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuestPlayer {
    pub devices: PlayerSlot,
    pub seat: PlayerSlot,
}

/// The seat that a player holds.
pub fn seat_of(slot: PlayerSlot, seated: &Query<(&AtActivity, &DrivingParticipant)>) -> Option<AtActivity> {
    seated.iter().find(|(_, driver)| driver.0 == slot).map(|(claim, _)| claim.clone())
}

pub fn someone_is_or_was_seated(seated: Query<(), With<AtActivity>>, mut was: Local<bool>) -> bool {
    let now = !seated.is_empty();
    std::mem::replace(&mut *was, now) || now
}

/// The input of a seated player goes to the activity, and that of no other
/// player. (host)
pub fn claim_input(
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    guest: Option<Res<GuestPlayer>>,
    mut participants: Query<(&InputParticipant, &mut ParticipantContexts)>,
) {
    for (participant, mut contexts) in &mut participants {
        let slot = PlayerSlot(participant.id.slot());
        let seat = guest.as_ref().map_or(Some(slot), |guest| (guest.devices == slot).then_some(guest.seat));
        let holds = seat.is_some_and(|seat| seat_of(seat, &seated).is_some());
        // Touch the component only when the claim moves.
        if contexts.is_declared(ACTIVITY_CONTEXT) != holds {
            contexts.sync(ContextClaim::capturing(ACTIVITY_CONTEXT, ACTIVITY_PRIORITY), holds);
        }
    }
}

pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    registrar.rollback_component_clone_probed::<AtActivity>("ambition_platformer2d_runtime", "activity.seat", AtActivity::probe);
}

pub(crate) struct ActivitySeatsPlugin;

impl Plugin for ActivitySeatsPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, Platformer2dSimulationPhase, SimScheduleExt as _};
        app.init_resource::<ambition_characters::control::SeatActivityPresses>();
        let sim = app.sim_schedule();
        app.configure_sets(
            sim,
            // After combat, so a hit of this tick ends the claim in this tick.
            (ActivitySeatSet::EndClaims, ActivitySeatSet::Play)
                .chain()
                .in_set(GameplayGated)
                .in_set(Platformer2dSimulationPhase::FeatureInteraction)
                // A guest of a hosted world gets the activities from its host.
                .run_if(not(decided_elsewhere)),
        );
        app.add_systems(sim, end_disturbed_claims.run_if(any_with_component::<AtActivity>).in_set(ActivitySeatSet::EndClaims));
        app.add_systems(Update, claim_input.run_if(someone_is_or_was_seated).in_set(ambition_input::InputSet::ResolveContext));
    }
}
