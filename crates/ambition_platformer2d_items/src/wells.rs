//! A prop that takes what a hand lets go into it (`item_wells` rows): all of
//! the thing, or one part of it.

use ambition_combat::events::SetFlagsRequested;
use ambition_held_items::{GroundItem, ItemCustody, ReleasedAs};
use ambition_items::wells::{ItemWellRegistry, WellTakes};
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    lifecycle::{AuthoredOccurrences, RoomWrite, SessionCommands},
    sim_id::SimId,
};
use bevy::prelude::*;

/// What is left comes out the way the thing came in, at this part of its
/// speed, and this fast up (px/s).
const OUT_SHARE: f32 = 0.45;
const OUT_LEAST: f32 = 150.0;
const OUT_UP: f32 = 260.0;
/// The outline that shows for an instant where a part was.
const OUTLINE_REACH: f32 = 26.0;
const OUTLINE: [f32; 4] = [1.0, 1.0, 1.0, 0.95];

/// Take each thing that a hand let go of and that is in a well's mouth.
///
/// Only a thing that a hand released is taken ([`ReleasedAs`]): what a well
/// leaves has no such mark, so it can lie in the mouth until a hand puts it
/// back in.
#[allow(clippy::too_many_arguments)]
pub fn wells_take_items(
    wells: Res<ItemWellRegistry>,
    held_items: ambition_characters::held_items::HeldItems,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    released: Query<(Entity, &GroundItem, &ItemCustody, &ae::BodyKinematics, &SimId), With<ReleasedAs>>,
    ids: Query<&SimId>,
    occurrences: Option<Res<AuthoredOccurrences>>,
    save: Option<Res<AmbitionGameSave>>,
    mut commands: SessionCommands,
    mut set_flag: MessageWriter<SetFlagsRequested>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let Some(scope) = commands.spawn_scope() else {
        return;
    };
    let mut loose: Vec<_> = released.iter().filter(|(_, _, custody, ..)| custody.in_world()).collect();
    loose.sort_by_key(|(.., id)| *id);
    // The save has a flag only after this run.
    let mut firsts = std::collections::BTreeSet::new();
    for (entity, item, _, body, id) in loose {
        let (Some(live), Some(definition)) = (rooms.live().of(entity), rooms.definition_of(entity)) else {
            continue;
        };
        let taken = rooms.rooms().spec(definition).props.iter().find_map(|prop| {
            let well = wells.of_prop(&prop.kind)?;
            let takes = well.takes.get(&item.spec.id)?;
            let (left, top, right, bottom) = well.mouth;
            let (left, right) = if prop.flip_x { (1.0 - right, 1.0 - left) } else { (left, right) };
            let at = (body.pos - prop.pos) / prop.size + 0.5;
            let inside = (left..=right).contains(&at.x) && (top..=bottom).contains(&at.y);
            inside.then_some((well, takes))
        });
        let Some((well, takes)) = taken else {
            continue;
        };
        if let WellTakes::AllBut(left) = takes {
            if let Some(spec) = held_items.get(left).cloned() {
                let way = if body.vel.x > 0.0 { -1.0 } else { 1.0 };
                let out = ae::Vec2::new(way * (body.vel.x.abs() * OUT_SHARE).max(OUT_LEAST), -OUT_UP);
                // The lowest number that nothing carries or remembers, from
                // rollback state, as a regrown item's generation is.
                let number = (0u64..)
                    .find(|number| {
                        let made = SimId::death_drop(id, &format!("left_{number}"));
                        !ids.iter().any(|carried| *carried == made) && !occurrences.as_deref().is_some_and(|ledger| ledger.remembers(&made))
                    })
                    .expect("an unbounded range has an unused number");
                crate::loot::leave_item(&mut commands, scope.in_room(Some(live)), id, number, spec, body.pos, out, item.half_extent);
            }
        }
        let [first, again] = well.facts(&item.spec.id);
        let known = save.as_deref().is_some_and(|save| save.data().flag(&first)) || !firsts.insert(first.clone());
        set_flag.write(SetFlagsRequested {
            changes: vec![(if known { again } else { first }, true)],
            reply: None,
            written: tick.as_deref().map(|tick| RoomWrite { room: live, tick: tick.0 }),
        });
        vfx.for_room(Some(live)).write(ambition_vfx::vfx::VfxMessage::KickFlash {
            pos: body.pos,
            reach: OUTLINE_REACH,
            color: OUTLINE,
        });
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_characters::brain::HeldItemSpec;
    use ambition_held_items::Release;
    use ambition_items::wells::ItemWell;
    use ambition_platformer2d_world::rooms::{insert_room_set, PropSpec, RoomSet, RoomSpec};

    /// Two of one item in one tick are the first one and a later one.
    #[test]
    fn two_of_one_item_in_a_tick_are_a_first_and_a_later_one() {
        let mut app = App::new();
        app.insert_resource(ambition_characters::held_items::test_held_items().clone());
        let mut wells = ItemWellRegistry::default();
        let well = ItemWell { mouth: (0.0, 0.0, 1.0, 1.0), takes: [("apple".to_string(), WellTakes::Whole)].into(), fact: "well".into() };
        wells.state("test", &[("vat".to_string(), well)].into()).unwrap();
        app.insert_resource(wells)
            .init_resource::<AmbitionGameSave>()
            .add_message::<SetFlagsRequested>()
            .add_message::<ambition_vfx::vfx::VfxInRoom>()
            .add_systems(Update, wells_take_items);
        let at = ae::Vec2::splat(100.0);
        let mut room = RoomSpec::new("room", ae::World::new("room", ae::Vec2::splat(400.0), ae::Vec2::ZERO, Vec::new()));
        room.props.push(PropSpec { id: "vat".into(), name: "vat".into(), kind: "vat".into(), pos: at, size: ae::Vec2::splat(50.0),
            rotation_radians: 0.0, flip_x: false, flip_y: false, draw: Default::default(), draw_order: None, scenery_depth: None, present_when: None });
        insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("room", vec![room], Vec::new()));
        for name in ["one", "two"] {
            let spec = HeldItemSpec { id: "apple".into(), ..Default::default() };
            app.world_mut().spawn((
                GroundItem::at_rest(spec, at, ae::Vec2::splat(5.0)),
                ReleasedAs(Release::Drop),
                SimId::placement(name),
            ));
        }
        app.update();
        let flags: Vec<_> = app.world_mut().resource_mut::<Messages<SetFlagsRequested>>().drain()
            .flat_map(|request| request.changes).collect();
        assert_eq!(flags, [("well_apple".to_string(), true), ("well_apple_again".to_string(), true)]);
        assert_eq!(app.world_mut().query::<&GroundItem>().iter(app.world()).count(), 0);
    }
}
