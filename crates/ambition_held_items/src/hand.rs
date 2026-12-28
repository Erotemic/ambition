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
    let spec = crate::held_spec_for_item(ambition_items::item_catalog(world), ambition_characters::held_items::held_items(world), item).ok_or(DrawRefusal::NoHeldForm)?;
    let kin = *world.get::<BodyKinematics>(body).ok_or(DrawRefusal::NotABody)?;
    let room = world.get::<InRoomInstance>(body).copied();
    let parent = world.get::<SimId>(body).cloned().ok_or(DrawRefusal::NotABody)?;
    let mut state: SystemState<SessionCommands> = SystemState::new(world);
    let scope = state.get_mut(world).ok().and_then(|commands| commands.spawn_scope()).ok_or(DrawRefusal::NoSession)?;
    let sequence = world.get_mut::<SimIdCounter>(body).ok_or(DrawRefusal::NotABody)?.next();
    let object = {
        let mut commands = state.get_mut(world).map_err(|_| DrawRefusal::NoSession)?;
        let object = commands.spawn_room_in_session(
            scope.in_room(room.map(|room| room.0)),
            (
                GroundItem::at_rest(spec.clone(), kin.pos, MINTED_ITEM_HALF_EXTENT),
                ItemCustody::Held { holder: body },
                HeldMaterialBasis(kin.material),
                SimId::spawned(&parent, sequence),
                SpawnOrigin::Dynamic { parent, sequence },
                Name::new("Ground item: drawn"),
            ),
        );
        object.id()
    };
    state.apply(world);
    let held = HeldItem::occurrence(spec);
    ambition_combat::hand::refold_in_world_with_held(world, body, Some(&held));
    world.entity_mut(body).insert(held);
    Ok(object)
}

/// The object in `body`'s custody, if one is.
pub fn held_object(world: &World, body: Entity) -> Option<Entity> {
    let mut items = world.try_query::<(Entity, &ItemCustody)>()?;
    items.iter(world).find(|(_, custody)| custody.held_by(body)).map(|(entity, _)| entity)
}

/// Why [`prepare_stow`] or [`hand_over`] changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandTransferRefusal {
    /// The hand holds nothing.
    HoldsNothing,
    /// The hand holds no object of its own (a granted or brandished form).
    NotAnObject,
    /// The hand names an object that no custody record gives it.
    NoObjectInCustody,
    /// The held form is no item of the catalog, so goods have no place for it.
    NotACatalogItem,
    /// The goods have no room for another.
    NoRoom,
    /// The recipient's hand is not empty.
    RecipientHandFull,
}

impl HandTransferRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::HoldsNothing => "holds nothing",
            Self::NotAnObject => "holds no object of its own",
            Self::NoObjectInCustody => "has no object in its custody",
            Self::NotACatalogItem => "holds something that is no item of the catalog, so it has no place in goods",
            Self::NoRoom => "has no room for it",
            Self::RecipientHandFull => "the recipient's hand is not empty",
        }
    }
}

/// The object a body's hand holds, checked to be its own and in its custody.
fn own_object(world: &World, body: Entity) -> Result<(HeldItem, Entity), HandTransferRefusal> {
    let held = world.get::<HeldItem>(body).cloned().ok_or(HandTransferRefusal::HoldsNothing)?;
    if held.source != HeldSource::Occurrence {
        return Err(HandTransferRefusal::NotAnObject);
    }
    let object = held_object(world, body).ok_or(HandTransferRefusal::NoObjectInCustody)?;
    Ok((held, object))
}

/// A stow [`prepare_stow`] admitted; [`Self::commit`] does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparedStow {
    pub body: Entity,
    pub object: Entity,
    pub item: ambition_items::Item,
}

/// Admit putting the object in `body`'s hand away into its goods: the inverse
/// of [`draw_into_hand`]. Nothing changes until [`PreparedStow::commit`], so a
/// caller can admit several bodies before changing any.
pub fn prepare_stow(world: &World, body: Entity) -> Result<PreparedStow, HandTransferRefusal> {
    let (held, object) = own_object(world, body)?;
    let catalog = ambition_items::item_catalog(world);
    let item = catalog.item_by_held_item_id(held.id()).ok_or(HandTransferRefusal::NotACatalogItem)?;
    let room = world
        .get::<ambition_items::BodyInventory>(body)
        .map_or(catalog.stack(item).is_some_and(|stack| stack > 0), |goods| goods.has_room_for(catalog, item));
    if !room {
        return Err(HandTransferRefusal::NoRoom);
    }
    Ok(PreparedStow { body, object, item })
}

impl PreparedStow {
    /// The goods receive one, the hand is emptied, and the object's ledger row
    /// ends as it leaves the world: one change.
    pub fn commit(self, world: &mut World) {
        let catalog = ambition_items::item_catalog(world).clone();
        let mut entity = world.entity_mut(self.body);
        let mut goods = entity.take::<ambition_items::BodyInventory>().unwrap_or_default();
        goods.grant(&catalog, self.item, 1);
        entity.insert(goods);
        crate::empty_hand_in_world(world, self.body);
        if let Some(id) = world.get::<SimId>(self.object).cloned() {
            if let Some(mut ledger) = world.get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>() {
                let _ = ledger.end_carried(&id);
            }
        }
        if let Some(mut custody) = world.get_mut::<ItemCustody>(self.object) {
            *custody = ItemCustody::InWorld;
        }
        world.despawn(self.object);
    }
}

/// Hand the object in `giver`'s hand to `taker`'s empty hand: ONE custody
/// transfer. The object stays in no room's world, and its new holder's
/// material becomes its basis. Returns the taker's new hand.
pub fn hand_over(world: &mut World, giver: Entity, taker: Entity) -> Result<HeldItem, HandTransferRefusal> {
    if world.get::<HeldItem>(taker).is_some() {
        return Err(HandTransferRefusal::RecipientHandFull);
    }
    let (held, object) = own_object(world, giver)?;
    let material = world.get::<BodyKinematics>(taker).map_or(ae::frame::BodyMaterial::IDENTITY, |body| body.material);
    // The object as the giver's hand holds it now: it changed with the giver
    // since the take, and the taker's basis starts from there.
    let now = world.get::<HeldMaterialBasis>(object).copied().zip(world.get::<BodyKinematics>(object).map(|body| body.material))
        .zip(world.get::<BodyKinematics>(giver).map(|body| body.material))
        .and_then(|((basis, stored), giver)| basis.present(stored, giver).ok());
    if let (Some(now), Some(mut body)) = (now, world.get_mut::<BodyKinematics>(object)) {
        body.material = now;
    }
    if let Some(mut custody) = world.get_mut::<ItemCustody>(object) {
        *custody = ItemCustody::Held { holder: taker };
    }
    world.entity_mut(object).insert(HeldMaterialBasis(material));
    crate::empty_hand_in_world(world, giver);
    let taken = HeldItem::occurrence(held.spec);
    ambition_combat::hand::refold_in_world_with_held(world, taker, Some(&taken));
    world.entity_mut(taker).insert(taken.clone());
    Ok(taken)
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
