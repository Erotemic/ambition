//! What the players press: the lanes, the star power, and the menus' rows.
//!
//! The show reads the keyboard and the pads directly. A lane needs the frame
//! of the press and the held state of each button. The menus read the same
//! devices, so that one press has one meaning, and the shell's menu frame
//! only from a touch screen. That frame can tell of a key a frame late, so a
//! show that reads both opens its pause and closes it with one press.

use ambition_platformer2d::input::{ActiveDevice, MenuControlFrame, ParticipantId, SeatActiveDevices};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// The keys of each lane, from the left: one for each finger, and a number.
const LANE_KEYS: [[KeyCode; 2]; 5] = [
    [KeyCode::KeyA, KeyCode::Digit1],
    [KeyCode::KeyS, KeyCode::Digit2],
    [KeyCode::KeyJ, KeyCode::Digit3],
    [KeyCode::KeyK, KeyCode::Digit4],
    [KeyCode::KeyL, KeyCode::Digit5],
];
const LANE_BUTTONS: [GamepadButton; 5] =
    [GamepadButton::LeftTrigger2, GamepadButton::LeftTrigger, GamepadButton::RightTrigger, GamepadButton::RightTrigger2, GamepadButton::South];
/// The names of the lanes' buttons, for the keyboard and for a pad.
pub(crate) const LANE_NAMES: [[&str; 5]; 2] = [["A", "S", "J", "K", "L"], ["L2", "L1", "R1", "R2", "A"]];

/// One step in a menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MenuPress {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub select: bool,
    pub back: bool,
    /// The pause button, which plays no note: Escape, or Start on a pad.
    pub pause: bool,
}

#[derive(SystemParam)]
pub(crate) struct Controls<'w, 's> {
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    pads: Query<'w, 's, &'static Gamepad>,
    frame: Option<Res<'w, MenuControlFrame>>,
    devices: Option<Res<'w, SeatActiveDevices>>,
}

impl Controls<'_, '_> {
    fn key(&self, wanted: &[KeyCode]) -> bool {
        self.keys.as_ref().is_some_and(|keys| keys.any_just_pressed(wanted.iter().copied()))
    }

    fn button(&self, wanted: GamepadButton) -> bool {
        self.pads.iter().any(|pad| pad.just_pressed(wanted))
    }

    /// The lanes whose buttons went down in this frame, and those that are down.
    pub fn lanes(&self) -> (u8, u8) {
        let mut lanes = (0, 0);
        for lane in 0..5 {
            let down = self.keys.as_ref().is_some_and(|keys| keys.any_pressed(LANE_KEYS[lane])) || self.pads.iter().any(|pad| pad.pressed(LANE_BUTTONS[lane]));
            lanes.0 |= u8::from(self.key(&LANE_KEYS[lane]) || self.button(LANE_BUTTONS[lane])) << lane;
            lanes.1 |= u8::from(down) << lane;
        }
        lanes
    }

    pub fn star(&self) -> bool {
        self.key(&[KeyCode::Space]) || self.button(GamepadButton::North)
    }

    /// Make the scripted player miss, as a blow to the final boss will.
    pub fn fumble(&self) -> bool {
        self.key(&[KeyCode::KeyM]) || self.button(GamepadButton::West)
    }

    /// Whether the last press was on a pad. `None` when nothing was pressed.
    pub fn on_pad(&self) -> Option<bool> {
        if self.pads.iter().any(|pad| pad.get_just_pressed().next().is_some()) {
            return Some(true);
        }
        self.keys.as_ref().filter(|keys| keys.get_just_pressed().next().is_some()).map(|_| false)
    }

    pub fn menu(&self) -> MenuPress {
        let touch = self.devices.as_ref().is_some_and(|devices| devices.for_seat(ParticipantId::PRIMARY.slot()) == ActiveDevice::Touch);
        match &self.frame {
            Some(frame) if touch => MenuPress {
                up: frame.up,
                down: frame.down,
                left: frame.left,
                right: frame.right,
                select: frame.select,
                back: frame.back,
                pause: frame.start || frame.back,
            },
            _ => MenuPress {
                up: self.key(&[KeyCode::ArrowUp, KeyCode::KeyW]) || self.button(GamepadButton::DPadUp),
                down: self.key(&[KeyCode::ArrowDown, KeyCode::KeyS]) || self.button(GamepadButton::DPadDown),
                left: self.key(&[KeyCode::ArrowLeft, KeyCode::KeyA]) || self.button(GamepadButton::DPadLeft),
                right: self.key(&[KeyCode::ArrowRight, KeyCode::KeyD]) || self.button(GamepadButton::DPadRight),
                select: self.key(&[KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) || self.button(GamepadButton::South),
                back: self.key(&[KeyCode::Escape, KeyCode::Backspace]) || self.button(GamepadButton::East) || self.button(GamepadButton::Start),
                pause: self.key(&[KeyCode::Escape]) || self.button(GamepadButton::Start),
            },
        }
    }
}
