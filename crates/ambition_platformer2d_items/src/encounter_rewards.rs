//! Reward-chest sync for cleared MOB encounters (the wave/`EncounterMob` kind).
//!
//! When an encounter clears, the matching reward chest entity should
//! exist in the room; when the save says the chest has been looted,
//! it should carry the `Opened` marker; when it has not been looted
//! yet, the chest should not carry that marker. These helpers are
//! the single point that mirrors that contract from the encounter
//! registry to the ECS.
//!
//! These two never shared anything but this file.

use ambition_world_items::containers::ChestFeature;
use ambition_world_items::containers::Opened;
// ⭐ NAMED, NOT GLOBBED. This was `use super::*` over the whole
// `features/ecs` module — a channel no `crate::` grep sees. Measured by
// deleting it: bevy's prelude, `ambition_vfx`'s two message types and
// `RoomVisual`, which is `shared_tangle`'s. No monolith vocabulary.
use ambition_combat::components::{CenteredAabb, EncounterRewardChest, FeatureId, FeatureName};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_platformer2d_shared_tangle::lifecycle::RoomVisual;
use ambition_platformer2d_shared_tangle::lifecycle::{SessionSpawnScope, SpawnSessionScopedExt};
use bevy::prelude::Name;
use bevy::prelude::*;

/// Drop the encounter's ECS reward chest, if any, and clear its looted flag.
///
/// Only a chest `in_room` says is the occurrence's: another live room's
/// occurrence of the same encounter keeps its chest.
pub fn clear_encounter_reward_ecs(
    commands: &mut Commands,
    save: &mut ambition_persistence::save_data::AmbitionGameSaveData,
    chests: &Query<
        (Entity, &EncounterRewardChest, &FeatureId, Option<&Opened>),
        With<ChestFeature>,
    >,
    encounter_id: &str,
    in_room: impl Fn(Entity) -> bool,
) {
    for (entity, reward, _, _) in chests.iter() {
        if reward.encounter_id == encounter_id && in_room(entity) {
            commands.entity(entity).despawn();
        }
    }
    save.set_flag(
        ambition_encounter::encounter_reward_looted_flag(encounter_id),
        false,
    );
}

/// Idempotently ensure cleared mob encounters have an ECS reward chest.
///
/// Takes the cleared encounters' `(id, spec)` pairs (gathered from the live
/// encounter entities by the caller) rather than the registry, so it stays
/// decoupled from the encounter state representation (E1).
///
/// A chest is a feature of the room its encounter is authored in. The cleared
/// list covers every live encounter, so only those in `active_room` get a chest.
pub fn sync_encounter_reward_chests_ecs(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    save: &ambition_persistence::save_data::AmbitionGameSaveData,
    active_room: &str,
    cleared: &[(String, ambition_encounter::EncounterSpec)],
    chests: &Query<
        (Entity, &EncounterRewardChest, &FeatureId, Option<&Opened>),
        With<ChestFeature>,
    >,
    // Whether a chest stands in this room. Two live rooms of one room each
    // hold their own chest of its encounter.
    in_room: impl Fn(Entity) -> bool,
) {
    let chest_size = ae::Vec2::new(28.0, 28.0);
    for (encounter_id, spec) in cleared
        .iter()
        .filter(|(_, spec)| spec.room_id == active_room)
    {
        let chest_id = ambition_encounter::encounter_chest_feature_id(encounter_id);
        let looted = save.flag(&ambition_encounter::encounter_reward_looted_flag(
            encounter_id,
        ));
        let existing = chests.iter().find(|(entity, reward, _, _)| {
            reward.encounter_id == *encounter_id && in_room(*entity)
        });
        if let Some((entity, _, _, opened)) = existing {
            match (looted, opened.is_some()) {
                (true, false) => {
                    commands.entity(entity).insert(Opened);
                }
                (false, true) => {
                    commands.entity(entity).remove::<Opened>();
                }
                _ => {}
            }
            continue;
        }
        let chest_pos = ambition_encounter::encounter_reward_chest_pos(spec, chest_size);
        let mut entity = commands.spawn_session_scoped(
            session_scope,
            (
                Name::new(format!("Encounter reward chest: {encounter_id}")),
                FeatureSimEntity,
                RoomVisual,
                FeatureId::new(chest_id.clone()),
                FeatureName::new(chest_id.clone()),
                CenteredAabb::from_center_size(chest_pos, chest_size),
                ChestFeature::new(ambition_interaction::Chest::new(
                    chest_id,
                    Some(spec.reward.clone()),
                )),
                EncounterRewardChest::new(encounter_id.clone()),
            ),
        );
        if looted {
            entity.insert(Opened);
        }
    }
}

#[cfg(test)]
mod reward_sync_tests;

/// The feature layer REACTING to the encounter domain's published fact.
///
/// ⭐ THE DIRECTION IS THE POINT. This used to be a call: an adapter inside the
/// actor kernel read `EncounterLifecycle::phase`, filtered for `Completed`,
/// assembled `(id, spec)` pairs and pushed them into
/// [`sync_encounter_reward_chests_ecs`]. That adapter was the only reason the
/// kernel had to know how an encounter represents "completed". The domain
/// publishes [`ambition_encounter::rewards::ClearedEncounters`] now, and a
/// reward chest is a room FEATURE, which this layer owns — so the feature layer
/// reads the fact and the adapter has nothing to do.
pub fn sync_encounter_reward_chests(
    mut commands: ambition_platformer2d_shared_tangle::lifecycle::SessionCommands<'_, '_>,
    save: bevy::prelude::Res<ambition_persistence::save::AmbitionGameSave>,
    cleared: bevy::prelude::Res<ambition_encounter::rewards::ClearedEncounters>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    chests: bevy::prelude::Query<
        (Entity, &EncounterRewardChest, &FeatureId, Option<&Opened>),
        With<ChestFeature>,
    >,
) {
    // No live session scope means nothing is spawnable this tick, which is the
    // same gate the adapter used before this system existed.
    let Some(session_scope) = commands.spawn_scope() else {
        return;
    };
    // Every live room's cleared encounters, each chest in its own room (OW1
    // cut 7d).
    for (live, definition) in rooms.live_rooms() {
        sync_encounter_reward_chests_ecs(
            &mut commands,
            session_scope.in_room(Some(live)),
            save.data(),
            &rooms.rooms().spec(definition).id,
            &cleared.in_room(Some(live)),
            &chests,
            |chest| rooms.live().of(chest) == Some(live),
        );
    }
}

/// Composes [`sync_encounter_reward_chests`] on the feature side.
///
/// Ordered `.after(EncounterLifecycleSet)` — the set the domain publishes its
/// cleared list inside — so this reads a list that agrees with the phases the
/// same tick settled. The runtime adds this beside the other feature plugins;
/// no registration for it lands in the encounter adapter.
pub struct EncounterRewardSyncPlugin;

impl bevy::prelude::Plugin for EncounterRewardSyncPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
        use bevy::prelude::IntoScheduleConfigs as _;
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            sync_encounter_reward_chests
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression,
                )
                .after(ambition_encounter::EncounterLifecycleSet)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::Encounters,
                )),
        );
        // The retire half, on the same plugin. Ordered after the ONE drain,
        // because it reacts to this tick's presses; a reader that ran first
        // would retire on last tick's re-arm.
        app.add_systems(
            sim,
            retire_rewards_for_rearmed_encounters
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression,
                )
                .after(ambition_platformer2d_interaction::switches::SwitchActivationDrained)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::Encounters,
                )),
        );
    }
}

/// Retire an encounter's reward when its switch is re-armed.
///
/// ⭐ THIS COULD NOT BE A SYSTEM UNTIL THE SWITCH LOOP SPLIT. The trigger used
/// to be a POSITION inside the encounter adapter's drained loop — after a
/// save-mutating toggle and behind three early `continue`s — so nothing outside
/// could observe the edge: run before the drain and neither the queue nor the
/// toggle had happened, run after and both were gone. Now the switch domain
/// publishes `ResolvedSwitchActivations` with the post-toggle value, and the
/// edge is a value anyone can read.
///
/// ⛔ BEHAVIOUR IS UNCHANGED ON PURPOSE, including WHEN the flag clears. The
/// switch is the feature layer's input, the chest is its entity and
/// `reward_looted` is its save fact, so *"a switch-off retires the reward"* is
/// room-feature policy and stays that way. It is NOT keyed on
/// `EncounterEvent::Reset`: the death road resets an encounter with no switch
/// toggle, and clearing there would let a player who died after looting
/// re-clear and be paid twice — see
/// `encounter::tests::a_reset_does_not_retire_the_reward_chest`.
pub fn retire_rewards_for_rearmed_encounters(
    mut commands: bevy::prelude::Commands,
    mut save: bevy::prelude::ResMut<ambition_persistence::save::AmbitionGameSave>,
    switches: bevy::prelude::Res<ambition_platformer2d_interaction::switches::ResolvedSwitchActivations>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    chests: bevy::prelude::Query<
        (Entity, &EncounterRewardChest, &FeatureId, Option<&Opened>),
        With<ChestFeature>,
    >,
    encounters: bevy::prelude::Query<(
        &ambition_encounter::Encounter,
        &ambition_encounter::EncounterWaves,
    )>,
    // The looted flag is cleared by the switch's room: logged there, a
    // rewind of that room puts it back (ISL-2d).
    (mut log, mut quests, tick): (
        Option<bevy::prelude::ResMut<ambition_combat::events::FlagWritesInRooms>>,
        Option<bevy::prelude::ResMut<ambition_persistence::quest::QuestRegistry>>,
        Option<bevy::prelude::Res<ambition_time::SimTick>>,
    ),
) {
    if switches.0.is_empty() {
        return;
    }
    let now = tick.map_or(0, |tick| tick.0);
    for activation in &switches.0 {
        if !matches!(
            activation.action,
            ambition_platformer2d_interaction::switches::SwitchAction::ResetEncounter
        ) || activation.on
        {
            continue;
        }
        // An activation that names no encounter targets its switch's own
        // room's (OW1 cut 7c).
        let Some(definition) = rooms.definition_named(activation.room) else {
            continue;
        };
        let Some(target_id) = activation.target_encounter_in(
            &rooms.rooms().spec(definition).id,
            encounters
                .iter()
                .map(|(encounter, waves)| (encounter.id.as_str(), waves.spec.room_id.as_str())),
        ) else {
            continue;
        };
        // The chest of the occurrence in the switch's own live room.
        let room = ambition_encounter::occurrence::message_room(rooms.live(), activation.room);
        if let Some(log) = log.as_deref_mut() {
            let flag = ambition_encounter::encounter_reward_looted_flag(target_id);
            let written = room.map(|room| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: now });
            let (_, forgotten) = log.log_write(&flag, false, save.data().flag(&flag), written, now);
            if let Some(quests) = quests.as_deref_mut() {
                for old in forgotten {
                    quests.forget_cause(&old);
                }
            }
        }
        clear_encounter_reward_ecs(
            &mut commands,
            save.data_mut(),
            &chests,
            target_id,
            |chest| rooms.live().of(chest) == room,
        );
    }
}

#[cfg(test)]
mod retire_on_rearm_tests {
    use super::*;

    use ambition_platformer2d_interaction::switches::{
        ResolvedSwitchActivation, ResolvedSwitchActivations, SwitchAction,
    };
    use ambition_persistence::save::AmbitionGameSave;
    use bevy::prelude::{App, Entity, Update};

    fn chest_app(activations: Vec<ResolvedSwitchActivation>) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(AmbitionGameSave::default());
        app.insert_resource(ResolvedSwitchActivations(activations));
        // ⚠ THE SESSION ROOT AND THE LIVE ROOM ROOT ARE NOT TEST SCAFFOLDING,
        // they are the system's gate. `SoleLiveRoomSpec` reads the set on the
        // session root and the definition on the live room root, each through a
        // `Single`, so without both the system is SKIPPED and every assertion below passes for the
        // wrong reason. The first version of this test had no root: the "off
        // retires the reward" case failed, and it failed because the system
        // never ran. That requirement is inherited, not new — the adapter this
        // logic left took the same param.
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            // ⚠ A REAL ROOM, because a set with none is no longer a thing the
            // constructor will build (2026-09-20). Nothing here reads the
            // room; the component only has to EXIST so the `Single`-based
            // system above runs at all, which is what the paragraph above is
            // about.
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "test_room",
                vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                    "test_room",
                    ambition_platformer2d_core::World::new(
                        "test_room",
                        ambition_platformer2d_core::Vec2::new(320.0, 240.0),
                        ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                        Vec::new(),
                    ),
                )],
                Vec::new(),
            ),
        );
        let chest = app
            .world_mut()
            .spawn((
                ChestFeature::new(ambition_interaction::Chest::new(
                    "encounter_chest_goblin_encounter",
                    None,
                )),
                EncounterRewardChest {
                    encounter_id: "goblin_encounter".into(),
                },
                FeatureId("encounter_chest_goblin_encounter".into()),
            ))
            .id();
        app.add_systems(Update, retire_rewards_for_rearmed_encounters);
        (app, chest)
    }

    fn rearm(on: bool) -> ResolvedSwitchActivation {
        ResolvedSwitchActivation {
            subject: None,
            id: "gate".into(),
            action: SwitchAction::ResetEncounter,
            target_encounter: "goblin_encounter".into(),
            room: None,
            on,
        }
    }

    /// OW1 cut 7c: a re-arm that names no encounter retires the reward of its
    /// switch's own room's encounter.
    ///
    /// Live room #0 is `test_room` with encounter `a_fight`, and #1 is
    /// `other_room` with `b_fight`, each with a reward chest. A re-arm with no
    /// named target, pressed in #1, retires `b_fight`'s chest and leaves
    /// `a_fight`'s. The one-room control is `a_switch_turned_off_retires_the_reward`.
    /// Each occurrence and its chest are stamped into their live room: with two
    /// rooms live, an unstamped entity is in no room.
    /// When the system read the sole live room, it did not run while two rooms
    /// were live, and neither chest went.
    #[test]
    fn an_unnamed_rearm_retires_the_reward_of_its_own_rooms_encounter() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
        };
        let second = LiveRoomInstance::ACTIVATION.next();
        let (mut app, _) = chest_app(vec![ResolvedSwitchActivation {
            subject: None,
            id: "gate".into(),
            action: SwitchAction::ResetEncounter,
            target_encounter: String::new(),
            room: Some(second),
            on: false,
        }]);
        let other = ambition_platformer2d_world::rooms::RoomSpec::new(
            "other_room",
            ambition_platformer2d_core::World::new(
                "other_room",
                ambition_platformer2d_core::Vec2::new(320.0, 240.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        let definition = {
            let mut rooms = app
                .world_mut()
                .query::<&mut ambition_platformer2d_world::rooms::RoomSet>();
            let mut rooms = rooms
                .single_mut(app.world_mut())
                .expect("the fixture has a room set");
            let test_room = rooms.rooms[0].clone();
            *rooms = ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "test_room",
                vec![test_room, other],
                Vec::new(),
            );
            rooms
                .definition_by_id("other_room")
                .expect("the set has `other_room`")
        };
        app.world_mut()
            .spawn((RoomInstanceRoot, second, definition));
        let chests: Vec<Entity> = [
            ("a_fight", "test_room", LiveRoomInstance::ACTIVATION),
            ("b_fight", "other_room", second),
        ]
        .into_iter()
        .map(|(id, room, live)| {
            app.world_mut().spawn((
                InRoomInstance(live),
                ambition_encounter::Encounter { id: id.into() },
                ambition_encounter::EncounterWaves::new(ambition_encounter::EncounterSpec {
                    id: id.into(),
                    room_id: room.into(),
                    waves: Vec::new(),
                    trigger_min: [0.0, 0.0],
                    trigger_size: [10.0, 10.0],
                    camera_zoom: 1.0,
                    lock_wall: None,
                    intro_seconds: 0.0,
                    music_track: String::new(),
                    reward: ambition_encounter::spec::default_encounter_reward(),
                }),
            ));
            app.world_mut()
                .spawn((
                    InRoomInstance(live),
                    ChestFeature::new(ambition_interaction::Chest::new(
                        format!("encounter_chest_{id}"),
                        None,
                    )),
                    EncounterRewardChest {
                        encounter_id: id.into(),
                    },
                    FeatureId(format!("encounter_chest_{id}")),
                ))
                .id()
        })
        .collect();
        app.update();
        assert_eq!(
            chests
                .iter()
                .map(|chest| app.world().get_entity(*chest).is_ok())
                .collect::<Vec<_>>(),
            vec![true, false],
            "the re-arm pressed in #1 did not retire only #1's encounter reward"
        );
    }

    /// A switch turned OFF retires the reward — the behaviour that used to live
    /// inside the encounter adapter's drained loop, unchanged.
    #[test]
    fn a_switch_turned_off_retires_the_reward() {
        let (mut app, chest) = chest_app(vec![rearm(false)]);
        app.update();
        assert!(
            app.world().get_entity(chest).is_err(),
            "re-arming an encounter must drop its chest so the next clear pays \
             out fresh"
        );
    }

    /// ⛔ A switch turned ON must NOT. The activation is the same kind; only
    /// `on` differs, and reacting to the kind alone would retire the reward on
    /// every press instead of every re-arm.
    #[test]
    fn a_switch_turned_on_leaves_the_reward_alone() {
        let (mut app, chest) = chest_app(vec![rearm(true)]);
        app.update();
        assert!(
            app.world().get_entity(chest).is_ok(),
            "only the OFF edge retires the reward; a press that arms the \
             encounter must leave a standing chest alone"
        );
    }

    /// ⛔ And an activation of another KIND must not, however it is toggled.
    #[test]
    fn a_gravity_switch_never_retires_a_reward() {
        let (mut app, chest) = chest_app(vec![ResolvedSwitchActivation {
            subject: None,
            id: "gate".into(),
            action: SwitchAction::FlipGravity,
            target_encounter: "goblin_encounter".into(),
            room: None,
            on: false,
        }]);
        app.update();
        assert!(
            app.world().get_entity(chest).is_ok(),
            "a gravity switch shares the queue with the encounter reset and \
             nothing else; it must not reach an encounter's reward"
        );
    }
}
