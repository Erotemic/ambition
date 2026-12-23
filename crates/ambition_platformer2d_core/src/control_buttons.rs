//! The numbered buttons of a [`crate::ControlFrame`].
//!
//! A frame says which buttons went down, are down and came up, by number. It
//! does not know what a button is for, so a new verb moves neither the frame,
//! the peer format nor a recording. The reader of a verb names its number.
//!
//! The constants here are the platformer's verbs. A game gives a verb of its
//! own a number from [`ControlButton::game`].

/// One button of a frame, by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControlButton(u8);

impl ControlButton {
    /// How many buttons a frame carries.
    pub const COUNT: u8 = 32;
    const FIRST_GAME: u8 = 16;

    pub const JUMP: Self = Self(0);
    pub const ATTACK: Self = Self(1);
    /// A fighter's signature special.
    pub const SPECIAL: Self = Self(2);
    /// Sustained: a guard is a state the body holds.
    pub const SHIELD: Self = Self(3);
    /// Read the press, not the level: a grab is one attempt, and the grab move
    /// owns how long it stays active.
    pub const GRAB: Self = Self(4);
    pub const TAUNT: Self = Self(5);
    /// The shared dodge/dash press. What a press BUYS is the body's answer
    /// (`BurstManeuver`).
    pub const BURST: Self = Self(6);
    pub const BLINK: Self = Self(7);
    /// One press is one interaction; a hold gesture (possession) accumulates
    /// on the level.
    pub const INTERACT: Self = Self(8);
    /// A slot whose sustain is the point. Content decides what holding it does.
    pub const MODIFIER: Self = Self(9);
    /// Fly toggle, form toggle and similar mode switches.
    pub const UTILITY: Self = Self(10);
    pub const POGO: Self = Self(11);
    /// The level charges a shot; the release fires it.
    pub const PROJECTILE: Self = Self(12);

    /// The `index`th button of a game's own, clear of the platformer's.
    pub const fn game(index: u8) -> Self {
        assert!(index < Self::COUNT - Self::FIRST_GAME, "a frame has no more buttons");
        Self(Self::FIRST_GAME + index)
    }

    /// The button of this [`Self::number`].
    pub const fn numbered(number: u8) -> Self {
        assert!(number < Self::COUNT, "a frame has no such button");
        Self(number)
    }

    pub const fn number(self) -> u8 { self.0 }

    const fn bit(self) -> u32 { 1 << self.0 }
}

/// The buttons of one frame. Fixed width, as the peer format requires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ControlButtons {
    /// Rising edges.
    pub pressed: u32,
    /// Levels.
    pub held: u32,
    /// Falling edges.
    pub released: u32,
}

const fn with(bits: u32, button: ControlButton, on: bool) -> u32 {
    if on { bits | button.bit() } else { bits & !button.bit() }
}

impl ControlButtons {
    pub const NONE: Self = Self { pressed: 0, held: 0, released: 0 };

    /// These buttons, with `button` newly down. The level is stated apart
    /// ([`Self::hold`]): a tap can begin and end inside one tick.
    #[must_use]
    pub const fn press(self, button: ControlButton) -> Self { self.press_if(button, true) }
    #[must_use]
    pub const fn hold(self, button: ControlButton) -> Self { self.hold_if(button, true) }
    #[must_use]
    pub const fn release(self, button: ControlButton) -> Self { self.release_if(button, true) }

    #[must_use]
    pub const fn press_if(self, button: ControlButton, on: bool) -> Self {
        Self { pressed: with(self.pressed, button, on), ..self }
    }
    #[must_use]
    pub const fn hold_if(self, button: ControlButton, on: bool) -> Self {
        Self { held: with(self.held, button, on), ..self }
    }
    #[must_use]
    pub const fn release_if(self, button: ControlButton, on: bool) -> Self {
        Self { released: with(self.released, button, on), ..self }
    }

    /// A newer sample merged in: the level is the newest, the edges are kept.
    #[must_use]
    pub const fn merge_sample(self, sample: Self) -> Self {
        Self {
            pressed: self.pressed | sample.pressed,
            held: sample.held,
            released: self.released | sample.released,
        }
    }

    #[must_use]
    pub const fn levels_only(self) -> Self { Self { held: self.held, ..Self::NONE } }
}

impl crate::ControlFrame {
    pub const fn pressed(&self, button: ControlButton) -> bool { self.buttons.pressed & button.bit() != 0 }
    pub const fn held(&self, button: ControlButton) -> bool { self.buttons.held & button.bit() != 0 }
    pub const fn released(&self, button: ControlButton) -> bool { self.buttons.released & button.bit() != 0 }

    pub fn set_pressed(&mut self, button: ControlButton, on: bool) { self.buttons = self.buttons.press_if(button, on); }
    pub fn set_held(&mut self, button: ControlButton, on: bool) { self.buttons = self.buttons.hold_if(button, on); }
    pub fn set_released(&mut self, button: ControlButton, on: bool) { self.buttons = self.buttons.release_if(button, on); }
}

#[cfg(test)]
mod tests {
    use super::{ControlButton, ControlButtons};
    use crate::ControlFrame;

    /// A button the engine has no name for keeps the rules of a named one:
    /// both edges survive a tap inside a tick, and a tick takes them once.
    #[test]
    fn a_games_own_button_is_latched_like_any_other() {
        const STRUM: ControlButton = ControlButton::game(0);
        let down = ControlFrame { buttons: ControlButtons::NONE.press(STRUM).hold(STRUM), ..Default::default() };
        let up = ControlFrame { buttons: ControlButtons::NONE.release(STRUM), ..Default::default() };
        let tick = down.merge_sample(up);
        assert!(tick.pressed(STRUM) && tick.released(STRUM) && !tick.held(STRUM));
        assert!(!tick.pressed(ControlButton::JUMP));
        let next = down.levels_only();
        assert!(next.held(STRUM) && !next.pressed(STRUM));
    }
}
