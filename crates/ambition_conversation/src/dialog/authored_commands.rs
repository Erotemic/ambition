//! Generic Yarn bridge for authored engine commands.
//!
//! `<<command ...>>` resolves the command through [`CommandCatalog`] and records a
//! request in [`NarrativeInputLedger`](crate::NarrativeInputLedger). The Yarn
//! runner executes outside rollback simulation, so it never mutates gameplay state
//! directly. Yarn command arguments arrive as text and are parsed according to the
//! published descriptor. Raw Yarn strings cannot satisfy `ParamKind::Reference`;
//! a `ParamKind::Individual` parameter takes a character id or a role the
//! conversation binds (`@talker`, `@initiator`).

use bevy::prelude::*;
use bevy_yarnspinner::prelude::DialogueRunner;

use ambition_authored_logic::{
    AuthoredArg, CommandCatalog, commands::PublishedCommand, CommandId, ParamKind, ParamSpec,
    RunAuthoredCommand,
};

use crate::ledger::NarrativeInputWriter;

/// The name authored `.yarn` content spells this verb.
pub const YARN_COMMAND_NAME: &str = "command";

/// How many arguments one authored call may carry after the id.
///
/// a limit of this file, not of Yarn — see the header. Stated as a
/// constant so the refusal message and the tuple below cannot disagree. Five
/// is the longest published verb (`actor.travel_to`: who, room, place,
/// brain, arrival fact).
pub const MAX_AUTHORED_ARGS: usize = 5;

/// Install the one generic command verb on a freshly built runner.
///
/// Pushed into [`ambition_dialog::YarnContentBindings`] beside the condition
/// verb. the mirror argument is unused, for the same reason it is unused
/// there: nothing here reads a projection of the world.
pub fn install_command_binding(
    commands: &mut Commands,
    runner: &mut DialogueRunner,
    _mirror: &ambition_dialog::YarnStateMirror,
) {
    let run = commands.register_system(request_authored_command);
    runner.commands_mut().add_command(YARN_COMMAND_NAME, run);
}

/// `<<command "domain.verb" arg…>>` — ask whichever domain published the verb.
///
/// every refusal is a `warn!` and nothing happening. A Yarn command has no
/// return value, so there is nowhere for an outcome to go; the alternative to
/// logging is a silent no-op, which is how an author spends an afternoon on a
/// typo.
fn request_authored_command(
    In((raw_id, a0, a1, a2, a3, a4)): In<(
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    )>,
    mut commands: DialogueCommands,
) {
    commands.request(&raw_id, [a0, a1, a2, a3, a4]);
}

/// Short dialogue words and the generic command share the same role binding and ledger.
#[derive(bevy::ecs::system::SystemParam)]
pub struct DialogueCommands<'w, 's> {
    catalog: Option<Res<'w, CommandCatalog>>,
    conversation: crate::RunnerConversation<'w, 's>,
    narrative: NarrativeInputWriter<'w, 's, RunAuthoredCommand>,
}

impl DialogueCommands<'_, '_> {
    pub fn ask<const N: usize>(&mut self, id: &str, args: [String; N]) {
        const {
            assert!(N <= MAX_AUTHORED_ARGS);
        }
        let mut args = args.into_iter();
        self.request(id, std::array::from_fn(|_| args.next()));
    }

    fn request(&mut self, raw_id: &str, authored: [Option<String>; MAX_AUTHORED_ARGS]) {
        let conversation = &self.conversation;
        let catalog = self.catalog.as_deref();
        // The runner fired it, so it is its conversation's.
        let node = conversation
            .live()
            .map(|live| live.instance.node().to_string());
        let Some(id) = CommandId::parse(raw_id) else {
            warn!(
                target: "crate::dialog::authored_commands",
                "command({raw_id:?}, …): not a `domain.verb` id; nothing was asked for",
            );
            return;
        };
        let Some(catalog) = catalog else {
            warn!(
                target: "crate::dialog::authored_commands",
                "command({raw_id:?}, …): no domain in this composition has published \
                 any command, so there is nothing to ask for",
            );
            return;
        };
        // an unpublished id is refused HERE rather than passed through, which
        // is the opposite of what the condition verb does — and the difference is
        // the ledger. A condition's refusal is produced by the catalog at the moment
        // it is asked, so passing through gets the catalog's own better message. A
        // command's request is stamped for a FUTURE tick, so passing an unpublished
        // id through would log the refusal a tick later, out of any authored
        // context, with no line number and no conversation.
        let Some(descriptor) = catalog.describe(&id) else {
            warn!(
                target: "crate::dialog::authored_commands",
                "command({raw_id:?}, …): no such command is published; the installed \
                 engine knows {} others",
                catalog.len(),
            );
            return;
        };
        let instance = conversation.live().map(|live| &live.instance);
        let roles = crate::dialog::conversation_roles(instance);
        // The command runs for the room the conversation opened in, as a scene's
        // commands run for the scene's room.
        let room = instance
            .and_then(|instance| instance.room())
            .map(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal);
        match prepare_arguments(descriptor, &authored).and_then(|args| roles.bind_args(&args)) {
            Ok(args) => {
                let mut request = RunAuthoredCommand::new(
                    id,
                    args,
                    // ⭐ STAMPED AT THE REQUEST, not at the pump: by the time
                    // `run_requested_authored_commands` drains the channel every
                    // requester looks the same. The node is the source an author can
                    // find in a script.
                    ambition_authored_logic::AuthoredAsk::new(
                        "dialogue",
                        node.unwrap_or_else(|| "<no live conversation>".to_string()),
                    ),
                )
                .in_room(room);
                request.caller = instance.and_then(|live| live.initiator()).map(|id| {
                    ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(
                        id.clone(),
                        room,
                    )
                });
                use ambition_input::InputOwner;
                request.seat = match conversation.input_owner() {
                    Some(InputOwner::Participant(id)) => Some(id.slot()),
                    Some(InputOwner::Primary) => {
                        Some(ambition_input::ParticipantId::PRIMARY.slot())
                    }
                    Some(InputOwner::AllParticipants) | None => None,
                };
                self.narrative.write(request);
            }
            Err(refusal) => warn!(
                target: "crate::dialog::authored_commands",
                "command({raw_id:?}, …) was refused: {refusal}",
            ),
        }
    }
}

/// Turn the authored text into the [`AuthoredArg`]s the published descriptor
/// declares, or refuse with a reason an author can act on.
///
/// the descriptor decides the kind; the authored text only has to fit.
/// See the module header: Yarn hands a command its parameters untyped, so there
/// is no value-side type to infer from even if inferring were a good idea.
fn prepare_arguments(
    descriptor: &PublishedCommand,
    authored: &[Option<String>; MAX_AUTHORED_ARGS],
) -> Result<Vec<AuthoredArg>, String> {
    let given = authored.iter().filter(|slot| slot.is_some()).count();
    if descriptor.params.len() > MAX_AUTHORED_ARGS {
        return Err(format!(
            "`{}` takes {} arguments; authored dialogue's `command` verb can \
             carry at most {MAX_AUTHORED_ARGS}",
            descriptor.id,
            descriptor.params.len(),
        ));
    }
    if given != descriptor.params.len() {
        return Err(format!(
            "`{}` takes {} argument(s) ({}), got {given}",
            descriptor.id,
            descriptor.params.len(),
            descriptor
                .params
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ));
    }
    descriptor
        .params
        .iter()
        .zip(authored.iter().flatten())
        .map(|(param, text)| prepare_one(&descriptor.id, param, text))
        .collect()
}

/// ⭐⭐ ONE REFUSAL OF ITS OWN, then the SHARED conversion.
///
/// The Name / Number / Truth arms used to be a byte-identical copy of
/// `authored_logic::prepared`'s — comment included — which made two authorities
/// on what `true` means. That is precisely the accident the Truth arm's comment
/// warns about, one layer up: a fifth spelling accepted on one road and not the
/// other, and nothing to say which was right.
///
/// ⛔ THE REFERENCE ARM STAYS HERE because it is not a conversion, it is a
/// CAPABILITY statement about this surface: Yarn hands a command its parameters
/// as quoted text and a quoted string is not an identity, so authored dialogue
/// refuses references in its own words rather than borrowing a message written
/// for a road that can mint them.
fn prepare_one(id: &CommandId, param: &ParamSpec<String>, text: &str) -> Result<AuthoredArg, String> {
    if matches!(param.kind, ParamKind::Reference) {
        return Err(crate::dialog::reference_is_not_authorable_by_dialogue(
            id.as_str(),
            &param.name,
        ));
    }
    ambition_authored_logic::prepare_authored_arg(id.as_str(), param, text)
}

#[cfg(test)]
mod tests;
