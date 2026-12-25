use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use crate::{Vec2, collision_semantics::Contact};

use super::MovementOp;

/// Semantic change in gravity-relative ground support across one movement
/// step. Initialization is explicit so a fresh body resting on authored floor
/// geometry does not impersonate a landing, while a body spawned airborne can
/// still land during its very first integration step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GroundContactTransition {
    /// A known contact baseline existed and did not change this step.
    #[default]
    Unchanged,
    /// The body's first contact sample found it supported, and it remained
    /// supported through this step.
    InitializedGrounded,
    /// The body's first contact sample found it airborne, and it remained
    /// airborne through this step.
    InitializedAirborne,
    /// A known airborne baseline became supported during this step.
    Landed {
        impact_speed: f32,
        /// This body did not choose to be here: it was still falling out of a
        /// launch when the floor arrived (`AxisManeuverState::tumble_until_landing`
        /// on the way in). A crash, not a landing.
        ///
        /// ⛔ presentation must not re-derive this from `MovementOp::Knockdown`.
        /// That op is emitted by the control phase, which PRECEDES integration,
        /// so it sees `on_ground` only the tick after touchdown and is never in
        /// the same bundle as the impact speed that measured the fall — a splat
        /// built on the pair reads zero forever.
        involuntary: bool,
    },
    /// A known supported baseline became airborne during this step.
    LeftGround,
}

impl GroundContactTransition {
    pub const fn landing_impact_speed(self) -> Option<f32> {
        match self {
            Self::Landed { impact_speed, .. } => Some(impact_speed),
            _ => None,
        }
    }

    /// Did this step end in a CRASH — a landing the body did not choose?
    ///
    /// `false` for every transition that is not a landing, so a consumer asking
    /// "was that a splat" needs no match of its own.
    pub const fn landed_involuntarily(self) -> bool {
        matches!(self, Self::Landed { involuntary: true, .. })
    }
}

/// Why the body's owner is being asked to apply its reset policy this step.
///
/// The distinction is not cosmetic: "left the world" is the blast zone every
/// platform fighter is built on, and it has to survive the seam to be built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetCause {
    /// The reset verb, pressed by whoever is driving this body. Not hazardous —
    /// nothing hurt the body, it asked.
    Requested,
    /// The body overlapped a hazard volume authored into the world.
    Hazard,
    /// The body was in water it cannot swim in.
    Drowned,
    /// The body passed the world's bounds along the fall direction, further
    /// than [`crate::world::WorldEdgeMargins::fall`]. Gravity-relative, so this is "fell out"
    /// under any gravity direction, not just downward.
    LeftTheWorld,
}

impl ResetCause {
    /// Whether the world did this TO the body, as opposed to the body asking.
    /// This is the predicate the old `hazard` bool carried, kept as a named
    /// question so reaction code does not re-derive it by listing variants.
    pub const fn is_hazardous(self) -> bool {
        !matches!(self, Self::Requested)
    }
}

/// Engine event emitted when a blink teleports the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlinkEvent {
    pub from: Vec2,
    pub to: Vec2,
    pub precision: bool,
}

/// Ordered contacts from one movement step. A settled result shares its list
/// with each step that reuses it. A step that edits contacts gets its own list.
#[derive(Clone, Debug)]
pub struct StepContacts(ContactStorage);

#[derive(Clone, Debug)]
enum ContactStorage {
    Owned(Vec<Contact>),
    Shared(Arc<Vec<Contact>>),
}

impl Default for StepContacts {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl From<Vec<Contact>> for StepContacts {
    fn from(contacts: Vec<Contact>) -> Self {
        Self(ContactStorage::Owned(contacts))
    }
}

impl PartialEq for StepContacts {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Deref for StepContacts {
    type Target = Vec<Contact>;

    fn deref(&self) -> &Self::Target {
        match &self.0 {
            ContactStorage::Owned(contacts) => contacts,
            ContactStorage::Shared(contacts) => contacts,
        }
    }
}

impl DerefMut for StepContacts {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match &mut self.0 {
            ContactStorage::Owned(contacts) => contacts,
            ContactStorage::Shared(contacts) => Arc::make_mut(contacts),
        }
    }
}

impl<'a> IntoIterator for &'a StepContacts {
    type Item = &'a Contact;
    type IntoIter = std::slice::Iter<'a, Contact>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl StepContacts {
    pub(super) fn share(&mut self) {
        if let ContactStorage::Owned(contacts) = &mut self.0 {
            if !contacts.is_empty() {
                self.0 = ContactStorage::Shared(Arc::new(std::mem::take(contacts)));
            }
        }
    }

    fn append(&mut self, other: Self) {
        if self.is_empty() {
            *self = other;
        } else if !other.is_empty() {
            self.extend(match other.0 {
                ContactStorage::Owned(contacts) => contacts,
                ContactStorage::Shared(contacts) => Arc::unwrap_or_clone(contacts),
            });
        }
    }
}

/// Vertical motion in the body's local gravity frame after a movement step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AirborneArc {
    #[default]
    Unchanged,
    Rising,
    Apex,
    Falling,
    Other,
}

/// Engine events emitted by one player simulation step.
#[derive(Clone, Debug, Default)]
pub struct FrameEvents {
    pub motion_refusal: Option<crate::frame::thread::Refusal>,
    pub operations: Vec<MovementOp>,
    /// The attack press came during a grounded run, before slash recoil.
    pub attack_from_run: bool,
    pub blinks: Vec<BlinkEvent>,
    /// Why this step is asking the body's owner to apply its reset policy, or
    /// `None` if it is not. Replaces the old `reset`/`hazard` bool pair, which
    /// could say THAT the world reset a body but never WHICH world did it.
    pub reset: Option<ResetCause>,
    /// The body's semantic ground-support transition for this movement step.
    /// Presentation and gameplay reactions consume this rather than deriving
    /// edges from default-initialized booleans.
    pub ground_contact: GroundContactTransition,
    pub airborne_arc: AirborneArc,
    /// Signed travel along ground from body movement. Support carry is separate.
    pub ground_travel: f32,
    pub contacts: StepContacts,
    /// Axes on which the solids claiming the body admitted NO position this
    /// step — the body is over-constrained (crushed) between two surfaces. At
    /// most one per world axis.
    ///
    /// the kernel reports it and decides nothing about it, the same split
    /// [`ResetCause`] states: damage, death, a stock, a respawn, a forced
    /// displacement or crush immunity are the owner's policy. Nothing in the
    /// engine consumes this yet, deliberately.
    pub constraint_conflicts: Vec<crate::collision_semantics::AxisConstraintConflict>,
    /// Each time the body's root went into another chart this step, in
    /// order (portal M2). The body ends the step in the last one's exit chart.
    pub chart_changes: Vec<ChartChange>,
}

/// The kernel stopped the step where the body's root crossed an admitted
/// link, moved the root through it and continued the rest of the step in the
/// exit's chart (portal M2).
#[derive(Clone, Debug, PartialEq)]
pub struct ChartChange {
    /// The link the root went in by.
    pub link: crate::frame::thread::PortalLink,
    /// Its apertures at the crossing.
    pub pose: crate::frame::thread::PortalLinkPose,
    /// When in the world tick the root crossed.
    pub world_time: f64,
    /// Where it crossed, in the chart it left.
    pub point: Vec2,
    pub transfer: crate::frame::RootTransfer,
    /// The travel before the crossing, in the chart it left.
    pub before: crate::SweepSample,
}

impl FrameEvents {
    /// Merge another event bundle into this frame.
    ///
    /// This is used by the two-clock update path: control/intent is processed
    /// in real time, then physical evolution is processed in scaled game time.
    pub fn extend(&mut self, other: FrameEvents) {
        self.motion_refusal = self.motion_refusal.take().or(other.motion_refusal);
        self.operations.extend(other.operations);
        self.attack_from_run |= other.attack_from_run;
        self.blinks.extend(other.blinks);
        // The FIRST cause across the two clocks wins. A body that asked to
        // reset during the control pass and then drifted out of the world
        // during the physics pass was reset by its own request; the void got
        // there second and is reporting a body that is already leaving.
        self.reset = self.reset.or(other.reset);
        if other.ground_contact != GroundContactTransition::Unchanged {
            self.ground_contact = other.ground_contact;
        }
        if other.airborne_arc != AirborneArc::Unchanged {
            self.airborne_arc = other.airborne_arc;
        }
        self.ground_travel += other.ground_travel;
        self.contacts.append(other.contacts);
        self.constraint_conflicts.extend(other.constraint_conflicts);
        self.chart_changes.extend(other.chart_changes);
    }
}

/// Movement facts from one body step. Downstream domains read this component.
#[derive(bevy_ecs::prelude::Component, Default)]
pub struct BodyFrameOutput {
    pub events: FrameEvents,
    pub reset: Option<BodyReset>,
    /// The simulation context that published this output.
    pub stamp: Option<BodyStepStamp>,
}

impl BodyFrameOutput {
    /// Return the events for this tick when the caller has a simulation clock.
    pub fn events_at(&self, tick: Option<u64>) -> Option<&FrameEvents> {
        match (self.stamp, tick) {
            (Some(stamp), Some(tick)) if stamp.tick != tick => None,
            _ => Some(&self.events),
        }
    }
}

/// A movement reset cause and the body position before reset policy runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyReset {
    pub cause: ResetCause,
    pub origin: Vec2,
}

/// Source context for derived movement facts. Scope IDs stay inside the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyStepStamp {
    pub tick: u64,
    pub room: Option<u32>,
    pub session: Option<u64>,
}
