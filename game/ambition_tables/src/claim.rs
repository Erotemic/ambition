//! The claim of one body on one seat of one activity.
//!
//! The body that holds a claim stays in the world. Its player's input goes to
//! the activity, and to nothing else, while the claim holds. The claim ends
//! when the body gets up, when a hit moves it, and when it leaves the place,
//! the room or the game. The activity's owner reads the claims; when a body
//! it seated has none, that body is gone from the table.

use ambition_platformer2d::characters::actor::{BodyCombat, BodyHealth};
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot, SlotControls};
use ambition_platformer2d::combat::death_rules::OutOfPlay;
use ambition_platformer2d::engine_core::{ActivityPress, BodyKinematics};
use ambition_platformer2d::input::participant::{context_priority, ContextClaim, InputContextId};
use ambition_platformer2d::input::{InputParticipant, ParticipantContexts};
use ambition_platformer2d::platformer::authored_logic::{AuthoredArg, CommandContext};
use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d::platformer::sim_id::SimId;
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
    pub(crate) fn here(activity: String, seat: u8, room: Option<LiveRoomInstance>, spot: Vec2) -> Self {
        Self { activity, seat, room, spot }
    }

    pub(crate) fn probe(&self) -> u64 {
        ambition_platformer2d::engine_core::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

/// Whether an authored argument names the body `id`, of the character `form`.
pub(crate) fn names(who: &AuthoredArg, id: &SimId, form: Option<&str>) -> bool {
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
        Query<(Entity, &SimId, Option<&ambition_platformer2d::characters::actor::CharacterForm>), With<DrivingParticipant>>,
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

/// End each claim whose body cannot keep it.
#[allow(clippy::type_complexity)]
pub(crate) fn end_disturbed_claims(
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
    /// The body in this seat and its press.
    pub fn at(&self, activity: &str, seat: u8) -> Option<(Entity, ActivityPress)> {
        self.seated
            .iter()
            .find(|(_, claim, _)| claim.activity == activity && claim.seat == seat)
            .map(|(body, _, driver)| (body, self.controls.get(driver.0).activity))
    }
}

/// The players whose view this machine draws: all of them, unless a peer
/// session gives some of them to another machine.
pub fn local_slots(owners: Option<&ambition_platformer2d::rollback::LocalPlayers>) -> impl Iterator<Item = PlayerSlot> + '_ {
    (0..SlotControls::MAX_SLOTS as u8).filter(move |slot| owners.is_none_or(|local| local.0.contains(&usize::from(*slot)))).map(PlayerSlot)
}

/// The seat that a player holds.
pub fn seat_of(slot: PlayerSlot, seated: &Query<(&AtActivity, &DrivingParticipant)>) -> Option<AtActivity> {
    seated.iter().find(|(_, driver)| driver.0 == slot).map(|(claim, _)| claim.clone())
}

pub(crate) fn someone_is_or_was_seated(seated: Query<(), With<AtActivity>>, mut was: Local<bool>) -> bool {
    let now = !seated.is_empty();
    std::mem::replace(&mut *was, now) || now
}

/// The input of a seated player goes to the activity, and that of no other
/// player. (host)
pub(crate) fn claim_input(
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    mut participants: Query<(&InputParticipant, &mut ParticipantContexts)>,
) {
    for (participant, mut contexts) in &mut participants {
        let holds = seat_of(PlayerSlot(participant.id.slot()), &seated).is_some();
        // Touch the component only when the claim moves.
        if contexts.is_declared(ACTIVITY_CONTEXT) != holds {
            contexts.sync(ContextClaim::capturing(ACTIVITY_CONTEXT, ACTIVITY_PRIORITY), holds);
        }
    }
}
