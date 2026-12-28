//! Most recent genuine input device per seat and across the machine.
//!
//! [`SeatActiveDevices::for_seat`] drives seat-specific glyphs and prompts;
//! [`SeatActiveDevices::machine`] drives machine-wide behavior such as whether
//! mouse hover may reclaim menu focus. This is observation only: no input source
//! is disabled. Synthetic `Pointer<Over>` events do not count as genuine mouse
//! input; real cursor motion or button presses do.
//!
//! Keyboard/mouse belongs to its owning seat, gamepads to their associated
//! seats, and touch to the primary seat. Unassigned spare pads claim no seat.

use std::collections::BTreeMap;

use bevy::prelude::*;
// Only the input-enabled update system uses these types.
#[cfg(feature = "input")]
use bevy::input::gamepad::Gamepad;
#[cfg(feature = "input")]
use bevy_window::CursorMoved;

/// How a pad's vendor labels its buttons. Presentation only: which button is
/// bound comes from [`crate::SeatBindings`]. This decides whether
/// `GamepadButton::South` is drawn "A" (Xbox), "Cross" (PlayStation), or "B"
/// (Switch mirrors the positions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GamepadStyle {
    /// Xbox 360 / One / Series, most XInput pads, and a Steam Deck (its
    /// buttons are A/B/X/Y in the Xbox places): A/B/X/Y, LB/RB/LT/RT. Also
    /// the touch screen's style when no pad has spoken (Jon, 2026-11-24: the
    /// Deck and touch count as Xbox).
    #[default]
    XboxLike,
    /// DualShock / DualSense: shape names, L1/R1/L2/R2.
    PlayStation,
    /// Switch Pro / Joy-Con: physical labels, mirrored positions.
    Switch,
    /// Unclassified. Drawn Xbox-style.
    Generic,
}

/// Classify a pad from its USB vendor id, falling back to its reported name.
///
/// The id is the strong signal (a DualSense reports Sony's `0x054c` on every
/// platform). Name substrings catch bluetooth stacks and remappers that report
/// no id. Anything unrecognised is [`GamepadStyle::Generic`], drawn Xbox-style,
/// so an error affects only labels, never behaviour.
pub fn gamepad_style_of(vendor_id: Option<u16>, name: Option<&str>) -> GamepadStyle {
    match vendor_id {
        Some(0x054c) => return GamepadStyle::PlayStation, // Sony
        Some(0x057e) => return GamepadStyle::Switch,      // Nintendo
        Some(0x045e) => return GamepadStyle::XboxLike,    // Microsoft
        Some(0x28de) => return GamepadStyle::XboxLike,    // Valve: the Steam Deck, Steam Input's virtual pads
        _ => {}
    }
    let Some(name) = name else {
        return GamepadStyle::Generic;
    };
    let name = name.to_ascii_lowercase();
    if [
        "dualshock",
        "dualsense",
        "playstation",
        "sony",
        "ps4",
        "ps5",
    ]
    .iter()
    .any(|hint| name.contains(hint))
    {
        GamepadStyle::PlayStation
    } else if ["nintendo", "switch", "joy-con", "pro controller"]
        .iter()
        .any(|hint| name.contains(hint))
    {
        GamepadStyle::Switch
    } else if ["xbox", "x-box", "xinput", "microsoft", "steam"]
        .iter()
        .any(|hint| name.contains(hint))
    {
        GamepadStyle::XboxLike
    } else {
        GamepadStyle::Generic
    }
}

/// One seat's most recent genuine input device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActiveDevice {
    #[default]
    Keyboard,
    /// The mouse half of the keyboard-and-mouse bundle. Separate from
    /// [`Self::Keyboard`] because the hover gates need the difference. For
    /// glyphs, a click does not change which key a prompt names (see
    /// [`Self::draws_keyboard_glyphs`]).
    Mouse,
    Gamepad(GamepadStyle),
    Touch,
}

impl ActiveDevice {
    /// Whether a prompt for this device shows keyboard glyphs. The mouse is
    /// half of the keyboard bundle: clicking does not move your other hand.
    pub fn draws_keyboard_glyphs(self) -> bool {
        matches!(self, Self::Keyboard | Self::Mouse)
    }

    /// How this device's gamepad buttons are labelled.
    ///
    /// A device that is not a pad gives the default (Xbox-style). This does not
    /// mean an Xbox pad is present. To know whether there is a pad, ask
    /// [`Self::draws_keyboard_glyphs`]; a style alone cannot say "this seat is
    /// on a keyboard".
    pub fn gamepad_style(self) -> GamepadStyle {
        match self {
            Self::Gamepad(style) => style,
            _ => GamepadStyle::default(),
        }
    }
}

/// Every seat's active device, keyed by participant slot, plus which seat
/// spoke most recently (the [`Self::machine`] projection).
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatActiveDevices {
    seats: BTreeMap<u8, ActiveDevice>,
    newest: Option<u8>,
}

impl SeatActiveDevices {
    /// The seat's last genuine device. A seat with no input yet reads as
    /// keyboard, the cold-start desktop answer.
    pub fn for_seat(&self, slot: u8) -> ActiveDevice {
        self.seats.get(&slot).copied().unwrap_or_default()
    }

    /// The newest genuine device across all seats, used by the mouse-hover
    /// gates. Idle frames keep the prior value; no input yet means keyboard.
    pub fn machine(&self) -> ActiveDevice {
        self.newest
            .map(|slot| self.for_seat(slot))
            .unwrap_or_default()
    }

    /// Record genuine input from `device` on `slot`.
    ///
    /// ⚠ A call through a `ResMut` marks the resource as changed. A detector
    /// that runs each frame calls [`Self::observe`].
    pub fn mark(&mut self, slot: u8, device: ActiveDevice) {
        self.seats.insert(slot, device);
        self.newest = Some(slot);
    }

    /// [`Self::mark`] for a detector that runs each frame. A held stick or a
    /// finger that stays down is not a change, so the prompts and labels that
    /// wait for one do not build again.
    pub fn observe(devices: &mut bevy::prelude::ResMut<Self>, slot: u8, device: ActiveDevice) {
        if devices.newest != Some(slot) || devices.seats.get(&slot) != Some(&device) {
            devices.mark(slot, device);
        }
    }

    /// Mark the primary seat, for detectors that know the device but not the
    /// seat (touch: the machine's own screen).
    pub fn mark_primary(&mut self, device: ActiveDevice) {
        self.mark(crate::participant::ParticipantId::PRIMARY.slot(), device);
    }

    /// How this seat's gamepad buttons are labelled.
    ///
    /// A seat not on a pad now gives the default (Xbox-style), the same rule as
    /// [`GamepadStyle::Generic`]. This does not mean the seat holds an Xbox pad.
    pub fn gamepad_style_for(&self, slot: u8) -> GamepadStyle {
        self.for_seat(slot).gamepad_style()
    }
}

/// Which seat each local device belongs to: the rules the active-device
/// detector marks by, for any surface that reads one seat's devices.
#[cfg(feature = "input")]
#[derive(bevy::ecs::system::SystemParam)]
pub struct SeatDeviceOwners<'w, 's> {
    offer: Option<Res<'w, crate::seating::LocalSeatOffer>>,
    keyboard_owner: Option<Res<'w, crate::sources::KeyboardOwner>>,
    topology: Option<Res<'w, crate::local_seats::LocalSeatTopology>>,
    participants: Query<
        'w,
        's,
        (
            &'static crate::participant::InputParticipant,
            &'static leafwing_input_manager::prelude::InputMap<crate::InputAction>,
        ),
    >,
}

#[cfg(feature = "input")]
impl SeatDeviceOwners<'_, '_> {
    /// The seat of the keyboard-and-mouse bundle: its exclusive owner if the
    /// session named one, else the primary. `None` means nobody: a frozen plan
    /// with no keyboard channel uses only pads.
    ///
    /// A frozen plan decides this, as it decides seat devices
    /// (`assign_local_seat_devices`). Otherwise a plan that puts the keyboard
    /// on channel 1 would light channel 0's prompts and use channel 0's
    /// control filters.
    pub fn keyboard_seat(&self) -> Option<u8> {
        let declared = self.topology.as_deref().and_then(|topology| topology.declared_channels().cloned());
        match &declared {
            Some(plan) => plan.keyboard_channel().map(|id| id.slot()),
            None => Some(
                crate::sources::keyboard_owner_for(
                    self.offer.as_deref().map(|offer| offer.policy()).unwrap_or_default(),
                    self.keyboard_owner.as_deref().copied().unwrap_or_default(),
                    self.participants.iter().len(),
                )
                .unwrap_or(crate::participant::ParticipantId::PRIMARY)
                .slot(),
            ),
        }
    }

    /// The seat whose map is associated with `pad`. With one seat, every pad
    /// is the primary's: the seat follows the pad its player uses. With more,
    /// a pad no seat holds is a spare: `None`.
    pub fn pad_seat(&self, pad: Entity) -> Option<u8> {
        let holder = self
            .participants
            .iter()
            .find(|(_, map)| map.gamepad() == Some(pad))
            .map(|(participant, _)| participant.id.slot());
        match holder {
            Some(slot) => Some(slot),
            None if self.participants.iter().len() < 2 => Some(crate::participant::ParticipantId::PRIMARY.slot()),
            None => None,
        }
    }
}

/// Detect the most recent genuine input per seat.
///
/// Within one frame, later checks win: keyboard, then mouse, then pads, then
/// touch. So a finger on the screen owns its frame, and a stray keystroke from
/// a bluetooth keyboard cannot flip glyphs away from touch. Idle frames change
/// nothing.
///
/// `Pointer<Over>` is not read. Only a real [`CursorMoved`] or a mouse-button
/// press counts as mouse input, so an `Over` caused by a UI rebuild under a
/// still mouse cannot flip the machine to `Mouse` (menu focus snap-back).
///
/// All inputs are optional and drain-free, so the system does nothing under
/// `MinimalPlugins` (headless / RL), where Bevy's input resources are absent.
#[cfg(feature = "input")]
pub fn update_seat_active_devices(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mouse_buttons: Option<Res<ButtonInput<MouseButton>>>,
    mut cursor_moved: MessageReader<CursorMoved>,
    touches: Option<Res<bevy::input::touch::Touches>>,
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    owners: SeatDeviceOwners,
    mut devices: ResMut<SeatActiveDevices>,
) {
    // In a pads-only match a keypress belongs to no fighter's seat.
    let keyboard_seat = owners.keyboard_seat();

    // Keyboard: any key newly pressed this frame.
    if let (Some(keys), Some(keyboard_seat)) = (keys.as_deref(), keyboard_seat) {
        if keys.get_just_pressed().next().is_some() {
            SeatActiveDevices::observe(&mut devices, keyboard_seat, ActiveDevice::Keyboard);
        }
    }

    // Mouse: a real cursor move or a mouse-button press, never `Pointer<Over>`.
    let real_cursor_motion = cursor_moved.read().next().is_some();
    let mouse_pressed = mouse_buttons
        .as_deref()
        .is_some_and(|buttons| buttons.get_just_pressed().next().is_some());
    // The mouse goes with the keyboard, including to "nobody": they are one
    // bundle (`LocalInputSource::Keyboard`). In a pads-only match, a cursor
    // move must not light a fighter's prompts.
    if let Some(keyboard_seat) = keyboard_seat {
        if real_cursor_motion || mouse_pressed {
            SeatActiveDevices::observe(&mut devices, keyboard_seat, ActiveDevice::Mouse);
        }
    }

    // Gamepads: a button just pressed or an axis past a generous deflection,
    // given to the seat whose map is associated with that pad. With one seat,
    // every pad is the primary's: the seat follows the pad its player uses.
    // With more, a pad no seat holds is a spare and marks no seat.
    const GAMEPAD_AXIS_DEFLECTION: f32 = 0.5;
    for (pad_entity, pad, name) in pads.iter() {
        let button = pad.get_just_pressed().next().is_some();
        let axis = pad.get_analog_axes().any(|axis| {
            pad.get(*axis)
                .is_some_and(|value| value.abs() >= GAMEPAD_AXIS_DEFLECTION)
        });
        if !button && !axis {
            continue;
        }
        let Some(seat) = owners.pad_seat(pad_entity) else { continue };
        let style = gamepad_style_of(pad.vendor_id(), name.map(|name| name.as_str()));
        SeatActiveDevices::observe(&mut devices, seat, ActiveDevice::Gamepad(style));
    }

    // Touch: any finger down owns the frame (checked last so it wins). The
    // screen belongs to the machine, so it is the primary's device. The touch
    // overlay's virtual stick and buttons also mark from their own fold, because
    // a mouse can drive them and `Touches` cannot see that.
    if touches
        .as_deref()
        .is_some_and(|touches| touches.iter().next().is_some())
    {
        SeatActiveDevices::observe(&mut devices, crate::participant::ParticipantId::PRIMARY.slot(), ActiveDevice::Touch);
    }
}

#[cfg(all(test, feature = "input"))]
mod tests {
    use super::*;
    use crate::participant::{InputParticipant, ParticipantId};
    use crate::presets::KeyboardPreset;

    /// A `CursorMoved` requires a window entity; spawn a throwaway one.
    fn dummy_window(app: &mut App) -> Entity {
        app.world_mut().spawn_empty().id()
    }

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<SeatActiveDevices>();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.add_message::<CursorMoved>();
        app.add_systems(Update, update_seat_active_devices);
        app
    }

    fn machine(app: &App) -> ActiveDevice {
        app.world().resource::<SeatActiveDevices>().machine()
    }

    #[test]
    fn a_finger_that_stays_down_is_one_change() {
        let mut app = app();
        app.init_resource::<Changes>().add_systems(PostUpdate, count);
        #[derive(Resource, Default)]
        struct Changes(u32);
        fn count(devices: Res<SeatActiveDevices>, mut changes: ResMut<Changes>) {
            changes.0 += u32::from(devices.is_changed());
        }
        app.update();
        let before = app.world().resource::<Changes>().0;
        for _ in 0..3 {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            keys.reset_all();
            keys.press(MouseButton::Left);
            app.update();
        }
        assert_eq!(app.world().resource::<Changes>().0, before + 1);
        assert_eq!(machine(&app), ActiveDevice::Mouse);
    }

    #[test]
    fn defaults_to_keyboard() {
        assert_eq!(
            SeatActiveDevices::default().machine(),
            ActiveDevice::Keyboard
        );
        assert_eq!(
            SeatActiveDevices::default().for_seat(3),
            ActiveDevice::Keyboard
        );
    }

    #[test]
    fn key_press_flips_the_machine_to_keyboard() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<SeatActiveDevices>()
            .mark_primary(ActiveDevice::Mouse);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowDown);
        app.update();
        assert_eq!(machine(&app), ActiveDevice::Keyboard);
    }

    #[test]
    fn real_cursor_move_flips_to_mouse() {
        let mut app = app();
        let window = dummy_window(&mut app);
        app.world_mut().write_message(CursorMoved {
            window,
            position: Vec2::new(10.0, 10.0),
            delta: Some(Vec2::new(3.0, 0.0)),
        });
        app.update();
        assert_eq!(machine(&app), ActiveDevice::Mouse);
    }

    #[test]
    fn pointer_over_does_not_flip_to_mouse() {
        // `Pointer<Over>` is neither a `CursorMoved` nor a button press, so
        // this system does not read it. A frame with neither must keep the
        // prior device.
        let mut app = app();
        app.update();
        assert_eq!(
            machine(&app),
            ActiveDevice::Keyboard,
            "a frame with no CursorMoved / mouse press (the rebuild Over case) keeps the prior kind"
        );
    }

    #[test]
    fn mouse_button_flips_to_mouse() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(machine(&app), ActiveDevice::Mouse);
    }

    #[test]
    fn idle_frame_keeps_previous_value() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<SeatActiveDevices>()
            .mark_primary(ActiveDevice::Touch);
        app.update();
        assert_eq!(
            machine(&app),
            ActiveDevice::Touch,
            "nothing fired -> the previous (touch) value survives"
        );
    }

    #[test]
    fn a_pad_press_is_the_holding_seats_device_and_nobody_elses() {
        let mut app = app();
        // Seat 1 holds the pad (its map is associated with it); seat 0 is on
        // the keyboard.
        let pad = app
            .world_mut()
            .spawn((
                Gamepad::default(),
                Name::new("DualSense Wireless Controller"),
            ))
            .id();
        app.world_mut().spawn((
            InputParticipant::primary(),
            KeyboardPreset::arrows_zxc().input_map(),
        ));
        let mut seat_one_map = KeyboardPreset::of(KeyboardPreset::by_index(0).id)
            .map_for(crate::BindingSources::GamepadOnly);
        seat_one_map.set_gamepad(pad);
        app.world_mut()
            .spawn((InputParticipant::with_id(ParticipantId(1)), seat_one_map));

        app.world_mut()
            .entity_mut(pad)
            .get_mut::<Gamepad>()
            .expect("pad")
            .digital_mut()
            .press(GamepadButton::South);
        app.update();

        let devices = app.world().resource::<SeatActiveDevices>();
        assert_eq!(
            devices.for_seat(1),
            ActiveDevice::Gamepad(GamepadStyle::PlayStation),
            "the press lands on the seat holding the pad, styled by its vendor"
        );
        assert_eq!(
            devices.for_seat(0),
            ActiveDevice::Keyboard,
            "the keyboard seat's device is untouched by somebody else's pad"
        );
        assert_eq!(
            devices.machine(),
            ActiveDevice::Gamepad(GamepadStyle::PlayStation),
            "and the machine-level answer is the newest speaker, for the hover gates"
        );
    }

    #[test]
    fn a_touch_wins_the_frame_it_is_down() {
        // The real message path: `InputPlugin`'s touch system folds
        // `TouchInput` into `Touches` in `PreUpdate`, before the detector.
        let mut app = app();
        app.add_plugins(bevy::input::InputPlugin);
        let window = dummy_window(&mut app);
        // A key fires on the same frame a finger is down: touch wins.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyA);
        app.world_mut()
            .write_message(bevy::input::touch::TouchInput {
                phase: bevy::input::touch::TouchPhase::Started,
                position: Vec2::new(5.0, 5.0),
                window,
                force: None,
                id: 7,
            });
        app.update();
        assert_eq!(machine(&app), ActiveDevice::Touch);
    }

    #[test]
    fn vendor_classification_prefers_ids_and_falls_back_to_names() {
        assert_eq!(
            gamepad_style_of(Some(0x054c), None),
            GamepadStyle::PlayStation
        );
        assert_eq!(gamepad_style_of(Some(0x057e), None), GamepadStyle::Switch);
        assert_eq!(gamepad_style_of(Some(0x045e), None), GamepadStyle::XboxLike);
        assert_eq!(gamepad_style_of(Some(0x28de), None), GamepadStyle::XboxLike);
        assert_eq!(gamepad_style_of(None, Some("Steam Deck")), GamepadStyle::XboxLike);
        assert_eq!(
            gamepad_style_of(None, Some("Nintendo Switch Pro Controller")),
            GamepadStyle::Switch
        );
        assert_eq!(
            gamepad_style_of(None, Some("8BitDo SN30 Pro")),
            GamepadStyle::Generic
        );
    }
}
