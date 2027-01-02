//! Apply typed flag, quest, switch, and audio effects.

use ambition_combat::events::{GameplaySfxRequested, SetFlagsRequested};
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_interaction::switches::SwitchActivated;
use ambition_persistence::quest::QuestAdvanceRequested;
use bevy::prelude::{Res, ResMut};

/// Save writes first so quest conditions that read flags see them this same
/// frame. `on == true` also mirrors into `QuestAdvanceEvent::FlagSet`, matching
/// the former monolithic router behavior.
///
/// Where rooms rewind alone, a write from a room is held until its tick is
/// confirmed ([`write_flag`]), so it reaches the save and the quests once.
pub fn apply_flag_effects(
    mut replies: ambition_platformer2d_shared_tangle::action_results::ActionReplies,
    mut effects: ReplayMessageReader<SetFlagsRequested>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    mut held: ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
) {
    for effect in effects.read() {
        if !replies.is_pending(effect.reply.as_ref()) { continue; }
        // The room stamp is what holds a room's write where rooms rewind alone.
        let written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite> = effect.written;
        for (id, on) in &effect.changes {
            write_flag(&mut save, &mut quests, &mut held, id.clone(), *on, written);
        }
        replies.publish(effect.reply.as_ref(), ambition_extension_sdk::action::ActionStage::Applied, true,
            "flags_written", "", effect.changes.iter().map(|(id, _)| ambition_extension_sdk::action::ActionSubject::named(id.clone())).collect());
    }
}

/// Write one flag, and its quest advance, unless it is held
/// ([`ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold`]): where rooms rewind alone, a write
/// from a room waits until its tick is confirmed ([`settle_held_room_writes`]),
/// because a room may simulate that tick again and another room may act on
/// the flag meanwhile, which no undo could take back (CW3).
pub fn write_flag(
    save: &mut ambition_persistence::save::AmbitionGameSave,
    quests: &mut ambition_persistence::quest::QuestRegistry,
    hold: &mut ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
    id: String,
    on: bool,
    written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
) {
    if let Some((_, on)) = hold.hold_or_apply(ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Flag(id.clone()), on, written) {
        ambition_persistence::quest::write_flag_caused_by(save, quests, id, on, None);
    }
}

/// Record each NPC provocation as the NPC's persisted-hostile flag, written
/// in the NPC's room like any flag a room's act sets ([`write_flag`]).
pub fn apply_npc_provocations(
    mut changes: ReplayMessageReader<ambition_persistence::npc_provocation::NpcProvocationChanged>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    mut held: ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let now = tick.map_or(0, |tick| tick.0);
    for change in changes.read() {
        let written = change.room.map(|room| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite {
            room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal(room),
            tick: now,
        });
        let id = ambition_persistence::save_data::npc_hostile_flag(&change.id);
        write_flag(&mut save, &mut quests, &mut held, id, change.provoked, written);
    }
}

/// At the end of a live tick: apply the held save writes whose tick is
/// confirmed in their own room's history (ISL-3b/CW4: a late guest in
/// another room does not hold them back), in the order written (a flag with
/// its quest advance), then the held quest events confirmed the same way,
/// and keep what each replaced for a replay of an earlier tick. Writes of
/// two rooms are concurrent (neither room read the other's held write), so
/// between rooms the order is the order their histories settle. Applied
/// after the tick's gameplay, so the flag is read from the next tick, live
/// and in a replay alike. No confirmed boundary (local play) confirms every
/// tick.
///
/// An App whose world another App commits (a guest) settles its own save
/// the same way: no flag decision crosses the link, and the host settles
/// its save from the input it executes.
pub fn settle_held_room_writes(
    mut held: ResMut<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>,
    mut events: ResMut<HeldQuestEvents>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    (boundary, rooms): (
        Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
        Option<Res<ambition_platformer2d_core::RoomConfirmations>>,
    ),
    tick: Res<ambition_time::SimTick>,
) {
    let now = tick.0;
    let confirmed = |written: &ambition_platformer2d_shared_tangle::lifecycle::RoomWrite| {
        ambition_platformer2d_core::RoomConfirmations::is_confirmed_in(
            rooms.as_deref(),
            boundary.as_deref(),
            written.room.ordinal(),
            written.tick as i32,
        )
    };
    let settled = held.take_settled(now, confirmed);
    for (written, change) in settled {
        use ambition_platformer2d_shared_tangle::lifecycle::{SaveBit, SaveChange};
        let (bit, on) = match change {
            SaveChange::Bit(bit, on) => (bit, on),
            SaveChange::Activity { name, result } => {
                for (id, on) in ambition_persistence::story::activity_ended(save.data(), &name, &result) {
                    held.note_replaced(now, written, SaveBit::Flag(id.clone()), save.data().flag(&id));
                    ambition_persistence::quest::write_flag_caused_by(&mut save, &mut quests, id, on, None);
                }
                continue;
            }
        };
        held.note_replaced(now, written, bit.clone(), save_bit(save.data(), &bit));
        match bit {
            SaveBit::Flag(id) => ambition_persistence::quest::write_flag_caused_by(&mut save, &mut quests, id, on, None),
            SaveBit::CheckpointFlag(id) => {
                ambition_persistence::quest::write_flag_caused_by(&mut save, &mut quests, id, on, None);
                held.owe_checkpoint();
            }
            SaveBit::Switch(id) => save.data_mut().set_switch(id, on),
            SaveBit::BossCleared { placement, defeat_quest } => {
                set_boss_cleared(save.data_mut(), &placement, on);
                if on {
                    // Caused by the placement, so a checkpoint restore that
                    // retracts the defeat retracts the step it moved (Q56).
                    if let Some(archetype) = defeat_quest {
                        quests.push_event_caused_by(
                            ambition_persistence::quest::QuestAdvanceEvent::BossDefeated(archetype),
                            placement,
                        );
                    }
                } else {
                    // An undefeat (a Hall life switch's revive) takes back
                    // the steps the defeat moved, as a retraction does.
                    for quest in quests.retract_caused_by(&placement) {
                        if let Some(state) = quests.get(&quest) {
                            let (progression, step) = (state.progression, state.step);
                            save.data_mut().set_quest(&quest, progression, step);
                        }
                    }
                }
            }
        }
    }
    if !events.0.is_empty() {
        let (ready, waiting) = std::mem::take(&mut events.0).into_iter().partition(|(written, _)| confirmed(written));
        events.0 = waiting;
        for (_, event) in ready {
            quests.push_event(event);
        }
    }
}

/// A save bit's value in `data`.
fn save_bit(
    data: &ambition_persistence::save_data::AmbitionGameSaveData,
    bit: &ambition_platformer2d_shared_tangle::lifecycle::SaveBit,
) -> bool {
    use ambition_platformer2d_shared_tangle::lifecycle::SaveBit;
    match bit {
        SaveBit::Flag(id) | SaveBit::CheckpointFlag(id) => data.flag(id),
        SaveBit::Switch(id) => data.switch(id),
        SaveBit::BossCleared { placement, .. } => data.boss_is_cleared(placement),
    }
}

/// Write a boss placement's cleared row as a bit: `false` puts a cleared row
/// back to `Untouched` and leaves any other row as it is.
fn set_boss_cleared(data: &mut ambition_persistence::save_data::AmbitionGameSaveData, placement: &str, on: bool) {
    use ambition_persistence::save_data::PersistedEncounterState;
    if on {
        data.set_boss(placement, PersistedEncounterState::Cleared);
    } else if data.boss_is_cleared(placement) {
        data.set_boss(placement, PersistedEncounterState::Untouched);
    }
}

/// Whether [`settle_held_room_writes`] has work.
pub fn room_writes_wait(
    held: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>>,
    events: Option<Res<HeldQuestEvents>>,
) -> bool {
    held.is_some_and(|held| held.has_work()) || events.is_some_and(|events| !events.is_empty())
}

/// A rewind of `room` to `saved_at` drops the save writes it held after it.
pub fn retract_held_save_writes(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    if let Some(mut held) = world.get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>() {
        held.retract_room(room, saved_at);
    }
}

/// A room replay presents the save's flags, switches and boss rows as of
/// each replayed tick, and puts the live values back after (`None`).
pub fn present_save_for_replay(world: &mut bevy::prelude::World, tick: Option<u64>) {
    use ambition_platformer2d_shared_tangle::lifecycle::{HeldSaveWrites, RoomReplay, SaveBit};
    let room = world.get_resource::<RoomReplay>().map(|replay| replay.room);
    world.resource_scope(|world, mut held: bevy::prelude::Mut<HeldSaveWrites>| {
        let Some(mut save) = world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>() else { return };
        let values = match tick {
            Some(tick) => held.present_as_of(room, tick, |bit| save_bit(save.data(), bit)),
            None => held.live_values(),
        };
        for (bit, on) in values {
            if save_bit(save.data(), &bit) == on {
                continue;
            }
            match bit {
                SaveBit::Flag(id) | SaveBit::CheckpointFlag(id) => save.data_mut().set_flag(id, on),
                SaveBit::Switch(id) => save.data_mut().set_switch(id, on),
                SaveBit::BossCleared { placement, .. } => set_boss_cleared(save.data_mut(), &placement, on),
            }
        }
    });
}

/// Structured quest events from gameplay (NPC talked, item collected, etc.).
///
/// Where rooms rewind alone, an event from an act in a room is held until
/// that tick is confirmed ([`HeldQuestEvents`]), as a room's flag write is.
pub fn apply_quest_effects(
    mut effects: ReplayMessageReader<QuestAdvanceRequested>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    held: Option<ResMut<HeldQuestEvents>>,
    islands: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands>>,
) {
    let mut held = held.filter(|_| islands.is_some());
    for effect in effects.read() {
        match (effect.1, held.as_deref_mut()) {
            (Some((room, tick)), Some(held)) => held.0.push((
                ambition_platformer2d_shared_tangle::lifecycle::RoomWrite {
                    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal(room),
                    tick,
                },
                effect.0.clone(),
            )),
            _ => quests.push_event(effect.0.clone()),
        }
    }
}

/// Quest events from acts in rooms that rewind alone, held until their tick
/// is confirmed (CW3), in the order queued. Not rollback state: under one
/// rollback authority nothing is held.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct HeldQuestEvents(
    Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, ambition_persistence::quest::QuestAdvanceEvent)>,
);

impl HeldQuestEvents {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A rewind of `room` to `saved_at` drops the quest events it held after it.
pub fn retract_held_quest_events(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    if let Some(mut held) = world.get_resource_mut::<HeldQuestEvents>() {
        held.0.retain(|(written, _)| !written.retracted_by(room, saved_at));
    }
}

/// Switch activations are gameplay events too. The activation is already
/// typed by the LDtk-to-ECS spawn path (see [`ambition_platformer2d_interaction::switches::SwitchFeature`]),
/// so this consumer just forwards it to the encounter queue and emits the
/// click SFX.
pub fn apply_switch_effects(
    mut effects: ReplayMessageReader<SwitchActivated>,
    mut switch_activations: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<
        ambition_platformer2d_interaction::switches::SwitchActivationQueue,
    >,
    mut sfx: ambition_sfx::SfxWriter,
) {
    for effect in effects.read() {
        switch_activations
            .0
            .push(ambition_platformer2d_interaction::switches::QueuedSwitchActivation {
                subject: effect.subject.clone(),
                activation: effect.activation.clone(),
                room: effect.room,
            });
        sfx.in_space(ambition_vfx::sfx_space(effect.room)).write(ambition_sfx::SfxMessage::Play {
            id: ambition_sfx::ids::WORLD_SWITCH_TOGGLE,
            emitter: (effect.pos).into(),
        });
    }
}

/// Standalone audio-only gameplay events. Presentation-shaped cues with richer
/// semantics should use their own typed messages; this reader only handles
/// bare SFX requests.
pub fn apply_gameplay_sfx_effects(
    mut effects: ReplayMessageReader<GameplaySfxRequested>,
    mut sfx: ambition_sfx::SfxWriter,
) {
    for effect in effects.read() {
        sfx.in_space(ambition_vfx::sfx_space(effect.room)).write(ambition_sfx::SfxMessage::Play {
            id: effect.id,
            emitter: (effect.pos).into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;

    #[test]
    fn gameplay_effect_messages_remain_typed() {
        let flag = SetFlagsRequested {
            changes: vec![("flag".into(), true)],
            reply: None,
            written: None,
        };
        let quest = QuestAdvanceRequested::new(
            ambition_persistence::quest::QuestAdvanceEvent::NpcTalked("guide".into()),
        );
        let switch = SwitchActivated {
            subject: None,
            activation: ambition_platformer2d_interaction::switches::SwitchActivation {
                id: "goblin_encounter".into(),
                action: "ResetEncounter".into(),
                target_encounter: "goblin_encounter".into(),
            },
            pos: ae::Vec2::new(1.0, 2.0),
            room: None,
        };
        let sfx = GameplaySfxRequested {
            id: ambition_sfx::ids::PLAYER_DAMAGE,
            pos: ae::Vec2::new(5.0, 6.0),
            room: None,
        };

        assert!(flag.changes[0].1);
        assert!(matches!(
            quest.0,
            ambition_persistence::quest::QuestAdvanceEvent::NpcTalked(_)
        ));
        assert_eq!(switch.pos, ae::Vec2::new(1.0, 2.0));
        assert_eq!(sfx.pos, ae::Vec2::new(5.0, 6.0));
    }
}
