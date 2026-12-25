//! A live room's own pace (ISL-1b): its impact hold and its eased clock
//! scale, on its root ([`RoomPace`]), the writer's half ([`RoomHolds`]) and
//! the reader's ([`RoomFreeze`]).
//!
//! Here, beside the live rooms, so a system in any crate that ticks a body's
//! own clock can run it at its room's pace without naming combat. Combat holds
//! a room on a connect (`ambition_combat::impact_hitstop`), the clock control
//! eases a room's scale, and combat registers the component for rollback.

use bevy::prelude::*;

type Room = crate::lifecycle::LiveRoomInstance;

/// One live room's own pace (ISL-1b), on the room's root entity: the tick a
/// connect's hold of the room ends on, and the room's eased clock scale.
///
/// With one live room the shared clock carries both (the impact hold stops
/// it, bullet time scales it). With several it carries neither, and each
/// room's pace is read from here instead, so a hit in Alice's room freezes
/// Alice's room and Player 1's bullet time slows Player 1's room only.
///
/// ⭐ ON THE ROOT, NOT IN A RESOURCE. A room rewinds alone: the room snapshot
/// saves and restores every rollback component of the room's entities, its
/// root included, so a rewound room gets back the pace it had at the save. In
/// a resource keyed by room, a hold written after the save outlived the
/// rewind, and the replay ran frozen (`a_rewound_room_hurts_its_enemy_again`).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct RoomPace {
    /// The tick the room's impact hold ends on; held while `now < held_until`.
    pub held_until: u64,
    /// The room's eased clock scale; `1.0` is the shared pace.
    pub clock_scale: f32,
}

impl Default for RoomPace {
    fn default() -> Self {
        Self { held_until: 0, clock_scale: 1.0 }
    }
}

impl RoomPace {
    /// The room's pace on tick `now`: `0.0` while held, else its clock scale.
    pub fn at(&self, now: ambition_time::SimTick) -> f32 {
        if now.0 < self.held_until {
            0.0
        } else {
            self.clock_scale
        }
    }
}

/// Whether the rooms' own clock scales are the clock: more than one room is
/// live. With one, the shared clock carries the slow-down and a room's scale
/// is not applied, so no effect is applied by both (review 2026-11-11, P2:
/// with 0.25 on each, a room ran at 0.0625). A room hidden for another
/// room's replay (`Disabled`) counts, as the clock's writer counts it.
pub fn rooms_keep_their_own_clocks(live_roots: usize) -> bool {
    live_roots > 1
}

/// This App's room paces come from another App (HP4's clock law,
/// `docs/planning/engine/hosted-prediction-contract.md`). A guest that
/// predicts its own body holds one live room while its host can hold
/// several, so the two Apps would read one room's pace with different
/// meanings. With this resource each room's pace is its own clock, whatever
/// the number of live rooms: the shared clock runs at 1 and nothing here
/// eases a room's scale or freezes the shared clock for an impact. The pace
/// is written by [`admit_room_pace`]; a hold this App's own simulation
/// starts still holds the room.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct AdmittedRoomPaces;

/// Whether each room's pace is its own clock: its paces are admitted from
/// another App, or more than one room is live.
fn own_clocks(admitted: bool, live_roots: usize) -> bool {
    admitted || rooms_keep_their_own_clocks(live_roots)
}

/// The pace of the room whose root is `root` in the meaning that does not
/// depend on the number of live rooms (HP4's clock law): the tick its hold
/// ends on and the scale its bodies run at, as a room that keeps its own
/// clock carries them. Another App applies it with [`admit_room_pace`].
///
/// With several live rooms (or admitted paces) the room's own pace is that
/// meaning already; the shared clock's scale is a factor on it (a paused
/// world is paused in every room). With one live room the shared clock
/// carries the room's slow-down, so the scale is the shared clock's. A shared
/// clock that the room's own hold stops is not a slow-down: the hold carries
/// the stop, and the scale is 1.
///
/// The shared clock at the end of a tick is the next tick's, and the impact
/// freeze is read against the tick that set it, so it stops one tick more
/// than the room's hold. The hold given here covers that tick too.
pub fn effective_room_pace(world: &mut World, root: Entity) -> RoomPace {
    let own = world.get::<RoomPace>(root).copied().unwrap_or_default();
    let shared = world.get_resource::<ambition_time::ClockState>().map_or(1.0, |clock| clock.time_scale);
    let live_roots = world
        .query_filtered::<(), (
            With<crate::lifecycle::RoomInstanceRoot>,
            bevy::ecs::query::Allow<bevy::ecs::entity_disabling::Disabled>,
        )>()
        .iter(world)
        .count();
    if own_clocks(world.contains_resource::<AdmittedRoomPaces>(), live_roots) {
        return RoomPace { held_until: own.held_until, clock_scale: own.clock_scale * shared };
    }
    let now = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
    if shared == 0.0 && own.held_until > now {
        return RoomPace { held_until: own.held_until.max(now + 2), clock_scale: 1.0 };
    }
    RoomPace { held_until: own.held_until, clock_scale: shared }
}

/// The scale a room's clock eases toward, on its root. The writer of the
/// room's pace keeps it as it eases, and a guest that admits the pace eases
/// toward the target it admits, so a ramp runs alike on both Apps.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct RoomPaceTarget(pub f32);

/// Where the pace of the room whose root is `root` eases to, in
/// [`effective_room_pace`]'s meaning. A room that keeps its own clock eases
/// toward its root's target. With one live room the shared clock carries the
/// slow-down, so the target is the shared clock's request. A requested stop
/// is the room's hold, not a slow-down: the target is then 1.
pub fn effective_room_pace_target(world: &mut World, root: Entity) -> f32 {
    let live_roots = world
        .query_filtered::<(), (
            With<crate::lifecycle::RoomInstanceRoot>,
            bevy::ecs::query::Allow<bevy::ecs::entity_disabling::Disabled>,
        )>()
        .iter(world)
        .count();
    if own_clocks(world.contains_resource::<AdmittedRoomPaces>(), live_roots) {
        return world.get::<RoomPaceTarget>(root).map_or(1.0, |target| target.0);
    }
    let requested = world
        .get_resource::<ambition_time::time_control::RequestedClockScale>()
        .map_or(1.0, |requested| requested.sim_clock);
    if requested == 0.0 { 1.0 } else { requested }
}

/// Put `pace` and the `target` it eases to, in [`effective_room_pace`]'s
/// meaning, on the room whose root is `root`. It is that room's clock under
/// [`AdmittedRoomPaces`].
pub fn admit_room_pace(world: &mut World, root: Entity, pace: RoomPace, target: f32) {
    if world.get::<RoomPace>(root) != Some(&pace) {
        world.entity_mut(root).insert(pace);
    }
    if world.get::<RoomPaceTarget>(root) != Some(&RoomPaceTarget(target)) {
        world.entity_mut(root).insert(RoomPaceTarget(target));
    }
}

/// The live rooms' roots, to hold a room: the writer's half of [`RoomPace`].
#[derive(bevy::ecs::system::SystemParam)]
pub struct RoomHolds<'w, 's> {
    roots: Query<'w, 's, (Entity, &'static Room, Option<&'static mut RoomPace>), With<crate::lifecycle::RoomInstanceRoot>>,
    commands: Commands<'w, 's>,
}

impl RoomHolds<'_, '_> {
    /// Set each room's hold to the latest expiry.
    pub fn hold_until(&mut self, holds: impl IntoIterator<Item = (Room, u64)>) {
        self.set_holds(holds, |held, until| until > held);
    }

    /// Start one hold per free room. Use the latest expiry in this group of requests.
    pub fn start_holds(&mut self, now: u64, holds: impl IntoIterator<Item = (Room, u64)>) {
        self.set_holds(holds, |held, until| held <= now && until > now);
    }

    fn set_holds(
        &mut self,
        holds: impl IntoIterator<Item = (Room, u64)>,
        accepts: impl Fn(u64, u64) -> bool,
    ) {
        let mut latest = std::collections::BTreeMap::<Room, u64>::new();
        for (room, until) in holds {
            let held = latest.entry(room).or_insert(until);
            *held = (*held).max(until);
        }
        for (room, until) in latest {
            let Some((root, _, pace)) = self.roots.iter_mut().find(|(_, at, _)| **at == room) else {
                continue;
            };
            match pace {
                Some(mut pace) => {
                    if accepts(pace.held_until, until) {
                        pace.held_until = until;
                    }
                }
                None if accepts(0, until) => {
                    self.commands.entity(root).insert(RoomPace { held_until: until, ..RoomPace::default() });
                }
                None => {}
            }
        }
    }
}

/// The pace of one body's room this tick ([`RoomPace`], `1.0` for a room with
/// none). A reader multiplies the sim `dt` it gives that body by it. With one
/// live room the shared clock carries the hold and the scale, and a room's
/// own scale is not applied ([`rooms_keep_their_own_clocks`]); with several,
/// only the room's own bodies change pace.
#[derive(bevy::ecs::system::SystemParam)]
pub struct RoomFreeze<'w, 's> {
    paces: Query<'w, 's, (&'static Room, &'static RoomPace), With<crate::lifecycle::RoomInstanceRoot>>,
    // Every live room's root, one hidden for another's replay included.
    roots: Query<
        'w,
        's,
        (),
        (
            With<crate::lifecycle::RoomInstanceRoot>,
            bevy::ecs::query::Allow<bevy::ecs::entity_disabling::Disabled>,
        ),
    >,
    tick: Option<Res<'w, ambition_time::SimTick>>,
    live: crate::lifecycle::LiveRooms<'w, 's>,
    admitted: Option<Res<'w, AdmittedRoomPaces>>,
}

impl RoomFreeze<'_, '_> {
    /// The pace of live room `room`.
    pub fn scale_in(&self, room: Option<Room>) -> f32 {
        let (Some(room), Some(tick)) = (room, self.tick.as_deref()) else {
            return 1.0;
        };
        let Some((_, pace)) = self.paces.iter().find(|(at, _)| **at == room) else {
            return 1.0;
        };
        let pace = pace.at(*tick);
        // A hold is the same stop on either clock; a scale is the shared
        // clock's while one room is live.
        if pace == 0.0 || own_clocks(self.admitted.is_some(), self.roots.iter().count()) {
            pace
        } else {
            1.0
        }
    }

    /// The live rooms this pace is read against.
    pub fn live(&self) -> &crate::lifecycle::LiveRooms<'_, '_> {
        &self.live
    }

    /// The live room `entity` is in ([`LiveRooms::of`](crate::lifecycle::LiveRooms::of)).
    pub fn of(&self, entity: Entity) -> Option<Room> {
        self.live.of(entity)
    }

    /// The pace of the room `entity` is in.
    pub fn scale_of(&self, entity: Entity) -> f32 {
        if self.paces.is_empty() {
            return 1.0;
        }
        self.scale_in(self.live.of(entity))
    }

    /// Read the pace of many bodies in one pass. A room lookup is necessary
    /// only when a live room has a hold or uses its own clock scale.
    pub fn for_bodies(&self) -> impl Fn(Entity) -> f32 + Sync + '_ {
        let has_local_pace = self.tick.as_deref().is_some_and(|tick| {
            let separate = own_clocks(self.admitted.is_some(), self.roots.iter().count());
            self.paces.iter().any(|(_, pace)| {
                let scale = pace.at(*tick);
                scale == 0.0 || (separate && scale != 1.0)
            })
        });
        move |entity| {
            if has_local_pace { self.scale_of(entity) } else { 1.0 }
        }
    }
}

