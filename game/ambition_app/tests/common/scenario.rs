//! A behavioral scenario in the authors' own words.
//!
//! A scenario boots the composed game in one named room and drives it with
//! the lines a scene, a room or a script would write: a command line
//! (`actor.fetch npc_companion_dog ground_blink runs_where_sent`) is prepared
//! against the installed catalog and requested on the same channel a scene's
//! `Command` beat uses, and a condition line (`actor.holds_item ...`) is asked
//! of the same catalog. Nothing is set by hand behind the admission under test.
//!
//! Each wait is bounded. A wait that runs out names the condition's last
//! reason and the commands the engine refused since the scenario began, so a
//! red scenario says whether the setup, the operation or the expectation
//! failed.

use ambition_app::{AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::platformer::authored_logic::{
    AuthoredAsk, AuthoredVerdict, AuthoredVerdictLog, CommandCatalog, ConditionCatalog, RunAuthoredCommand,
};

use super::{base, fixed_60hz_room_options};

/// The simulation's fixed rate (`fixed_60hz_room_options`).
const TICKS_PER_SECOND: f32 = 60.0;

/// The module a scenario asks for results as. An action's reply belongs to
/// a module entry, and a request from an entry no installed module declares
/// loses its reply authority at the next cut, as a script's does when its
/// module is removed. `ask` never runs: the scenario begins its requests
/// under that entry, as the module would.
const ASKER: &str = r#"
fn declare() {
    #{provider: "scenario", key: "asks", schemas: [], entries: [
        #{key: "ask", phase: "actor_think", trigger: #{port: "story_tick", selector: "unused_scenario_selector"}},
        #{key: "result", phase: "actor_think", trigger: #{port: "action_result", selector: "result"}}]}
}
fn ask() {}
fn result() {}
"#;

pub struct Scenario {
    pub sim: Platformer2dSimHarness,
    /// The last request number [`Scenario::result_of`] used.
    requests: u32,
}

impl Scenario {
    /// The composed game in `room`, settled for ten ticks, with the verdict
    /// ring recording every command and question.
    pub fn in_room(room: &str) -> Self {
        let asker = std::env::temp_dir().join(format!("ambition_scenario_asker_{}.rhai", std::process::id()));
        std::fs::write(&asker, ASKER).expect("the scenario's asker module is written");
        let mut sim = Platformer2dSimHarness::new_with_options(
            fixed_60hz_room_options(room).with_extension_module_files(vec![asker]),
        )
        .expect("Platformer2dSimHarness::new");
        sim.step_n(base(), 10);
        sim.world_mut().insert_resource(AuthoredVerdictLog::default());
        Self { sim, requests: 0 }
    }

    /// Run one authored command line, as a scene's `Command` beat does, and
    /// step one tick. `Err` carries the engine's refusal. A line that does not
    /// prepare is a broken scenario, not a refusal, and panics.
    pub fn run(&mut self, line: &str) -> Result<(), String> {
        let prepared = self.prepare(line);
        self.sim.world_mut().write_message(RunAuthoredCommand::prepared(&prepared, AuthoredAsk::new("scenario", line)));
        self.sim.step(base());
        let verdict = self.sim.world().resource::<AuthoredVerdictLog>().latest_run_of_id(prepared.id());
        match verdict.as_ref().and_then(|verdict| verdict.refusal()) {
            Some(why) => Err(why.to_string()),
            None if verdict.is_some() => Ok(()),
            None => Err(format!("`{line}` was requested and no domain ran it")),
        }
    }

    /// Run one authored command line asking for its result, as a script's
    /// `story_command` with a reply does, from the scenario room's root as
    /// the module [`ASKER`], and
    /// step until the owning domain settles it, for at most `seconds`. `Ok`
    /// carries the code of an applied or completed command; `Err` names the
    /// stage, code and message of any other ending, or that none came.
    pub fn result_of(&mut self, line: &str, seconds: f32) -> Result<String, String> {
        use ambition_platformer2d::extension::sdk::action::{ActionStage, ReplyTo};
        use ambition_platformer2d::platformer::action_results::{begin_action, ActionMailbox};
        use ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot;
        use bevy::prelude::{Entity, With};
        let prepared = self.prepare(line);
        self.requests += 1;
        let world = self.sim.world_mut();
        let caller = world
            .query_filtered::<Entity, With<RoomInstanceRoot>>()
            .iter(world)
            .next()
            .expect("the scenario's room is live");
        let asked = ReplyTo { request: self.requests, selector: "scenario::asks/result".into() };
        let reply = begin_action(world, caller, "scenario::asks/ask", "authored.command", Some(&asked), 0)
            .reply
            .expect("the room admits the scenario's request");
        world.write_message(
            RunAuthoredCommand::prepared(&prepared, AuthoredAsk::new("scenario", line)).with_reply(Some(reply.clone())),
        );
        let limit = (seconds * TICKS_PER_SECOND).ceil() as u32;
        for _ in 0..=limit {
            self.sim.step(base());
            let settled = self.sim.world().get::<ActionMailbox>(caller).and_then(|mailbox| {
                mailbox.history().entries.into_iter().find(|row| row.result.ticket == reply.ticket && row.result.terminal)
            });
            if let Some(row) = settled {
                return match row.result.stage {
                    ActionStage::Applied | ActionStage::Completed => Ok(row.result.code),
                    stage => Err(format!("`{line}` ended {stage:?} `{}`: {}", row.result.code, row.result.message)),
                };
            }
        }
        let seen: Vec<String> = self.sim.world().get::<ActionMailbox>(caller).map_or_else(Vec::new, |mailbox| {
            mailbox
                .history()
                .entries
                .into_iter()
                .filter(|row| row.result.ticket == reply.ticket)
                .map(|row| format!("{:?} `{}`", row.result.stage, row.result.code))
                .collect()
        });
        Err(format!("`{line}` was not settled within {seconds} s (results: {seen:?}). {}", self.refusals()))
    }

    fn prepare(&self, line: &str) -> ambition_platformer2d::platformer::authored_logic::PreparedCommand {
        self.sim
            .world()
            .resource::<CommandCatalog>()
            .prepare_line(line)
            .unwrap_or_else(|problem| panic!("the scenario line `{line}` does not prepare: {problem}"))
    }

    /// Whether the condition line holds now.
    pub fn holds(&self, line: &str) -> bool {
        self.ask(line).0
    }

    /// Step until the condition line holds, for at most `seconds` of
    /// simulation. `Ok` carries the ticks it took; `Err` names the condition's
    /// last reason and the commands refused since the scenario began.
    pub fn until(&mut self, line: &str, seconds: f32) -> Result<u32, String> {
        let limit = (seconds * TICKS_PER_SECOND).ceil() as u32;
        for tick in 0..=limit {
            let (held, why) = self.ask(line);
            if held {
                return Ok(tick);
            }
            if tick == limit {
                return Err(format!("`{line}` did not hold within {seconds} s: {why}. {}", self.refusals()));
            }
            self.sim.step(base());
        }
        unreachable!()
    }

    fn ask(&self, line: &str) -> (bool, String) {
        let world = self.sim.world();
        let catalog = world.resource::<ConditionCatalog>();
        let prepared = catalog
            .prepare_line(line)
            .unwrap_or_else(|problem| panic!("the scenario condition `{line}` does not prepare: {problem}"));
        let outcome = catalog.ask(world, &prepared, &AuthoredAsk::new("scenario", line));
        let why = outcome.why_not().map_or_else(|| format!("{outcome:?}"), |why| why.to_string());
        (outcome.is_satisfied(), why)
    }

    /// The commands the engine refused since the scenario began.
    fn refusals(&self) -> String {
        let refused: Vec<String> = self
            .sim
            .world()
            .resource::<AuthoredVerdictLog>()
            .recent()
            .into_iter()
            .filter_map(|verdict| match verdict {
                AuthoredVerdict::Ran(ran) => ran.refusal().map(|why| format!("{ran}: {why}")),
                AuthoredVerdict::Asked(_) => None,
            })
            .collect();
        if refused.is_empty() { "No command was refused.".into() } else { format!("Refused: {}", refused.join("; ")) }
    }
}
