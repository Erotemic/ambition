//! Current ignition requests from simulation producers.

use std::collections::BTreeMap;

use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use bevy::prelude::{Entity, Resource};

use crate::ignition::{IgnitionIntent, IgnitionSource, MAX_SOURCES_PER_SUBJECT};

const RENEWAL_GRACE: u8 = 2;

#[derive(Resource, Default)]
pub struct IgnitionLeases {
    subjects: BTreeMap<Entity, Subject>,
    serial: u64,
    clear_serial: u64,
    restored_rooms: BTreeMap<LiveRoomInstance, u64>,
}

struct Subject {
    room: Option<LiveRoomInstance>,
    leases: BTreeMap<IgnitionSource, Lease>,
}

struct Lease {
    intent: IgnitionIntent,
    name: String,
    remaining: u8,
}

impl IgnitionLeases {
    pub fn is_empty(&self) -> bool {
        self.subjects.is_empty()
    }

    /// Replace the input from one source. Renew the grace on each request.
    pub fn renew(
        &mut self,
        body: Entity,
        room: Option<LiveRoomInstance>,
        source: IgnitionSource,
        look: String,
        intent: IgnitionIntent,
    ) -> bool {
        if intent.intensity == 0.0 {
            if let Some(subject) = self.subjects.get_mut(&body) {
                subject.leases.remove(&source);
                if subject.leases.is_empty() {
                    self.subjects.remove(&body);
                }
            }
            return true;
        }
        let subject = self.subjects.entry(body).or_insert_with(|| Subject {
            room,
            leases: BTreeMap::new(),
        });
        if subject.leases.len() >= MAX_SOURCES_PER_SUBJECT && !subject.leases.contains_key(&source)
        {
            return false;
        }
        subject.room = room;
        subject.leases.insert(
            source,
            Lease {
                name: look,
                intent,
                remaining: RENEWAL_GRACE,
            },
        );
        true
    }

    pub fn requested_look(&self, body: Entity, source: &IgnitionSource) -> Option<&str> {
        self.subjects
            .get(&body)?
            .leases
            .get(source)
            .map(|lease| lease.name.as_str())
    }

    pub fn winners(&self) -> impl Iterator<Item = (Entity, &IgnitionSource, &str, IgnitionIntent)> {
        self.subjects.keys().filter_map(|&body| {
            self.winner(body)
                .map(|(source, look, intent)| (body, source, look, intent))
        })
    }

    pub fn winner(&self, body: Entity) -> Option<(&IgnitionSource, &str, IgnitionIntent)> {
        let (source, lease) =
            self.subjects
                .get(&body)?
                .leases
                .iter()
                .max_by(|(left, a), (right, b)| {
                    left.priority(a.intent.intensity, right, b.intent.intensity)
                })?;
        Some((source, lease.name.as_str(), lease.intent))
    }

    /// Read the current occurrence. A false advance keeps its remaining grace.
    /// An absent answer retires the occurrence.
    pub fn reconcile(
        &mut self,
        mut current: impl FnMut(
            Entity,
            Option<LiveRoomInstance>,
        ) -> Option<(Option<LiveRoomInstance>, bool)>,
    ) {
        self.subjects.retain(|&body, subject| {
            let Some((room, advance)) = current(body, subject.room) else {
                return false;
            };
            subject.room = room;
            if advance {
                subject.leases.retain(|_, lease| {
                    let live = lease.remaining > 0;
                    lease.remaining = lease.remaining.saturating_sub(1);
                    live
                });
            }
            !subject.leases.is_empty()
        });
    }

    /// The last restore cut that affects this room's visual cache.
    pub fn restore_serial(&self, room: Option<LiveRoomInstance>) -> u64 {
        room.and_then(|room| self.restored_rooms.get(&room).copied())
            .unwrap_or(self.clear_serial)
    }

    pub fn clear_room(&mut self, room: LiveRoomInstance) {
        self.subjects
            .retain(|_, subject| subject.room != Some(room));
        self.serial += 1;
        self.restored_rooms.insert(room, self.serial);
    }

    pub fn clear(&mut self) {
        self.subjects.clear();
        self.restored_rooms.clear();
        self.serial += 1;
        self.clear_serial = self.serial;
    }

    pub fn retain_rooms(&mut self, mut live: impl FnMut(LiveRoomInstance) -> bool) {
        self.restored_rooms.retain(|room, _| live(*room));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ignition::IgnitionLook;
    use bevy::prelude::World;

    fn source(producer: &str) -> IgnitionSource {
        IgnitionSource {
            producer: producer.into(),
            key: "hold".into(),
        }
    }

    fn intent(intensity: f32, look: IgnitionLook) -> IgnitionIntent {
        IgnitionIntent { look, intensity }
    }

    #[test]
    fn renewal_replaces_a_source_and_zero_reveals_the_next() {
        let mut world = World::new();
        let subject = world.spawn_empty().id();
        let mut leases = IgnitionLeases::default();
        for _ in 0..100 {
            leases.renew(
                subject,
                None,
                source("second"),
                "fire".into(),
                intent(1.0, IgnitionLook::FIRE),
            );
            leases.renew(
                subject,
                None,
                source("first"),
                "cold_fire".into(),
                intent(1.0, IgnitionLook::COLD_FIRE),
            );
            assert_eq!(leases.subjects[&subject].leases.len(), 2);
            assert_eq!(leases.winner(subject).unwrap().1, "cold_fire");
        }
        leases.renew(
            subject,
            None,
            source("first"),
            String::new(),
            intent(0.0, IgnitionLook::FIRE),
        );
        assert_eq!(leases.winner(subject).unwrap().1, "fire");

        for _ in 0..20 {
            leases.reconcile(|_, _| Some((None, false)));
        }
        for _ in 0..2 {
            leases.reconcile(|_, _| Some((None, true)));
            assert!(leases.winner(subject).is_some());
        }
        leases.reconcile(|_, _| Some((None, true)));
        assert!(leases.is_empty());
    }

    #[test]
    fn a_room_restore_keeps_the_other_occurrence() {
        let mut world = World::new();
        let first = world.spawn_empty().id();
        let second = world.spawn_empty().id();
        let mut leases = IgnitionLeases::default();
        let left = Some(LiveRoomInstance::from_ordinal(1));
        let right = Some(LiveRoomInstance::from_ordinal(2));
        for (entity, room) in [(first, left), (second, right)] {
            leases.renew(
                entity,
                room,
                source("same"),
                "fire".into(),
                intent(1.0, IgnitionLook::FIRE),
            );
        }
        let cut = leases.restore_serial(right);
        leases.clear_room(left.unwrap());
        assert!(leases.winner(first).is_none());
        assert!(leases.winner(second).is_some());
        assert_ne!(leases.restore_serial(left), cut);
        assert_eq!(leases.restore_serial(right), cut);
        leases.clear();
        assert!(leases.is_empty());
        assert_eq!(leases.restore_serial(left), leases.restore_serial(right));
    }
}
