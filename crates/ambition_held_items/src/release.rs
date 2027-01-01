//! Physical item release from custody into an admitted world chart.

use super::*;
use ae::snapshot::SnapshotState;

/// The holder's material when this item entered custody.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldMaterialBasis(pub ae::frame::BodyMaterial);

impl HeldMaterialBasis {
    /// The material of an item in the hand now: its own material when it was
    /// taken (`stored`), carried as its holder's material (`holder`, now) has
    /// changed since. A javelin a small hand took stays small to it, and
    /// grows with that hand through a pair. The one answer for what the hand
    /// draws and what a release puts down.
    pub fn present(self, stored: ae::frame::BodyMaterial, holder: ae::frame::BodyMaterial)
        -> Result<ae::frame::BodyMaterial, ae::frame::NumericFault> {
        let delta = self.0.at(Vec2::ZERO)?.inverse()?.then(holder.at(Vec2::ZERO)?)?;
        stored.carried(delta)
    }
}

impl SnapshotState for HeldMaterialBasis {
    fn encode(&self, out: &mut Vec<u8>) { self.0.encode(out); }
    fn decode(reader: &mut ae::snapshot::Reader<'_>) -> Option<Self> {
        Some(Self(ae::frame::BodyMaterial::decode(reader)?))
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ItemReleaseWorld<'w, 's> {
    places: Query<'w, 's, &'static ambition_platformer2d_world::cabins::InCabin>,
    pub(super) rooms: LiveRooms<'w, 's>,
    geometry: Option<Res<'w, ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    pub(super) support: ambition_platformer2d_shared_tangle::frame_env::SupportMotion<'w, 's>,
}

impl ItemReleaseWorld<'_, '_> {
    /// `vel` is relative to what the holder stands on or jumped from: an item
    /// dropped in a train stays in it.
    pub fn prepare_release(&self, holder: Entity, item: Option<Entity>, kin: &BodyKinematics, stored: &BodyKinematics,
        basis: HeldMaterialBasis, pos: Vec2, vel: Vec2,
    ) -> Result<PreparedItemRelease, ae::frame::thread::Refusal> {
        use ae::frame::thread::{Refusal, RefusalReason};
        let numeric = |fault| Refusal { path: Vec::new(), link: None, reason: RefusalReason::Numeric(fault) };
        let vel = vel + self.support.of(holder);
        let desired = BodyKinematics { pos, vel, material: basis.present(stored.material, kin.material).map_err(numeric)?, ..*stored };
        let room = self.rooms.of(holder);
        let admission = self.geometry.as_deref().and_then(|geometry| geometry.motion_for(holder, room)
            .map(|admission| ae::frame::thread::MotionAdmission { budget: geometry.budget_for(item, room), ..admission }));
        let mut result = desired;
        ae::movement::prepare_body_materialization(desired, kin.pos, admission, [])?.commit(&mut result, None);
        Ok(PreparedItemRelease { body: result, place: self.places.get(holder).ok().cloned() })
    }

    /// Admit an orphan at rest where its stored body names (REL4): the holder
    /// is gone, so the item's own room and its own place are the context.
    /// The geometry is the current one, never a release prepared earlier.
    pub fn prepare_orphan_release(&self, item: Entity, stored: &BodyKinematics)
        -> Result<PreparedItemRelease, ae::frame::thread::Refusal> {
        let desired = BodyKinematics { vel: Vec2::ZERO, ..*stored };
        let room = self.rooms.of(item);
        let admission = self.geometry.as_deref().and_then(|geometry| geometry.motion_for(item, room));
        let mut result = desired;
        ae::movement::prepare_body_materialization(desired, desired.pos, admission, [])?.commit(&mut result, None);
        Ok(PreparedItemRelease { body: result, place: self.places.get(item).ok().cloned() })
    }
}


/// Put an object a body holds down at `pos`, at rest: the hand let go of it
/// without throwing it (a stow, a swap, or the body leaving the session).
///
/// The same entity and `SimId` go back to the world, so nothing is minted and
/// nothing is lost.
pub fn put_down(
    commands: &mut Commands,
    item: Entity,
    body: &BodyKinematics,
    custody: &mut ItemCustody,
    basis: HeldMaterialBasis,
    holder_kin: &BodyKinematics,
    world: &ItemReleaseWorld,
    pos: Vec2,
) -> Result<(), ae::frame::thread::Refusal> {
    let ItemCustody::Held { holder } = *custody else { return Ok(()); };
    let body = world.prepare_release(holder, Some(item), holder_kin, body, basis, pos, Vec2::ZERO)?;
    body.put_down(commands, item, custody);
    Ok(())
}

/// An admitted world pose for an item that leaves custody.
#[must_use]
pub struct PreparedItemRelease {
    pub(super) place: Option<ambition_platformer2d_world::cabins::InCabin>,
    pub(super) body: BodyKinematics,
}

impl PreparedItemRelease {
    /// [`Self::put_down`], applied to the world at once: a staged effect of an
    /// accepted participant leave.
    pub fn put_down_in(self, world: &mut bevy::prelude::World, item: Entity) {
        let Ok(mut entity) = world.get_entity_mut(item) else { return; };
        if let Some(place) = self.place { entity.insert(place); }
        else { entity.remove::<ambition_platformer2d_world::cabins::InCabin>(); }
        entity.insert((self.body, ae::SweepSample::at_tick_end(self.body, Vec2::ZERO), HeldMaterialBasis::default()));
        if let Some(mut custody) = entity.get_mut::<ItemCustody>() {
            *custody = ItemCustody::InWorld;
        }
        entity.remove::<(ReleasedAs, SettledItem, crate::HangingItem)>();
    }

    /// Commit while the holder and release context remain unchanged.
    pub fn put_down(self, commands: &mut Commands, item: Entity, custody: &mut ItemCustody) {
        if let Some(place) = self.place { commands.entity(item).insert(place); }
        else { commands.entity(item).remove::<ambition_platformer2d_world::cabins::InCabin>(); }
        commands.entity(item).insert((self.body, ae::SweepSample::at_tick_end(self.body, Vec2::ZERO), HeldMaterialBasis::default()));
        *custody = ItemCustody::InWorld;
        // Not a `Release`: it stamps no `ReleasedAs`, so a bomb that leaves a
        // hand this way does not arm.
        commands.entity(item).remove::<ReleasedAs>();
        // Let go at whatever height that body is at: the object is back under
        // gravity until it lands on something. An apple picked off its tree
        // does not hang again.
        commands.entity(item).remove::<(SettledItem, crate::HangingItem)>();
    }
}


/// A body lets go of what it holds: the ONE `Held -> InWorld` of an object
/// that has an entity, for a press and for a body no press drives alike (a
/// bird that lets a coconut go). The hand empties; the object the body took
/// custody of is put at `pos` with `vel`, in the world again, and says how it
/// was released.
///
/// `Ok(false)` means the hand holds a quantity without a world object. The
/// caller must admit its materialization before it empties that hand.
/// A refusal changes neither the hand nor the stored item.
pub fn release_carried_item(
    commands: &mut Commands,
    body: Entity,
    repertoire: &mut RepertoireQueryItem<'_, '_>,
    carried: &mut Query<(Entity, &GroundItem, &BodyKinematics, &mut ItemCustody, &HeldMaterialBasis)>,
    holder_kin: &BodyKinematics,
    world: &ItemReleaseWorld,
    pos: Vec2,
    vel: Vec2,
    release: Release,
) -> Result<bool, ae::frame::thread::Refusal> {
    let Some((entity, _, item_body, mut custody, basis)) = carried.iter_mut().find(|(_, _, _, custody, _)| custody.held_by(body)) else {
        return Ok(false);
    };
    let released = world.prepare_release(body, Some(entity), holder_kin, item_body, *basis, pos, vel)?;
    unequip_held(commands, body, repertoire);
    released.put_down(commands, entity, &mut custody);
    // The release SAYS what it was. Every fuse downstream reads this
    // rather than re-deriving intent from the launch vector.
    commands.entity(entity).insert(ReleasedAs(release));
    // ⭐ A DROP IS THE CASE THAT NEEDS THIS, not the throw. `Release::Drop`
    // launches at ZERO velocity, so an object that kept the settled marker
    // it wore when it was picked up would hang at head height forever.
    commands.entity(entity).remove::<SettledItem>();
    Ok(true)
}


/// The leave step of a participant (`lifecycle::ParticipantLeavePrepare`):
/// every object a leaving body holds is put down where that body stands, and a
/// body that helped carry another's load stops helping (the holder keeps the
/// load). An object with nowhere to go refuses the whole leave, so a refused
/// leave puts nothing down.
pub fn release_what_leaving_bodies_hold(
    mut leaving: ResMut<ambition_platformer2d_shared_tangle::lifecycle::LeavingBodies>,
    holders: Query<&BodyKinematics>,
    items: Query<(Entity, &BodyKinematics, &ItemCustody, &HeldMaterialBasis), (With<GroundItem>, Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>)>,
    supported: Query<(Entity, &SupportedCarry)>,
    release_world: ItemReleaseWorld,
) {
    let bodies = leaving.bodies().to_vec();
    let mut releases = Vec::new();
    for &body in &bodies {
        let Ok(holder) = holders.get(body) else { continue; };
        for (item, kin, custody, basis) in &items {
            if !custody.held_by(body) { continue; }
            match release_world.prepare_release(body, Some(item), holder, kin, *basis, holder.pos, Vec2::ZERO) {
                Ok(prepared) => releases.push((item, prepared)),
                Err(refusal) => {
                    leaving.refuse(format!("an object a leaving body holds has nowhere to go: {refusal:?}"));
                    return;
                }
            }
        }
    }
    let helpers: Vec<Entity> = supported.iter()
        .filter(|(_, carry)| bodies.contains(&carry.supporter))
        .map(|(holder, _)| holder)
        .collect();
    leaving.stage(move |world| {
        for (item, prepared) in releases {
            prepared.put_down_in(world, item);
        }
        for holder in helpers {
            if let Ok(mut entity) = world.get_entity_mut(holder) {
                entity.remove::<SupportedCarry>();
            }
        }
    });
}
