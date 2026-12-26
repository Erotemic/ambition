//! A shutter on a loading zone: something that opens and closes over time and
//! lets a body through only when it is fully open. A gate portal and a door
//! lock are both one. What commands it, and how long it takes, is the owner's.

use std::collections::BTreeMap;

use ambition_platformer2d_core::snapshot::{checksum_bytes, put_f32, put_str, put_u64, put_u8};
use ambition_platformer2d_shared_tangle::lifecycle::{take_rewound, LiveRoomInstance, RoomWrite};
use bevy_ecs::component::Mutable;
use bevy_ecs::prelude::{Component, Resource, World};

/// How far open one shutter is. The elapsed time of a moving one is rollback
/// state, so its animation is a pure function of the simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ShutterPhase {
    #[default]
    Shut,
    Opening { elapsed: f32 },
    /// The zone is used as if it had no shutter.
    Open,
    Closing { elapsed: f32 },
}

impl ShutterPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shut => "shut",
            Self::Opening { .. } => "opening",
            Self::Open => "open",
            Self::Closing { .. } => "closing",
        }
    }

    pub fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }

    /// The phase at rest that `wants_open` asks for.
    pub fn settled(wants_open: bool) -> Self {
        if wants_open { Self::Open } else { Self::Shut }
    }

    /// The bytes a checksum folds. An added variant must state its own.
    fn put(self, bytes: &mut Vec<u8>) {
        let (tag, elapsed) = match self {
            Self::Shut => (0, None),
            Self::Opening { elapsed } => (1, Some(elapsed)),
            Self::Open => (2, None),
            Self::Closing { elapsed } => (3, Some(elapsed)),
        };
        put_u8(bytes, tag);
        if let Some(elapsed) = elapsed {
            put_f32(bytes, elapsed);
        }
    }
}

/// How long a shutter takes, in seconds of the simulation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShutterTimes {
    pub open_s: f32,
    pub close_s: f32,
}

impl ShutterTimes {
    /// Advance `phase` one tick toward `wants_open`. A shutter that turns
    /// round mid-way starts back from the same point of its animation.
    pub fn tick(self, phase: &mut ShutterPhase, wants_open: bool, dt: f32) {
        match phase {
            ShutterPhase::Shut => {
                if wants_open {
                    *phase = ShutterPhase::Opening { elapsed: 0.0 };
                }
            }
            ShutterPhase::Opening { elapsed } => {
                *elapsed += dt;
                if !wants_open {
                    let opened = (*elapsed / self.open_s).clamp(0.0, 1.0);
                    *phase = ShutterPhase::Closing { elapsed: self.close_s * (1.0 - opened) };
                } else if *elapsed >= self.open_s {
                    *phase = ShutterPhase::Open;
                }
            }
            ShutterPhase::Open => {
                if !wants_open {
                    *phase = ShutterPhase::Closing { elapsed: 0.0 };
                }
            }
            ShutterPhase::Closing { elapsed } => {
                *elapsed += dt;
                if wants_open {
                    let closed = (*elapsed / self.close_s).clamp(0.0, 1.0);
                    *phase = ShutterPhase::Opening { elapsed: self.open_s * (1.0 - closed) };
                } else if *elapsed >= self.close_s {
                    *phase = ShutterPhase::Shut;
                }
            }
        }
    }

    /// How far through its opening or its closing the shutter is, from 0 to 1.
    /// `None` at rest. Presentation draws from this value, so the drawing
    /// cannot run ahead of or behind the phase, and a close that turns round
    /// mid-way opens again from the same frame.
    pub fn progress(self, phase: ShutterPhase) -> Option<f32> {
        match phase {
            ShutterPhase::Opening { elapsed } => Some((elapsed / self.open_s).clamp(0.0, 1.0)),
            ShutterPhase::Closing { elapsed } => Some((elapsed / self.close_s).clamp(0.0, 1.0)),
            ShutterPhase::Shut | ShutterPhase::Open => None,
        }
    }

    /// How open the shutter is, from 0 (shut) to 1 (open).
    pub fn openness(self, phase: ShutterPhase) -> f32 {
        match phase {
            ShutterPhase::Shut => 0.0,
            ShutterPhase::Open => 1.0,
            ShutterPhase::Opening { .. } => self.progress(phase).unwrap_or(0.0),
            ShutterPhase::Closing { .. } => 1.0 - self.progress(phase).unwrap_or(1.0),
        }
    }
}

/// The live phase of each zone's shutter: rollback state, kept apart from what
/// is authored, which a rewind must not change. The `BTreeMap` gives every
/// reader and the checksum one order.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct ZoneShutters {
    pub phases: BTreeMap<String, ShutterPhase>,
}

impl ZoneShutters {
    /// A zone with no recorded phase is `Shut`, so a shutter that no tick has
    /// reached lets nobody through.
    pub fn phase(&self, zone_id: &str) -> ShutterPhase {
        self.phases.get(zone_id).copied().unwrap_or_default()
    }

    /// The phase slot of a zone, made `Shut` on first touch.
    pub fn phase_mut(&mut self, zone_id: &str) -> &mut ShutterPhase {
        self.phases.entry(zone_id.to_owned()).or_default()
    }

    pub fn is_open(&self, zone_id: &str) -> bool {
        self.phase(zone_id).is_open()
    }

    /// The value projection of a rollback registration, in key order. It folds
    /// the elapsed time, because that decides when `Opening` becomes `Open`.
    pub fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.phases.len() as u64);
        for (zone_id, phase) in &self.phases {
            put_str(&mut bytes, zone_id);
            phase.put(&mut bytes);
        }
        checksum_bytes(&bytes)
    }
}

/// The phase changes that live rooms' shutters made, each with the phase it
/// replaced, so a rewound room puts its shutters back (ISL-2d). A phase is an
/// integral of the sim clock and the replay runs the room's ticks again, so a
/// phase the rewind kept would open twice as far. Bookkeeping for a rewind,
/// not a fact: kept only within the rewind horizon.
#[derive(Clone, Debug, Default)]
pub struct ShutterWrites {
    writes: Vec<(RoomWrite, String, Option<ShutterPhase>)>,
}

impl ShutterWrites {
    /// `zone_id`'s phase changed from `replaced` (`None`: it had none) on
    /// `written`.
    pub fn record(&mut self, written: RoomWrite, zone_id: &str, replaced: Option<ShutterPhase>) {
        self.writes.retain(|(write, ..)| !write.beyond_the_horizon(written.tick));
        self.writes.push((written, zone_id.to_owned(), replaced));
    }

    /// Entity-free value projection, in write order.
    pub fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.writes.len() as u64);
        for (written, zone_id, replaced) in &self.writes {
            put_u64(&mut bytes, u64::from(written.room.ordinal()));
            put_u64(&mut bytes, written.tick);
            put_str(&mut bytes, zone_id);
            match replaced {
                Some(phase) => phase.put(&mut bytes),
                None => put_u8(&mut bytes, u8::MAX),
            }
        }
        checksum_bytes(&bytes)
    }
}

/// The room retractor of one kind of shutter, whose phases are the resource
/// `P` and whose log is the resource `W`: `room` rewinds to `saved_at`, so the
/// phase changes it made after that tick are undone, newest first.
pub fn retract_room_shutters<P, W>(world: &mut World, room: LiveRoomInstance, saved_at: u64)
where
    P: Resource + Component<Mutability = Mutable> + AsMut<ZoneShutters>,
    W: Resource + Component<Mutability = Mutable> + AsMut<ShutterWrites>,
{
    let Some(log) = world.get_resource_mut::<W>() else { return };
    let taken = take_rewound(log.map_unchanged(|log| &mut log.as_mut().writes), room, saved_at, |(write, ..)| *write);
    if taken.is_empty() {
        return;
    }
    let Some(mut shutters) = world.get_resource_mut::<P>() else { return };
    let ZoneShutters { phases } = (*shutters).as_mut();
    for (_, zone_id, replaced) in taken {
        match replaced {
            Some(phase) => {
                phases.insert(zone_id, phase);
            }
            None => {
                phases.remove(&zone_id);
            }
        }
    }
}

/// The phases and the write log of one kind of shutter, as two resources of
/// their own: a rollback row and a session reset name a type.
macro_rules! shutter_resources {
    ($(#[$phases_doc:meta])* $phases:ident, $(#[$log_doc:meta])* $log:ident) => {
        $(#[$phases_doc])*
        #[derive(bevy_ecs::prelude::Resource, Default, Debug, Clone, PartialEq)]
        pub struct $phases(pub super::shutter::ZoneShutters);

        $(#[$log_doc])*
        #[derive(bevy_ecs::prelude::Resource, Default, Debug, Clone)]
        pub struct $log(pub super::shutter::ShutterWrites);

        super::shutter::shutter_resources!(@wraps $phases, super::shutter::ZoneShutters);
        super::shutter::shutter_resources!(@wraps $log, super::shutter::ShutterWrites);
    };
    (@wraps $outer:ident, $inner:ty) => {
        impl std::ops::Deref for $outer {
            type Target = $inner;
            fn deref(&self) -> &$inner {
                &self.0
            }
        }
        impl std::ops::DerefMut for $outer {
            fn deref_mut(&mut self) -> &mut $inner {
                &mut self.0
            }
        }
        impl AsMut<$inner> for $outer {
            fn as_mut(&mut self) -> &mut $inner {
                &mut self.0
            }
        }
    };
}
pub(crate) use shutter_resources;

#[cfg(test)]
mod tests {
    use super::*;

    const TIMES: ShutterTimes = ShutterTimes { open_s: 0.6, close_s: 0.3 };

    #[test]
    fn a_shutter_opens_and_shuts_in_its_own_times() {
        let mut phase = ShutterPhase::default();
        assert_eq!(phase, ShutterPhase::Shut);
        // The tick that leaves a phase at rest starts the next at zero.
        TIMES.tick(&mut phase, true, 1.0);
        assert_eq!(phase, ShutterPhase::Opening { elapsed: 0.0 });
        TIMES.tick(&mut phase, true, 0.59);
        assert!(!phase.is_open(), "{phase:?}");
        TIMES.tick(&mut phase, true, 0.02);
        assert_eq!(phase, ShutterPhase::Open);
        TIMES.tick(&mut phase, true, 1.0);
        assert_eq!(phase, ShutterPhase::Open, "it stays open while it is wanted");
        TIMES.tick(&mut phase, false, 1.0);
        assert_eq!(phase, ShutterPhase::Closing { elapsed: 0.0 });
        TIMES.tick(&mut phase, false, 0.31);
        assert_eq!(phase, ShutterPhase::Shut);
    }

    /// It turns round from the same picture, so two timelines that differ do
    /// not come together when they turn.
    #[test]
    fn a_shutter_that_turns_round_keeps_its_place() {
        for part in [0.25, 0.75] {
            let mut phase = ShutterPhase::Opening { elapsed: TIMES.open_s * part };
            TIMES.tick(&mut phase, false, 0.0);
            assert!(matches!(phase, ShutterPhase::Closing { .. }), "{phase:?}");
            assert!((TIMES.openness(phase) - part).abs() < 1e-5, "{phase:?}");
            TIMES.tick(&mut phase, true, 0.0);
            assert!(matches!(phase, ShutterPhase::Opening { .. }), "{phase:?}");
            assert!((TIMES.openness(phase) - part).abs() < 1e-5, "{phase:?}");
        }
    }

    fn shutters(entries: &[(&str, ShutterPhase)]) -> ZoneShutters {
        let mut shutters = ZoneShutters::default();
        for (zone_id, phase) in entries {
            *shutters.phase_mut(zone_id) = *phase;
        }
        shutters
    }

    /// Two peers that disagree about when a shutter opens must disagree here,
    /// while each of their zones is present.
    #[test]
    fn the_checksum_sees_the_time_and_the_phase_and_not_the_order() {
        let of = |phase| shutters(&[("gate.a", phase)]).checksum();
        let tick = 1.0 / 60.0;
        assert_eq!(of(ShutterPhase::Opening { elapsed: tick }), of(ShutterPhase::Opening { elapsed: tick }));
        let all = [
            of(ShutterPhase::Shut),
            of(ShutterPhase::Opening { elapsed: tick }),
            of(ShutterPhase::Opening { elapsed: 2.0 * tick }),
            of(ShutterPhase::Open),
            of(ShutterPhase::Closing { elapsed: tick }),
        ];
        let distinct: std::collections::BTreeSet<u64> = all.into_iter().collect();
        assert_eq!(distinct.len(), all.len());

        let entries = [("b", ShutterPhase::Open), ("a", ShutterPhase::Shut), ("c", ShutterPhase::Closing { elapsed: 0.1 })];
        let mut turned = entries;
        turned.reverse();
        assert_eq!(shutters(&entries).checksum(), shutters(&turned).checksum());
    }
}
