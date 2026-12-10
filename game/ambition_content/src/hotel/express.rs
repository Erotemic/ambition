//! Hylbert's express lift: enter a full decimal room number and go to its
//! section, at its door.
//!
//! The keypad is the panel of the hotel's lift: the lift is a room off the
//! lobby, and its panel (the switch [`LIFT_PANEL`]) opens the keypad for the
//! seat whose body pressed it. The keypad is local state of one seat
//! ([`HotelExpress`]): no simulation state changes until the player presses
//! GO. GO sends one ordinary
//! [`RoomTravelRequested`] through the host intent ledger, to the room's
//! corridor section, arriving through the room's door. No section between
//! the lobby and the room is resolved.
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

use bevy::prelude::*;

use super::number::{abbreviate, RoomNumber, MAX_ROOM_NUMBER_DIGITS};
use super::source::{corridor_address, guest_door};
use ambition_platformer2d::session::rooms::RoomTravelRequested;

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
    /// Send the lift to the room entered.
    Go,
    Close,
}

/// The keypad's keys, row by row, as a telephone's. The last row is one
/// wide key.
pub const KEYPAD: [[ExpressKey; 3]; 5] = {
    use ExpressKey::*;
    [
        [Digit(1), Digit(2), Digit(3)],
        [Digit(4), Digit(5), Digit(6)],
        [Digit(7), Digit(8), Digit(9)],
        [Delete, Digit(0), Go],
        [Close, Close, Close],
    ]
};

/// Where GO is on [`KEYPAD`].
pub const GO_AT: (usize, usize) = (3, 2);

/// Where the lift goes for one room number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressTrip {
    pub room: RoomNumber,
    /// The corridor section of the room.
    pub destination: String,
    /// The section's zone at the room's door.
    pub arrive_through: String,
}

impl ExpressTrip {
    /// The trip to `room`: its section, at its door.
    pub fn to(room: RoomNumber) -> Self {
        Self {
            destination: corridor_address(&room.section()),
            arrive_through: guest_door(room.door()),
            room,
        }
    }
}

/// What one press asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpressEffect {
    /// Only the keypad changed.
    None,
    Close,
    Travel(ExpressTrip),
}

/// The keypad's state: the digits entered, the key under the cursor, the
/// display's scroll and the last message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpressKeypad {
    pub digits: String,
    /// Row and column on [`KEYPAD`].
    pub cursor: (usize, usize),
    /// The first display line shown. `None` follows the last digit.
    pub scroll: Option<usize>,
    pub message: Option<String>,
    pub refused: bool,
}

impl ExpressKeypad {
    /// The key under the cursor.
    pub fn key_under_cursor(&self) -> ExpressKey {
        KEYPAD[self.cursor.0][self.cursor.1]
    }

    /// Move the cursor by one key. The wide last row keeps the column.
    pub fn step_cursor(&mut self, rows: i32, columns: i32) {
        let row = (self.cursor.0 as i32 + rows).rem_euclid(KEYPAD.len() as i32) as usize;
        let column = (self.cursor.1 as i32 + columns).rem_euclid(3) as usize;
        let column = if rows == 0 && row == KEYPAD.len() - 1 { self.cursor.1 } else { column };
        self.cursor = (row, column);
    }

    fn refuse(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
        self.refused = true;
    }

    /// Type one digit. A room number does not start with 0, and has at most
    /// [`MAX_ROOM_NUMBER_DIGITS`] digits.
    pub fn type_digit(&mut self, digit: u8) {
        debug_assert!(digit < 10);
        if self.digits.is_empty() && digit == 0 {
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
            ExpressKey::Go => match RoomNumber::parse(&self.digits) {
                Ok(room) => ExpressEffect::Travel(ExpressTrip::to(room)),
                Err(refusal) => {
                    self.refuse(refusal.to_string());
                    ExpressEffect::None
                }
            },
            ExpressKey::Close => ExpressEffect::Close,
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

    /// The line under the display: how many digits, and where the room is.
    pub fn summary(&self) -> String {
        match RoomNumber::parse(&self.digits) {
            Ok(room) => format!(
                "{} digit{} · section {}, door {}",
                self.digits.len(),
                if self.digits.len() == 1 { "" } else { "s" },
                abbreviate(&room.section().digits(), 23),
                room.door() + 1,
            ),
            Err(_) => "Enter a room number.".to_string(),
        }
    }
}

/// The open keypad, if any: the seat that uses it and its state.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct HotelExpress {
    pub open: Option<OpenExpress>,
}

/// One open keypad.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenExpress {
    /// The seat that talked to Hylbert. `None`: the primary seat.
    pub seat: u8,
    pub keypad: ExpressKeypad,
    /// The keypad opened on this frame: the press that ended the talk is
    /// not a key press.
    pub fresh: bool,
}

impl HotelExpress {
    /// Open an empty keypad for `seat`.
    pub fn open(&mut self, seat: u8) {
        self.open = Some(OpenExpress { seat, keypad: ExpressKeypad::default(), fresh: true });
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

/// Read every input road into the open keypad, and send the trip GO asks.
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
    mut requests: ambition_platformer2d_shared_tangle::host_intents::HostIntentWriter<RoomTravelRequested>,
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
    let Some(subject) = seat_body(open.seat, &drivers, &bodies) else {
        express.open = None;
        return;
    };
    // Only while the keypad owns the seat: a pause menu over it reads first.
    if seats
        .as_ref()
        .is_some_and(|seats| seats.for_seat(open.seat).owner() != Some(HOTEL_EXPRESS_CONTEXT))
    {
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
    if let Some(menu) = frames.as_ref().map(|frames| frames.for_seat(open.seat)) {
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
                express.open = None;
                return;
            }
            ExpressEffect::Travel(trip) => {
                info!(
                    target: "ambition_content::hotel",
                    "express lift: room {} ({} digits) -> {} at {}",
                    trip.room.sign_text(24),
                    trip.room.digits().len(),
                    abbreviate(&trip.destination, 48),
                    trip.arrive_through,
                );
                requests.write(RoomTravelRequested {
                    body: subject.clone(),
                    destination: trip.destination,
                    arrive_through: Some(trip.arrive_through),
                });
                express.open = None;
                return;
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

/// Open the keypad for the seat whose body pressed the panel. A replayed
/// tick presses it again, and an open keypad stays as it is.
pub fn open_from_the_lift_panel(
    mut pressed: MessageReader<LiftPanelPressed>,
    drivers: Query<&ambition_platformer2d::characters::control::DrivingParticipant>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    mut express: ResMut<HotelExpress>,
) {
    for press in pressed.read() {
        let Some(seat) = bodies.entity_of(&press.body).and_then(|body| drivers.get(body).ok()).map(|driver| driver.0 .0)
        else {
            continue;
        };
        if express.open.as_ref().is_none_or(|open| open.seat != seat) {
            express.open(seat);
        }
    }
}

/// Install the keypad's state, input claim and drive.
pub(crate) fn register(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
    app.add_message::<LiftPanelPressed>();
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        note_lift_panel_presses.after(ambition_platformer2d_interaction::switches::SwitchActivationDrained),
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

    /// GO sends the room's section and door; no section is enumerated.
    #[test]
    fn go_sends_the_rooms_section_at_its_door() {
        let mut keypad = typed("1729");
        let ExpressEffect::Travel(trip) = keypad.press(ExpressKey::Go) else {
            panic!("1729 is a room");
        };
        assert_eq!(trip.destination, "hotel/corridor/288");
        assert_eq!(trip.arrive_through, "guest_door_0");
        let mut keypad = typed(&"9".repeat(1000));
        let ExpressEffect::Travel(trip) = keypad.press(ExpressKey::Go) else {
            panic!("a 1,000-digit number is a room");
        };
        assert_eq!(trip.room.digits().len(), 1000);
        assert!(trip.destination.starts_with("hotel/corridor/1666"));
    }

    /// Empty and zero are refused with words; a leading zero is not typed;
    /// the budget stops typing; back deletes, then closes.
    #[test]
    fn refusals_have_words_and_back_deletes_then_closes() {
        let mut keypad = ExpressKeypad::default();
        assert_eq!(keypad.press(ExpressKey::Go), ExpressEffect::None);
        assert!(keypad.refused);
        assert_eq!(keypad.message.as_deref(), Some("Enter a room number."));
        keypad.press(ExpressKey::Digit(0));
        assert!(keypad.digits.is_empty() && keypad.refused);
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
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Close);
        keypad.step_cursor(-1, 0);
        keypad.step_cursor(0, -1);
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Go);
    }

    /// Girdle's number, typed in full, goes to its door with no favor.
    #[test]
    fn girdles_number_is_a_trip() {
        let girdle = super::super::source::HylbertHotel::girdle_room();
        let mut keypad = typed(&girdle.digits());
        let ExpressEffect::Travel(trip) = keypad.press(ExpressKey::Go) else {
            panic!("Girdle's number is a room");
        };
        assert_eq!(trip.room, girdle);
    }
}
