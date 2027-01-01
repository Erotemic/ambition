//! Translate room entries and ask quest questions in the live world.

use bevy::prelude::*;

/// Push a `RoomEntered` quest event for each room the session entered on this
/// tick ([`RoomEntries`]: once per room id, as it becomes live; none during a
/// room replay).
///
/// [`RoomEntries`]: ambition_platformer2d_world::rooms::RoomEntries
pub fn push_room_entered_quest_events(
    entries: ambition_platformer2d_world::rooms::RoomEntriesRef,
    mut registry: ResMut<ambition_persistence::quest::QuestRegistry>,
) {
    for entry in entries.entered() {
        registry.push_event(ambition_persistence::quest::QuestAdvanceEvent::RoomEntered(
            entry.id.clone(),
        ));
    }
}

use ambition_authored_logic::{
    AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionOutcome, PreparedCondition,
};
use ambition_persistence::{
    quest::{QuestRegistry, QuestState, QuestStepCondition},
    save::AmbitionGameSave,
};
use std::collections::HashMap;

fn active_line(state: &QuestState) -> Option<&str> {
    match &state.current_step()?.condition {
        QuestStepCondition::When(line) if state.is_active() => Some(line),
        _ => None,
    }
}

pub(crate) fn has_questions(registry: Res<QuestRegistry>, mut active: Local<bool>) -> bool {
    if registry.is_changed() {
        *active = registry
            .quests
            .values()
            .any(|state| active_line(state).is_some());
    }
    *active
}

fn prepare(catalog: &ConditionCatalog, line: &str) -> Result<PreparedCondition, String> {
    let question = catalog
        .prepare_line(line)
        .map_err(|error| error.to_string())?;
    for (_, args) in question.questions() {
        for arg in args {
            if let AuthoredArg::Role(role) = arg {
                return Err(format!("quests bind no roles. Replace @{role} with a name"));
            }
        }
    }
    Ok(question)
}

/// Ask all active steps before a quest can change the answer for another quest.
pub(crate) fn satisfied_steps(
    world: &World,
    mut cache: Local<HashMap<String, Option<PreparedCondition>>>,
) -> Vec<String> {
    let Some(catalog) = world.get_resource::<ConditionCatalog>() else {
        warn_once!("Active quest steps need a condition catalog");
        return Vec::new();
    };
    let mut satisfied = Vec::new();
    for (id, state) in &world.resource::<QuestRegistry>().quests {
        let Some(line) = active_line(state) else {
            continue;
        };
        if !cache.contains_key(line) {
            let question = prepare(catalog, line)
                .map_err(|error| {
                    warn!(
                        "Quest {id}, step {} cannot ask {line:?}. {error}",
                        state.step
                    );
                })
                .ok();
            cache.insert(line.to_owned(), question);
        }
        let Some(question) = &cache[line] else {
            continue;
        };
        let answer = catalog.ask(
            world,
            question,
            None,
            &AuthoredAsk::new("quest", id.as_str()),
        );
        if matches!(answer, ConditionOutcome::Satisfied) {
            satisfied.push(id.clone());
        }
    }
    satisfied
}

pub(crate) fn apply_answers(
    In(ids): In<Vec<String>>,
    mut registry: ResMut<QuestRegistry>,
    mut save: ResMut<AmbitionGameSave>,
) {
    for id in ids {
        let Some(state) = registry.quests.get_mut(&id) else {
            continue;
        };
        if state.try_advance_if(|step| matches!(step, QuestStepCondition::When(_))) {
            save.data_mut()
                .set_quest(&id, state.progression, state.step);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_authored_logic::{ConditionDescriptor, ConditionId, PublishCondition};
    use ambition_persistence::{
        quest::{QuestSpec, QuestStepSpec},
        save_data::PersistedQuestState,
    };

    #[test]
    fn a_live_question_advances_once_per_tick_only_on_a_definite_yes() {
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<QuestRegistry>()
            .add_systems(
                Update,
                satisfied_steps.pipe(apply_answers).run_if(has_questions),
            );
        app.publish_condition(
            crate::world_facts::flag_set_descriptor(),
            crate::world_facts::flag_set,
        );
        app.publish_condition(
            ConditionDescriptor {
                id: ConditionId::new("test", "missing"),
                summary: "no answer",
                params: &[],
            },
            |_, _| ConditionOutcome::unanswerable("no witness"),
        );
        app.update();
        let mut registry = app.world_mut().resource_mut::<QuestRegistry>();
        for (id, line) in [
            ("report", "world.flag_set ready and not world.flag_set late"),
            ("wait", "not test.missing"),
        ] {
            let step = QuestStepSpec::new("Report", QuestStepCondition::When(line.into()));
            registry.ensure(QuestSpec::new(id, id, "", vec![step.clone(), step]));
            registry.start(id);
        }
        app.update();
        let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
        assert_eq!(
            save.data().quest("report"),
            (PersistedQuestState::NotStarted, 0)
        );
        save.data_mut().set_flag("ready", true);
        app.update();
        let save = app.world().resource::<AmbitionGameSave>();
        assert_eq!(
            save.data().quest("report"),
            (PersistedQuestState::InProgress, 1)
        );
        app.update();
        let save = app.world().resource::<AmbitionGameSave>();
        assert_eq!(
            save.data().quest("report"),
            (PersistedQuestState::Completed, 1)
        );
        assert_eq!(
            app.world().resource::<QuestRegistry>().quests["wait"].step,
            0
        );
    }
}
