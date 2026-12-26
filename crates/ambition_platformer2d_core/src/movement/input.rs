use std::marker::PhantomData;

use crate::reference_frame::{LocalAxes, WorldVec2};
use crate::Vec2;

/// `COUNT` must fit in the `u32` bitset (≤ 32), and `index` must be a stable, dense `0..COUNT`.
/// Implemented by [`MovementAction`] (and, later, any other action family that wants the same
/// edge storage).
pub trait ActionKey: Copy {
    const COUNT: usize;
    fn index(self) -> usize;
}

/// The closed set of movement-kernel actions — the gate through which input
/// reaches locomotion. The kernel dispatches on THIS, not on named booleans:
/// adding a movement verb is one variant here plus its handling, never a new
/// field threaded through every input struct.
///
/// Combat / interaction / reset are deliberately NOT here — they are not
/// movement-kernel primitives and live at their own seams (see the input
/// ownership split).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MovementAction {
    Jump,
    /// The shared BURST press. Dodge and dash are ONE input, which is why this
    /// names the channel and not one of its outcomes — what a press MEANS on a
    /// given body is [`crate::movement::BurstManeuver`], resolved from that
    /// body's abilities.
    Burst,
    Blink,
    FlyToggle,
    FastFall,
}

impl MovementAction {
    /// All variants, in index order — for iteration and exhaustive folds.
    pub const ALL: [MovementAction; 5] = [
        Self::Jump,
        Self::Burst,
        Self::Blink,
        Self::FlyToggle,
        Self::FastFall,
    ];
}

impl ActionKey for MovementAction {
    const COUNT: usize = 5;
    fn index(self) -> usize {
        self as usize
    }
}

/// The three edge states of one action this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edge {
    pub pressed: bool,
    pub held: bool,
    pub released: bool,
}

impl Edge {
    pub const NONE: Edge = Edge {
        pressed: false,
        held: false,
        released: false,
    };
}

/// Compact per-action edge storage: three `u32` bitsets (pressed / held /
/// released) indexed by an [`ActionKey`]. `Copy`, `Default`, and cheap to pass
/// by value; the kernel reads it through the typed accessors below rather than
/// indexing raw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionEdges<A> {
    pressed: u32,
    held: u32,
    released: u32,
    _marker: PhantomData<A>,
}

impl<A> ActionEdges<A> {
    /// All edges clear — usable in `const` context (unlike `Default`).
    pub const EMPTY: Self = Self {
        pressed: 0,
        held: 0,
        released: 0,
        _marker: PhantomData,
    };
}

impl<A> Default for ActionEdges<A> {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<A: ActionKey> ActionEdges<A> {
    #[inline]
    pub fn pressed(&self, action: A) -> bool {
        self.pressed & bit(action) != 0
    }
    #[inline]
    pub fn held(&self, action: A) -> bool {
        self.held & bit(action) != 0
    }
    #[inline]
    pub fn released(&self, action: A) -> bool {
        self.released & bit(action) != 0
    }
    /// All three edges of one action at once.
    pub fn get(&self, action: A) -> Edge {
        Edge {
            pressed: self.pressed(action),
            held: self.held(action),
            released: self.released(action),
        }
    }
    /// Overwrite one action's edges.
    pub fn set(&mut self, action: A, edge: Edge) {
        let b = bit(action);
        set_bit(&mut self.pressed, b, edge.pressed);
        set_bit(&mut self.held, b, edge.held);
        set_bit(&mut self.released, b, edge.released);
    }
    /// What is held, with no press and no release.
    pub fn held_only(self) -> Self {
        Self { pressed: 0, released: 0, ..self }
    }
    /// Whether one of `actions` has its press this tick.
    pub fn any_pressed(&self, actions: &[A]) -> bool {
        actions.iter().any(|&action| self.pressed(action))
    }
    /// Only the edges of `actions`; every other action reads as empty.
    #[must_use]
    pub fn only(self, actions: &[A]) -> Self {
        let kept = actions.iter().fold(0, |bits, &action| bits | bit(action));
        Self { pressed: self.pressed & kept, held: self.held & kept, released: self.released & kept, ..self }
    }
    /// The pressed, held and released sets as bits, for a snapshot.
    pub fn to_bits(self) -> [u32; 3] {
        [self.pressed, self.held, self.released]
    }
    /// The edges of [`to_bits`](Self::to_bits); `None` when a bit names no action.
    pub fn from_bits([pressed, held, released]: [u32; 3]) -> Option<Self> {
        let known = if A::COUNT >= 32 { u32::MAX } else { (1 << A::COUNT) - 1 };
        ((pressed | held | released) & !known == 0).then_some(Self { pressed, held, released, _marker: PhantomData })
    }
    /// Set one action's `pressed` bit alone (leaving held/released).
    pub fn set_pressed(&mut self, action: A, on: bool) {
        set_bit(&mut self.pressed, bit(action), on);
    }
    /// Set one action's `held` bit alone.
    pub fn set_held(&mut self, action: A, on: bool) {
        set_bit(&mut self.held, bit(action), on);
    }
    /// Set one action's `released` bit alone.
    pub fn set_released(&mut self, action: A, on: bool) {
        set_bit(&mut self.released, bit(action), on);
    }
    /// Builder form of [`set`](Self::set).
    #[must_use]
    pub fn with(mut self, action: A, edge: Edge) -> Self {
        self.set(action, edge);
        self
    }
}

#[inline]
fn bit<A: ActionKey>(action: A) -> u32 {
    debug_assert!(action.index() < A::COUNT && A::COUNT <= 32);
    1u32 << action.index()
}

#[inline]
fn set_bit(mask: &mut u32, bit: u32, on: bool) {
    if on {
        *mask |= bit;
    } else {
        *mask &= !bit;
    }
}

#[cfg(test)]
mod action_edge_tests {
    use super::*;

    #[test]
    fn edges_are_independent_per_action() {
        let mut edges = ActionEdges::<MovementAction>::default();
        edges.set(
            MovementAction::Jump,
            Edge {
                pressed: true,
                held: true,
                released: false,
            },
        );
        edges.set(
            MovementAction::Blink,
            Edge {
                pressed: false,
                held: false,
                released: true,
            },
        );

        assert!(edges.pressed(MovementAction::Jump));
        assert!(edges.held(MovementAction::Jump));
        assert!(!edges.released(MovementAction::Jump));

        assert!(edges.released(MovementAction::Blink));
        assert!(!edges.pressed(MovementAction::Blink));

        // Untouched actions read as empty — no bleed from the bitset.
        assert_eq!(edges.get(MovementAction::Burst), Edge::NONE);
        assert_eq!(edges.get(MovementAction::FastFall), Edge::NONE);
    }

    #[test]
    fn clearing_an_edge_does_not_touch_neighbors() {
        let held = Edge {
            held: true,
            ..Edge::NONE
        };
        let mut edges = ActionEdges::<MovementAction>::default()
            .with(MovementAction::Jump, held)
            .with(MovementAction::Burst, held);
        // Clear Jump; Burst must survive.
        edges.set(MovementAction::Jump, Edge::NONE);
        assert!(!edges.held(MovementAction::Jump));
        assert!(edges.held(MovementAction::Burst));
    }

    #[test]
    fn index_is_dense_and_within_the_bitset() {
        assert_eq!(MovementAction::COUNT, MovementAction::ALL.len());
        for (i, action) in MovementAction::ALL.iter().enumerate() {
            assert_eq!(action.index(), i);
            assert!(action.index() < 32);
        }
    }
}

/// Game-action input for one simulation frame — the resolved motion intent.
///
/// Keyboard/gamepad remapping belongs in the presentation layer, and
/// screen-vs-body input-frame accommodation belongs at the controller seam.
/// Every directional field here carries its frame in its TYPE: by the time an
/// `InputState` reaches the movement kernel, all frame resolution has already
/// happened against the same [`crate::MotionFrame`] the kernel will step with.
///
/// - [`LocalAxes`] — controlled-body-local (`+x` side/right, `+y` toward-feet);
/// - [`WorldVec2`] — world-space, resolved through a controller frame policy at
///   the seam.
///
/// Raw [`crate::ScreenAxes`] never appear below the seam.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputState {
    /// Locomotion stick in the controlled body's local frame — what this body is
    /// ALLOWED to move by this tick.
    pub axes: LocalAxes,
    /// The same stick BEFORE a playing move damped it, when something did.
    /// `None` means nothing damped it and [`Self::axes`] IS the stick.
    ///
    /// ⭐⭐ FORBIDDING AN ACTION MUST NOT ERASE THE STATE THAT RECOGNISES THE
    /// NEXT INPUT. A rooted move scales `axes` to zero, and the initial dash
    /// remembers direction by comparing this tick's stick against last tick's —
    /// so a player who simply HELD right through an attack read as "let go, then
    /// pressed right again" the moment it ended, and was handed a free
    /// full-speed dash they never asked for.
    ///
    /// ⛔ ONLY EDGE DETECTION READS THIS. What the body may DO still comes from
    /// `axes`: a rooted body that presses a fresh direction must not dash out of
    /// its own recovery.
    pub undamped_axes: Option<LocalAxes>,
    /// The locomotion-verb edges — jump / burst / blink / fly-toggle / fast-fall.
    /// The kernel dispatches locomotion on [`MovementAction`] through the typed
    /// accessors below ([`Self::jump_pressed`] …), never on raw fields.
    pub movement: ActionEdges<MovementAction>,
    /// WORLD-space quick-blink direction, already resolved through the movement
    /// frame mode at the input seam. The engine consumes this directly (it does
    /// NOT re-derive blink direction from the local `axes`), so quick blink is
    /// locomotion-framed and gravity-correct without the engine knowing the
    /// gravity frame. Zero → fall back to facing.
    pub blink_quick_dir: WorldVec2,
    /// WORLD-space precision-blink steer vector for the current frame, resolved
    /// through the *aim* frame mode at the seam (screen-directed by default).
    /// Magnitude carries the stick deflection; the engine integrates it into the
    /// precision aim offset. Decoupled from `blink_quick_dir` so quick blink and
    /// precision blink can use different frame policies on the same stick.
    pub blink_aim_step: WorldVec2,
    // --- Movement-kernel signals sourced from NON-locomotion buttons. ---
    // These gate movement-adjacent mechanics (slash-recoil + ledge get-up,
    // ledge climb-confirm, the reset/respawn flag, shield deploy + dodge roll),
    // so the kernel genuinely reads them — but they are NOT locomotion verbs and
    // are deliberately kept as explicit named fields rather than broadened into
    // `MovementAction`.
    pub attack_pressed: bool,
    /// Dedicated downward/pogo slash action. This is separate from
    /// `attack_pressed` so layouts can expose four main face-button verbs.
    pub pogo_pressed: bool,
    /// Generic context/confirm input. The engine only uses this for mechanics
    /// that are already movement-owned (currently ledge pull-up confirm); room
    /// interactions remain sandbox-owned.
    pub interact_pressed: bool,
    pub reset_pressed: bool,
    /// Shield button is currently held. When the `shield` ability is active,
    /// holding this deploys the bubble; releasing drops it. The first
    /// `parry_window_time` seconds after activation are the parry window (full
    /// invulnerability).
    pub shield_held: bool,
    /// Stop a grounded side step with the body's middle over the floor.
    /// A controller or the current move can request this constraint.
    pub holds_floor_edge: bool,
    /// What the move playing does to ledge catching this tick
    /// ([`crate::LedgeCatchGate`]); the ruleset's when no move says.
    pub ledge_catch: crate::LedgeCatchGate,
    /// Real, unscaled frame duration supplied by the presentation layer.
    ///
    /// Most simulation uses the scaled `raw_dt`, but precision-blink aiming is
    /// a control/UI gesture: the cursor should stay responsive even when game
    /// time is nearly frozen. If zero, the engine falls back to scaled dt.
    pub control_dt: f32,
}

impl InputState {
    /// The input for a later part of a step that spent this one: what is held
    /// goes on, and a press or a release does not occur again.
    pub fn after_its_edges(self) -> Self {
        Self {
            movement: self.movement.held_only(),
            blink_aim_step: WorldVec2::ZERO,
            attack_pressed: false,
            pogo_pressed: false,
            interact_pressed: false,
            reset_pressed: false,
            ..self
        }
    }

    /// The locomotion stick in the controlled body's local acceleration frame,
    /// as a bare vector for kernel-internal math.
    pub const fn local_axis(self) -> Vec2 {
        self.axes.vec()
    }

    /// What the PLAYER is HOLDING, as opposed to what this body is allowed to
    /// move by — see [`Self::undamped_axes`]. Read by edge detection only.
    pub const fn steer_axis(self) -> Vec2 {
        match self.undamped_axes {
            Some(axes) => axes.vec(),
            None => self.axes.vec(),
        }
    }

    /// Convenience constructor for a locomotion-only intent.
    pub const fn with_axes(x: f32, y: f32) -> Self {
        let mut input = Self::const_default();
        input.axes = LocalAxes::new(x, y);
        input
    }

    const fn const_default() -> Self {
        Self {
            axes: LocalAxes::ZERO,
            undamped_axes: None,
            movement: ActionEdges::EMPTY,
            blink_quick_dir: WorldVec2::ZERO,
            blink_aim_step: WorldVec2::ZERO,
            attack_pressed: false,
            pogo_pressed: false,
            interact_pressed: false,
            reset_pressed: false,
            shield_held: false,
            holds_floor_edge: false,
            ledge_catch: crate::LedgeCatchGate::Rules,
            control_dt: 0.0,
        }
    }

    // --- Typed locomotion accessors: the kernel reads these, never the raw
    //     `movement` bitset. Each delegates to `ActionEdges` by `MovementAction`. ---
    #[inline]
    pub fn jump_pressed(&self) -> bool {
        self.movement.pressed(MovementAction::Jump)
    }
    #[inline]
    pub fn jump_held(&self) -> bool {
        self.movement.held(MovementAction::Jump)
    }
    #[inline]
    pub fn jump_released(&self) -> bool {
        self.movement.released(MovementAction::Jump)
    }
    #[inline]
    pub fn burst_pressed(&self) -> bool {
        self.movement.pressed(MovementAction::Burst)
    }
    #[inline]
    pub fn blink_pressed(&self) -> bool {
        self.movement.pressed(MovementAction::Blink)
    }
    #[inline]
    pub fn blink_held(&self) -> bool {
        self.movement.held(MovementAction::Blink)
    }
    #[inline]
    pub fn blink_released(&self) -> bool {
        self.movement.released(MovementAction::Blink)
    }
    #[inline]
    pub fn fly_toggle_pressed(&self) -> bool {
        self.movement.pressed(MovementAction::FlyToggle)
    }
    #[inline]
    pub fn fast_fall_pressed(&self) -> bool {
        self.movement.pressed(MovementAction::FastFall)
    }

    /// Set one locomotion action's edges — the construction-side counterpart to
    /// the accessors, used by the input bridges and tests.
    pub fn set_movement(&mut self, action: MovementAction, edge: Edge) {
        self.movement.set(action, edge);
    }
}
