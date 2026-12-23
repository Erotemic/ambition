//! Poker in the world: a story sits the player down at a table, and reads
//! how it went.
//!
//! `poker.sit <table>` opens a table of `assets/data/tables.ron` over the
//! game. While the player sits, the world holds still (a cutscene mode: no
//! simulation, no gameplay input). When the session is over and the table
//! closes, the world goes on, and the story's flags say what happened:
//! `poker.<table>.played`, and one of `poker.<table>.won`, `.lost` or
//! `.left`. `poker.leave` gets the player up from the table.
//!
//! A Yarn line sits the player down with `<<command "poker.sit" "wet_whistle">>`,
//! a Rhai script with `this.command("poker.sit wet_whistle")`.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d::combat::events::SetFlagsRequested;
use ambition_platformer2d::input::participant::{context_priority, ContextClaim, InputContextId};
use ambition_platformer2d::input::{InputParticipant, ParticipantContexts};
use ambition_platformer2d::platformer::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec, PublishCommand,
};
use ambition_platformer2d::platformer::schedule::GameMode;
use bevy::prelude::*;
use bevy_poker::core::{Seat, SessionEnd, Stakes};
use bevy_poker::{PokerCommand, PokerSession, PokerSessionFinished, PokerSessionSpec};

use crate::skin::PendingTable;
use serde::Deserialize;

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use bevy_poker::SeatKind;

use crate::tables::{character, session_seed, DEFAULT_AVATAR, PLAYER_SEAT};

/// A table a story can open.
#[derive(Clone, Debug, Deserialize)]
pub struct TableDef {
    pub id: String,
    pub name: String,
    pub characters: Vec<String>,
    pub stakes: (u32, u32),
    pub stack: u32,
    #[serde(default)]
    pub max_hands: Option<u32>,
    #[serde(default)]
    pub target: Option<u32>,
}

/// Every table, from `assets/data/tables.ron`.
#[derive(Resource, Clone, Debug)]
pub struct PokerTables(pub Vec<TableDef>);

impl PokerTables {
    pub fn load() -> Self {
        Self(ron::from_str(include_str!("../assets/data/tables.ron")).expect("tables.ron parses"))
    }

    pub fn get(&self, id: &str) -> Option<&TableDef> {
        self.0.iter().find(|t| t.id == id)
    }
}

impl TableDef {
    /// The session: the player, drawn as the character it is playing as
    /// (`playing_as`; Scout if that one does not play cards), and the table's
    /// characters without that one: a character does not sit across from
    /// itself.
    pub fn spec(&self, seed: u64, playing_as: Option<&str>, catalog: &CharacterCatalog) -> PokerSessionSpec {
        let avatar = playing_as.and_then(character).or_else(|| character(DEFAULT_AVATAR)).expect("Scout plays cards");
        let mut seats = vec![avatar.seat(catalog, SeatKind::Human, self.stack)];
        for id in self.characters.iter().filter(|id| id.as_str() != avatar.id) {
            let Some(c) = character(id) else {
                warn!("poker: table {} names {id}, who does not play cards", self.id);
                continue;
            };
            seats.push(c.seat(catalog, SeatKind::Computer((c.personality)()), self.stack));
        }
        let mut spec = PokerSessionSpec::new(seats, Stakes { small_blind: self.stakes.0, big_blind: self.stakes.1 }, seed);
        spec.limits.max_hands = self.max_hands;
        spec.limits.hero_target = self.target;
        spec
    }
}

/// The table a story opened, while it is open, and the player's place at it.
#[derive(Resource, Default, Debug)]
pub struct SeatedInWorld {
    pub table: Option<String>,
    pub seat: Seat,
    pub stack: u32,
}

const TABLE: ParamSpec = ParamSpec { name: "table", kind: ParamKind::Name, summary: "the table's id in the poker tables data" };

pub(crate) fn publish(app: &mut App) {
    use ambition_platformer2d::platformer::host_intents::HostIntentPlugin;
    // The table closes in Update, outside the rewinding schedule: its flags
    // enter the simulation on a stamped tick, so a rewind across that tick
    // sets them again.
    if !app.is_plugin_added::<HostIntentPlugin<SetFlagsRequested>>() {
        app.add_plugins(HostIntentPlugin::<SetFlagsRequested>::default());
    }
    app.insert_resource(PokerTables::load());
    app.init_resource::<SeatedInWorld>();
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("poker", "sit"),
            summary: "sit the player down at a poker table over the game; the flags poker.<table>.won, .lost or .left say how it went",
            params: &[TABLE],
        },
        sit,
    );
    app.publish_command(
        CommandDescriptor { id: CommandId::new("poker", "leave"), summary: "get the player up from the poker table after this hand", params: &[] },
        leave,
    );
}

fn sit(world: &mut World, args: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    let Some(id) = args[0].as_name() else {
        return CommandOutcome::refused("`table` must be a name");
    };
    let Some(def) = world.resource::<PokerTables>().get(id).cloned() else {
        let known: Vec<String> = world.resource::<PokerTables>().0.iter().map(|t| t.id.clone()).collect();
        return CommandOutcome::refused(format!("no poker table `{id}`; the tables are {known:?}"));
    };
    if world.contains_resource::<PokerSession>() || world.resource::<SeatedInWorld>().table.is_some() || world.resource::<PendingTable>().0.is_some() {
        return CommandOutcome::refused("the player is already at a poker table");
    }
    let playing_as = player_character(world);
    let spec = def.spec(session_seed(), playing_as.as_deref(), world.resource::<CharacterCatalog>());
    world.resource_mut::<PendingTable>().0 = Some(spec);
    *world.resource_mut::<SeatedInWorld>() = SeatedInWorld { table: Some(def.id.clone()), seat: PLAYER_SEAT, stack: def.stack };
    CommandOutcome::Done
}

/// The character the first player's body is.
fn player_character(world: &mut World) -> Option<String> {
    let mut bodies = world.query::<(&DrivingParticipant, &CharacterForm)>();
    bodies.iter(world).find(|(driver, _)| driver.0 == PlayerSlot(0)).map(|(_, form)| form.id().to_owned())
}

fn leave(world: &mut World, _: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    if !world.contains_resource::<PokerSession>() {
        return CommandOutcome::refused("the player is not at a poker table");
    }
    let seat = world.resource::<SeatedInWorld>().seat;
    world.write_message(PokerCommand::Leave { seat });
    CommandOutcome::Done
}

/// While the player sits at a story's table, the world holds still. Asked
/// every frame: a dialogue that ends after it sat the player down sets the
/// world playing again.
pub(crate) fn hold_the_world(
    seated: Res<SeatedInWorld>,
    mode: Option<Res<State<GameMode>>>,
    next: Option<ResMut<NextState<GameMode>>>,
) {
    let (Some(mode), Some(mut next)) = (mode, next) else { return };
    if seated.table.is_some() && *mode.get() != GameMode::Cutscene {
        next.set(GameMode::Cutscene);
    }
}

/// The table's input context. While a table is open it owns the local
/// players' input. Below the pause menu (a seated player pauses as anywhere
/// else), cutscenes and conversations (a story can speak at the table);
/// above gameplay.
pub const POKER_CONTEXT: InputContextId = InputContextId("poker");
const POKER_PRIORITY: i32 = context_priority::DIALOGUE - 10;

/// Claim the players' input while a table is open; give it back when it closes.
pub(crate) fn claim_input(session: Option<Res<PokerSession>>, mut participants: Query<&mut ParticipantContexts, With<InputParticipant>>) {
    let open = session.is_some();
    for mut contexts in &mut participants {
        // Touch the component only when the claim moves.
        if contexts.is_declared(POKER_CONTEXT) != open {
            contexts.sync(ContextClaim::capturing(POKER_CONTEXT, POKER_PRIORITY), open);
        }
    }
}

/// The table closed: record how it went and let the world go on.
pub(crate) fn stand_up(
    mut seated: ResMut<SeatedInWorld>,
    mut finished: MessageReader<PokerSessionFinished>,
    mut flags: ambition_platformer2d::platformer::host_intents::HostIntentWriter<SetFlagsRequested>,
    save: Option<Res<ambition_platformer2d::persistence::save::AmbitionGameSave>>,
    next: Option<ResMut<NextState<GameMode>>>,
) {
    let mut next = next;
    for done in finished.read() {
        let Some(table) = seated.table.take() else { continue };
        let ending = match &done.outcome {
            Some(outcome) => {
                let mine = seated.seat;
                let stack = outcome.stacks.get(mine).copied().unwrap_or(0);
                match outcome.end {
                    SessionEnd::Left { seat } if seat == mine => "left",
                    SessionEnd::TargetReached { seat } if seat == mine => "won",
                    SessionEnd::LastStanding { winner } if winner == mine => "won",
                    _ if stack > seated.stack => "won",
                    _ => "lost",
                }
            }
            None => "left",
        };
        let before = save.as_ref().map(|save| save.data().clone()).unwrap_or_default();
        let changes = ambition_platformer2d::persistence::story::activity_ended(&before, &format!("poker.{table}"), ending);
        info!("poker: the player stood up from {table}: {ending}");
        flags.write(SetFlagsRequested { changes, reply: None, written: None });
        if let Some(next) = next.as_mut() {
            next.set(GameMode::Playing);
        }
    }
}
