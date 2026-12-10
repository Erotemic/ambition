//! A hand's two native operations that make or return an object: drawing one
//! of a body's goods into its empty hand as an object ([`draw_into_hand`]), and
//! letting go of whatever the hand holds ([`HandLetGo::let_go`]). A press, an
//! ability and a scene's direction all ask for them; none of them builds the
//! object, allocates its identity, records its custody or refolds the hand.

use bevy::ecs::system::{SystemParam, SystemState};
use bevy::prelude::*;

use ambition_combat::hand::RepertoireQueryItem;
use ambition_combat::held_items::{HeldItem, HeldSource};
use ambition_platformer2d_core::{self as ae, BodyKinematics};
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, SessionCommands, SpawnSessionScopedExt};
use ambition_platformer2d_shared_tangle::sim_id::{SimId, SimIdCounter};

use crate::{
    equip_held_spec, release_carried_item, spawn_let_go, unequip_held, GroundItem, HandMaterials, HeldMaterialBasis,
    ItemCustody, ItemReleaseWorld, LetGoRefusal, Release, MINTED_ITEM_HALF_EXTENT,
};

/// Why [`draw_into_hand`] made nothing. Nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawRefusal {
    /// The hand already holds something.
    HandFull,
    /// The item has no held form.
    NoHeldForm,
    /// The body has no place, or no identity to mint under.
    NotABody,
    /// No gameplay session owns what is made.
    NoSession,
}

impl DrawRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::HandFull => "the hand is full",
            Self::NoHeldForm => "the item has no held form",
            Self::NotABody => "the body has no place or identity",
            Self::NoSession => "no gameplay session",
        }
    }
}

/// `body` brings one `item` into its empty hand as an object: THE ONE mint of
/// an object straight into a hand. The object takes its identity under the
/// body (`SimId::spawned`, N3.1), the body's session and live room, the
/// canonical minted extent, custody `Held` by the body and the hand's
/// material; the hand holds it and the body's repertoire is refolded for it,
/// all at once. The object never lies in the room, so no place is looked for.
/// The caller has taken the quantity from wherever it kept it.
pub fn draw_into_hand(world: &mut World, body: Entity, item: ambition_items::Item) -> Result<Entity, DrawRefusal> {
    if world.get::<HeldItem>(body).is_some() {
        return Err(DrawRefusal::HandFull);
    }
    let spec = crate::held_spec_for_item(ambition_items::item_catalog(world), item).ok_or(DrawRefusal::NoHeldForm)?;
    let kin = *world.get::<BodyKinematics>(body).ok_or(DrawRefusal::NotABody)?;
    let room = world.get::<InRoomInstance>(body).copied();
    let parent = world.get::<SimId>(body).cloned().ok_or(DrawRefusal::NotABody)?;
    let mut state: SystemState<SessionCommands> = SystemState::new(world);
    let scope = state.get_mut(world).ok().and_then(|commands| commands.spawn_scope()).ok_or(DrawRefusal::NoSession)?;
    let sequence = world.get_mut::<SimIdCounter>(body).ok_or(DrawRefusal::NotABody)?.next();
    let object = {
        let mut commands = state.get_mut(world).map_err(|_| DrawRefusal::NoSession)?;
        let mut object = commands.spawn_room_in_session(
            scope,
            (
                GroundItem::at_rest(spec.clone(), kin.pos, MINTED_ITEM_HALF_EXTENT),
                ItemCustody::Held { holder: body },
                HeldMaterialBasis(kin.material),
                SimId::spawned(&parent, sequence),
                SpawnOrigin::Dynamic { parent, sequence },
                Name::new("Ground item: drawn"),
            ),
        );
        if let Some(room) = room {
            object.insert(room);
        }
        object.id()
    };
    state.apply(world);
    let held = HeldItem::occurrence(spec);
    ambition_combat::hand::refold_in_world_with_held(world, body, Some(&held));
    world.entity_mut(body).insert(held);
    Ok(object)
}

/// Why [`HandLetGo::let_go`] let go of nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetGoFailure {
    /// The hand holds nothing. Nothing changed.
    NothingHeld,
    /// There is no room where the object would go. Nothing changed.
    NoRoom,
    /// No gameplay session owns what would be made. Nothing changed.
    NoSession,
    /// The hand named an object none is in custody of; the hand emptied.
    NothingInCustody,
    /// The hand had no object and made none (a spent stock, a move's prop);
    /// the hand emptied, except for a prop, which is the move's.
    MadeNothing(LetGoRefusal),
}

impl LetGoFailure {
    pub fn code(self) -> &'static str {
        match self {
            // The codes a script's release reads (`ReleaseItemPort`).
            Self::NothingHeld | Self::NothingInCustody => "nothing_held",
            Self::NoRoom => "no_room_to_release",
            Self::NoSession => "item_owner_unavailable",
            Self::MadeNothing(refusal) => refusal.code(),
        }
    }
}

/// What letting go of a hand needs beyond the body: the object in its
/// custody, where an object can be put, and what a hand with no object makes.
#[derive(SystemParam)]
pub struct HandLetGo<'w, 's> {
    /// The object a body is carrying, found by the custody it records.
    pub carried:
        Query<'w, 's, (Entity, &'static GroundItem, &'static BodyKinematics, &'static mut ItemCustody, &'static HeldMaterialBasis)>,
    pub release_world: ItemReleaseWorld<'w, 's>,
    pub materials: HandMaterials<'w, 's>,
}

impl HandLetGo<'_, '_> {
    /// `body` lets go of what its hand holds at `from` with `vel`: THE ONE
    /// let-go of a hand, for a press, an ability and a scene alike. The hand
    /// says what it holds ([`HeldSource`]) and so what letting go makes: an
    /// object is put back in the world (the same entity and `SimId`); a bag's
    /// quantity is spent and becomes an object, and the hand takes the next
    /// on a throw while the bag holds more; the body's own equipment becomes
    /// an object; a move's prop is the move's and is not let go.
    #[allow(clippy::too_many_arguments)]
    pub fn let_go(
        &mut self,
        commands: &mut SessionCommands,
        body: Entity,
        hand: &mut RepertoireQueryItem<'_, '_>,
        kin: &BodyKinematics,
        room: Option<&InRoomInstance>,
        from: ae::Vec2,
        vel: ae::Vec2,
        release: Release,
    ) -> Result<(), LetGoFailure> {
        let Some(held) = hand.held.cloned() else { return Err(LetGoFailure::NothingHeld) };
        match held.source {
            HeldSource::Prop => Err(LetGoFailure::MadeNothing(LetGoRefusal::NothingToMake)),
            // RETURN THE OBJECT, do not manufacture a replacement.
            HeldSource::Occurrence => {
                match release_carried_item(commands, body, hand, &mut self.carried, kin, &self.release_world, from, vel, release) {
                    Ok(true) => Ok(()),
                    Ok(false) => {
                        // The hand names an object none is in custody of:
                        // nothing is made, and the hand empties.
                        unequip_held(commands, body, hand);
                        Err(LetGoFailure::NothingInCustody)
                    }
                    Err(_) => Err(LetGoFailure::NoRoom),
                }
            }
            HeldSource::Stored | HeldSource::Own => {
                let scope = commands.spawn_scope().ok_or(LetGoFailure::NoSession)?;
                let stored = BodyKinematics { canonical_size: MINTED_ITEM_HALF_EXTENT * 2.0, ..Default::default() };
                let prepared = self
                    .release_world
                    .prepare_release(body, None, kin, &stored, HeldMaterialBasis::default(), from, vel)
                    .map_err(|_| LetGoFailure::NoRoom)?;
                let settled = self.materials.settle(body, &held, room, release);
                unequip_held(commands, body, hand);
                let settled = settled.map_err(LetGoFailure::MadeNothing)?;
                if settled.rearm {
                    equip_held_spec(commands, body, hand, HeldItem::stored(held.spec.clone()));
                }
                spawn_let_go(commands, scope, held.spec, prepared, release, settled.minted, room.copied());
                Ok(())
            }
        }
    }
}
