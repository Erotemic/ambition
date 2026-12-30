//! Drag accumulation: `DragScrollState` turns continuous pointer/touch motion
//! into discrete row-scroll steps so swipe-scroll reuses the same navigation path
//! as arrow-key/d-pad row movement.

use bevy::prelude::Vec2;

/// Accumulates pointer/touch drag into discrete menu scroll steps.
///
/// Bevy touch/cursor positions are top-left-origin. A phone-style swipe up
/// has negative `dy`, which should become negative `scroll_y` so menus move
/// to the next row through the same path as a down-arrow press.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragScrollState {
    last_pos: Option<Vec2>,
    accumulated_steps: f32,
    dragging: bool,
}

impl DragScrollState {
    /// Feed the current pointer position. Returns whole row-scroll steps.
    ///
    /// Passing `None` resets the gesture. Tiny hand tremors are ignored until
    /// `deadzone_px` is exceeded; partial rows stay accumulated so a series of
    /// small mobile drags still advances the menu.
    pub fn update(
        &mut self,
        pos: Option<Vec2>,
        pixels_per_step: f32,
        deadzone_px: f32,
        max_steps_per_frame: f32,
    ) -> f32 {
        let Some(pos) = pos else {
            self.reset();
            return 0.0;
        };
        let mut steps = 0.0;
        if let Some(last) = self.last_pos {
            let dy = pos.y - last.y;
            if !self.dragging && dy.abs() < deadzone_px {
                // Keep the start position until the gesture clears the dead zone.
                return 0.0;
            }
            self.dragging = true;
            self.accumulated_steps += dy / pixels_per_step.max(1.0);
            steps = self
                .accumulated_steps
                .trunc()
                .clamp(-max_steps_per_frame.abs(), max_steps_per_frame.abs());
            if steps != 0.0 {
                self.accumulated_steps -= steps;
            }
        }
        self.last_pos = Some(pos);
        steps
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_drags_accumulate_into_discrete_steps() {
        let mut drag = DragScrollState::default();
        assert_eq!(
            drag.update(Some(Vec2::new(0.0, 100.0)), 30.0, 3.0, 5.0),
            0.0
        );
        assert_eq!(drag.update(Some(Vec2::new(0.0, 88.0)), 30.0, 3.0, 5.0), 0.0);
        assert_eq!(
            drag.update(Some(Vec2::new(0.0, 70.0)), 30.0, 3.0, 5.0),
            -1.0
        );
    }

    #[test]
    fn the_dead_zone_applies_once_per_gesture() {
        let mut drag = DragScrollState::default();
        let rows: f32 = (0..=100)
            .map(|frame| drag.update(Some(Vec2::new(0.0, -2.0 * frame as f32)), 30.0, 3.0, 5.0))
            .sum();
        assert_eq!(rows, -6.0);
    }

    #[test]
    fn reset_discards_partial_drag() {
        let mut drag = DragScrollState::default();
        drag.update(Some(Vec2::new(0.0, 100.0)), 30.0, 3.0, 5.0);
        drag.update(Some(Vec2::new(0.0, 88.0)), 30.0, 3.0, 5.0);
        drag.reset();
        assert_eq!(drag.update(Some(Vec2::new(0.0, 70.0)), 30.0, 3.0, 5.0), 0.0);
    }
}
