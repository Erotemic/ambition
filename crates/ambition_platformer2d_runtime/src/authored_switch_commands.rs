//! Runs commands authored directly on `Switch` entities.
//!
//! `on_activate` text is prepared once against the published `CommandCatalog`; the simulation
//! stores only the validated command id and prepared arguments. The cache is derived from the
//! active room and LDtk project and therefore contains no rollback cursor or program counter.
//! When a switch activates, the system requests its prepared command through the shared authored
//! command runner.

use std::collections::BTreeMap;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredAsk, AuthoredCommandSet, CommandCatalog, ConditionCatalog, PreparedCommand, PreparedCondition,
    RunAuthoredCommand,
};

/// The authored field a `Switch` spells its verb in.
///
/// optional by design: the switches that arm an encounter, reset a fight or
/// drive a sand sim carry none, and must keep working.
pub const ON_ACTIVATE_FIELD: &str = "on_activate";

/// One authored switch that names a verb: its activation id and the line it
/// authored.
///
/// pure text at this stage on purpose. Reading the level and validating
/// against the catalog are two different failures with two different fixes, and
/// keeping them apart is what lets the LDtk walk stay a pure function testable
/// without an ECS — the good part inherited from the sibling system.
#[derive(Clone, Debug, PartialEq)]
pub struct AuthoredSwitchCommand {
    pub switch_id: String,
    pub line: String,
    /// The condition a press must satisfy to run `line`.
    pub requires: Option<String>,
    /// The verb for a press that does not satisfy it.
    pub otherwise: Option<String>,
}

/// A switch's prepared verbs. A switch with a `requires` is a panel that wants
/// a credential: the condition selects which of the two verbs a press runs.
#[derive(Clone, Debug)]
pub struct SwitchVerbs {
    pub call: PreparedCommand,
    pub requires: Option<PreparedCondition>,
    pub otherwise: Option<PreparedCommand>,
}

/// Every `Switch` in `room` that authors an `on_activate`.
pub fn authored_switch_commands(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
) -> Vec<AuthoredSwitchCommand> {
    room.switch_commands
        .iter()
        .map(|command| AuthoredSwitchCommand {
            switch_id: command.switch_id.trim().to_string(),
            line: command.line.clone(),
            requires: command.requires.clone(),
            otherwise: command.otherwise.clone(),
        })
        .collect()
}

/// The active room's prepared switch verbs.
///
/// derived, not rollback state — see the module header. and the values
/// inside it cannot be edited by anything that holds it: a
/// [`PreparedCommand`] has no mutator at all, so the only thing a `ResMut` can
/// do is replace the whole room's set with another validated one.
#[derive(Resource, Default)]
pub struct AuthoredSwitchCommands {
    /// Each live room's prepared verbs: by the id of the room it
    /// instantiates, then by switch id. Every live room has an entry, also
    /// one with no verb (OW1 cut 7b).
    rooms: BTreeMap<String, BTreeMap<String, SwitchVerbs>>,
}

impl AuthoredSwitchCommands {
    /// The verb switch `switch_id` of room `room_id` asks for, if it
    /// authored one that prepared.
    pub fn get(&self, room_id: &str, switch_id: &str) -> Option<&SwitchVerbs> {
        self.rooms.get(room_id)?.get(switch_id)
    }

    pub fn len(&self) -> usize {
        self.rooms.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Prepare every live room's authored switch verbs. (sim)
///
/// Refreshes when either input moves. a line that does not prepare is
/// dropped with a warning naming the switch — the alternative is a switch that
/// silently does nothing, which is how an author spends an afternoon on a typo.
pub fn prepare_authored_switch_commands(
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    catalog: Option<Res<CommandCatalog>>,
    conditions: Option<Res<ConditionCatalog>>,
    mut prepared: ResMut<AuthoredSwitchCommands>,
) {
    let Some(catalog) = catalog else {
        return;
    };
    // Every live room's switches work, so with two live rooms each has its
    // verbs (OW1 cut 7b).
    let live: BTreeMap<String, ambition_platformer2d_world::rooms::LiveRoomDefinition> = rooms
        .live_definitions()
        .map(|definition| (definition.id().to_string(), definition.clone()))
        .collect();
    // It watched `ActiveLdtkProject:is_changed`; the command lines come off the room set now,
    // so that is what has to be watched — a hot reload that rebuilds rooms under an UNCHANGED
    // room id would otherwise keep serving prepared calls from content that is no longer
    // loaded, which is the case the old signal existed for.
    let rooms_changed = rooms.is_changed();
    let stale = !prepared.rooms.keys().eq(live.keys());
    if !rooms_changed && !stale {
        return;
    }

    prepared.rooms.clear();
    for (room_id, definition) in live {
        let calls = prepared.rooms.entry(room_id.clone()).or_default();
        for AuthoredSwitchCommand { switch_id, line, requires, otherwise } in authored_switch_commands(definition.spec()) {
            // A half-prepared panel is dropped whole. Without its condition it
            // would open for everybody.
            let verbs = (|| -> Result<SwitchVerbs, String> {
                Ok(SwitchVerbs {
                    call: catalog.prepare_line(&line).map_err(|error| error.to_string())?,
                    requires: requires
                        .map(|when| match conditions.as_deref() {
                            Some(conditions) => conditions.prepare_line(&when).map_err(|error| error.to_string()),
                            None => Err("no domain has published any condition".to_string()),
                        })
                        .transpose()?,
                    otherwise: otherwise
                        .map(|line| catalog.prepare_line(&line).map_err(|error| error.to_string()))
                        .transpose()?,
                })
            })();
            match verbs {
                Ok(verbs) => {
                    calls.insert(switch_id, verbs);
                }
                Err(error) => warn!(
                    target: "crate::world::authored_switch_commands",
                    "switch `{switch_id}` in room `{room_id}` authors an \
                     `{ON_ACTIVATE_FIELD}` this composition cannot perform: {error}",
                ),
            }
        }
    }
}

/// Ask for the verb an activated switch authored. (sim)
///
/// it reads rather than drains, unlike the authored-command dispatcher:
/// `SwitchActivated` has other consumers (the encounter reset path, the sand
/// sim) and a drain here would eat their facts. The cursor is `Local` state a
/// rewind does not restore, which is the shape the content system this replaces
/// already had — and the channel is cleared on rollback, which bounds it.
///
/// A panel with a `requires` asks its condition at the press, in this system,
/// so the answer is that of the tick of the press.
pub fn request_authored_switch_commands(
    world: &mut World,
    inputs: &mut bevy::ecs::system::SystemState<(
        Res<AuthoredSwitchCommands>,
        ambition_platformer2d_world::rooms::LiveRoomSpecs,
        ReplayMessageReader<ambition_platformer2d_interaction::switches::SwitchActivated>,
    )>,
) {
    let presses: Vec<_> = {
        let Ok((prepared, rooms, mut activations)) = inputs.get_mut(world) else {
            return;
        };
        activations
            .read()
            .filter_map(|activation| {
                // The verb the switch's own room authored: two live rooms can
                // hold switches with one id.
                let definition = rooms.definition_named(activation.room)?;
                let room_id = rooms.rooms().spec(definition).id.as_str();
                let id = activation.activation.id.as_str();
                Some((id.to_string(), activation.room, prepared.get(room_id, id)?.clone()))
            })
            .collect()
    };
    for (id, room, verbs) in presses {
        let ask = AuthoredAsk::new("switch", id.as_str());
        let allowed = verbs.requires.as_ref().is_none_or(|when| {
            world
                .get_resource::<ConditionCatalog>()
                .is_some_and(|conditions| conditions.ask(world, when, &ask).is_satisfied())
        });
        let Some(call) = (if allowed { Some(&verbs.call) } else { verbs.otherwise.as_ref() }) else {
            continue;
        };
        // Asked in the switch's own live room.
        world.write_message(RunAuthoredCommand::prepared(call, ask).in_room(room));
    }
}

/// Installs the store and its two systems.
///
/// it publishes no command, the same separation every other participant in
/// this contract keeps: this is a consumer of whatever the installed domains
/// published, and it names none of them.
pub struct AuthoredSwitchCommandPlugin;

impl Plugin for AuthoredSwitchCommandPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;

        let sim = app.sim_schedule();
        app.init_resource::<AuthoredSwitchCommands>().add_systems(
            sim,
            (
                prepare_authored_switch_commands,
                request_authored_switch_commands,
            )
                .chain()
                // both pins are real and both are needed. `SwitchActivated`
                // is written in `FeatureInteraction`; the dispatcher that
                // performs the request runs in `AuthoredCommandSet`, which is
                // pinned only after `CoreSimulation` and before
                // `GameplayEffects` — so without the first pin an activation
                // could miss its own frame, and without the second the request
                // would wait for the next one. Both sets live in this schedule,
                // so neither is the silently-vacuous cross-schedule kind.
                .after(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureInteraction)
                .before(AuthoredCommandSet),
        );
    }
}

#[cfg(test)]
mod tests;
