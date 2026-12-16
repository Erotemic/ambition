//! The lift's panel: go to a floor, or find a room.
//!
//! The panel (the switch [`LIFT_PANEL`] in the lift's cabin) opens this
//! keypad for the seat whose body pressed it. The keypad is local state of
//! one seat ([`HotelExpress`]). GO asks the lift for a floor
//! ([`LiftRequested`], a host intent); the simulation answers it
//! ([`super::lift::HotelLift::answer`]) and the panel shows the answer. The
//! lift never goes to a door: it stops at the floor, and the player walks.
//!
//! Two modes: **Floor** and **Room** (a room number
//! from 1; the lift goes to its floor and the panel says which door it is).
//! The Ground key asks for floor 0, and CLEAR removes every
//! digit, so no player deletes a thousand digits one by one.
//!
//! The keypad belongs to the body that pressed the panel, in the cabin as it
//! was then (its live identity names the cabin's instance): it closes when
//! that body leaves the cabin, dies, is no longer the seat's or no longer
//! holds the panel, so no keypad left open sends the lift from somewhere
//! else. The simulation checks the same thing again: it answers only the
//! body that holds the panel ([`super::lift::HotelLift::holder`]). One keypad
//! is open at a time, the holder's: a press on a held panel opens nothing.
//! A keypad that closes lets the panel go ([`LiftPanelReleased`]).
//!
//! While the journey the keypad asked for is under way, the keypad is folded
//! into a travel bar and reads only Back or Close (which close it; the
//! journey goes on). Digits, the cursor and GO are not read.
//!
//! Input, one road for every device:
//!
//! - the menu keys and the d-pad move the cursor on the keypad, select
//!   presses the key under it, and back removes the last digit, then closes;
//! - the keyboard's digit keys type digits, and then the cursor goes to GO,
//!   so Enter sends;
//! - a mouse or a finger presses a key (the presentation queues the press in
//!   [`ExpressPresses`]);
//! - the page buttons and a mouse wheel scroll the number display, so a
//!   player can read every digit of a long number on a small screen.

use ambition_persistence::save::AmbitionGameSave;
use bevy::prelude::*;

use super::lift::{HotelLift, LiftAnswer, LiftPanelReleased, LiftRequested};
use super::number::{abbreviate, FloorIndex, RoomNumber, MAX_ROOM_NUMBER_DIGITS};
use super::source::{authored, GIRDLE_ROOM};

const GIRDLE_NUMBER_KNOWN: &str = "hotel_girdle_number_known";

/// The input context of the open keypad: it takes the seat's input from
/// gameplay and dialogue, below the pause menu.
pub const HOTEL_EXPRESS_CONTEXT: ambition_input::participant::InputContextId =
    ambition_input::participant::InputContextId("hotel_express");
/// The claim priority: the gate terminal's (above dialogue, below pause).
pub const HOTEL_EXPRESS_PRIORITY: i32 = crate::gate_terminal::GATE_TERMINAL_PRIORITY;

/// How many digits one line of the number display shows.
pub const DIGITS_PER_LINE: usize = 24;

/// One key of the keypad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpressKey {
    Digit(u8),
    /// Remove the last digit.
    Delete,
    /// Remove every digit.
    Clear,
    /// Change between going to a floor and finding a room.
    Mode,
    /// Ask for floor 0.
    Ground,
    /// Enter the room number on Hylbert's note.
    Note,
    /// Ask the lift for the floor (or the room's floor) entered.
    Go,
    /// Put the floor the lift stands at (in Room mode, the room sought, or
    /// the first room of that floor) in the display: a long number near it
    /// is then a few keys away.
    Here,
    Close,
}

/// The keypad's keys, row by row, as a telephone's. A key named in two
/// columns of a row is one wide key.
const KEYPAD: [[ExpressKey; 3]; 6] = {
    use ExpressKey::*;
    [
        [Digit(1), Digit(2), Digit(3)],
        [Digit(4), Digit(5), Digit(6)],
        [Digit(7), Digit(8), Digit(9)],
        [Delete, Digit(0), Go],
        [Mode, Clear, Ground],
        [Here, Close, Close],
    ]
};

/// Where GO is on [`KEYPAD`].
pub const GO_AT: (usize, usize) = (3, 2);

/// What the digits name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PanelMode {
    /// A floor number, from 0.
    #[default]
    Floor,
    /// A room number, from 1: the lift goes to its floor.
    Room,
}

/// What GO asks the lift for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiftAsk {
    pub to: FloorIndex,
    /// The room to find on that floor, in Room mode.
    pub sought: Option<RoomNumber>,
}

impl LiftAsk {
    /// The floor of `room`, and the room to find on it.
    pub fn room(room: RoomNumber) -> Self {
        Self { to: room.floor(), sought: Some(room) }
    }

    pub fn floor(floor: FloorIndex) -> Self {
        Self { to: floor, sought: None }
    }
}

/// What one press asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpressEffect {
    /// Only the keypad changed.
    None,
    Close,
    Ask(LiftAsk),
    /// Put where the lift is in the display ([`ExpressKey::Here`]).
    FillHere,
}

/// The keypad's state: the mode, the digits entered, the key under the
/// cursor, the display's scroll, the last message, and the ticket of the
/// last request sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpressKeypad {
    pub mode: PanelMode,
    pub digits: String,
    pub has_room_note: bool,
    /// Row and column on [`KEYPAD`].
    pub cursor: (usize, usize),
    /// The first display line shown. `None` follows the last digit.
    pub scroll: Option<usize>,
    pub message: Option<String>,
    pub refused: bool,
    /// The ticket of the last request sent, whose answer the panel shows.
    pub ticket: Option<u32>,
    /// The lift's answer clock when that request was sent.
    pub asked_on: Option<u32>,
}

/// Ticks of the lift's clock the panel waits for an answer to a request
/// before it says the request is lost.
pub const ANSWER_WAIT_TICKS: u32 = 120;

/// The words when the lift's book took no receipt for a request.
pub const PANEL_BUSY: &str = "The panel is busy. Press GO again.";
/// The words when a request has no answer in [`ANSWER_WAIT_TICKS`].
pub const PANEL_NO_ANSWER: &str = "The panel did not answer. Press GO again.";

impl ExpressKeypad {
    pub fn keys(&self) -> [[ExpressKey; 3]; 6] {
        let mut keys = KEYPAD;
        if self.has_room_note {
            keys[5][1] = ExpressKey::Note;
        }
        keys
    }

    /// The key under the cursor.
    pub fn key_under_cursor(&self) -> ExpressKey {
        self.keys()[self.cursor.0][self.cursor.1]
    }

    /// Move the cursor by one key. A move along a row steps over the rest
    /// of a wide key.
    pub fn step_cursor(&mut self, rows: i32, columns: i32) {
        let keys = self.keys();
        let row = (self.cursor.0 as i32 + rows).rem_euclid(keys.len() as i32) as usize;
        let mut column = self.cursor.1;
        if columns != 0 {
            let from = keys[row][column];
            for _ in 0..3 {
                column = (column as i32 + columns.signum()).rem_euclid(3) as usize;
                if keys[row][column] != from {
                    break;
                }
            }
        }
        self.cursor = (row, column);
    }

    fn refuse(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
        self.refused = true;
    }

    /// Type one digit. A number does not start with 0 (floor 0 is the
    /// single digit 0), and has at most [`MAX_ROOM_NUMBER_DIGITS`] digits.
    pub fn type_digit(&mut self, digit: u8) {
        debug_assert!(digit < 10);
        if self.digits == "0" {
            self.refuse("Delete the 0 to enter another floor.");
        } else if self.digits.is_empty() && digit == 0 && self.mode == PanelMode::Room {
            self.refuse("Room numbers start with 1 to 9. There is no room 0.");
        } else if self.digits.len() >= MAX_ROOM_NUMBER_DIGITS {
            self.refuse(format!("The lift takes at most {MAX_ROOM_NUMBER_DIGITS} digits."));
        } else {
            self.digits.push(char::from(b'0' + digit));
            self.message = None;
            self.refused = false;
        }
        self.scroll = None;
    }

    /// Do what a key does.
    pub fn press(&mut self, key: ExpressKey) -> ExpressEffect {
        match key {
            ExpressKey::Digit(digit) => {
                self.type_digit(digit);
                ExpressEffect::None
            }
            ExpressKey::Delete => {
                self.digits.pop();
                self.message = None;
                self.refused = false;
                self.scroll = None;
                ExpressEffect::None
            }
            ExpressKey::Clear => {
                self.digits.clear();
                self.message = None;
                self.refused = false;
                self.scroll = None;
                ExpressEffect::None
            }
            ExpressKey::Mode => {
                self.mode = match self.mode {
                    PanelMode::Floor => PanelMode::Room,
                    PanelMode::Room => PanelMode::Floor,
                };
                if self.mode == PanelMode::Room && self.digits == "0" {
                    self.digits.clear();
                }
                self.message = None;
                self.refused = false;
                ExpressEffect::None
            }
            ExpressKey::Ground => ExpressEffect::Ask(LiftAsk::floor(FloorIndex::ground())),
            ExpressKey::Note => {
                if self.has_room_note {
                    self.mode = PanelMode::Room;
                    self.fill(GIRDLE_ROOM);
                    self.cursor = GO_AT;
                }
                ExpressEffect::None
            }
            ExpressKey::Go => {
                let asked = match self.mode {
                    PanelMode::Floor if self.digits.is_empty() => Err("Enter a floor number.".to_string()),
                    PanelMode::Floor => FloorIndex::parse(&self.digits).map(LiftAsk::floor).map_err(|why| why.to_string()),
                    PanelMode::Room => RoomNumber::parse(&self.digits).map(LiftAsk::room).map_err(|why| why.to_string()),
                };
                match asked {
                    Ok(ask) => ExpressEffect::Ask(ask),
                    Err(refusal) => {
                        self.refuse(refusal);
                        ExpressEffect::None
                    }
                }
            }
            ExpressKey::Here => ExpressEffect::FillHere,
            ExpressKey::Close => ExpressEffect::Close,
        }
    }

    /// Put `digits` in the display, as if each were typed.
    pub fn fill(&mut self, digits: &str) {
        self.digits = digits.chars().take(MAX_ROOM_NUMBER_DIGITS).collect();
        self.message = None;
        self.refused = false;
        self.scroll = None;
    }

    /// What [`ExpressKey::Here`] puts in the display for `lift`.
    pub fn here(&self, lift: &HotelLift) -> String {
        let floor = lift.settled_floor();
        match self.mode {
            PanelMode::Floor => floor.digits(),
            PanelMode::Room => match &lift.sought {
                Some(room) if room.floor() == *floor => room.digits(),
                _ => floor.room(0).map(|room| room.digits()).unwrap_or_default(),
            },
        }
    }

    /// The back press: remove the last digit, or close when there is none.
    pub fn back(&mut self) -> ExpressEffect {
        if self.digits.is_empty() {
            ExpressEffect::Close
        } else {
            self.press(ExpressKey::Delete)
        }
    }

    /// The number display, [`DIGITS_PER_LINE`] digits a line, in groups of
    /// three from the first digit.
    pub fn lines(&self) -> Vec<String> {
        self.digits
            .as_bytes()
            .chunks(DIGITS_PER_LINE)
            .map(|line| {
                line.chunks(3)
                    .map(|group| std::str::from_utf8(group).expect("ASCII digits"))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    /// The first line shown when `shown` lines fit.
    pub fn first_line(&self, shown: usize) -> usize {
        let last = self.lines().len().saturating_sub(shown.max(1));
        self.scroll.map_or(last, |scroll| scroll.min(last))
    }

    /// Scroll the display by `steps` lines.
    pub fn scroll_lines(&mut self, steps: i32, shown: usize) {
        let last = self.lines().len().saturating_sub(shown.max(1));
        let first = (self.first_line(shown) as i32 + steps).clamp(0, last as i32) as usize;
        self.scroll = (first < last).then_some(first);
    }

    /// The line under the display: what the digits name.
    pub fn summary(&self) -> String {
        let count = |digits: &str| format!("{} digit{}", digits.len(), if digits.len() == 1 { "" } else { "s" });
        match self.mode {
            PanelMode::Floor => match FloorIndex::parse(&self.digits) {
                Ok(floor) if floor.is_ground() => "Floor 0 · walk west to the lobby".to_string(),
                Ok(_) => format!("{} · floor", count(&self.digits)),
                Err(_) => "Enter a floor number.".to_string(),
            },
            PanelMode::Room => match RoomNumber::parse(&self.digits) {
                Ok(room) => format!(
                    "{} · floor {}, {}",
                    count(&self.digits),
                    abbreviate(&room.floor().digits(), 20),
                    door_words(room.door()),
                ),
                Err(_) => "Enter a room number.".to_string(),
            },
        }
    }
}

/// Which door of its floor a room has, in a player's words: counted from
/// the lift at the corridor's west end.
pub fn door_words(door: u32) -> String {
    let ordinal = match door + 1 {
        1 => "1st".to_string(),
        2 => "2nd".to_string(),
        3 => "3rd".to_string(),
        n => format!("{n}th"),
    };
    format!("the {ordinal} door from the lift")
}

/// The open keypad, if any: the seat that uses it and its state.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct HotelExpress {
    pub open: Option<OpenExpress>,
    /// The last ticket given.
    pub next_ticket: u32,
}

/// One open keypad.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenExpress {
    /// The seat whose body pressed the panel.
    pub seat: u8,
    /// The body that pressed the panel: the one that asks.
    pub body: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId,
    pub keypad: ExpressKeypad,
    /// The keypad opened on this frame: the press that ended the talk is
    /// not a key press.
    pub fresh: bool,
}

impl OpenExpress {
    /// Whether the lift took this keypad's last request and is under way:
    /// the panel folds into a travel bar, and takes only a close (Back or
    /// Close). The journey goes on.
    pub fn folded(&self, lift: &HotelLift) -> bool {
        lift.journey.is_some()
            && self
                .keypad
                .ticket
                .is_some_and(|ticket| matches!(lift.answer_to(&self.body, ticket), Some(LiftAnswer::Departing { .. })))
    }

    /// Show the answer to the last request in the message. A request the
    /// book refused, or that has no answer in [`ANSWER_WAIT_TICKS`], is shown
    /// as lost, and the keypad asks for nothing more. `true`: the journey
    /// that request asked for has ended (its doors are open), and the
    /// keypad closes.
    pub fn read_answer(&mut self, lift: &HotelLift) -> bool {
        let Some(ticket) = self.keypad.ticket else { return false };
        let key = (self.body.clone(), ticket);
        let (words, refused) = match lift.answers.answer_of(&key) {
            Some(LiftAnswer::Departing { .. }) if lift.doors_open() => return true,
            Some(answer) => (answer.words(), !answer.accepted()),
            None if lift.answers.refusal_of(&key).is_some() => {
                self.keypad.ticket = None;
                (PANEL_BUSY.to_string(), true)
            }
            None if self
                .keypad
                .asked_on
                .is_some_and(|on| lift.answers.clock().wrapping_sub(on) > ANSWER_WAIT_TICKS) =>
            {
                self.keypad.ticket = None;
                (PANEL_NO_ANSWER.to_string(), true)
            }
            None => return false,
        };
        if self.keypad.message.as_deref() != Some(words.as_str()) {
            self.keypad.refused = refused;
            self.keypad.message = Some(words);
        }
        false
    }
}

impl HotelExpress {
    /// Open an empty keypad for `seat`. Tickets go on from the last
    /// keypad's, so an old answer is never taken for a new request.
    pub fn open(&mut self, seat: u8, body: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId, has_room_note: bool) {
        let keypad = ExpressKeypad { has_room_note, ..default() };
        self.open = Some(OpenExpress { seat, body, keypad, fresh: true });
    }

    /// A new ticket for a request.
    fn ticket(&mut self) -> u32 {
        self.next_ticket = self.next_ticket.wrapping_add(1);
        self.next_ticket
    }
}

/// Key presses from a mouse or a finger, queued by the presentation for
/// [`drive_hotel_express`].
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpressPresses {
    pub keys: Vec<ExpressKey>,
    /// Display lines to scroll (a mouse wheel or a drag).
    pub scroll: i32,
}

/// How many display lines the presentation shows (0: not drawn).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExpressDisplayLines(pub usize);

/// The unique body the participant in `slot` drives.
fn seat_body(
    slot: u8,
    drivers: &Query<(Entity, &ambition_platformer2d::characters::control::DrivingParticipant)>,
    bodies: &ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId> {
    let mut matches = drivers.iter().filter(|(_, driver)| driver.0 .0 == slot);
    let subject = matches.next().and_then(|(entity, _)| bodies.id_of(entity));
    matches.next().is_none().then_some(subject).flatten()
}

/// Take the seat's input while its keypad is open.
pub fn declare_hotel_express_context(
    express: Res<HotelExpress>,
    mut participants: Query<(
        &ambition_input::participant::InputParticipant,
        &mut ambition_input::participant::ParticipantContexts,
    )>,
) {
    use ambition_input::participant::ContextClaim;
    for (participant, mut contexts) in &mut participants {
        let open = express.open.as_ref().is_some_and(|open| open.seat == participant.id.slot());
        if contexts.is_declared(HOTEL_EXPRESS_CONTEXT) != open {
            contexts.sync(ContextClaim::capturing(HOTEL_EXPRESS_CONTEXT, HOTEL_EXPRESS_PRIORITY), open);
        }
    }
}

fn keyboard_digit(key: KeyCode) -> Option<u8> {
    use KeyCode::*;
    Some(match key {
        Digit0 | Numpad0 => 0,
        Digit1 | Numpad1 => 1,
        Digit2 | Numpad2 => 2,
        Digit3 | Numpad3 => 3,
        Digit4 | Numpad4 => 4,
        Digit5 | Numpad5 => 5,
        Digit6 | Numpad6 => 6,
        Digit7 | Numpad7 => 7,
        Digit8 | Numpad8 => 8,
        Digit9 | Numpad9 => 9,
        _ => return None,
    })
}

/// Whether the seat's body stands in the lift's cabin.
fn in_the_cabin(
    subject: &ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId,
    bodies: &ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    rooms: &ambition_platformer2d::world::rooms::LiveRoomSpecs,
) -> bool {
    bodies
        .entity_of(subject)
        .and_then(|body| rooms.definition_of(body))
        .is_some_and(|definition| definition.id() == authored::LIFT)
}

/// Read every input road into the open keypad, ask the lift what GO asks,
/// and show its answer. Close the keypad when its body leaves the cabin, and
/// when a journey it asked for has opened its doors.
#[allow(clippy::too_many_arguments)]
pub fn drive_hotel_express(
    mut express: ResMut<HotelExpress>,
    mut presses: ResMut<ExpressPresses>,
    shown: Option<Res<ExpressDisplayLines>>,
    frames: Option<Res<ambition_input::SeatMenuFrames>>,
    seats: Option<Res<ambition_input::participant::SeatInputContexts>>,
    mut keyboard: MessageReader<bevy::input::keyboard::KeyboardInput>,
    drivers: Query<(Entity, &ambition_platformer2d::characters::control::DrivingParticipant)>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    rooms: ambition_platformer2d::world::rooms::LiveRoomSpecs,
    lift: Option<Res<HotelLift>>,
    out_of_play: Query<(), With<ambition_platformer2d::combat::death_rules::OutOfPlay>>,
    mut requests: ambition_platformer2d_shared_tangle::host_intents::HostIntentWriter<LiftRequested>,
    mut releases: ambition_platformer2d_shared_tangle::host_intents::HostIntentWriter<LiftPanelReleased>,
) {
    let typed: Vec<u8> = keyboard
        .read()
        .filter(|key| key.state.is_pressed())
        .filter_map(|key| keyboard_digit(key.key_code))
        .collect();
    let queued = std::mem::take(&mut *presses);
    let Some(open) = express.open.as_mut() else {
        return;
    };
    if std::mem::take(&mut open.fresh) {
        return;
    }
    // The keypad's body: still the seat's, in play, in the cabin it was in,
    // and still the panel's holder.
    let holds = lift.as_deref().is_none_or(|lift| lift.holder.as_ref() == Some(&open.body));
    let still_its = holds
        && seat_body(open.seat, &drivers, &bodies).as_ref() == Some(&open.body)
        && in_the_cabin(&open.body, &bodies, &rooms)
        && bodies.entity_of(&open.body).is_some_and(|body| out_of_play.get(body).is_err());
    if !still_its {
        releases.write(LiftPanelReleased { body: open.body.clone() });
        express.open = None;
        return;
    }
    let subject = open.body.clone();
    // The answer to the last request: words on the panel. The end of a
    // journey it asked for closes the keypad: the doors are open.
    if lift.as_deref().is_some_and(|lift| open.read_answer(lift)) {
        releases.write(LiftPanelReleased { body: subject });
        express.open = None;
        return;
    }
    // Only while the keypad owns the seat: a pause menu over it reads first.
    if seats
        .as_ref()
        .is_some_and(|seats| seats.for_seat(open.seat).owner() != Some(HOTEL_EXPRESS_CONTEXT))
    {
        return;
    }
    let menu = frames.as_ref().map(|frames| frames.for_seat(open.seat));
    // Folded under way: only Back or Close is read, and closes the bar.
    if lift.as_deref().is_some_and(|lift| open.folded(lift)) {
        if queued.keys.contains(&ExpressKey::Close) || menu.is_some_and(|menu| menu.back) {
            releases.write(LiftPanelReleased { body: subject });
            express.open = None;
        }
        return;
    }
    let keypad = &mut open.keypad;
    let mut effects = Vec::new();
    for digit in typed {
        keypad.type_digit(digit);
        keypad.cursor = GO_AT;
    }
    for key in queued.keys {
        effects.push(keypad.press(key));
    }
    let shown = shown.map_or(1, |shown| shown.0.max(1));
    if queued.scroll != 0 {
        keypad.scroll_lines(queued.scroll, shown);
    }
    if let Some(menu) = menu {
        let rows = i32::from(menu.down) - i32::from(menu.up);
        let columns = i32::from(menu.right) - i32::from(menu.left);
        if rows != 0 || columns != 0 {
            keypad.step_cursor(rows, columns);
        }
        if menu.page_left || menu.page_right {
            keypad.scroll_lines(if menu.page_left { -1 } else { 1 }, shown);
        }
        if menu.select {
            effects.push(keypad.press(keypad.key_under_cursor()));
        }
        if menu.back {
            effects.push(keypad.back());
        }
    }
    for effect in effects {
        match effect {
            ExpressEffect::None => {}
            ExpressEffect::Close => {
                releases.write(LiftPanelReleased { body: subject.clone() });
                express.open = None;
                return;
            }
            ExpressEffect::FillHere => {
                if let (Some(lift), Some(open)) = (lift.as_deref(), express.open.as_mut()) {
                    let here = open.keypad.here(lift);
                    open.keypad.fill(&here);
                }
            }
            ExpressEffect::Ask(ask) => {
                let ticket = express.ticket();
                let Some(open) = express.open.as_mut() else { return };
                info!(
                    target: "ambition_content::hotel",
                    "lift panel: floor {} ({} digits){} ticket {ticket}",
                    abbreviate(&ask.to.digits(), 24),
                    ask.to.digits().len(),
                    ask.sought.as_ref().map(|room| format!(", room {}", room.sign_text(24))).unwrap_or_default(),
                );
                open.keypad.ticket = Some(ticket);
                open.keypad.asked_on = lift.as_deref().map(|lift| lift.answers.clock());
                open.keypad.message = Some("…".to_string());
                open.keypad.refused = false;
                requests.write(LiftRequested { body: subject.clone(), to: ask.to, sought: ask.sought, ticket });
            }
        }
    }
}

/// Whether a keypad is open, or was on the last frame (the claim is taken
/// back once).
pub fn hotel_express_is_or_was_open(express: Res<HotelExpress>, mut was: Local<bool>) -> bool {
    let open = express.open.is_some();
    let run = open || *was;
    *was = open;
    run
}

/// The switch id of the lift's panel (`make_specs.py` `hotel_lift`).
pub const LIFT_PANEL: &str = "hotel_lift_panel";

/// A body pressed the lift's panel on a simulation tick.
#[derive(Message, Clone, Debug)]
pub struct LiftPanelPressed {
    pub body: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId,
}

/// Note each press of the lift's panel in this tick's switch activations.
pub fn note_lift_panel_presses(
    switches: Option<Res<ambition_platformer2d_interaction::switches::ResolvedSwitchActivations>>,
    mut pressed: MessageWriter<LiftPanelPressed>,
) {
    for activation in switches.iter().flat_map(|switches| switches.0.iter()) {
        if activation.id == LIFT_PANEL {
            if let Some(body) = &activation.subject {
                pressed.write(LiftPanelPressed { body: body.clone() });
            }
        }
    }
}

/// Open the keypad for the body that pressed the panel, when the lift gave
/// it the panel ([`HotelLift::holder`]): a press on a panel another body
/// holds opens nothing. A replayed tick presses it again, and the open
/// keypad of that body stays as it is.
pub fn open_from_the_lift_panel(
    mut pressed: MessageReader<LiftPanelPressed>,
    drivers: Query<&ambition_platformer2d::characters::control::DrivingParticipant>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    lift: Option<Res<HotelLift>>,
    save: Option<Res<AmbitionGameSave>>,
    mut express: ResMut<HotelExpress>,
) {
    for press in pressed.read() {
        if lift.as_deref().is_some_and(|lift| lift.holder.as_ref() != Some(&press.body)) {
            continue;
        }
        let Some(seat) = bodies.entity_of(&press.body).and_then(|body| drivers.get(body).ok()).map(|driver| driver.0 .0)
        else {
            continue;
        };
        if express.open.as_ref().is_none_or(|open| open.seat != seat || open.body != press.body) {
            express.open(seat, press.body.clone(), save.as_ref().is_some_and(|save| save.data().flag(GIRDLE_NUMBER_KNOWN)));
        }
    }
}

/// Install the keypad's state, input claim and drive.
pub(crate) fn register(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
    app.add_message::<LiftPanelPressed>();
    let sim = app.sim_schedule();
    // Gated as the lift's own simulation systems are, so it sleeps while
    // another game plays.
    app.add_systems(
        sim,
        note_lift_panel_presses
            .after(ambition_platformer2d_interaction::switches::SwitchActivationDrained)
            .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated),
    );
    app.add_systems(Update, open_from_the_lift_panel.before(drive_hotel_express));
    app.init_resource::<HotelExpress>()
        .init_resource::<ExpressPresses>()
        .init_resource::<ExpressDisplayLines>()
        .add_message::<bevy::input::keyboard::KeyboardInput>()
        .add_systems(
            Update,
            (
                declare_hotel_express_context
                    .run_if(hotel_express_is_or_was_open)
                    .in_set(ambition_input::InputSet::ResolveContext),
                drive_hotel_express
                    .run_if(|express: Res<HotelExpress>| express.open.is_some())
                    .after(ambition_input::InputSet::ResolveContext)
                    .after(ambition_platformer2d::input::MenuFrameConsume),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(digits: &str) -> ExpressKeypad {
        let mut keypad = ExpressKeypad::default();
        for digit in digits.bytes() {
            keypad.press(ExpressKey::Digit(digit - b'0'));
        }
        keypad
    }

    fn room_mode(digits: &str) -> ExpressKeypad {
        let mut keypad = ExpressKeypad::default();
        keypad.press(ExpressKey::Mode);
        for digit in digits.bytes() {
            keypad.press(ExpressKey::Digit(digit - b'0'));
        }
        keypad
    }

    /// In Room mode GO asks for the room's floor and names the room to find;
    /// in Floor mode it asks for the floor. No floor between is resolved.
    #[test]
    fn go_asks_for_the_floor_of_a_room_or_the_floor() {
        let ExpressEffect::Ask(ask) = room_mode("1729").press(ExpressKey::Go) else {
            panic!("1729 is a room");
        };
        assert_eq!(ask.to.digits(), "288");
        assert_eq!(ask.sought.as_ref().map(RoomNumber::digits).as_deref(), Some("1729"));
        assert_eq!(room_mode("1729").summary(), "4 digits · floor 288, the 1st door from the lift");
        let ExpressEffect::Ask(ask) = typed("288").press(ExpressKey::Go) else {
            panic!("288 is a floor");
        };
        assert_eq!((ask.to.digits().as_str(), ask.sought), ("288", None));
        let ExpressEffect::Ask(ask) = room_mode(&"9".repeat(1000)).press(ExpressKey::Go) else {
            panic!("a 1,000-digit number is a room");
        };
        assert!(ask.to.digits().starts_with("1666") && ask.to.digits().len() == 1000);
    }

    /// Floor 0 is entered as 0. Room numbers start at 1. The
    /// lobby key asks for floor 0 whatever is typed; clear removes it all.
    #[test]
    fn floor_zero_is_the_lobby_and_room_zero_is_refused() {
        let ExpressEffect::Ask(ask) = typed("0").press(ExpressKey::Go) else {
            panic!("floor 0 is a floor");
        };
        assert!(ask.to.is_ground());
        let mut keypad = room_mode("0");
        assert!(keypad.digits.is_empty() && keypad.refused, "no room 0");
        assert_eq!(keypad.press(ExpressKey::Go), ExpressEffect::None);
        let mut long = room_mode(&"3".repeat(1000));
        assert_eq!(long.press(ExpressKey::Ground), ExpressEffect::Ask(LiftAsk::floor(FloorIndex::ground())));
        long.press(ExpressKey::Clear);
        assert!(long.digits.is_empty());
    }

    /// Empty and zero are refused with words; a leading zero is not typed;
    /// the budget stops typing; back deletes, then closes.
    #[test]
    fn refusals_have_words_and_back_deletes_then_closes() {
        let mut keypad = ExpressKeypad::default();
        assert_eq!(keypad.press(ExpressKey::Go), ExpressEffect::None);
        assert!(keypad.refused);
        assert_eq!(keypad.message.as_deref(), Some("Enter a floor number."));
        keypad.press(ExpressKey::Digit(0));
        keypad.press(ExpressKey::Digit(5));
        assert_eq!(keypad.digits, "0", "no floor starts with 0 but floor 0");
        assert!(keypad.refused);
        let mut full = typed(&"1".repeat(MAX_ROOM_NUMBER_DIGITS));
        full.press(ExpressKey::Digit(1));
        assert_eq!(full.digits.len(), MAX_ROOM_NUMBER_DIGITS);
        assert!(full.refused);
        let mut keypad = typed("12");
        assert_eq!(keypad.back(), ExpressEffect::None);
        assert_eq!(keypad.back(), ExpressEffect::None);
        assert_eq!(keypad.back(), ExpressEffect::Close);
    }

    /// Every digit of a long number is in the display, and the display
    /// scrolls to each line.
    #[test]
    fn the_display_shows_every_digit_and_scrolls() {
        let number: String = (0..1000).map(|i| char::from(b'1' + (i % 9) as u8)).collect();
        let mut keypad = typed(&number);
        let lines = keypad.lines();
        assert_eq!(lines.concat().replace(' ', ""), number);
        assert_eq!(lines.len(), 1000usize.div_ceil(DIGITS_PER_LINE));
        assert_eq!(keypad.first_line(4), lines.len() - 4, "the display follows the last digit");
        keypad.scroll_lines(-1000, 4);
        assert_eq!(keypad.first_line(4), 0);
        keypad.scroll_lines(1000, 4);
        assert_eq!(keypad.scroll, None, "scrolled to the end, it follows again");
    }

    #[test]
    fn the_cursor_moves_round_the_keypad() {
        let mut keypad = ExpressKeypad::default();
        keypad.step_cursor(-1, 0);
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Here);
        keypad.step_cursor(0, 1);
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Close);
        keypad.step_cursor(0, 1);
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Here, "a step along the row passes the rest of the wide key");
        keypad.step_cursor(-1, 0);
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Mode);
        keypad.step_cursor(-1, 0);
        keypad.step_cursor(0, -1);
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Go);
    }

    /// HERE puts the lift's floor in the display, or in Room mode the room
    /// sought on it (else that floor's first room).
    #[test]
    fn here_puts_where_the_lift_is_in_the_display() {
        let mut lift = HotelLift::default();
        lift.stop = FloorIndex::from_u64(288).unwrap();
        let mut keypad = typed("12");
        assert_eq!(keypad.press(ExpressKey::Here), ExpressEffect::FillHere);
        let here = keypad.here(&lift);
        keypad.fill(&here);
        assert_eq!(keypad.digits, "288");
        keypad.press(ExpressKey::Mode);
        assert_eq!(keypad.here(&lift), "1729", "the first room of floor 288");
        lift.sought = Some(RoomNumber::from_u64(1732).unwrap());
        assert_eq!(keypad.here(&lift), "1732");
    }

    /// Girdle's number, typed in full in Room mode, asks for his floor with
    /// no favour.
    #[test]
    fn girdles_number_asks_for_his_floor() {
        let girdle = super::super::source::HylbertHotel::girdle_room();
        let ExpressEffect::Ask(ask) = room_mode(&girdle.digits()).press(ExpressKey::Go) else {
            panic!("Girdle's number is a room");
        };
        assert_eq!(ask.to, girdle.floor());
        assert_eq!(ask.sought, Some(girdle));
    }

}
