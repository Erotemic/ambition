//! Menu and file requests use the command catalog on the simulation tick.
use ambition_platformer2d::{
    platformer::{host_intents::HostIntentWriter, lifecycle::NetworkMenuPause},
    rollback::RollbackSessionOwnership,
    settings_menu::system::TriggerRow,
};
use bevy::{ecs::system::SystemParam, prelude::*};

#[derive(Resource, Default)]
pub(super) struct DeveloperTriggers {
    pub(super) rows: std::sync::Arc<[TriggerRow]>,
}

use ambition_platformer2d::authored_logic::AskedLine;

#[derive(SystemParam)]
pub(super) struct AskLine<'w, 's> {
    writer: Option<HostIntentWriter<'w, 's, AskedLine>>,
    rollback: Option<Res<'w, RollbackSessionOwnership>>,
    network: Option<Res<'w, NetworkMenuPause>>,
}

fn remote(network: Option<&NetworkMenuPause>, rollback: Option<&RollbackSessionOwnership>) -> bool {
    network.is_some() || rollback.is_some_and(|session| session.has_remote_peers())
}

impl AskLine<'_, '_> {
    pub(super) fn choose(&mut self, menu: &DeveloperTriggers, index: usize) -> bool {
        menu.rows.get(index).is_some_and(|row| row.refusal.is_none() && self.ask(&row.line))
    }

    fn ask(&mut self, line: &str) -> bool {
        if remote(self.network.as_deref(), self.rollback.as_deref()) {
            warn!("Only a local session can run a developer command.");
            return false;
        }
        let Some(writer) = &mut self.writer else {
            return false;
        };
        writer.write(AskedLine(line.into()));
        true
    }
}

#[cfg(feature = "dev_tools")]
pub(crate) use enabled::install;

#[cfg(feature = "dev_tools")]
mod enabled {
    use super::*;
    use ambition_content::developer_triggers::DeveloperLines;
    use ambition_platformer2d::{
        authored_logic::{AuthoredAsk, CommandCatalog, ConditionCatalog, ConditionOutcome, PreparedCondition},
        inventory_ui::InventoryUiState,
        runtime::story_requests::initiator,
    };

    #[derive(Resource, Default)]
    struct List(Vec<(TriggerRow, Option<PreparedCondition>)>);

    fn prepare(
        lines: Option<Res<DeveloperLines>>,
        commands: Option<Res<CommandCatalog>>,
        questions: Option<Res<ConditionCatalog>>,
        mut list: ResMut<List>,
    ) {
        let (Some(lines), Some(commands), Some(questions)) = (lines, commands, questions) else {
            return;
        };
        if !lines.is_changed()
            && !commands.is_changed()
            && !questions.is_changed()
            && !list.is_added()
        {
            return;
        }
        list.0 = lines
            .0
            .iter()
            .map(|line| {
                let result = commands.prepare_line(&line.line).and_then(|_| {
                    line.when
                        .as_deref()
                        .map(|when| questions.prepare_line(when))
                        .transpose()
                });
                let (refusal, when) = match result {
                    Ok(when) => (None, when),
                    Err(error) => {
                        warn!("Cannot prepare {}: {error}", line.line);
                        (Some(error.to_string()), None)
                    }
                };
                (
                    TriggerRow {
                        label: format!("{} / {}", line.group, line.label),
                        line: line.line.clone(),
                        refusal,
                    },
                    when,
                )
            })
            .collect();
    }

    fn refresh(world: &mut World) {
        let (roles, room) = initiator(world);
        let shared = remote(world.get_resource(), world.get_resource());
        let Some(questions) = world.get_resource::<ConditionCatalog>() else {
            return;
        };
        let list = world.resource::<List>();
        let current = world.resource::<DeveloperTriggers>();
        let reason = |row: &TriggerRow, when: &Option<PreparedCondition>| {
            if shared {
                return Some("Only available in local play.".into());
            }
            let Some(test) = when else {
                return row.refusal.clone();
            };
            let test = match test.bound(&roles) {
                Ok(test) => test,
                Err(reason) => return Some(reason),
            };
            match questions.ask(
                world,
                &test,
                room,
                &AuthoredAsk::new("developer", row.line.as_str()),
            ) {
                ConditionOutcome::Satisfied => None,
                ConditionOutcome::NotSatisfied(why) => Some(why.observed),
                ConditionOutcome::Unanswerable(reason) => Some(reason),
            }
        };
        let mut next = None;
        for (index, (row, when)) in list.0.iter().enumerate() {
            let refusal = reason(row, when);
            if current.rows.get(index).is_none_or(|old| {
                old.line != row.line || old.label != row.label || old.refusal != refusal
            }) {
                let rows = next.get_or_insert_with(|| current.rows.to_vec());
                let updated = TriggerRow {
                    refusal,
                    ..row.clone()
                };
                if index == rows.len() {
                    rows.push(updated)
                } else {
                    rows[index] = updated
                }
            }
        }
        if next.is_some() || current.rows.len() != list.0.len() {
            let mut rows = next.unwrap_or_else(|| current.rows.to_vec());
            rows.truncate(list.0.len());
            world.resource_mut::<DeveloperTriggers>().rows = rows.into();
        }
    }

    fn request(
        time: Res<Time<Real>>,
        dir: Res<crate::dev::DevRequestDir>,
        mut next: Local<f64>,
        mut ask: AskLine,
    ) {
        if time.elapsed_secs_f64() < *next {
            return;
        }
        *next = time.elapsed_secs_f64() + 0.25;
        #[derive(serde::Deserialize)]
        struct Request {
            line: String,
        }
        let path = dir.0.join("story_line.json");
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        let Ok(request) = serde_json::from_slice::<Request>(&bytes) else {
            return;
        };
        if std::fs::remove_file(path).is_ok() {
            ask.ask(&request.line);
        }
    }

    pub(crate) fn install(app: &mut App) {
        app.init_resource::<List>()
            .init_resource::<DeveloperTriggers>()
            .add_systems(
                Update,
                (
                    request,
                    prepare,
                    refresh
                        .run_if(|ui: Query<&InventoryUiState>| ui.iter().any(|menu| menu.visible)),
                )
                    .chain(),
            );
    }
}
