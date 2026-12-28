//! Regrow collected pickups and keep their admitted return times.

use super::pickups::*;
use ambition_characters::control::DrivingParticipant;
#[cfg(test)]
use ambition_characters::control::PlayerSlot;
use ambition_combat::components::FeatureId;
#[cfg(test)]
use ambition_platformer2d_shared_tangle::lifecycle::session_world_component;
use ambition_platformer2d_shared_tangle::lifecycle::{
    FeatureSimEntity, SessionWorldMut, SessionWorldRef,
};
use ambition_time::GameplayElapsed;
use ambition_world_returns::{RespawnTimer, WorldTimeSchedule, owners_beside};
use bevy::prelude::*;

/// A collected pickup authored `AfterSeconds(n)` counts its regrowth down on
/// its `RespawnTimer` (inserted at its collection, or at the rebuild of its
/// room while the regrowth is not yet due) and is collectable again when the
/// timer ends. The schedule mirrors the timer as [`mirror_breakable_respawns`]
/// mirrors a breakable's: a record when the timer runs and there is none, and
/// no record once the pickup is collectable.
///
/// ⛔ NO CHANGE-TICK GATE, for the reason the breakable mirror gives.
pub fn regrow_pickups(
    world_time: Res<ambition_time::WorldTime>,
    elapsed: SessionWorldRef<GameplayElapsed>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    mut pickups: Query<
        (
            Entity,
            &FeatureId,
            Has<Collected>,
            Option<&mut RespawnTimer>,
        ),
        (With<PickupFeature>, With<FeatureSimEntity>),
    >,
    participants: Query<(Entity, &DrivingParticipant)>,
    mut schedule: SessionWorldMut<WorldTimeSchedule>,
    mut commands: Commands,
    // The tick each record is written on: a rewind of its room takes it
    // back (ISL-2d).
    tick: Option<Res<ambition_time::SimTick>>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    // The sim clock, as a breakable's respawn: the regrowth freezes in
    // bullet time with everything else (ADR 0010).
    let shared_dt = world_time.sim_dt();
    for (entity, feature, collected, timer) in &mut pickups {
        // At the pickup's room's pace (ISL-1b).
        let dt = shared_dt * freeze.scale_of(entity);
        let Some(definition) = rooms.definition_of(entity) else {
            continue;
        };
        let room = &rooms.rooms().spec(definition).id;
        let written = rooms.live().of(entity).zip(tick.as_deref()).map(|(room, tick)| {
            ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
        });
        match (collected, timer) {
            (true, Some(mut timer)) => {
                timer.0 = (timer.0 - dt).max(0.0);
                if timer.0 <= 0.0 {
                    commands
                        .entity(entity)
                        .remove::<(Collected, RespawnTimer)>();
                    schedule.forget_from(written, room, feature.as_str());
                } else {
                    schedule.record_from(
                        written,
                        room,
                        feature.as_str(),
                        elapsed.0 + timer.0,
                        &owners_beside(entity, rooms.live(), &participants),
                    );
                }
            }
            (false, _) if schedule.holds(room, feature.as_str()) => {
                schedule.forget_from(written, room, feature.as_str())
            }
            (false, _) => {}
            // Collected for good (`Never`, `OnRoomReload`): nothing to schedule.
            (true, None) => {}
        }
    }
}

/// An authored ground item with a `regrow_seconds` grows again where it was
/// placed: once nothing of its kind lies there, a fresh one appears that many
/// seconds later (a palm's coconut, after a swallow or a player took it).
///
/// The wait is a [`WorldTimeSchedule`] record keyed by the placement, so it is
/// rollback state with a rewind already written for it, and a placement left
/// empty while its room was not live grows its item as soon as the room is
/// live again, if the wait is over. The grown item is a runtime mint
/// ([`crate::loot::grow_ground_item`]); a placement holds at most one item, so
/// a taken item that is brought back fills it again and nothing grows.
///
/// A placement with a `regrow_limit` is full, too, while that many of the
/// items it grew lie loose in its room: a tree's apple falls away from the
/// crown it grew in, and without the limit the tree would drop apples for as
/// long as the room was live.
#[allow(clippy::too_many_arguments)]
pub fn regrow_ground_items(
    elapsed: SessionWorldRef<GameplayElapsed>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    items: Query<(
        Entity,
        &ambition_held_items::GroundItem,
        &ambition_held_items::ItemCustody,
        &ambition_platformer2d_core::BodyKinematics,
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    )>,
    occurrences: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    participants: Query<(Entity, &DrivingParticipant)>,
    mut schedule: SessionWorldMut<WorldTimeSchedule>,
    mut commands: ambition_platformer2d_shared_tangle::lifecycle::SessionCommands,
    held_items: ambition_characters::held_items::HeldItems,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let Some(session_scope) = commands.spawn_scope() else {
        return;
    };
    for (live, definition) in rooms.live_rooms() {
        let room = rooms.rooms().spec(definition);
        for spec in &room.ground_items {
            let Some(seconds) = spec.regrow_seconds else {
                continue;
            };
            let key = format!("grown:{}", spec.id);
            let written = tick.as_deref().map(|tick| {
                ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room: live, tick: tick.0 }
            });
            // Within the placement's own box, doubled: an item put back
            // roughly where it grew fills it.
            let reach = spec.half_extent.max_element().max(8.0) * 2.0;
            let placement = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(&spec.id);
            let held = items.iter().any(|(entity, item, custody, body, _)| {
                custody.in_world()
                    && item.spec.id == spec.held_item
                    && rooms.live().of(entity) == Some(live)
                    && body.pos.distance(spec.pos) <= reach
            }) || spec.regrow_limit.is_some_and(|limit| {
                let grown = items
                    .iter()
                    .filter(|(entity, _, custody, _, sim_id)| {
                        custody.in_world()
                            && rooms.live().of(*entity) == Some(live)
                            && sim_id.is_some_and(|id| id.is_regrown_from(&placement))
                    })
                    .count();
                grown >= limit as usize
            });
            if held {
                if schedule.holds(&room.id, &key) {
                    schedule.forget_from(written, &room.id, &key);
                }
                continue;
            }
            match schedule.due(&room.id, &key) {
                None => {
                    let mut owners: Vec<_> = participants
                        .iter()
                        .filter(|(body, _)| rooms.live().of(*body) == Some(live))
                        .map(|(_, driver)| driver.0)
                        .collect();
                    owners.sort();
                    owners.dedup();
                    schedule.record_from(written, &room.id, &key, elapsed.0 + seconds, &owners);
                }
                Some(due) if elapsed.0 >= due => {
                    let Some(held_spec) = held_items.get(&spec.held_item).cloned() else {
                        continue;
                    };
                    // The lowest generation nothing remembers and nothing
                    // carries: derived from rollback state, so a rewind that
                    // takes a grown item back hands its id out again.
                    let live_ids: std::collections::BTreeSet<_> =
                        items.iter().filter_map(|(.., sim_id)| sim_id).collect();
                    let generation = (1u64..)
                        .find(|generation| {
                            let id = ambition_platformer2d_shared_tangle::sim_id::SimId::regrown(&placement, *generation);
                            !live_ids.contains(&id)
                                && !occurrences.as_deref().is_some_and(|ledger| ledger.remembers(&id))
                        })
                        .expect("an unbounded range has an unused generation");
                    crate::loot::grow_ground_item(
                        &mut commands,
                        session_scope.in_room(Some(live)),
                        &placement,
                        generation,
                        held_spec,
                        spec.pos,
                        spec.half_extent,
                        spec.hang_seconds,
                        &format!("Ground item: {}", spec.name),
                    );
                    schedule.forget_from(written, &room.id, &key);
                }
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pickup that is there asks the schedule each tick whether it has a
    /// record to forget. With none, the tick writes nothing: the schedule is
    /// not marked changed. A stale record (a rewind put the pickup back) is
    /// still forgotten on the next tick.
    #[test]
    fn a_tick_with_nothing_to_forget_leaves_the_schedule_unchanged() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            SessionRoot, SessionScopeId, require_on_session_root, session_world_component_mut,
        };
        use ambition_platformer2d_world::rooms::{RoomSet, RoomSpec};
        let dt = 1.0 / 60.0;
        let mut app = App::new();
        app.insert_resource(ambition_characters::held_items::test_held_items().clone());
        app.insert_resource(ambition_time::WorldTime::new(dt, dt));
        require_on_session_root::<GameplayElapsed>(&mut app);
        require_on_session_root::<WorldTimeSchedule>(&mut app);
        let room = RoomSpec::new(
            "hall",
            ambition_platformer2d_core::World::new(
                "hall",
                ambition_platformer2d_core::Vec2::new(320.0, 240.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        app.world_mut().spawn((
            SessionRoot(SessionScopeId(1)),
            RoomSet::from_parts_or_panic("hall", vec![room], Vec::new()),
        ));
        ambition_platformer2d_world::rooms::seat_sole_live_room_by_id(app.world_mut(), "hall")
            .expect("the hall is live");
        let live = *ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<
            ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        >(app.world())
        .expect("a live room");
        app.world_mut().spawn((
            FeatureId::new("coin"),
            PickupFeature::new(ambition_interaction::Pickup::new(
                "coin",
                ambition_interaction::PickupKind::Currency { amount: 1 },
            )),
            FeatureSimEntity,
            ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(live),
        ));
        #[derive(Resource, Default)]
        struct Changed(Vec<bool>);
        fn watch(schedule: SessionWorldRef<WorldTimeSchedule>, mut seen: ResMut<Changed>) {
            seen.0.push(schedule.is_changed());
        }
        app.init_resource::<Changed>()
            .add_systems(Update, (regrow_pickups, watch).chain());
        app.update();
        app.update();
        app.update();
        let seen = std::mem::take(&mut app.world_mut().resource_mut::<Changed>().0);
        assert_eq!(
            &seen[1..],
            &[false, false],
            "a tick with nothing to forget marked the schedule changed"
        );

        session_world_component_mut::<WorldTimeSchedule>(app.world_mut())
            .expect("a schedule")
            .record("hall", "coin", 5.0, &[PlayerSlot::PRIMARY]);
        app.update();
        let schedule =
            session_world_component::<WorldTimeSchedule>(app.world()).expect("a schedule");
        assert!(
            !schedule.holds("hall", "coin"),
            "the stale record of a pickup that is there was not forgotten"
        );
    }
}
