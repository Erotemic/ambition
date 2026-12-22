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

/// A command line a scenario asked for its result ([`Scenario::ask`]).
pub struct Asked {
    line: String,
    /// The room root it was asked from, whose mailbox holds the answer.
    caller: bevy::prelude::Entity,
    ticket: ambition_platformer2d::extension::sdk::action::ActionTicket,
}

pub struct Scenario {
    pub sim: Platformer2dSimHarness,
    /// The last request number [`Scenario::result_of`] used.
    requests: u32,
}

impl Scenario {
    /// The composed game in `room`, settled for ten ticks, with the verdict
    /// ring recording every command and question.
    pub fn in_room(room: &str) -> Self {
        Self::with_options(fixed_60hz_room_options(room))
    }

    /// [`Scenario::in_room`] in Garrett's workshop, with the first scene
    /// behind it. That scene ends in his questions, and this harness has no
    /// input that answers a conversation.
    pub fn in_the_workshop_after_the_first_scene() -> Self {
        let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
        save.set_flag("intro_wake_seen", true);
        Self::with_options(fixed_60hz_room_options("intro_wake_room").with_save(save))
    }

    /// [`Scenario::in_room`] under GGRS's sync test: every tick is rewound
    /// and simulated again, and a tick whose second run differs fails the
    /// step. Drive it with [`Scenario::play`]: a scene runs inside the
    /// simulation, where a rewind replays it, and a command or cancellation
    /// sent from outside would not be.
    pub fn rewinding_in_room(room: &str) -> Self {
        Self::with_options(fixed_60hz_room_options(room).with_sync_test_rollback_settings(4, 10))
    }

    fn with_options(options: ambition_app::Platformer2dSimHarnessOptions) -> Self {
        let asker = std::env::temp_dir().join(format!("ambition_scenario_asker_{}.rhai", std::process::id()));
        std::fs::write(&asker, ASKER).expect("the scenario's asker module is written");
        let mut sim = Platformer2dSimHarness::new_with_options(options.with_extension_module_files(vec![asker]))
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
    /// `story_command` with a reply does, and step until the owning domain
    /// settles it, for at most `seconds` ([`Scenario::ask`],
    /// [`Scenario::until_answered`]).
    pub fn result_of(&mut self, line: &str, seconds: f32) -> Result<String, String> {
        let asked = self.ask(line);
        self.until_answered(&asked, seconds)
    }

    /// Ask one authored command line for its result, from the scenario room's
    /// root as the module [`ASKER`], without stepping: the command runs in
    /// the next tick, and the scenario may go on acting while it runs (a fight
    /// that ends when its foe is beaten, a walk while the room changes).
    pub fn ask(&mut self, line: &str) -> Asked {
        use ambition_platformer2d::extension::sdk::action::ReplyTo;
        use ambition_platformer2d::platformer::action_results::begin_action;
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
        Asked { line: line.to_owned(), caller, ticket: reply.ticket }
    }

    /// Play a scene in the scenario's room, as a room's entry script does,
    /// without stepping: `scene` is a script's body in the authors' own RON
    /// (`(beats: [...])`, with `roles` when it binds any).
    pub fn play(&mut self, scene: &str) {
        use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneRuntime, CutsceneScript};
        use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
        use bevy::prelude::With;
        let world = self.sim.world_mut();
        let room = world
            .query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>()
            .iter(world)
            .next()
            .expect("the scenario's room is live")
            .ordinal();
        let script = CutsceneScript::composed("scenario", scene)
            .unwrap_or_else(|problem| panic!("the scenario's scene does not compose: {problem}"));
        world.insert_resource(ActiveCutscene::playing(CutsceneRuntime::new(script), Some(room)));
        // Under the sync test the scene begins a new baseline, as a room's
        // entry script begins one when the room is built; a rewind would
        // otherwise go back to before it was set playing.
        self.sim.rebase_rollback_history().expect("the sync test restarts over the playing scene");
    }

    /// Cancel `asked`'s work, as a script's `cancel_action` does, without
    /// stepping: `Ok` when its native owner stopped it (its ticket is answered
    /// `canceled`, after it gave back what the work held), `Err` with the
    /// refusal's code (`cancel_already_terminal` when it answered first,
    /// `cancel_application_started` when its irreversible part happened,
    /// `cancel_owner_refused` when it goes on by itself,
    /// `cancel_work_not_held` when its owner holds no such work). Stopping to
    /// wait is not this: the work goes on.
    pub fn cancel(&mut self, asked: &Asked) -> Result<(), &'static str> {
        use ambition_platformer2d::platformer::action_results::cancel_action;
        cancel_action(self.sim.world_mut(), asked.caller, &asked.ticket).map_err(|refusal| refusal.code())
    }

    /// The answer to `asked`, once its owner has settled it: `Ok` carries the
    /// code of an applied or completed command; `Err` names the stage, code
    /// and message of any other ending. `None` while it runs.
    pub fn answer(&self, asked: &Asked) -> Option<Result<String, String>> {
        use ambition_platformer2d::extension::sdk::action::ActionStage;
        use ambition_platformer2d::platformer::action_results::ActionMailbox;
        let row = self.sim.world().get::<ActionMailbox>(asked.caller).and_then(|mailbox| {
            mailbox.history().entries.into_iter().find(|row| row.result.ticket == asked.ticket && row.result.terminal)
        })?;
        Some(match row.result.stage {
            ActionStage::Applied | ActionStage::Completed => Ok(row.result.code),
            stage => Err(format!("`{}` ended {stage:?} `{}`: {}", asked.line, row.result.code, row.result.message)),
        })
    }

    /// Step until `asked` is answered, for at most `seconds`; as
    /// [`Scenario::answer`], or `Err` naming the results seen and the
    /// commands refused when none came.
    pub fn until_answered(&mut self, asked: &Asked, seconds: f32) -> Result<String, String> {
        use ambition_platformer2d::platformer::action_results::ActionMailbox;
        let limit = (seconds * TICKS_PER_SECOND).ceil() as u32;
        for _ in 0..=limit {
            if let Some(answer) = self.answer(asked) {
                return answer;
            }
            self.sim.step(base());
        }
        if let Some(answer) = self.answer(asked) {
            return answer;
        }
        let seen: Vec<String> = self.sim.world().get::<ActionMailbox>(asked.caller).map_or_else(Vec::new, |mailbox| {
            mailbox
                .history()
                .entries
                .into_iter()
                .filter(|row| row.result.ticket == asked.ticket)
                .map(|row| format!("{:?} `{}`", row.result.stage, row.result.code))
                .collect()
        });
        Err(format!("`{}` was not settled within {seconds} s (results: {seen:?}). {}", asked.line, self.refusals()))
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
        self.condition(line).0
    }

    /// Step until the condition line holds, for at most `seconds` of
    /// simulation. `Ok` carries the ticks it took; `Err` names the condition's
    /// last reason and the commands refused since the scenario began.
    pub fn until(&mut self, line: &str, seconds: f32) -> Result<u32, String> {
        let limit = (seconds * TICKS_PER_SECOND).ceil() as u32;
        for tick in 0..=limit {
            let (held, why) = self.condition(line);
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

    fn condition(&self, line: &str) -> (bool, String) {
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
