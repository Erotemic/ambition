//! A session at the table: how a host starts one, the driver that advances
//! the table, the commands a player gives, and the result the host receives.

use std::sync::Arc;

use bevy::prelude::*;
use bevy_poker_core::{
    Chips, Decision, Observation, Personality, PersonalityStrategy, PlayerAction, PokerEvent, Seat, SeatConfig,
    SeatPlayer, SessionLimits, SessionOutcome, Stakes, Strategy, Table, TableConfig, TablePhase,
};

use crate::director::Director;
use crate::layout::{HeroCorner, TableLayout};
use crate::view::Beat;

/// Makes a fresh strategy for a seat. Shared, so a spec stays `Clone`.
pub type StrategyFactory = Arc<dyn Fn() -> Box<dyn Strategy> + Send + Sync>;

/// Who plays a seat.
#[derive(Clone)]
pub enum SeatKind {
    Human,
    Computer(Personality),
    Custom(StrategyFactory),
    /// A hero's seat played by the computer: a view drawn from it shows its
    /// cards, but nobody is asked to act. For showcases, attract modes and
    /// scenes the story plays out.
    Autopilot(StrategyFactory),
}

impl std::fmt::Debug for SeatKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeatKind::Human => write!(f, "Human"),
            SeatKind::Computer(p) => write!(f, "Computer({})", p.name),
            SeatKind::Custom(_) => write!(f, "Custom"),
            SeatKind::Autopilot(_) => write!(f, "Autopilot"),
        }
    }
}

/// How a seat is drawn. The plugin draws a medallion with the seat's initial;
/// a host may name its own presentation key (a character to draw), which its
/// own systems read from [`SeatPresenter`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PresenterSpec {
    #[default]
    Medallion,
    /// The host draws this seat; the key names what to draw.
    Host(String),
}

#[derive(Clone, Debug)]
pub struct SeatSpec {
    pub name: String,
    pub stack: Chips,
    pub kind: SeatKind,
    pub presenter: PresenterSpec,
    /// A tint for the seat's medallion and highlights.
    pub color: Color,
}

impl SeatSpec {
    pub fn computer(name: impl Into<String>, stack: Chips, personality: Personality) -> Self {
        Self { name: name.into(), stack, kind: SeatKind::Computer(personality), presenter: default(), color: Color::srgb(0.7, 0.5, 0.3) }
    }

    pub fn human(name: impl Into<String>, stack: Chips) -> Self {
        Self { name: name.into(), stack, kind: SeatKind::Human, presenter: default(), color: Color::srgb(0.5, 0.6, 0.8) }
    }

    pub fn presented_by(mut self, presenter: PresenterSpec) -> Self {
        self.presenter = presenter;
        self
    }

    pub fn tinted(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// How the table is drawn ([`crate::ViewSpec::presentation`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TablePresentation {
    /// Sprites in depth bands, one 2D camera.
    #[default]
    Plane,
    /// Cards at physical depths, under a perspective eye that drifts (the
    /// `spatial` feature; without it, the plane).
    /// `fov_degrees` is the vertical field of view.
    Perspective { fov_degrees: f32 },
    /// Cards at physical depths, under an orthographic camera: the 2D
    /// picture, with depth ordering.
    Orthographic,
}

impl TablePresentation {
    pub fn is_spatial(self) -> bool {
        !matches!(self, TablePresentation::Plane)
    }
}

/// One viewer of the table ([`crate::viewer`]): from which seat, where in the
/// window, on which render layer, and read from which devices.
#[derive(Clone, Debug)]
pub struct ViewSpec {
    /// The seat the table is drawn from: its cards face up, its corner
    /// near. `None`: a spectator, who sees every card dealt.
    pub seat: Option<Seat>,
    /// The render layer of everything drawn for this viewer: its own, so
    /// that no other viewer's camera draws it.
    pub layer: usize,
    /// The table camera's order: above a host's own cameras when it draws over
    /// a paused game. A spatial table's 3D camera takes this order and the 2D
    /// overlay the next. Each viewer needs orders of its own: two 3D
    /// cameras at one order in one window draw only one view.
    pub camera_order: isize,
    pub presentation: TablePresentation,
    /// Where in the window it draws.
    pub area: crate::viewer::ViewArea,
    /// Which near corner the seat's character sits at.
    pub corner: HeroCorner,
    /// A layout drawn as given at every view size. `None`: the layout is
    /// fitted to the view's size ([`TableLayout::for_view`]) from the seat
    /// count, `seat` and `corner`, and fitted again when the size changes.
    pub layout: Option<TableLayout>,
    /// The devices the plugin's reader reads for this viewer's seat.
    pub input: crate::input::TableInputSource,
    /// The seat's own cards rest face down, and show while its player holds
    /// the peek control ([`crate::peek`]): for a screen that players share.
    pub hold_to_peek: bool,
}

impl Default for ViewSpec {
    fn default() -> Self {
        Self {
            seat: None,
            layer: 23,
            camera_order: 50,
            presentation: TablePresentation::Plane,
            area: default(),
            corner: default(),
            layout: None,
            input: default(),
            hold_to_peek: false,
        }
    }
}

/// What is played at the table.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TableGame {
    #[default]
    Holdem,
    /// Each seat has a pile of cards and turns its top card up. The host runs
    /// the game and sends [`crate::view::PileBeat`]s. `turn_up` is the word on
    /// the one button.
    Piles { turn_up: String },
    /// Each seat holds a hand of cards, draws and throws. The host runs the
    /// game and sends a [`crate::hands::HandsView`] after each step.
    Hands,
}

/// How a player gets up from the table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WayOut {
    /// A button of the table, and its keys.
    #[default]
    LeaveButton,
    /// A menu of the host. The table has a button that asks for it
    /// ([`TableCommand::Menu`]).
    HostMenu,
}

/// Everything needed to sit down at a table.
#[derive(Clone, Debug)]
pub struct CardSessionSpec {
    pub seats: Vec<SeatSpec>,
    pub stakes: Stakes,
    pub seed: u64,
    pub first_button: Option<Seat>,
    pub deals: Vec<bevy_poker_core::AuthoredDeal>,
    pub limits: SessionLimits,
    /// Who sees the table. The first is the table's voice.
    pub viewers: Vec<ViewSpec>,
    /// Presentation speed, 1 = normal.
    pub speed: f32,
    /// Deal each hand when the last has been shown (else wait for
    /// [`TableCommand::DealNext`]).
    pub auto_deal: bool,
    /// The host runs the table and this plugin only shows it
    /// ([`CardSession::follow`]). The host reads the [`TableCommand`]s, and
    /// closes the table.
    pub followed: bool,
    /// The player can change the speed and skip an animation.
    pub paced: bool,
    pub game: TableGame,
    pub way_out: WayOut,
    /// The rules of the game, for a viewer who asks ([`crate::RulesView`]).
    pub rules: Vec<crate::rules::RulesPage>,
}

impl CardSessionSpec {
    /// A session with a viewer for each hero, side by side, each on its
    /// own layer (from 23) and cameras (from order 50). The first reads the
    /// keyboard and every pad; a host gives the others their devices. With
    /// no hero, one spectator.
    pub fn new(seats: Vec<SeatSpec>, stakes: Stakes, seed: u64) -> Self {
        let mut spec = Self {
            seats,
            stakes,
            seed,
            first_button: None,
            deals: Vec::new(),
            limits: SessionLimits { end_when_heroes_bust: true, ..default() },
            viewers: Vec::new(),
            speed: 1.0,
            auto_deal: true,
            followed: false,
            paced: true,
            game: TableGame::Holdem,
            way_out: WayOut::default(),
            rules: Vec::new(),
        };
        let heroes = spec.heroes();
        let seats: Vec<Option<Seat>> = if heroes.is_empty() { vec![None] } else { heroes.into_iter().map(Some).collect() };
        let count = seats.len();
        spec.viewers = seats
            .into_iter()
            .enumerate()
            .map(|(i, seat)| ViewSpec {
                seat,
                layer: 23 + i,
                camera_order: 50 + 2 * i as isize,
                area: crate::viewer::ViewArea::split(i, count),
                input: if i == 0 { default() } else { crate::input::TableInputSource::off() },
                ..default()
            })
            .collect();
        spec
    }

    /// The seats the session is about: the human ones, and those on
    /// autopilot. The table's limits count these.
    pub fn heroes(&self) -> Vec<Seat> {
        (0..self.seats.len()).filter(|&s| matches!(self.seats[s].kind, SeatKind::Human | SeatKind::Autopilot(_))).collect()
    }

    /// A table for a game of piles, which the host runs: a view for each of
    /// `heroes`. Each seat's `stack` is the cards in its pile.
    pub fn piles(seats: Vec<SeatSpec>, turn_up: impl Into<String>, seed: u64) -> Self {
        let mut spec = Self::new(seats, Stakes { small_blind: 1, big_blind: 2 }, seed);
        spec.followed = true;
        spec.game = TableGame::Piles { turn_up: turn_up.into() };
        spec
    }

    /// A table for a game of hands, which the host runs.
    pub fn hands(seats: Vec<SeatSpec>, seed: u64) -> Self {
        let mut spec = Self::new(seats, Stakes { small_blind: 1, big_blind: 2 }, seed);
        spec.followed = true;
        spec.game = TableGame::Hands;
        spec
    }

    pub fn table_config(&self) -> TableConfig {
        TableConfig {
            seats: self.seats.iter().map(|s| SeatConfig { name: s.name.clone(), stack: s.stack.max(1) }).collect(),
            stakes: self.stakes,
            seed: self.seed,
            first_button: self.first_button,
            deals: self.deals.clone(),
            limits: SessionLimits { heroes: self.heroes(), ..self.limits.clone() },
        }
    }
}

/// Ask the plugin to open a table.
#[derive(Message, Clone, Debug)]
pub struct StartCardSession(pub CardSessionSpec);

/// What a player (or a host on its behalf) tells the table. A command about
/// a seat names it: the table takes an action only from the seat whose turn
/// the presentation waits on.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum TableCommand {
    /// A human seat's action at its turn.
    Act { seat: Seat, action: PlayerAction },
    /// The seat gets up: it folds at its next turn, and the session ends
    /// after this hand.
    Leave { seat: Seat },
    /// The seat turns up its next card, in a game of piles.
    TurnUp { seat: Seat },
    /// The seat draws or throws, in a game of hands.
    Hand { seat: Seat, play: crate::hands::HandPlay },
    /// Present everything up to the next human turn at once.
    Skip,
    SetSpeed(f32),
    /// Deal the next hand (when the session does not deal by itself).
    DealNext,
    /// Close the table now and remove it, whatever its state.
    Close,
    /// Turn the seat's character's face set on or off (Scout's poker face:
    /// its visor dark). Only the picture changes: no seat sees another's
    /// face, as no seat sees another's cards.
    ToggleFace { seat: Seat },
    /// The seat's player asks for the host's menu ([`WayOut::HostMenu`]).
    /// The table does nothing.
    Menu { seat: Seat },
}

/// A session has finished and its table is closed.
#[derive(Message, Clone, Debug)]
pub struct CardSessionFinished {
    /// `None` when the table was closed before the session ended.
    pub outcome: Option<SessionOutcome>,
    pub heroes: Vec<Seat>,
    /// Every event of the session, complete (not hidden from the viewer).
    pub log: Vec<PokerEvent>,
}

/// The live session.
#[derive(Resource)]
pub struct CardSession {
    pub table: Table,
    pub players: bevy_poker_core::Players,
    pub spec: CardSessionSpec,
    /// Every event, complete.
    pub log: Vec<PokerEvent>,
    /// The host holds the next deal (a conversation between hands).
    pub hold_deal: bool,
    pub deal_asked: bool,
}

impl CardSession {
    pub fn new(spec: CardSessionSpec) -> Result<Self, bevy_poker_core::TableError> {
        let table = Table::new(spec.table_config())?;
        let players = bevy_poker_core::Players::new(
            spec.seed,
            spec.seats
                .iter()
                .map(|s| match &s.kind {
                    SeatKind::Human => SeatPlayer::Human,
                    SeatKind::Computer(p) => SeatPlayer::Computer(Box::new(PersonalityStrategy::new(p.clone()))),
                    SeatKind::Custom(make) | SeatKind::Autopilot(make) => SeatPlayer::Computer(make()),
                })
                .collect(),
        );
        Ok(Self { table, players, log: Vec::new(), hold_deal: false, deal_asked: false, spec })
    }

    /// Record events and queue them for presentation. Each viewer sees them
    /// as its seat may ([`Beat::visible_to`]).
    fn present(&mut self, director: &mut Director, events: Vec<PokerEvent>) {
        director.queue.extend(events.iter().cloned().map(Beat::Event));
        self.log.extend(events);
    }

    /// What the host's table did: `table` as it is now, and the beats that
    /// brought it here, in order. For a followed session.
    pub fn follow(&mut self, director: &mut Director, table: Table, beats: impl IntoIterator<Item = Beat>) {
        self.table = table;
        for beat in beats {
            if let Beat::Event(event) = &beat {
                self.log.push(event.clone());
            }
            director.queue.push_back(beat);
        }
    }

    /// Whether the presentation stops at a turn of `seat` until it is
    /// answered: a seat of this table's people, or in a followed session one
    /// that is watched here. Another machine shows its own people's turns.
    pub(crate) fn asks(&self, seat: Seat) -> bool {
        if self.spec.followed {
            return self.spec.viewers.iter().any(|viewer| viewer.seat == Some(seat));
        }
        self.players.is_human(seat) && !self.table.leaving(seat)
    }

    /// An observation of a seat, for a host's own uses (a hint, a tutorial).
    pub fn observe(&self, seat: Seat) -> Observation {
        Observation::of(&self.table, seat)
    }
}

/// The driver: deal when it is time, let computer seats act, and apply the
/// human's commands. The table runs ahead of the presentation; only the next
/// deal waits for the presentation to finish the hand before it.
pub(crate) fn drive(
    mut commands: Commands,
    session: Option<ResMut<CardSession>>,
    mut director: ResMut<Director>,
    mut orders: MessageReader<TableCommand>,
    mut clock: ResMut<crate::motion::PresentationClock>,
) {
    let Some(mut session) = session else {
        orders.clear();
        return;
    };
    let session = &mut *session;
    if session.spec.followed {
        for order in orders.read() {
            match *order {
                TableCommand::Skip => director.skipping = true,
                TableCommand::SetSpeed(speed) => clock.speed = speed.clamp(0.1, 16.0),
                _ => {}
            }
        }
        return;
    }
    for order in orders.read() {
        match *order {
            TableCommand::Act { seat, action } => {
                // Only at the turn the presentation has shown.
                if director.turn != Some(seat) || session.table.to_act() != Some(seat) {
                    continue;
                }
                match session.table.act(seat, action) {
                    Ok(events) => {
                        debug!("poker: seat {seat} chose {action:?}");
                        // The turn is answered: the director goes on to
                        // present the answer.
                        director.turn = None;
                        session.present(&mut director, events);
                    }
                    Err(error) => warn!("poker: the table refused {action:?} from seat {seat}: {error}"),
                }
            }
            TableCommand::Leave { seat } => match session.table.leave(seat) {
                Ok(events) => {
                    // Leaving folds a hand the seat was to act in: the turn
                    // is answered.
                    if director.turn == Some(seat) {
                        director.turn = None;
                    }
                    session.present(&mut director, events);
                }
                Err(error) => warn!("poker: seat {seat} could not leave: {error}"),
            },
            TableCommand::Skip => director.skipping = true,
            TableCommand::SetSpeed(speed) => clock.speed = speed.clamp(0.1, 16.0),
            TableCommand::DealNext => session.deal_asked = true,
            TableCommand::Close => commands.queue(close_table),
            TableCommand::ToggleFace { .. } | TableCommand::TurnUp { .. } | TableCommand::Hand { .. } | TableCommand::Menu { .. } => {}
        }
    }
    // Computer seats act at once: their thinking is a beat, not a delay. A
    // human seat's turn waits for its command (the table folds a seat that
    // is getting up by itself).
    for _ in 0..64 {
        let TablePhase::Acting { seat } = session.table.phase().clone() else { break };
        if session.players.is_human(seat) {
            break;
        }
        let Some(decision) = session.players.decide(&session.table, seat) else { break };
        director.queue.push_back(Beat::Think { seat, decision });
        match session.table.act(seat, decision.action) {
            Ok(events) => session.present(&mut director, events),
            Err(error) => {
                error!("poker: seat {seat} chose an illegal action {:?}: {error}", decision.action);
                break;
            }
        }
    }
    if *session.table.phase() == TablePhase::BetweenHands && director.idle() {
        let may_deal = (session.spec.auto_deal && !session.hold_deal) || session.deal_asked;
        if may_deal {
            session.deal_asked = false;
            match session.table.start_hand() {
                Ok(events) => session.present(&mut director, events),
                Err(error) => error!("poker: could not deal: {error}"),
            }
        }
    }
}

/// Remove the table and tell the host.
pub fn close_table(world: &mut World) {
    let Some(session) = world.remove_resource::<CardSession>() else { return };
    let outcome = match session.table.phase() {
        TablePhase::Over(outcome) => Some(outcome.clone()),
        _ => None,
    };
    let owned: Vec<Entity> = world.query_filtered::<Entity, With<crate::TableOwned>>().iter(world).collect();
    for entity in owned {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    *world.resource_mut::<Director>() = Director::default();
    world.write_message(CardSessionFinished { outcome, heroes: session.spec.heroes(), log: session.log });
}

/// A decision's record kept for reactions.
#[derive(Clone, Copy, Debug)]
pub struct SeatDecision {
    pub seat: Seat,
    pub decision: Decision,
}
