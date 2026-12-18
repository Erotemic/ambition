//! A session at the table: how a host starts one, the driver that advances
//! the table, the commands a player gives, and the result the host receives.

use std::sync::Arc;

use bevy::prelude::*;
use bevy_poker_core::{
    Chips, Decision, Observation, Personality, PersonalityStrategy, PlayerAction, PokerEvent, Seat, SeatConfig,
    SeatPlayer, SessionLimits, SessionOutcome, Stakes, Strategy, Table, TableConfig, TablePhase,
};

use crate::director::Director;
use crate::layout::TableLayout;
use crate::view::{Beat, TableView};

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

/// How the table is drawn ([`crate::PokerView::presentation`]).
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

/// Where the table renders, and from which seat.
#[derive(Clone, Copy, Debug)]
pub struct PokerView {
    /// The seat the table is drawn from: its cards face up, its corner
    /// near. `None`: a spectator's view.
    pub seat: Option<Seat>,
    /// The render layer every table entity is on.
    pub layer: usize,
    /// The table camera's order: above a host's own cameras when it draws over
    /// a paused game. A spatial table's 3D camera takes this order and the 2D
    /// overlay the next.
    pub camera_order: isize,
    pub presentation: TablePresentation,
}

impl Default for PokerView {
    fn default() -> Self {
        Self { seat: None, layer: 23, camera_order: 50, presentation: TablePresentation::Plane }
    }
}

/// Everything needed to sit down at a table.
#[derive(Clone, Debug)]
pub struct PokerSessionSpec {
    pub seats: Vec<SeatSpec>,
    pub stakes: Stakes,
    pub seed: u64,
    pub first_button: Option<Seat>,
    pub deals: Vec<bevy_poker_core::AuthoredDeal>,
    pub limits: SessionLimits,
    pub view: PokerView,
    /// `None`: the standard layout for the seat count.
    pub layout: Option<TableLayout>,
    /// Presentation speed, 1 = normal.
    pub speed: f32,
    /// Deal each hand when the last has been shown (else wait for
    /// [`PokerCommand::DealNext`]).
    pub auto_deal: bool,
}

impl PokerSessionSpec {
    /// A session viewed from its first hero's seat.
    pub fn new(seats: Vec<SeatSpec>, stakes: Stakes, seed: u64) -> Self {
        let mut spec = Self {
            seats,
            stakes,
            seed,
            first_button: None,
            deals: Vec::new(),
            limits: SessionLimits { end_when_heroes_bust: true, ..default() },
            view: PokerView::default(),
            layout: None,
            speed: 1.0,
            auto_deal: true,
        };
        spec.view.seat = spec.heroes().first().copied();
        spec
    }

    /// The seats the session is about: the human ones, and those on
    /// autopilot. The table's limits count these.
    pub fn heroes(&self) -> Vec<Seat> {
        (0..self.seats.len()).filter(|&s| matches!(self.seats[s].kind, SeatKind::Human | SeatKind::Autopilot(_))).collect()
    }

    pub fn table_config(&self) -> TableConfig {
        TableConfig {
            seats: self.seats.iter().map(|s| SeatConfig { name: s.name.clone(), stack: s.stack }).collect(),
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
pub struct StartPokerSession(pub PokerSessionSpec);

/// What a player (or a host on its behalf) tells the table. A command about
/// a seat names it: the table takes an action only from the seat whose turn
/// the presentation waits on.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum PokerCommand {
    /// A human seat's action at its turn.
    Act { seat: Seat, action: PlayerAction },
    /// The seat gets up: it folds at its next turn, and the session ends
    /// after this hand.
    Leave { seat: Seat },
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
}

/// A session has finished and its table is closed.
#[derive(Message, Clone, Debug)]
pub struct PokerSessionFinished {
    /// `None` when the table was closed before the session ended.
    pub outcome: Option<SessionOutcome>,
    pub heroes: Vec<Seat>,
    /// Every event of the session, complete (not hidden from the viewer).
    pub log: Vec<PokerEvent>,
}

/// The live session.
#[derive(Resource)]
pub struct PokerSession {
    pub table: Table,
    pub players: bevy_poker_core::Players,
    pub spec: PokerSessionSpec,
    /// Every event, complete.
    pub log: Vec<PokerEvent>,
    /// The host holds the next deal (a conversation between hands).
    pub hold_deal: bool,
    pub deal_asked: bool,
}

impl PokerSession {
    pub fn new(spec: PokerSessionSpec) -> Result<Self, bevy_poker_core::TableError> {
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

    /// Record events and queue them for presentation, hidden from the viewer
    /// as the view's seat requires.
    fn present(&mut self, director: &mut Director, events: Vec<PokerEvent>) {
        let seat = self.spec.view.seat;
        director.queue.extend(events.iter().map(|e| Beat::Event(e.visible_to(seat))));
        self.log.extend(events);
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
    session: Option<ResMut<PokerSession>>,
    mut director: ResMut<Director>,
    view: Res<TableView>,
    mut orders: MessageReader<PokerCommand>,
    mut clock: ResMut<crate::motion::PresentationClock>,
) {
    let Some(mut session) = session else {
        orders.clear();
        return;
    };
    let session = &mut *session;
    for order in orders.read() {
        match *order {
            PokerCommand::Act { seat, action } => {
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
            PokerCommand::Leave { seat } => match session.table.leave(seat) {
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
            PokerCommand::Skip => director.skipping = true,
            PokerCommand::SetSpeed(speed) => clock.speed = speed.clamp(0.1, 16.0),
            PokerCommand::DealNext => session.deal_asked = true,
            PokerCommand::Close => commands.queue(close_table),
            PokerCommand::ToggleFace { .. } => {}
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
    if *session.table.phase() == TablePhase::BetweenHands && director.idle() && !view.session_over.is_some() {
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
    let Some(session) = world.remove_resource::<PokerSession>() else { return };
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
    world.resource_mut::<Director>().queue.clear();
    *world.resource_mut::<Director>() = Director::default();
    *world.resource_mut::<TableView>() = TableView::default();
    #[cfg(feature = "spatial")]
    world.remove_resource::<crate::spatial::SpatialTable>();
    world.write_message(PokerSessionFinished { outcome, heroes: session.spec.heroes(), log: session.log });
}

/// A decision's record kept for reactions.
#[derive(Clone, Copy, Debug)]
pub struct SeatDecision {
    pub seat: Seat,
    pub decision: Decision,
}
