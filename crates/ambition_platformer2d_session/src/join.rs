//! Start admits an unjoined participant and constructs its home body.
//!
//! Membership belongs to the session. Device changes, death and possession
//! do not admit a participant again. The join runs in simulation so rollback
//! restores both membership and body construction on the same frame.

use bevy::prelude::*;

use ambition_characters::control::{PlayerSlot, SlotControls};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::collision::CollisionWorld;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, LiveRoomOf, SessionCommands, SessionRoot, SessionScopedEntity,
};
use ambition_platformer2d_shared_tangle::markers::PrimaryPlayer;

use ambition_platformer2d_actor::avatar::{HomeBodyAbilities};
use crate::initial_body::{HomeBodyResources, InitialBodyPolicy, StartingCharacter};
use crate::setup::{spawn_home_body, HomeBody};

/// The provider can assign a different character to each additional seat.
#[derive(Resource, Clone, Default)]
pub struct JoiningCharacters(pub Vec<String>);

impl JoiningCharacters {
    pub fn available_for(&self, seat: PlayerSlot, occupied: impl Fn(&str) -> bool) -> Option<&str> {
        std::iter::once(self.for_seat(seat)?).chain(self.0.iter().map(String::as_str))
            .find(|id| !occupied(id))
    }

    pub fn for_seat(&self, seat: PlayerSlot) -> Option<&str> {
        self.0.get(usize::from(seat.0).checked_sub(1)?).map(String::as_str)
    }
}

/// Build a home body when an unjoined participant presses Start.
///
/// Only a session that builds a home body for its primary seat seats a second
/// one: a match owns its whole cast (`InitialBodyPolicy`). The primary must be
/// in play, because the new body enters its live room.
#[allow(clippy::too_many_arguments)]
pub fn seat_a_joining_participant(sprite_content: Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: SessionCommands,
    controls: Res<SlotControls>,
    roster: Option<Res<JoiningCharacters>>,
    active: Option<Res<ActiveSessionScope>>,
    tuning: Res<ae::ActiveMovementTuning>,
    cast: Option<Res<ambition_characters::session_cast::ActiveSessionCast>>,
    roots: Query<(&SessionRoot, &InitialBodyPolicy, &HomeBodyResources, &HomeBodyAbilities, &crate::participants::SessionParticipants)>,
    rooms: LiveRoomOf<ae::RoomGeometry>,
    collision: CollisionWorld,
    primary: Query<
        (Entity, &ae::BodyKinematics, &ambition_characters::actor::CharacterForm, Option<&InRoomInstance>, Option<&ae::SweepSample>),
        (With<PrimaryPlayer>, Without<ambition_combat::death_rules::OutOfPlay>),
    >,
    bodies: Query<(
        &ae::BodyKinematics,
        Option<&ae::SweepSample>,
        Option<&InRoomInstance>,
        Option<&SessionScopedEntity>,
        Option<&ae::DepthPlane>,
    )>,
) {
    if !(1..SlotControls::MAX_SLOTS).any(|index| controls.get(PlayerSlot(index as u8)).start_pressed) {
        return;
    }
    let Some(session) = active.as_deref().and_then(ActiveSessionScope::current) else {
        return;
    };
    let Some((_, policy, resources, abilities, members)) = roots.iter().find(|(root, ..)| root.0 == session) else {
        return;
    };
    let joining: Vec<PlayerSlot> = (1..SlotControls::MAX_SLOTS)
        .map(|index| PlayerSlot(index as u8))
        .filter(|seat| controls.get(*seat).start_pressed && !members.contains(*seat))
        .collect();
    if joining.is_empty() { return; }
    if !matches!(policy, InitialBodyPolicy::SpawnCharacter(_)) {
        return;
    }
    let Ok((primary, kin, worn, room, sample)) = primary.single() else {
        return;
    };
    let Some(world) = rooms.of(primary) else {
        return;
    };
    let Some(scope) = commands.spawn_scope() else {
        return;
    };
    let scope = scope.in_room(room.map(|room| room.0));
    let Some(walls) = collision.room(room).and_then(|room| room.solids()) else {
        return;
    };
    let reference = kin.aabb();
    let frame = ae::AccelerationFrame::new(sample.map_or(ae::DEFAULT_GRAVITY_DIR, |sample| sample.down));
    let mut occupied: Vec<_> = bodies.iter()
        .filter(|(_, _, body_room, owner, depth)| {
            body_room.copied() == room.copied()
                && owner.is_none_or(|owner| owner.0 == session)
                && depth.is_none_or(|depth| depth.is_playable())
        })
        .map(|(kin, _, ..)| kin.aabb())
        .collect();
    let mut reserved = Vec::new();
    for seat in joining {
        let id = roster.as_ref().and_then(|roles| {
            roles.available_for(seat, |id| members.has_home(id) || reserved.contains(&id))
        }).unwrap_or_else(|| worn.id());
        let character = StartingCharacter::new(id);
        let mut body = HomeBody {
            seat,
            at: kin.pos,
            world,
            tuning: &tuning,
            character: &character,
            default_character_id: id,
            prepared_characters: cast.as_deref().and_then(|cast| cast.cast()),
            resources,
            abilities,
        };
        let shape = body.placement_shape(&sprite_content);
        let Some(at) = ambition_platformer2d_world::rooms::spawn_near_body(
            &walls, reference, frame, shape, &occupied,
        ) else {
            info!(target: "ambition_platformer2d::session", "seat {} could not join: no clear position near the primary body", seat.0);
            continue;
        };
        body.at = at;
        let body = spawn_home_body(&sprite_content, &mut commands, scope, body, ());
        reserved.push(id);
        crate::participants::admit_with_home(&mut commands, scope, seat, Some(character.character_id));
        occupied.push(ae::Aabb::new(at, shape.body_half));
        info!(target: "ambition_platformer2d::session", "seat {} joined as {body:?}", seat.0);
    }
}

/// A joined player selects a home character from the provider's list.
#[derive(Message, Clone, Copy, Debug)]
pub struct ChooseHome {
    pub seat: PlayerSlot,
    pub index: u8,
}

pub fn change_home_at_safety(
    mut commands: Commands,
    mut choices: ae::replay_messages::ReplayMessageReader<ChooseHome>,
    roles: Option<Res<JoiningCharacters>>,
    cast: ambition_characters::prepared::SessionCast,
    mut roots: Query<&mut ambition_characters::control::SessionParticipants>,
    mut bodies: Query<(
        Entity, &ambition_characters::control::DrivingParticipant, &ae::BodyKinematics,
        &ae::BodyGroundState, &ambition_platformer2d_shared_tangle::safe_position::PlayerSafetyState,
        &mut ambition_characters::actor::CharacterForm, Option<&ambition_characters::actor::WornSkin>,
    ), With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>>,
) {
    let (Some(roles), Ok(mut members)) = (roles, roots.single_mut()) else { return };
    for request in choices.read() {
        if roles.0.get(usize::from(request.index)).is_some() {
            members.request_home(request.seat, request.index);
        }
    }
    for n in 1..SlotControls::MAX_SLOTS {
        let seat = PlayerSlot(n as u8);
        let Some(index) = members.pending_home(seat) else { continue };
        let Some(id) = roles.0.get(usize::from(index)).filter(|id| !members.has_home(id)) else {
            members.finish_choice(seat, None);
            continue;
        };
        let Some((entity, _, kin, ground, safe, mut form, skin)) = bodies.iter_mut().find(
            |(_, driver, ..)| driver.0 == seat
        ) else { continue };
        if !ground.on_ground || kin.pos != safe.last_safe_pos || Some(form.id()) != members.home(seat) {
            continue;
        }
        if ambition_combat::wear::wear_look_in_stride(
            &mut commands, entity, &id.as_str().into(), cast.get(), &mut form, skin,
        ).is_ok() {
            members.finish_choice(seat, Some(id));
        }
    }
}
