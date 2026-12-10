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

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::platformer::authored_logic::{
    AuthoredAsk, AuthoredVerdict, AuthoredVerdictLog, CommandCatalog, ConditionCatalog, RunAuthoredCommand,
};

use super::{base, fixed_60hz_room_sim};

/// The simulation's fixed rate (`fixed_60hz_room_sim`).
const TICKS_PER_SECOND: f32 = 60.0;

pub struct Scenario {
    pub sim: Platformer2dSimHarness,
}

impl Scenario {
    /// The composed game in `room`, settled for ten ticks, with the verdict
    /// ring recording every command and question.
    pub fn in_room(room: &str) -> Self {
        let mut sim = fixed_60hz_room_sim(room);
        sim.step_n(base(), 10);
        sim.world_mut().insert_resource(AuthoredVerdictLog::default());
        Self { sim }
    }

    /// Run one authored command line, as a scene's `Command` beat does, and
    /// step one tick. `Err` carries the engine's refusal. A line that does not
    /// prepare is a broken scenario, not a refusal, and panics.
    pub fn run(&mut self, line: &str) -> Result<(), String> {
        let prepared = self
            .sim
            .world()
            .resource::<CommandCatalog>()
            .prepare_line(line)
            .unwrap_or_else(|problem| panic!("the scenario line `{line}` does not prepare: {problem}"));
        self.sim.world_mut().write_message(RunAuthoredCommand::prepared(&prepared, AuthoredAsk::new("scenario", line)));
        self.sim.step(base());
        let verdict = self.sim.world().resource::<AuthoredVerdictLog>().latest_run_of_id(prepared.id());
        match verdict.as_ref().and_then(|verdict| verdict.refusal()) {
            Some(why) => Err(why.to_string()),
            None if verdict.is_some() => Ok(()),
            None => Err(format!("`{line}` was requested and no domain ran it")),
        }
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
