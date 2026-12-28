//! The conditions a script entry asks (`asks`): the engine's one
//! [`ConditionCatalog`], in the live room of the entry's subject.

use ambition_authored_logic::{
    AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionOutcome, PreparedCondition, RoleBindings,
};
use ambition_extension_host::{ConditionLines, PreparedLine};
use ambition_platformer2d_shared_tangle::lifecycle::object_scope_room;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

/// The role of the body that the entry runs for.
const SELF: &str = "self";

pub(crate) fn install(app: &mut App) {
    app.insert_resource(ConditionLines { prepare, room_of, answer });
}

fn prepare(world: &World, line: &str) -> Result<PreparedLine, String> {
    let catalog = world.get_resource::<ConditionCatalog>().ok_or("this game publishes no conditions")?;
    let question = catalog.prepare_line(line).map_err(|error| error.to_string())?;
    let mut of_subject = false;
    for (id, args) in question.questions() {
        for arg in args {
            match arg {
                AuthoredArg::Role(role) if role == SELF => of_subject = true,
                AuthoredArg::Role(role) => {
                    return Err(format!("{line:?}: `{id}`: a script binds `@{SELF}` only, not `@{role}`"));
                }
                _ => {}
            }
        }
    }
    Ok(PreparedLine { question: std::sync::Arc::new(question), of_subject })
}

fn room_of(world: &World, subject: Entity) -> Option<u32> {
    object_scope_room(world, subject).map(|room| room.ordinal())
}

fn answer(world: &World, line: &PreparedLine, subject: Entity, entry: &str) -> Option<bool> {
    let question = line.question.downcast_ref::<PreparedCondition>().expect("`prepare` made this line");
    let room = object_scope_room(world, subject);
    let bound;
    let question = if line.of_subject {
        let roles = RoleBindings::default().in_room(room).bind(SELF, world.get::<SimId>(subject)?.clone());
        bound = question.bound(&roles).ok()?;
        &bound
    } else {
        question
    };
    match world.get_resource::<ConditionCatalog>()?.ask(world, question, room, &AuthoredAsk::new("script", entry)) {
        ConditionOutcome::Satisfied => Some(true),
        ConditionOutcome::NotSatisfied(_) => Some(false),
        ConditionOutcome::Unanswerable(_) => None,
    }
}

#[cfg(test)]
mod tests;
