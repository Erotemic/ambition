//! The held-use rows in the core's read models: the ground items with the
//! lit fuse on a thrown bomb, the load two bodies carry and the material of
//! the object in a hand, and the recall marks' beacons. The read models are
//! the core's (`ambition_sim_view`); this domain states these rows in the
//! core's set for them, `DomainFeatureRows`. The held items cannot: the read
//! models depend on the kernel, which depends on them. This domain and the
//! held items are left out together (`Capability::HeldUse`).

use ambition_combat::body_landmarks::BodyLandmarks;
use ambition_combat::components::FeatureId;
use ambition_held_items::{GroundItem, HangingItem, HeldMaterialBasis, ItemCustody, ItemWorldPos};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::{
    CarryGeometry, DomainFeatureRows, GroundItemFact, GroundItemRows, GroundItemsView, HangingFact, HeldItemView,
    HostileWieldedItemsView, ItemHolder, MarkBeaconsView, SupportedCarryFact,
};
use bevy::prelude::*;

use crate::ranged::bomb::BombFuse;
use crate::traversal::mark_recall::PlayerMark;

pub(crate) fn install(app: &mut App) {
    // Each read model is installed by the core's view plugin; a composition
    // without it has no reader of these rows.
    app.add_systems(
        Update,
        (
            rebuild_mark_beacons_view.run_if(marks_or_beacons),
            rebuild_ground_items_view.run_if(ground_items_or_rows).in_set(GroundItemRows),
            state_bomb_fuses
                .run_if(resource_exists::<GroundItemsView>)
                .run_if(any_with_component::<BombFuse>)
                .after(GroundItemRows),
            state_carried_loads.run_if(held_rows),
        )
            .in_set(DomainFeatureRows),
    );
}

/// The ground items' view is rebuilt while a ground item exists or the view
/// still holds rows, so a room with none runs nothing for it.
fn ground_items_or_rows(items: Query<(), With<GroundItem>>, view: Option<Res<GroundItemsView>>) -> bool {
    view.is_some_and(|view| !items.is_empty() || !view.0.is_empty())
}

/// Rebuild [`GroundItemsView`] with only the items that are in the world. A
/// picked-up item keeps its entity and its identity and records that a body
/// carries it (`ItemCustody`), so a `GroundItem` component does not mean an
/// item lies there. The in-hand view (`HeldItemView`) draws a carried item
/// from its holder; a row here would draw it twice, once in the hand and once
/// on the floor where it was taken.
fn rebuild_ground_items_view(
    mut view: ResMut<GroundItemsView>,
    live: LiveRooms,
    grounds: Query<(Entity, &GroundItem, &ae::BodyKinematics, &ItemCustody, Option<&HangingItem>)>,
) {
    view.0.clear();
    view.0.extend(grounds.iter().filter(|(_, _, _, custody, ..)| custody.in_world()).map(
        |(item, ground, body, _, hanging)| GroundItemFact {
            item,
            pos: body.pos,
            half_extent: body.canonical_size * 0.5,
            item_id: ground.spec.id.clone(),
            room: live.of(item),
            material: body.material,
            // A lit fuse is stated after this rebuild (`state_bomb_fuses`).
            fuse_left_s: None,
            hanging: hanging.map(|hanging| HangingFact { ripeness: hanging.ripeness(), seconds_left: hanging.seconds_left }),
        },
    ));
}

/// The held item rows are restated while either view holds a row.
fn held_rows(held: Option<Res<HeldItemView>>, wielded: Option<Res<HostileWieldedItemsView>>) -> bool {
    held.is_some_and(|view| !view.0.is_empty()) || wielded.is_some_and(|view| !view.0.is_empty())
}

/// State the load two bodies carry on each holder's row, and on an in-hand
/// row the material of the object in the hand. The core rebuilt the rows
/// earlier in this frame with neither. A row whose geometry the frame map
/// refuses is dropped, as the core drops a row whose hand it cannot place.
fn state_carried_loads(
    held: Option<ResMut<HeldItemView>>,
    wielded: Option<ResMut<HostileWieldedItemsView>>,
    positions: ItemWorldPos,
    landmarks: BodyLandmarks,
    features: Query<&FeatureId>,
    frames: Query<&ResolvedMotionFrame>,
    items: Query<(&ItemCustody, &ae::BodyKinematics, &HeldMaterialBasis)>,
) {
    let carried = |body: Entity| {
        let down = frames.get(body).map_or(ae::DEFAULT_GRAVITY_DIR, |frame| frame.down());
        let Some(geometry) = positions.supported_geometry(body, down)? else { return Ok(None) };
        let holders = geometry.bodies.map(|body| ItemHolder {
            body,
            feature: features.get(body).ok().map(|feature| feature.as_str().to_owned()),
            hand: landmarks.stated_gesture_hand(body),
        });
        let geometry = CarryGeometry { bodies: geometry.bodies, anchor: geometry.anchor, attachments: geometry.attachments };
        Ok::<_, ae::frame::NumericFault>(Some(SupportedCarryFact { geometry, holders }))
    };
    if let Some(mut view) = held {
        view.0.retain_mut(|row| {
            let holder = row.holder.body;
            let in_hand = items
                .iter()
                .find(|(custody, ..)| matches!(custody, ItemCustody::Held { holder: held } if *held == holder))
                .map_or(Ok(row.material), |(_, item, basis)| basis.present(item.material, row.material));
            match carried(holder).and_then(|support| Ok((support, in_hand?))) {
                Ok((support, material)) => {
                    row.support = support;
                    row.material = material;
                    true
                }
                Err(fault) => {
                    warn!(?fault, "held item view map refused");
                    false
                }
            }
        });
    }
    if let Some(mut view) = wielded {
        view.0.retain_mut(|row| match carried(row.holder.body) {
            Ok(support) => {
                row.support = support;
                true
            }
            Err(fault) => {
                warn!(?fault, "wielded item view map refused");
                false
            }
        });
    }
}

/// The beacons are rebuilt while a mark exists or the view still holds rows,
/// so a room with no mark runs nothing for them.
fn marks_or_beacons(marks: Query<(), With<PlayerMark>>, view: Option<Res<MarkBeaconsView>>) -> bool {
    view.is_some_and(|view| !marks.is_empty() || !view.0.is_empty())
}

/// Rebuild [`MarkBeaconsView`]: each dropped mark, in the live room it was
/// dropped in (for a mark with no room, its player's room).
fn rebuild_mark_beacons_view(mut view: ResMut<MarkBeaconsView>, live: LiveRooms, marks: Query<(Entity, &PlayerMark)>) {
    view.0.clear();
    view.0.extend(marks.iter().filter_map(|(entity, mark)| Some((mark.pos?, mark.room.or_else(|| live.of(entity))))));
}

/// State the fuse left on each thrown bomb's ground-item row. The core
/// rebuilt the rows earlier in this frame with no fuse.
fn state_bomb_fuses(mut view: ResMut<GroundItemsView>, fuses: Query<&BombFuse>) {
    for row in &mut view.0 {
        if let Ok(fuse) = fuses.get(row.item) {
            row.fuse_left_s = Some(fuse.timer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};

    /// A mark is drawn in the live room it was dropped in, not in the room its
    /// player stands in now. The player crossed from #1 into #2 after
    /// dropping the mark. The control: a mark with no room is drawn in its
    /// player's room.
    #[test]
    fn a_mark_is_drawn_in_the_live_room_it_was_dropped_in() {
        let first = LiveRoomInstance::ACTIVATION.next();
        let second = first.next();
        let mut app = App::new();
        app.init_resource::<MarkBeaconsView>();
        install(&mut app);
        let pos = ae::Vec2::new(10.0, 20.0);
        app.world_mut().spawn((PlayerMark { pos: Some(pos), room: Some(first) }, InRoomInstance(second)));
        app.world_mut().spawn((PlayerMark { pos: Some(pos), room: None }, InRoomInstance(second)));
        app.update();
        let mut rows: Vec<_> = app.world().resource::<MarkBeaconsView>().0.iter().map(|(_, room)| *room).collect();
        rows.sort();
        assert_eq!(rows, vec![Some(first), Some(second)], "(the dropped room, the unroomed mark's player's room)");
    }
}
