//! Conversation-domain plugin registration and schedule ownership.
//!
//! Conversation owns its state, messages, and systems. Cross-domain ordering uses shared schedule
//! vocabulary; narrative input payloads remain installed by the domain that owns each payload.

use bevy::prelude::{App, IntoScheduleConfigs, Plugin, Update};

use ambition_platformer2d_shared_tangle::schedule::{FeatureInteractionSet, SimScheduleExt as _};

use super::authority::ActiveConversation;
use super::hold::project_conversation_hold;
use super::ledger::NarrativeInputPlugin;
use super::rules::{
    break_dialogue_on_hit_or_separation, interrupt_a_conversation_on_a_threat, pass_the_talk_to_the_next_room, ConversationCutBark,
};
use super::ui_bridge::{
    a_conversation_is_live, a_conversation_is_live_or_shown, close_conversation_on_narrative_end,
    project_the_dialog_ui_from_the_conversation, publish_the_narrative_end, ConversationEnded,
};

/// Installs conversation-owned state, messages, and systems.
/// Cross-domain order is expressed through the shared feature-interaction schedule sets.
pub struct ConversationPlugin;

/// The set of the dialogue capability's per-tick work: it runs only where the
/// active room's game uses dialogue.
const DIALOGUE: ambition_platformer2d_shared_tangle::capability::CapabilitySet =
    ambition_platformer2d_shared_tangle::capability::CapabilitySet(
        ambition_platformer2d_shared_tangle::capability::Capability::Dialogue,
    );

impl Plugin for ConversationPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        app.configure_sets(sim, ConversationSimulation.run_if(conversation_room_is_running));

        // Conversation authority is simulation state; its UI projection is presentation state.
        app.init_resource::<ActiveConversation>();
        // A conversation belongs to the session that opened it. Its
        // participants are despawned with that session, and the next one must
        // not begin with this state in its first snapshot or input declaration.
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<crate::ConversationDomain>(app);
        app.init_resource::<crate::ui_bridge::PresentedConversation>();
        // The conversation's changes, dated in their room, so a room that
        // rewinds puts back the conversation it had (ISL-1b). Logged at the
        // tail of the tick, after every writer, and not only where dialogue
        // is a capability: a room crossing closes a conversation too.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<super::rooms::ConversationsInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.conversations_in_rooms",
            super::rooms::retract_room_conversations,
        );
        app.add_systems(
            sim,
            super::rooms::log_conversation_changes_in_rooms
                .in_set(ConversationSimulation)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureViewSync),
        );
        app.init_resource::<crate::NarrativeMusicRequest>();
        // This domain owns the cut-bark channel even though another domain consumes it.
        app.add_message::<ConversationCutBark>();
        // Narrative input is external to rollback state; the ledger replays the same stamped input
        // on resimulation. Conversation installs only payloads it owns.
        app.add_plugins(NarrativeInputPlugin::<ConversationEnded>::default());
        #[cfg(feature = "ui")]
        app.add_observer(super::membership::record_voice);
        app.add_plugins(NarrativeInputPlugin::<super::membership::SelectVoice>::default());
        app.add_systems(
            sim,
            super::membership::select_voice
                .in_set(ConversationSimulation)
                .run_if(ambition_platformer2d_core::a_message_waits::<super::membership::SelectVoice>)
                .in_set(FeatureInteractionSet::NarrativeIntake)
                .in_set(DIALOGUE),
        );

        // Conversation owns the authored-command narrative writer; the lower execution layer cannot
        // depend upward on this ledger.
        app.add_plugins(NarrativeInputPlugin::<
            ambition_authored_logic::RunAuthoredCommand,
        >::default());

        // Projection must run before completion detection: a newly opened runner is inactive until
        // projection starts it. The chain is internal to conversation and stays in `Update`.
        app.add_systems(
            Update,
            (
                project_the_dialog_ui_from_the_conversation
                    .before(ambition_dialog::DialogFrameSet::Input),
                publish_the_narrative_end,
            )
                .chain()
                .run_if(a_conversation_is_live_or_shown)
                .in_set(DIALOGUE),
        );

        // Simulation systems join the shared feature-interaction phases they depend on.
        app.add_systems(
            sim,
            close_conversation_on_narrative_end
                .in_set(ConversationSimulation)
                .run_if(ambition_platformer2d_core::a_message_waits::<ConversationEnded>)
                .in_set(FeatureInteractionSet::NarrativeIntake)
                .in_set(DIALOGUE),
        );
        // Who is in the conversation: authored joins and leaves, a threat
        // breaking in, then the continuity rule over every member.
        {
            use ambition_authored_logic::{PublishCommand, PublishCondition};
            app.publish_condition(super::membership::has_descriptor(), super::membership::has);
            app.publish_command(super::membership::join_descriptor(), super::membership::join);
            app.publish_command(super::membership::leave_descriptor(), super::membership::leave);
        }
        app.init_resource::<ambition_dialog::DialogueNodeIndex>();
        app.add_systems(
            sim,
            (pass_the_talk_to_the_next_room, interrupt_a_conversation_on_a_threat, break_dialogue_on_hit_or_separation)
                .chain()
                .run_if(a_conversation_is_live)
                .in_set(ConversationSimulation)
                .in_set(FeatureInteractionSet::Continuity)
                .in_set(DIALOGUE),
        );
        app.add_systems(
            sim,
            project_conversation_hold
                .in_set(ConversationSimulation)
                .run_if(super::hold::a_hold_is_owed)
                .in_set(FeatureInteractionSet::HoldProjection)
                .in_set(DIALOGUE),
        );
    }
}

#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ConversationSimulation;

fn conversation_room_is_running(
    conversation: bevy::prelude::Res<ActiveConversation>,
    replay: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    rooms: bevy::prelude::Query<
        &ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance,
        bevy::ecs::query::Allow<bevy::ecs::entity_disabling::Disabled>,
    >,
) -> bool {
    let Some(replay) = replay else { return true };
    // Every live conversation's room must be the one replaying: a pass over
    // the conversations must not touch another room's talk during a replay.
    conversation.conversations().all(|live| {
        replay.allows(live.initiator.or(live.talker).and_then(|body| rooms.get(body).ok()).map(|room| room.0))
    })
}
