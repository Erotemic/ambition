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
    mut held: ambition_combat::events::FlagHold,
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
/// ([`ambition_combat::events::FlagHold`]): where rooms rewind alone, a write
/// from a room waits until its tick is confirmed ([`settle_held_flag_writes`]),
/// because a room may simulate that tick again and another room may act on
/// the flag meanwhile, which no undo could take back (CW3).
pub fn write_flag(
    save: &mut ambition_persistence::save::AmbitionGameSave,
    quests: &mut ambition_persistence::quest::QuestRegistry,
    hold: &mut ambition_combat::events::FlagHold,
    id: String,
    on: bool,
    written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
) {
    if let Some((id, on)) = hold.hold_or_apply(id, on, written) {
        ambition_persistence::quest::write_flag_caused_by(save, quests, id, on, None);
    }
}

/// Record each NPC provocation as the NPC's persisted-hostile flag, written
/// in the NPC's room like any flag a room's act sets ([`write_flag`]).
pub fn apply_npc_provocations(
    mut changes: ReplayMessageReader<ambition_persistence::npc_provocation::NpcProvocationChanged>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    mut held: ambition_combat::events::FlagHold,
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

/// At the end of a live tick: apply the held flag writes whose tick is
/// confirmed, in the order written, each with its quest advance, and keep
/// what each replaced for a replay of an earlier tick. Applied after the
/// tick's gameplay, so the flag is read from the next tick, live and in a
/// replay alike. No confirmed boundary (local play) confirms every tick.
///
/// An App whose world another App commits (a guest) settles its own save
/// the same way: no flag decision crosses the link, and the host settles
/// its save from the input it executes.
pub fn settle_held_flag_writes(
    mut held: ResMut<ambition_combat::events::HeldFlagWrites>,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    boundary: Option<Res<ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    tick: Res<ambition_time::SimTick>,
) {
    let now = tick.0;
    let settled = held.take_settled(now, |at| boundary.as_ref().is_none_or(|boundary| boundary.is_confirmed(at as i32)));
    for (id, on) in settled {
        held.note_replaced(now, id.clone(), save.data().flag(&id));
        ambition_persistence::quest::write_flag_caused_by(&mut save, &mut quests, id, on, None);
    }
}

/// A rewind of `room` to `saved_at` drops the flag writes it held after it.
pub fn retract_held_flag_writes(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    if let Some(mut held) = world.get_resource_mut::<ambition_combat::events::HeldFlagWrites>() {
        held.retract_room(room, saved_at);
    }
}

/// A room replay presents the save's flags as of each replayed tick, and
/// puts the live values back after (`None`).
pub fn present_flags_for_replay(world: &mut bevy::prelude::World, tick: Option<u64>) {
    world.resource_scope(|world, mut held: bevy::prelude::Mut<ambition_combat::events::HeldFlagWrites>| {
        let Some(mut save) = world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>() else { return };
        let values = match tick {
            Some(tick) => held.present_as_of(tick, |id| save.data().flag(id)),
            None => held.live_values(),
        };
        for (id, on) in values {
            if save.data().flag(&id) != on {
                save.data_mut().set_flag(id, on);
            }
        }
    });
}

/// Structured quest events from gameplay (NPC talked, item collected, etc.).
///
/// A caused event is queued under its cause, so a room rewind can retract it
/// ([`ambition_combat::events::QuestCausesInRooms`]); the causes no rewind
/// can reach any longer are forgotten here.
pub fn apply_quest_effects(
    mut effects: ReplayMessageReader<QuestAdvanceRequested>,
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    (causes, tick): (
        Option<ResMut<ambition_combat::events::QuestCausesInRooms>>,
        Option<Res<ambition_time::SimTick>>,
    ),
) {
    if let (Some(mut causes), Some(tick)) = (causes, tick) {
        for old in causes.prune(tick.0) {
            quests.forget_cause(&old);
        }
    }
    for effect in effects.read() {
        match &effect.1 {
            Some(cause) => quests.push_event_caused_by(effect.0.clone(), cause.clone()),
            None => quests.push_event(effect.0.clone()),
        }
    }
}

/// `room` rewinds to `saved_at`: put back the quest steps the events it
/// queued after that tick moved, except where a later event of the same
/// kind still stands (ISL-2d, [`ambition_combat::events::QuestCausesInRooms`]).
pub fn retract_room_quest_causes(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    let Some(taken) = world
        .get_resource_mut::<ambition_combat::events::QuestCausesInRooms>()
        .map(|mut causes| causes.retract_room(room, saved_at))
        .filter(|taken| !taken.is_empty())
    else {
        return;
    };
    world.resource_scope(|world, mut save: bevy::prelude::Mut<ambition_persistence::save::AmbitionGameSave>| {
        let mut quests = world.resource_mut::<ambition_persistence::quest::QuestRegistry>();
        for (cause, superseded) in taken {
            if superseded {
                quests.forget_cause(&cause);
                continue;
            }
            for quest in quests.retract_caused_by(&cause) {
                if let Some(state) = quests.get(&quest) {
                    save.data_mut().set_quest(&quest, state.progression, state.step);
                }
            }
        }
    });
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
